use super::{envelope, google, graph, oauth, webdav, Account, Delivery, Provider, B64};
use anyhow::{ensure, Context, Result};
use base64::Engine;
use serde_json::{json, Value};
use std::{
    collections::HashSet,
    fs::File,
    io::{Seek, Write},
};
use tauri::Manager;

pub(super) trait Inbox {
    async fn files(&self) -> Result<HashSet<String>>;
    async fn download(&self, name: &str, out: &mut File) -> Result<()>;
    async fn put(&self, name: &str, data: Value) -> Result<()>;
}

pub(super) async fn copy(mut response: reqwest::Response, out: &mut File, size: u64) -> Result<()> {
    ensure!((1..=envelope::MAX_ENCRYPTED).contains(&size));
    ensure!(response.status().is_success());
    let mut count = 0;
    while let Some(chunk) = response.chunk().await? {
        count += chunk.len() as u64;
        ensure!(count <= size);
        out.write_all(&chunk)?;
    }
    ensure!(count == size);
    Ok(())
}

async fn receive(app: &tauri::AppHandle, inbox: &impl Inbox, name: &str, key: &[u8]) -> Result<()> {
    let mut file = tempfile::tempfile()?;
    inbox.download(name, &mut file).await?;
    let id = name.to_owned();
    let bytes = key.to_owned();
    let wav = tokio::task::spawn_blocking(move || -> Result<_> {
        file.rewind()?;
        let mut wav = tempfile::Builder::new().suffix(".wav").tempfile()?;
        envelope::decrypt(file, &mut wav, &bytes, &id)?;
        Ok(wav)
    })
    .await??;
    let path = wav.path().to_str().context("path")?;
    let title = wav
        .path()
        .file_stem()
        .and_then(|s| s.to_str())
        .context("title")?;
    crate::library::library_import_audio(app.clone(), app.state(), title.into(), path.into())
        .await
        .map_err(|_| anyhow::anyhow!("import"))?;
    let _ = tauri_specta::Event::emit(&crate::events::CaptureChanged::now(), app);
    inbox
        .put(
            &format!("{name}.ack"),
            json!({"mac":envelope::receipt(key,name)}),
        )
        .await
}

async fn scan(app: &tauri::AppHandle, inbox: impl Inbox, key: &[u8]) -> Result<()> {
    let files = inbox.files().await?;
    let mut failed = false;
    for name in files.iter().filter_map(|s| s.strip_suffix(".cxr")) {
        if uuid::Uuid::parse_str(name).is_ok_and(|id| id.to_string() == name)
            && !files.contains(&format!("{name}.ack"))
            && receive(app, &inbox, name, key).await.is_err()
        {
            failed = true;
        }
    }
    ensure!(!failed);
    Ok(())
}

pub(super) async fn sync(app: &tauri::AppHandle, state: &Delivery) -> Result<()> {
    let mut account: Account = state.load()?;
    let key = B64.decode(&account.key)?;
    if account.provider == Provider::Webdav {
        return scan(app, webdav::Dav::open(&account)?, &key).await;
    }
    let auth = oauth::token(
        account.provider,
        &account.client,
        vec![
            ("grant_type", "refresh_token"),
            ("refresh_token", &account.refresh),
        ],
    )
    .await?;
    let token = auth["access_token"].as_str().context("login")?;
    if let Some(refresh) = auth["refresh_token"].as_str() {
        account.refresh = refresh.into();
        state.save(&account)?;
    }
    if account.provider == Provider::Google {
        let drive = google::Drive::open(token).await?;
        ensure!(drive.folder == account.folder);
        scan(app, drive, &key).await
    } else {
        let drive = graph::Drive::open(token).await?;
        ensure!(drive.folder == account.folder);
        scan(app, drive, &key).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_exact_complete_downloads_are_accepted() -> Result<()> {
        for (status, size, valid) in [
            (200, 3, true),
            (302, 3, false),
            (200, 4, false),
            (200, 2, false),
            (200, 0, false),
            (200, envelope::MAX_ENCRYPTED + 1, false),
        ] {
            let response = tauri::http::Response::builder()
                .status(status)
                .body(vec![1u8, 2, 3])?;
            let mut file = tempfile::tempfile()?;
            assert_eq!(copy(response.into(), &mut file, size).await.is_ok(), valid);
            if valid {
                assert_eq!(file.metadata()?.len(), size);
            }
        }
        Ok(())
    }
}
