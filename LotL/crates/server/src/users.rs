//! Player accounts: usernames and password hashes, in `users.tsv`, and the thread that checks
//! sign-ins so the slow, deliberate hashing never holds up a tick or a socket.
//!
//! One line per account, tab-separated `key=value` like the character saves:
//! `user=Austin  salt=<hex>  hash=<hex>  iter=12000  made=<unix seconds>`.
//! New accounts are appended, never rewritten, so every world server on a machine can share one
//! file: each re-reads it when it changes. What is stored is `PBKDF2(login key, salt)`; the
//! login key is itself a hash of the password (see `lw_protocol::auth`), so the password is
//! never on the wire or on disk.

use crate::game::{Cmd, Reply};
use lw_protocol::auth::*;
use std::collections::{BTreeMap, HashMap};
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Instant, SystemTime};

/// Wrong passwords allowed for one username inside `LOCK_SECS` before it is locked for that long.
const MAX_FAILS: u32 = 5;
const LOCK_SECS: u64 = 60;

#[derive(Clone, Debug, PartialEq)]
pub struct User {
    /// As it was typed when the account was made. Sign-in ignores case.
    pub name: String,
    pub salt: Vec<u8>,
    pub hash: [u8; 32],
    pub iter: u32,
}

pub struct Users {
    path: PathBuf,
    /// By lowercase name.
    map: BTreeMap<String, User>,
    stamp: Option<SystemTime>,
    fails: HashMap<String, (u32, Instant)>,
    /// Banned accounts (`bans.txt` beside the accounts file), refused at sign-in.
    bans: crate::admin::NameList,
}

fn parse(line: &str) -> Option<User> {
    let mut u = User { name: String::new(), salt: Vec::new(), hash: [0; 32], iter: ITERATIONS };
    for field in line.split('\t') {
        let (k, v) = field.split_once('=')?;
        match k {
            "user" => u.name = v.to_string(),
            "salt" => u.salt = unhex(v)?,
            "hash" => u.hash = unhex(v)?.try_into().ok()?,
            "iter" => u.iter = v.parse().ok()?,
            _ => {}
        }
    }
    (valid_name(&u.name) && !u.salt.is_empty()).then_some(u)
}

/// Random bytes from the operating system, through the standard library's hash seeding.
fn random_bytes<const N: usize>() -> [u8; N] {
    let mut out = [0u8; N];
    for (i, chunk) in out.chunks_mut(8).enumerate() {
        let mut h = std::collections::hash_map::RandomState::new().build_hasher();
        h.write_usize(i);
        h.write_u128(SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos()));
        let v = h.finish().to_le_bytes();
        chunk.copy_from_slice(&v[..chunk.len()]);
    }
    out
}

