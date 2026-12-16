use super::{envelope, Account, Delivery};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use reqwest::{Client, Url};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::HashSet,
    io::{Seek, Write},
    time::Duration,
};
use tauri::Manager;

const DRIVE: &str = "https://graph.microsoft.com/v1.0/me/drive";
const AUTH: &str = "https://login.microsoftonline.com/common/oauth2/v2.0";
const SCOPE: &str = "offline_access https://graph.microsoft.com/Files.ReadWrite.AppFolder";

pub(super) fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(45))
        .build()?)
}

pub(super) async fn begin(client_id: &str) -> Result<Value> {
    Ok(client()?
        .post(format!("{AUTH}/devicecode"))
        .form(&[("client_id", client_id), ("scope", SCOPE)])
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

pub(super) async fn token(client_id: &str, grant: &str, code: &str) -> Result<Value> {
    let mut form = vec![("client_id", client_id), (grant, code)];
    if grant == "refresh_token" {
        form.extend([("scope", SCOPE), ("grant_type", "refresh_token")]);
    } else {
        form.push(("grant_type", "urn:ietf:params:oauth:grant-type:device_code"));
    }
    Ok(client()?
        .post(format!("{AUTH}/token"))
        .form(&form)
        .send()
        .await?
        .json()
        .await?)
}

pub(super) struct Drive {
    http: Client,
    token: String,
    root: String,
    pub folder: String,
}

impl Drive {
    pub async fn open(token: &str) -> Result<Self> {
        let http = client()?;
        let folder: Value = http
            .get(format!("{DRIVE}/special/approot"))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let id = folder["id"].as_str().context("folder")?;
        let mut root = Url::parse(DRIVE)?;
        root.path_segments_mut().unwrap().push("items").push(id);
        Ok(Self {
            http,
            token: token.into(),
            root: root.into(),
            folder: B64.encode(Sha256::digest(id)),
        })
    }

    async fn files(&self) -> Result<HashSet<String>> {
        let mut next = Some(format!("{}/children?$select=name", self.root));
        let mut files = HashSet::new();
        while let Some(url) = next {
            ensure!(url.starts_with("https://graph.microsoft.com/"));
            let page: Value = self
                .http
                .get(url)
                .bearer_auth(&self.token)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            for item in page["value"].as_array().context("listing")? {
                if let Some(name) = item["name"].as_str() {
                    files.insert(name.to_owned());
                }
            }
            next = page["@odata.nextLink"].as_str().map(str::to_owned);
        }
        Ok(files)
    }

    async fn download(&self, name: &str, key: Vec<u8>) -> Result<tempfile::NamedTempFile> {
        let item: Value = self
            .http
            .get(format!("{}:/{name}.cxr", self.root))
            .bearer_auth(&self.token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let size = item["size"].as_u64().context("size")?;
        ensure!(size <= envelope::MAX_ENCRYPTED);
        let url = item["@microsoft.graph.downloadUrl"]
            .as_str()
            .context("download")?;
        let mut response = self
            .http
            .get(url)
            .timeout(Duration::from_secs(1800))
            .send()
            .await?
            .error_for_status()?;
        let mut file = tempfile::tempfile()?;
        let mut count = 0;
        while let Some(chunk) = response.chunk().await? {
            count += chunk.len() as u64;
            ensure!(count <= size);
            file.write_all(&chunk)?;
        }
        ensure!(count == size);
        let name = name.to_owned();
        tokio::task::spawn_blocking(move || {
            file.rewind()?;
            let mut wav = tempfile::Builder::new().suffix(".wav").tempfile()?;
            envelope::decrypt(file, &mut wav, &key, &name)?;
            Ok(wav)
        })
        .await?
    }

    async fn receive(&self, app: &tauri::AppHandle, name: &str, key: &[u8]) -> Result<()> {
        let wav = self.download(name, key.to_vec()).await?;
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
        self.http
            .put(format!("{}:/{name}.ack:/content", self.root))
            .bearer_auth(&self.token)
            .json(&json!({"mac": envelope::receipt(key, name)}))
            .send()
            .await?
            .error_for_status()?;
        Ok(())
    }
}

pub(super) async fn sync(app: &tauri::AppHandle, state: &Delivery) -> Result<()> {
    let mut account: Account = state.load()?;
    let auth = token(&account.client, "refresh_token", &account.refresh).await?;
    let drive = Drive::open(auth["access_token"].as_str().context("login")?).await?;
    ensure!(drive.folder == account.folder);
    if let Some(refresh) = auth["refresh_token"].as_str() {
        account.refresh = refresh.into();
        state.save(&account)?;
    }
    let key = B64.decode(account.key)?;
    let files = drive.files().await?;
    let mut failed = false;
    for name in files.iter().filter_map(|s| s.strip_suffix(".cxr")) {
        if uuid::Uuid::parse_str(name).is_ok_and(|id| id.to_string() == name)
            && !files.contains(&format!("{name}.ack"))
            && drive.receive(app, name, &key).await.is_err()
        {
            failed = true;
        }
    }
    ensure!(!failed);
    Ok(())
}
