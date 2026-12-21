//! Maintenance commands for update signing. Run with:
//!   cargo run -- update-tool keygen [dir]
//!   cargo run -- update-tool pubkey <private-key-file>
//!   cargo run -- update-tool sign-manifest <private-key-file> <manifest.json>
//!   cargo run -- update-tool sign-asset <private-key-file> <file> [out.json]
//!
//! Private keys never belong in source control or in the application binary.

use crate::services::update::{canonical_manifest_bytes, ReleaseManifest};
use ed25519_dalek::{Signer, SigningKey};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

const USAGE: &str = "Usage:\n  update-tool keygen [dir]\n  update-tool pubkey <private-key-file>\n  update-tool sign-manifest <private-key-file> <manifest.json>\n  update-tool sign-asset <private-key-file> <file> [out.json]";

pub fn maybe_run() -> Option<i32> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.first().map(String::as_str) != Some("update-tool") {
        return None;
    }
    Some(match run(&args[1..]) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("update-tool: {message}");
            1
        }
    })
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keygen") => {
            let dir = PathBuf::from(args.get(1).map(String::as_str).unwrap_or("keys"));
            let mut secret = [0u8; 32];
            getrandom::getrandom(&mut secret)
                .map_err(|error| format!("Cannot read OS random bytes: {error}"))?;
            let signing = SigningKey::from_bytes(&secret);
            let public_hex = hex::encode(signing.verifying_key().to_bytes());
            std::fs::create_dir_all(&dir)
                .map_err(|error| format!("Cannot create {}: {error}", dir.display()))?;
            let private_path = dir.join("update-signing.key");
            let public_path = dir.join("update-signing.pub");
            if private_path.exists() {
                return Err(format!(
                    "{} already exists; move it away before generating a new key",
                    private_path.display()
                ));
            }
            std::fs::write(&private_path, format!("{}\n", hex::encode(secret)))
                .map_err(|error| format!("Cannot write {}: {error}", private_path.display()))?;
            restrict_permissions(&private_path);
            std::fs::write(&public_path, format!("{public_hex}\n"))
                .map_err(|error| format!("Cannot write {}: {error}", public_path.display()))?;
            println!("Public key: {public_hex}");
            println!("Private key: {}", private_path.display());
            println!("Public key file: {}", public_path.display());
            println!("Keep the private key secret and out of source control.");
            Ok(())
        }
        Some("pubkey") => {
            let signing = load_signing_key(args.get(1).ok_or("Missing private key file")?)?;
            println!("{}", hex::encode(signing.verifying_key().to_bytes()));
            Ok(())
        }
        Some("sign-manifest") => {
            let key_arg = args.get(1).ok_or("Missing private key file")?;
            let manifest_path = PathBuf::from(args.get(2).ok_or("Missing manifest path")?);
            let signing = load_signing_key(key_arg)?;
            let raw = std::fs::read_to_string(&manifest_path)
                .map_err(|error| format!("Cannot read {}: {error}", manifest_path.display()))?;
            let mut manifest: ReleaseManifest = serde_json::from_str(&raw)
                .map_err(|error| format!("Invalid manifest JSON: {error}"))?;
            let canonical = canonical_manifest_bytes(&manifest)
                .map_err(|error| format!("Cannot canonicalize manifest: {error}"))?;
            manifest.signature = Some(hex::encode(signing.sign(&canonical).to_bytes()));
            let mut output = serde_json::to_vec_pretty(&manifest)
                .map_err(|error| format!("Cannot serialize manifest: {error}"))?;
            output.push(b'\n');
            std::fs::write(&manifest_path, output)
                .map_err(|error| format!("Cannot write {}: {error}", manifest_path.display()))?;
            println!("Signed manifest: {}", manifest_path.display());
            Ok(())
        }
        Some("sign-asset") => {
            let key_arg = args.get(1).ok_or("Missing private key file")?;
            let file_path = PathBuf::from(args.get(2).ok_or("Missing asset path")?);
            let signing = load_signing_key(key_arg)?;
            let bytes = std::fs::read(&file_path)
                .map_err(|error| format!("Cannot read {}: {error}", file_path.display()))?;
            let digest = Sha256::digest(&bytes);
            let desc = serde_json::json!({
                "size": bytes.len() as u64,
                "sha256": hex::encode(digest),
                "signature": hex::encode(signing.sign(&digest).to_bytes()),
            });
            let mut text = serde_json::to_string_pretty(&desc)
                .map_err(|error| format!("Cannot serialize asset descriptor: {error}"))?;
            text.push('\n');
            if let Some(out_arg) = args.get(3) {
                let out_path = PathBuf::from(out_arg);
                std::fs::write(&out_path, &text)
                    .map_err(|error| format!("Cannot write {}: {error}", out_path.display()))?;
                println!("Asset descriptor: {}", out_path.display());
            } else {
                print!("{text}");
            }
            Ok(())
        }
        Some("-h" | "--help" | "help") => {
            println!("{USAGE}");
            Ok(())
        }
        _ => Err(format!("Unknown command.\n{USAGE}")),
    }
}

fn load_signing_key(input: &str) -> Result<SigningKey, String> {
    let trimmed = input.trim();
    let text = if trimmed.len() == 64 && trimmed.chars().all(|c| c.is_ascii_hexdigit()) {
        trimmed.to_string()
    } else {
        std::fs::read_to_string(Path::new(trimmed))
            .map_err(|error| format!("Cannot read key file {trimmed}: {error}"))?
            .trim()
            .to_string()
    };
    let bytes =
        hex::decode(&text).map_err(|_| "Private key must be 64 hex characters".to_string())?;
    let array: [u8; 32] = bytes
        .try_into()
        .map_err(|_| "Private key must be 32 bytes".to_string())?;
    Ok(SigningKey::from_bytes(&array))
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) {}
