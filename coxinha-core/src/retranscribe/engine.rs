//! whisper.cpp side of the re-transcription: speech windows from Silero VAD,
//! the language of each window from a small model, and the large model only
//! on windows in the languages the caller asked to decode.
use super::*;
use anyhow::Context;
use std::path::Path;
use whisper_rs::{
    get_lang_id, get_lang_str, FullParams, SamplingStrategy, WhisperContext,
    WhisperContextParameters, WhisperState, WhisperVadContext, WhisperVadContextParams,
    WhisperVadParams,
};

pub struct Options<'a> {
    /// The model that writes the text.
    pub model: &'a Path,
    /// A small model that only names the language; the decoder when absent.
    pub detect_model: Option<&'a Path>,
    /// Silero VAD (ggml); without it windows are fixed cuts minus silence.
    pub vad_model: Option<&'a Path>,
    /// Languages a window may be detected as.
    pub languages: &'a [String],
    /// Only windows detected in these are decoded; all when None.
    pub decode: Option<&'a [String]>,
    pub threads: usize,
    pub beam: usize,
    pub gpu: bool,
    /// whisper.cpp device index; a laptop often lists its integrated GPU first.
    pub gpu_device: Option<i32>,
}

pub struct Outcome {
    pub segments: Vec<Segment>,
    pub windows: Vec<Window>,
    /// False when the GPU was asked for but the context fell back to CPU.
    pub gpu: bool,
}

fn context(path: &Path, device: Option<i32>) -> Result<WhisperContext> {
    let path = path.to_str().context("non UTF-8 model path")?;
    let mut options = WhisperContextParameters::default();
    options.use_gpu(device.is_some());
    if let Some(index) = device {
        options.gpu_device(index);
    }
    Ok(WhisperContext::new_with_params(path, options)?)
}

fn speech(options: &Options, samples: &[f32]) -> Result<Vec<(usize, usize)>> {
    let Some(vad) = options.vad_model else {
        return Ok(windows(samples)
            .into_iter()
            .filter(|(a, b)| !silent(&samples[*a..*b]))
            .collect());
    };
    let mut params = WhisperVadContextParams::new();
    params.set_n_threads(i32::try_from(options.threads.max(1))?);
    params.set_use_gpu(false);
    let mut vad = WhisperVadContext::new(vad.to_str().context("non UTF-8 VAD path")?, params)?;
    let mut detect = WhisperVadParams::new();
    detect.set_min_silence_duration(300);
    detect.set_speech_pad(200);
    let spans: Vec<(usize, usize)> = vad
        .segments_from_samples(detect, samples)?
        .map(|s| {
            let at = |cs: f32| (cs.max(0.0) as usize) * RATE / 100;
            (at(s.start), at(s.end))
        })
        .collect();
    Ok(group(samples, &spans))
}

fn language(
    state: &mut WhisperState,
    window: &[f32],
    known: &[&'static str],
    threads: usize,
) -> Result<&'static str> {
    if known.len() == 1 {
        return Ok(known[0]);
    }
    state.pcm_to_mel(window, threads)?;
    let (_, probabilities) = state.lang_detect(0, threads)?;
    pick(known, |code| {
        let id = usize::try_from(get_lang_id(code)?).ok()?;
        probabilities.get(id).copied()
    })
    .context("no allowed language detected")
}

pub fn transcribe(
    options: &Options,
    samples: &[f32],
    mut progress: impl FnMut(usize, usize),
) -> Result<Outcome> {
    #[cfg(feature = "gpu-vulkan")]
    let device = if options.gpu && crate::accelerator::enabled() {
        options
            .gpu_device
            .or_else(crate::accelerator::whisper_device)
    } else {
        None
    };
    // Preserve the existing device choice for other GPU builds.
    #[cfg(not(feature = "gpu-vulkan"))]
    let device = (options.gpu
        && WhisperContextParameters::default().use_gpu
        && crate::accelerator::enabled())
    .then_some(options.gpu_device.unwrap_or(0));
    crate::speech::with_cpu_fallback(
        device,
        &crate::processing::ProcessingControl::default(),
        |device| decode_track(options, samples, device, &mut progress),
    )
}

fn decode_track(
    options: &Options,
    samples: &[f32],
    device: Option<i32>,
    progress: &mut impl FnMut(usize, usize),
) -> Result<Outcome> {
    let mut known: Vec<&'static str> = Vec::new();
    for code in options.languages {
        let id = get_lang_id(code).with_context(|| format!("whisper has no language {code}"))?;
        known.push(get_lang_str(id).context("language id without a code")?);
    }
    let threads = options.threads.max(1);
    let decoder = context(options.model, device)?;
    let mut decoding = decoder.create_state()?;
    let detector = match options.detect_model {
        Some(path) => Some(context(path, device)?),
        None => None,
    };
    let mut detecting = match &detector {
        Some(c) => Some(c.create_state()?),
        None => None,
    };
    let bounds = speech(options, samples)?;
    let mut outcome = Outcome {
        segments: Vec::new(),
        windows: Vec::new(),
        gpu: device.is_some(),
    };
    for (index, (start, end)) in bounds.iter().copied().enumerate() {
        progress(index, bounds.len());
        let window = &samples[start..end];
        let state = detecting.as_mut().unwrap_or(&mut decoding);
        let language = language(state, window, &known, threads)?;
        let decode = options
            .decode
            .is_none_or(|only| only.iter().any(|c| c == language));
        let offset = (start * 1000 / RATE) as u64;
        let length = ((end - start) * 1000 / RATE) as u64;
        outcome.windows.push(Window {
            start_ms: offset,
            end_ms: offset + length,
            language: language.into(),
            decoded: decode,
        });
        if !decode {
            continue;
        }
        let mut params = FullParams::new(if options.beam > 1 {
            SamplingStrategy::BeamSearch {
                beam_size: i32::try_from(options.beam)?,
                patience: -1.0,
            }
        } else {
            SamplingStrategy::Greedy { best_of: 1 }
        });
        params.set_language(Some(language));
        params.set_n_threads(i32::try_from(threads)?);
        params.set_no_context(true);
        params.set_suppress_blank(true);
        params.set_print_progress(false);
        params.set_print_realtime(false);
        params.set_print_special(false);
        params.set_print_timestamps(false);
        decoding.full(params, window)?;
        for i in 0..decoding.full_n_segments() {
            let segment = decoding.get_segment(i).context("missing whisper segment")?;
            let text = segment.to_str_lossy()?.trim().to_owned();
            let from = (segment.start_timestamp().max(0) as u64 * 10).min(length);
            let to = (segment.end_timestamp().max(0) as u64 * 10).min(length);
            if !text.is_empty() && from < to {
                outcome.segments.push(Segment {
                    start_ms: offset + from,
                    end_ms: offset + to,
                    language: language.into(),
                    text,
                });
            }
        }
    }
    progress(bounds.len(), bounds.len());
    Ok(outcome)
}
