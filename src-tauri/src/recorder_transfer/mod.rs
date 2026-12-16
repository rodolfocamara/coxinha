//! Optional OneDrive inbox. Only explicit connection creates an enable marker.
mod envelope;
mod graph;

use anyhow::{ensure, Context, Result};
use base64::{
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD as B64},
    Engine,
};
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicBool, Ordering},
    time::{Duration, Instant},
};
use tauri::Manager;
use tokio::sync::{Mutex, Notify};

#[derive(Serialize, Deserialize)]
struct Account {
    client: String,
    folder: String,
    key: String,
    refresh: String,
}

struct Attempt {
    client: String,
    code: String,
    deadline: Instant,
    interval: Duration,
    next: Instant,
}

struct Delivery {
    marker: PathBuf,
    pending: Mutex<Option<Attempt>>,
    wake: Notify,
    failed: AtomicBool,
    // Cancellation drops network futures before any further credential write.
    running: Mutex<()>,
}

impl Delivery {
    fn entry(&self, service: &str) -> Result<keyring::Entry> {
        let id = B64.encode(Sha256::digest(self.marker.to_string_lossy().as_bytes()));
        Ok(keyring::Entry::new(service, &id)?)
    }
    fn load(&self) -> Result<Account> {
        ensure!(self.marker.is_file());
        Ok(serde_json::from_slice(
            &self.entry("coxinha.recorder")?.get_secret()?,
        )?)
    }
    fn save(&self, account: &Account) -> Result<()> {
        self.entry("coxinha.recorder")?
            .set_secret(&serde_json::to_vec(account)?)?;
        Ok(())
    }
    fn pairing_key(&self, folder: &str) -> Result<String> {
        let entry = self.entry(&format!("coxinha.recorder.key.{folder}"))?;
        match entry.get_secret() {
            Ok(key) => {
                ensure!(key.len() == 32);
                Ok(B64.encode(key))
            }
            Err(keyring::Error::NoEntry) => {
                let mut key = [0; 32];
                SystemRandom::new()
                    .fill(&mut key)
                    .map_err(|_| anyhow::anyhow!("randomness"))?;
                entry.set_secret(&key)?;
                Ok(B64.encode(key))
            }
            Err(error) => Err(error.into()),
        }
    }
    fn status(&self) -> Value {
        json!({"connected": self.marker.is_file(), "failed": self.failed.load(Ordering::Relaxed)})
    }
    async fn begin(&self, client: &str) -> Result<Value> {
        ensure!(uuid::Uuid::parse_str(client)?.to_string() == client && !self.marker.exists());
        let mut pending = self.pending.lock().await;
        let response = graph::begin(client).await?;
        let interval = Duration::from_secs(response["interval"].as_u64().unwrap_or(5).clamp(5, 60));
        let code = response["user_code"].as_str().context("user code")?;
        *pending = Some(Attempt {
            client: client.into(),
            code: response["device_code"].as_str().context("code")?.into(),
            deadline: Instant::now()
                + Duration::from_secs(response["expires_in"].as_u64().unwrap_or(900).min(1800)),
            interval,
            next: Instant::now() + interval,
        });
        Ok(json!({"code":code}))
    }
    async fn poll(&self) -> Result<Value> {
        let mut pending = self.pending.lock().await;
        let attempt = pending.as_mut().context("cancelled")?;
        ensure!(Instant::now() < attempt.deadline && !self.marker.exists());
        if Instant::now() < attempt.next {
            return Ok(self.status());
        }
        let auth = graph::token(&attempt.client, "device_code", &attempt.code).await?;
        if auth["error"] == "slow_down" {
            attempt.interval += Duration::from_secs(5);
        }
        attempt.next = Instant::now() + attempt.interval;
        if auth["error"] == "authorization_pending" || auth["error"] == "slow_down" {
            return Ok(self.status());
        }
        let folder = graph::Drive::open(auth["access_token"].as_str().context("login")?)
            .await?
            .folder;
        let account = Account {
            key: self.pairing_key(&folder)?,
            client: attempt.client.clone(),
            folder,
            refresh: auth["refresh_token"]
                .as_str()
                .context("offline access")?
                .into(),
        };
        self.save(&account)?;
        std::fs::create_dir_all(self.marker.parent().context("profile")?)?;
        std::fs::write(&self.marker, b"enabled")?;
        *pending = None;
        self.wake.notify_one();
        Ok(self.status())
    }
    async fn command(&self, action: &str, value: &str) -> Result<Value> {
        match action {
            "status" => {}
            "begin" => return self.begin(value).await,
            "poll" => return self.poll().await,
            "cancel" => *self.pending.lock().await = None,
            "pair" => {
                let account = self.load()?;
                let code = format!("CX1.{}.{}.{}", account.client, account.folder, account.key);
                let svg = qrcode::QrCode::new(code.as_bytes())?
                    .render::<qrcode::render::svg::Color>()
                    .build();
                return Ok(json!({"qr":STANDARD.encode(svg), "text":code}));
            }
            "sync" => {
                ensure!(self.marker.is_file());
                self.wake.notify_one();
            }
            "disconnect" => {
                let mut pending = self.pending.lock().await;
                *pending = None;
                std::fs::remove_file(&self.marker)?;
                self.wake.notify_one();
                let _guard = self.running.lock().await;
                self.failed.store(false, Ordering::Relaxed);
                match self.entry("coxinha.recorder")?.delete_credential() {
                    Ok(()) | Err(keyring::Error::NoEntry) => {}
                    Err(e) => return Err(e.into()),
                }
            }
            _ => anyhow::bail!("unknown action"),
        }
        Ok(self.status())
    }
}

