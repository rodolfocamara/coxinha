//! Persist detection and automatic recording together before publishing either.
use super::{lock, AutoRecord, Settings};
use crate::call_detector::Detector;
use std::sync::atomic::Ordering;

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
        mut next: Settings,
        detector: &Detector,
    ) -> Result<(), String> {
        if self.migration.load(Ordering::SeqCst) {
            return Err("initialize detection preference first".into());
        }
        self.update_preferences(detector, |settings| {
            // A stale frontend snapshot cannot overwrite the detection preference.
            next.detection_enabled = settings.detection_enabled || next.enabled;
            *settings = next;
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
        let mut next = restarted.status().settings;
        next.enabled = true;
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
        let mut next = state.status().settings;
        next.mic_source = Some("headset".into());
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
