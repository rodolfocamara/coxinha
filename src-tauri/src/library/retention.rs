//! Spec 0136: the worker removes processed audio once its retention ends.
use super::*;
use coxinha_core::store::retention::{self, Policy};
use std::time::Duration;

const SWEEP_EVERY: Duration = Duration::from_secs(3600);
pub const RETENTION_SETTINGS_FILE: &str = "audio-retention.json";

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize, specta::Type)]
#[serde(rename_all = "camelCase", default)]
pub struct AudioRetentionSettings {
    pub enabled: bool,
    pub days: u32,
}
impl Default for AudioRetentionSettings {
    fn default() -> Self {
        Policy::default().into()
    }
}
impl From<Policy> for AudioRetentionSettings {
    fn from(p: Policy) -> Self {
        Self {
            enabled: p.enabled,
            days: p.days,
        }
    }
}
impl AudioRetentionSettings {
    pub fn policy(self) -> Policy {
        Policy {
            enabled: self.enabled,
            days: self.days,
        }
        .clamped()
    }
}

pub(super) enum RetentionAction {
    Configure(Policy),
    Keep(String, bool),
}

/// No sweep until the app hands over the saved policy.
#[derive(Default)]
pub(super) struct RetentionSlot {
    pub(super) policy: Option<Policy>,
    last: Option<Instant>,
}

impl Worker {
    pub(super) fn retention_action(&mut self, action: RetentionAction) -> anyhow::Result<Value> {
        match action {
            RetentionAction::Configure(policy) => {
                self.retention.policy = Some(policy.clamped());
                self.retention.last = None;
            }
            RetentionAction::Keep(meeting, keep) => {
                retention::set_keep(&self.store.root, &meeting, keep)?;
            }
        }
        Ok(Value::Null)
    }

    /// What meeting detail and the CLI show about one meeting's audio.
    pub(super) fn retention_status(&self, meeting: &str) -> Value {
        status(&self.store.root, meeting, self.retention.policy)
    }

    fn idle(&self) -> bool {
        #[cfg(target_os = "linux")]
        let capturing = self.active.is_some();
        #[cfg(not(target_os = "linux"))]
        let capturing = false;
        !capturing
            && self.processing.is_none()
            && !self.live.busy()
            && !self.curation.comparing()
            && !self.voices.verifying()
    }

    pub(super) fn pump_retention(&mut self) {
        let Some(policy) = self.retention.policy else {
            return;
        };
        if self
            .retention
            .last
            .is_some_and(|t| t.elapsed() < SWEEP_EVERY)
            || !self.idle()
        {
            return;
        }
        self.retention.last = Some(Instant::now());
        let backfill = self.live.backlog.current.clone();
        match self
            .store
            .sweep_audio(policy, retention::now(), |m| backfill.as_deref() == Some(m))
        {
            Ok(sweep) => {
                for removed in &sweep.removed {
                    tracing::info!(
                        meeting = removed.meeting,
                        bytes = removed.bytes,
                        "audio removed after its retention period"
                    );
                }
                for (meeting, error) in &sweep.failed {
                    tracing::warn!(meeting, "audio retention: {error}");
                }
            }
            Err(error) => tracing::warn!("audio retention sweep: {error:#}"),
        }
    }
}

pub(crate) fn status(root: &std::path::Path, meeting: &str, policy: Option<Policy>) -> Value {
    let Ok(state) = retention::read_state(root, meeting) else {
        return Value::Null;
    };
    let kept = retention::kept(root, meeting);
    let policy = policy.unwrap_or_default().clamped();
    json!({
        "enabled": policy.enabled,
        "days": policy.days,
        "keep": kept,
        "processedSeenAt": state.processed_seen_at,
        "removeAfter": state.remove_after(policy, kept),
        "removedAt": state.purged_at,
        "removedBytes": state.purged_bytes,
    })
}

fn settings_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    crate::settings_file::app_file(app, RETENTION_SETTINGS_FILE)
}

pub fn load_audio_retention(app: &tauri::AppHandle) -> AudioRetentionSettings {
    settings_path(app)
        .map(|p| crate::settings_file::load::<AudioRetentionSettings>(&p))
        .unwrap_or_default()
        .policy()
        .into()
}

impl Library {
    pub(crate) async fn configure_retention(&self, policy: Policy) -> Result<Value, String> {
        self.ask(Action::Retention(RetentionAction::Configure(policy)))
            .await
    }
}

#[tauri::command]
#[specta::specta]
pub async fn audio_retention_settings(app: tauri::AppHandle) -> AudioRetentionSettings {
    load_audio_retention(&app)
}

