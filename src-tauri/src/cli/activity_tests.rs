//! Spec 0140 P2 acceptance: the CLI writes activities, cards and status.
use super::activity::edit_board;
use super::paths::Paths;
use super::tests::{fixture, Fixture};
use serde_json::Value;

fn ready() -> Fixture {
    let f = fixture();
    // The shared fixture's board predates validation; start from an empty one.
    std::fs::remove_file(format!("{}/.coxinha/board.json", f.vault)).unwrap();
    f
}

fn cards_of<'a>(board: &'a Value, area: &str) -> Vec<&'a Value> {
    board["areas"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["label"] == area)
        .map(|a| a["activities"].as_array().unwrap().iter().collect())
        .unwrap_or_default()
}

#[test]
fn add_creates_the_note_the_card_in_its_area_and_the_status() {
    let f = ready();
    let added = f
        .run(&[
            "activity",
            "add",
            "Fix release build",
            "--area",
            "Coxinha",
            "--body",
            "Libs moved.",
            "--status",
            "working",
            "--agent",
            "opus",
            "--thread",
            "t3-thread://v2/env/mcp:1",
            "--thread-title",
            "Release build",
        ])
        .unwrap();
    let id = added["id"].as_str().unwrap();
    let note = std::fs::read_to_string(format!("{}/{}", f.vault, added["path"].as_str().unwrap()))
        .unwrap();
    assert!(note.contains("# Fix release build") && note.contains("Libs moved."));
    let board = f.run(&["board"]).unwrap();
    let cards = cards_of(&board, "Coxinha");
    assert_eq!(cards.len(), 1);
    assert_eq!(cards[0]["id"], id);
    assert_eq!(cards[0]["title"], "Fix release build");
    assert_eq!(cards[0]["status"]["status"], "working");
    assert_eq!(cards[0]["status"]["agent"], "opus");
    let listed = f.run(&["activities", "--query", "release"]).unwrap();
    assert_eq!(
        listed["activities"][0]["status"]["threadTitle"],
        "Release build"
    );
}

#[test]
fn set_updates_moves_and_refuses_bad_values_without_writing() {
    let f = ready();
    let id = f
        .run(&["activity", "add", "Review PR", "--area", "Doing"])
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    f.run(&[
        "activity",
        "set",
        &id,
        "--status",
        "waiting",
        "--pr",
        "https://github.com/o/r/pull/49",
    ])
    .unwrap();
    f.run(&[
        "activity",
        "set",
        &id,
        "--area",
        "Waiting on you",
        "--note",
        "approve merge order",
    ])
    .unwrap();
    let board = f.run(&["board"]).unwrap();
    assert!(cards_of(&board, "Doing").is_empty());
    let moved = cards_of(&board, "Waiting on you");
    assert_eq!(moved[0]["status"]["status"], "waiting");
    assert_eq!(moved[0]["status"]["pr"], "https://github.com/o/r/pull/49");
    assert_eq!(moved[0]["status"]["note"], "approve merge order");

    for bad in [
        vec!["--status", "maybe"],
        vec!["--thread", "https://evil.example"],
        vec!["--pr", "file:///etc/passwd"],
    ] {
        let mut raw = vec!["activity", "set", id.as_str()];
        raw.extend(bad);
        assert!(f.run(&raw).is_err());
    }
    let after = f.run(&["board"]).unwrap();
    assert_eq!(
        cards_of(&after, "Waiting on you")[0]["status"]["status"],
        "waiting"
    );
    // A bad flag on add leaves no note behind.
    assert!(f
        .run(&["activity", "add", "Ghost", "--status", "nope"])
        .is_err());
    assert_eq!(
        f.run(&["activities", "--query", "ghost"]).unwrap()["count"],
        0
    );
}

#[test]
fn clear_removes_only_the_status() {
    let f = ready();
    let id = f
        .run(&["activity", "add", "Write ADR", "--status", "todo"])
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_string();
    f.run(&["activity", "clear", &id]).unwrap();
    let board = f.run(&["board"]).unwrap();
    let card = &board["outsideAreas"][0];
    assert_eq!(card["id"], id.as_str());
    assert!(card["status"].is_null());
    assert!(f.run(&["activity", "clear", "not-an-activity"]).is_err());
}

#[test]
fn a_concurrent_board_save_is_retried_without_a_duplicate_card() {
    let f = ready();
    let paths = Paths {
        vault: f.vault.clone().into(),
        data: f.data.clone().into(),
    };
    let mut calls = 0;
    edit_board(&paths, |board| {
        calls += 1;
        if calls == 1 {
            // Another writer (the app) saves between our read and our save.
            let other = crate::board::read(&paths.vault.join(".coxinha/board.json")).unwrap();
            crate::board::save(&paths.vault, other).unwrap();
        }
        super::placement::area(board, "Coxinha")
    })
    .unwrap();
    assert_eq!(calls, 2);
    let saved = crate::board::read(&paths.vault.join(".coxinha/board.json")).unwrap();
    assert_eq!(saved.items.iter().filter(|i| i.kind == "area").count(), 1);
    assert_eq!(saved.revision, 2);
}
