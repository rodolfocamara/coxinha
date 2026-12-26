use super::*;
use crate::store::retention::{self, Policy};

const DAY: u64 = 86_400;

/// 40 s on both tracks. `speakers`: (track, speaker, vector, turns of 2 s).
fn recorded(
    store: &mut Store,
    config: &ProcessingConfig,
    title: &str,
    speakers: &[(&str, &str, [f32; 2], u64)],
) -> Result<(String, String)> {
    let meeting = store.create_meeting(title)?;
    let mut r = Recording::start(store, &meeting, "fixture-mic", "fixture-output")?;
    for track in [Track::Mic, Track::Output] {
        for i in 0..480 {
            r.write_block(track, &[(i % 90) as i16; 4000], (i + 1) * 83_333_334)?;
        }
    }
    r.finish(store, false)?;
    let mut output = result();
    let model = output.turns.remove(0);
    let mut next: BTreeMap<&str, u64> = BTreeMap::new();
    for (track, speaker, vector, turns) in speakers {
        for _ in 0..*turns {
            let start = next.entry(track).or_default();
            output.turns.push(SpeakerTurn {
                id: format!("{track}-{start}"),
                track: track.to_string(),
                speaker: speaker.to_string(),
                start_ms: *start,
                end_ms: *start + 2000,
                embedding: Some(vector.to_vec()),
                ..model.clone()
            });
            *start += 2000;
        }
    }
    let mut config = config.clone();
    config.engine_version = title.into();
    let job = process(store, &meeting, &config, output)?;
    Ok((meeting, job))
}
fn shown(inbox: &VoiceInbox) -> Vec<Vec<(String, String)>> {
    inbox
        .groups
        .iter()
        .map(|g| {
            g.iter()
                .map(|v| (v.title.clone(), v.speaker.clone()))
                .collect()
        })
        .collect()
}
fn inbox(store: &Store) -> Result<VoiceInbox> {
    InboxReader {
        db: &store.db,
        profiles: &store.profiles,
        root: &store.root,
    }
    .read(Policy::default())
}
fn pair(title: &str, speaker: &str) -> (String, String) {
    (title.into(), speaker.into())
}
fn empty() -> Result<(tempfile::TempDir, Store, ProcessingConfig)> {
    let (d, store, config, ..) = fixture()?;
    Ok((d, store, config))
}
fn seen(store: &Store, meeting: &str, at: u64) -> Result<()> {
    let state = retention::State {
        processed_seen_at: Some(at),
        ..Default::default()
    };
    let dir = store.root.join("raw").join(meeting).join("outputs");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(retention::STATE_FILE), serde_json::to_vec(&state)?)?;
    Ok(())
}

#[test]
fn groups_one_voice_across_recordings_and_keeps_others_apart() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    recorded(
        &mut store,
        &config,
        "first",
        &[
            ("output", "speaker-0", [1., 0.], 8),
            ("output", "speaker-1", [0., 1.], 8),
            // Under 15 s: noise, as in the meeting.
            ("output", "speaker-2", [1., 0.], 3),
        ],
    )?;
    recorded(
        &mut store,
        &config,
        "second",
        &[
            ("output", "speaker-7", [0.9, 0.3], 8),
            // Sounds like the one above, but the processing told them apart.
            ("output", "speaker-8", [0.95, 0.2], 9),
        ],
    )?;
    let inbox = inbox(&store)?;
    assert_eq!(inbox.skipped, 0);
    let mut groups = shown(&inbox);
    groups.iter_mut().for_each(|g| g.sort());
    groups.sort();
    assert_eq!(
        groups,
        [
            vec![pair("first", "speaker-0"), pair("second", "speaker-8")],
            vec![pair("first", "speaker-1")],
            vec![pair("second", "speaker-7")],
        ]
    );
    let voice = &inbox.groups[0][0];
    assert!(voice.end_ms > voice.start_ms && voice.end_ms - voice.start_ms <= 12_000);
    Ok(())
}

#[test]
fn decided_voices_and_removed_audio_leave_the_list() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    let voices: &[(&str, &str, [f32; 2], u64)] = &[
        ("output", "speaker-0", [1., 0.], 8),
        ("output", "speaker-1", [0., 1.], 8),
    ];
    let (_, job) = recorded(&mut store, &config, "decided", voices)?;
    let (gone, _) = recorded(&mut store, &config, "gone", voices)?;
    let person = store.create_person("Participant", &[], "test consent")?;
    store.confirm_processed_track_speaker(&job, "speaker-0", Some("output"), &person, "human")?;
    store.reject_processed_track_speaker(&job, "speaker-1", Some("output"), "human")?;
    assert_eq!(inbox(&store)?.groups.len(), 2);
    let state = retention::State {
        purged_at: Some(1),
        ..Default::default()
    };
    let outputs = store.root.join("raw").join(&gone).join("outputs");
    std::fs::create_dir_all(&outputs)?;
    std::fs::write(
        outputs.join(retention::STATE_FILE),
        serde_json::to_vec(&state)?,
    )?;
    assert!(inbox(&store)?.groups.is_empty());
    Ok(())
}

