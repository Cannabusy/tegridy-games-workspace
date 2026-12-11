//! The update itself, run on a worker thread while the splash shows its progress.
use lotl_manifest::{sha256_file, verify, FileEntry};
use serde::{Deserialize, Serialize};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Downloads at once.
const PARALLEL: usize = 8;
use std::time::Duration;

#[derive(Clone, Debug)]
pub enum Phase {
    Working,
    /// Everything is current: start this program.
    Play(PathBuf),
    /// The launcher replaced itself: start the new one.
    Restart(PathBuf),
    /// Could not update. `offline` is an installed game that can still start.
    Failed { msg: String, offline: Option<PathBuf> },
}

#[derive(Clone, Debug)]
pub struct Progress {
    pub label: String,
    pub fraction: f32,
    pub phase: Phase,
    pub version: String,
}

pub type Shared = Arc<Mutex<Progress>>;

pub fn shared() -> Shared {
    Arc::new(Mutex::new(Progress { label: "Starting…".into(), fraction: 0.0, phase: Phase::Working, version: String::new() }))
}

fn set(p: &Shared, label: impl Into<String>, fraction: f32) {
    let mut g = p.lock().unwrap();
    g.label = label.into();
    g.fraction = fraction.clamp(0.0, 1.0);
}

pub struct Config {
    pub url: String,
    pub public_key: String,
    pub dir: PathBuf,
    /// Steam (or --offline) keeps the files it has and never updates itself.
    pub no_updates: bool,
}

/// What is installed, kept beside the game so the next update knows which files it owns.
#[derive(Serialize, Deserialize, Default)]
struct Installed {
    version: String,
    exe: String,
    files: Vec<String>,
}

fn installed(dir: &Path) -> Option<Installed> {
    serde_json::from_slice(&std::fs::read(dir.join("installed.json")).ok()?).ok()
}

fn installed_exe(dir: &Path) -> Option<PathBuf> {
    let i = installed(dir)?;
    let exe = dir.join(&i.exe);
    exe.is_file().then_some(exe)
}

pub fn run(cfg: Config, p: Shared) {
    let phase = match update(&cfg, &p) {
        Ok(phase) => phase,
        Err(msg) => Phase::Failed { msg, offline: installed_exe(&cfg.dir) },
    };
    let mut g = p.lock().unwrap();
    g.fraction = 1.0;
    g.phase = phase;
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(60)).try_proxy_from_env(true).build()
}

fn get(agent: &ureq::Agent, url: &str) -> Result<Box<dyn Read + Send + Sync>, String> {
    match agent.get(url).call() {
        Ok(r) => Ok(r.into_reader()),
        Err(ureq::Error::Status(code, _)) => Err(format!("The update server answered {code} for {url}")),
        Err(e) => Err(format!("Can't reach the update server ({e}).")),
    }
}

