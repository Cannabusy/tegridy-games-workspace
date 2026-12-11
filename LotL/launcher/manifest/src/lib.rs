//! The update manifest: what a release contains and how the launcher trusts it.
//!
//! On the update server (`https://updates.tegridy.games/<channel>/`):
//!   manifest.json     `Signed { body, sig }`: `body` is the `Manifest` as JSON text, `sig` the
//!                     base64 ed25519 signature of exactly those bytes. One file, so a reader
//!                     never sees a body and signature from different releases.
//!   files/<sha256>    every file of every release, named by its SHA-256 (lowercase hex).
//! The launcher has the public key built in, checks the signature, then checks each downloaded
//! file against its hash, so the files can come over any connection.
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct FileEntry {
    /// Path inside the game folder, with `/` separators (e.g. `content/enemies.json`).
    pub path: String,
    pub sha256: String,
    pub size: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct Manifest {
    /// The release's commit (short), shown in the launcher.
    pub version: String,
    /// The game's files; the launcher installs them into its game folder.
    pub files: Vec<FileEntry>,
    /// The newest launcher; a launcher whose own hash differs replaces itself with this.
    pub launcher: FileEntry,
    /// The program the launcher starts, a path from `files`.
    pub exe: String,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Signed {
    pub body: String,
    pub sig: String,
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

pub fn sha256_file(path: &Path) -> std::io::Result<(String, u64)> {
    let mut f = std::fs::File::open(path)?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut size = 0u64;
    loop {
        let n = f.read(&mut buf)?;
        if n == 0 {
            break;
        }
        size += n as u64;
        h.update(&buf[..n]);
    }
    Ok((hex(&h.finalize()), size))
}

/// SHA-256 fed in pieces, for files hashed while they download.
pub struct StreamHasher(Sha256);

impl StreamHasher {
    pub fn new() -> Self {
        StreamHasher(Sha256::new())
    }
    pub fn update(&mut self, bytes: &[u8]) {
        self.0.update(bytes);
    }
    pub fn hex(self) -> String {
        hex(&self.0.finalize())
    }
}

impl Default for StreamHasher {
    fn default() -> Self {
        Self::new()
    }
}

/// The raw 32 bytes of a lowercase hex SHA-256.
pub fn sha256_bytes(hex: &str) -> Option<[u8; 32]> {
    if hex.len() != 64 {
        return None;
    }
    let mut out = [0u8; 32];
    for (i, b) in out.iter_mut().enumerate() {
        *b = u8::from_str_radix(&hex[2 * i..2 * i + 2], 16).ok()?;
    }
    Some(out)
}

pub fn hex_of(bytes: &[u8]) -> String {
    hex(bytes)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// A safe relative path: no `..`, no drive or root, only `/`-separated plain parts.
pub fn safe_path(p: &str) -> bool {
    !p.is_empty()
        && !p.starts_with('/')
        && !p.contains('\\')
        && !p.contains(':')
        && p.split('/').all(|part| !part.is_empty() && part != "." && part != "..")
}

pub fn signing_key_from_b64(s: &str) -> Result<SigningKey, String> {
    let bytes: [u8; 32] = B64.decode(s.trim()).map_err(|e| e.to_string())?.try_into().map_err(|_| "signing key must be 32 bytes".to_string())?;
    Ok(SigningKey::from_bytes(&bytes))
}

pub use ed25519_dalek::SigningKey as SigningKeyType;

pub fn secret_b64(key: &SigningKey) -> String {
    B64.encode(key.to_bytes())
}

pub fn public_key_b64(key: &SigningKey) -> String {
    B64.encode(key.verifying_key().to_bytes())
}

pub fn sign(manifest: &Manifest, key: &SigningKey) -> String {
    let body = serde_json::to_string_pretty(manifest).expect("manifest serializes");
    let sig = B64.encode(key.sign(body.as_bytes()).to_bytes());
    serde_json::to_string_pretty(&Signed { body, sig }).expect("signed serializes")
}

/// Checks `signed_json` against the base64 public key and returns the manifest inside it.
pub fn verify(signed_json: &[u8], public_b64: &str) -> Result<Manifest, String> {
    let signed: Signed = serde_json::from_slice(signed_json).map_err(|e| format!("manifest is not valid: {e}"))?;
    let pk: [u8; 32] = B64.decode(public_b64.trim()).map_err(|e| e.to_string())?.try_into().map_err(|_| "bad public key".to_string())?;
    let pk = VerifyingKey::from_bytes(&pk).map_err(|e| e.to_string())?;
    let sig: [u8; 64] = B64.decode(signed.sig.trim()).map_err(|e| e.to_string())?.try_into().map_err(|_| "bad signature".to_string())?;
    pk.verify(signed.body.as_bytes(), &Signature::from_bytes(&sig)).map_err(|_| "the update's signature does not match".to_string())?;
    let m: Manifest = serde_json::from_str(&signed.body).map_err(|e| format!("manifest body is not valid: {e}"))?;
    if !m.files.iter().all(|f| safe_path(&f.path)) || !safe_path(&m.exe) || !m.files.iter().any(|f| f.path == m.exe) {
        return Err("manifest lists an unsafe path".into());
    }
    Ok(m)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Manifest {
        let f = FileEntry { path: "LotL.exe".into(), sha256: sha256_hex(b"x"), size: 1 };
        Manifest { version: "abc1234".into(), files: vec![f.clone()], launcher: FileEntry { path: "LotL Launcher.exe".into(), ..f }, exe: "LotL.exe".into() }
    }

    #[test]
    fn signed_manifest_verifies_and_tampering_fails() {
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let pk = public_key_b64(&key);
        let signed = sign(&sample(), &key);
        assert_eq!(verify(signed.as_bytes(), &pk).unwrap(), sample());
        let tampered = signed.replace("abc1234", "abc1235");
        assert!(verify(tampered.as_bytes(), &pk).is_err());
        let other = public_key_b64(&SigningKey::from_bytes(&[8u8; 32]));
        assert!(verify(signed.as_bytes(), &other).is_err());
    }

    #[test]
    fn unsafe_paths_are_refused() {
        for p in ["../x", "/etc/x", "a/../b", "C:/x", "a\\b", "", "a//b"] {
            assert!(!safe_path(p), "{p}");
        }
        assert!(safe_path("content/sprites/a.png"));
        let key = SigningKey::from_bytes(&[7u8; 32]);
        let mut m = sample();
        m.files[0].path = "../evil.exe".into();
        m.exe = m.files[0].path.clone();
        assert!(verify(sign(&m, &key).as_bytes(), &public_key_b64(&key)).is_err());
    }
}
