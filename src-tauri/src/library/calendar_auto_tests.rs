use super::*;
use crate::db::Db;
use chrono::{DateTime, Utc};
use coxinha_core::store::session::SessionStatus;

fn at(hour: u32, minute: u32) -> DateTime<Utc> {
    chrono::NaiveDate::from_ymd_opt(2026, 11, 3)
        .unwrap()
        .and_hms_opt(hour, minute, 0)
        .unwrap()
        .and_utc()
}
fn event(id: &str, title: &str, from: (u32, u32), to: (u32, u32), people: &[&str]) -> Event {
    let attendees: Vec<_> = people
        .iter()
        .map(|name| json!({ "name": name, "email": format!("{}@example.com", name.to_lowercase().replace(' ', ".")) }))
        .collect();
    serde_json::from_value(json!({
        "id": id, "title": title,
        "startsAt": at(from.0, from.1).to_rfc3339(), "endsAt": at(to.0, to.1).to_rfc3339(),
        "cancelled": false, "allDay": false, "attendees": attendees,
        "organizer": { "name": "Otto Reis", "email": "otto.reis@example.com" },
        "isOrganizer": true,
    }))
    .unwrap()
}
fn recording(from: (u32, u32), to: (u32, u32)) -> Recording {
    Recording {
        session: "s1".into(),
        meeting: "m1".into(),
        title: "Meeting in Google Chrome".into(),
        start: at(from.0, from.1),
        end: at(to.0, to.1),
    }
}
fn said(minute: u64, text: &str) -> (u64, String, String) {
    (minute * 60_000, "output".into(), text.into())
}
fn agrees(event: &Event, lines: &[(u64, String, String)]) -> bool {
    let me = owner(std::slice::from_ref(event)).unwrap();
    conversation_agrees(&recording((9, 0), (12, 0)), event, &me, lines)
}

#[test]
fn only_the_automatic_title_may_be_replaced() {
    assert!(automatic_title("Meeting in Google Chrome"));
    assert!(automatic_title("Reunião no Zoom"));
    for chosen in [
        "Roadmap",
        "Meeting in",
        "Meeting with Ana",
        "Reunião no escritório",
        "Meeting in Google Chrome with Ana",
        "",
    ] {
        assert!(!automatic_title(chosen), "{chosen}");
    }
}

#[test]
fn two_terms_said_during_the_event_agree() {
    let e = event(
        "e",
        "Alinhamento orçamento",
        (10, 0),
        (11, 0),
        &["Júlia Prado", "Bruno Sá", "Otto Reis"],
    );
    assert!(agrees(
        &e,
        &[said(70, "oi Julia"), said(80, "valeu, Bruno!")]
    ));
    assert!(agrees(&e, &[said(70, "oi Júlia, sobre o ORCAMENTO")]));
    // One term, a generic word and the owner's own name are not enough.
    assert!(!agrees(
        &e,
        &[said(70, "Otto, Júlia, alinhamento, alinhamento")]
    ));
    // The names came up in another conversation of the same recording.
    assert!(!agrees(
        &e,
        &[said(10, "Júlia e Bruno"), said(175, "Bruno")]
    ));
    // Numbers are not terms.
    let years = event("y", "2026 2027", (10, 0), (11, 0), &["Ana", "Otto Reis"]);
    assert!(!agrees(&years, &[said(70, "de 2026 para 2027")]));
    // A name inside another word is not that name.
    assert!(!agrees(&e, &[said(70, "Brunoro e Juliana")]));
    assert!(!agrees(&e, &[]));
}

#[test]
fn a_one_to_one_needs_only_the_other_name() {
    let e = event("e", "1:1", (10, 0), (11, 0), &["Bruno Sá", "Otto Reis"]);
    assert!(agrees(&e, &[said(65, "fala, Bruno")]));
    assert!(!agrees(&e, &[said(65, "fala, Otto")]));
}

#[test]
fn the_agenda_must_point_to_one_event() {
    let main = event("main", "Roadmap", (10, 0), (11, 0), &["Bruno"]);
    let brief = event("brief", "Daily", (9, 0), (9, 30), &["Ana"]);
    let rival = event("rival", "Budget", (9, 0), (9, 45), &["Ana"]);
    let whole = recording((9, 0), (12, 0));
    assert!(agenda_agrees(&whole, &main, &[main.clone(), brief]));
    assert!(!agenda_agrees(&whole, &main, &[main.clone(), rival]));
    // Fifteen of sixty minutes: long enough to ask, not to link.
    let tail = recording((10, 45), (12, 0));
    assert!(!agenda_agrees(&tail, &main, std::slice::from_ref(&main)));
}

