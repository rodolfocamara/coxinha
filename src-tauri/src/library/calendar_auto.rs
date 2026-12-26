//! Spec 0148: links a recording to its calendar event without a question when
//! the agenda and the conversation agree, and undoes that link.
use super::calendar_match::{self as matching, named_after, propose, Decisions, Linked, Recording};
use super::summaries::{SummaryAction, SummarySource};
use super::*;
use crate::auto_record::plan;
use crate::calendar::{Candidate, Event};
use crate::call_detector::APP_NAMES;
use crate::cli::fold;
use crate::storage::Storage;
use chrono::Duration;
use coxinha_core::store::session::NewSession;
use sessions::SessionAction;
use std::collections::{BTreeSet, HashSet};
use std::path::Path;
use std::sync::{Arc, Mutex};

const MARGIN_MINUTES: i64 = 5;
const SHORTEST_TERM: usize = 4;
const ENOUGH_TERMS: usize = 2;
/// Words that name the kind of meeting, not this one (folded).
const GENERIC: &[&str] = &[
    "alinhamento",
    "alignment",
    "apresentacao",
    "call",
    "conversa",
    "daily",
    "encontro",
    "mensal",
    "meeting",
    "monthly",
    "online",
    "para",
    "presentation",
    "project",
    "projeto",
    "quinzenal",
    "reuniao",
    "semanal",
    "sobre",
    "status",
    "sync",
    "team",
    "time",
    "update",
    "weekly",
    "with",
];
/// Pairs whose finished transcript did not agree, so later passes skip them.
static REFUSED: Mutex<Option<HashSet<String>>> = Mutex::new(None);

/// "Meeting in <app>" with an app the detector names, in any shipped locale.
/// "Reunião no escritório" is a title somebody typed.
fn automatic_title(title: &str) -> bool {
    rust_i18n::available_locales!().into_iter().any(|locale| {
        let prefix = rust_i18n::t!("autoRecord.title", locale = locale, app = "");
        let app = title.trim().strip_prefix(prefix.as_ref());
        app.is_some_and(|app| APP_NAMES.contains(&app))
    })
}

/// The account's own address, from any event it organizes.
fn owner(events: &[Event]) -> Option<Candidate> {
    events
        .iter()
        .find(|e| e.is_organizer && e.organizer.is_some())
        .and_then(|e| e.organizer.clone())
}

fn words(text: &str) -> impl Iterator<Item = String> {
    fold(text)
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.chars().filter(|c| c.is_alphabetic()).count() >= SHORTEST_TERM)
        .map(str::to_owned)
        .collect::<Vec<_>>()
        .into_iter()
}
fn first_name(person: &Candidate) -> Option<String> {
    let first = person
        .name
        .split(|c: char| !c.is_alphanumeric())
        .find(|w| !w.is_empty())?;
    words(first).next()
}

/// Whether the words said around the event name its people or its subject.
fn conversation_agrees(
    recording: &Recording,
    event: &Event,
    owner: &Candidate,
    lines: &[(u64, String, String)],
) -> bool {
    let Some((start, end)) = matching::span(event) else {
        return false;
    };
    let margin = Duration::minutes(MARGIN_MINUTES);
    let said: HashSet<String> = lines
        .iter()
        .filter(|(ms, ..)| {
            let at = recording.start + Duration::milliseconds(*ms as i64);
            start - margin <= at && at <= end + margin
        })
        .flat_map(|(_, _, text)| words(text))
        .collect();
    let me = first_name(owner);
    let others: Vec<_> = plan::invitees(event)
        .into_iter()
        .filter(|p| match (&owner.email, &p.email) {
            (Some(own), Some(email)) => !own.eq_ignore_ascii_case(email),
            _ => first_name(p) != me,
        })
        .collect();
    let people: BTreeSet<_> = others
        .iter()
        .filter_map(first_name)
        .filter(|name| Some(name) != me.as_ref() && said.contains(name))
        .collect();
    if others.len() == 1 && !people.is_empty() {
        return true;
    }
    let mut terms = people;
    terms.extend(
        words(&event.title).filter(|w| {
            !GENERIC.contains(&w.as_str()) && Some(w) != me.as_ref() && said.contains(w)
        }),
    );
    terms.len() >= ENOUGH_TERMS
}

/// The agenda's half of the rule: one event holds the recording.
fn agenda_agrees(recording: &Recording, event: &Event, events: &[Event]) -> bool {
    let Some((start, end)) = matching::span(event) else {
        return false;
    };
    let overlap = matching::overlap(recording, event).unwrap_or_else(Duration::zero);
    overlap >= Duration::minutes(matching::ENOUGH_OVERLAP_MINUTES)
        && overlap * 2 >= end - start
        && !events
            .iter()
            .filter(|e| e.id != event.id && matching::qualifies(e))
            .filter_map(|e| matching::overlap(recording, e))
            .any(|other| other * 2 > overlap)
}

