//! Characters belong to the account on every world.
//!
//! Each account's characters are kept in one file in the accounts folder that every world on
//! the machine shares: `characters/<account>.tsv`. Its first line names the world that holds
//! the account now (`#holder<TAB>world-slug<TAB>daily=<day>[<TAB>kit=1]`; `kit=1` once the
//! account has had its starter key, SEC-01), the rest are the usual save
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

/// A presence file older than this is a world that is not running: its accounts can be taken
/// over. Ten times the holder's own `lease::LAPSE`, after which it stops acting by itself
/// (SEC-03; it was 12 s, as long as a stall of the friends' disk queue could last).
pub const TAKEOVER_AFTER: Duration = Duration::from_secs(60);

/// The account store's lock across processes (SEC-13), in `characters/`: every world holds it
/// while it writes a batch of account files (`commit`, `recover_as`), and the daily backup
/// holds it while it copies `characters/` (`deploy/backup.sh`, with `flock`), so a backup is
/// always taken between two batches: never one side of a trade without the other.
pub const LOCK_FILE: &str = ".lock";

/// Every instance id in one account file's text, with where it is
/// (`account/character/ids|vids|bags`).
pub fn account_ids(account: &str, text: &str) -> Vec<(u64, String)> {
    let mut out = Vec::new();
    for c in parse(text).chars {
        let mut extra = c.extra.clone();
        for key in ["ids", "vids"] {
            for id in persist::take_field(&mut extra, key).unwrap_or_default().split(',').filter_map(|x| u64::from_str_radix(x, 16).ok()).filter(|&i| i != 0) {
                out.push((id, format!("{account}/{}/{key}", c.name)));
            }
        }
        // Gear waiting in its saved loot bags (D4).
        for bag in lw_kernel::world::bag_store::parse_bags(&persist::take_field(&mut extra, "bags").unwrap_or_default()) {
            for id in bag.ids.into_iter().filter(|&i| i != 0) {
                out.push((id, format!("{account}/{}/bags", c.name)));
            }
        }
    }
    out
}

/// A presence file touched within `TAKEOVER_AFTER` (one dated in the future counts as fresh).
fn fresh(path: &Path) -> bool {
    std::fs::metadata(path).and_then(|m| m.modified()).ok().is_some_and(|t| t.elapsed().unwrap_or_default() < TAKEOVER_AFTER)
}

/// One account's file.
#[derive(Debug, Default, Clone)]
pub struct Account {
    pub holder: String,
    /// The last day (days since 1970, UTC) its login gold was paid.
    pub daily: u64,
    /// The account has had its starter kit (key and start gold) once (SEC-01, D-PRR-08).
    /// Files from before have no field: an account with a character counts as having had it.
    pub kit: bool,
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
    header_kit(holder, daily, false)
}

/// The header line, with `kit=1` when the account has had its starter kit.
pub fn header_kit(holder: &str, daily: u64, kit: bool) -> String {
    if kit {
        format!("#holder\t{holder}\tdaily={daily}\tkit=1\n")
    } else {
        format!("#holder\t{holder}\tdaily={daily}\n")
    }
}

pub fn parse(text: &str) -> Account {
    let mut a = Account::default();
    if let Some(first) = text.lines().next().and_then(|l| l.strip_prefix("#holder\t")) {
        let mut f = first.split('\t');
        a.holder = f.next().unwrap_or("").trim().to_string();
        for field in f {
            if let Some(d) = field.strip_prefix("daily=") {
                a.daily = d.trim().parse().unwrap_or(0);
            } else if let Some(k) = field.strip_prefix("kit=") {
                a.kit = k.trim() == "1";
            }
        }
    }
    a.chars = persist::parse_text(text);
    a
}

/// Write a whole file: to a temporary beside it, flushed to the disk, then renamed into
/// place and the folder flushed, so a crash or a power cut leaves the old file or the new
/// one, never an empty or half one.
fn write_whole(path: &Path, text: &str) -> bool {
    use std::io::Write;
    let tmp = path.with_extension("tmp");
    let wrote = std::fs::File::create(&tmp).and_then(|mut f| {
        f.write_all(text.as_bytes())?;
        f.sync_all()
    });
    if wrote.and_then(|_| std::fs::rename(&tmp, path)).is_err() {
        return false;
    }
    if let Some(dir) = path.parent() {
        // Not every system can open a folder to flush it; the rename is done either way.
        let _ = std::fs::File::open(dir).and_then(|d| d.sync_all());
    }
    true
}

