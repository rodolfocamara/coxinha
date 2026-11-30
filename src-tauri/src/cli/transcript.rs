//! The transcript an agent reads (spec 0134): the latest successful run, else
//! the live transcript written while recording, with a filter that returns
//! only the lines around the terms asked for.
use super::meetings::fold;
use coxinha_core::processing::{named_lines, NamedLine, ProcessingReport};
use serde::Serialize;
use std::path::Path;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Final,
    Live,
}

pub struct Transcript {
    pub source: Source,
    pub lines: Vec<NamedLine>,
}

pub fn from_report(report: &ProcessingReport) -> Option<Transcript> {
    let lines = named_lines(report);
    (!lines.is_empty()).then_some(Transcript {
        source: Source::Final,
        lines,
    })
}

/// The live lines, labelled by track like the final run's anonymous speakers
/// (`mic` is the owner, `output` everyone else).
pub fn from_live(library: &Path, meeting: &str) -> Option<Transcript> {
    let lines: Vec<NamedLine> = coxinha_core::live::read_transcript(library, meeting)
        .ok()?
        .into_iter()
        .map(|s| NamedLine {
            start_ms: s.start_ms,
            speaker: match s.track {
                coxinha_core::capture::Track::Mic => "mic",
                coxinha_core::capture::Track::Output => "output",
            }
            .to_string(),
            text: s.text.trim().to_string(),
        })
        .filter(|l| !l.text.is_empty())
        .collect();
    (!lines.is_empty()).then_some(Transcript {
        source: Source::Live,
        lines,
    })
}

/// `[mm:ss] speaker: text`, the format of `named_transcript`.
pub fn line(l: &NamedLine) -> String {
    let seconds = l.start_ms / 1000;
    format!(
        "[{:02}:{:02}] {}: {}",
        seconds / 60,
        seconds % 60,
        l.speaker,
        l.text
    )
}

pub fn render(lines: &[NamedLine]) -> String {
    lines.iter().map(line).collect::<Vec<_>>().join("\n")
}

/// `mm:ss` (minutes may pass 59, as the transcript prints them) or `h:mm:ss`.
pub fn parse_clock(value: &str) -> Result<u64, String> {
    let parts: Option<Vec<u64>> = value.split(':').map(|p| p.parse().ok()).collect();
    let seconds = match parts.as_deref() {
        Some([m, s]) if *s < 60 => m * 60 + s,
        Some([h, m, s]) if *m < 60 && *s < 60 => h * 3600 + m * 60 + s,
        _ => return Err(format!("{value} must be mm:ss or h:mm:ss")),
    };
    Ok(seconds * 1000)
}

#[derive(Default)]
pub struct Window {
    /// Folded terms; a line matches when it contains any of them.
    pub terms: Vec<String>,
    pub context: usize,
    pub from_ms: Option<u64>,
    pub to_ms: Option<u64>,
}

impl Window {
    /// `a|b` with case and accents ignored; empty terms are dropped.
    pub fn terms(grep: &str) -> Vec<String> {
        grep.split('|')
            .map(fold)
            .filter(|t| !t.is_empty())
            .collect()
    }

    pub fn is_whole(&self) -> bool {
        self.terms.is_empty() && self.from_ms.is_none() && self.to_ms.is_none()
    }
}

/// The lines inside the time window that match a term, with `context` lines
/// on each side; separate groups are joined by a `…` line.
pub fn select(lines: &[NamedLine], window: &Window) -> (String, usize) {
    let inside: Vec<&NamedLine> = lines
        .iter()
        .filter(|l| window.from_ms.is_none_or(|f| l.start_ms >= f))
        .filter(|l| window.to_ms.is_none_or(|t| l.start_ms <= t))
        .collect();
    if window.terms.is_empty() {
        let text = inside
            .iter()
            .map(|l| line(l))
            .collect::<Vec<_>>()
            .join("\n");
        return (text, inside.len());
    }
    let hits: Vec<usize> = inside
        .iter()
        .enumerate()
        .filter(|(_, l)| {
            let said = fold(&format!("{}: {}", l.speaker, l.text));
            window.terms.iter().any(|t| said.contains(t))
        })
        .map(|(i, _)| i)
        .collect();
    let mut keep = vec![false; inside.len()];
    for &i in &hits {
        let end = (i + window.context).min(inside.len() - 1);
        for k in keep
            .iter_mut()
            .take(end + 1)
            .skip(i.saturating_sub(window.context))
        {
            *k = true;
        }
    }
    let mut out: Vec<String> = Vec::new();
    let mut last: Option<usize> = None;
    for (i, l) in inside.iter().enumerate().filter(|(i, _)| keep[*i]) {
        if last.is_some_and(|p| p + 1 != i) {
            out.push("…".into());
        }
        out.push(line(l));
        last = Some(i);
    }
    (out.join("\n"), hits.len())
}
