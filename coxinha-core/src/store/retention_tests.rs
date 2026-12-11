use super::*;
use crate::{
    capture::{Recording, Track},
    jobs::JobInput,
};

const POLICY: Policy = Policy {
    enabled: true,
    days: 7,
};
const T0: u64 = 1_764_500_000;

fn recorded(store: &Store) -> String {
    let id = store.create_meeting("retention").unwrap();
    let mut capture = Recording::start(store, &id, "fake-mic", "fake-output").unwrap();
    capture.write_block(Track::Mic, &[1; 2400], 1).unwrap();
    capture.write_block(Track::Output, &[2; 2400], 1).unwrap();
    capture.finish(store, false).unwrap();
    id
}

fn job(store: &Store, meeting: &str, engine: &str, outcome: Option<Option<&str>>) -> String {
    let id = store
        .enqueue(
            meeting,
            "local-processing",
            &JobInput {
                artifact_sha256: "a".repeat(64),
                config_sha256: "b".repeat(64),
                model_sha256: "c".repeat(64),
                engine_version: engine.into(),
            },
        )
        .unwrap();
    if let Some(error) = outcome {
        assert!(store.claim(&id).unwrap());
        store.finish_job(&id, error).unwrap();
    }
    id
}

fn sweep(store: &Store, policy: Policy, now: u64) -> Vec<String> {
    let sweep = store.sweep_audio(policy, now, |_| false).unwrap();
    assert!(sweep.failed.is_empty(), "{:?}", sweep.failed);
    sweep.removed.into_iter().map(|r| r.meeting).collect()
}

fn audio(store: &Store, meeting: &str) -> bool {
    let dir = store.root.join("raw").join(meeting);
    ["mic.wav", "output.wav", "timing.jsonl"]
        .iter()
        .all(|f| dir.join(f).is_file())
}

#[test]
fn processed_audio_goes_days_after_the_success_was_first_seen() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(temp.path()).unwrap();
    let m = recorded(&store);
    job(&store, &m, "v1", Some(None));
    assert!(
        sweep(&store, POLICY, T0).is_empty(),
        "first sweep only starts the clock"
    );
    assert!(sweep(&store, POLICY, T0 + 7 * DAY - 1).is_empty());
    assert!(audio(&store, &m));
    assert_eq!(sweep(&store, POLICY, T0 + 7 * DAY), vec![m.clone()]);
    let dir = store.root.join("raw").join(&m);
    assert!(!audio(&store, &m));
    assert!(!dir.join("mic.wav").exists() && !dir.join("timing.jsonl").exists());
    assert!(dir.join("manifest.json").is_file());
    let state = read_state(&store.root, &m).unwrap();
    assert_eq!(state.purged_at, Some(T0 + 7 * DAY));
    assert!(state.purged_bytes.unwrap() > 9600);
    assert!(sweep(&store, POLICY, T0 + 30 * DAY).is_empty());
}

#[test]
fn unprocessed_open_kept_busy_or_disabled_meetings_keep_their_audio() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(temp.path()).unwrap();
    let never = recorded(&store);
    let failed = recorded(&store);
    job(&store, &failed, "v1", Some(Some("boom")));
    let pending = recorded(&store);
    job(&store, &pending, "v1", Some(None));
    let kept_one = recorded(&store);
    job(&store, &kept_one, "v1", Some(None));
    let busy = recorded(&store);
    job(&store, &busy, "v1", Some(None));
    let open = store.create_meeting("still recording").unwrap();
    let _capture = Recording::start(&store, &open, "fake-mic", "fake-output").unwrap();
    sweep(&store, POLICY, T0);
    job(&store, &pending, "v2", None);
    set_keep(&store.root, &kept_one, true).unwrap();
    let later = T0 + 400 * DAY;
    let off = Policy {
        enabled: false,
        ..POLICY
    };
    assert!(sweep(&store, off, later).is_empty());
    let removed = store
        .sweep_audio(POLICY, later, |m| m == busy)
        .unwrap()
        .removed;
    assert!(removed.is_empty(), "{removed:?}");
    for m in [&never, &failed, &pending, &kept_one, &busy] {
        assert!(audio(&store, m), "{m}");
    }
    set_keep(&store.root, &kept_one, false).unwrap();
    assert_eq!(sweep(&store, POLICY, later), vec![kept_one, busy]);
}

#[test]
fn a_newer_success_restarts_the_clock() {
    let temp = tempfile::tempdir().unwrap();
    let store = Store::open(temp.path()).unwrap();
    let m = recorded(&store);
    job(&store, &m, "v1", Some(None));
    sweep(&store, POLICY, T0);
    job(&store, &m, "v2", Some(None));
    assert!(sweep(&store, POLICY, T0 + 6 * DAY).is_empty());
    assert!(sweep(&store, POLICY, T0 + 8 * DAY).is_empty());
    assert_eq!(sweep(&store, POLICY, T0 + 13 * DAY), vec![m]);
}

#[test]
fn removed_audio_keeps_backup_and_export_and_refuses_reprocessing() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path().join("library");
    let store = Store::open(&root).unwrap();
    let m = recorded(&store);
    job(&store, &m, "v1", Some(None));
    sweep(&store, POLICY, T0);
    sweep(&store, POLICY, T0 + 8 * DAY);
    store.verify_raw(&m).unwrap();
    store.backup(&temp.path().join("backup")).unwrap();
    let export = temp.path().join("export");
    store.export_meeting(&m, &export).unwrap();
    assert!(export.join("manifest.json").is_file());
    assert!(!export.join("mic.wav").exists());
    let manifest: crate::capture::CaptureManifest = serde_json::from_reader(
        std::fs::File::open(root.join("raw").join(&m).join("manifest.json")).unwrap(),
    )
    .unwrap();
    let error = manifest.verified_tracks(&root).unwrap_err().to_string();
    assert_eq!(error, REMOVED);
}

#[test]
fn policy_is_clamped_and_keep_needs_a_recording() {
    assert_eq!(
        Policy {
            enabled: true,
            days: 1
        }
        .clamped()
        .days,
        MIN_DAYS
    );
    assert_eq!(
        Policy {
            enabled: true,
            days: 9999
        }
        .clamped()
        .days,
        MAX_DAYS
    );
    assert_eq!(Policy::default(), POLICY);
    let state = State {
        processed_seen_at: Some(T0),
        ..State::default()
    };
    assert_eq!(
        state.remove_after(
            Policy {
                enabled: true,
                days: 0
            },
            false
        ),
        Some(T0 + 7 * DAY)
    );
    assert_eq!(state.remove_after(POLICY, true), None);
    let temp = tempfile::tempdir().unwrap();
    let id = uuid::Uuid::new_v4().to_string();
    assert!(set_keep(temp.path(), &id, true).is_err());
    assert!(set_keep(temp.path(), "../x", true).is_err());
}