impl Store {
    pub fn new(accounts_dir: &Path, me: &str) -> Store {
        let dir = accounts_dir.join("characters");
        let _ = std::fs::create_dir_all(dir.join("wants"));
        Store { dir, presence: accounts_dir.join("presence"), me: me.to_string(), lock: Arc::new(Mutex::new(())) }
    }

    /// The accounts folder (the store's `characters/` is in it).
    pub fn accounts_dir(&self) -> PathBuf {
        self.dir.parent().map_or_else(|| PathBuf::from("."), Path::to_path_buf)
    }

    /// Take the store's lock across processes (`LOCK_FILE`), held until the file is dropped.
    /// None if it cannot be had (a file system without locks): the write goes ahead as before.
    fn store_lock(&self) -> Option<std::fs::File> {
        let f = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(self.dir.join(LOCK_FILE)).ok()?;
        f.lock().ok()?;
        Some(f)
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

    /// The offline restore (OPS-13, every world stopped): under the store's lock across
    /// processes, keep the account's file as `<account>.tsv.bak` (replacing an older one) and
    /// write `text` whole in its place. Err: what failed.
    pub fn replace_offline(&self, account: &str, text: &str) -> Result<(), String> {
        if !file_safe(account) {
            return Err("not an account name".into());
        }
        let _held = self.lock.lock().unwrap();
        let _store = self.store_lock();
        let path = self.file(account);
        if path.exists() {
            let bak = self.dir.join(format!("{account}.tsv.bak"));
            std::fs::copy(&path, &bak).map_err(|e| format!("could not keep {}: {e}", bak.display()))?;
        }
        if write_whole(&path, text) { Ok(()) } else { Err(format!("could not write {}", path.display())) }
    }

    /// Whether any world's unfinished save batch (`characters/journal/`) names the account:
    /// the next start would write that batch over a restored file.
    pub fn in_a_journal(&self, account: &str) -> bool {
        let Ok(dir) = std::fs::read_dir(self.dir.join("journal")) else { return false };
        let head = format!("@@account\t{account}\t");
        dir.flatten().any(|e| std::fs::read_to_string(e.path()).is_ok_and(|t| t.contains(&head)))
    }

    /// Claim an account no world holds yet. False if its file appeared meanwhile. The file is
    /// on the disk (flushed, and its folder) before this says yes, so a claim a player was let
    /// in on survives a power cut. Called on the claims thread (`claims.rs`), never a tick.
    pub fn claim_new(&self, account: &str, daily: u64) -> bool {
        if !file_safe(account) {
            return false;
        }
        use std::io::Write;
        let _held = self.lock.lock().unwrap();
        let path = self.file(account);
        // Written whole under a name of this world's own, then linked into place: the link
        // fails if the file is there, so two worlds claiming at once cannot both win, and no
        // reader ever sees the file empty (an empty file reads as held by nobody, and would be
        // taken over). Where links are not to be had, the file is made in place.
        let tmp = self.dir.join(format!("{account}.claim-{}", self.me));
        let wrote = std::fs::File::create(&tmp).and_then(|mut f| {
            f.write_all(header(&self.me, daily).as_bytes())?;
            f.sync_all()
        });
        let made = match wrote.and_then(|_| std::fs::hard_link(&tmp, &path)) {
            Ok(()) => true,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => false,
            Err(_) => match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut f) => f.write_all(header(&self.me, daily).as_bytes()).and_then(|_| f.sync_all()).is_ok(),
                Err(_) => false,
            },
        };
        let _ = std::fs::remove_file(&tmp);
        if made {
            let _ = std::fs::File::open(&self.dir).and_then(|d| d.sync_all());
        }
        made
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
            let path = self.dir.join("wants").join(account);
            // Asked every tick while waiting (STAB-003): write (and flush) only when the
            // request does not already name this world.
            if std::fs::read_to_string(&path).is_ok_and(|w| w.trim() == self.me) {
                return;
            }
            let _ = write_whole(&path, &self.me);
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

