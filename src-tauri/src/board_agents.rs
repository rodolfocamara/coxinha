//! The assistant's status per activity (spec 0140, ADR 0028). Memory layer:
//! it never enters a note or `board.json`, and the owner can clear any entry.
use crate::storage::Storage;
use serde::{Deserialize, Serialize};
use specta::Type;
use std::{
    collections::BTreeMap,
    fs::{self, OpenOptions},
    io::Write,
    path::{Path, PathBuf},
    sync::Arc,
};

pub(crate) const STATUSES: [&str; 5] = ["todo", "working", "waiting", "blocked", "done"];
const THREAD_SCHEMES: [&str; 2] = ["t3-thread://", "t3code://"];
const MAX_ENTRIES: usize = 5000;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AgentEntry {
    pub status: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub agent: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thread_title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub note: Option<String>,
    pub updated_at: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, Type)]
#[serde(deny_unknown_fields)]
pub struct AgentStatus {
    pub version: u32,
    pub revision: u32,
    pub entries: BTreeMap<String, AgentEntry>,
}

fn dir(vault: &Path) -> PathBuf {
    vault.join(".coxinha/memory")
}

pub(crate) fn is_thread_link(url: &str) -> bool {
    THREAD_SCHEMES.iter().any(|s| url.starts_with(s)) && url.len() <= 500
}

pub(crate) fn is_web_link(url: &str) -> bool {
    url.starts_with("https://") && url.len() <= 500 && !url.contains(char::is_whitespace)
}

fn short(value: &Option<String>, max: usize) -> bool {
    value
        .as_ref()
        .is_none_or(|v| v.chars().count() <= max && !v.contains('\n'))
}

pub(crate) fn validate(entry: &AgentEntry) -> Result<(), String> {
    if !STATUSES.contains(&entry.status.as_str()) {
        return Err(format!(
            "unknown status {}; use {}",
            entry.status,
            STATUSES.join(", ")
        ));
    }
    if !entry.thread.as_deref().is_none_or(is_thread_link) {
        return Err("thread must be a t3-thread:// or t3code:// link".into());
    }
    if !entry.pr.as_deref().is_none_or(is_web_link) {
        return Err("pr must be an https:// link".into());
    }
    if !short(&entry.agent, 60) || !short(&entry.thread_title, 200) || !short(&entry.note, 200) {
        return Err("agent up to 60 characters; thread title and note up to 200, one line".into());
    }
    Ok(())
}

pub(crate) fn load(vault: &Path) -> Result<AgentStatus, String> {
    match fs::read(dir(vault).join("agents.json")) {
        Ok(bytes) => {
            if bytes.len() > 4_000_000 {
                return Err("agent status too large".into());
            }
            let status: AgentStatus =
                serde_json::from_slice(&bytes).map_err(|_| "invalid agent status JSON")?;
            if status.version != 1 || status.entries.len() > MAX_ENTRIES {
                return Err("unsupported agent status".into());
            }
            status.entries.values().try_for_each(validate)?;
            Ok(status)
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(AgentStatus {
            version: 1,
            ..Default::default()
        }),
        Err(_) => Err("cannot read agent status".into()),
    }
}

/// Applies `change` under the lock and replaces the file atomically.
pub(crate) fn update(
    vault: &Path,
    change: impl FnOnce(&mut BTreeMap<String, AgentEntry>) -> Result<(), String>,
) -> Result<AgentStatus, String> {
    let dir = dir(vault);
    fs::create_dir_all(&dir).map_err(|_| "cannot create memory directory")?;
    let lock = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.join("agents.lock"))
        .map_err(|_| "cannot open agent status lock")?;
    lock.lock().map_err(|_| "cannot lock agent status")?;
    let mut status = load(vault)?;
    change(&mut status.entries)?;
    status.entries.values().try_for_each(validate)?;
    if status.entries.len() > MAX_ENTRIES {
        return Err("too many agent status entries".into());
    }
    status.version = 1;
    status.revision = status.revision.checked_add(1).ok_or("revision exhausted")?;
    let bytes = serde_json::to_vec_pretty(&status).map_err(|_| "cannot encode agent status")?;
    let mut tmp = tempfile::NamedTempFile::new_in(&dir).map_err(|_| "cannot write agent status")?;
    tmp.write_all(&bytes)
        .and_then(|_| tmp.as_file().sync_all())
        .map_err(|_| "cannot sync agent status")?;
    tmp.persist(dir.join("agents.json"))
        .map_err(|_| "cannot replace agent status")?;
    Ok(status)
}