fn update(cfg: &Config, p: &Shared) -> Result<Phase, String> {
    if cfg.no_updates {
        return installed_exe(&cfg.dir).map(Phase::Play).ok_or_else(|| "The game isn't installed yet.".to_string());
    }
    if cfg.public_key.is_empty() {
        return Err("This launcher was built without an update key, so it can't check for updates.".into());
    }
    set(p, "Checking for updates…", 0.02);
    let agent = agent();
    let mut body = Vec::new();
    get(&agent, &format!("{}/manifest.json", cfg.url))?.take(16 << 20).read_to_end(&mut body).map_err(|e| e.to_string())?;
    let m = verify(&body, &cfg.public_key)?;
    p.lock().unwrap().version = m.version.clone();

    // A newer launcher first: it may know how to install this release.
    if let Ok(me) = std::env::current_exe() {
        let (mine, _) = sha256_file(&me).map_err(|e| e.to_string())?;
        if mine != m.launcher.sha256 {
            set(p, "Updating the launcher…", 0.05);
            let new = me.with_extension("new");
            let size = m.launcher.size.max(1) as f32;
            let got = AtomicU64::new(0);
            download(&agent, cfg, &m.launcher, &new, &|n| {
                let g = got.fetch_add(n, Ordering::Relaxed) + n;
                set(p, "Updating the launcher…", 0.05 + 0.9 * g as f32 / size);
            })?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755));
            }
            let old = me.with_extension("old");
            let _ = std::fs::remove_file(&old);
            std::fs::rename(&me, &old).map_err(|e| format!("Can't replace the launcher: {e}"))?;
            if let Err(e) = std::fs::rename(&new, &me) {
                let _ = std::fs::rename(&old, &me);
                return Err(format!("Can't replace the launcher: {e}"));
            }
            return Ok(Phase::Restart(me));
        }
    }

    // Which files are missing or different. Loose files (LotL.exe) are checked on disk; the
    // content folder lives packed in content.pak, checked entry by entry. Hashing it all takes
    // about a second.
    std::fs::create_dir_all(&cfg.dir).map_err(|e| format!("Can't create {}: {e}", cfg.dir.display()))?;
    let staging = cfg.dir.join(".staging");
    let pak_path = cfg.dir.join(PAK);
    let old_pak = lw_shared::pak::Pak::open(&pak_path).ok();
    let total_check: u64 = m.files.iter().map(|f| f.size).sum::<u64>().max(1);
    let mut checked = 0u64;
    let mut need: Vec<(&FileEntry, PathBuf)> = Vec::new();
    let mut packed_ok: Vec<&FileEntry> = Vec::new();
    for f in &m.files {
        match packed_name(&f.path) {
            Some(name) => {
                let in_pak = old_pak.as_ref().and_then(|pk| pk.get(name)).is_some_and(|d| d.len() as u64 == f.size && lotl_manifest::sha256_hex(&d) == f.sha256);
                // An install from before content.pak has the file loose: reuse it.
                let loose = cfg.dir.join(&f.path);
                let on_disk = !in_pak && std::fs::metadata(&loose).is_ok_and(|m| m.len() == f.size) && sha256_file(&loose).is_ok_and(|(h, _)| h == f.sha256);
                if in_pak || on_disk {
                    packed_ok.push(f);
                } else if !need.iter().any(|(n, _)| n.sha256 == f.sha256 && packed_name(&n.path).is_some()) {
                    need.push((f, staging.join("pak").join(&f.sha256)));
                }
            }
            None => {
                let path = cfg.dir.join(&f.path);
                let current = match std::fs::metadata(&path) {
                    Ok(meta) if meta.len() == f.size => sha256_file(&path).map(|(h, _)| h == f.sha256).unwrap_or(false),
                    _ => false,
                };
                if !current {
                    need.push((f, path));
                }
            }
        }
        checked += f.size;
        set(p, "Checking game files…", 0.05 + 0.15 * checked as f32 / total_check as f32);
    }
    let packed: Vec<&FileEntry> = m.files.iter().filter(|f| packed_name(&f.path).is_some()).collect();
    let repack = !packed.is_empty() && (old_pak.is_none() || packed_ok.len() != packed.len() || old_pak.as_ref().is_some_and(|pk| pk.entries().len() != packed.len()));

    // Many small files: several downloads at once, so the wait is bandwidth, not round trips.
    let total: u64 = need.iter().map(|(f, _)| f.size).sum::<u64>().max(1);
    let done = AtomicU64::new(0);
    let files_done = AtomicUsize::new(0);
    let next = AtomicUsize::new(0);
    let failed: Mutex<Option<String>> = Mutex::new(None);
    let count = need.len();
    std::thread::scope(|s| {
        for _ in 0..PARALLEL.min(count.max(1)) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                if i >= count || failed.lock().unwrap().is_some() {
                    break;
                }
                let (f, dest) = &need[i];
                let progress = |n: u64| {
                    let d = done.fetch_add(n, Ordering::Relaxed) + n;
                    let k = files_done.load(Ordering::Relaxed);
                    set(p, format!("Downloading {k} of {count} files ({:.1} of {:.1} MB)", d as f64 / 1e6, total as f64 / 1e6), 0.2 + 0.8 * d as f32 / total as f32);
                };
                match download(&agent, cfg, f, dest, &progress) {
                    Ok(()) => {
                        files_done.fetch_add(1, Ordering::Relaxed);
                    }
                    Err(e) => {
                        failed.lock().unwrap().get_or_insert(e);
                    }
                }
            });
        }
    });
    if let Some(e) = failed.into_inner().unwrap() {
        return Err(e);
    }

    // Rebuild content.pak from the entries that were fine and the ones just downloaded.
    if repack {
        set(p, "Unpacking game files…", 0.97);
        let new = write_pak(&pak_path, &packed, old_pak.as_ref(), &staging.join("pak"), &cfg.dir)?;
        // Windows can't replace a file that is open, ours included.
        drop(old_pak);
        let _ = std::fs::remove_file(&pak_path);
        std::fs::rename(&new, &pak_path).map_err(|_| "Close Land of the Lost, then try again (the game is using its files).".to_string())?;
    } else {
        drop(old_pak);
    }

    // Remove files the last release installed that this one no longer has (and the loose
    // content folder of installs from before content.pak).
    let before = installed(&cfg.dir).unwrap_or_default();
    let mut files: Vec<String> = m.files.iter().filter(|f| packed_name(&f.path).is_none()).map(|f| f.path.clone()).collect();
    if !packed.is_empty() {
        files.push(PAK.to_string());
    }
    for old in before.files.iter().filter(|o| lotl_manifest::safe_path(o) && !files.contains(o)) {
        let _ = std::fs::remove_file(cfg.dir.join(old));
    }
    if before.files.iter().any(|o| o.starts_with("content/")) && !packed.is_empty() {
        let _ = std::fs::remove_dir_all(cfg.dir.join("content"));
    }
    let now = Installed { version: m.version.clone(), exe: m.exe.clone(), files };
    std::fs::write(cfg.dir.join("installed.json"), serde_json::to_vec_pretty(&now).unwrap()).map_err(|e| e.to_string())?;
    let _ = std::fs::remove_dir_all(&staging);
    set(p, if need.is_empty() && !repack { "Up to date" } else { "Update installed" }, 1.0);
    Ok(Phase::Play(cfg.dir.join(&m.exe)))
}

