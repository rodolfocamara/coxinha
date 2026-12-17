use super::run;
use coxinha_core::{
    capture::{Recording, Track},
    store::{retention, Store},
};

fn cli(
    data: &std::path::Path,
    vault: &std::path::Path,
    raw: &[&str],
) -> Result<serde_json::Value, String> {
    let mut all: Vec<String> = raw.iter().map(|s| s.to_string()).collect();
    for (flag, value) in [("--vault", vault), ("--data", data)] {
        all.push(flag.into());
        all.push(value.display().to_string());
    }
    run(&all)
}

#[test]
fn audio_and_keep_work_while_the_app_holds_the_library() {
    let temp = tempfile::tempdir().unwrap();
    let (data, vault) = (temp.path().join("data"), temp.path().join("vault"));
    let library = data.join("meeting-library");
    let store = Store::open(&library).unwrap();
    let meeting = store.create_meeting("Migration").unwrap();
    let mut capture = Recording::start(&store, &meeting, "fake-mic", "fake-output").unwrap();
    for at in [1, 50_000_000] {
        capture.write_block(Track::Mic, &[1; 2400], at).unwrap();
        capture.write_block(Track::Output, &[2; 2400], at).unwrap();
    }
    capture.finish(&store, false).unwrap();
    let session: String = rusqlite::Connection::open(library.join("meetings.db"))
        .unwrap()
        .query_row(
            "SELECT id FROM session WHERE meeting_id=?1",
            [&meeting],
            |r| r.get(0),
        )
        .unwrap();

    let audio = cli(&data, &vault, &["audio", &session]).unwrap();
    assert_eq!(audio["recording"], meeting.as_str());
    let tracks = audio["tracks"].as_array().unwrap();
    assert_eq!(tracks.len(), 2);
    assert_eq!(tracks[0]["track"], "mic");
    assert_eq!(tracks[1]["track"], "output");
    assert_eq!(tracks[0]["exists"], true);
    assert_eq!(tracks[0]["durationMs"], 100);
    assert!(tracks[0]["path"].as_str().unwrap().ends_with("mic.wav"));
    assert_eq!(audio["retention"]["days"], 7);
    assert_eq!(audio["retention"]["keep"], false);
    assert!(
        audio["retention"]["removeAfter"].is_null(),
        "not processed yet"
    );

    let kept = cli(&data, &vault, &["keep-audio", &session]).unwrap();
    assert_eq!(kept["retention"]["keep"], true);
    assert!(retention::kept(&library, &meeting));
    let off = cli(&data, &vault, &["keep-audio", &session, "--off"]).unwrap();
    assert_eq!(off["retention"]["keep"], false);

    std::fs::write(
        data.join(crate::library::RETENTION_SETTINGS_FILE),
        br#"{"enabled":true,"days":30}"#,
    )
    .unwrap();
    std::fs::write(
        library.join("raw").join(&meeting).join("outputs").join(retention::STATE_FILE),
        br#"{"processedJob":"j","processedSeenAt":1764500000,"purgedAt":1765000000,"purgedBytes":10}"#,
    )
    .unwrap();
    let removed = cli(&data, &vault, &["audio", &session]).unwrap();
    assert_eq!(removed["retention"]["days"], 30);
    assert!(removed["retention"]["removedAt"].is_string());
    assert_eq!(
        cli(&data, &vault, &["keep-audio", &session]).unwrap_err(),
        retention::REMOVED
    );
    drop(store);
}

#[test]
fn a_meeting_without_a_recording_has_no_audio() {
    let temp = tempfile::tempdir().unwrap();
    let (data, vault) = (temp.path().join("data"), temp.path().join("vault"));
    drop(Store::open(data.join("meeting-library")).unwrap());
    let db = rusqlite::Connection::open(data.join("meeting-library/meetings.db")).unwrap();
    db.execute(
        "INSERT INTO session(id,title,status,origin,created_at) VALUES('s2','Retro','planned','manual','2026-11-01 09:00:00')",
        [],
    )
    .unwrap();
    assert!(cli(&data, &vault, &["audio", "s2"])
        .unwrap_err()
        .contains("no recording"));
    assert!(cli(&data, &vault, &["audio", "nope"]).is_err());
}
