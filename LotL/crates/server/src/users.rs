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
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Instant, SystemTime};

/// Wrong passwords allowed for one username from one address inside `LOCK_SECS` before that
/// name is locked for that address for that long. Per address (SEC-05): five wrong tries from
/// anywhere used to lock the owner out of their own account.
const MAX_FAILS: u32 = 5;
const LOCK_SECS: u64 = 60;
/// Failed sign-ins remembered at most (SEC-05): past this, the expired ones are dropped, then
/// the oldest half. Unknown names used to add an entry each, forever.
const FAILS_CAP: usize = 10_000;
/// New accounts from one address per hour, and from everywhere per minute (SEC-05). Loopback
/// (local bots and tools) is exempt from both.
pub const CREATE_PER_IP_HOUR: u32 = 5;
pub const CREATE_PER_MINUTE: u32 = 60;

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
    /// How much of the file has been read: it is only appended to, so a refresh reads the new
    /// tail, never the whole file again (SEC-05: each sign-in after a creation re-read it all).
    read_len: u64,
    /// Whole reads of the file (the first, and one after it was replaced or cut), and lines
    /// parsed in all.
    full_reads: u32,
    lines_read: u64,
    /// Wrong tries by (lowercase name, address).
    fails: HashMap<(String, Option<IpAddr>), (u32, Instant)>,
    /// Accounts made lately: by address (count, window start), and in all.
    made_by: HashMap<IpAddr, (u32, Instant)>,
    made_all: (u32, Instant),
    pub create_per_ip_hour: u32,
    pub create_per_minute: u32,
    /// Banned accounts (`bans.txt` and `bans.tsv` beside the accounts file), refused at
    /// sign-in while their ban lasts (OPS-10).
    bans: crate::admin::BanList,
    /// Admins, read only: let in during maintenance (OPS-11).
    admins: crate::admin::NameList,
    /// The maintenance flag file (`admin::MAINTENANCE_FILE`, beside the accounts file).
    maintenance: PathBuf,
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
        let dir = path.parent().unwrap_or(Path::new("."));
        let (bans, admins, maintenance) = (crate::admin::BanList::open(dir), crate::admin::NameList::admins_read(dir), dir.join(crate::admin::MAINTENANCE_FILE));
        let mut u = Users { path: path.to_path_buf(), map: BTreeMap::new(), stamp: None, read_len: 0, full_reads: 0, lines_read: 0, fails: HashMap::new(), made_by: HashMap::new(), made_all: (0, Instant::now()), create_per_ip_hour: CREATE_PER_IP_HOUR, create_per_minute: CREATE_PER_MINUTE, bans, admins, maintenance };
        u.refresh();
        u
    }

    pub fn len(&self) -> usize {
        self.map.len()
    }

    /// Read what another server (or this one) has added to the file since the last read: only
    /// the new tail. A file that got shorter (replaced by hand) is read whole again.
    fn refresh(&mut self) {
        let Ok(meta) = std::fs::metadata(&self.path) else { return };
        let (stamp, len) = (meta.modified().ok(), meta.len());
        if stamp.is_some() && stamp == self.stamp && len == self.read_len {
            return;
        }
        if len < self.read_len {
            self.read_len = 0;
            self.map.clear();
        }
        if self.read_len == 0 {
            self.full_reads += 1;
        }
        let Ok(mut f) = std::fs::File::open(&self.path) else { return };
        let mut tail = Vec::new();
        if f.seek(SeekFrom::Start(self.read_len)).and_then(|_| f.read_to_end(&mut tail)).is_err() {
            return;
        }
        // Whole lines only: a line another server is writing now is read next time.
        let Some(end) = tail.iter().rposition(|&b| b == b'\n').map(|i| i + 1) else { return };
        self.stamp = stamp;
        self.read_len += end as u64;
        let text = String::from_utf8_lossy(&tail[..end]);
        self.lines_read += text.lines().count() as u64;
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
        // Another world may have made the same name in the same moment (SEC-10): read the file
        // up to and past our own line; the first line for the name is the account, here and at
        // every restart. Ours is not first: the name is taken, our line is ignored for good.
        self.refresh();
        match self.map.get(&name.to_ascii_lowercase()) {
            Some(first) if first.salt == u.salt => Ok(u),
            Some(_) => Err(ACC_TAKEN),
            None => {
                // Not read back (the file was cut meanwhile): keep it as written.
                self.map.insert(name.to_ascii_lowercase(), u.clone());
                Ok(u)
            }
        }
    }

    /// Sign in (or create, by `mode`) from address `ip` (`None`: unknown). The account's
    /// lowercase key and its name on success.
    pub fn check(&mut self, mode: u8, name: &str, key: &[u8; 32], ip: Option<IpAddr>) -> Result<(String, String), u8> {
        if !valid_name(name) {
            return Err(if mode == LOGIN_CREATE { ACC_BAD_NAME } else { ACC_WRONG });
        }
        let lower = name.to_ascii_lowercase();
        let at = (lower.clone(), ip);
        if let Some(&(n, when)) = self.fails.get(&at) {
            if n >= MAX_FAILS && when.elapsed().as_secs() < LOCK_SECS {
                return Err(ACC_LOCKED);
            }
        }
        self.refresh();
        let user = match (self.map.get(&lower), mode) {
            (Some(_), LOGIN_CREATE) => return Err(ACC_TAKEN),
            (Some(u), _) => u.clone(),
            (None, LOGIN_SIGN_IN) => {
                self.fail(at);
                return Err(ACC_WRONG);
            }
            (None, _) => {
                // No new accounts during maintenance (an admin's account already exists).
                if self.in_maintenance() || !self.may_create(ip) {
                    return Err(ACC_BUSY);
                }
                // Just hashed from this key: no need to check it again.
                let u = self.create(name, key)?;
                return Ok((lower, u.name));
            }
        };
        if !same(&pbkdf2(key, &user.salt, user.iter), &user.hash) {
            self.fail(at);
            return Err(ACC_WRONG);
        }
        self.fails.remove(&at);
        if self.bans.has(&lower) {
            return Err(ACC_BANNED);
        }
        if self.in_maintenance() && !self.admins.has(&lower) {
            return Err(ACC_BUSY);
        }
        Ok((lower, user.name))
    }

    /// Maintenance mode is on (OPS-11): its file is there. One `stat` a sign-in, on this thread.
    pub fn in_maintenance(&self) -> bool {
        self.maintenance.exists()
    }

    /// Whether `ip` may make an account now, counting it if so: `create_per_ip_hour` an
    /// address, `create_per_minute` in all; loopback is not limited.
    fn may_create(&mut self, ip: Option<IpAddr>) -> bool {
        if ip.is_some_and(|ip| ip.is_loopback()) {
            return true;
        }
        if self.made_all.1.elapsed().as_secs() >= 60 {
            self.made_all = (0, Instant::now());
        }
        if self.made_all.0 >= self.create_per_minute {
            return false;
        }
        if let Some(ip) = ip {
            if self.made_by.len() >= FAILS_CAP {
                self.made_by.retain(|_, e| e.1.elapsed().as_secs() < 3600);
            }
            let e = self.made_by.entry(ip).or_insert((0, Instant::now()));
            if e.1.elapsed().as_secs() >= 3600 {
                *e = (0, Instant::now());
            }
            if e.0 >= self.create_per_ip_hour {
                return false;
            }
            e.0 += 1;
        }
        self.made_all.0 += 1;
        true
    }

    fn fail(&mut self, at: (String, Option<IpAddr>)) {
        if self.fails.len() >= FAILS_CAP && !self.fails.contains_key(&at) {
            self.fails.retain(|_, e| e.1.elapsed().as_secs() < LOCK_SECS);
            if self.fails.len() >= FAILS_CAP {
                // Still full of fresh ones (an attack): keep the newer half.
                let mut ages: Vec<Instant> = self.fails.values().map(|e| e.1).collect();
                ages.sort_unstable();
                let cut = ages[ages.len() / 2];
                self.fails.retain(|_, e| e.1 > cut);
            }
        }
        let e = self.fails.entry(at).or_insert((0, Instant::now()));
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
    /// The address it came from (sign-in limits are per address).
    pub ip: Option<IpAddr>,
}