/// The game's content folder is installed packed into this file.
const PAK: &str = "content.pak";

/// The name inside content.pak for a manifest path, if it belongs in the pack.
fn packed_name(path: &str) -> Option<&str> {
    path.strip_prefix("content/")
}

fn write_pak(path: &Path, packed: &[&FileEntry], old: Option<&lw_shared::pak::Pak>, downloaded: &Path, dir: &Path) -> Result<PathBuf, String> {
    let new = path.with_extension("pak.new");
    let mut w = lw_shared::pak::Writer::create(&new).map_err(|e| format!("Can't write {}: {e}", new.display()))?;
    for f in packed {
        let name = packed_name(&f.path).unwrap();
        let data = match std::fs::read(downloaded.join(&f.sha256)) {
            Ok(d) => d,
            Err(_) => old
                .and_then(|pk| pk.entries().iter().find(|(_, e)| lotl_manifest::hex_of(&e.sha256) == f.sha256).and_then(|(n, _)| pk.get(n)))
                .or_else(|| std::fs::read(dir.join(&f.path)).ok())
                .ok_or_else(|| format!("{name} went missing while updating. Try again."))?,
        };
        if lotl_manifest::sha256_hex(&data) != f.sha256 {
            return Err(format!("{name} is damaged. Try again."));
        }
        let sha = lotl_manifest::sha256_bytes(&f.sha256).unwrap_or([0; 32]);
        w.add(name, &data, sha).map_err(|e| e.to_string())?;
    }
    w.finish().map_err(|e| e.to_string())?;
    Ok(new)
}

/// Downloads `f` to `dest` through a staging file, checking its hash before it is moved in.
fn download(agent: &ureq::Agent, cfg: &Config, f: &FileEntry, dest: &Path, progress: &dyn Fn(u64)) -> Result<(), String> {
    use sha2_shim::Hasher;
    let staging = cfg.dir.join(".staging");
    std::fs::create_dir_all(&staging).map_err(|e| e.to_string())?;
    static PART: AtomicUsize = AtomicUsize::new(0);
    let part = staging.join(format!("{}-{}.part", f.sha256, PART.fetch_add(1, Ordering::Relaxed)));
    let mut reader = get(agent, &format!("{}/files/{}", cfg.url, f.sha256))?;
    let mut out = std::fs::File::create(&part).map_err(|e| e.to_string())?;
    let mut hasher = Hasher::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let name = f.path.rsplit('/').next().unwrap_or(&f.path).to_string();
    loop {
        let n = reader.read(&mut buf).map_err(|e| format!("Download interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        got += n as u64;
        if got > f.size {
            return Err(format!("{name} is larger than the update says"));
        }
        progress(n as u64);
    }
    out.sync_all().map_err(|e| e.to_string())?;
    drop(out);
    if got != f.size || hasher.hex() != f.sha256 {
        let _ = std::fs::remove_file(&part);
        return Err(format!("{name} arrived damaged. Try again."));
    }
    if let Some(dir) = dest.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(dest);
    std::fs::rename(&part, dest).map_err(|e| format!("Can't install {name}: {e}"))
}

/// Streaming SHA-256 through the manifest crate's dependency.
mod sha2_shim {
    pub use lotl_manifest::StreamHasher as Hasher;
}
