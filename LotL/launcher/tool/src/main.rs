//! lotl-release: makes a release's update files and signs its manifest.
//!
//!   lotl-release pubkey --key KEYFILE
//!       Prints the base64 public key, making KEYFILE (a new random key) if it does not exist.
//!       The key stays on the update server; the launcher is built with the public key.
//!   lotl-release build --game DIR --launcher FILE --exe LotL.exe --version V --out OUT
//!       Writes OUT/body.json (the unsigned manifest) and OUT/files/<sha256> for every file.
//!   lotl-release sign --key KEYFILE --body OUT/body.json --out manifest.json
//!       Signs body.json into the manifest the launcher downloads.
//!   lotl-release pack --dir content --out content.pak
//!       Packs a content folder the way the launcher does (to test the game on a pack).
use lotl_manifest::{public_key_b64, sha256_file, sign, signing_key_from_b64, FileEntry, Manifest};
use std::path::{Path, PathBuf};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let need = |name: &str| value(name).unwrap_or_else(|| fail(&format!("missing {name}")));
    let result = match args.first().map(String::as_str) {
        Some("pubkey") => pubkey(Path::new(&need("--key"))),
        Some("build") => build(Path::new(&need("--game")), Path::new(&need("--launcher")), &need("--exe"), &need("--version"), Path::new(&need("--out"))),
        Some("pack") => pack(Path::new(&need("--dir")), Path::new(&need("--out"))),
        Some("sign") => sign_body(Path::new(&need("--key")), Path::new(&need("--body")), Path::new(&need("--out"))),
        _ => Err("usage: lotl-release pubkey|build|sign (see the source for arguments)".into()),
    };
    if let Err(e) = result {
        fail(&e);
    }
}

fn fail(msg: &str) -> ! {
    eprintln!("lotl-release: {msg}");
    std::process::exit(1);
}

fn read_key(path: &Path) -> Result<lotl_manifest::SigningKeyType, String> {
    signing_key_from_b64(&std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?)
}

fn pubkey(path: &Path) -> Result<(), String> {
    if !path.exists() {
        let mut seed = [0u8; 32];
        use std::io::Read;
        std::fs::File::open("/dev/urandom").and_then(|mut f| f.read_exact(&mut seed)).map_err(|e| e.to_string())?;
        let key = lotl_manifest::SigningKeyType::from_bytes(&seed);
        std::fs::write(path, lotl_manifest::secret_b64(&key)).map_err(|e| e.to_string())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
    }
    println!("{}", public_key_b64(&read_key(path)?));
    Ok(())
}

fn walk(dir: &Path, base: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<_> = std::fs::read_dir(dir)?.collect::<Result<_, _>>()?;
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let p = e.path();
        if p.is_dir() {
            walk(&p, base, out)?;
        } else {
            out.push(p.strip_prefix(base).unwrap().to_path_buf());
        }
    }
    Ok(())
}

fn entry(path: &Path, name: String, files: &Path) -> Result<FileEntry, String> {
    let (sha256, size) = sha256_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let dest = files.join(&sha256);
    if !dest.exists() {
        std::fs::copy(path, &dest).map_err(|e| e.to_string())?;
    }
    Ok(FileEntry { path: name, sha256, size })
}

fn build(game: &Path, launcher: &Path, exe: &str, version: &str, out: &Path) -> Result<(), String> {
    let files_dir = out.join("files");
    std::fs::create_dir_all(&files_dir).map_err(|e| e.to_string())?;
    let mut rel = Vec::new();
    walk(game, game, &mut rel).map_err(|e| e.to_string())?;
    let mut files = Vec::new();
    for r in rel {
        let name = r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        files.push(entry(&game.join(&r), name, &files_dir)?);
    }
    let launcher_name = launcher.file_name().unwrap().to_string_lossy().into_owned();
    let manifest = Manifest { version: version.into(), launcher: entry(launcher, launcher_name, &files_dir)?, files, exe: exe.into() };
    if !manifest.files.iter().any(|f| f.path == exe) {
        return Err(format!("{exe} is not in {}", game.display()));
    }
    let total: u64 = manifest.files.iter().map(|f| f.size).sum();
    std::fs::write(out.join("body.json"), serde_json::to_string_pretty(&manifest).unwrap()).map_err(|e| e.to_string())?;
    println!("{} files, {:.1} MB, version {version}", manifest.files.len(), total as f64 / 1e6);
    Ok(())
}

fn sign_body(key: &Path, body: &Path, out: &Path) -> Result<(), String> {
    let manifest: Manifest = serde_json::from_slice(&std::fs::read(body).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let key = read_key(key)?;
    let signed = sign(&manifest, &key);
    lotl_manifest::verify(signed.as_bytes(), &public_key_b64(&key))?;
    let tmp = out.with_extension("tmp");
    std::fs::write(&tmp, signed).map_err(|e| e.to_string())?;
    std::fs::rename(&tmp, out).map_err(|e| e.to_string())?;
    println!("signed {} ({})", out.display(), manifest.version);
    Ok(())
}

fn pack(dir: &Path, out: &Path) -> Result<(), String> {
    let mut rel = Vec::new();
    walk(dir, dir, &mut rel).map_err(|e| e.to_string())?;
    let mut w = lw_shared::pak::Writer::create(out).map_err(|e| e.to_string())?;
    for r in &rel {
        let name = r.components().map(|c| c.as_os_str().to_string_lossy().into_owned()).collect::<Vec<_>>().join("/");
        let data = std::fs::read(dir.join(r)).map_err(|e| e.to_string())?;
        let sha = lotl_manifest::sha256_bytes(&lotl_manifest::sha256_hex(&data)).unwrap();
        w.add(&name, &data, sha).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?;
    println!("packed {} files into {}", rel.len(), out.display());
    Ok(())
}
