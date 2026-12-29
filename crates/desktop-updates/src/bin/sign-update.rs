//! Offline signing utility. Never reference the private key in an installed artifact.
use anyhow::{Result, bail, ensure};
use base64::{Engine, engine::general_purpose::STANDARD};
use desktop_updates::{CURRENT, MSI_NAME, Release, digest, verify};
use ed25519_dalek::{Signer, SigningKey};
use std::{
    env,
    fs::{self, File},
    io::Write,
    path::Path,
};

fn main() -> Result<()> {
    let args = env::args().skip(1).collect::<Vec<_>>();
    match args.as_slice() {
        [action] if action == "version" => println!("{CURRENT}"),
        [action, private, public] if action == "init" => {
            ensure!(!Path::new(public).exists(), "Public key already exists");
            let mut seed = [0u8; 32];
            getrandom::fill(&mut seed).map_err(|e| anyhow::anyhow!("{e}"))?;
            let signing = SigningKey::from_bytes(&seed);
            let mut secret = File::create_new(private)?;
            secret.write_all(&seed)?;
            secret.sync_all()?;
            File::create_new(public)?.write_all(
                STANDARD
                    .encode(signing.verifying_key().to_bytes())
                    .as_bytes(),
            )?;
        }
        [action, private, public, notes, output] if action == "sign" => {
            let dir = Path::new(output);
            let signing = SigningKey::from_bytes(fs::read(private)?.as_slice().try_into()?);
            let (bytes, sha256) = digest(File::open(dir.join(MSI_NAME))?)?;
            let release =
                Release::new(fs::read_to_string(notes)?.trim().to_owned(), bytes, sha256)?;
            let metadata = serde_json::to_vec_pretty(&release)?;
            let signature = STANDARD.encode(signing.sign(&metadata).to_bytes());
            verify(&metadata, &signature, &fs::read_to_string(public)?)?;
            fs::write(dir.join("updates.json"), metadata)?;
            fs::write(dir.join("updates.json.sig"), signature)?;
        }
        _ => bail!(
            "Usage: sign-update version | init PRIVATE PUBLIC | sign PRIVATE PUBLIC NOTES OUTPUT"
        ),
    }
    Ok(())
}
