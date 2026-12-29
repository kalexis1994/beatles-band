//! Cache only authenticated offers and check GitHub at most once a day automatically.
use crate::{CURRENT, MAX_METADATA, REPOSITORY, Release, verify};
use anyhow::{Result, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Read, Write},
    path::Path,
    time::{Duration, SystemTime},
};
use tempfile::NamedTempFile;

const KEY: &str = include_str!("../../../config/update-public-key.txt");
const PENDING: &str = "offer.json";
const CHECKED: &str = "last-check";
const DAY: Duration = Duration::from_secs(86400);

#[derive(Serialize, Deserialize)]
struct Envelope {
    metadata: String,
    signature: String,
}

fn recent(path: &Path) -> bool {
    path.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|time| SystemTime::now().duration_since(time).ok())
        .is_some_and(|age| age < DAY)
}

pub fn due(cache: &Path) -> bool {
    !recent(&cache.join(CHECKED))
}

fn bounded(path: &Path, limit: u64) -> Result<String> {
    let mut text = String::new();
    fs::File::open(path)?
        .take(limit + 1)
        .read_to_string(&mut text)?;
    ensure!(text.len() as u64 <= limit, "Oversized update state");
    Ok(text)
}

pub fn pending(cache: &Path) -> Result<Option<Release>> {
    read_offer(cache, KEY)
}

fn read_offer(cache: &Path, key: &str) -> Result<Option<Release>> {
    let path = cache.join(PENDING);
    if !path.try_exists()? {
        return Ok(None);
    }
    let envelope: Envelope = serde_json::from_str(&bounded(&path, MAX_METADATA * 3)?)?;
    let release = verify(envelope.metadata.as_bytes(), &envelope.signature, key)?;
    Ok(release.newer_than(CURRENT)?.then_some(release))
}

pub fn refresh(
    cache: &Path,
    fetch: impl FnMut(&str, u64) -> Result<Option<String>>,
) -> Result<Option<Release>> {
    refresh_offer(cache, KEY, fetch)
}

fn refresh_offer(
    cache: &Path,
    key: &str,
    mut fetch: impl FnMut(&str, u64) -> Result<Option<String>>,
) -> Result<Option<Release>> {
    fs::create_dir_all(cache)?;
    let path = cache.join(PENDING);
    let Some(metadata) = fetch(
        &format!("{REPOSITORY}/releases/latest/download/updates.json"),
        MAX_METADATA,
    )?
    else {
        if path.try_exists()? {
            fs::remove_file(path)?;
        }
        fs::write(cache.join(CHECKED), [])?;
        return Ok(None);
    };
    // Only a parsed version number can enter the signature URL.
    let value: serde_json::Value = serde_json::from_str(&metadata)?;
    let version = semver::Version::parse(value["version"].as_str().unwrap_or_default())?;
    let signature = fetch(
        &format!("{REPOSITORY}/releases/download/v{version}/updates.json.sig"),
        128,
    )?
    .ok_or_else(|| anyhow::anyhow!("Missing release signature"))?;
    let release = verify(metadata.as_bytes(), &signature, key)?;
    let mut stage = NamedTempFile::new_in(cache)?;
    serde_json::to_writer(
        &mut stage,
        &Envelope {
            metadata,
            signature,
        },
    )?;
    stage.flush()?;
    stage.persist(path)?;
    fs::write(cache.join(CHECKED), [])?;
    Ok(release.newer_than(CURRENT)?.then_some(release))
}

#[cfg(test)]
mod tests {
    use super::*;
    use base64::{Engine, engine::general_purpose::STANDARD};
    use ed25519_dalek::{Signer, SigningKey};

    #[test]
    fn background_check_fetches_only_metadata_and_authenticates_cached_offers() -> Result<()> {
        let directory = tempfile::tempdir()?;
        let cache = directory.path();
        let signer = SigningKey::from_bytes(&[42; 32]);
        let key = STANDARD.encode(signer.verifying_key().to_bytes());
        let mut metadata =
            serde_json::to_value(Release::new("New build".into(), 42, "aa".repeat(32))?)?;
        metadata["version"] = "255.255.65535".into();
        let document = metadata.to_string();
        let signature = STANDARD.encode(signer.sign(document.as_bytes()).to_bytes());
        let result = refresh_offer(cache, &key, |url, _| {
            if url == format!("{REPOSITORY}/releases/latest/download/updates.json") {
                Ok(Some(document.clone()))
            } else {
                assert_eq!(
                    url,
                    format!("{REPOSITORY}/releases/download/v255.255.65535/updates.json.sig")
                );
                Ok(Some(signature.clone()))
            }
        })?;
        let Some(offer) = result else {
            anyhow::bail!("Missing offer")
        };
        assert!(read_offer(cache, &key)?.is_some());
        assert!(pending(cache).is_err());
        assert_eq!(offer.version(), "255.255.65535");
        assert!(!cache.join("255.255.65535").exists());
        Ok(())
    }
    #[test]
    fn missing_release_is_idle_and_never_requests_a_package() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        assert!(due(path));
        assert!(
            refresh(path, |url, _| {
                assert!(url.ends_with("/updates.json"));
                Ok(None)
            })?
            .is_none()
        );
        assert!(!due(path));
        assert!(pending(path)?.is_none());
        Ok(())
    }
    #[test]
    fn invalid_signatures_cannot_publish_an_offer() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let path = dir.path();
        assert!(
            refresh(path, |url, _| {
                assert!(!url.ends_with(crate::MSI_NAME));
                Ok(Some(
                    if url.ends_with(".sig") {
                        "invalid"
                    } else {
                        r#"{"version":"9.0.0"}"#
                    }
                    .into(),
                ))
            })
            .is_err()
        );
        assert!(pending(path)?.is_none());
        assert!(due(path));
        Ok(())
    }
}
