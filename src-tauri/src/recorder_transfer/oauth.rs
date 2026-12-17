//! Short-lived browser sign-in. The UI receives a URL and a cancellation handle only.
use super::{graph, Provider};
use anyhow::{ensure, Context, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use reqwest::Url;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{net::Ipv4Addr, time::Duration};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::TcpListener,
    task::JoinHandle,
    time::timeout,
};

const MS: &str = "https://login.microsoftonline.com/common/oauth2/v2.0";
const GOOGLE: &str = "https://accounts.google.com/o/oauth2/v2/auth";
const DRIVE: &str = "https://www.googleapis.com/auth/drive.appdata";
const GRAPH: &str = "offline_access https://graph.microsoft.com/Files.ReadWrite.AppFolder";

pub(super) struct Attempt {
    pub provider: Provider,
    pub client: String,
    pub id: String,
    verifier: String,
    redirect: String,
    task: JoinHandle<Result<String>>,
}

impl Drop for Attempt {
    fn drop(&mut self) {
        self.task.abort();
    }
}

fn validate(provider: Provider, client: &str) -> Result<()> {
    match provider {
        Provider::Onedrive => ensure!(uuid::Uuid::parse_str(client)?.to_string() == client),
        Provider::Google => {
            let prefix = client
                .strip_suffix(".apps.googleusercontent.com")
                .context("client")?;
            ensure!(
                !prefix.is_empty()
                    && prefix
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'-')
            );
        }
        Provider::Webdav => anyhow::bail!("not OAuth"),
    }
    Ok(())
}

async fn callback(listener: TcpListener, redirect: String, state: String) -> Result<String> {
    loop {
        let (mut stream, _) = listener.accept().await?;
        let read = async {
            let mut buf = Vec::new();
            while buf.len() < 8192 {
                buf.push(stream.read_u8().await.ok()?);
                if buf.ends_with(b"\r\n\r\n") {
                    return String::from_utf8(buf).ok();
                }
            }
            None
        };
        let Ok(Some(request)) = timeout(Duration::from_secs(2), read).await else {
            continue;
        };
        let result = crate::calendar::callback(&request, &redirect, &state);
        if matches!(&result, Err(e) if e == "calendar.failed") {
            continue;
        }
        let _ = stream.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nCache-Control: no-store\r\nConnection: close\r\n\r\nReturn to Coxinha. You can close this window.").await;
        return result.map_err(|_| anyhow::anyhow!("authorization declined"));
    }
}

impl Attempt {
    pub async fn begin(provider: Provider, client: String) -> Result<(Self, Value)> {
        validate(provider, &client)?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)).await?;
        let google = provider == Provider::Google;
        let host = if google {
            Ipv4Addr::LOCALHOST.to_string()
        } else {
            "localhost".into()
        };
        let redirect = format!("http://{host}:{}/callback", listener.local_addr()?.port());
        let id = uuid::Uuid::new_v4().to_string();
        let state = uuid::Uuid::new_v4().to_string();
        let verifier = format!(
            "{}{}",
            uuid::Uuid::new_v4().simple(),
            uuid::Uuid::new_v4().simple()
        );
        let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
        let mut url = if google {
            Url::parse(GOOGLE)?
        } else {
            Url::parse(&format!("{MS}/authorize"))?
        };
        url.query_pairs_mut().extend_pairs([
            ("client_id", client.as_str()),
            ("response_type", "code"),
            ("redirect_uri", &redirect),
            ("state", &state),
            ("scope", if google { DRIVE } else { GRAPH }),
            ("code_challenge", &challenge),
            ("code_challenge_method", "S256"),
            (
                "prompt",
                if google {
                    "consent select_account"
                } else {
                    "select_account"
                },
            ),
        ]);
        if google {
            url.query_pairs_mut().append_pair("access_type", "offline");
        }
        let reply = json!({"id":id,"url":url.as_str()});
        let target = redirect.clone();
        let task = tokio::spawn(async move {
            timeout(Duration::from_secs(180), callback(listener, target, state)).await?
        });
        Ok((
            Self {
                provider,
                client,
                id,
                verifier,
                redirect,
                task,
            },
            reply,
        ))
    }

    pub fn ready(&self) -> bool {
        self.task.is_finished()
    }

    pub async fn finish(&mut self) -> Result<Value> {
        let code = (&mut self.task).await??;
        token(
            self.provider,
            &self.client,
            vec![
                ("grant_type", "authorization_code"),
                ("code", &code),
                ("redirect_uri", &self.redirect),
                ("code_verifier", &self.verifier),
            ],
        )
        .await
    }
}

pub(super) async fn token(
    provider: Provider,
    client: &str,
    fields: Vec<(&str, &str)>,
) -> Result<Value> {
    validate(provider, client)?;
    let endpoint = if provider == Provider::Google {
        "https://oauth2.googleapis.com/token".to_owned()
    } else {
        format!("{MS}/token")
    };
    let mut form: Vec<(String, String)> = fields
        .into_iter()
        .map(|(k, v)| (k.into(), v.into()))
        .collect();
    form.push(("client_id".into(), client.into()));
    // Only for installed clients whose provider requires the additional parameter.
    if provider == Provider::Google
        && std::env::var("COXINHA_DRIVE_CLIENT_ID").ok().as_deref() == Some(client)
    {
        if let Ok(value) = std::env::var("COXINHA_DRIVE_CLIENT_SECRET") {
            form.push(("client_secret".into(), value));
        }
    }
    Ok(graph::client()?
        .post(endpoint)
        .form(&form)
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn browser_is_scoped_and_only_accepts_its_own_state() -> Result<()> {
        for (provider, client, scope) in [
            (
                Provider::Google,
                "synthetic.apps.googleusercontent.com",
                DRIVE,
            ),
            (
                Provider::Onedrive,
                "00000000-0000-4000-8000-000000000001",
                GRAPH,
            ),
        ] {
            let (mut attempt, reply) = Attempt::begin(provider, client.into()).await?;
            let url = Url::parse(reply["url"].as_str().unwrap())?;
            let q: std::collections::HashMap<_, _> = url.query_pairs().collect();
            assert_eq!(q["scope"], scope);
            assert_eq!(
                q["code_challenge"],
                B64.encode(Sha256::digest(attempt.verifier.as_bytes()))
            );
            assert!(!url.as_str().contains(&attempt.verifier));
            let redirect = Url::parse(&attempt.redirect)?;
            let port = redirect.port().unwrap();
            for state in ["wrong", &q["state"]] {
                let mut stream =
                    tokio::net::TcpStream::connect((Ipv4Addr::LOCALHOST, port)).await?;
                stream.write_all(format!("GET /callback?state={state}&code={state} HTTP/1.1\r\nHost: {}:{port}\r\n\r\n",redirect.host_str().unwrap()).as_bytes()).await?;
            }
            assert_eq!(
                timeout(Duration::from_secs(3), &mut attempt.task).await???,
                q["state"]
            );
        }
        assert!(validate(Provider::Google, "invalid").is_err());
        Ok(())
    }
}
