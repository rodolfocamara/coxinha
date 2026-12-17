use super::{
    envelope,
    inbox::{copy, Inbox},
};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use reqwest::{Client, Url};
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{collections::HashSet, time::Duration};

const DRIVE: &str = "https://graph.microsoft.com/v1.0/me/drive";
pub(super) fn client() -> Result<Client> {
    Ok(Client::builder()
        .https_only(true)
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(45))
        .build()?)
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
}
impl Inbox for Drive {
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

    async fn download(&self, name: &str, out: &mut std::fs::File) -> Result<()> {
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
        let response = self
            .http
            .get(url)
            .timeout(Duration::from_secs(1800))
            .send()
            .await?;
        copy(response, out, size).await
    }

    async fn put(&self, name: &str, data: Value) -> Result<()> {
        let response = self
            .http
            .put(format!("{}:/{name}:/content", self.root))
            .bearer_auth(&self.token)
            .json(&data)
            .send()
            .await?
            .error_for_status()?;
        ensure!(response.status().is_success());
        Ok(())
    }
}