    /// Whether a world is running: its lease thread touches its presence file every second
    /// (`lease.rs`). A file dated in the future (the clock went back) is fresh.
    pub fn alive(&self, world: &str) -> bool {
        fresh(&self.presence.join(format!("{world}.tsv")))
    }

    /// `alive`, without a store (the offline tools): whether world `world`'s presence file in
    /// `accounts_dir` is fresh. False for no world.
    pub fn alive_in(accounts_dir: &Path, world: &str) -> bool {
        file_safe(world) && fresh(&accounts_dir.join("presence").join(format!("{world}.tsv")))
    }

    /// This world's journal: the batch of account files being written, whole, until the last
    /// of them is on disk.
    fn journal(&self) -> PathBuf {
        self.journal_of(&self.me)
    }

    fn journal_of(&self, world: &str) -> PathBuf {
        self.dir.join("journal").join(format!("{world}.batch"))
    }

    /// Read an account to take it over from a world that is not running: that world's
    /// unfinished batch (if a crash cut one short) is finished first, so what is taken over
    /// is never half of a trade (economy audit, duplication).
    pub fn take_over_read(&self, account: &str) -> Option<Account> {
        let a = self.read(account)?;
        if !a.holder.is_empty() && a.holder != self.me && file_safe(&a.holder) {
            if self.recover_as(&a.holder) > 0 {
                println!("  finished {}'s interrupted save before taking {account} over", a.holder);
            }
            return self.read(account);
        }
        Some(a)
    }

    /// Write several accounts' files as one: all of them or, after a crash, all of them at
    /// the next start. An item that went from one account to another (a trade, a Market
    /// sale) is in both files of the batch, so it can never be in both or in neither on
    /// disk. The batch goes to the journal first (one file, renamed into place); then each
    /// file is written; then the journal goes. Returns the accounts written, and those left
    /// out because another world holds them now.
    fn commit(&self, batch: &[(String, String)]) -> (Vec<String>, Vec<String>) {
        let _held = self.lock.lock().unwrap();
        let _store = if batch.len() > 1 { self.store_lock() } else { None };
        let mut lost = Vec::new();
        let mine: Vec<&(String, String)> = batch
            .iter()
            .filter(|(account, _)| {
                let ours = file_safe(account) && !self.elsewhere(account);
                if !ours && file_safe(account) {
                    lost.push(account.clone());
                }
                ours
            })
            .collect();
        let journal = self.journal();
        if mine.len() > 1 {
            let mut text = String::new();
            for (account, body) in &mine {
                text += &format!("@@account\t{account}\t{}\n{body}", body.len());
            }
            text += "@@end\n";
            if let Some(dir) = journal.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            if !write_whole(&journal, &text) {
                eprintln!("could not write the save journal {}", journal.display());
            }
        }
        let mut done = Vec::new();
        for (account, body) in &mine {
            // Asked again just before the write: a take-over can land while the journal is
            // written (SEC-03), and its file must not be written back over.
            if self.elsewhere(account) {
                lost.push(account.clone());
            } else if write_whole(&self.file(account), body) {
                done.push(account.clone());
            } else {
                eprintln!("could not save characters to {}", self.file(account).display());
            }
        }
        if mine.len() > 1 && done.len() == mine.len() {
            let _ = std::fs::remove_file(&journal);
        }
        (done, lost)
    }

    /// Whether the account's file names another world as its holder.
    fn elsewhere(&self, account: &str) -> bool {
        std::fs::read_to_string(self.file(account)).ok().map(|t| parse(&t).holder).is_some_and(|h| h != self.me)
    }

    /// At start, before anything is loaded: finish a batch a crash interrupted. Every file
    /// of a complete journal is written again (those this world still holds); a journal cut
    /// short was never acted on (it is renamed into place whole) and is dropped. Returns how
    /// many files were put right.
    pub fn recover(&self) -> usize {
        self.recover_as(&self.me)
    }