fn refused(key: &str) -> bool {
    let guard = REFUSED.lock().unwrap_or_else(|e| e.into_inner());
    guard.as_ref().is_some_and(|set| set.contains(key))
}
fn refuse(key: String) {
    let mut guard = REFUSED.lock().unwrap_or_else(|e| e.into_inner());
    guard.get_or_insert_with(HashSet::new).insert(key);
}

/// Links every recording the agenda and the conversation agree on, updating
/// `recordings` with the new titles. `reconcile` holds the pass lock.
pub(super) async fn link(
    library: &Library,
    storage: &Arc<Storage>,
    data: &Path,
    events: &[Event],
    recordings: &mut [Recording],
) -> Result<(), String> {
    let path = data.join(matching::DECISIONS);
    let mut decisions: Decisions = crate::settings_file::load(&path);
    resume(library, &path, &mut decisions).await?;
    // Without it the owner's own name could pass for evidence.
    let Some(owner) = owner(events) else {
        return Ok(());
    };
    let proposals: Vec<_> = propose(recordings, events, &decisions.dismissed)
        .into_iter()
        .filter(|(index, event)| {
            let recording = &recordings[*index];
            automatic_title(&recording.title)
                && !decisions.applied.contains_key(&recording.session)
                && !refused(&matching::key(&recording.session, &event.id))
                && agenda_agrees(recording, event, events)
        })
        .map(|(index, event)| (index, event.clone()))
        .collect();
    if proposals.is_empty() {
        return Ok(());
    }
    let sessions = library.session_list().await?;
    for (index, event) in proposals {
        let recording = &mut recordings[index];
        if plan::reusable_session(&sessions, &event).is_some() {
            continue;
        }
        let action = SummaryAction::Source(recording.meeting.clone());
        // Not processed yet: a later pass reads it.
        let Ok(source) = library.ask(Action::Summary(action)).await else {
            continue;
        };
        let source: SummarySource = serde_json::from_value(source).map_err(|e| e.to_string())?;
        if !conversation_agrees(recording, &event, &owner, &source.lines) {
            refuse(matching::key(&recording.session, &event.id));
            continue;
        }
        let before = library
            .ask(Action::Session(SessionAction::Detail(
                recording.session.clone(),
            )))
            .await?;
        // Renamed since the list was read: the owner's title wins.
        if before["title"].as_str() != Some(recording.title.as_str()) {
            continue;
        }
        let participants = library
            .ask(Action::ParticipantContext(recording.meeting.clone()))
            .await?;
        let before = session_input(&before)?;
        let after = named_after(&event, before.status);
        let existing: Vec<Candidate> =
            serde_json::from_value(participants).map_err(|e| e.to_string())?;
        let known = existing.len();
        let linked = Linked {
            event: event.id.clone(),
            meeting: recording.meeting.clone(),
            before,
            after,
            added: matching::merge(existing, plan::invitees(&event)).split_off(known),
            written: false,
        };
        // Saved first: a link without its way back must not exist.
        decisions
            .applied
            .insert(recording.session.clone(), linked.clone());
        crate::settings_file::save(&path, &decisions)?;
        match write(library, storage, &recording.session, &linked).await {
            Ok(true) => {
                recording.title = linked.after.title;
                if let Some(link) = decisions.applied.get_mut(&recording.session) {
                    link.written = true;
                }
                crate::settings_file::save(&path, &decisions)?;
            }
            Ok(false) => {
                decisions.applied.remove(&recording.session);
                crate::settings_file::save(&path, &decisions)?;
            }
            // Partly written and not reverted: the undo stays.
            Err(error) => tracing::warn!("recording half linked to its event: {error}"),
        }
    }
    Ok(())
}

