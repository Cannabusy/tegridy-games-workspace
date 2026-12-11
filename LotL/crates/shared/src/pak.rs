//! `content.pak`: the content folder packed into one file for players, and the reads that use it.
//!
//! A tester's install holds `LotL.exe`, `content.pak` and nothing browsable: the launcher builds
//! the pack from the update's files (`launcher/app`), and the client mounts it at start
//! (`mount`). Every content read in the client goes through `read`, `read_to_string`,
//! `read_dir`, `is_file` and `is_dir` here, which look in the mounted pack for paths under its
//! root and fall back to the disk for everything else, so the source tree's `content/` folder,
//! the editor and the server keep working on plain files.
//!
//! Layout (little-endian):
//!   "LOTLPAK1"  u64 index offset  [data of every file]  [index]
//!   index:      u32 count, then per file: u16 name length, name (UTF-8, `/`-separated,
//!               relative to the content folder), u64 offset, u64 length, 32-byte SHA-256.
//! Names and data are scrambled with a keystream, so the pack does not open as an archive and
//! its images do not show up in a file search. It keeps casual eyes out; it is not encryption.
use std::collections::BTreeMap;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Component, Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const MAGIC: &[u8; 8] = b"LOTLPAK1";
const KEY: u64 = 0x4c6f_744c_2d4c_616e; // "LotL-Lan"

#[derive(Clone, Debug)]
pub struct Entry {
    pub offset: u64,
    pub len: u64,
    pub sha256: [u8; 32],
}

pub struct Pak {
    file: Mutex<File>,
    entries: BTreeMap<String, Entry>,
}

fn stream(seed: u64, data: &mut [u8]) {
    // xorshift64*, seeded per file, so files can be read alone and in any order.
    let mut s = seed ^ KEY;
    if s == 0 {
        s = KEY;
    }
    for chunk in data.chunks_mut(8) {
        s ^= s >> 12;
        s ^= s << 25;
        s ^= s >> 27;
        let k = s.wrapping_mul(0x2545_f491_4f6c_dd1d).to_le_bytes();
        for (b, k) in chunk.iter_mut().zip(k) {
            *b ^= k;
        }
    }
}

fn bad(msg: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, msg.to_string())
}

impl Pak {
    pub fn open(path: &Path) -> io::Result<Pak> {
        let mut f = File::open(path)?;
        let mut head = [0u8; 16];
        f.read_exact(&mut head)?;
        if &head[..8] != MAGIC {
            return Err(bad("not a LotL content pack"));
        }
        let index_at = u64::from_le_bytes(head[8..16].try_into().unwrap());
        let end = f.seek(SeekFrom::End(0))?;
        if index_at < 16 || index_at > end {
            return Err(bad("content pack is damaged"));
        }
        f.seek(SeekFrom::Start(index_at))?;
        let mut index = Vec::new();
        f.read_to_end(&mut index)?;
        stream(index_at, &mut index);
        let mut at = 0usize;
        let mut take = |n: usize| -> io::Result<&[u8]> {
            let s = index.get(at..at + n).ok_or_else(|| bad("content pack index is damaged"))?;
            at += n;
            Ok(s)
        };
        let count = u32::from_le_bytes(take(4)?.try_into().unwrap());
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let n = u16::from_le_bytes(take(2)?.try_into().unwrap()) as usize;
            let name = String::from_utf8(take(n)?.to_vec()).map_err(|_| bad("content pack name is not UTF-8"))?;
            let offset = u64::from_le_bytes(take(8)?.try_into().unwrap());
            let len = u64::from_le_bytes(take(8)?.try_into().unwrap());
            let sha256: [u8; 32] = take(32)?.try_into().unwrap();
            if offset.checked_add(len).is_none_or(|e| e > index_at) {
                return Err(bad("content pack entry is out of range"));
            }
            entries.insert(name, Entry { offset, len, sha256 });
        }
        Ok(Pak { file: Mutex::new(f), entries })
    }

    pub fn entries(&self) -> &BTreeMap<String, Entry> {
        &self.entries
    }

    pub fn get(&self, name: &str) -> Option<Vec<u8>> {
        let e = self.entries.get(name)?;
        let mut data = vec![0u8; e.len as usize];
        let mut f = self.file.lock().unwrap();
        f.seek(SeekFrom::Start(e.offset)).ok()?;
        f.read_exact(&mut data).ok()?;
        drop(f);
        stream(e.offset, &mut data);
        Some(data)
    }
}

/// Writes a pack: `add` each file, then `finish`.
pub struct Writer {
    out: io::BufWriter<File>,
    at: u64,
    index: Vec<(String, Entry)>,
}

impl Writer {
    pub fn create(path: &Path) -> io::Result<Writer> {
        let mut out = io::BufWriter::new(File::create(path)?);
        out.write_all(MAGIC)?;
        out.write_all(&0u64.to_le_bytes())?;
        Ok(Writer { out, at: 16, index: Vec::new() })
    }

