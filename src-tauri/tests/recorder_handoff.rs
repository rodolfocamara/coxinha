//! Real headless writer with two deterministic, private audio sources.
#![cfg(target_os = "linux")]
use anyhow::Result;
use coxinha_core::{capture::CaptureManifest, store::Store};
use serde_json::Value;
use std::{
    fs,
    io::{BufRead, BufReader, Write},
    os::{
        fd::OwnedFd,
        unix::{fs::PermissionsExt, net::UnixStream},
    },
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
fn response(s: &UnixStream) -> Result<Value> {
    s.set_read_timeout(Some(Duration::from_secs(10)))?;
    let mut line = String::new();
    BufReader::new(s).read_line(&mut line)?;
    Ok(serde_json::from_str(&line)?)
}
fn request(root: &Path, action: u8) -> Result<Value> {
    let mut channel = UnixStream::connect(root.join("private/recorder-v1.sock"))?;
    channel.write_all(&[action])?;
    response(&channel)
}
fn fixture(root: &Path, name: &str, content: &str) -> Result<()> {
    let path = root.join(name);
    fs::write(&path, content)?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    Ok(())
}
#[test]
fn one_writer_survives_library_replacement_and_preserves_both_sequences() -> Result<()> {
    let temp = tempfile::tempdir()?;
    let root = temp.path();
    fixture(
        root,
        "pactl",
        r#"#!/bin/sh
echo '[{"name":"input"},{"name":"output","monitor_of_sink":0}]'
"#,
    )?;
    fixture(
        root,
        "parec",
        r#"#!/usr/bin/python3
import os, struct, time
for sequence in range(1, 3001):
    os.write(1,struct.pack("<h",sequence)*960)
    time.sleep(.02)
"#,
    )?;
    let store = Store::open(root)?;
    let id = store.create_meeting("Synthetic handoff")?;
    let (mut parent, child) = UnixStream::pair()?;
    let mut writer = Command::new(env!("CARGO_BIN_EXE_coxinha"))
        .env_clear()
        .env("HOME", root)
        .env("PULSE_SERVER", "unix:/nonexistent")
        .arg("--record-v1")
        .arg(root)
        .env("PATH", root)
        .stdin(Stdio::from(OwnedFd::from(child)))
        .spawn()?;
    assert_eq!(response(&parent)?, "ready");
    store.reserve_recording(&id)?;
    writeln!(parent, "{}", serde_json::json!([id, "input", "output"]))?;
    assert_eq!(response(&parent)?["meetingId"], id);
    drop(parent);
    let before = request(root, b'?')?;
    drop(store);
    let deadline = std::time::Instant::now() + Duration::from_secs(5);
    for name in ["mic.wav", "output.wav"] {
        let track = root.join("raw").join(&id).join(name);
        while fs::metadata(&track)?.len() < 44 + 10 * 1920 {
            assert!(std::time::Instant::now() < deadline, "source stalled");
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    let store = Store::open(root)?;
    assert!(store.reconcile_orphan_captures()?.is_empty());
    assert!(store.recover_capture(&id).is_err());
    let after = request(root, b'?')?;
    assert_eq!(after["meetingId"], id);
    assert!(after["elapsedMs"].as_u64() > before["elapsedMs"].as_u64());
    assert_eq!(request(root, b'p')?["paused"], true);
    assert_eq!(request(root, b'k')?["keepRecording"], true);
    assert_eq!(request(root, b'l')?["livePaused"], true);
    drop(store);
    let store = Store::open(root)?;
    assert_eq!(request(root, b'?')?["paused"], true);
    assert_eq!(request(root, b'?')?["keepRecording"], true);
    assert_eq!(request(root, b'?')?["livePaused"], true);
    assert_eq!(request(root, b'r')?["paused"], false);
    let manifest: CaptureManifest = serde_json::from_value(request(root, b's')?)?;
    assert!(writer.wait()?.success());
    assert_eq!(manifest.state, "finished");
    store.commit_recording(&manifest)?;
    assert_eq!(store.recording_id()?, None);
    for file in manifest.verified_tracks(root)? {
        let audio = fs::read(file)?;
        // The deliberate pause may skip later samples. Everything before it is contiguous.
        assert!(audio.len() >= 44 + 10 * 1920);
        for (n, block) in audio[44..]
            .as_chunks::<1920>()
            .0
            .iter()
            .take(10)
            .enumerate()
        {
            assert!(block
                .as_chunks::<2>()
                .0
                .iter()
                .all(|s| *s == (n as i16 + 1).to_le_bytes()));
        }
    }
    Ok(())
}
