//! Automatic transcription of recordings without a complete transcript
//! (spec 0098). Runs only while idle, one meeting at a time through the live
//! slot, so at most one ASR model is resident. A call preempts it. Once every
//! transcript is complete, the same loop separates speakers (spec 0099).
use super::live::transcript_complete;
use super::*;
use std::collections::BTreeSet;
use std::sync::mpsc::TryRecvError;

const SCAN_EVERY: std::time::Duration = std::time::Duration::from_secs(20);

struct Scan {
    /// The previous meeting is still incomplete after its run: it failed.
    failed: Option<String>,
    next: Option<String>,
    /// Speaker separation over a complete live transcript, with its config.
    diarize: Option<(String, Value)>,
}

#[derive(Default)]
pub(super) struct Backlog {
    scan: Option<mpsc::Receiver<Scan>>,
    last: Option<Instant>,
    pub(super) current: Option<String>,
    /// Failed once, or already handed to processing, in this session.
    skipped: BTreeSet<String>,
}
impl Backlog {
    /// A call or processing owns the engine: drop any pending choice.
    pub(super) fn reset(&mut self) {
        self.scan = None;
        self.current = None;
    }
}

/// Newest first; never the meeting that just failed or one skipped before.
pub(super) fn choose(
    candidates: &[String],
    skipped: &BTreeSet<String>,
    eligible: impl Fn(&str) -> bool,
    complete: impl Fn(&str) -> bool,
) -> Option<String> {
    candidates
        .iter()
        .find(|m| !skipped.contains(*m) && eligible(m) && !complete(m))
        .cloned()
}

/// Spec 0121: a run that yielded to a capture and never resumed, as after
/// a restart, is still owed its speaker separation.
fn last_yielded(jobs: &[Value]) -> bool {
    jobs.first().is_some_and(|job| {
        job["state"] == "failed" && job["error"].as_str() == Some(super::processing::YIELDED)
    })
}

/// Spec 0135: an automatic run refused by the two-hour cap that came before
/// it is owed its speaker separation. A retry that fails again reports the
/// new messages, so each meeting is retried once.
fn last_refused_as_too_long(jobs: &[Value]) -> bool {
    jobs.first().is_some_and(|job| {
        job["state"] == "failed"
            && job["error"].as_str() == Some(coxinha_core::speech::TOO_LONG_BEFORE_0135)
    })
}

fn eligible(root: &std::path::Path, meeting: &str) -> bool {
    use coxinha_core::capture::{CommittedTrack, Track};
    // Imported or broken recordings have no committed checkpoint to resume.
    [Track::Mic, Track::Output]
        .iter()
        .all(|t| CommittedTrack::open(root, meeting, *t).is_ok_and(|c| c.frames() > 0))
}

