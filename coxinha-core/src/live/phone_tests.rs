use super::{
    fake::{spawn, speech, texts, wait_until, Probe},
    read_transcript, transcript_progress, EndState,
};
use crate::{capture::Track, store::Store};
use anyhow::Result;
use sha2::{Digest, Sha256};
use std::{fs, sync::Arc};

pub(crate) fn wav(id: &str, title: &str) -> Vec<u8> {
    with_notes(id, title, None)
}

fn with_notes(id: &str, title: &str, notes: Option<&str>) -> Vec<u8> {
    let mut data = b"RIFF".to_vec();
    data.extend(96556u32.to_le_bytes());
    data.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    data.extend(48000u32.to_le_bytes());
    data.extend(96000u32.to_le_bytes());
    data.extend(b"\x02\0\x10\0CX01\0\x02\0\0");
    let mut meta = serde_json::json!({"id": id, "title": title, "started": 1700000000});
    if let Some(body) = notes {
        meta["notes"] = serde_json::json!(body);
    }
    data.extend(meta.to_string().as_bytes());
    let length = data
        .len()
        .max(if notes.is_some() { 526 } else { 524 })
        .next_multiple_of(2);
    data.resize(length, b' ');
    data[4..8].copy_from_slice(&((length + 96032) as u32).to_le_bytes());
    data[40..44].copy_from_slice(&((length - 12) as u32).to_le_bytes());
    let pcm: Vec<u8> = speech(&[(3, 0.2)], 1.0)
        .into_iter()
        .flat_map(i16::to_le_bytes)
        .collect();
    let hash = Sha256::new()
        .chain_update(&data[44..])
        .chain_update(&pcm)
        .finalize();
    data.extend(hash);
    data.extend(b"data");
    data.extend(96000u32.to_le_bytes());
    data.extend(pcm);
    data
}

#[test]
fn phone_transfer_resumes_and_drains_both_tracks_once() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = Store::open(tmp.path())?;
    let id = uuid::Uuid::new_v4().to_string();
    let path = tmp.path().join("source.wav");
    let data = wav(&id, "Synthetic");
    fs::write(&path, &data[..10001])?;
    assert!(store.import_audio("source", &path).is_err());
    assert!(store.list_meetings()?.is_empty());
    let mut resumed = data.clone();
    // Prove the prefix comes from the private staging file.
    resumed[1000] ^= 1;
    fs::write(&path, resumed)?;
    assert_eq!(store.import_audio("source", &path)?, id);
    let other = tmp.path().join("renamed.wav");
    fs::write(&other, data)?;
    assert_eq!(store.import_audio("Retry", &other)?, id);
    assert_eq!(store.list_meetings()?, [(id.clone(), "Synthetic".into())]);
    assert_eq!(
        store.meeting_summaries()?[0]["createdAt"],
        "2023-11-14 22:13:20"
    );
    assert_eq!(store.session_for_meeting(&id)?.unwrap().id, id);
    store.verify_raw(&id)?;
    assert!(store.personal_note_intent(&id)?.is_none());

    let worker = spawn(&store, &Arc::new(Probe::default()));
    worker.enqueue(&id);
    worker.end(&id, EndState::Finished);
    wait_until("phone transcript", || !worker.is_busy());
    assert_eq!(transcript_progress(tmp.path(), &id)?, [48000, 48000]);
    let transcript = read_transcript(tmp.path(), &id)?;
    assert_eq!(texts(&transcript, Track::Mic), ["w3"]);
    assert!(texts(&transcript, Track::Output).is_empty());
    Ok(())
}

#[test]
fn phone_corruption_and_identity_conflicts_do_not_publish() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = Store::open(tmp.path())?;
    let id = uuid::Uuid::new_v4().to_string();
    let path = tmp.path().join("input.wav");
    let original = wav(&id, "Synthetic");
    for index in [24, 41, 524, 560, 900] {
        let mut data = original.clone();
        data[index] ^= 1;
        fs::write(&path, data)?;
        assert!(store.import_audio("input", &path).is_err());
    }
    assert!(store.list_meetings()?.is_empty());
    fs::write(&path, original)?;
    store.import_audio("Override", &path)?;
    fs::write(&path, wav(&id, "Collision"))?;
    assert!(store.import_audio("Other", &path).is_err());
    assert_eq!(store.list_meetings()?, [(id, "Override".into())]);
    Ok(())
}

#[test]
fn phone_notes_reject_damage_then_reserve_once_across_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let store = Store::open(tmp.path())?;
    let id = uuid::Uuid::new_v4().to_string();
    let path = tmp.path().join("input.wav");
    let body = "[00:00:01] Synthetic Δ\n- Follow up\n".repeat(45);
    let data = with_notes(&id, "Synthetic", Some(&body));
    let mut damaged = data.clone();
    let offset = data.windows(6).position(|w| w == b"Follow").unwrap();
    damaged[offset] ^= 1;
    for invalid in [
        damaged,
        with_notes(&id, "Synthetic", Some(&"x".repeat(8193))),
        data[..850].to_vec(),
    ] {
        fs::write(&path, invalid)?;
        assert!(store.import_audio("input", &path).is_err());
        assert!(store.list_meetings()?.is_empty());
        assert!(store.pending_personal_notes()?.is_empty());
    }
    fs::write(&path, &data[..12345])?;
    assert!(store.import_audio("input", &path).is_err());
    fs::write(&path, &data)?;
    assert_eq!(store.import_audio("input", &path)?, id);
    let first = store.personal_note_intent(&id)?.unwrap();
    assert_eq!(first.initial_body, body);
    drop(store);
    let store = Store::open(tmp.path())?;
    assert_eq!(store.import_audio("input", &path)?, id);
    assert_eq!(store.reserve_personal_note(&id)?.note_id, first.note_id);
    assert_eq!(store.pending_personal_notes()?, [id]);
    Ok(())
}
