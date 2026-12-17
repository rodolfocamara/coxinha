//! `activity add|set|clear` and `board` (spec 0140): the assistant puts
//! activities on the board and says who works on each one. Notes go through
//! the app's storage, cards through the board's lock and revision check, and
//! the status into the Memory layer (ADR 0028).
use super::{args::Args, data, paths::Paths, placement, write};
use crate::board::{self, Board};
use crate::board_agents::{self, AgentEntry};
use serde_json::{json, Value};
use std::sync::Arc;

pub fn run(paths: &Paths, args: &Args) -> Result<Value, String> {
    match args.arg(0, "add, set or clear")? {
        "add" => add(paths, args),
        "set" => set(paths, args),
        "clear" => {
            let id = args.arg(1, "activity id")?;
            write::activity(paths, id)?;
            board_agents::update(&paths.vault, |entries| {
                entries.remove(id);
                Ok(())
            })?;
            Ok(json!({ "id": id, "status": null }))
        }
        other => Err(format!(
            "unknown activity command {other}; use add, set or clear"
        )),
    }
}

fn add(paths: &Paths, args: &Args) -> Result<Value, String> {
    let title = args.arg(1, "title")?.trim();
    if title.is_empty() || title.contains('\n') {
        return Err("title must be one non-empty line".into());
    }
    // Checked before anything is written, so a bad flag leaves no note behind.
    let entry = entry(args, None)?;
    let body = args.flag("body").unwrap_or_default();
    let content = format!("# {title}\n\n{body}\n");
    let db = crate::db::Db::open(&paths.index_db()).map_err(|e| e.to_string())?;
    let storage = crate::storage::Storage::new(paths.vault.clone(), Arc::new(db));
    let note = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?
        .block_on(storage.create_note(title, &content))
        .map_err(|e| e.to_string())?;
    let note_id = note.id.to_string();
    let area = args.flag("area");
    let card = edit_board(paths, |board| {
        placement::add_card(board, &note_id, &note.path, area)
    })?;
    if let Some(entry) = entry {
        board_agents::update(&paths.vault, |entries| {
            entries.insert(note_id.clone(), entry);
            Ok(())
        })?;
    }
    Ok(json!({ "id": note_id, "title": title, "path": note.path, "cardId": card, "area": area }))
}

fn set(paths: &Paths, args: &Args) -> Result<Value, String> {
    let id = args.arg(1, "activity id")?;
    let note = write::activity(paths, id)?;
    let existing = board_agents::load(&paths.vault)?.entries.remove(id);
    if let Some(entry) = entry(args, existing)? {
        board_agents::update(&paths.vault, |entries| {
            entries.insert(id.to_string(), entry);
            Ok(())
        })?;
    }
    if let Some(area) = args.flag("area") {
        edit_board(paths, |board| {
            placement::move_card(board, id, &note.path, area)
        })?;
    }
    Ok(json!({ "id": id, "status": board_agents::load(&paths.vault)?.entries.get(id) }))
}

/// The status entry from the flags over `base`; None when no flag is given
/// and there is no entry to keep.
fn entry(args: &Args, base: Option<AgentEntry>) -> Result<Option<AgentEntry>, String> {
    let fields = ["status", "agent", "thread", "thread-title", "pr", "note"];
    if !fields.iter().any(|f| args.flag(f).is_some()) {
        return Ok(base);
    }
    let mut entry = base.unwrap_or_else(|| AgentEntry {
        status: "todo".into(),
        ..Default::default()
    });
    let text = |name: &str| args.flag(name).map(|v| v.trim().to_string());
    // An empty value clears the field.
    let field = |current: &mut Option<String>, name: &str| {
        if let Some(value) = text(name) {
            *current = (!value.is_empty()).then_some(value);
        }
    };
    if let Some(status) = text("status") {
        entry.status = status;
    }
    field(&mut entry.agent, "agent");
    field(&mut entry.thread, "thread");
    field(&mut entry.thread_title, "thread-title");
    field(&mut entry.pr, "pr");
    field(&mut entry.note, "note");
    entry.updated_at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true);
    board_agents::validate(&entry)?;
    Ok(Some(entry))
}

/// Applies `change` to the saved board; a concurrent save is retried once
/// against the fresh board, so the card is never added twice.
pub(super) fn edit_board<T>(
    paths: &Paths,
    mut change: impl FnMut(&mut Board) -> T,
) -> Result<T, String> {
    let file = paths.vault.join(".coxinha/board.json");
    let mut last = String::new();
    for _ in 0..2 {
        let mut board = board::read(&file)?;
        let result = change(&mut board);
        match board::save(&paths.vault, board) {
            Ok(_) => return Ok(result),
            Err(e) if e.contains("conflict") => last = e,
            Err(e) => return Err(e),
        }
    }
    Err(last)
}

/// Areas with their activities and status, for the assistant to read back.
pub fn board(paths: &Paths) -> Result<Value, String> {
    let saved = board::read(&paths.vault.join(".coxinha/board.json"))?;
    let status = board_agents::load(&paths.vault)?;
    let notes = data::notes(paths)?;
    let card = |item: &board::Item| {
        let id = item.note_id.clone().or_else(|| {
            notes
                .iter()
                .find(|n| Some(&n.path) == item.note_path.as_ref())
                .map(|n| n.id.clone())
        });
        let title = id
            .as_ref()
            .and_then(|id| notes.iter().find(|n| &n.id == id))
            .map(|n| n.title.clone());
        json!({
            "id": id,
            "title": title,
            "progress": item.progress,
            "status": id.as_ref().and_then(|id| status.entries.get(id)),
        })
    };
    let cards = |parent: Option<&str>| -> Vec<Value> {
        saved
            .items
            .iter()
            .filter(|i| i.kind == "card" && i.parent_id.as_deref() == parent)
            .map(card)
            .collect()
    };
    let areas: Vec<Value> = saved
        .items
        .iter()
        .filter(|i| i.kind == "area")
        .map(|a| json!({ "id": a.id, "label": a.label, "activities": cards(Some(&a.id)) }))
        .collect();
    Ok(json!({ "areas": areas, "outsideAreas": cards(None) }))
}

/// The status entry of each listed activity, for `activities`.
pub fn status_of(paths: &Paths) -> std::collections::BTreeMap<String, AgentEntry> {
    board_agents::load(&paths.vault)
        .map(|s| s.entries)
        .unwrap_or_default()
}