impl Worker {
    pub(super) fn pump_backlog(&mut self) {
        #[cfg(target_os = "linux")]
        let capturing = self.active.is_some();
        #[cfg(not(target_os = "linux"))]
        let capturing = false;
        if capturing || self.processing.is_some() || !self.live.backlog_on() {
            self.live.backlog.scan = None;
            return;
        }
        if self.live.busy() {
            return;
        }
        if let Some(receiver) = &self.live.backlog.scan {
            let scan = match receiver.try_recv() {
                Ok(scan) => scan,
                Err(TryRecvError::Empty) => return,
                Err(TryRecvError::Disconnected) => {
                    self.live.backlog.scan = None;
                    return;
                }
            };
            self.live.backlog.scan = None;
            if let Some(failed) = scan.failed {
                tracing::info!(meeting = failed, "automatic transcription failed; skipped");
                self.live.backlog.skipped.insert(failed);
            }
            if let Some(meeting) = scan.next {
                tracing::info!(meeting, "automatic transcription queued");
                self.live.backlog.current = Some(meeting.clone());
                self.live.resume(&self.root, &meeting);
            } else if let Some((meeting, config)) = scan.diarize {
                tracing::info!(meeting, "automatic speaker separation queued");
                self.live.backlog.skipped.insert(meeting.clone());
                if let Err(error) = self.start_processing(meeting.clone(), config) {
                    tracing::warn!(meeting, "automatic speaker separation: {error:#}");
                }
            }
            return;
        }
        if self
            .live
            .backlog
            .last
            .is_some_and(|t| t.elapsed() < SCAN_EVERY)
        {
            return;
        }
        self.live.backlog.last = Some(Instant::now());
        let Ok(meetings) = self.store.meeting_summaries() else {
            return;
        };
        let candidates: Vec<String> = meetings
            .iter()
            .filter(|m| matches!(m["captureState"].as_str(), Some("finished" | "interrupted")))
            .filter_map(|m| m["id"].as_str().map(str::to_owned))
            .collect();
        // A manual run, or an automatic one of this version even if it failed,
        // leaves the meeting to the user; older automatic runs are redone.
        let undiarized: Vec<String> = candidates
            .iter()
            .filter(|m| {
                self.store
                    .processing_engine_versions(m)
                    .is_ok_and(|v| crate::speech_models::superseded(&v))
                    || self
                        .store
                        .meeting_processing_jobs(m)
                        .is_ok_and(|jobs| last_yielded(&jobs) || last_refused_as_too_long(&jobs))
            })
            .cloned()
            .collect();
        let previous = self.live.backlog.current.take();
        let mut skipped = self.live.backlog.skipped.clone();
        let root = self.root.clone();
        let (send, receive) = mpsc::channel();
        let spawned = std::thread::Builder::new()
            .name("transcript-backlog".into())
            .spawn(move || {
                let failed = previous.filter(|m| !transcript_complete(&root, m));
                skipped.extend(failed.clone());
                let next = choose(
                    &candidates,
                    &skipped,
                    |m| eligible(&root, m),
                    |m| transcript_complete(&root, m),
                );
                let diarize = if next.is_none() {
                    undiarized
                        .into_iter()
                        .find(|m| !skipped.contains(m) && transcript_complete(&root, m))
                        .and_then(|m| {
                            let dir = crate::speech_models::speaker_dir()?;
                            match crate::speech_models::processing_config(&dir) {
                                Ok(config) => Some((m, config)),
                                Err(error) => {
                                    tracing::warn!("speaker models unusable: {error:#}");
                                    None
                                }
                            }
                        })
                } else {
                    None
                };
                let _ = send.send(Scan {
                    failed,
                    next,
                    diarize,
                });
            });
        if spawned.is_ok() {
            self.live.backlog.scan = Some(receive);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_only_runs_refused_by_the_old_duration_cap() {
        let job = |state: &str, error: &str| serde_json::json!({ "state": state, "error": error });
        let old = coxinha_core::speech::TOO_LONG_BEFORE_0135;
        assert!(last_refused_as_too_long(&[job("failed", old)]));
        assert!(!last_refused_as_too_long(&[
            job("failed", coxinha_core::speech::TOO_LONG),
            job("failed", old),
        ]));
        assert!(!last_refused_as_too_long(&[job(
            "failed",
            "Track is empty"
        )]));
        assert!(!last_refused_as_too_long(&[job("succeeded", old)]));
        assert!(!last_refused_as_too_long(&[]));
    }

    #[test]
    fn picks_the_newest_incomplete_recording_and_never_a_skipped_one() {
        let all: Vec<String> = ["new", "broken", "done", "old"].map(String::from).into();
        let complete = |m: &str| m == "done";
        let eligible = |m: &str| m != "broken";
        let none = BTreeSet::new();
        assert_eq!(
            choose(&all, &none, eligible, complete).as_deref(),
            Some("new")
        );
        let skipped = BTreeSet::from(["new".to_string()]);
        assert_eq!(
            choose(&all, &skipped, eligible, complete).as_deref(),
            Some("old")
        );
        let everything = BTreeSet::from(["new".to_string(), "old".to_string()]);
        assert_eq!(choose(&all, &everything, eligible, complete), None);
    }

    #[test]
    fn only_a_last_run_that_yielded_is_owed_separation() {
        let yielded = json!({"state": "failed", "error": super::super::processing::YIELDED});
        let failed = json!({"state": "failed", "error": "model missing"});
        let done = json!({"state": "succeeded", "error": null});
        assert!(last_yielded(&[yielded.clone(), done.clone()]));
        assert!(!last_yielded(&[done, yielded]));
        assert!(!last_yielded(&[failed]));
        assert!(!last_yielded(&[]));
    }
}
