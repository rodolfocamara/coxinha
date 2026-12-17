use crate::store::Store;
use anyhow::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrphanReport {
    pub meeting: String,
    /// `None` when raw recovery succeeded; otherwise raw files were left for explicit recovery.
    pub error: Option<String>,
}

impl Store {
    /// Hold the same writer lock throughout repair, including the state update.
    /// A failed raw recovery still releases the row; manifest and audio stay untouched.
    pub fn reconcile_orphan_captures(&self) -> Result<Vec<OrphanReport>> {
        #[cfg(target_os = "linux")]
        let Some(_guard) = super::writer_lock(&self.root)?
        else {
            return Ok(Vec::new());
        };
        let ids = self
            .db
            .prepare("SELECT id FROM meeting WHERE capture_state='recording' ORDER BY rowid")?
            .query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        ids.into_iter()
            .map(|meeting| {
                let error = self.recover_unlocked(&meeting).err().map(|e| format!("{e:#}"));
                if error.is_some() {
                    self.db.execute(
                        "UPDATE meeting SET capture_state='interrupted' WHERE id=?1 AND capture_state='recording'",
                        [&meeting],
                    )?;
                }
                Ok(OrphanReport { meeting, error })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "reconcile_tests.rs"]
mod tests;