#[test]
fn audio_removed_first_comes_first_and_kept_audio_last() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    let (late, _) = recorded(&mut store, &config, "late", &[("output", "a", [1., 0.], 9)])?;
    let (soon, _) = recorded(&mut store, &config, "soon", &[("output", "b", [0., 1.], 8)])?;
    let (kept, _) = recorded(
        &mut store,
        &config,
        "kept",
        &[("output", "c", [-1., 0.], 12)],
    )?;
    seen(&store, &late, 20 * DAY)?;
    seen(&store, &soon, 10 * DAY)?;
    seen(&store, &kept, DAY)?;
    retention::set_keep(&store.root, &kept, true)?;
    let inbox = inbox(&store)?;
    assert_eq!(
        shown(&inbox),
        [
            [pair("soon", "b")],
            [pair("late", "a")],
            [pair("kept", "c")]
        ]
    );
    let after: Vec<_> = inbox.groups.iter().map(|g| g[0].remove_after).collect();
    assert_eq!(after, [Some(17 * DAY), Some(27 * DAY), None]);
    Ok(())
}

#[test]
fn an_unreadable_recording_is_counted_and_the_rest_still_show() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    recorded(&mut store, &config, "good", &[("output", "a", [1., 0.], 8)])?;
    let (bad, _) = recorded(&mut store, &config, "bad", &[("output", "a", [1., 0.], 8)])?;
    let outputs = store.root.join("raw").join(&bad).join("outputs");
    std::fs::create_dir_all(&outputs)?;
    std::fs::write(outputs.join(retention::STATE_FILE), b"not json")?;
    let inbox = inbox(&store)?;
    assert_eq!(shown(&inbox), [[pair("good", "a")]]);
    assert_eq!(inbox.skipped, 1);
    Ok(())
}

#[test]
fn a_voice_without_a_print_is_an_entry_of_its_own() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    recorded(&mut store, &config, "one", &[("mic", "a", [1., 0.], 8)])?;
    recorded(&mut store, &config, "two", &[("mic", "a", [1., 0.], 8)])?;
    assert_eq!(inbox(&store)?.groups.len(), 1);
    store
        .profiles
        .execute("DELETE FROM processed_candidate", [])?;
    assert_eq!(inbox(&store)?.groups.len(), 2);
    Ok(())
}

#[test]
fn a_voice_always_spoken_over_is_still_listed() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    let (_, job) = recorded(
        &mut store,
        &config,
        "over",
        &[("output", "a", [1., 0.], 8), ("output", "b", [1., 0.], 8)],
    )?;
    // Both speak over the same 16 s.
    let text: String = store.db.query_row(
        "SELECT result_json FROM processing_run WHERE job_id=?1",
        [&job],
        |r| r.get(0),
    )?;
    let mut report: Value = serde_json::from_str(&text)?;
    for turn in report["turns"].as_array_mut().unwrap() {
        let start = turn["start_ms"].as_u64().unwrap() % 16_000;
        turn["start_ms"] = json!(start);
        turn["end_ms"] = json!(start + 2000);
    }
    store.db.execute(
        "UPDATE processing_run SET result_json=?1 WHERE job_id=?2",
        [&report.to_string(), &job],
    )?;
    let inbox = inbox(&store)?;
    assert_eq!(inbox.groups.len(), 2);
    assert!(inbox.groups.iter().all(|g| g[0].end_ms > g[0].start_ms));
    Ok(())
}

#[test]
fn audio_removed_during_the_scan_is_not_shown_as_kept() -> Result<()> {
    let (_d, mut store, config) = empty()?;
    let (id, _) = recorded(&mut store, &config, "one", &[("output", "a", [1., 0.], 8)])?;
    let reader = InboxReader {
        db: &store.db,
        profiles: &store.profiles,
        root: &store.root,
    };
    let voices = || reader.unnamed_voices(&id, "one", "", Policy::default());
    assert_eq!(voices()?.len(), 1);
    let state = retention::State {
        purged_at: Some(1),
        ..Default::default()
    };
    let outputs = store.root.join("raw").join(&id).join("outputs");
    std::fs::create_dir_all(&outputs)?;
    std::fs::write(
        outputs.join(retention::STATE_FILE),
        serde_json::to_vec(&state)?,
    )?;
    // Past the check on the list: the second read still sees the removal.
    assert!(voices()?.is_empty());
    Ok(())
}
