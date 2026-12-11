//! Persist detection and automatic recording together before publishing either.
use super::{lock, AutoRecord, Settings};
use crate::call_detector::Detector;
use serde::Deserialize;
use specta::Type;
use std::sync::atomic::Ordering;

/// Only fields the user changed, so an old device selection cannot re-enable recording.
#[derive(Default, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SettingsUpdate {
    #[serde(default)]
    pub enabled: Option<bool>,
    #[serde(default)]
    pub stop_when_call_ends: Option<bool>,
    #[serde(default, deserialize_with = "present_source")]
    pub mic_source: Option<Option<String>>,
    #[serde(default, deserialize_with = "present_source")]
    pub output_source: Option<Option<String>>,
}
fn present_source<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Option<String>>, D::Error> {
    Option::<String>::deserialize(d).map(Some)
}

impl AutoRecord {
    pub fn detection_enabled(&self) -> bool {
        lock(&self.settings).detection_enabled && !self.migration.load(Ordering::SeqCst)
    }
    pub fn initialize_detection(
        &self,
        legacy: Option<bool>,
        detector: &Detector,
    ) -> Result<(), String> {
        let mut settings = lock(&self.settings);
        if self.migration.load(Ordering::SeqCst) {
            let mut next = settings.clone();
            next.detection_enabled = legacy.unwrap_or(true);
            next.enabled &= next.detection_enabled;
            self.save(&next)?;
            *settings = next;
            self.migration.store(false, Ordering::SeqCst);
        }
        detector.set_enabled(settings.detection_enabled);
        Ok(())
    }
    pub fn set_detection(&self, enabled: bool, detector: &Detector) -> Result<(), String> {
        self.update_preferences(detector, |settings| {
            settings.detection_enabled = enabled;
            settings.enabled &= enabled;
        })
    }
    pub(super) fn set_recording(
        &self,
        next: SettingsUpdate,
        detector: &Detector,
    ) -> Result<(), String> {
        if self.migration.load(Ordering::SeqCst) {
            return Err("initialize detection preference first".into());
        }
        self.update_preferences(detector, |settings| {
            if let Some(enabled) = next.enabled {
                settings.enabled = enabled;
                settings.detection_enabled |= enabled;
            }
            if let Some(stop) = next.stop_when_call_ends {
                settings.stop_when_call_ends = stop;
            }
            if let Some(source) = next.mic_source {
                settings.mic_source = source;
            }
            if let Some(source) = next.output_source {
                settings.output_source = source;
            }
        })
    }
    fn update_preferences(
        &self,
        detector: &Detector,
        update: impl FnOnce(&mut Settings),
    ) -> Result<(), String> {
        let mut settings = lock(&self.settings);
        let mut next = settings.clone();
        update(&mut next);
        self.save(&next)?;
        *settings = next;
        self.migration.store(false, Ordering::SeqCst);
        detector.set_enabled(settings.detection_enabled);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_preference_migrates_once_and_disabling_is_atomic_across_restart() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("auto-record.json");
        std::fs::write(&path, r#"{"enabled":true}"#).unwrap();
        let state = AutoRecord::load(path.clone());
        let detector = Detector::default();
        assert!(!state.detection_enabled());
        state.initialize_detection(Some(false), &detector).unwrap();
        assert!(!state.status().settings.enabled);
        assert!(!state.detection_enabled());
        state.initialize_detection(Some(true), &detector).unwrap();
        assert!(!state.detection_enabled());
        let restarted = AutoRecord::load(path);
        assert!(!restarted.detection_enabled());
        let next = SettingsUpdate {
            enabled: Some(true),
            ..SettingsUpdate::default()
        };
        restarted.set_recording(next, &detector).unwrap();
        assert!(restarted.detection_enabled());
        restarted.set_detection(false, &detector).unwrap();
        assert!(!restarted.status().settings.enabled);
    }
    #[test]
    fn device_updates_cannot_skip_legacy_detection_migration() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("auto-record.json");
        std::fs::write(&path, r#"{"enabled":true}"#).unwrap();
        let state = AutoRecord::load(path.clone());
        let detector = Detector::default();
        let next = SettingsUpdate {
            mic_source: Some(Some("headset".into())),
            ..SettingsUpdate::default()
        };
        assert!(state.set_recording(next, &detector).is_err());
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"enabled":true}"#
        );
        state.initialize_detection(Some(false), &detector).unwrap();
        assert!(!state.status().settings.enabled);
        assert!(!state.detection_enabled());
    }
    #[test]
    fn device_patch_preserves_disabled_recording_and_null_clears_source() {
        let dir = tempfile::tempdir().unwrap();
        let state = AutoRecord::load(dir.path().join("auto-record.json"));
        let detector = Detector::default();
        state.initialize_detection(Some(false), &detector).unwrap();
        let next = serde_json::from_str(r#"{"micSource":"headset"}"#).unwrap();
        state.set_recording(next, &detector).unwrap();
        assert!(!state.detection_enabled());
        assert!(!state.status().settings.enabled);
        assert_eq!(
            state.status().settings.mic_source.as_deref(),
            Some("headset")
        );
        let clear = serde_json::from_str(r#"{"micSource":null}"#).unwrap();
        state.set_recording(clear, &detector).unwrap();
        assert!(state.status().settings.mic_source.is_none());
    }
    #[test]
    fn failed_save_keeps_both_preferences_and_detector_unchanged() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("auto-record.json");
        let state = AutoRecord::load(path.clone());
        let detector = Detector::default();
        state.initialize_detection(Some(true), &detector).unwrap();
        let before = state.status().settings;
        std::fs::rename(&path, dir.path().join("saved.json")).unwrap();
        std::fs::create_dir(&path).unwrap();
        assert!(state.set_detection(false, &detector).is_err());
        assert_eq!(state.status().settings, before);
        assert!(state.detection_enabled());
    }
}