struct Fixture {
    _dir: tempfile::TempDir,
    data: std::path::PathBuf,
    library: Library,
    storage: Arc<Storage>,
    session: String,
    meeting: String,
}
/// A linked recording, as `link` leaves it, on a real library.
async fn linked() -> Fixture {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("notes")).unwrap();
    let storage = Arc::new(Storage::new(
        dir.path().into(),
        Arc::new(Db::open(&dir.path().join("index.db")).unwrap()),
    ));
    let data = dir.path().join("app");
    let store = Store::open(data.join("library")).unwrap();
    let session = store
        .create_session(&NewSession {
            title: "Meeting in Google Chrome".into(),
            starts_at: Some("2026-11-03T09:50:00Z".into()),
            ends_at: Some("2026-11-03T11:05:00Z".into()),
            status: SessionStatus::Completed,
        })
        .unwrap();
    let meeting = store
        .create_meeting_for_session(&session.id, "Meeting in Google Chrome")
        .unwrap();
    drop(store);
    let library = Library::open(data.join("library"), None).unwrap();
    library
        .set_participants(&meeting, json!([{ "name": "Guest", "email": null }]))
        .await
        .unwrap();
    let before = library
        .ask(Action::Session(SessionAction::Detail(session.id.clone())))
        .await
        .unwrap();
    let e = event("e", "Roadmap", (10, 0), (11, 0), &["Bruno"]);
    let mut decisions = Decisions::default();
    decisions.applied.insert(
        session.id.clone(),
        Linked {
            event: e.id.clone(),
            meeting: meeting.clone(),
            before: session_input(&before).unwrap(),
            after: named_after(&e, SessionStatus::Completed),
            added: plan::invitees(&e),
            written: true,
        },
    );
    crate::settings_file::save(&data.join(matching::DECISIONS), &decisions).unwrap();
    let linked = &decisions.applied[&session.id];
    assert!(write(&library, &storage, &session.id, linked)
        .await
        .unwrap());
    Fixture {
        _dir: dir,
        data,
        library,
        storage,
        session: session.id,
        meeting,
    }
}
impl Fixture {
    async fn detail(&self) -> Value {
        self.library
            .ask(Action::Session(SessionAction::Detail(self.session.clone())))
            .await
            .unwrap()
    }
    async fn people(&self) -> Value {
        self.library
            .ask(Action::ParticipantContext(self.meeting.clone()))
            .await
            .unwrap()
    }
    fn path(&self) -> std::path::PathBuf {
        self.data.join(matching::DECISIONS)
    }
    fn decisions(&self) -> Decisions {
        crate::settings_file::load(&self.path())
    }
}

#[tokio::test]
async fn undo_restores_what_the_link_replaced_and_is_remembered() {
    let f = linked().await;
    let after = f.detail().await;
    assert_eq!(after["title"], "Roadmap");
    assert_eq!(after["starts_at"], "2026-11-03T10:00:00Z");
    assert_eq!(f.people().await.as_array().unwrap().len(), 3);

    undo(&f.library, &f.storage, &f.path(), &f.session)
        .await
        .unwrap();
    let back = f.detail().await;
    assert_eq!(back["title"], "Meeting in Google Chrome");
    assert_eq!(back["starts_at"], "2026-11-03T09:50:00Z");
    assert_eq!(back["ends_at"], "2026-11-03T11:05:00Z");
    assert_eq!(
        f.people().await,
        json!([{ "name": "Guest", "email": null }])
    );
    let decisions = f.decisions();
    assert!(decisions.applied.is_empty());
    assert!(decisions
        .dismissed
        .contains(&matching::key(&f.session, "e")));
    assert!(undo(&f.library, &f.storage, &f.path(), &f.session)
        .await
        .is_err());
    f.library.shutdown().await.unwrap();
}