#[tauri::command]
#[specta::specta]
pub async fn set_audio_retention_settings(
    app: tauri::AppHandle,
    state: State<'_, Library>,
    settings: AudioRetentionSettings,
) -> Result<AudioRetentionSettings, String> {
    let settings: AudioRetentionSettings = settings.policy().into();
    crate::settings_file::save(&settings_path(&app)?, &settings)?;
    state.configure_retention(settings.policy()).await?;
    Ok(settings)
}

#[tauri::command]
#[specta::specta]
pub async fn library_keep_audio(
    state: State<'_, Library>,
    meeting_id: String,
    keep: bool,
) -> Result<Value, String> {
    state
        .ask(Action::Retention(RetentionAction::Keep(meeting_id, keep)))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_default_to_seven_days_and_are_clamped() {
        let temp = tempfile::tempdir().unwrap();
        let path = temp.path().join(RETENTION_SETTINGS_FILE);
        let loaded: AudioRetentionSettings = crate::settings_file::load(&path);
        assert_eq!(
            loaded,
            AudioRetentionSettings {
                enabled: true,
                days: 7
            }
        );
        std::fs::write(&path, br#"{"days":2}"#).unwrap();
        let low: AudioRetentionSettings = crate::settings_file::load(&path);
        assert_eq!(low.policy().days, 7);
        assert!(low.policy().enabled);
        let saved = AudioRetentionSettings {
            enabled: false,
            days: 900,
        };
        crate::settings_file::save(&path, &saved).unwrap();
        let back: AudioRetentionSettings = crate::settings_file::load(&path);
        assert_eq!(
            back.policy(),
            Policy {
                enabled: false,
                days: 365
            }
        );
    }

    #[test]
    fn status_reports_keep_and_the_removal_date() {
        let temp = tempfile::tempdir().unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let dir = temp.path().join("raw").join(&id);
        std::fs::create_dir_all(dir.join("outputs")).unwrap();
        std::fs::write(dir.join("manifest.json"), b"{}").unwrap();
        std::fs::write(
            dir.join("outputs").join(retention::STATE_FILE),
            br#"{"processedJob":"j","processedSeenAt":100}"#,
        )
        .unwrap();
        let value = status(temp.path(), &id, None);
        assert_eq!(value["removeAfter"], 100 + 7 * 86_400);
        assert_eq!(value["keep"], false);
        retention::set_keep(temp.path(), &id, true).unwrap();
        let value = status(temp.path(), &id, None);
        assert!(value["removeAfter"].is_null());
        assert_eq!(value["keep"], true);
    }

    #[test]
    fn detail_of_a_meeting_whose_audio_was_removed_has_no_audio_and_says_when() {
        use coxinha_core::capture::{Recording, Track};
        use coxinha_core::jobs::JobInput;
        let temp = tempfile::tempdir().unwrap();
        let store = Store::open(temp.path()).unwrap();
        let id = store.create_meeting("removed").unwrap();
        let mut capture = Recording::start(&store, &id, "fake-mic", "fake-output").unwrap();
        capture.write_block(Track::Mic, &[1; 2400], 1).unwrap();
        capture.write_block(Track::Output, &[2; 2400], 1).unwrap();
        capture.finish(&store, false).unwrap();
        let job = store
            .enqueue(
                &id,
                "local-processing",
                &JobInput {
                    artifact_sha256: "a".repeat(64),
                    config_sha256: "b".repeat(64),
                    model_sha256: "c".repeat(64),
                    engine_version: "v1".into(),
                },
            )
            .unwrap();
        assert!(store.claim(&job).unwrap());
        store.finish_job(&job, None).unwrap();
        let policy = Policy::default();
        store.sweep_audio(policy, 1_000, |_| false).unwrap();
        let swept = store
            .sweep_audio(policy, 1_000 + 8 * 86_400, |_| false)
            .unwrap();
        assert_eq!(swept.removed.len(), 1);
        let worker = Worker {
            curation: Default::default(),
            processing: None,
            resume: Default::default(),
            store,
            #[cfg(target_os = "linux")]
            active: None,
            error: None,
            finalization_failed: None,
            live: Default::default(),
            retention: RetentionSlot {
                policy: Some(policy),
                last: None,
            },
            root: Default::default(),
            voices: Default::default(),
        };
        let detail = worker.detail(&id).unwrap();
        assert!(detail["audio"].is_null());
        assert_eq!(detail["retention"]["removedAt"], 1_000 + 8 * 86_400);
        assert!(detail["storage"]["totalBytes"].is_null());
    }
}
