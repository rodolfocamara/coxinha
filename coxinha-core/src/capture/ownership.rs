//! The desktop owns database transitions. The recorder owns the raw files.
use super::CaptureManifest;
use crate::store::Store;
use anyhow::{ensure, Result};

/// Independent of the database lock, which changes hands during an update.
#[cfg(target_os = "linux")]
pub fn writer_lock(root: &std::path::Path) -> std::io::Result<Option<std::fs::File>> {
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(root.join("private/recorder.lock"))?;
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(e),
    }
}

impl Store {
    pub fn reserve_recording(&self, meeting: &str) -> Result<()> {
        let running: i64 = self.db.query_row(
            "SELECT count(*) FROM job WHERE state='running' AND stage='local-processing'",
            [],
            |r| r.get(0),
        )?;
        ensure!(running == 0, "busy: local processing active");
        uuid::Uuid::parse_str(meeting)?;
        ensure!(
            self.db.execute(
                "UPDATE meeting SET capture_state='recording' WHERE id=?1 AND capture_state='new'",
                [meeting]
            )? == 1,
            "meeting already captured or not found"
        );
        Ok(())
    }
    pub fn commit_recording(&self, manifest: &CaptureManifest) -> Result<()> {
        ensure!(
            matches!(manifest.state.as_str(), "finished" | "interrupted"),
            "capture still active"
        );
        ensure!(
            self.db.execute(
                "UPDATE meeting SET capture_state=?2 WHERE id=?1 AND capture_state='recording'",
                rusqlite::params![manifest.meeting, manifest.state],
            )? == 1,
            "recording state changed"
        );
        Ok(())
    }
}

#[cfg(target_os = "linux")]
impl Store {
    pub fn recording_id(&self) -> Result<Option<String>> {
        use rusqlite::OptionalExtension;
        Ok(self
            .db
            .query_row(
                "SELECT id FROM meeting WHERE capture_state='recording'",
                [],
                |r| r.get(0),
            )
            .optional()?)
    }
}
