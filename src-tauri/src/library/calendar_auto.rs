//! Spec 0148: links a recording to its calendar event without a question when
//! the agenda and the conversation agree, and undoes that link.
use super::calendar_match::{self as matching, propose, same_title, Decisions, Linked, Recording};
use super::summaries::{SummaryAction, SummarySource};
use super::*;
use crate::auto_record::plan;
use crate::calendar::{Candidate, Event};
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

/// "Meeting in <app>", in any shipped locale: nobody chose that title.
fn automatic_title(title: &str) -> bool {
    rust_i18n::available_locales!().into_iter().any(|locale| {
        let prefix = rust_i18n::t!("autoRecord.title", locale = locale, app = "");
        let app = title.trim().strip_prefix(prefix.as_ref());
        !prefix.trim().is_empty() && app.is_some_and(|app| !app.is_empty())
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
        .filter(|w| w.chars().count() >= SHORTEST_TERM)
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
    owner: Option<&Candidate>,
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
    let me = owner.and_then(first_name);
    let others: Vec<_> = plan::invitees(event)
        .into_iter()
        .filter(|p| match (owner, &p.email) {
            (
                Some(Candidate {
                    email: Some(own), ..
                }),
                Some(email),
            ) => !own.eq_ignore_ascii_case(email),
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
    let owner = owner(events);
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
        if !conversation_agrees(recording, &event, owner.as_ref(), &source.lines) {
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
        let title = event.title.trim().to_owned();
        let linked = Linked {
            event: event.id.clone(),
            meeting: recording.meeting.clone(),
            title: title.clone(),
            before: session_input(&before)?,
            participants: serde_json::from_value(participants).unwrap_or_default(),
        };
        // Saved first: a link without its way back must not exist.
        decisions.applied.insert(recording.session.clone(), linked);
        crate::settings_file::save(&path, &decisions)?;
        if let Err(error) =
            matching::apply(library, storage, &recording.session, &before, &event).await
        {
            decisions.applied.remove(&recording.session);
            crate::settings_file::save(&path, &decisions)?;
            tracing::warn!("recording not linked to its event: {error}");
            continue;
        }
        recording.title = title;
    }
    Ok(())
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
    data: &Path,
    session: &str,
) -> Result<(), String> {
    let _pass = super::reconcile::PASS.lock().await;
    let path = data.join(matching::DECISIONS);
    let mut decisions: Decisions = crate::settings_file::load(&path);
    let Some(linked) = decisions.applied.get(session).cloned() else {
        return Err("this recording was not linked automatically".into());
    };
    let now = library
        .ask(Action::Session(SessionAction::Detail(session.to_owned())))
        .await?;
    if now["title"]
        .as_str()
        .is_some_and(|title| same_title(title, &linked.title))
    {
        let mut input = linked.before.clone();
        input.status = session_input(&now)?.status;
        library.update_session(storage, session, input).await?;
    }
    library
        .set_participants(&linked.meeting, json!(linked.participants))
        .await?;
    decisions
        .dismissed
        .insert(matching::key(session, &linked.event));
    decisions.applied.remove(session);
    crate::settings_file::save(&path, &decisions)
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
    let data = path.parent().ok_or("settings path has no parent")?;
    undo(&state, storage.inner(), data, &session_id).await
}

#[cfg(test)]
#[path = "calendar_auto_tests.rs"]
mod tests;
