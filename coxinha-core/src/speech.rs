//! Explicitly configured, offline inference. Anonymous clustering is experimental.
#[cfg(feature = "stt-whisper")]
mod abort;
#[cfg(feature = "diarization-onnx")]
mod clustering;
#[cfg(feature = "diarization-onnx")]
mod diarization;
mod dsp;
mod live_words;
#[cfg(feature = "stt-whisper")]
use crate::processing::TranscriptSegment;
use crate::processing::{
    PreparedProcessing, ProcessingControl, ProcessingEngine, ProcessingResult,
};
use anyhow::{ensure, Context, Result};

/// Spec 0135: a track is held in memory at 16 kHz (about 230 MB per hour), so
/// eight hours stays under 2 GB per track; a working day fits.
pub const MAX_DURATION_SECONDS: u64 = 8 * 3600;
/// A track longer than the configured `maximum_duration_seconds`.
pub const TOO_LONG: &str = "Track exceeds configured bounded-memory duration";
/// The message before spec 0135, which also covered empty tracks.
pub const TOO_LONG_BEFORE_0135: &str =
    "Track is empty or exceeds configured bounded-memory duration";

/// A raw 48 kHz track as 16 kHz samples, for re-transcription (spec 0136).
pub fn track_16k(path: &std::path::Path) -> Result<Vec<f32>> {
    dsp::normalize_controlled(path, MAX_DURATION_SECONDS, &ProcessingControl::default())
}

#[derive(Default)]
pub struct LocalSpeechEngine;
impl ProcessingEngine for LocalSpeechEngine {
    fn run(&mut self, input: PreparedProcessing) -> Result<ProcessingResult> {
        self.run_controlled(input, &ProcessingControl::default())
    }
    fn run_controlled(
        &mut self,
        input: PreparedProcessing,
        control: &ProcessingControl,
    ) -> Result<ProcessingResult> {
        control.check()?;
        ensure!(
            !input.config.models.is_empty(),
            "Select local Whisper and/or segmentation plus embedding models"
        );
        for model in input.config.models.values() {
            ensure!(
                control
                    .digest(&model.path)
                    .context("Read local model; automatic downloads are disabled")?
                    .0
                    == model.sha256.to_lowercase(),
                "Local model checksum mismatch: {}",
                model.path.display()
            );
            ensure!(
                !model.provenance.trim().is_empty(),
                "Model provenance is required"
            );
        }
        let whisper = input.config.models.get("whisper");
        let diarization = input.config.models.contains_key("segmentation");
        ensure!(
            diarization == input.config.models.contains_key("embedding"),
            "Select both segmentation and embedding models"
        );
        // Spec 0099: words come from the completed live Tagarela transcript.
        let live = input
            .config
            .parameters
            .get("transcript")
            .and_then(|v| v.as_str())
            == Some("live");
        ensure!(
            !(live && whisper.is_some()),
            "Choose either the live transcript or Whisper"
        );
        ensure!(
            whisper.is_some() || diarization,
            "No supported local model selected"
        );
        let lines = if live {
            let root = input
                .tracks
                .first()
                .and_then(|t| t.path.parent()?.parent()?.parent())
                .context("Track path outside the library")?;
            crate::live::read_transcript(root, &input.meeting)?
        } else {
            Vec::new()
        };
        #[cfg(not(feature = "stt-whisper"))]
        if whisper.is_some() {
            anyhow::bail!("Whisper engine unavailable: build with stt-whisper");
        }
        #[cfg(not(feature = "diarization-onnx"))]
        if diarization {
            anyhow::bail!("Diarization engine unavailable: build with diarization-onnx");
        }
        let mut result = ProcessingResult {
            segments: vec![],
            turns: vec![],
            warnings: vec![],
        };
        control.check()?;
        #[cfg(feature = "diarization-onnx")]
        let mut diarizer = if diarization {
            Some(diarization::Diarizer::new(&input.config)?)
        } else {
            None
        };
        let max_seconds = input
            .config
            .parameters
            .get("maximum_duration_seconds")
            .and_then(|v| v.as_u64())
            .unwrap_or(1800);
        ensure!(
            (1..=MAX_DURATION_SECONDS).contains(&max_seconds),
            "maximum_duration_seconds must be 1..{MAX_DURATION_SECONDS}"
        );
        for track in &input.tracks {
            control.check()?;
            let samples = dsp::normalize_controlled(&track.path, max_seconds, control)?;
            ensure!(
                samples.len().abs_diff((track.frames as usize).div_ceil(3)) <= 1,
                "Track frame metadata differs from audio"
            );
            if samples.iter().all(|sample| *sample == 0.0) {
                result.warnings.push(format!(
                    "Track {} contains digital silence; inference skipped",
                    track.track
                ));
                continue;
            }
            #[cfg(feature = "stt-whisper")]
            if let Some(model) = whisper {
                transcribe(
                    model.path.as_path(),
                    &samples,
                    track.track.as_str(),
                    &mut result,
                    control,
                )?;
            }
            #[cfg(feature = "diarization-onnx")]
            if let Some(engine) = diarizer.as_mut() {
                engine.process(&samples, &track.track, &mut result, control)?;
            }
            if live {
                let (segments, legacy) = live_words::segments(&track.track, &lines, &result.turns);
                result.segments.extend(segments);
                if legacy {
                    result.warnings.push(format!(
                        "Track {}: part of the transcript predates word timings; those lines keep window-level attribution",
                        track.track
                    ));
                }
            }
        }
        if diarization {
            result.warnings.push("Experimental anonymous clustering; similarity thresholds are parameters, not calibrated confidence. Overlap and ambiguous speech retain unknown attribution.".into());
        }
        control.check()?;
        if live {
            result.warnings.push("Text attribution live-words-v1: each word takes the labelled turn under it; a segment is attributed when labelled words cover half of it; not confidence.".into());
        } else {
            crate::processing::attribute_segments(&mut result.segments, &result.turns);
            result.warnings.push("Text attribution overlap-v2: same track, union coverage >=70%, abstain on competing/unknown speech; not confidence.".into());
        }
        control.check()?;
        Ok(result)
    }
}
#[cfg(feature = "stt-whisper")]
fn transcribe(
    model: &std::path::Path,
    samples: &[f32],
    track: &str,
    result: &mut ProcessingResult,
    control: &ProcessingControl,
) -> Result<()> {
    let segments = with_cpu_fallback(crate::accelerator::whisper_device(), control, |device| {
        decode(model, samples, track, control, device)
    })?;
    result.segments.extend(segments);
    Ok(())
}