#[tauri::command]
#[specta::specta]
pub async fn recorder_delivery(
    app: tauri::AppHandle,
    action: String,
    value: String,
) -> Result<Value, String> {
    app.state::<Delivery>()
        .command(&action, &value)
        .await
        .map_err(|_| "delivery.failed".to_owned())
}

pub(super) fn start(
    app: tauri::AppHandle,
    profile: Option<&crate::app_paths::TestProfile>,
) -> Result<()> {
    let dir = match profile {
        Some(profile) => profile.root.join("app-data"),
        None => app.path().app_data_dir()?,
    };
    app.manage(Delivery {
        marker: dir.join("recorder.enabled"),
        pending: Mutex::default(),
        running: Mutex::default(),
        wake: Notify::new(),
        failed: AtomicBool::default(),
    });
    tauri::async_runtime::spawn(async move {
        let state = app.state::<Delivery>();
        loop {
            {
                let _guard = state.running.lock().await;
                if state.marker.is_file() {
                    tokio::select! {
                        _ = state.wake.notified() => continue,
                        result = graph::sync(&app, &state) => {
                            state.failed.store(result.is_err(), Ordering::Relaxed);
                        }
                    }
                }
            }
            tokio::select! {
                _ = state.wake.notified() => {},
                _ = tokio::time::sleep(Duration::from_secs(300)) => {},
            }
        }
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    #[ignore = "Run android/probe.py against a dedicated emulator"]
    async fn emulator() -> Result<()> {
        let source = PathBuf::from(std::env::var("RECORDER_TEST_DIR")?);
        let name = std::fs::read_to_string(source.join("delivery.name"))?;
        let root = tempfile::tempdir()?;
        let path = root.path().join("transfer.wav");
        let key: Vec<u8> = (0..32).collect();
        envelope::decrypt(
            std::fs::File::open(source.join("delivery.cxr"))?,
            std::fs::File::create(&path)?,
            &key,
            &name,
        )?;
        for dir in ["notes", "daily"] {
            std::fs::create_dir(root.path().join(dir))?;
        }
        let storage = std::sync::Arc::new(crate::storage::Storage::new(
            root.path().into(),
            std::sync::Arc::new(crate::db::Db::open(&root.path().join("index.db"))?),
        ));
        let library = crate::library::Library::open(root.path().join("library"), None)?;
        let import = || {
            library.import_with_notes(
                storage.clone(),
                "transfer".into(),
                path.to_string_lossy().into(),
            )
        };
        let detail = import().await.unwrap();
        assert_eq!(detail["meeting"]["title"], "Synthetic transfer");
        let notes = storage.list_notes().await?;
        assert_eq!(notes.len(), 1);
        let note = notes[0].id;
        assert_eq!(
            storage.get_note(note).await?.markdown,
            format!("[00:00:01] Synthetic\n- Verify Δ {}", "sample ".repeat(100))
        );
        storage.update_note(note, "Desktop edit").await?;
        assert_eq!(
            import().await.unwrap()["meeting"]["id"],
            detail["meeting"]["id"]
        );
        assert_eq!(storage.list_notes().await?.len(), 1);
        assert_eq!(storage.get_note(note).await?.markdown, "Desktop edit");
        library.shutdown().await.unwrap();
        let store = coxinha_core::store::Store::open(root.path().join("library"))?;
        let meetings = store.list_meetings()?;
        assert_eq!(meetings.len(), 1);
        assert_eq!(
            store
                .session_for_meeting(&meetings[0].0)?
                .unwrap()
                .personal_note
                .unwrap()
                .id,
            note
        );
        let wav = std::fs::read(path)?;
        let header = 52 + u32::from_le_bytes(wav[40..44].try_into()?) as usize;
        assert_eq!(wav.len(), header + 3_276_800 + 96_000);
        assert!(wav[header..]
            .iter()
            .enumerate()
            .all(|(i, &b)| b == (i % 93) as u8));
        Ok(())
    }
}
