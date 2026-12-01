//! Spec 0136 P3: `retranscribe` runs whisper.cpp again over the raw tracks,
//! one language per window, and saves the text among the meeting's files.
//! It never writes meetings.db, so it runs while the app holds the library.
use super::{args::Args, audio, item_of, paths::Paths, Library};
use crate::items::files;
use coxinha_core::retranscribe::{self, Segment};
use serde_json::{json, Value};

pub const DEFAULT_LANGUAGES: &str = "pt,en,es,he";

pub struct Line {
    pub track: String,
    pub segment: Segment,
}

pub fn run(paths: &Paths, args: &Args) -> Result<Value, String> {
    let session = args.arg(0, "session id")?;
    let model = std::path::PathBuf::from(
        args.flag("model")
            .ok_or("--model <ggml whisper file> is required")?,
    );
    if !model.is_file() {
        return Err(format!("model not found: {}", model.display()));
    }
    let languages = match (args.flag("language"), args.flag("languages")) {
        (Some(_), Some(_)) => return Err("use --language or --languages, not both".into()),
        (Some(one), None) => one,
        (None, list) => list.unwrap_or(DEFAULT_LANGUAGES),
    };
    let languages = retranscribe::parse_languages(languages).map_err(|e| e.to_string())?;
    let wanted = args.flag("track").unwrap_or("both");
    if !["mic", "output", "both"].contains(&wanted) {
        return Err("--track must be mic, output or both".into());
    }
    let threads = match args.flag("threads") {
        Some(_) => args.count("threads", 0)?.max(1),
        None => std::thread::available_parallelism().map_or(4, |n| n.get()),
    };
    let beam = args.count("beam", 1)?.clamp(1, 8);
    let recording = audio::recording(paths, session)?;
    if coxinha_core::store::retention::removed(&paths.library(), &recording.id) {
        return Err(coxinha_core::store::retention::REMOVED.into());
    }
    let started = std::time::Instant::now();
    let mut lines = Vec::new();
    for (i, track) in recording.manifest.tracks.iter().enumerate() {
        let id = recording.manifest.track_id(i).map_err(|e| e.to_string())?;
        if wanted != "both" && wanted != id && id != "imported" {
            continue;
        }
        let path = recording.directory.join(&track.file);
        eprintln!("{id}: reading {}", path.display());
        let samples = coxinha_core::speech::track_16k(&path).map_err(|e| format!("{e:#}"))?;
        let segments =
            retranscribe::transcribe(&model, &samples, &languages, threads, beam, |done, all| {
                if done % 20 == 0 || done == all {
                    eprintln!("{id}: window {done}/{all}");
                }
            })
            .map_err(|e| format!("{e:#}"))?;
        lines.extend(segments.into_iter().map(|segment| Line {
            track: id.to_string(),
            segment,
        }));
    }
    lines.sort_by_key(|l| (l.segment.start_ms, l.track.clone()));
    let library = Library::open(paths)?;
    let found = library.session(session)?;
    let stamp = chrono::Local::now().format("%Y%m%d-%H%M%S");
    let name = format!("retranscription-{}-{stamp}.md", languages.join("-"));
    let body = render(&found.title, &model, &languages, &lines);
    let staging = tempfile::tempdir().map_err(|e| e.to_string())?;
    let file = staging.path().join(&name);
    std::fs::write(&file, body).map_err(|e| e.to_string())?;
    files::include(&paths.vault, &item_of(found), &[file.display().to_string()])?;
    let mut counts = std::collections::BTreeMap::<String, usize>::new();
    for line in &lines {
        *counts.entry(line.segment.language.clone()).or_default() += 1;
    }
    Ok(json!({
        "session": session,
        "recording": recording.id,
        "file": name,
        "lines": lines.len(),
        "linesByLanguage": counts,
        "seconds": started.elapsed().as_secs(),
        "threads": threads,
        "beam": beam,
    }))
}

fn clock(ms: u64) -> String {
    let s = ms / 1000;
    format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

pub fn render(
    title: &str,
    model: &std::path::Path,
    languages: &[String],
    lines: &[Line],
) -> String {
    let mut out = format!(
        "# {title}\n\nRe-transcription from the raw audio. Model: `{}`. Languages: {}. \
         Each line: time, track (mic = this computer, output = the call), language.\n\n",
        model
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default(),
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
            &lines,
        );
        assert!(text.starts_with("# Migration\n"));
        assert!(text.contains("`ggml-large-v3-turbo.bin`. Languages: pt, he."));
        assert!(text.ends_with("[01:02:05] (output, he) שלום\n"));
    }
}
