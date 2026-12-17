use super::{
    envelope, google, graph, inbox::Inbox, oauth::Attempt, webdav, Account, Delivery, Pending,
    Provider, B64,
};
use anyhow::{ensure, Context, Result};
use base64::Engine;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Setup {
    provider: Provider,
    client: String,
    #[serde(default)]
    user: String,
    #[serde(default)]
    password: String,
}

impl Account {
    pub(super) fn code(&self) -> String {
        match self.provider {
            Provider::Onedrive => format!("CX1.{}.{}.{}", self.client, self.folder, self.key),
            Provider::Google => format!("CX2.google.{}.{}", self.folder, self.key),
            Provider::Webdav => format!(
                "CX2.webdav.{}.{}.{}",
                B64.encode(&self.client),
                self.folder,
                self.key
            ),
        }
    }
    async fn marker(&self, drive: &impl Inbox) -> Result<()> {
        let key = B64.decode(&self.key)?;
        let name = format!("{}.link", envelope::receipt(&key, "pair"));
        drive.put(&name, json!({"folder":self.folder})).await
    }
}

impl Delivery {
    fn enable(&self, account: &Account) -> Result<Value> {
        self.save(account)?;
        std::fs::create_dir_all(self.marker.parent().context("profile")?)?;
        let marker = match account.provider {
            Provider::Onedrive => "onedrive",
            Provider::Google => "google",
            Provider::Webdav => "webdav",
        };
        std::fs::write(&self.marker, marker)?;
        self.wake.notify_one();
        Ok(self.status())
    }

    pub(super) async fn begin(&self, value: &str) -> Result<Value> {
        let setup: Setup = serde_json::from_str(value)?;
        let mut pending = self.pending.lock().await;
        ensure!(!self.marker.exists());
        *pending = None;
        if setup.provider == Provider::Webdav {
            let client = webdav::collection(&setup.client)?;
            let folder = B64.encode(Sha256::digest(format!("webdav/{client}")));
            let account = Account {
                client,
                key: self.pairing_key(&folder)?,
                user: setup.user,
                refresh: setup.password,
                folder,
                provider: setup.provider,
            };
            let dav = webdav::Dav::open(&account)?;
            dav.files().await?;
            account.marker(&dav).await?;
            return self.enable(&account);
        }
        let (attempt, reply) = Attempt::begin(setup.provider, setup.client).await?;
        *pending = Some(Pending {
            id: attempt.id.clone(),
            attempt: Some(attempt),
        });
        Ok(reply)
    }

    pub(super) async fn poll(&self, id: &str) -> Result<Value> {
        let mut pending = self.pending.lock().await;
        let slot = pending.as_mut().context("cancelled")?;
        ensure!(!self.marker.exists() && slot.id == id);
        if !slot.attempt.as_ref().is_some_and(Attempt::ready) {
            return Ok(self.status());
        }
        let mut attempt = slot.attempt.take().context("cancelled")?;
        // A cancellation or a newer sign-in can invalidate this exchange.
        drop(pending);
        let auth = attempt.finish().await?;
        let token = auth["access_token"].as_str().context("login")?;
        let mut account = Account {
            client: attempt.client.clone(),
            provider: attempt.provider,
            refresh: auth["refresh_token"]
                .as_str()
                .context("offline access")?
                .into(),
            folder: String::new(),
            key: String::new(),
            user: String::new(),
        };
        if attempt.provider == Provider::Google {
            let drive = google::Drive::open(token).await?;
            account.folder = drive.folder.clone();
            // The same user has a separate hidden folder in each Google project.
            let binding = B64.encode(Sha256::digest(format!(
                "google/{}/{}",
                account.client, account.folder
            )));
            account.key = self.pairing_key(&binding)?;
            account.marker(&drive).await?;
        } else {
            account.folder = graph::Drive::open(token).await?.folder;
            account.key = self.pairing_key(&account.folder)?;
        }
        let mut pending = self.pending.lock().await;
        ensure!(pending.as_ref().is_some_and(|slot| slot.id == id) && !self.marker.exists());
        *pending = None;
        self.enable(&account)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn cancelled_attempt_cannot_reactivate() -> Result<()> {
        let root = tempfile::tempdir()?;
        let state = Delivery {
            marker: root.path().join("recorder.enabled"),
            pending: Default::default(),
            running: Default::default(),
            wake: Default::default(),
            failed: Default::default(),
        };
        let input = json!({"provider":"google","client":"synthetic.apps.googleusercontent.com"})
            .to_string();
        let first = state.begin(&input).await?;
        let second = state.begin(&input).await?;
        let id = first["id"].as_str().unwrap();
        state.command("cancel", id).await?;
        assert!(state.poll(id).await.is_err());
        let current = second["id"].as_str().unwrap();
        assert_eq!(state.poll(current).await?["connected"], false);
        state.command("cancel", current).await?;
        assert!(state.poll(current).await.is_err());
        assert!(!state.marker.exists());
        Ok(())
    }

    #[test]
    fn old_credentials_and_private_codes() -> Result<()> {
        let mut account: Account = serde_json::from_value(
            json!({"client":"synthetic","folder":"folder","key":"key","refresh":"private"}),
        )?;
        assert_eq!(account.code(), "CX1.synthetic.folder.key");
        account.provider = Provider::Google;
        assert_eq!(account.code(), "CX2.google.folder.key");
        account.provider = Provider::Webdav;
        account.user = "user".into();
        assert_eq!(account.code(), "CX2.webdav.c3ludGhldGlj.folder.key");
        Ok(())
    }
}
