//! ADR 0029. Explicit, resumable phone imports into the live worker's layout.
use super::{
    recording::{save_manifest, write_header, RATE},
    CaptureManifest, TrackCheckpoint,
};
use crate::{artifacts::digest, store::Store};
use anyhow::{ensure, Result};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

const HEADER: u64 = 564;

#[derive(serde::Deserialize)]
struct Metadata {
    id: uuid::Uuid,
    title: String,
    started: i64,
}

struct Transfer {
    meta: Metadata,
    bytes: u64,
    expected: [u8; 32],
    padded: [u8; 480],
}

impl Transfer {
    fn read(input: &mut File) -> Result<Option<Self>> {
        let mut h = [0u8; HEADER as usize];
        input.read_exact(&mut h[..44])?;
        if &h[36..40] != b"CX01" {
            return Ok(None);
        }
        input.read_exact(&mut h[44..])?;
        let bytes = u32::from_le_bytes(h[560..564].try_into()?) as u64;
        ensure!(
            (2..=7200 * RATE as u64 * 2).contains(&bytes)
                && bytes.is_multiple_of(2)
                && &h[..4] == b"RIFF"
                && h[4..8] == ((bytes + HEADER - 8) as u32).to_le_bytes()
                && &h[8..24] == b"WAVEfmt \x10\0\0\0\x01\0\x01\0"
                && h[24..28] == RATE.to_le_bytes()
                && h[28..32] == (RATE * 2).to_le_bytes()
                && &h[32..36] == b"\x02\0\x10\0"
                && h[40..44] == 512u32.to_le_bytes()
                && &h[556..560] == b"data",
            "invalid phone WAV header"
        );
        let meta: Metadata = serde_json::from_slice(&h[44..524])?;
        ensure!(
            !meta.id.is_nil()
                && !meta.title.trim().is_empty()
                && !meta.title.chars().any(char::is_control)
                && (0..=253402300799).contains(&meta.started),
            "invalid recording metadata"
        );
        Ok(Some(Self {
            meta,
            bytes,
            expected: h[524..556].try_into()?,
            padded: h[44..524].try_into()?,
        }))
    }

    fn matches(&self, file: &mut File, start: u64) -> Result<bool> {
        file.seek(SeekFrom::Start(start))?;
        let mut hash = Sha256::new();
        hash.update(self.padded);
        let n = io::copy(file, &mut hash)?;
        Ok(n == self.bytes && hash.finalize()[..] == self.expected)
    }

    fn stage(&self, input: &mut File, dir: &Path, source: String) -> Result<()> {
        let frames = self.bytes / 2;
        let mic = dir.join("mic.wav");
        let mut file = staging_file(&mic)?;
        let offset = file.metadata()?.len().saturating_sub(44);
        ensure!(offset <= self.bytes, "invalid saved transfer length");
        write_header(&mut file, frames)?;
        input.seek(SeekFrom::Start(HEADER + offset))?;
        let copied = io::copy(&mut input.take(self.bytes - offset), &mut file)?;
        file.sync_all()?;
        ensure!(
            offset + copied == self.bytes,
            "incomplete phone transfer; retry with the complete file"
        );
        if !self.matches(&mut file, 44)? {
            file.set_len(0)?;
            anyhow::bail!("phone checksum mismatch; copy the original again");
        }
        let output = dir.join("output.wav");
        let mut silence = staging_file(&output)?;
        silence.set_len(0)?;
        write_header(&mut silence, frames)?;
        silence.set_len(44 + self.bytes)?;
        silence.sync_all()?;
        staging_file(&dir.join("timing.jsonl"))?.sync_all()?;
        let track = |name: &str, source: String| -> Result<TrackCheckpoint> {
            Ok(TrackCheckpoint {
                source,
                file: name.into(),
                frames,
                first_arrival_ns: None,
                last_arrival_ns: None,
                sha256: Some(digest(&dir.join(name))?.0),
            })
        };
        staging_file(&dir.join("manifest.pending"))?;
        save_manifest(
            dir,
            &CaptureManifest {
                version: 1,
                meeting: self.meta.id.to_string(),
                state: "finished".into(),
                sample_rate: RATE,
                channels: 1,
                clock: "phone PCM sample clock, pauses excluded".into(),
                alignment: "microphone only; no system audio".into(),
                tracks: vec![
                    track("mic.wav", source)?,
                    track("output.wav", "synthetic silence".into())?,
                ],
            },
        )
    }
}

fn staging_file(path: &Path) -> Result<File> {
    if path.try_exists()? || path.is_symlink() {
        ensure!(path.symlink_metadata()?.is_file(), "invalid transfer file");
    }
    Ok(OpenOptions::new()
        .create(true)
        .truncate(false)
        .read(true)
        .write(true)
        .open(path)?)
}

impl Store {
    pub(super) fn import_phone(&self, title: &str, path: &Path) -> Result<Option<String>> {
        let mut input = File::open(path)?;
        let Some(transfer) = Transfer::read(&mut input)? else {
            return Ok(None);
        };
        ensure!(
            input.metadata()?.len() <= HEADER + transfer.bytes,
            "unexpected trailing audio"
        );
        let id = transfer.meta.id.to_string();
        let checksum = transfer
            .expected
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let key = format!("phone CX01 {checksum}");
        let raw = self.root.canonicalize()?.join("raw");
        fs::create_dir_all(&raw)?;
        ensure!(raw.canonicalize()? == raw, "invalid raw directory");
        let dest = raw.join(&id);
        let existing: bool = self.db.query_row(
            "SELECT EXISTS(SELECT 1 FROM meeting WHERE id=?1)",
            [&id],
            |row| row.get(0),
        )?;
        if !existing {
            let taken: bool = self.db.query_row(
                "SELECT EXISTS(SELECT 1 FROM session WHERE id=?1)",
                [&id],
                |row| row.get(0),
            )?;
            ensure!(!taken, "recording ID already used by another session");
        }
        if existing || dest.exists() {
            // A crash after rename but before commit leaves a complete, unindexed pair.
            ensure!(dest.canonicalize()? == dest, "invalid recording directory");
            ensure!(
                dest.join("manifest.json").symlink_metadata()?.is_file(),
                "invalid recording manifest"
            );
            let manifest: CaptureManifest =
                serde_json::from_reader(File::open(dest.join("manifest.json"))?)?;
            ensure!(
                manifest.meeting == id && manifest.tracks.first().is_some_and(|t| t.source == key),
                "recording ID already used by different content"
            );
            ensure!(
                transfer.matches(&mut input, HEADER)?,
                "invalid phone transfer"
            );
            self.verify_raw(&id)?;
            if existing {
                return Ok(Some(id));
            }
        } else {
            let dir = self
                .root
                .canonicalize()?
                .join("private")
                .join(format!("incoming-{id}-{checksum}"));
            fs::create_dir_all(&dir)?;
            ensure!(dir.canonicalize()? == dir, "invalid transfer directory");
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
            }
            transfer.stage(&mut input, &dir, key)?;
            fs::rename(dir, &dest)?;
            #[cfg(unix)]
            File::open(&raw)?.sync_all()?;
        }
        let title = if path.file_stem().and_then(|s| s.to_str()) == Some(title) {
            transfer.meta.title.trim()
        } else {
            title.trim()
        };
        let tx = self.db.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO meeting(id,title,created_at,capture_state) VALUES(?1,?2,datetime(?3,'unixepoch'),'finished')",
            rusqlite::params![id, title, transfer.meta.started],
        )?;
        crate::store::session::insert_recording_session(&tx, &id)?;
        tx.commit()?;
        Ok(Some(id))
    }
}
