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
/// Speech spans closer than this share a window.
const GAP: usize = 2 * RATE;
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

/// Speech spans (samples) into windows for one decoder pass each: spans
/// closer than `GAP` join while the window stays under 30 s; a longer span is
/// cut at its quietest frames.
pub fn group(samples: &[f32], speech: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    for &(start, end) in speech {
        let (start, end) = (start.min(samples.len()), end.min(samples.len()));
        if start >= end {
            continue;
        }
        if let Some(last) = out.last_mut() {
            if start.saturating_sub(last.1) <= GAP && end - last.0 <= MAX_SECONDS * RATE {
                last.1 = end;
                continue;
            }
        }
        if end - start <= MAX_SECONDS * RATE {
            out.push((start, end));
        } else {
            out.extend(
                windows(&samples[start..end])
                    .into_iter()
                    .map(|(a, b)| (start + a, start + b)),
            );
        }
    }
    out
}

/// One window's outcome: decoded by the large model, or only labelled.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Window {
    pub start_ms: u64,
    pub end_ms: u64,
    pub language: String,
    pub decoded: bool,
}

/// Lines of the live transcript, as (start_ms, end_ms, text) on the raw-track
/// clock, merged with the decoded windows: a live line whose middle falls in
/// a decoded window gives way to the decoded text.
pub fn merge_live(
    live: &[(u64, u64, String)],
    windows: &[Window],
    decoded: Vec<Segment>,
) -> Vec<Segment> {
    let replaced = |at: u64| {
        windows
            .iter()
            .any(|w| w.decoded && w.start_ms <= at && at < w.end_ms)
    };
    let mut out: Vec<Segment> = live
        .iter()
        .filter(|(a, b, text)| !text.trim().is_empty() && !replaced((a + b) / 2))
        .map(|(a, b, text)| Segment {
            start_ms: *a,
            end_ms: *b,
            language: "live".into(),
            text: text.trim().into(),
        })
        .chain(decoded)
        .collect();
    out.sort_by_key(|s| s.start_ms);
    out
}

#[cfg(feature = "stt-whisper")]
mod engine;
#[cfg(feature = "stt-whisper")]
pub use engine::{transcribe, Options, Outcome};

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
    fn speech_spans_join_into_windows_under_thirty_seconds() {
        let samples = vec![0.1f32; 100 * RATE];
        let s = |a: usize, b: usize| (a * RATE, b * RATE);
        let grouped = group(&samples, &[s(0, 5), s(6, 10), s(20, 25), s(26, 80)]);
        assert_eq!(grouped[0], s(0, 10), "a 1 s gap joins, a 10 s gap does not");
        assert_eq!(grouped[1], s(20, 25));
        assert!(grouped[2..]
            .iter()
            .all(|(a, b)| b - a <= MAX_SECONDS * RATE));
        assert_eq!(grouped[2].0, 26 * RATE);
        assert_eq!(grouped.last().unwrap().1, 80 * RATE);
        assert!(group(&samples, &[(5, 5), (200 * RATE, 300 * RATE)]).is_empty());
    }

    #[test]
    fn decoded_windows_replace_the_live_lines_under_them() {
        let live = vec![
            (0, 4_000, "bom dia".to_string()),
            (10_000, 14_000, "Ich habe immer the integration".to_string()),
            (31_000, 33_000, "  ".to_string()),
            (40_000, 42_000, "then we go".to_string()),
        ];
        let windows = vec![
            Window {
                start_ms: 0,
                end_ms: 5_000,
                language: "pt".into(),
                decoded: false,
            },
            Window {
                start_ms: 9_000,
                end_ms: 20_000,
                language: "he".into(),
                decoded: true,
            },
        ];
        let decoded = vec![Segment {
            start_ms: 9_500,
            end_ms: 15_000,
            language: "he".into(),
            text: "שלום".into(),
        }];
        let merged = merge_live(&live, &windows, decoded);
        let texts: Vec<&str> = merged.iter().map(|s| s.text.as_str()).collect();
        assert_eq!(texts, vec!["bom dia", "שלום", "then we go"]);
        assert_eq!(merged[0].language, "live");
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
