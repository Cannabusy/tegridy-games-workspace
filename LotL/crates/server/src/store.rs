//! Characters belong to the account on every world.
//!
//! Each account's characters are kept in one file in the accounts folder that every world on
//! the machine shares: `characters/<account>.tsv`. Its first line names the world that holds
//! the account now (`#holder<TAB>world-slug<TAB>daily=<day>`), the rest are the usual save
//! lines (`persist`). An account is in play on one world at a time:
//!
//! * The holder has the characters in its kernel and is the only world that writes the file.
//! * Any other world reads the file to show the roster. When the player picks a character
//!   there, that world asks for the account (`characters/wants/<account>` names it). The
//!   holder, once none of the account's characters is online, writes their last state with
//!   the asker as holder and empties them out of its own world. The asker sees itself named,
//!   restores them and lets the player in. Gold, bank, Market offers, pets and stations travel
//!   with them.
//! * An account no world holds yet (new) is claimed by the first world it plays on. One whose
//!   holder is not running (its presence file is stale) is simply taken over.
//!
//! Writes are whole files renamed into place, so a reader never sees half of one, and a world
//! never writes the file of an account it no longer holds (the saver checks, under a lock it
//! shares with the hand-over).

use crate::persist::{self, Saved};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A presence file older than this is a world that is not running.
const STALE: Duration = Duration::from_secs(12);

/// One account's file.
#[derive(Debug, Default, Clone)]
pub struct Account {
    pub holder: String,
    /// The last day (days since 1970, UTC) its login gold was paid.
    pub daily: u64,
    pub chars: Vec<Saved>,
}

#[derive(Clone)]
pub struct Store {
    /// `<accounts>/characters`.
    dir: PathBuf,
    /// `<accounts>/presence`, to tell whether a world is running.
    presence: PathBuf,
    /// This world's slug.
    pub me: String,
    lock: Arc<Mutex<()>>,
}

/// An account name that is safe as a file name (they are already letters, digits, _ and -).
pub fn file_safe(account: &str) -> bool {
    !account.is_empty() && account.len() <= 32 && account.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

pub fn header(holder: &str, daily: u64) -> String {
    format!("#holder\t{holder}\tdaily={daily}\n")
}

pub fn parse(text: &str) -> Account {
    let mut a = Account::default();
    if let Some(first) = text.lines().next().and_then(|l| l.strip_prefix("#holder\t")) {
        let mut f = first.split('\t');
        a.holder = f.next().unwrap_or("").trim().to_string();
        for field in f {
            if let Some(d) = field.strip_prefix("daily=") {
                a.daily = d.trim().parse().unwrap_or(0);
            }
        }
    }
    a.chars = persist::parse_text(text);
    a
}

fn write_whole(path: &Path, text: &str) -> bool {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).is_ok()
}

impl Store {
    pub fn new(accounts_dir: &Path, me: &str) -> Store {
        let dir = accounts_dir.join("characters");
        let _ = std::fs::create_dir_all(dir.join("wants"));
        Store { dir, presence: accounts_dir.join("presence"), me: me.to_string(), lock: Arc::new(Mutex::new(())) }
    }

    fn file(&self, account: &str) -> PathBuf {
        self.dir.join(format!("{account}.tsv"))
    }

    pub fn read(&self, account: &str) -> Option<Account> {
        if !file_safe(account) {
            return None;
        }
        std::fs::read_to_string(self.file(account)).ok().map(|t| parse(&t))
    }

    /// Write an account's whole file now (claiming, taking over, handing over).
    pub fn write(&self, account: &str, text: &str) -> bool {
        if !file_safe(account) {
            return false;
        }
        let _held = self.lock.lock().unwrap();
        write_whole(&self.file(account), text)
    }

    /// Claim an account no world holds yet. False if its file appeared meanwhile.
    pub fn claim_new(&self, account: &str, daily: u64) -> bool {
        if !file_safe(account) {
            return false;
        }
        use std::io::Write;
        let _held = self.lock.lock().unwrap();
        match std::fs::OpenOptions::new().write(true).create_new(true).open(self.file(account)) {
            Ok(mut f) => f.write_all(header(&self.me, daily).as_bytes()).is_ok(),
            Err(_) => false,
        }
    }