#[tokio::test]
async fn undo_keeps_a_title_the_owner_typed_after_the_link() {
    let f = linked().await;
    let mut input = session_input(&f.detail().await).unwrap();
    input.title = "Roadmap with the board".into();
    f.library
        .update_session(&f.storage, &f.session, input)
        .await
        .unwrap();
    undo(&f.library, &f.storage, &f.path(), &f.session)
        .await
        .unwrap();
    assert_eq!(f.detail().await["title"], "Roadmap with the board");
    assert_eq!(f.people().await.as_array().unwrap().len(), 1);
    f.library.shutdown().await.unwrap();
}

/// A processed recording that said `texts` one minute apart from 10:00.
fn processed(root: &Path, texts: &[&str]) -> (String, String) {
    let store = Store::open(root).unwrap();
    let title = "Meeting in Google Chrome";
    let session = store.create_session(&NewSession::manual(title)).unwrap();
    let meeting = store
        .create_meeting_for_session(&session.id, title)
        .unwrap();
    let job = store
        .enqueue(
            &meeting,
            "local-processing",
            &coxinha_core::jobs::JobInput {
                artifact_sha256: "a".repeat(64),
                config_sha256: "b".repeat(64),
                model_sha256: "c".repeat(64),
                engine_version: uuid::Uuid::new_v4().to_string(),
            },
        )
        .unwrap();
    drop(store);
    let segments: Vec<_> = texts
        .iter()
        .enumerate()
        .map(|(i, text)| {
            let start = i as u64 * 60_000;
            json!({ "id": format!("s{i}"), "track": "output", "start_ms": start,
                    "end_ms": start + 900, "text": text, "speaker": null })
        })
        .collect();
    let result = json!({ "segments": segments, "turns": [], "warnings": [] }).to_string();
    let db = rusqlite::Connection::open(root.join("meetings.db")).unwrap();
    db.execute("UPDATE job SET state='succeeded' WHERE id=?1", [&job])
        .unwrap();
    db.execute(
        "INSERT INTO processing_run(job_id,config_json,result_json) VALUES(?1,'{}',?2)",
        rusqlite::params![job, result],
    )
    .unwrap();
    (session.id, meeting)
}

#[tokio::test]
async fn a_pass_links_only_what_the_conversation_confirms_and_never_twice() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("notes")).unwrap();
    let storage = Arc::new(Storage::new(
        dir.path().into(),
        Arc::new(Db::open(&dir.path().join("index.db")).unwrap()),
    ));
    let data = dir.path().join("app");
    let root = data.join("library");
    let (agreed, agreed_meeting) = processed(&root, &["Oi, Bruno", "sobre o roadmap"]);
    let (silent, silent_meeting) = processed(&root, &["Alguém viu o jogo?"]);
    let library = Library::open(root, None).unwrap();
    let events = [event(
        "e",
        "Roadmap",
        (10, 0),
        (11, 0),
        &["Bruno Sá", "Ana Luz"],
    )];
    let recordings = || {
        [(&agreed, &agreed_meeting), (&silent, &silent_meeting)].map(|(session, meeting)| {
            Recording {
                session: session.clone(),
                meeting: meeting.clone(),
                ..recording((10, 0), (11, 0))
            }
        })
    };
    let title = |id: String| {
        let library = &library;
        async move {
            let action = Action::Session(SessionAction::Detail(id));
            library.ask(action).await.unwrap()["title"].clone()
        }
    };
    let mut seen = recordings();
    link(&library, &storage, &data, &events, &mut seen)
        .await
        .unwrap();
    // The caller proposes from this list: a linked one asks nothing more.
    assert_eq!(seen[0].title, "Roadmap");
    assert_eq!(title(agreed.clone()).await, "Roadmap");
    assert_eq!(title(silent.clone()).await, "Meeting in Google Chrome");

    // The owner types the old title back: the link is not made again.
    let retitle = |title: &str| NewSession {
        title: title.into(),
        ..named_after(&events[0], SessionStatus::Planned)
    };
    library
        .update_session(&storage, &agreed, retitle("Meeting in Google Chrome"))
        .await
        .unwrap();
    link(&library, &storage, &data, &events, &mut recordings())
        .await
        .unwrap();
    assert_eq!(title(agreed.clone()).await, "Meeting in Google Chrome");
    let saved: Decisions = crate::settings_file::load(&data.join(matching::DECISIONS));
    assert!(saved.applied[&agreed].written);

    undo(&library, &storage, &data.join(matching::DECISIONS), &agreed)
        .await
        .unwrap();
    link(&library, &storage, &data, &events, &mut recordings())
        .await
        .unwrap();
    assert_eq!(title(agreed.clone()).await, "Meeting in Google Chrome");
    library.shutdown().await.unwrap();
}

