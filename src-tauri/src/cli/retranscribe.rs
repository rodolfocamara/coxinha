//! Spec 0136 P3: `retranscribe` runs whisper.cpp again over the raw tracks,
//! one language per window, and saves the text among the meeting's files.
//! It never writes meetings.db, so it runs while the app holds the library.
use super::{args::Args, audio, item_of, paths::Paths, transcript, Library};
use crate::items::files;
use coxinha_core::retranscribe::{self, Segment};
use serde_json::{json, Value};

pub const DEFAULT_LANGUAGES: &str = "pt,en,es,he";

pub struct Line {
    pub track: String,
    pub segment: Segment,
}

fn file_flag(args: &Args, name: &str) -> Result<Option<std::path::PathBuf>, String> {
    match args.flag(name) {
        None => Ok(None),
        Some(path) => {
            let path = std::path::PathBuf::from(path);
            if path.is_file() {
                Ok(Some(path))
            } else {
                Err(format!("--{name}: not a file: {}", path.display()))
            }
        }
    }
}

/// Live lines of one track as (start_ms, end_ms, text) on the raw-track clock.
fn live_lines(
    paths: &Paths,
    recording: &str,
    track: &str,
) -> Result<Vec<(u64, u64, String)>, String> {
    let lines = coxinha_core::live::read_transcript(&paths.library(), recording)
        .map_err(|e| format!("{e:#}"))?;
    Ok(lines
        .into_iter()
        .filter(|l| {
            serde_json::to_value(l.track)
                .ok()
                .and_then(|v| v.as_str().map(str::to_owned))
                .as_deref()
                == Some(track)
        })
        .map(|l| (l.start_frame / 48, l.end_frame / 48, l.text))
        .collect())
}