    /// Every account whose file names a holder `mine` accepts.
    pub fn held(&self, mine: impl Fn(&str) -> bool) -> Vec<(String, Account)> {
        let mut out = Vec::new();
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return out };
        for e in dir.flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("tsv") {
                continue;
            }
            let Some(account) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
            let Ok(text) = std::fs::read_to_string(&path) else { continue };
            let a = parse(&text);
            if mine(&a.holder) {
                out.push((account, a));
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// Ask the account's holder to hand it to this world.
    pub fn want(&self, account: &str) {
        if file_safe(account) {
            let _ = write_whole(&self.dir.join("wants").join(account), &self.me);
        }
    }

    pub fn unwant(&self, account: &str) {
        if file_safe(account) {
            let path = self.dir.join("wants").join(account);
            if std::fs::read_to_string(&path).is_ok_and(|w| w.trim() == self.me) {
                let _ = std::fs::remove_file(path);
            }
        }
    }

    /// Every request for an account: (account, the world asking).
    pub fn wants(&self) -> Vec<(String, String)> {
        let Ok(dir) = std::fs::read_dir(self.dir.join("wants")) else { return Vec::new() };
        dir.flatten()
            .filter_map(|e| {
                let account = e.file_name().to_str()?.to_string();
                if !file_safe(&account) {
                    return None;
                }
                Some((account, std::fs::read_to_string(e.path()).ok()?.trim().to_string()))
            })
            .collect()
    }

    /// Whether a world is running: it rewrites its presence file every few seconds.
    pub fn alive(&self, world: &str) -> bool {
        std::fs::metadata(self.presence.join(format!("{world}.tsv"))).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < STALE)
    }

    /// The saver thread: send it (account, whole file) for the accounts this world holds.
    /// It writes only what changed, and never an account another world holds now.
    pub fn saver(&self) -> Sender<Vec<(String, String)>> {
        let (tx, rx) = channel::<Vec<(String, String)>>();
        let store = self.clone();
        std::thread::Builder::new()
            .name("char-saver".into())
            .spawn(move || {
                let mut last: HashMap<String, String> = HashMap::new();
                while let Ok(batch) = rx.recv() {
                    for (account, text) in batch {
                        if last.get(&account) == Some(&text) || !file_safe(&account) {
                            continue;
                        }
                        let _held = store.lock.lock().unwrap();
                        let path = store.file(&account);
                        let holder = std::fs::read_to_string(&path).ok().map(|t| parse(&t).holder);
                        if holder.as_deref().is_some_and(|h| h != store.me) {
                            last.remove(&account);
                            continue;
                        }
                        if write_whole(&path, &text) {
                            last.insert(account, text);
                        } else {
                            eprintln!("could not save characters to {}", path.display());
                        }
                    }
                }
            })
            .expect("spawn character saver");
        tx
    }
}

/// Once, before any world starts: move the characters each world saved on its own
/// (`data/accounts.tsv`, `data/<world>/accounts.tsv`) into the shared store, held by `me`.
/// An account with the same character (name and class) on two worlds keeps the stronger one;
/// the other's gold and bank are added to it, its bank chests, worn and carried items go into
/// the bank, and its Market offers into free slots. The whole of it is also written to
/// `deleted.tsv`, in case anything must come back by hand.
pub fn migrate(accounts_dir: &Path, data: &Path, me: &str) {
    let dir = accounts_dir.join("characters");
    let marker = dir.join("MIGRATED");
    if marker.exists() {
        return;
    }
    let _ = std::fs::create_dir_all(dir.join("wants"));
    let mut sources = vec![data.to_path_buf()];
    if let Ok(rd) = std::fs::read_dir(data) {
        let mut subs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.is_dir() && p.join("accounts.tsv").exists()).collect();
        subs.sort();
        sources.extend(subs);
    }
    let mut by_account: HashMap<String, Vec<Saved>> = HashMap::new();
    let mut daily: HashMap<String, u64> = HashMap::new();
    let mut read = Vec::new();
    for src in &sources {
        let saves = persist::load(&src.join("accounts.tsv"));
        if !saves.is_empty() {
            read.push(format!("{} ({} characters)", src.join("accounts.tsv").display(), saves.len()));
        }
        for s in saves {
            by_account.entry(s.account.to_lowercase()).or_default().push(s);
        }
        if let Ok(text) = std::fs::read_to_string(src.join("daily.tsv")) {
            for (a, d) in text.lines().filter_map(|l| l.split_once('\t')) {
                if let Ok(d) = d.trim().parse::<u64>() {
                    let e = daily.entry(a.to_lowercase()).or_default();
                    *e = (*e).max(d);
                }
            }
        }
    }
    let graveyard = data.join("deleted.tsv");
    let (mut moved, mut merged) = (0usize, 0usize);
    let mut accounts: Vec<_> = by_account.into_iter().collect();
    accounts.sort_by(|a, b| a.0.cmp(&b.0));
    for (account, saves) in accounts {
        if !file_safe(&account) {
            println!("  characters of account {account:?} not moved: the name cannot be a file name");
            continue;
        }
        let path = dir.join(format!("{account}.tsv"));
        if path.exists() {
            continue;
        }
        let mut kept: Vec<Saved> = Vec::new();
        for mut s in saves {
            s.account = account.clone();
            match kept.iter_mut().find(|k| k.name.eq_ignore_ascii_case(&s.name) && k.class == s.class) {
                None => kept.push(s),
                Some(k) => {
                    merged += 1;
                    if (s.level, s.xp) > (k.level, k.xp) {
                        std::mem::swap(k, &mut s);
                    }
                    bury(&graveyard, &s);
                    merge(k, s);
                }
            }
        }
        moved += kept.len();
        let text = header(me, daily.get(&account).copied().unwrap_or(0)) + &kept.iter().map(persist::line).collect::<String>();
        if !write_whole(&path, &text) {
            println!("  could not write {}", path.display());
            return;
        }
    }
    let note = format!("moved {moved} characters into the shared store, held by {me}, from:\n{}\n", read.join("\n"));
    let _ = std::fs::write(&marker, &note);
    if moved > 0 {
        println!("  characters are shared by every world now: {moved} moved ({merged} duplicates merged) into {}", dir.display());
    }
}

