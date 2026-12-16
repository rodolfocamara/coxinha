use anyhow::{ensure, Result};
use base64::{engine::general_purpose::URL_SAFE_NO_PAD as B64, Engine};
use ring::{aead, hmac};
use std::io::{Read, Write};

const BLOCK: usize = 1024 * 1024;
pub(super) const MAX_ENCRYPTED: u64 = 692_000_000;

fn sign(key: &[u8], message: &str) -> hmac::Tag {
    hmac::sign(&hmac::Key::new(hmac::HMAC_SHA256, key), message.as_bytes())
}

pub(super) fn receipt(key: &[u8], name: &str) -> String {
    B64.encode(sign(key, &format!("received/{name}")))
}

pub(super) fn decrypt(
    mut input: impl Read,
    mut out: impl Write,
    key: &[u8],
    name: &str,
) -> Result<()> {
    let mut header = [0u8; 12];
    input.read_exact(&mut header)?;
    let mut left = u64::from_be_bytes(header[4..].try_into()?);
    ensure!(&header[..4] == b"CXR1" && (566..=691_200_564).contains(&left));
    let derived = sign(key, &format!("file/{name}"));
    let cipher = aead::LessSafeKey::new(
        aead::UnboundKey::new(&aead::AES_256_GCM, derived.as_ref())
            .map_err(|_| anyhow::anyhow!("invalid key"))?,
    );
    let mut block = vec![0; BLOCK + 16];
    let mut index = 0_u64;
    while left != 0 {
        let len = (left as usize).min(BLOCK);
        let encrypted = &mut block[..len + 16];
        input.read_exact(encrypted)?;
        let mut nonce = [0; 12];
        nonce[4..].copy_from_slice(&index.to_be_bytes());
        let clear = cipher
            .open_in_place(
                aead::Nonce::assume_unique_for_key(nonce),
                aead::Aad::from(header),
                encrypted,
            )
            .map_err(|_| anyhow::anyhow!("invalid recording"))?;
        if index == 0 {
            ensure!(&clear[36..40] == b"CX01");
            ensure!(u32::from_le_bytes(clear[560..564].try_into()?) as u64 + 564 == left);
        }
        out.write_all(clear)?;
        index += 1;
        left -= len as u64;
    }
    ensure!(input.read(&mut [0])? == 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use coxinha_core::store::Store;

    const FIXTURE: &str = include_str!("../../../android/src/test/resources/delivery.txt");
    const NAME: &str = "00000000-0000-4000-8000-000000000002";

    #[test]
    fn kotlin_snapshot_imports_once_and_receipt_matches() -> Result<()> {
        let key: Vec<u8> = (0..32).collect();
        let mut lines = FIXTURE.lines();
        let data = B64.decode(lines.next().unwrap())?;
        let root = tempfile::tempdir()?;
        let path = root.path().join("transfer.wav");
        decrypt(&data[..], std::fs::File::create(&path)?, &key, NAME)?;
        let db = Store::open(root.path().join("library"))?;
        let id = db.import_audio("transfer", &path)?;
        assert_eq!(id, db.import_audio("transfer", &path)?);
        assert_eq!(db.list_meetings()?, vec![(id, "Synthetic".to_string())]);
        assert_eq!(receipt(&key, NAME), lines.next().unwrap());
        assert_ne!(receipt(&key, NAME), receipt(&key, "another"));
        Ok(())
    }

    #[test]
    fn rejects_damage_wrong_key_wrong_name_and_extra_bytes() -> Result<()> {
        let key: Vec<u8> = (0..32).collect();
        let mut data = B64.decode(FIXTURE.lines().next().unwrap())?;
        let rejects = |data: &[u8], key: &[u8], name: &str| {
            assert!(decrypt(data, std::io::sink(), key, name).is_err());
        };
        rejects(&data, &[1; 32], NAME);
        rejects(&data, &key, "another");
        rejects(&data[..data.len() - 1], &key, NAME);
        data.push(0);
        rejects(&data, &key, NAME);
        data.pop();
        data[100] ^= 1;
        rejects(&data, &key, NAME);
        Ok(())
    }
}
