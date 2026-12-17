//! A dedicated HTTPS collection. Only follow names generated from validated IDs.
use super::{
    envelope::MAX_ENCRYPTED,
    graph,
    inbox::{copy, Inbox},
    Account,
};
use anyhow::{ensure, Context, Result};
use quick_xml::{events::Event, Reader};
use reqwest::{Client, Method, RequestBuilder, Url};
use serde_json::Value;
use std::{collections::HashSet, fs::File};

const PART: u64 = 3_276_800;

pub(super) fn collection(input: &str) -> Result<String> {
    let mut url = Url::parse(input)?;
    ensure!(
        url.scheme() == "https"
            && url.username().is_empty()
            && url.password().is_none()
            && url.query().is_none()
            && url.fragment().is_none()
            && !url.path().trim_matches('/').is_empty()
    );
    if !url.path().ends_with('/') {
        url.path_segments_mut().unwrap().push("");
    }
    Ok(url.into())
}

pub(super) struct Dav<'a> {
    http: Client,
    account: &'a Account,
}

impl<'a> Dav<'a> {
    pub fn open(account: &'a Account) -> Result<Self> {
        ensure!(
            collection(&account.client)? == account.client
                && !account.user.is_empty()
                && !account.user.contains(':')
                && !account.refresh.is_empty()
        );
        Ok(Self {
            http: graph::client()?,
            account,
        })
    }
    fn request(&self, method: Method, name: &str) -> RequestBuilder {
        self.http
            .request(method, format!("{}{name}", self.account.client))
            .basic_auth(&self.account.user, Some(&self.account.refresh))
    }
}

fn names(body: &[u8]) -> Result<HashSet<String>> {
    let mut names = HashSet::new();
    let mut reader = Reader::from_reader(body);
    loop {
        match reader.read_event()? {
            Event::Start(tag) if tag.local_name().as_ref() == b"href" => {
                let path = reader.read_text(tag.name())?;
                if let Some(name) = path.trim().rsplit('/').next() {
                    if name.ends_with(".ack") || name.ends_with(".cxr") {
                        names.insert(name.to_owned());
                    }
                }
            }
            Event::Eof => return Ok(names),
            _ => {}
        }
    }
}

impl Inbox for Dav<'_> {
    async fn files(&self) -> Result<HashSet<String>> {
        let mut response = self
            .request(Method::from_bytes(b"PROPFIND")?, "")
            .header("Depth", "1")
            .header("Content-Type", "application/xml")
            .body(r#"<D:propfind xmlns:D="DAV:"><D:prop><D:resourcetype/></D:prop></D:propfind>"#)
            .send()
            .await?
            .error_for_status()?;
        ensure!(response.status().as_u16() == 207);
        let mut body = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(body.len() + chunk.len() <= 32 * 1024 * 1024);
            body.extend_from_slice(&chunk);
        }
        names(&body)
    }
    async fn download(&self, name: &str, out: &mut File) -> Result<()> {
        let mut response = self
            .request(Method::GET, &format!("{name}.cxr"))
            .send()
            .await?
            .error_for_status()?;
        ensure!(response.status().is_success());
        let mut manifest = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            ensure!(manifest.len() + chunk.len() <= 1024);
            manifest.extend_from_slice(&chunk);
        }
        let data: Value = serde_json::from_slice(&manifest)?;
        let size = data["size"].as_u64().context("size")?;
        ensure!((1..=MAX_ENCRYPTED).contains(&size));
        for part in 0..size.div_ceil(PART) {
            let response = self
                .request(Method::GET, &format!("{name}.{part}.part"))
                .send()
                .await?;
            copy(response, out, PART.min(size - part * PART)).await?;
        }
        Ok(())
    }
    async fn put(&self, name: &str, data: Value) -> Result<()> {
        let response = self.request(Method::PUT, name).json(&data).send().await?;
        ensure!(response.status().is_success());
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dedicated_collection_only() -> Result<()> {
        assert_eq!(
            collection("https://cloud.example.test/files")?,
            "https://cloud.example.test/files/"
        );
        for invalid in [
            "http://cloud.example.test/a",
            "https://cloud.example.test/",
            "https://cloud.example.test/a?b",
            "https://user@cloud.example.test/a",
        ] {
            assert!(collection(invalid).is_err());
        }
        let list=names(br#"<d:multistatus xmlns:d="DAV:"><d:response><d:href>/path/inbox.cxr</d:href></d:response><d:response><d:href>/path/inbox.0.part</d:href></d:response></d:multistatus>"#)?;
        assert_eq!(list, HashSet::from(["inbox.cxr".to_string()]));
        Ok(())
    }
}
