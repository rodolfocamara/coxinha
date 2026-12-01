//! Spec 0136: where a meeting's raw audio is, how long it stays, and a keep
//! that works while the app holds the library lock.
use super::{args::Args, paths::Paths, Library};
use crate::library::{AudioRetentionSettings, RETENTION_SETTINGS_FILE};
use coxinha_core::{capture::CaptureManifest, store::retention};
use serde_json::{json, Value};
use std::path::PathBuf;

pub(crate) struct Recording {
    pub id: String,
    pub directory: PathBuf,
    pub manifest: CaptureManifest,
}

/// The session's recording and its manifest.
pub(crate) fn recording(paths: &Paths, session: &str) -> Result<Recording, String> {
    let library = Library::open(paths)?;
    let id = library
        .session(session)?
        .meeting_id
        .clone()
        .ok_or_else(|| format!("meeting {session} has no recording"))?;
    uuid::Uuid::parse_str(&id).map_err(|e| e.to_string())?;
    let directory = paths.library().join("raw").join(&id);
    let manifest: CaptureManifest = std::fs::File::open(directory.join("manifest.json"))
        .map_err(|e| format!("no recording manifest for {id}: {e}"))
        .and_then(|f| serde_json::from_reader(f).map_err(|e| e.to_string()))?;
    if manifest.meeting != id {
        return Err("manifest meeting mismatch".into());
    }
    Ok(Recording {
        id,
        directory,
        manifest,
    })
}

fn policy(paths: &Paths) -> retention::Policy {
    crate::settings_file::load::<AudioRetentionSettings>(&paths.data.join(RETENTION_SETTINGS_FILE))
        .policy()
}

fn local_time(seconds: Option<u64>) -> Value {
    seconds
        .and_then(|s| chrono::DateTime::from_timestamp(i64::try_from(s).ok()?, 0))
        .map(|t| json!(t.with_timezone(&chrono::Local).to_rfc3339()))
        .unwrap_or(Value::Null)
}

pub fn audio(paths: &Paths, args: &Args) -> Result<Value, String> {
    let session = args.arg(0, "session id")?;
    let recording = recording(paths, session)?;
    let root = paths.library();
    let state = retention::read_state(&root, &recording.id).map_err(|e| e.to_string())?;
    let kept = retention::kept(&root, &recording.id);
    let policy = policy(paths);
    let rate = u64::from(recording.manifest.sample_rate.max(1));
    let tracks: Vec<Value> = recording
        .manifest
        .tracks
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let path = recording.directory.join(&t.file);
            let bytes = std::fs::symlink_metadata(&path)
                .ok()
                .filter(|m| m.is_file())
                .map(|m| m.len());
            json!({
                "track": recording.manifest.track_id(i).unwrap_or(&t.file),
                "path": path,
                "exists": bytes.is_some(),
                "bytes": bytes,
                "sha256": t.sha256,
                "durationMs": t.frames * 1000 / rate,
                "sampleRate": recording.manifest.sample_rate,
            })
        })
        .collect();
    Ok(json!({
        "session": session,
        "recording": recording.id,
        "directory": recording.directory,
        "captureState": recording.manifest.state,
        "tracks": tracks,
        "retention": {
            "enabled": policy.enabled,
            "days": policy.days,
            "keep": kept,
            "processedSeenAt": local_time(state.processed_seen_at),
            "removeAfter": local_time(state.remove_after(policy, kept)),
            "removedAt": local_time(state.purged_at),
            "removedBytes": state.purged_bytes,
        },
    }))
}

pub fn keep(paths: &Paths, args: &Args) -> Result<Value, String> {
    let session = args.arg(0, "session id")?;
    let recording = recording(paths, session)?;
    let keep = !args.switch("off");
    let root = paths.library();
    if keep && retention::removed(&root, &recording.id) {
        return Err(retention::REMOVED.into());
    }
    retention::set_keep(&root, &recording.id, keep).map_err(|e| e.to_string())?;
    audio(paths, args)
}
