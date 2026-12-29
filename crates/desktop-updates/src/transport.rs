use crate::{Release, stage};
use anyhow::{Result, ensure};
use std::{
    io::Read,
    path::{Path, PathBuf},
    time::Duration,
};
use ureq::tls::{RootCerts, TlsConfig, TlsProvider};

fn client(seconds: u64) -> ureq::Agent {
    ureq::Agent::config_builder()
        .timeout_global(Some(Duration::from_secs(seconds)))
        .timeout_connect(Some(Duration::from_secs(6)))
        .https_only(true)
        .tls_config(
            TlsConfig::builder()
                .provider(TlsProvider::NativeTls)
                .root_certs(RootCerts::PlatformVerifier)
                .build(),
        )
        .build()
        .into()
}

pub fn metadata(url: &str, limit: u64) -> Result<Option<String>> {
    let mut response = match client(12)
        .get(url)
        .header("User-Agent", "TheBeatleBand-Updates")
        .header("Cache-Control", "no-cache")
        .call()
    {
        Err(ureq::Error::StatusCode(404)) => return Ok(None),
        result => result?,
    };
    let mut text = String::new();
    response
        .body_mut()
        .as_reader()
        .take(limit + 1)
        .read_to_string(&mut text)?;
    ensure!(text.len() as u64 <= limit, "Oversized release document");
    Ok(Some(text))
}

pub fn download(cache: &Path, offer: &Release) -> Result<PathBuf> {
    let mut response = client(300)
        .get(offer.url())
        .header("User-Agent", "TheBeatleBand-Updates")
        .call()?;
    stage(offer, response.body_mut().as_reader(), cache)
}