#[tokio::test]
async fn an_edit_made_before_the_write_wins() {
    let f = linked().await;
    let mut linked = f.decisions().applied[&f.session].clone();
    linked.after.title = "Another event".into();
    // `before` still says "Meeting in Google Chrome"; the session moved on.
    assert!(!write(&f.library, &f.storage, &f.session, &linked)
        .await
        .unwrap());
    assert_eq!(f.detail().await["title"], "Roadmap");
    f.library.shutdown().await.unwrap();
}

#[tokio::test]
async fn undo_keeps_the_time_and_the_people_the_owner_changed_after_the_link() {
    let f = linked().await;
    let mut input = session_input(&f.detail().await).unwrap();
    input.ends_at = Some("2026-11-03T11:30:00Z".into());
    f.library
        .update_session(&f.storage, &f.session, input)
        .await
        .unwrap();
    let mut people = f.people().await;
    let extra = json!({ "name": "Carla", "email": null });
    let rows = people.as_array_mut().unwrap();
    let bruno = rows.iter_mut().find(|p| p["name"] == "Bruno").unwrap();
    bruno["name"] = json!("Bruno Sá");
    let renamed = bruno.clone();
    rows.push(extra.clone());
    f.library
        .set_participants(&f.meeting, people)
        .await
        .unwrap();
    undo(&f.library, &f.storage, &f.path(), &f.session)
        .await
        .unwrap();
    let back = f.detail().await;
    assert_eq!(back["title"], "Meeting in Google Chrome");
    assert_eq!(back["ends_at"], "2026-11-03T11:30:00Z");
    assert_eq!(
        f.people().await,
        json!([{ "name": "Guest", "email": null }, renamed, extra])
    );
    f.library.shutdown().await.unwrap();
}

/// The question was on screen when the pass linked the recording.
#[tokio::test]
async fn an_answer_given_after_the_link_wins() {
    let e = event("e", "Roadmap", (10, 0), (11, 0), &["Bruno"]);
    let other = event("o", "Budget", (10, 0), (11, 0), &["Carla"]);

    let f = linked().await;
    matching::resolve(&f.library, &f.storage, &f.path(), &f.session, "e", None)
        .await
        .unwrap();
    assert_eq!(f.detail().await["title"], "Meeting in Google Chrome");
    assert!(f.decisions().applied.is_empty());
    f.library.shutdown().await.unwrap();

    let f = linked().await;
    matching::resolve(&f.library, &f.storage, &f.path(), &f.session, "e", Some(&e))
        .await
        .unwrap();
    assert_eq!(f.detail().await["title"], "Roadmap");
    assert!(f.decisions().applied.is_empty());
    f.library.shutdown().await.unwrap();

    let f = linked().await;
    matching::resolve(
        &f.library,
        &f.storage,
        &f.path(),
        &f.session,
        "o",
        Some(&other),
    )
    .await
    .unwrap();
    assert_eq!(f.detail().await["title"], "Budget");
    assert!(f.decisions().applied.is_empty());
    let people = f.people().await.to_string();
    assert!(
        people.contains("Carla") && !people.contains("Bruno"),
        "{people}"
    );
    f.library.shutdown().await.unwrap();
}