    /// `recover` for world `world`'s journal: each file is written only while `world` still
    /// holds it (or nobody does).
    fn recover_as(&self, world: &str) -> usize {
        let journal = self.journal_of(world);
        let Ok(text) = std::fs::read_to_string(&journal) else { return 0 };
        let mut batch = Vec::new();
        let (mut rest, mut complete) = (text.as_str(), false);
        while let Some(head) = rest.strip_prefix("@@account\t") {
            let Some((line, after)) = head.split_once('\n') else { break };
            let Some((account, len)) = line.split_once('\t').and_then(|(a, l)| Some((a, l.parse::<usize>().ok()?))) else { break };
            if after.len() < len || !after.is_char_boundary(len) {
                break;
            }
            batch.push((account.to_string(), after[..len].to_string()));
            rest = &after[len..];
        }
        if rest == "@@end\n" {
            complete = true;
        }
        let mut n = 0;
        if complete {
            let _held = self.lock.lock().unwrap();
            let _store = self.store_lock();
            for (account, body) in &batch {
                let holder = std::fs::read_to_string(self.file(account)).ok().map(|t| parse(&t).holder);
                if file_safe(account) && !holder.is_some_and(|h| h != world) && write_whole(&self.file(account), body) {
                    n += 1;
                }
            }
        }
        let _ = std::fs::remove_file(&journal);
        n
    }

    /// Every instance id in every account's file, whoever holds it, with where it is
    /// (`account/character/ids|vids|quar`): the offline half of duplicate detection.
    pub fn instance_ids(&self) -> Vec<(u64, String)> {
        let mut out = Vec::new();
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return out };
        for e in dir.flatten() {
            let path = e.path();
            if path.extension().and_then(|x| x.to_str()) != Some("tsv") {
                continue;
            }
            let (Some(account), Ok(text)) = (path.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&path)) else { continue };
            out.extend(account_ids(account, &text));
        }
        out.sort();
        out
    }

    /// The ids more than one saved thing claims, each with everywhere it was found.
    pub fn duplicate_ids(&self) -> Vec<(u64, Vec<String>)> {
        duplicates_in(&self.instance_ids())
    }

    /// The saver thread: send it (account, whole file) for the accounts this world holds.
    /// It writes only what changed, and never an account another world holds now. What
    /// changed since the last save is written as one batch (`commit`). Jobs are written in
    /// the order sent; one with an `ack` answers with the accounts it wrote, once they are on
    /// disk (a hand-over waits for that).
    #[cfg(test)]
    pub fn saver(&self) -> Sender<SaveJob> {
        self.saver_fenced(None, None)
    }

    /// `saver`, under a lease (SEC-03): a job stamped with an epoch the lease no longer holds
    /// is not written at all (`Refused::Lapsed`), and accounts left out because another world
    /// holds them now are reported (`Refused::Lost`), so the tick lets go of them.
    pub fn saver_fenced(&self, lease: Option<crate::lease::Lease>, refused: Option<Sender<Refused>>) -> Sender<SaveJob> {
        let (tx, rx) = channel::<SaveJob>();
        let store = self.clone();
        std::thread::Builder::new()
            .name("char-saver".into())
            .spawn(move || {
                let mut last: HashMap<String, String> = HashMap::new();
                while let Ok(mut job) = rx.recv() {
                    if let (Some(lease), Some(e)) = (&lease, job.epoch) {
                        if !lease.holds(e) {
                            if let Some(r) = &refused {
                                let _ = r.send(Refused::Lapsed(e));
                            }
                            if let Some(ack) = job.ack {
                                let _ = ack.send(Vec::new());
                            }
                            continue;
                        }
                    }
                    // A hand-over of an account with no character loaded here: its file as
                    // saved, named for the world it goes to (only if it is still this world's).
                    if let Some((account, to, daily)) = job.hand.take() {
                        if !job.batch.iter().any(|(a, _)| *a == account) {
                            if let Some(a) = store.read(&account).filter(|a| a.holder == store.me) {
                                job.batch.push((account.clone(), header_kit(&to, a.daily.max(daily), a.kit) + &a.chars.iter().map(persist::line).collect::<String>()));
                            }
                        }
                    }
                    let changed: Vec<(String, String)> = job.batch.into_iter().filter(|(account, text)| last.get(account) != Some(text)).collect();
                    let (done, lost) = store.commit(&changed);
                    for (account, text) in changed {
                        if done.contains(&account) {
                            last.insert(account, text);
                        } else {
                            last.remove(&account);
                        }
                    }
                    if !lost.is_empty() {
                        if let Some(r) = &refused {
                            let _ = r.send(Refused::Lost(lost));
                        }
                    }
                    if let Some(ack) = job.ack {
                        let _ = ack.send(done);
                    }
                }
            })
            .expect("spawn character saver");
        tx
    }
}

