use super::{
    graph,
    inbox::{copy, Inbox},
    B64,
};
use anyhow::{ensure, Context, Result};
use base64::Engine;
use reqwest::Client;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashSet, fs::File, time::Duration};

const API: &str = "https://www.googleapis.com/drive/v3";
const UPLOAD: &str = "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart";

pub(super) struct Drive {
    http: Client,
    token: String,
    pub folder: String,
}

impl Drive {
    pub async fn open(token: &str) -> Result<Self> {
        let http = graph::client()?;
        let info: Value = http
            .get(format!("{API}/about?fields=user(permissionId)"))
            .bearer_auth(token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?;
        let id = info["user"]["permissionId"].as_str().context("account")?;
        ensure!(!id.is_empty());
        let folder = B64.encode(Sha256::digest(format!("google/{id}")));
        Ok(Self {
            http,
            token: token.into(),
            folder,
        })
    }
    async fn page(&self, page: Option<&str>, name: Option<&str>) -> Result<Value> {
        let mut url = reqwest::Url::parse(&format!("{API}/files"))?;
        {
            let mut query = url.query_pairs_mut();
            query
                .append_pair("spaces", "appDataFolder")
                .append_pair("fields", "nextPageToken,files(id,name,size)")
                .append_pair("pageSize", "1000");
            if let Some(token) = page {
                query.append_pair("pageToken", token);
            }
            if let Some(name) = name {
                query.append_pair("q", &format!("name = '{name}' and trashed = false"));
            }
        }
        Ok(self
            .http
            .get(url)
            .bearer_auth(&self.token)
            .send()
            .await?
            .error_for_status()?
            .json()
            .await?)
    }
}

impl Inbox for Drive {
    async fn files(&self) -> Result<HashSet<String>> {
        let mut result = HashSet::new();
        let mut next = None;
        loop {
            let page = self.page(next.as_deref(), None).await?;
            for file in page["files"].as_array().context("listing")? {
                if let Some(name) = file["name"].as_str() {
                    result.insert(name.to_owned());
                }
            }
            next = page["nextPageToken"].as_str().map(str::to_owned);
            if next.is_none() {
                return Ok(result);
            }
        }
    }

    async fn download(&self, name: &str, out: &mut File) -> Result<()> {
        let page = self.page(None, Some(&format!("{name}.cxr"))).await?;
        let file = &page["files"][0];
        let size = file["size"].as_str().context("size")?.parse()?;
        let mut url = reqwest::Url::parse(&format!("{API}/files"))?;
        url.path_segments_mut()
            .unwrap()
            .push(file["id"].as_str().context("file")?);
        url.set_query(Some("alt=media"));
        let response = self
            .http
            .get(url)
            .bearer_auth(&self.token)
            .timeout(Duration::from_secs(1800))
            .send()
            .await?;
        copy(response, out, size).await
    }

    async fn put(&self, name: &str, data: Value) -> Result<()> {
        // Drive allows duplicate names. Reconnecting should reuse the existing marker.
        if name.ends_with(".link")
            && self.page(None, Some(name)).await?["files"][0]["id"].is_string()
        {
            return Ok(());
        }
        let meta = json!({"name":name,"parents":["appDataFolder"],"mimeType":"application/json"});
        let boundary = uuid::Uuid::new_v4().to_string();
        let part = |value: Value| {
            format!(
                "--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{value}\r\n"
            )
        };
        let body = format!("{}{}--{boundary}--\r\n", part(meta), part(data));
        let response = self
            .http
            .post(UPLOAD)
            .bearer_auth(&self.token)
            .header(
                "Content-Type",
                format!("multipart/related; boundary={boundary}"),
            )
            .body(body)
            .send()
            .await?
            .error_for_status()?;
        ensure!(response.status().is_success());
        Ok(())
    }
}
