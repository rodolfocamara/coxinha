//! Spec 0136 P3: transcribe a raw track again, one language per window.
//!
//! whisper.cpp detects the language once per call, so one call over a whole
//! meeting writes every sentence in the first language it heard. Here each
//! window of about 30 s, cut at its quietest moment, gets its own detection,
//! restricted to the languages the caller allows.
use anyhow::{ensure, Result};

pub const RATE: usize = 16_000;
/// whisper.cpp decodes at most 30 s per pass.
const MAX_SECONDS: usize = 30;
/// Cuts are searched in the last part of each window.
const SEARCH_SECONDS: usize = 8;
const FRAME: usize = RATE / 10;
/// About -50 dBFS: below this a window is treated as silence and skipped,
/// which also avoids whisper's invented sentences on empty audio.
const SILENCE_RMS: f32 = 0.003;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Segment {
    pub start_ms: u64,
    pub end_ms: u64,
    pub language: String,
    pub text: String,
}

/// Window bounds in samples: at most 30 s each, cut at the quietest 100 ms
/// frame of the last eight seconds.
pub fn windows(samples: &[f32]) -> Vec<(usize, usize)> {
    let mut bounds = Vec::new();
    let mut start = 0;
    while start < samples.len() {
        let limit = (start + MAX_SECONDS * RATE).min(samples.len());
        if limit == samples.len() {
            bounds.push((start, limit));
            break;
        }
        let from = limit - SEARCH_SECONDS * RATE;
        let cut = (from..limit - FRAME)
            .step_by(FRAME / 2)
            .min_by(|a, b| {
                energy(&samples[*a..*a + FRAME]).total_cmp(&energy(&samples[*b..*b + FRAME]))
            })
            .map(|at| at + FRAME / 2)
            .unwrap_or(limit);
        bounds.push((start, cut));
        start = cut;
    }
    bounds
}

fn energy(frame: &[f32]) -> f32 {
    frame.iter().map(|s| s * s).sum::<f32>() / frame.len().max(1) as f32
}

pub fn silent(window: &[f32]) -> bool {
    energy(window).sqrt() < SILENCE_RMS
}

/// The most probable language among `allowed`, given whisper's probabilities
/// for every language it knows.
pub fn pick<'a>(allowed: &[&'a str], probability: impl Fn(&str) -> Option<f32>) -> Option<&'a str> {
    allowed
        .iter()
        .filter_map(|code| Some((*code, probability(code)?)))
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(code, _)| code)
}

pub fn parse_languages(list: &str) -> Result<Vec<String>> {
    let codes: Vec<String> = list
        .split(',')
        .map(|c| c.trim().to_lowercase())
        .filter(|c| !c.is_empty())
        .collect();
    ensure!(!codes.is_empty(), "no language given");
    for code in &codes {
        ensure!(
            code.len() <= 3 && code.chars().all(|c| c.is_ascii_lowercase()),
            "invalid language code {code}"
        );
    }
    Ok(codes)
}

#[cfg(feature = "stt-whisper")]
pub use engine::transcribe;

#[cfg(feature = "stt-whisper")]
mod engine {
    use super::*;
    use anyhow::Context;
    use whisper_rs::{
        get_lang_id, get_lang_str, FullParams, SamplingStrategy, WhisperContext,
        WhisperContextParameters,
    };

    /// `languages` with one entry decodes everything in it; with several,
    /// each window takes the most probable of them. `beam` 1 is greedy.
    pub fn transcribe(
        model: &std::path::Path,
        samples: &[f32],
        languages: &[String],
        threads: usize,
        beam: usize,
        mut progress: impl FnMut(usize, usize),
    ) -> Result<Vec<Segment>> {
        let mut known: Vec<&'static str> = Vec::new();
        for code in languages {
            let id =
                get_lang_id(code).with_context(|| format!("whisper has no language {code}"))?;
            known.push(get_lang_str(id).context("language id without a code")?);
        }
        let mut options = WhisperContextParameters::default();
        options.use_gpu(false);
        let context = WhisperContext::new_with_params(
            model.to_str().context("non UTF-8 model path")?,
            options,
        )?;
        let mut state = context.create_state()?;
        let threads = threads.max(1);
        let bounds = windows(samples);
        let mut segments = Vec::new();
        for (index, (start, end)) in bounds.iter().copied().enumerate() {
            progress(index, bounds.len());
            let window = &samples[start..end];
            if silent(window) {
                continue;
            }
            let language = if known.len() == 1 {
                known[0]
            } else {
                state.pcm_to_mel(window, threads)?;
                let (_, probabilities) = state.lang_detect(0, threads)?;
                pick(&known, |code| {
                    let id = usize::try_from(get_lang_id(code)?).ok()?;
                    probabilities.get(id).copied()
                })
                .context("no allowed language detected")?
            };
            let mut params = FullParams::new(if beam > 1 {
                SamplingStrategy::BeamSearch {
                    beam_size: i32::try_from(beam)?,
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
            state.full(params, window)?;
            let offset = (start * 1000 / RATE) as u64;
            let length = ((end - start) * 1000 / RATE) as u64;
            for i in 0..state.full_n_segments() {
                let segment = state.get_segment(i).context("missing whisper segment")?;
                let text = segment.to_str_lossy()?.trim().to_owned();
                let from = (segment.start_timestamp().max(0) as u64 * 10).min(length);
                let to = (segment.end_timestamp().max(0) as u64 * 10).min(length);
                if !text.is_empty() && from < to {
                    segments.push(Segment {
                        start_ms: offset + from,
                        end_ms: offset + to,
                        language: language.into(),
                        text,
                    });
                }
            }
        }
        progress(bounds.len(), bounds.len());
        Ok(segments)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_are_cut_at_the_quietest_frame_and_cover_everything() {
        let mut samples = vec![0.5f32; 70 * RATE];
        let quiet = 25 * RATE;
        samples[quiet..quiet + FRAME].fill(0.0);
        let bounds = windows(&samples);
        assert_eq!(bounds[0].0, 0);
        assert!(
            bounds[0].1.abs_diff(quiet + FRAME / 2) <= FRAME / 2,
            "{bounds:?}"
        );
        for pair in bounds.windows(2) {
            assert_eq!(pair[0].1, pair[1].0);
        }
        assert_eq!(bounds.last().unwrap().1, samples.len());
        assert!(bounds
            .iter()
            .all(|(a, b)| b - a <= MAX_SECONDS * RATE && b > a));
        assert_eq!(windows(&samples[..5 * RATE]), vec![(0, 5 * RATE)]);
        assert!(windows(&[]).is_empty());
    }

    #[test]
    fn silence_is_skipped_and_speech_is_not() {
        assert!(silent(&vec![0.0; RATE]));
        assert!(silent(&vec![0.001; RATE]));
        assert!(!silent(&vec![0.05; RATE]));
    }

    #[test]
    fn only_allowed_languages_are_chosen() {
        let probabilities = |code: &str| match code {
            "de" => Some(0.9),
            "he" => Some(0.06),
            "pt" => Some(0.03),
            "en" => Some(0.01),
            _ => None,
        };
        assert_eq!(pick(&["pt", "en", "es", "he"], probabilities), Some("he"));
        assert_eq!(pick(&["xx"], probabilities), None);
    }

    #[test]
    fn language_lists_are_checked() {
        assert_eq!(
            parse_languages(" pt, EN ,he").unwrap(),
            vec!["pt", "en", "he"]
        );
        assert!(parse_languages(",").is_err());
        assert!(parse_languages("pt;rm -rf").is_err());
    }
}
