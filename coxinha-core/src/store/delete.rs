//! Delete local library entries in one transaction. Workspace notes and confirmed
//! voice profiles have independent lifetimes. Queue audio cleanup across crashes.
use super::Store;
use anyhow::{ensure, Result};
use rusqlite::OptionalExtension;

impl Store {
    pub fn delete_local_sessions(&self, ids: &[String]) -> Result<()> {
        ensure!(!ids.is_empty(), "select at least one meeting");
        let tx = self.db.unchecked_transaction()?;
        for id in ids {
            let recording: Option<String> = tx
                .query_row("SELECT meeting_id FROM session WHERE id=?1", [id], |row| {
                    row.get(0)
                })
                .optional()?
                .ok_or_else(|| anyhow::anyhow!("meeting no longer exists"))?;
            tx.execute("DELETE FROM personal_note_intent WHERE session_id=?1", [id])?;
            tx.execute("DELETE FROM session WHERE id=?1", [id])?;
            let Some(meeting) = recording else { continue };
            ensure!(
                uuid::Uuid::parse_str(&meeting)?.to_string() == meeting,
                "invalid recording ID"
            );
            let busy: bool = tx.query_row("SELECT capture_state='recording' OR EXISTS(SELECT 1 FROM job WHERE meeting_id=?1 AND state IN ('pending','running')) FROM meeting WHERE id=?1", [&meeting], |r|r.get(0))?;
            ensure!(!busy, "recording or processing in progress");
            for sql in [
                "DELETE FROM private_profiles.processed_candidate WHERE job_id IN (SELECT id FROM job WHERE meeting_id=?1)",
                "DELETE FROM private_profiles.processing_publication WHERE meeting_id=?1",
                "DELETE FROM private_profiles.participant_context WHERE meeting_id=?1",
                "DELETE FROM processing_run WHERE job_id IN (SELECT id FROM job WHERE meeting_id=?1)",
                "DELETE FROM artifact WHERE meeting_id=?1",
                "DELETE FROM human_edit WHERE meeting_id=?1",
                "DELETE FROM meeting_summary WHERE meeting_id=?1",
                "DELETE FROM job WHERE meeting_id=?1",
                "DELETE FROM meeting WHERE id=?1",
                "INSERT INTO deleted_recording(id) VALUES(?1)",
            ] { tx.execute(sql, [&meeting])?; }
        }
        tx.commit()?;
        self.clean_deleted_recordings()
    }

    pub(super) fn clean_deleted_recordings(&self) -> Result<()> {
        let mut query = self.db.prepare("SELECT id FROM deleted_recording")?;
        let ids = query
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<Result<Vec<_>, _>>()?;
        for id in ids {
            ensure!(
                uuid::Uuid::parse_str(&id)?.to_string() == id,
                "invalid recording ID"
            );
            match std::fs::remove_dir_all(self.root.join("raw").join(&id)) {
                Ok(()) => (),
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => (),
                Err(e) => return Err(e.into()),
            }
            self.db
                .execute("DELETE FROM deleted_recording WHERE id=?1", [id])?;
        }
        Ok(())
    }
}

#[test]
fn batch_deletion_rolls_back_if_any_recording_is_busy() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let s = Store::open(temp.path())?;
    let a = s.create_meeting("first")?;
    let b = s.create_meeting("second")?;
    let ids = [
        s.session_for_meeting(&a)?.unwrap().id,
        s.session_for_meeting(&b)?.unwrap().id,
    ];
    s.db.execute(
        "UPDATE meeting SET capture_state='recording' WHERE id=?1",
        [&b],
    )?;
    assert!(s.delete_local_sessions(&ids).is_err());
    assert_eq!(s.list_sessions()?.len(), 2);
    assert!(s.root.join("raw").join(a.as_str()).is_dir());
    s.db.execute(
        "UPDATE meeting SET capture_state='finished' WHERE id=?1",
        [&b],
    )?;
    s.delete_local_sessions(&ids)?;
    assert!(s.list_sessions()?.is_empty());
    assert!(!s.root.join("raw").join(a.as_str()).exists());
    Ok(())
}
