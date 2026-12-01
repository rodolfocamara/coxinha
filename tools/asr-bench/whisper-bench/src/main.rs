//! Measures whisper.cpp language choice strategies on 16 kHz mono PCM16 clips.
//! Uses the same whisper-rs 0.16 binding as coxinha-core/src/speech.rs.

use serde_json::json;
use std::time::Instant;
use whisper_rs::{
    FullParams, SamplingStrategy, WhisperContext, WhisperContextParameters, WhisperState,
};

const RATE: usize = 16_000;

struct Args {
    model: String,
    lid_model: Option<String>,
    threads: usize,
    mode: String,
    window_s: usize,
    langs: Vec<String>,
    clips: Vec<String>,
}

fn parse() -> Args {
    let mut a = Args {
        model: String::new(),
        lid_model: None,
        threads: std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4),
        mode: "whole".into(),
        window_s: 10,
        langs: ["pt", "es", "en", "he"].map(String::from).to_vec(),
        clips: vec![],
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--model" => a.model = it.next().expect("--model"),
            "--lid-model" => a.lid_model = Some(it.next().expect("--lid-model")),
            "--threads" => a.threads = it.next().expect("--threads").parse().expect("threads"),
            "--mode" => a.mode = it.next().expect("--mode"),
            "--window" => a.window_s = it.next().expect("--window").parse().expect("window"),
            "--langs" => {
                a.langs = it
                    .next()
                    .expect("--langs")
                    .split(',')
                    .map(String::from)
                    .collect()
            }
            _ => a.clips.push(arg),
        }
    }
    assert!(!a.model.is_empty() && !a.clips.is_empty(), "usage: whisper-bench --model M [--threads N] [--lid-model M] [--mode whole|window|window-free|lid-only|fixed:xx] [--window S] [--langs pt,es,en,he] clip.wav...");
    a
}

fn read_wav(path: &str) -> Vec<f32> {
    let bytes = std::fs::read(path).expect("read wav");
    assert_eq!(&bytes[0..4], b"RIFF");
    let mut pos = 12;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        if id == b"fmt " {
            let channels = u16::from_le_bytes(bytes[pos + 10..pos + 12].try_into().unwrap());
            let rate = u32::from_le_bytes(bytes[pos + 12..pos + 16].try_into().unwrap());
            let bits = u16::from_le_bytes(bytes[pos + 22..pos + 24].try_into().unwrap());
            assert!(
                channels == 1 && rate as usize == RATE && bits == 16,
                "{path}: need 16 kHz mono s16"
            );
        }
        if id == b"data" {
            let end = (pos + 8 + len).min(bytes.len());
            return bytes[pos + 8..end]
                .chunks_exact(2)
                .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32768.0)
                .collect();
        }
        pos += 8 + len + (len & 1);
    }
    panic!("{path}: no data chunk");
}

fn params<'a>(lang: Option<&'a str>, threads: usize) -> FullParams<'a, 'a> {
    let mut p = FullParams::new(SamplingStrategy::Greedy { best_of: 1 });
    p.set_language(lang);
    p.set_n_threads(threads as i32);
    p.set_print_progress(false);
    p.set_print_realtime(false);
    p.set_print_special(false);
    p.set_print_timestamps(false);
    p
}

fn decode(
    state: &mut WhisperState,
    pcm: &[f32],
    lang: Option<&str>,
    threads: usize,
    offset_ms: u64,
) -> (Vec<serde_json::Value>, Option<String>) {
    state.full(params(lang, threads), pcm).expect("full");
    let detected = whisper_rs::get_lang_str(state.full_lang_id_from_state()).map(String::from);
    let segs = (0..state.full_n_segments())
        .filter_map(|i| state.get_segment(i))
        .map(|s| {
            json!({
                "start_ms": offset_ms + s.start_timestamp().max(0) as u64 * 10,
                "end_ms": offset_ms + s.end_timestamp().max(0) as u64 * 10,
                "text": s.to_str_lossy().map(|t| t.trim().to_string()).unwrap_or_default(),
            })
        })
        .collect();
    (segs, detected)
}

