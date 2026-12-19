//! The disk work of friends, whispers and clans, on a thread of its own.
//!
//! Friends, whispers and clans talk to the other worlds on the machine through small files
//! (`social.rs`, `clans.rs`). Reading and writing them on the game thread put every disk
//! hiccup into a tick: on the test server two worlds, one with nobody on, both stopped for
//! 0.65 and 1.1 s at the same tick, inside the friends refresh, while the work itself takes
//! well under a millisecond (`dev.rs` `pause_probe`). So the game thread now only hands jobs
//! to this thread and picks up what it has read, never waiting:
//!
//! * writes (a friends list, a whisper or clan line for another world, a clan, this world's
//!   presence) go out in order, each whole: to a temporary file, then renamed into place;
//! * reads (the presence of the other worlds, mail for this world, the clans folder, a list
//!   for someone who just came on) are asked for, and the answer is picked up on a later
//!   tick. One of each kind is in flight at a time, so a stuck disk queues nothing up.
//!
//! The jobs run in the order they were handed over, so a read asked for after a write sees it.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, SystemTime};

pub enum Job {
    /// Write a whole file (to `<path>.tmp`, then renamed; the folder is made if missing).
    Write { path: PathBuf, body: String },
    /// Write a whole file under a temporary name, then rename it to `to` (mail: readers only
    /// pick up `.msg` files, so they never see half of one).
    WriteAs { tmp: PathBuf, to: PathBuf, body: String },
    Remove(PathBuf),
    /// Append to a file (made if missing): `deleted.tsv` (SEC-08).
    Append { path: PathBuf, body: String },
    /// Add a fallen character to its account's Graveyard (`graveyard::bury`: an append and a
    /// trim), off the game thread (STAB-012 finding 2).
    Bury { dir: PathBuf, account: String, entry: lw_protocol::auth::FallenEntry },
    /// Write this world's presence file, then read the other worlds' fresh ones.
    Presence { dir: PathBuf, me: String, body: String, stale: Duration },
    /// Read and remove every `.msg` file in a folder.
    Mail { dir: PathBuf },
    /// Read the `.tsv` files of a folder that changed since the last scan.
    Scan { dir: PathBuf, seq: u64 },
    /// Read one file (a friends or ignore list). `kind` and `key` are echoed back.
    Load { path: PathBuf, kind: u8, key: String },
    /// Tests: answer once every job before this one is done.
    #[allow(dead_code)]
    Sync(Sender<()>),
    /// Tests: stand still this long, like a disk that stops answering.
    #[allow(dead_code)]
    Stall(Duration),
}

pub enum News {
    /// The other worlds' presence files: (file stem, body).
    Presence(Vec<(String, String)>),
    Mail(Vec<String>),
    /// Files that changed since the last scan (stem, body or None if unreadable), and every
    /// stem now in the folder.
    Scan { seq: u64, changed: Vec<(String, Option<String>)>, seen: Vec<String> },
    Loaded(u8, String, String),
}

pub struct SideDisk {
    jobs: Sender<Job>,
    news: Receiver<News>,
}

impl SideDisk {
    pub fn start(name: &str) -> SideDisk {
        let (jobs, rx) = channel::<Job>();
        let (tx, news) = channel::<News>();
        let _ = std::thread::Builder::new().name(format!("{name} disk")).spawn(move || work(rx, tx));
        SideDisk { jobs, news }
    }

    pub fn send(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    /// Everything read so far, without waiting.
    pub fn news(&self) -> Vec<News> {
        self.news.try_iter().collect()
    }

    /// Tests: wait until every job handed over so far is done.
    #[cfg(test)]
    pub fn settle(&self) {
        let (tx, rx) = channel();
        self.send(Job::Sync(tx));
        let _ = rx.recv_timeout(Duration::from_secs(10));
    }
}

fn write_whole(path: &std::path::Path, tmp: &std::path::Path, body: &str) -> bool {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::write(tmp, body).and_then(|_| std::fs::rename(tmp, path)).is_ok()
}

fn work(jobs: Receiver<Job>, news: Sender<News>) {
    // Modified times of the scanned files, by folder, so only changed ones are read again.
    let mut stamps: HashMap<PathBuf, HashMap<String, Option<SystemTime>>> = HashMap::new();
    for job in jobs {
        let said = match job {
            Job::Write { path, body } => {
                let tmp = path.with_extension("tmp");
                write_whole(&path, &tmp, &body);
                Ok(())
            }
            Job::WriteAs { tmp, to, body } => {
                write_whole(&to, &tmp, &body);
                Ok(())
            }
            Job::Append { path, body } => {
                use std::io::Write;
                if let Some(dir) = path.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(body.as_bytes()));
                Ok(())
            }
            Job::Remove(path) => {
                let _ = std::fs::remove_file(path);
                Ok(())
            }
            Job::Bury { dir, account, entry } => {
                crate::graveyard::bury(&dir, &account, &entry);
                Ok(())
            }
            Job::Presence { dir, me, body, stale } => {
                let path = dir.join(format!("{me}.tsv"));
                write_whole(&path, &path.with_extension("tsv.tmp"), &body);
                let mut out = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let path = e.path();
                        if path.extension().is_none_or(|x| x != "tsv") {
                            continue;
                        }
                        let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
                        let fresh = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < stale);
                        if stem == me || !fresh {
                            continue;
                        }
                        out.push((stem, std::fs::read_to_string(&path).unwrap_or_default()));
                    }
                }
                news.send(News::Presence(out))
            }
            Job::Mail { dir } => {
                let mut bodies = Vec::new();
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    let mut files: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "msg")).collect();
                    files.sort();
                    for path in files {
                        if let Ok(body) = std::fs::read_to_string(&path) {
                            bodies.push(body);
                        }
                        let _ = std::fs::remove_file(&path);
                    }
                }
                news.send(News::Mail(bodies))
            }
            Job::Scan { dir, seq } => {
                let known = stamps.entry(dir.clone()).or_default();
                let (mut changed, mut seen) = (Vec::new(), Vec::new());
                if let Ok(rd) = std::fs::read_dir(&dir) {
                    for e in rd.flatten() {
                        let path = e.path();
                        if path.extension().is_none_or(|x| x != "tsv") {
                            continue;
                        }
                        let Some(stem) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
                        let stamp = e.metadata().and_then(|m| m.modified()).ok();
                        seen.push(stem.clone());
                        if stamp.is_some() && known.get(&stem) == Some(&stamp) {
                            continue;
                        }
                        known.insert(stem.clone(), stamp);
                        changed.push((stem, std::fs::read_to_string(&path).ok()));
                    }
                }
                known.retain(|k, _| seen.contains(k));
                news.send(News::Scan { seq, changed, seen })
            }
            Job::Load { path, kind, key } => news.send(News::Loaded(kind, key, std::fs::read_to_string(path).unwrap_or_default())),
            Job::Stall(d) => {
                std::thread::sleep(d);
                Ok(())
            }
            Job::Sync(done) => {
                let _ = done.send(());
                Ok(())
            }
        };
        if said.is_err() {
            return;
        }
    }
}