pub fn run(paths: &Paths, args: &Args) -> Result<Value, String> {
    let session = args.arg(0, "session id")?;
    let model = file_flag(args, "model")?.ok_or("--model <ggml whisper file> is required")?;
    let detect_model = file_flag(args, "detect-model")?;
    let vad_model = file_flag(args, "vad-model")?;
    let languages = match (args.flag("language"), args.flag("languages")) {
        (Some(_), Some(_)) => return Err("use --language or --languages, not both".into()),
        (Some(one), None) => one,
        (None, list) => list.unwrap_or(DEFAULT_LANGUAGES),
    };
    let languages = retranscribe::parse_languages(languages).map_err(|e| e.to_string())?;
    let decode = args
        .flag("decode")
        .map(retranscribe::parse_languages)
        .transpose()
        .map_err(|e| e.to_string())?;
    if let Some(only) = &decode {
        if let Some(missing) = only.iter().find(|c| !languages.contains(c)) {
            return Err(format!(
                "--decode {missing} is not among the detected languages"
            ));
        }
    }
    let wanted = args.flag("track").unwrap_or("both");
    if !["mic", "output", "both"].contains(&wanted) {
        return Err("--track must be mic, output or both".into());
    }
    let threads = match args.flag("threads") {
        Some(_) => args.count("threads", 0)?.max(1),
        None => std::thread::available_parallelism().map_or(4, |n| n.get()),
    };
    let beam = args.count("beam", 1)?.clamp(1, 8);
    let from_ms = args
        .flag("from")
        .map(transcript::parse_clock)
        .transpose()?
        .unwrap_or(0);
    let to_ms = args.flag("to").map(transcript::parse_clock).transpose()?;
    if to_ms.is_some_and(|to| to <= from_ms) {
        return Err("--to must come after --from".into());
    }
    let recording = audio::recording(paths, session)?;
    if coxinha_core::store::retention::removed(&paths.library(), &recording.id) {
        return Err(coxinha_core::store::retention::REMOVED.into());
    }
    let options = retranscribe::Options {
        model: &model,
        detect_model: detect_model.as_deref(),
        vad_model: vad_model.as_deref(),
        languages: &languages,
        decode: decode.as_deref(),
        threads,
        beam,
        gpu: !args.switch("cpu"),
        gpu_device: args
            .flag("gpu-device")
            .map(|_| args.count("gpu-device", 0).map(|n| n as i32))
            .transpose()?,
    };
    let started = std::time::Instant::now();
    let (mut lines, mut audio_ms, mut gpu) = (Vec::new(), 0u64, options.gpu);
    let mut windows = std::collections::BTreeMap::<String, (usize, usize)>::new();
    for (i, track) in recording.manifest.tracks.iter().enumerate() {
        let id = recording.manifest.track_id(i).map_err(|e| e.to_string())?;
        if wanted != "both" && wanted != id && id != "imported" {
            continue;
        }
        let path = recording.directory.join(&track.file);
        eprintln!("{id}: reading {}", path.display());
        let all = coxinha_core::speech::track_16k(&path).map_err(|e| format!("{e:#}"))?;
        let rate = retranscribe::RATE as u64 / 1000;
        let start = ((from_ms * rate) as usize).min(all.len());
        let end = to_ms.map_or(all.len(), |to| ((to * rate) as usize).min(all.len()));
        let samples = &all[start..end];
        audio_ms += samples.len() as u64 / rate;
        let outcome = retranscribe::transcribe(&options, samples, |done, all| {
            if done % 20 == 0 || done == all {
                eprintln!("{id}: window {done}/{all}");
            }
        })
        .map_err(|e| format!("{e:#}"))?;
        gpu &= outcome.gpu;
        let shift = |mut s: Segment| {
            s.start_ms += from_ms;
            s.end_ms += from_ms;
            s
        };
        let decoded: Vec<Segment> = outcome.segments.into_iter().map(shift).collect();
        let labelled: Vec<retranscribe::Window> = outcome
            .windows
            .into_iter()
            .map(|mut w| {
                w.start_ms += from_ms;
                w.end_ms += from_ms;
                let entry = windows.entry(w.language.clone()).or_default();
                entry.0 += 1;
                entry.1 += usize::from(w.decoded);
                w
            })
            .collect();
        let segments = if decode.is_some() {
            let live: Vec<_> = live_lines(paths, &recording.id, id)?
                .into_iter()
                .filter(|(a, b, _)| *b > from_ms && to_ms.is_none_or(|to| *a < to))
                .collect();
            retranscribe::merge_live(&live, &labelled, decoded)
        } else {
            decoded
        };
        lines.extend(segments.into_iter().map(|segment| Line {
            track: id.to_string(),
            segment,
        }));
    }
    lines.sort_by_key(|l| (l.segment.start_ms, l.track.clone()));
    let seconds = started.elapsed().as_secs_f64();
    let mut result = json!({
        "session": session,
        "recording": recording.id,
        "audioSeconds": audio_ms / 1000,
        "seconds": (seconds * 10.0).round() / 10.0,
        "realTimeFactor": (seconds * 1000.0 / audio_ms.max(1) as f64 * 1000.0).round() / 1000.0,
        "gpu": gpu,
        "windowsByLanguage": windows.iter().map(|(k, (n, d))| (k.clone(), json!({"windows": n, "decoded": d}))).collect::<serde_json::Map<_, _>>(),
        "lines": lines.len(),
        "threads": threads,
        "beam": beam,
    });
    if args.switch("dry-run") {
        return Ok(result);
    }
    let library = Library::open(paths)?;
    let found = library.session(session)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let label = decode.as_ref().unwrap_or(&languages).join("-");
    let name = format!("retranscription-{label}-{stamp}.md");
    let body = render(&found.title, &model, &languages, decode.as_deref(), &lines);
    let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = staging.path().join(&name);
    std::fs::write(&file, body).map_err(|e| e.to_string())?;
    files::include(&paths.vault, &item_of(found), &[file.display().to_string()])?;
    result["file"] = json!(name);
    Ok(result)
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub fn render(
    title: &str,
    model: &std::path::Path,
    languages: &[String],
    decode: Option<&[String]>,
    lines: &[Line],
) -> String {
    let model = model
        .file_name()
        .map(|n| n.to_string_lossy())
        .unwrap_or_default();
    let scope = match decode {
        Some(only) => format!(
            "Windows detected as {} were transcribed again with `{model}`; lines marked `live` are the app's live transcript.",
            only.join(", ")
        ),
        None => format!("Model: `{model}`."),
    };
    let mut out = format!(
        "# {title}\n\nRe-transcription from the raw audio. {scope} Languages detected among: {}. \
         Each line: time, track (mic = this computer, output = the call), language.\n\n",
        languages.join(", ")
    );
    for line in lines {
        out.push_str(&format!(
            "[{}] ({}, {}) {}\n",
            clock(line.segment.start_ms),
            line.track,
            line.segment.language,
            line.segment.text
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_time_track_and_language_per_line() {
        let lines = vec![Line {
            track: "output".into(),
            segment: Segment {
                start_ms: 3_725_000,
                end_ms: 3_726_000,
                language: "he".into(),
                text: "שלום".into(),
            },
        }];
        let text = render(
            "Migration",
            std::path::Path::new("/m/ggml-large-v3-turbo.bin"),
            &["pt".into(), "he".into()],
            None,
            &lines,
        );
        assert!(text.starts_with("# Migration\n"));
        assert!(
            text.contains("Model: `ggml-large-v3-turbo.bin`. Languages detected among: pt, he.")
        );
        assert!(text.ends_with("[01:02:05] (output, he) שלום\n"));
    }
}