#[cfg(feature = "stt-whisper")]
pub(crate) fn with_cpu_fallback<T>(
    device: Option<i32>,
    control: &ProcessingControl,
    mut run: impl FnMut(Option<i32>) -> Result<T>,
) -> Result<T> {
    control.check()?;
    if let Some(index) = device {
        if let Ok(output) = run(Some(index)) {
            return Ok(output);
        }
        control.check()?;
        eprintln!("Whisper GPU attempt failed, retrying on CPU");
    }
    run(None)
}

#[cfg(feature = "stt-whisper")]
fn decode(
    model: &std::path::Path,
    samples: &[f32],
    track: &str,
    control: &ProcessingControl,
    device: Option<i32>,
) -> Result<Vec<TranscriptSegment>> {
    use whisper_rs::{FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters};
    let mut segments = Vec::new();
    let mut options = WhisperContextParameters::default();
    options.use_gpu(device.is_some());
    if let Some(index) = device {
        options.gpu_device(index);
    }
    let context =
        WhisperContext::new_with_params(model.to_str().context("Non UTF-8 model path")?, options)?;
    control.check()?;
    let mut state = context.create_state()?;
    let mut params = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    params.set_language(None);
    params.set_print_progress(false);
    params.set_print_realtime(false);
    params.set_print_special(false);
    params.set_print_timestamps(false);
    abort::run(&mut state, params, samples, control)?;
    for index in 0..state.full_n_segments() {
        let segment = state
            .get_segment(index)
            .context("Missing Whisper segment")?;
        let duration = samples.len() as u64 * 1000 / 16000;
        let start = (segment.start_timestamp().max(0) as u64 * 10).min(duration);
        let end = (segment.end_timestamp().max(0) as u64 * 10).min(duration);
        let text = segment.to_str()?.trim().to_owned();
        if start < end && !text.is_empty() {
            segments.push(TranscriptSegment {
                id: uuid::Uuid::new_v4().to_string(),
                track: track.into(),
                start_ms: start,
                end_ms: end,
                text,
                speaker: None,
            });
        }
    }
    Ok(segments)
}

#[cfg(all(test, feature = "stt-whisper"))]
mod tests {
    use super::*;
    #[test]
    fn failed_gpu_attempt_retries_once_without_partial_output() -> Result<()> {
        let mut attempts = Vec::new();
        let words = with_cpu_fallback(Some(1), &ProcessingControl::default(), |device| {
            attempts.push(device);
            ensure!(device.is_none(), "device lost");
            Ok(vec!["complete"])
        })?;
        assert_eq!(attempts, [Some(1), None]);
        assert_eq!(words, ["complete"]);
        Ok(())
    }

    #[test]
    fn cancellation_stops_fallback_and_cpu_failure_is_final() {
        let control = ProcessingControl::default();
        let err = with_cpu_fallback::<()>(Some(0), &control, |device| {
            assert!(device.is_some());
            control.cancel();
            anyhow::bail!("aborted")
        })
        .unwrap_err();
        assert!(err.is::<crate::processing::ProcessingCancelled>());
        let mut attempts = 0;
        with_cpu_fallback::<()>(None, &ProcessingControl::default(), |_| {
            attempts += 1;
            anyhow::bail!("CPU failed")
        })
        .unwrap_err();
        assert_eq!(attempts, 1);
    }
}
