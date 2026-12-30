use anyhow::{Result, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use semver::Version;
use serde::{Deserialize, Serialize};

pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
pub const REPOSITORY: &str = "https://github.com/kalexis1994/the-beatle-band";
pub const MSI_NAME: &str = "TheBeatleBand.msi";
pub const MAX_METADATA: u64 = 64 * 1024;
pub(crate) const MAX_PACKAGE: u64 = 512 * 1024 * 1024;
const PRODUCT: &str = "the-beatle-band-windows-x64";

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Release {
    schema_version: u32,
    product: String,
    version: String,
    pub notes: String,
    pub bytes: u64,
    pub sha256: String,
}

impl Release {
    pub fn new(notes: String, bytes: u64, sha256: String) -> Result<Self> {
        let release = Self {
            schema_version: 1,
            product: PRODUCT.into(),
            version: CURRENT.into(),
            notes,
            bytes,
            sha256,
        };
        release.validate()?;
        Ok(release)
    }

    fn validate(&self) -> Result<()> {
        ensure!(
            self.schema_version == 1 && self.product == PRODUCT,
            "Unknown release target"
        );
        let v = Version::parse(&self.version)?;
        ensure!(
            v.pre.is_empty()
                && v.build.is_empty()
                && v.major <= 255
                && v.minor <= 255
                && v.patch <= 65535,
            "Expected a stable MSI version"
        );
        ensure!(
            (1..=MAX_PACKAGE).contains(&self.bytes),
            "Invalid installer size"
        );
        ensure!(
            self.sha256.len() == 64 && self.sha256.bytes().all(|b| b.is_ascii_hexdigit()),
            "Invalid installer digest"
        );
        ensure!(
            !self.notes.trim().is_empty() && self.notes.len() <= 2048,
            "Invalid release notes"
        );
        Ok(())
    }
    pub fn version(&self) -> &str {
        &self.version
    }
    pub fn newer_than(&self, current: &str) -> Result<bool> {
        Ok(Version::parse(&self.version)? > Version::parse(current)?)
    }
    pub fn url(&self) -> String {
        format!(
            "{REPOSITORY}/releases/download/v{}/{MSI_NAME}",
            self.version
        )
    }
}

/// Verify exact metadata bytes before parsing version, release notes or size.
pub fn verify(metadata: &[u8], signature: &str, key: &str) -> Result<Release> {
    ensure!(
        metadata.len() as u64 <= MAX_METADATA && signature.len() <= 128,
        "Oversized release metadata"
    );
    let public = STANDARD.decode(key.trim())?;
    let key = VerifyingKey::from_bytes(public.as_slice().try_into()?)?;
    let signature = Signature::from_slice(&STANDARD.decode(signature.trim())?)?;
    key.verify_strict(metadata, &signature)?;
    let release: Release = serde_json::from_slice(metadata)?;
    release.validate()?;
    Ok(release)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};
    #[test]
    fn requires_signed_stable_target_and_newer_version() -> Result<()> {
        let signer = SigningKey::from_bytes(&[17; 32]);
        let key = STANDARD.encode(signer.verifying_key().to_bytes());
        let mut offer = Release::new("Test".into(), 42, "aa".repeat(32))?;
        offer.version = "1.10.0".into();
        let bytes = serde_json::to_vec(&offer)?;
        let signature = STANDARD.encode(signer.sign(&bytes).to_bytes());
        let valid = verify(&bytes, &signature, &key)?;
        assert!(valid.newer_than("1.9.0")?);
        assert!(!valid.newer_than("1.10.0")?);
        assert!(!valid.newer_than("2.0.0")?);
        assert_eq!(
            valid.url(),
            format!("{REPOSITORY}/releases/download/v1.10.0/{MSI_NAME}")
        );
        assert!(verify(&bytes, &signature, &STANDARD.encode([0; 32])).is_err());
        assert!(verify(&bytes[1..], &signature, &key).is_err());
        for invalid in ["1.0.0-alpha", "1.2.3+x", "1.256.0", "../2.0.0"] {
            offer.version = invalid.into();
            assert!(offer.validate().is_err());
        }
        offer.version = CURRENT.into();
        offer.product = "other".into();
        assert!(offer.validate().is_err());
        Ok(())
    }
}