/// The sign-in thread. A good sign-in goes on to the kernel, which answers with the account's
/// characters on this world; a bad one is answered from here.
pub fn run(rx: Receiver<AuthReq>, mut users: Users, cmd: Sender<Cmd>, replies: Vec<Sender<Reply>>) {
    while let Ok(r) = rx.recv() {
        match users.check(r.mode, &r.user, &r.key, r.ip) {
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

    /// OPS-11: while the maintenance file is in the accounts folder, players are refused
    /// (`ACC_BUSY`) and no account is made; admins still sign in. Removing it lets everyone in.
    #[test]
    fn maintenance_lets_only_admins_in() {
        let dir = std::env::temp_dir().join(format!("lotl-maint-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("admins.txt"), "staffer\n").unwrap();
        let mut u = Users::open(&dir.join("users.tsv"));
        let (pk, sk) = (login_key("Player1", "pw-one-1"), login_key("Staffer", "pw-two-2"));
        assert!(u.check(LOGIN_CREATE, "Player1", &pk, None).is_ok());
        assert!(u.check(LOGIN_CREATE, "Staffer", &sk, None).is_ok());
        std::fs::write(dir.join(crate::admin::MAINTENANCE_FILE), "").unwrap();
        assert!(u.in_maintenance());
        assert_eq!(u.check(LOGIN_SIGN_IN, "Player1", &pk, None), Err(ACC_BUSY));
        assert_eq!(u.check(LOGIN_ANY, "Newcomer", &login_key("Newcomer", "pw-three"), None), Err(ACC_BUSY));
        assert_eq!(u.check(LOGIN_SIGN_IN, "Staffer", &sk, None).map(|r| r.0), Ok("staffer".into()));
        // A wrong password is still a wrong password (maintenance says nothing about accounts).
        assert_eq!(u.check(LOGIN_SIGN_IN, "Player1", &sk, None), Err(ACC_WRONG));
        std::fs::remove_file(dir.join(crate::admin::MAINTENANCE_FILE)).unwrap();
        assert!(u.check(LOGIN_SIGN_IN, "Player1", &pk, None).is_ok());
        assert_eq!(std::fs::read_to_string(dir.join("admins.txt")).unwrap(), "staffer\n", "the list is not rewritten");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn accounts_are_created_checked_shared_and_locked() {
        let dir = std::env::temp_dir().join(format!("lotl-users-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("users.tsv");
        let mut a = Users::open(&path);
        let key = login_key("Austin", "hunter22");
        assert_eq!(a.check(LOGIN_SIGN_IN, "Austin", &key, None), Err(ACC_WRONG));
        assert_eq!(a.check(LOGIN_CREATE, "Austin", &key, None), Ok(("austin".into(), "Austin".into())));
        assert_eq!(a.check(LOGIN_CREATE, "AUSTIN", &key, None), Err(ACC_TAKEN));
        assert_eq!(a.check(LOGIN_CREATE, "1bad", &key, None), Err(ACC_BAD_NAME));
        assert_eq!(a.check(LOGIN_SIGN_IN, "austin", &key, None), Ok(("austin".into(), "Austin".into())));
        // A second server reading the same file knows the account; the file holds no password.
        let mut b = Users::open(&path);
        assert_eq!(b.check(LOGIN_SIGN_IN, "Austin", &key, None).map(|r| r.1), Ok("Austin".into()));
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("hunter22") && !text.contains(&hex(&key)));
        // Five wrong passwords lock the name for a minute, even with the right one after.
        let wrong = login_key("Austin", "nope");
        for _ in 0..MAX_FAILS {
            assert_eq!(b.check(LOGIN_SIGN_IN, "Austin", &wrong, None), Err(ACC_WRONG));
        }
        assert_eq!(b.check(LOGIN_SIGN_IN, "Austin", &key, None), Err(ACC_LOCKED));
        // Salts differ between accounts.
        a.check(LOGIN_ANY, "Second", &key, None).unwrap();
        assert_ne!(a.map["austin"].salt, a.map["second"].salt);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SEC-05: a run of new accounts does not re-read the whole file for each (it read only
    /// the new tail); unknown names cannot grow the failure table without bound; a lock from
    /// one address does not lock the name for another (the owner is not locked out by name);
    /// account creation is limited per address and in all, loopback exempt.
    /// SEC-10: two worlds make the same new name at the same moment (each had read the file
    /// before the other wrote). Before, both said yes and each kept its own password in
    /// memory until a restart. Now exactly one does, and both agree on whose it is.
    #[test]
    fn two_worlds_making_one_name_at_once_one_wins() {
        let dir = std::env::temp_dir().join(format!("lotl-users-sec10-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("users.tsv");
        let (mut a, mut b) = (Users::open(&path), Users::open(&path));
        let (ka, kb) = (login_key("x", "password-a"), login_key("x", "password-b"));
        for i in 0..20 {
            let name = format!("Race{i}");
            a.refresh();
            b.refresh();
            let (ra, rb) = if i % 2 == 0 { (a.create(&name, &ka), b.create(&name, &kb)) } else { let rb = b.create(&name, &kb); (a.create(&name, &ka), rb) };
            assert_eq!(ra.is_ok() as u8 + rb.is_ok() as u8, 1, "round {i}: {ra:?} {rb:?}");
            assert_eq!(ra.err().or(rb.err()), Some(ACC_TAKEN));
            let key = if i % 2 == 0 { ka } else { kb };
            let other = if i % 2 == 0 { kb } else { ka };
            // Both worlds, and a fresh start, take the winner's password only.
            for u in [&mut a, &mut b, &mut Users::open(&path)] {
                assert!(u.check(LOGIN_SIGN_IN, &name, &key, None).is_ok(), "round {i}");
                assert_eq!(u.check(LOGIN_SIGN_IN, &name, &other, None), Err(ACC_WRONG), "round {i}");
            }
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn sign_ins_are_bounded_and_locks_are_per_address() {
        let dir = std::env::temp_dir().join(format!("lotl-users-sec05-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("users.tsv");
        let mut u = Users::open(&path);
        let key = login_key("x", "password1");
        let local = Some(IpAddr::from([127, 0, 0, 1]));
        // 200 creations from loopback (not limited), each followed by a sign-in.
        for i in 0..200 {
            let name = format!("Made{i}");
            assert!(u.check(LOGIN_CREATE, &name, &key, local).is_ok());
            assert!(u.check(LOGIN_SIGN_IN, &name, &key, local).is_ok());
        }
        // Each byte read once: before, every sign-in after a creation re-read the whole file
        // (200 creations: some 200 x 100 lines parsed).
        assert!(u.full_reads <= 1, "the file is read whole at most once: {}", u.full_reads);
        assert_eq!(u.read_len, std::fs::metadata(&path).unwrap().len(), "the tail read keeps up with the file");
        assert_eq!(u.lines_read, 201, "each line parsed once (200 accounts and the heading)");
        let full = u.full_reads;
        // Another server's append is read as a tail.
        let mut other = Users::open(&path);
        assert_eq!(other.full_reads, 1);
        other.check(LOGIN_CREATE, "Elsewhere", &key, local).unwrap();
        assert!(u.check(LOGIN_SIGN_IN, "Elsewhere", &key, local).is_ok());
        assert_eq!(u.full_reads, full);
        // Unknown names: the failure table stays capped.
        for i in 0..(FAILS_CAP * 3) {
            let _ = u.check(LOGIN_SIGN_IN, &format!("Ghost{i}"), &key, Some(IpAddr::from([10, 0, (i >> 8) as u8, i as u8])));
        }
        assert!(u.fails.len() <= FAILS_CAP, "failures stay capped: {}", u.fails.len());
        // Five wrong tries from A lock the name for A only; the owner on B signs in.
        let (a, b) = (Some(IpAddr::from([203, 0, 113, 1])), Some(IpAddr::from([198, 51, 100, 7])));
        let wrong = login_key("x", "nope");
        for _ in 0..MAX_FAILS {
            assert_eq!(u.check(LOGIN_SIGN_IN, "Made1", &wrong, a), Err(ACC_WRONG));
        }
        assert_eq!(u.check(LOGIN_SIGN_IN, "Made1", &key, a), Err(ACC_LOCKED));
        assert!(u.check(LOGIN_SIGN_IN, "Made1", &key, b).is_ok(), "the owner elsewhere is not locked out");
        // Creation: CREATE_PER_IP_HOUR from one address, then refused (busy); another
        // address still may, until the minute's total is used up.
        for i in 0..CREATE_PER_IP_HOUR {
            assert!(u.check(LOGIN_CREATE, &format!("Fresh{i}"), &key, a).is_ok());
        }
        assert_eq!(u.check(LOGIN_ANY, "FreshMore", &key, a), Err(ACC_BUSY), "per address");
        assert!(u.check(LOGIN_ANY, "FreshMore", &key, b).is_ok());
        u.create_per_ip_hour = 1_000;
        let mut refused = false;
        for i in 0..CREATE_PER_MINUTE {
            refused |= u.check(LOGIN_CREATE, &format!("Wave{i}"), &key, Some(IpAddr::from([192, 0, 2, i as u8]))) == Err(ACC_BUSY);
        }
        assert!(refused, "the total per minute holds whatever the addresses");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