fn load_avg() -> f64 {
    std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|s| s.split_whitespace().next().and_then(|v| v.parse().ok()))
        .unwrap_or(0.0)
}

fn peak_rss_mb() -> u64 {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))
                .map(String::from)
        })
        .and_then(|l| {
            l.split_whitespace()
                .nth(1)
                .and_then(|v| v.parse::<u64>().ok())
        })
        .map_or(0, |kb| kb / 1024)
}

fn main() {
    let a = parse();
    let t = Instant::now();
    let mut cp = WhisperContextParameters::default();
    cp.use_gpu(false);
    let ctx = WhisperContext::new_with_params(&a.model, cp).expect("model");
    let load_ms = t.elapsed().as_millis();
    let mut state = ctx.create_state().expect("state");
    let lid_ctx = a.lid_model.as_ref().map(|m| {
        let mut cp = WhisperContextParameters::default();
        cp.use_gpu(false);
        WhisperContext::new_with_params(m, cp).expect("lid model")
    });
    let mut lid_state = lid_ctx
        .as_ref()
        .map(|c| c.create_state().expect("lid state"));
    let allowed: Vec<(String, usize)> = a
        .langs
        .iter()
        .map(|l| {
            (
                l.clone(),
                whisper_rs::get_lang_id(l).expect("lang") as usize,
            )
        })
        .collect();

    for clip in &a.clips {
        let pcm = read_wav(clip);
        let audio_s = pcm.len() as f64 / RATE as f64;
        let t = Instant::now();
        let mut lid_ms = 0u128;
        let mut windows = vec![];
        let mut segments = vec![];
        let mut whole_lang = None;
        if a.mode == "whole" || a.mode.starts_with("fixed:") {
            let lang = a.mode.strip_prefix("fixed:");
            let (s, d) = decode(&mut state, &pcm, lang, a.threads, 0);
            segments = s;
            whole_lang = d;
        } else {
            let restrict = a.mode != "window-free";
            let lid_only = a.mode == "lid-only";
            let step = a.window_s * RATE;
            for (i, chunk) in pcm.chunks(step).enumerate() {
                if chunk.len() < RATE / 2 {
                    continue;
                }
                let lt = Instant::now();
                let lid = lid_state.as_mut().unwrap_or(&mut state);
                lid.pcm_to_mel(chunk, a.threads).expect("mel");
                let (top, probs) = lid.lang_detect(0, a.threads).expect("lid");
                lid_ms += lt.elapsed().as_millis();
                let ranked: Vec<(String, f32)> = allowed
                    .iter()
                    .map(|(l, id)| (l.clone(), probs[*id]))
                    .collect();
                let lang = if restrict {
                    ranked
                        .iter()
                        .max_by(|x, y| x.1.total_cmp(&y.1))
                        .unwrap()
                        .0
                        .clone()
                } else {
                    whisper_rs::get_lang_str(top).unwrap_or("en").to_string()
                };
                let offset = (i * a.window_s * 1000) as u64;
                let s = if lid_only {
                    vec![]
                } else {
                    decode(&mut state, chunk, Some(&lang), a.threads, offset).0
                };
                windows.push(json!({
                    "start_ms": offset,
                    "lang": lang,
                    "top_any": whisper_rs::get_lang_str(top),
                    "top_any_p": probs[top as usize],
                    "probs": ranked.iter().map(|(l, p)| (l.clone(), json!((p * 1000.0).round() / 1000.0))).collect::<serde_json::Map<_, _>>(),
                }));
                segments.extend(s);
            }
        }
        let wall = t.elapsed().as_secs_f64();
        println!(
            "{}",
            json!({
                "clip": clip, "model": a.model, "mode": a.mode, "window_s": a.window_s,
                "threads": a.threads, "audio_s": audio_s, "wall_s": wall, "rtf": wall / audio_s,
                "lid_ms": lid_ms, "lid_model": a.lid_model, "load_avg": load_avg(), "load_ms": load_ms, "peak_rss_mb": peak_rss_mb(), "whole_lang": whole_lang,
                "windows": windows, "segments": segments,
            })
        );
    }
}