/// What the saver did not write, for the tick (SEC-03).
#[derive(Debug, PartialEq, Eq)]
pub enum Refused {
    /// The job was built under this epoch, which the lease no longer holds: nothing written.
    Lapsed(u64),
    /// These accounts' files name another world now: not written.
    Lost(Vec<String>),
}

/// What the saver thread is sent: whole account files, and, for a write the sender must
/// wait for, where to say which were written.
pub struct SaveJob {
    pub batch: Vec<(String, String)>,
    pub ack: Option<Sender<Vec<String>>>,
    /// A hand-over (account, world it goes to, its login-gold day) whose text the saver makes
    /// from the file, when no character of it is loaded here (so the batch has no text for it).
    pub hand: Option<(String, String, u64)>,
    /// The lease epoch the batch was built under (`lease::Fence::epoch`); None: not checked.
    pub epoch: Option<u64>,
}

impl From<Vec<(String, String)>> for SaveJob {
    fn from(batch: Vec<(String, String)>) -> SaveJob {
        SaveJob { batch, ack: None, hand: None, epoch: None }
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

/// The ids of a sorted `Store::instance_ids` list that more than one saved thing claims.
pub fn duplicates_in(ids: &[(u64, String)]) -> Vec<(u64, Vec<String>)> {
    let mut out: Vec<(u64, Vec<String>)> = Vec::new();
    for (id, at) in ids {
        match out.last_mut() {
            Some((last, places)) if last == id => places.push(at.clone()),
            _ => out.push((*id, vec![at.clone()])),
        }
    }
    out.retain(|(_, places)| places.len() > 1);
    out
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
        tx.send(vec![("austin".into(), header("us-north-east-2", 0))].into()).unwrap();
        drop(tx);
        std::thread::sleep(Duration::from_millis(200));
        assert_eq!(store.read("austin").unwrap().holder, "us-north-east-1");
        assert!(store.claim_new("carol", 3) && !store.claim_new("carol", 3));
        // A batch is all or nothing. A trade moved an item from Dana to Erin; the crash came
        // after the journal and Dana's file, before Erin's: at the next start both are right.
        let me = Store::new(&root, "us-north-east-1");
        let saved = |name: &str, account: &str, extra: &str| header("us-north-east-1", 0) + &line(Saved { name: name.into(), account: account.into(), class: 1, level: 5, extra: extra.into(), ..Saved::default() });
        assert_eq!(me.commit(&[("dana".into(), saved("Dana", "dana", "\tids=abc")), ("erin".into(), saved("Erin", "erin", ""))]).0.len(), 2);
        assert!(!me.journal().exists(), "a finished batch leaves no journal");
        let after = [("dana".to_string(), saved("Dana", "dana", "")), ("erin".to_string(), saved("Erin", "erin", "\tids=abc"))];
        let mut text = String::new();
        for (a, body) in &after {
            text += &format!("@@account\t{a}\t{}\n{body}", body.len());
        }
        std::fs::create_dir_all(me.journal().parent().unwrap()).unwrap();
        std::fs::write(me.journal(), text.clone() + "@@end\n").unwrap();
        std::fs::write(root.join("characters/dana.tsv"), &after[0].1).unwrap();
        // Before recovery the id is in neither file: lost. After it, in Erin's alone.
        assert!(me.instance_ids().is_empty());
        assert_eq!(me.recover(), 2);
        assert_eq!(me.instance_ids(), vec![(0xabc, "erin/Erin/ids".to_string())]);
        assert!(!me.journal().exists() && me.recover() == 0);
        // A journal that is not whole is never acted on.
        std::fs::write(me.journal(), &text[..text.len() - 10]).unwrap();
        std::fs::write(root.join("characters/dana.tsv"), saved("Dana", "dana", "\tvids=0,abc")).unwrap();
        assert_eq!(me.recover(), 0);
        // And the scan: the same id in two saves is found, with where.
        assert_eq!(me.duplicate_ids(), vec![(0xabc, vec!["dana/Dana/vids".to_string(), "erin/Erin/ids".to_string()])]);
        store.want("austin");
        assert_eq!(store.wants(), vec![("austin".to_string(), "us-north-east-2".to_string())]);
        store.unwant("austin");
        assert!(store.wants().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SEC-13: the daily backup copies `characters/` holding the store's lock, as `flock` does in
    /// `deploy/backup.sh`. While the saver streams batches that move gold between two accounts,
    /// every copy taken under the lock holds exactly one batch: the total never changes. Without
    /// the lock a copy could catch one file of a batch new and the other old.
    #[test]
    fn a_backup_under_the_store_lock_holds_whole_batches() {
        let root = std::env::temp_dir().join(format!("lotl-backup-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Store::new(&root, "w1");
        let text = |account: &str, bank: i64| header("w1", 0) + &persist::line(&Saved { name: account.to_uppercase(), account: account.into(), class: 1, level: 5, bank, ..Saved::default() });
        let tx = store.saver();
        let writer = std::thread::spawn(move || {
            for i in 0..400i64 {
                let (tx2, rx) = channel();
                tx.send(SaveJob { batch: vec![("ann".into(), text("ann", 1_000 - i)), ("bo".into(), text("bo", i))], ack: Some(tx2), hand: None, epoch: None }).unwrap();
                rx.recv().unwrap();
            }
        });
        let dir = root.join("characters");
        let mut copies = 0;
        while !writer.is_finished() {
            let lock = std::fs::OpenOptions::new().create(true).truncate(false).read(true).write(true).open(dir.join(LOCK_FILE)).unwrap();
            lock.lock().unwrap();
            let bank = |a: &str| std::fs::read_to_string(dir.join(format!("{a}.tsv"))).ok().map(|t| parse(&t).chars.iter().map(|c| c.bank).sum::<i64>());
            if let (Some(a), Some(b)) = (bank("ann"), bank("bo")) {
                assert_eq!(a + b, 1_000, "copy {copies}: half a batch");
                copies += 1;
            }
            drop(lock);
        }
        writer.join().unwrap();
        assert!(copies > 10, "{copies} copies taken");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Economy audit (P0, duplication): a world that crashed in the middle of a batch leaves
    /// a journal that only it reads, at its own next start. Another world taking over one of
    /// its accounts before then read the half-written files: a trade on disk on one side
    /// only. A take-over first finishes the dead world's journal.
    #[test]
    fn taking_over_from_a_crashed_world_finishes_its_half_written_batch() {
        let root = std::env::temp_dir().join(format!("lotl-takeover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let dead = Store::new(&root, "w2");
        let saved = |name: &str, account: &str, bank: i64| header("w2", 0) + &persist::line(&Saved { name: name.into(), account: account.into(), class: 1, level: 5, bank, ..Saved::default() });
        // Last good state: 1,000 each.
        assert!(dead.write("dana", &saved("Dana", "dana", 1_000)) && dead.write("erin", &saved("Erin", "erin", 1_000)));
        // Erin paid Dana 600. The batch's journal is whole; the crash came after Dana's file.
        let after = [("dana".to_string(), saved("Dana", "dana", 1_600)), ("erin".to_string(), saved("Erin", "erin", 400))];
        let mut text = String::new();
        for (a, body) in &after {
            text += &format!("@@account\t{a}\t{}\n{body}", body.len());
        }
        std::fs::create_dir_all(dead.journal().parent().unwrap()).unwrap();
        std::fs::write(dead.journal(), text + "@@end\n").unwrap();
        std::fs::write(dead.file("dana"), &after[0].1).unwrap();
        // w1 takes Erin over (w2 is not running) the way `acquire` does.
        let me = Store::new(&root, "w1");
        let erin = me.take_over_read("erin").unwrap();
        let dana = me.read("dana").unwrap();
        assert_eq!((dana.chars[0].bank, erin.chars[0].bank), (1_600, 400), "the dead world's batch is finished first");
        assert!(!dead.journal().exists());
        let _ = std::fs::remove_dir_all(&root);
    }
}

