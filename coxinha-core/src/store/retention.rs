//! Spec 0136, ADR 0026: raw audio of a processed meeting is removed after a
//! retention period. State lives in `raw/<id>/outputs/`, not in meetings.db,
//! so the CLI can set a keep while the app holds the library lock.
use super::Store;
use anyhow::{ensure, Context, Result};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

pub const STATE_FILE: &str = "audio-retention.json";
pub const KEEP_FILE: &str = "keep-audio.json";
pub const MIN_DAYS: u32 = 7;
pub const MAX_DAYS: u32 = 365;
pub const REMOVED: &str = "Audio was removed after the retention period";
const DAY: u64 = 86_400;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub enabled: bool,
    pub days: u32,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            enabled: true,
            days: MIN_DAYS,
        }
    }
}
impl Policy {
    pub fn clamped(self) -> Self {
        Self {
            days: self.days.clamp(MIN_DAYS, MAX_DAYS),
            ..self
        }
    }
}

/// Unix seconds. Written only by the library worker.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct State {
    pub processed_job: Option<String>,
    pub processed_seen_at: Option<u64>,
    pub purged_at: Option<u64>,
    pub purged_bytes: Option<u64>,
}
impl State {
    /// When the sweep may remove the audio; None while it must stay.
    pub fn remove_after(&self, policy: Policy, kept: bool) -> Option<u64> {
        let policy = policy.clamped();
        if !policy.enabled || kept || self.purged_at.is_some() {
            return None;
        }
        Some(self.processed_seen_at? + u64::from(policy.days) * DAY)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Removed {
    pub meeting: String,
    pub bytes: u64,
}

/// One meeting's failure never stops the sweep; the caller logs it.
#[derive(Debug, Default)]
pub struct Sweep {
    pub removed: Vec<Removed>,
    pub failed: Vec<(String, String)>,
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn raw_dir(root: &Path, meeting: &str) -> Result<PathBuf> {
    uuid::Uuid::parse_str(meeting).context("invalid meeting id")?;
    Ok(root.join("raw").join(meeting))
}

pub fn read_state(root: &Path, meeting: &str) -> Result<State> {
    let path = raw_dir(root, meeting)?.join("outputs").join(STATE_FILE);
    match std::fs::read(&path) {
        Ok(bytes) => Ok(serde_json::from_slice(&bytes)?),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(State::default()),
        Err(e) => Err(e.into()),
    }
}

pub fn removed(root: &Path, meeting: &str) -> bool {
    read_state(root, meeting).is_ok_and(|s| s.purged_at.is_some())
}

pub fn kept(root: &Path, meeting: &str) -> bool {
    raw_dir(root, meeting).is_ok_and(|d| d.join("outputs").join(KEEP_FILE).is_file())
}

/// Safe while the app runs: one small file, replaced atomically.
pub fn set_keep(root: &Path, meeting: &str, keep: bool) -> Result<()> {
    let directory = raw_dir(root, meeting)?;
    ensure!(
        directory.join("manifest.json").is_file(),
        "meeting has no recording"
    );
    let path = directory.join("outputs").join(KEEP_FILE);
    if keep {
        write_atomic(&path, &serde_json::json!({ "keptAt": now() }))
    } else {
        match std::fs::remove_file(&path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
            _ => Ok(()),
        }
    }
}

fn write_atomic(path: &Path, value: &impl Serialize) -> Result<()> {
    let parent = path.parent().context("no parent")?;
    std::fs::create_dir_all(parent)?;
    let temporary = parent.join(format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("state"),
        uuid::Uuid::new_v4()
    ));
    std::fs::write(&temporary, serde_json::to_vec_pretty(value)?)?;
    std::fs::rename(&temporary, path)?;
    Ok(())
}

fn write_state(root: &Path, meeting: &str, state: &State) -> Result<()> {
    write_atomic(
        &raw_dir(root, meeting)?.join("outputs").join(STATE_FILE),
        state,
    )
}

impl Store {
    /// Starts each processed meeting's clock and removes the audio whose time
    /// is up. `busy` names meetings the caller is still using.
    pub fn sweep_audio(
        &self,
        policy: Policy,
        now: u64,
        busy: impl Fn(&str) -> bool,
    ) -> Result<Sweep> {
        let meetings: Vec<String> = {
            let mut q = self.db.prepare(
                "SELECT id FROM meeting WHERE capture_state IN ('finished','interrupted') ORDER BY rowid",
            )?;
            let rows = q.query_map([], |r| r.get(0))?;
            rows.collect::<rusqlite::Result<_>>()?
        };
        let mut sweep = Sweep::default();
        for meeting in meetings {
            match self.sweep_one(policy, now, &meeting, &busy) {
                Ok(Some(r)) => sweep.removed.push(r),
                Ok(None) => {}
                Err(error) => sweep.failed.push((meeting, format!("{error:#}"))),
            }
        }
        Ok(sweep)
    }

    fn sweep_one(
        &self,
        policy: Policy,
        now: u64,
        meeting: &str,
        busy: &impl Fn(&str) -> bool,
    ) -> Result<Option<Removed>> {
        let directory = raw_dir(&self.root, meeting)?;
        if !directory.join("manifest.json").is_file() {
            return Ok(None);
        }
        let open: i64 = self.db.query_row(
            "SELECT count(*) FROM job WHERE meeting_id=?1 AND state IN ('pending','running')",
            [meeting],
            |r| r.get(0),
        )?;
        if open > 0 {
            return Ok(None);
        }
        let latest: Option<String> = self
            .db
            .query_row(
                "SELECT id FROM job WHERE meeting_id=?1 AND state='succeeded' ORDER BY rowid DESC LIMIT 1",
                [meeting],
                |r| r.get(0),
            )
            .ok();
        let Some(latest) = latest else {
            return Ok(None);
        };
        let mut state = read_state(&self.root, meeting)?;
        if state.purged_at.is_some() {
            return Ok(None);
        }
        if state.processed_job.as_deref() != Some(latest.as_str()) {
            state.processed_job = Some(latest);
            state.processed_seen_at = Some(now);
            write_state(&self.root, meeting, &state)?;
            return Ok(None);
        }
        let due = state.remove_after(policy, kept(&self.root, meeting));
        if due.is_none_or(|due| now < due) || busy(meeting) {
            return Ok(None);
        }
        let manifest: crate::capture::CaptureManifest =
            serde_json::from_reader(std::fs::File::open(directory.join("manifest.json"))?)?;
        ensure!(manifest.meeting == meeting, "manifest meeting mismatch");
        // A keep set by the CLI since the check above still wins.
        if kept(&self.root, meeting) {
            return Ok(None);
        }
        let mut bytes = 0u64;
        let names = manifest
            .tracks
            .iter()
            .map(|t| t.file.as_str())
            .chain(["timing.jsonl"]);
        for name in names {
            ensure!(
                !name.contains(['/', '\\']) && name != ".." && name != ".",
                "invalid track file name"
            );
            let path = directory.join(name);
            match std::fs::symlink_metadata(&path) {
                Ok(m) => {
                    bytes += m.len();
                    std::fs::remove_file(&path)?;
                }
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.into()),
            }
        }
        state.purged_at = Some(now);
        state.purged_bytes = Some(bytes);
        write_state(&self.root, meeting, &state)?;
        Ok(Some(Removed {
            meeting: meeting.into(),
            bytes,
        }))
    }
}

#[cfg(test)]
#[path = "retention_tests.rs"]
mod tests;