#[tokio::test]
async fn a_failed_or_interrupted_link_leaves_the_recording_as_it_was() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir(dir.path().join("notes")).unwrap();
    let storage = Arc::new(Storage::new(
        dir.path().into(),
        Arc::new(Db::open(&dir.path().join("index.db")).unwrap()),
    ));
    let data = dir.path().join("app");
    let root = data.join("library");
    let (session, meeting) = processed(&root, &["Oi, Bruno", "sobre o roadmap"]);
    let library = Library::open(root, None).unwrap();
    let path = data.join(matching::DECISIONS);
    let recordings = || {
        [Recording {
            session: session.clone(),
            meeting: meeting.clone(),
            ..recording((10, 0), (11, 0))
        }]
    };
    let detail = || library.ask(Action::Session(SessionAction::Detail(session.clone())));
    // The library refuses a name this long, after the title was written.
    let long = "x".repeat(600);
    let broken = [event(
        "b",
        "Roadmap",
        (10, 0),
        (11, 0),
        &["Bruno Sá", &long],
    )];
    link(&library, &storage, &data, &broken, &mut recordings())
        .await
        .unwrap();
    let after = detail().await.unwrap();
    assert_eq!(after["title"], "Meeting in Google Chrome");
    assert!(after["starts_at"].is_null());
    let decisions: Decisions = crate::settings_file::load(&path);
    assert!(decisions.applied.is_empty());

    // Closed between the saved decision and the write: the next pass links it.
    let events = [event("e", "Roadmap", (10, 0), (11, 0), &["Bruno Sá"])];
    let mut decisions = Decisions::default();
    decisions.applied.insert(
        session.clone(),
        Linked {
            event: "e".into(),
            meeting: meeting.clone(),
            before: session_input(&after).unwrap(),
            after: named_after(&events[0], SessionStatus::Planned),
            added: vec![],
            written: false,
        },
    );
    crate::settings_file::save(&path, &decisions).unwrap();

    // Without the owner's own name there is no telling evidence apart.
    let mut anonymous = events.clone();
    anonymous[0].is_organizer = false;
    link(&library, &storage, &data, &anonymous, &mut recordings())
        .await
        .unwrap();
    assert_eq!(detail().await.unwrap()["title"], "Meeting in Google Chrome");

    link(&library, &storage, &data, &events, &mut recordings())
        .await
        .unwrap();
    assert_eq!(detail().await.unwrap()["title"], "Roadmap");
    library.shutdown().await.unwrap();
}

/// Closed after the title was written, before or after the invitees were.
#[tokio::test]
async fn a_link_interrupted_after_the_title_is_finished_and_keeps_its_undo() {
    for invitees_saved in [false, true] {
        let f = linked().await;
        let mut decisions = f.decisions();
        let link_now = decisions.applied.get_mut(&f.session).unwrap();
        link_now.written = false;
        let added = link_now.added.clone();
        crate::settings_file::save(&f.path(), &decisions).unwrap();
        if !invitees_saved {
            let people = SessionAction::RemovePeople(f.meeting.clone(), added);
            f.library.ask(Action::Session(people)).await.unwrap();
        }
        link(&f.library, &f.storage, &f.data, &[], &mut [])
            .await
            .unwrap();
        assert_eq!(f.people().await.as_array().unwrap().len(), 3);
        assert!(f.decisions().applied[&f.session].written);
        undo(&f.library, &f.storage, &f.path(), &f.session)
            .await
            .unwrap();
        assert_eq!(f.detail().await["title"], "Meeting in Google Chrome");
        assert_eq!(f.people().await.as_array().unwrap().len(), 1);
        f.library.shutdown().await.unwrap();
    }
}

/// Closed before the mark, and the owner typed the old title back.
#[tokio::test]
async fn an_unmarked_link_the_owner_renamed_keeps_its_undo() {
    let f = linked().await;
    let mut decisions = f.decisions();
    decisions.applied.get_mut(&f.session).unwrap().written = false;
    crate::settings_file::save(&f.path(), &decisions).unwrap();
    let mut input = session_input(&f.detail().await).unwrap();
    input.title = "Meeting in Google Chrome".into();
    f.library
        .update_session(&f.storage, &f.session, input)
        .await
        .unwrap();
    link(&f.library, &f.storage, &f.data, &[], &mut [])
        .await
        .unwrap();
    assert!(f.decisions().applied[&f.session].written);
    assert_eq!(f.detail().await["title"], "Meeting in Google Chrome");

    // A recording deleted meanwhile does not stop the next passes.
    let mut decisions = f.decisions();
    let gone = decisions.applied.remove(&f.session).unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    decisions.applied.insert(
        id,
        Linked {
            written: false,
            ..gone
        },
    );
    crate::settings_file::save(&f.path(), &decisions).unwrap();
    link(&f.library, &f.storage, &f.data, &[], &mut [])
        .await
        .unwrap();
    assert!(f.decisions().applied.is_empty());
    f.library.shutdown().await.unwrap();
}