/// Two hashes compared without stopping at the first difference.
fn same(a: &[u8; 32], b: &[u8; 32]) -> bool {
    a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

impl Users {
    pub fn open(path: &Path) -> Users {
        let bans = crate::admin::NameList::bans(path.parent().unwrap_or(Path::new(".")));
        let mut u = Users { path: path.to_path_buf(), map: BTreeMap::new(), stamp: None, fails: HashMap::new(), bans };
        u.refresh();
        u
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Read the file again if another server (or this one) has added to it.
    fn refresh(&mut self) {
        let stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if stamp.is_some() && stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        let Ok(text) = std::fs::read_to_string(&self.path) else { return };
        for line in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
            match parse(line) {
                Some(u) => {
                    // The first line for a name wins: a later duplicate cannot take an account.
                    self.map.entry(u.name.to_ascii_lowercase()).or_insert(u);
                }
                None => eprintln!("  users: a line could not be read and was skipped: {line:.40}"),
            }
        }
    }

    fn create(&mut self, name: &str, key: &[u8; 32]) -> Result<User, u8> {
        let salt = random_bytes::<16>().to_vec();
        let u = User { name: name.to_string(), hash: pbkdf2(key, &salt, ITERATIONS), salt, iter: ITERATIONS };
        if let Some(dir) = self.path.parent() {
            let _ = std::fs::create_dir_all(dir);
        }
        let fresh = !self.path.exists();
        let made = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let mut text = String::new();
        if fresh {
            text += "# Land of the Lost accounts: one per line. Passwords are not stored, only salted PBKDF2 hashes.\n";
        }
        text += &format!("user={}\tsalt={}\thash={}\titer={}\tmade={made}\n", u.name, hex(&u.salt), hex(&u.hash), u.iter);
        let wrote = std::fs::OpenOptions::new().create(true).append(true).open(&self.path).and_then(|mut f| f.write_all(text.as_bytes()));
        if wrote.is_err() {
            eprintln!("  users: could not write {}", self.path.display());
            return Err(ACC_BUSY);
        }
        self.map.insert(name.to_ascii_lowercase(), u.clone());
        Ok(u)
    }

    /// Sign in (or create, by `mode`). The account's lowercase key and its name on success.
    pub fn check(&mut self, mode: u8, name: &str, key: &[u8; 32]) -> Result<(String, String), u8> {
        if !valid_name(name) {
            return Err(if mode == LOGIN_CREATE { ACC_BAD_NAME } else { ACC_WRONG });
        }
        let lower = name.to_ascii_lowercase();
        if let Some(&(n, at)) = self.fails.get(&lower) {
            if n >= MAX_FAILS && at.elapsed().as_secs() < LOCK_SECS {
                return Err(ACC_LOCKED);
            }
        }
        self.refresh();
        let user = match (self.map.get(&lower), mode) {
            (Some(_), LOGIN_CREATE) => return Err(ACC_TAKEN),
            (Some(u), _) => u.clone(),
            (None, LOGIN_SIGN_IN) => {
                self.fail(&lower);
                return Err(ACC_WRONG);
            }
            (None, _) => self.create(name, key)?,
        };
        if !same(&pbkdf2(key, &user.salt, user.iter), &user.hash) {
            self.fail(&lower);
            return Err(ACC_WRONG);
        }
        self.fails.remove(&lower);
        if self.bans.has(&lower) {
            return Err(ACC_BANNED);
        }
        Ok((lower, user.name))
    }

    fn fail(&mut self, lower: &str) {
        let e = self.fails.entry(lower.to_string()).or_insert((0, Instant::now()));
        if e.1.elapsed().as_secs() >= LOCK_SECS {
            *e = (0, Instant::now());
        }
        e.0 += 1;
        e.1 = Instant::now();
    }
}

/// A sign-in waiting to be checked.
pub struct AuthReq {
    pub worker: usize,
    pub conn: u64,
    pub mode: u8,
    pub user: String,
    pub key: [u8; 32],
}

/// The sign-in thread. A good sign-in goes on to the kernel, which answers with the account's
/// characters on this world; a bad one is answered from here.
pub fn run(rx: Receiver<AuthReq>, mut users: Users, cmd: Sender<Cmd>, replies: Vec<Sender<Reply>>) {
    while let Ok(r) = rx.recv() {
        match users.check(r.mode, &r.user, &r.key) {
            Ok((account, display)) => {
                let _ = cmd.send(Cmd::Roster { account, display, worker: r.worker, conn: r.conn });
            }
            Err(code) => {
                let _ = replies[r.worker].send(Reply::Account { conn: r.conn, account: None, payload: vec![S_ACCOUNT, code] });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accounts_are_created_checked_shared_and_locked() {
        let dir = std::env::temp_dir().join(format!("lotl-users-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("users.tsv");
        let mut a = Users::open(&path);
        let key = login_key("Austin", "hunter22");
        assert_eq!(a.check(LOGIN_SIGN_IN, "Austin", &key), Err(ACC_WRONG));
        assert_eq!(a.check(LOGIN_CREATE, "Austin", &key), Ok(("austin".into(), "Austin".into())));
        assert_eq!(a.check(LOGIN_CREATE, "AUSTIN", &key), Err(ACC_TAKEN));
        assert_eq!(a.check(LOGIN_CREATE, "1bad", &key), Err(ACC_BAD_NAME));
        assert_eq!(a.check(LOGIN_SIGN_IN, "austin", &key), Ok(("austin".into(), "Austin".into())));
        // A second server reading the same file knows the account; the file holds no password.
        let mut b = Users::open(&path);
        assert_eq!(b.check(LOGIN_SIGN_IN, "Austin", &key).map(|r| r.1), Ok("Austin".into()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("hunter22") && !text.contains(&hex(&key)));
        // Five wrong passwords lock the name for a minute, even with the right one after.
        let wrong = login_key("Austin", "nope");
        for _ in 0..MAX_FAILS {
            assert_eq!(b.check(LOGIN_SIGN_IN, "Austin", &wrong), Err(ACC_WRONG));
        }
        assert_eq!(b.check(LOGIN_SIGN_IN, "Austin", &key), Err(ACC_LOCKED));
        // Salts differ between accounts.
        a.check(LOGIN_ANY, "Second", &key).unwrap();
        assert_ne!(a.map["austin"].salt, a.map["second"].salt);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