/// Links the app closed on: forgotten when nothing was written, finished when
/// the title was, and left to the undo when the owner already changed them.
async fn resume(library: &Library, path: &Path, decisions: &mut Decisions) -> Result<(), String> {
    let open: Vec<_> = decisions
        .applied
        .iter()
        .filter(|(_, linked)| !linked.written)
        .map(|(session, linked)| (session.clone(), linked.clone()))
        .collect();
    for (session, linked) in open {
        let detail = SessionAction::Detail(session.clone());
        let now = match library.ask(Action::Session(detail)).await {
            Ok(now) => session_input(&now)?,
            // The owner deleted the recording: nothing to finish.
            Err(error) if error.contains("session not found") => {
                decisions.applied.remove(&session);
                crate::settings_file::save(path, decisions)?;
                continue;
            }
            Err(error) => return Err(error),
        };
        let same = |saved: &NewSession| {
            (&now.title, &now.starts_at, &now.ends_at)
                == (&saved.title, &saved.starts_at, &saved.ends_at)
        };
        if same(&linked.before) {
            decisions.applied.remove(&session);
        } else {
            if same(&linked.after) {
                let people = SessionAction::AddPeople(linked.meeting, linked.added);
                library.ask(Action::Session(people)).await?;
            }
            if let Some(link) = decisions.applied.get_mut(&session) {
                link.written = true;
            }
        }
        crate::settings_file::save(path, decisions)?;
    }
    Ok(())
}

/// Whether the link was written. An edit made meanwhile wins, and a failure
/// halfway puts the session back.
async fn write(
    library: &Library,
    storage: &Arc<Storage>,
    session: &str,
    linked: &Linked,
) -> Result<bool, String> {
    let (before, after) = (&linked.before, &linked.after);
    if !library
        .replace_session_if(storage, session, before.clone(), after.clone())
        .await?
    {
        return Ok(false);
    }
    let people = SessionAction::AddPeople(linked.meeting.clone(), linked.added.clone());
    let Err(error) = library.ask(Action::Session(people)).await else {
        return Ok(true);
    };
    tracing::warn!("invitees not saved: {error}");
    match library
        .replace_session_if(storage, session, after.clone(), before.clone())
        .await?
    {
        true => Ok(false),
        false => Err(error),
    }
}

/// The session's own values, as an update.
fn session_input(session: &Value) -> Result<NewSession, String> {
    let text = |key: &str| session[key].as_str().map(str::to_owned);
    Ok(NewSession {
        title: text("title").unwrap_or_default(),
        starts_at: text("starts_at"),
        ends_at: text("ends_at"),
        status: serde_json::from_value(session["status"].clone()).map_err(|e| e.to_string())?,
    })
}

/// Puts back what the link replaced and never links the pair again.
pub(super) async fn undo(
    library: &Library,
    storage: &Arc<Storage>,
    path: &Path,
    session: &str,
) -> Result<(), String> {
    let _pass = super::reconcile::PASS.lock().await;
    undo_held(library, storage, path, session).await
}

/// `undo` for a caller that holds the pass lock. What the owner changed after
/// the link stays.
pub(super) async fn undo_held(
    library: &Library,
    storage: &Arc<Storage>,
    path: &Path,
    session: &str,
) -> Result<(), String> {
    let mut decisions: Decisions = crate::settings_file::load(path);
    let Some(linked) = decisions.applied.get(session).cloned() else {
        return Err("this recording was not linked automatically".into());
    };
    let now = library
        .ask(Action::Session(SessionAction::Detail(session.to_owned())))
        .await?;
    let now = session_input(&now)?;
    let (before, after) = (linked.before, linked.after);
    let mut input = now.clone();
    if now.title == after.title {
        input.title = before.title;
    }
    if (&now.starts_at, &now.ends_at) == (&after.starts_at, &after.ends_at) {
        (input.starts_at, input.ends_at) = (before.starts_at, before.ends_at);
    }
    let people = SessionAction::RemovePeople(linked.meeting, linked.added);
    library.ask(Action::Session(people)).await?;
    if !library
        .replace_session_if(storage, session, now, input)
        .await?
    {
        return Err("the meeting changed during the undo".into());
    }
    decisions
        .dismissed
        .insert(matching::key(session, &linked.event));
    decisions.applied.remove(session);
    crate::settings_file::save(path, &decisions)
}

/// Sessions linked without a question, for the peek to offer the undo.
#[tauri::command]
#[specta::specta]
pub async fn library_automatic_links(app: tauri::AppHandle) -> Result<Vec<String>, String> {
    let path = crate::settings_file::app_file(&app, matching::DECISIONS)?;
    let decisions: Decisions = crate::settings_file::load(&path);
    Ok(decisions.applied.into_keys().collect())
}

#[tauri::command]
#[specta::specta]
pub async fn library_undo_automatic_link(
    app: tauri::AppHandle,
    state: State<'_, Library>,
    storage: State<'_, Arc<Storage>>,
    session_id: String,
) -> Result<(), String> {
    let path = crate::settings_file::app_file(&app, matching::DECISIONS)?;
    undo(&state, storage.inner(), &path, &session_id).await
}

#[cfg(test)]
#[path = "calendar_auto_tests.rs"]
mod tests;