fn bury(graveyard: &Path, s: &Saved) {
    use std::io::Write;
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(graveyard).and_then(|mut f| f.write_all(persist::line(s).as_bytes()));
}

/// Put what `other` holds into `keep` (two copies of one character, from two worlds).
fn merge(keep: &mut Saved, mut other: Saved) {
    keep.bank += other.gold.max(0) + other.bank.max(0);
    // Coins join the bank's coins; they never take a bank slot.
    keep.bank += other.pack.iter().filter_map(|&g| lw_kernel::item::coins_of(g)).sum::<i64>();
    for g in other.vault.iter().chain(other.equip.iter()).chain(other.pack.iter()).copied().filter(|&g| g != 0 && lw_kernel::item::coins_of(g).is_none()) {
        if let Some(free) = keep.vault.iter().position(|&v| v == 0) {
            keep.vault[free] = g;
        } else if keep.vault.len() < lw_kernel::town::VAULT_MAX {
            keep.vault.push(g);
        }
    }
    for (_, o) in other.offers.drain(..) {
        if let Some(free) = (0..lw_kernel::town::OFFER_SLOTS).find(|k| keep.offers.iter().all(|(s, _)| s != k)) {
            keep.offers.push((free, o));
        }
    }
    // Pets and stations: the copy that has them, if the kept one has none.
    for key in ["pets", "workshop"] {
        let mut mine = keep.extra.clone();
        if persist::take_field(&mut mine, key).is_none() {
            if let Some(v) = persist::take_field(&mut other.extra, key) {
                keep.extra += &format!("\t{key}={v}");
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn migration_shares_characters_and_merges_copies() {
        let root = std::env::temp_dir().join(format!("lotl-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let w2 = root.join("us-east-2");
        std::fs::create_dir_all(&w2).unwrap();
        let line = |s: Saved| persist::line(&s);
        let a1 = Saved { name: "Austin".into(), account: "austin".into(), class: 1, level: 9, bank: 100, vault: vec![5, 0, 0], ..Saved::default() };
        let a2 = Saved { name: "Austin".into(), account: "austin".into(), class: 1, level: 3, gold: 7, bank: 20, vault: vec![6], equip: [18, 0, 0, 0], ..Saved::default() };
        let b = Saved { name: "Austin".into(), account: "austin".into(), class: 2, level: 4, ..Saved::default() };
        let other = Saved { name: "Bob".into(), account: "bob".into(), class: 0, level: 2, ..Saved::default() };
        std::fs::write(root.join("accounts.tsv"), persist::header() + &line(a1.clone()) + &line(other.clone())).unwrap();
        std::fs::write(w2.join("accounts.tsv"), persist::header() + &line(a2) + &line(b.clone())).unwrap();
        std::fs::write(w2.join("daily.tsv"), "austin\t20000\n").unwrap();
        migrate(&root, &root, "us-north-east-1");
        let store = Store::new(&root, "us-north-east-2");
        let a = store.read("austin").unwrap();
        assert_eq!((a.holder.as_str(), a.daily, a.chars.len()), ("us-north-east-1", 20000, 2));
        let k = a.chars.iter().find(|c| c.class == 1).unwrap();
        assert_eq!((k.level, k.bank), (9, 127));
        assert_eq!(&k.vault[..3], &[5, 6, 18]);
        assert_eq!(store.read("bob").unwrap().chars, vec![other]);
        // Only once: a second run changes nothing.
        std::fs::write(root.join("characters/bob.tsv"), header("us-north-east-2", 0)).unwrap();
        migrate(&root, &root, "us-north-east-1");
        assert_eq!(store.read("bob").unwrap().holder, "us-north-east-2");
        // The holder writes; another world's saver leaves the file alone.
        assert_eq!(store.held(|h| h == "us-north-east-2").len(), 1);
        let tx = store.saver();
        tx.send(vec![("austin".into(), header("us-north-east-2", 0))]).unwrap();
        drop(tx);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(store.read("austin").unwrap().holder, "us-north-east-1");
        assert!(store.claim_new("carol", 3) && !store.claim_new("carol", 3));
        store.want("austin");
        assert_eq!(store.wants(), vec![("austin".to_string(), "us-north-east-2".to_string())]);
        store.unwant("austin");
        assert!(store.wants().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }
}