    pub fn add(&mut self, name: &str, data: &[u8], sha256: [u8; 32]) -> io::Result<()> {
        let mut buf = data.to_vec();
        stream(self.at, &mut buf);
        self.out.write_all(&buf)?;
        self.index.push((name.to_string(), Entry { offset: self.at, len: data.len() as u64, sha256 }));
        self.at += data.len() as u64;
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<()> {
        let mut index = Vec::new();
        index.extend((self.index.len() as u32).to_le_bytes());
        for (name, e) in &self.index {
            index.extend((name.len() as u16).to_le_bytes());
            index.extend(name.as_bytes());
            index.extend(e.offset.to_le_bytes());
            index.extend(e.len.to_le_bytes());
            index.extend(e.sha256);
        }
        stream(self.at, &mut index);
        self.out.write_all(&index)?;
        let mut f = self.out.into_inner().map_err(|e| e.into_error())?;
        f.seek(SeekFrom::Start(8))?;
        f.write_all(&self.at.to_le_bytes())?;
        f.sync_all()
    }
}

static MOUNT: OnceLock<(PathBuf, Pak)> = OnceLock::new();

/// Serves reads under `root` (the client's content folder path) from the pack at `pak`.
pub fn mount(root: &Path, pak: &Path) -> io::Result<()> {
    let p = Pak::open(pak)?;
    let _ = MOUNT.set((root.to_path_buf(), p));
    Ok(())
}

pub fn mounted() -> bool {
    MOUNT.get().is_some()
}

/// The pack and the name inside it for `path`, when a pack is mounted over it.
fn inside(path: &Path) -> Option<(&'static Pak, String)> {
    let (root, pak) = MOUNT.get()?;
    let rel = path.strip_prefix(root).ok()?;
    let mut parts = Vec::new();
    for c in rel.components() {
        match c {
            Component::Normal(s) => parts.push(s.to_str()?),
            Component::CurDir => {}
            _ => return None,
        }
    }
    Some((pak, parts.join("/")))
}

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let path = path.as_ref();
    match inside(path) {
        Some((pak, name)) => pak.get(&name).ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, format!("{name} is not in content.pak"))),
        None => std::fs::read(path),
    }
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|_| bad("not UTF-8"))
}

pub fn is_file(path: impl AsRef<Path>) -> bool {
    let path = path.as_ref();
    match inside(path) {
        Some((pak, name)) => pak.entries.contains_key(&name),
        None => path.is_file(),
    }
}

pub fn is_dir(path: impl AsRef<Path>) -> bool {
    let path = path.as_ref();
    match inside(path) {
        Some((pak, name)) => name.is_empty() || pak.entries.range(format!("{name}/")..).next().is_some_and(|(k, _)| k.starts_with(&format!("{name}/"))),
        None => path.is_dir(),
    }
}

pub fn exists(path: impl AsRef<Path>) -> bool {
    is_file(&path) || is_dir(&path)
}

/// The paths directly inside `path` (files and folders), sorted.
pub fn read_dir(path: impl AsRef<Path>) -> io::Result<Vec<PathBuf>> {
    let path = path.as_ref();
    match inside(path) {
        Some((pak, name)) => {
            let prefix = if name.is_empty() { String::new() } else { format!("{name}/") };
            let mut out: Vec<PathBuf> = Vec::new();
            for k in pak.entries.range(prefix.clone()..).map(|(k, _)| k).take_while(|k| k.starts_with(&prefix)) {
                let child = k[prefix.len()..].split('/').next().unwrap_or("");
                let p = path.join(child);
                if out.last() != Some(&p) {
                    out.push(p);
                }
            }
            if out.is_empty() && !name.is_empty() {
                return Err(io::Error::new(io::ErrorKind::NotFound, format!("{name} is not in content.pak")));
            }
            Ok(out)
        }
        None => {
            let mut v: Vec<PathBuf> = std::fs::read_dir(path)?.flatten().map(|e| e.path()).collect();
            v.sort();
            Ok(v)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pack_round_trips_and_hides_its_contents() {
        let dir = std::env::temp_dir().join(format!("lotl-pak-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("content.pak");
        let files = [("enemies.json", b"{\"a\":1}".to_vec()), ("sprites/chars/x/Idle.png", vec![0x89, b'P', b'N', b'G', 1, 2, 3]), ("sprites/fx/y.png", vec![9; 100])];
        let mut w = Writer::create(&path).unwrap();
        for (n, d) in &files {
            w.add(n, d, [d.len() as u8; 32]).unwrap();
        }
        w.finish().unwrap();
        let raw = std::fs::read(&path).unwrap();
        assert!(!raw.windows(3).any(|w| w == b"PNG"), "data is scrambled");
        assert!(!raw.windows(7).any(|w| w == b"enemies"), "names are scrambled");
        let p = Pak::open(&path).unwrap();
        for (n, d) in &files {
            assert_eq!(p.get(n).as_ref(), Some(d));
            assert_eq!(p.entries()[*n].sha256, [d.len() as u8; 32]);
        }
        assert!(p.get("missing").is_none());

        let root = dir.join("content");
        mount(&root, &path).unwrap();
        assert_eq!(read(root.join("sprites/fx/y.png")).unwrap(), vec![9; 100]);
        assert_eq!(read_to_string(root.join("enemies.json")).unwrap(), "{\"a\":1}");
        assert!(is_dir(root.join("sprites")) && is_dir(&root) && !is_dir(root.join("sprit")));
        assert!(is_file(root.join("sprites/chars/x/Idle.png")) && !is_file(root.join("sprites")));
        assert_eq!(read_dir(root.join("sprites")).unwrap(), vec![root.join("sprites/chars"), root.join("sprites/fx")]);
        assert_eq!(read_dir(&root).unwrap(), vec![root.join("enemies.json"), root.join("sprites")]);
        // Paths outside the mount still read from disk.
        assert!(read(dir.join("content.pak")).is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