#[derive(Serialize, Type)]
pub struct Revisions {
    pub board: u32,
    pub agents: u32,
}

#[tauri::command]
#[specta::specta]
pub fn board_agents_load(storage: tauri::State<'_, Arc<Storage>>) -> Result<AgentStatus, String> {
    load(storage.vault())
}

/// Spec 0140 P3: the owner clears a suggestion; the note and the card stay.
#[tauri::command]
#[specta::specta]
pub fn board_agents_clear(
    storage: tauri::State<'_, Arc<Storage>>,
    note_id: String,
) -> Result<AgentStatus, String> {
    update(storage.vault(), |entries| {
        entries.remove(&note_id);
        Ok(())
    })
}

/// Opens the thread or the PR of an entry, checking the scheme again.
#[tauri::command]
#[specta::specta]
pub fn board_agents_open(
    app: tauri::AppHandle,
    storage: tauri::State<'_, Arc<Storage>>,
    note_id: String,
    target: String,
) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let status = load(storage.vault())?;
    let entry = status.entries.get(&note_id).ok_or("no agent status")?;
    let url = match target.as_str() {
        "thread" => entry.thread.as_deref().filter(|u| is_thread_link(u)),
        "pr" => entry.pr.as_deref().filter(|u| is_web_link(u)),
        _ => None,
    }
    .ok_or("no link to open")?;
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "cannot open link".into())
}

/// Cheap change check for the open Workspace and Today (spec 0140 P3).
#[tauri::command]
#[specta::specta]
pub fn board_revisions(storage: tauri::State<'_, Arc<Storage>>) -> Result<Revisions, String> {
    let vault = storage.vault();
    Ok(Revisions {
        board: crate::board::read(&vault.join(".coxinha/board.json"))?.revision,
        agents: load(vault)?.revision,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(status: &str) -> AgentEntry {
        AgentEntry {
            status: status.into(),
            updated_at: "2026-12-05T10:00:00Z".into(),
            ..Default::default()
        }
    }

    #[test]
    fn writes_bump_the_revision_and_survive_a_reload() {
        let vault = tempfile::tempdir().unwrap();
        assert_eq!(load(vault.path()).unwrap().revision, 0);
        update(vault.path(), |e| {
            e.insert("n1".into(), entry("working"));
            Ok(())
        })
        .unwrap();
        let status = load(vault.path()).unwrap();
        assert_eq!(status.revision, 1);
        assert_eq!(status.entries["n1"].status, "working");
    }

    #[test]
    fn refuses_unknown_statuses_and_foreign_links() {
        let vault = tempfile::tempdir().unwrap();
        let bad = [
            entry("maybe"),
            AgentEntry {
                thread: Some("https://evil.example".into()),
                ..entry("todo")
            },
            AgentEntry {
                pr: Some("javascript:alert(1)".into()),
                ..entry("todo")
            },
            AgentEntry {
                note: Some("two\nlines".into()),
                ..entry("todo")
            },
        ];
        for value in bad {
            assert!(update(vault.path(), |e| {
                e.insert("n1".into(), value);
                Ok(())
            })
            .is_err());
        }
        assert_eq!(load(vault.path()).unwrap().revision, 0);
        let good = AgentEntry {
            thread: Some("t3-thread://v2/env/mcp:abc".into()),
            pr: Some("https://github.com/o/r/pull/1".into()),
            ..entry("waiting")
        };
        assert!(update(vault.path(), |e| {
            e.insert("n1".into(), good);
            Ok(())
        })
        .is_ok());
    }
}
