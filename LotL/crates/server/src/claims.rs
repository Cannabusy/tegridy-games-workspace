//! Account claims, the hand-over requests and the release's files, on a thread of their own.
//!
//! Before Phase A (S57) the tick thread did this disk work itself: claiming a new account and
//! taking one over from a world that is not running wrote the account file with `sync_all`;
//! listing `characters/wants` twice a second; reading the restart and update files and the
//! live tuning file's date once a second. A slow disk flush showed as a slow tick for everyone
//! at the moment one player first entered a world (`docs/server-pause-investigation.md`).
//!
//! Now the tick only hands jobs over and picks the answers up, never waiting, as friends,
//! whispers and clans do (`sidedisk.rs`). Ownership stays atomic:
//!
//! * A claim is pending from the moment it is asked for until this thread answers. The player
//!   is let in only on an answer that the account is this world's (`Got::Claimed`, `Got::Have`,
//!   `Got::TookOver`), and a claim or take-over answers only once the file naming this world is
//!   flushed to the disk. Other players keep playing meanwhile.
//! * One claim per account is in flight at a time (`Claims::ask`), so a reconnect while it is
//!   pending waits for the same answer instead of claiming twice.
//! * Two worlds claiming one new account race on creating its file (`create_new`): one wins,
//!   the other asks the winner for it.
//! * An account that is being handed to another world (`game.rs`, `Transit`) is not claimed
//!   back until the hand-over has an answer, and one with a claim pending is not handed over.
//!
//! The jobs run in the order they were handed over, so `Unwant` after a claim sees it.

use crate::store::{Account, Store};
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, SystemTime};

pub enum Job {
    /// Get an account's characters for this world, if they can be had now (see `acquire`).
    Acquire { account: String, daily: u64, known: Vec<String> },
    /// Ask an account's holder to hand it here; stop asking.
    Want(String),
    Unwant(String),
    /// List every request for an account (`characters/wants`), each with whether this world
    /// is named the account's holder (only those can be handed over from here).
    Wants,
    /// Read an account's file to show its characters (the roster of an account held elsewhere),
    /// and its Graveyard (every roster shows it: read here, never on the tick).
    Roster { account: String, tag: u64 },
    /// Read every account this world holds again after its lease lapsed (SEC-03, `lease.rs`):
    /// answers with those whose file names another world now.
    Verify { accounts: Vec<String>, epoch: u64 },
    /// Read the restart and update files, the live tuning file (when its date changed) and the
    /// admin lists (SEC-08: the tick reads none of them itself).
    Files { restart: PathBuf, soon: PathBuf, tuning: PathBuf, lists: Vec<PathBuf> },
    /// Tests: answer once every job before this one is done.
    #[allow(dead_code)]
    Sync(Sender<()>),
    /// Tests: stand still this long, like a disk that stops answering.
    #[allow(dead_code)]
    Stall(Duration),
}

/// What a claim came to.
#[derive(Debug)]
pub enum Got {
    /// A new account, claimed for this world (no characters yet). The file is on disk.
    Claimed,
    /// This world is named its holder: here are its characters.
    Have(Account),
    /// Its world is not running: taken over (the file now names this world, on disk).
    TookOver { from: String, account: Account },
    /// Another world holds it: asked for it. The characters as saved, to show meanwhile.
    Asked(Vec<crate::persist::Saved>),
    /// Could not be had now (unreadable, or the take-over write failed): asked again later.
    Failed,
}

/// How often, in ticks, the tick thread lists hand-over requests and asks again for the
/// accounts it waits for (STAB-003). Every tick: each costs a directory listing or a small file
/// read on the claims thread, never on the tick, and only one of each is in flight.
pub const HANDOVER_EVERY: u32 = 1;

pub enum News {
    Acquired { account: String, got: Got },
    /// (account, the world asking, whether this world holds it).
    Wants(Vec<(String, String, bool)>),
    Roster { account: String, tag: u64, saved: Option<Account>, fallen: Vec<lw_protocol::auth::FallenEntry> },
    /// `tuning`: the live tuning file's text when its date changed since the last read (""
    /// if it is gone); `lists`: each list file's text (None: missing), in the order asked.
    Files { restart: Option<String>, soon: Option<String>, tuning: Option<String>, lists: Vec<Option<String>> },
    /// The held accounts another world holds now, read under `epoch`.
    Verified { epoch: u64, lost: Vec<String> },
}

/// Decide and do a claim, on the disk side. The same rules the tick thread followed before.
pub fn acquire(store: &Store, account: &str, daily: u64, known: &[String]) -> Got {
    match store.read(account) {
        None => {
            if store.claim_new(account, daily) {
                return Got::Claimed;
            }
            store.want(account);
            Got::Asked(store.read(account).map(|a| a.chars).unwrap_or_default())
        }
        Some(a) if a.holder == store.me => Got::Have(a),
        Some(a) if a.holder.is_empty() || !known.contains(&a.holder) || !store.alive(&a.holder) => {
            // Its world is not running: take it over as saved, after finishing any save that
            // world's crash cut short.
            let Some(a) = store.take_over_read(account) else { return Got::Failed };
            // Asked again just before the write (SEC-03): a world that came back meanwhile
            // keeps its account.
            if !a.holder.is_empty() && a.holder != store.me && known.contains(&a.holder) && store.alive(&a.holder) {
                return Got::Failed;
            }
            let text = crate::store::header_kit(&store.me, a.daily, a.kit) + &a.chars.iter().map(crate::persist::line).collect::<String>();
            if !store.write(account, &text) {
                return Got::Failed;
            }
            Got::TookOver { from: if a.holder.is_empty() { "nobody".into() } else { a.holder.clone() }, account: a }
        }
        Some(a) => {
            store.want(account);
            Got::Asked(a.chars)
        }
    }
}

fn work(store: Store, jobs: Receiver<Job>, news: Sender<News>) {
    // The tuning file's date at the last read (None before the first).
    let mut tuning_stamp: Option<Option<SystemTime>> = None;
    for job in jobs {
        let said = match job {
            Job::Acquire { account, daily, known } => {
                let got = acquire(&store, &account, daily, &known);
                news.send(News::Acquired { account, got }).is_ok()
            }
            Job::Want(account) => {
                store.want(&account);
                true
            }
            Job::Unwant(account) => {
                store.unwant(&account);
                true
            }
            Job::Wants => {
                let wants = store.wants().into_iter().filter(|(_, to)| *to != store.me).map(|(a, to)| {
                    let mine = store.read(&a).is_some_and(|x| x.holder == store.me);
                    (a, to, mine)
                });
                news.send(News::Wants(wants.collect())).is_ok()
            }
            Job::Roster { account, tag } => news.send(News::Roster { saved: store.read(&account), fallen: crate::graveyard::read(&store.accounts_dir(), &account), account, tag }).is_ok(),
            Job::Files { restart, soon, tuning, lists } => {
                let stamp = std::fs::metadata(&tuning).and_then(|m| m.modified()).ok();
                let tuning = (tuning_stamp != Some(stamp)).then(|| {
                    tuning_stamp = Some(stamp);
                    std::fs::read_to_string(&tuning).unwrap_or_default()
                });
                news.send(News::Files {
                    restart: std::fs::read_to_string(restart).ok(),
                    soon: std::fs::read_to_string(soon).ok(),
                    tuning,
                    lists: lists.iter().map(|p| std::fs::read_to_string(p).ok()).collect(),
                })
                .is_ok()
            }
            Job::Verify { accounts, epoch } => {
                let lost = accounts.into_iter().filter(|a| store.read(a).is_some_and(|x| !x.holder.is_empty() && x.holder != store.me)).collect();
                news.send(News::Verified { epoch, lost }).is_ok()
            }
            Job::Sync(tx) => {
                let _ = tx.send(());
                true
            }
            Job::Stall(d) => {
                std::thread::sleep(d);
                true
            }
        };
        if !said {
            break;
        }
    }
}

/// The tick thread's side: hands jobs over, keeps one of each periodic kind in flight, and
/// one claim per account.
pub struct Claims {
    jobs: Sender<Job>,
    news: Receiver<News>,
    /// Accounts with a claim in flight.
    pending: HashSet<String>,
    wants_out: bool,
    files_out: bool,
}

impl Claims {
    pub fn start(store: Store) -> Claims {
        let (jobs, rx) = channel::<Job>();
        let (tx, news) = channel::<News>();
        let _ = std::thread::Builder::new().name("claims disk".into()).spawn(move || work(store, rx, tx));
        Claims { jobs, news, pending: HashSet::new(), wants_out: false, files_out: false }
    }

    fn send(&self, job: Job) {
        let _ = self.jobs.send(job);
    }

    /// Ask for an account's characters, unless a claim for it is already in flight. True if a
    /// claim was sent now.
    pub fn ask(&mut self, account: &str, daily: u64, known: &[String]) -> bool {
        if !self.pending.insert(account.to_string()) {
            return false;
        }
        self.send(Job::Acquire { account: account.to_string(), daily, known: known.to_vec() });
        true
    }

    pub fn pending(&self, account: &str) -> bool {
        self.pending.contains(account)
    }

    pub fn unwant(&self, account: &str) {
        self.send(Job::Unwant(account.to_string()));
    }

    #[allow(dead_code)]
    pub fn want(&self, account: &str) {
        self.send(Job::Want(account.to_string()));
    }

    pub fn roster(&self, account: &str, tag: u64) {
        self.send(Job::Roster { account: account.to_string(), tag });
    }

    /// List the hand-over requests, if no listing is in flight.
    pub fn list_wants(&mut self) {
        if !std::mem::replace(&mut self.wants_out, true) {
            self.send(Job::Wants);
        }
    }

    /// Read the held accounts' files again (SEC-03); answered with `News::Verified`.
    pub fn verify(&self, accounts: Vec<String>, epoch: u64) {
        self.send(Job::Verify { accounts, epoch });
    }

    /// Read the release's files, if no read is in flight.
    pub fn read_files(&mut self, restart: PathBuf, soon: PathBuf, tuning: PathBuf, lists: Vec<PathBuf>) {
        if !std::mem::replace(&mut self.files_out, true) {
            self.send(Job::Files { restart, soon, tuning, lists });
        }
    }

    /// Everything answered so far, without waiting.
    pub fn news(&mut self) -> Vec<News> {
        let out: Vec<News> = self.news.try_iter().collect();
        for n in &out {
            match n {
                News::Acquired { account, .. } => {
                    self.pending.remove(account);
                }
                News::Wants(_) => self.wants_out = false,
                News::Files { .. } => self.files_out = false,
                News::Roster { .. } | News::Verified { .. } => {}
            }
        }
        out
    }

    /// Tests: wait (up to `limit`) until every job handed over so far
    /// is done. The answers stay queued for `news`.
    #[cfg(test)]
    pub fn settle(&self, limit: Duration) -> bool {
        let (tx, rx) = channel();
        self.send(Job::Sync(tx));
        rx.recv_timeout(limit).is_ok()
    }

    #[cfg(test)]
    pub fn stall(&self, d: Duration) {
        self.send(Job::Stall(d));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    fn root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("lotl-claims-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn wait_news(c: &mut Claims) -> Vec<News> {
        let t = Instant::now();
        loop {
            let n = c.news();
            if !n.is_empty() || t.elapsed() > Duration::from_secs(10) {
                return n;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    /// Two worlds let a player in on the same new account at the same moment: exactly one
    /// claims it, the other asks that one for it. Run many times over, since it is a race.
    #[test]
    fn two_logins_to_one_new_account_one_wins() {
        let dir = root("race");
        // Both worlds see each other as running.
        std::fs::create_dir_all(dir.join("presence")).unwrap();
        for w in ["w1", "w2"] {
            std::fs::write(dir.join("presence").join(format!("{w}.tsv")), "").unwrap();
        }
        let known = vec!["w1".to_string(), "w2".to_string()];
        for i in 0..40 {
            let account = format!("acct{i}");
            let barrier = std::sync::Arc::new(std::sync::Barrier::new(2));
            let got: Vec<Got> = ["w1", "w2"]
                .iter()
                .map(|w| {
                    let (store, account, known, barrier) = (Store::new(&dir, w), account.clone(), known.clone(), barrier.clone());
                    std::thread::spawn(move || {
                        barrier.wait();
                        acquire(&store, &account, 0, &known)
                    })
                })
                .collect::<Vec<_>>()
                .into_iter()
                .map(|t| t.join().unwrap())
                .collect();
            let claimed: Vec<usize> = got.iter().enumerate().filter(|(_, g)| matches!(g, Got::Claimed)).map(|(k, _)| k).collect();
            assert_eq!(claimed.len(), 1, "round {i}: {got:?}");
            let loser = 1 - claimed[0];
            assert!(matches!(got[loser], Got::Asked(_)), "round {i}: the other world asks: {got:?}");
            let holder = Store::new(&dir, "w1").read(&account).unwrap().holder;
            assert_eq!(holder, ["w1", "w2"][claimed[0]]);
            let wants = Store::new(&dir, "w1").wants();
            assert!(wants.iter().any(|(a, w)| *a == account && w == ["w1", "w2"][loser]));
            // The winner's listing names it as its own to hand over; the loser's does not.
            let mut c = Claims::start(Store::new(&dir, ["w1", "w2"][claimed[0]]));
            c.list_wants();
            let listed = wait_news(&mut c);
            assert!(listed.iter().any(|n| matches!(n, News::Wants(w) if w.iter().any(|(a, _, mine)| *a == account && *mine))));
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// STAB-003: a hand-over between two running worlds, driven as the game loop drives it
    /// (`HANDOVER_EVERY`), at 30 ticks a second: the asker gets the account within a few ticks
    /// of the holder letting go, with no half-second list or re-ask wait on either side. The
    /// holder's write here stands in for the saver's hand-over batch (tested in game.rs).
    #[test]
    fn a_handover_between_running_worlds_takes_a_few_ticks() {
        let dir = root("latency");
        std::fs::create_dir_all(dir.join("presence")).unwrap();
        for w in ["w1", "w2"] {
            std::fs::write(dir.join("presence").join(format!("{w}.tsv")), "").unwrap();
        }
        let known = vec!["w1".to_string(), "w2".to_string()];
        let s1 = Store::new(&dir, "w1");
        let s = crate::persist::Saved { name: "Zed".into(), account: "zed".into(), class: lw_kernel::class::KNIGHT, level: 4, ..Default::default() };
        assert!(s1.write("zed", &(crate::store::header("w1", 0) + &crate::persist::line(&s))));
        let (mut holder, mut asker) = (Claims::start(Store::new(&dir, "w1")), Claims::start(Store::new(&dir, "w2")));
        let tick = Duration::from_millis(1000 / lw_kernel::config::TICK_HZ as u64);
        let mut worst = 0;
        for round in 0..5 {
            // Back to w1 for the next round.
            assert!(s1.write("zed", &(crate::store::header("w1", 0) + &crate::persist::line(&s))));
            let (start, mut handed_at, mut got_at) = (Instant::now(), None, None);
            for t in 0..(lw_kernel::config::TICK_HZ * 5) {
                if t % HANDOVER_EVERY == 0 {
                    holder.list_wants();
                    if !asker.pending("zed") {
                        asker.ask("zed", 0, &known);
                    }
                }
                for n in holder.news() {
                    if let News::Wants(w) = n {
                        if handed_at.is_none() && w.iter().any(|(a, to, mine)| a == "zed" && to == "w2" && *mine) {
                            assert!(Store::new(&dir, "w1").write("zed", &(crate::store::header("w2", 0) + &crate::persist::line(&s))));
                            handed_at = Some(t);
                        }
                    }
                }
                if asker.news().iter().any(|n| matches!(n, News::Acquired { account, got: Got::Have(_) } if account == "zed")) {
                    got_at = Some(t);
                    break;
                }
                std::thread::sleep(tick);
            }
            let (handed, got) = (handed_at.expect("the holder saw the request"), got_at.expect("the asker got it"));
            Store::new(&dir, "w2").unwant("zed");
            worst = worst.max(got);
            println!("round {round}: request seen at tick {handed}, account here at tick {got} ({} ms)", start.elapsed().as_millis());
        }
        // Twice a second on each side, as before, was up to 15 + 15 ticks.
        assert!(worst <= 8, "took {worst} ticks");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Wave 2 finding: the roster's Graveyard is read here, never on the tick; the tick keeps
    /// it (`Owners::set_fallen`) and adds a character that falls meanwhile (`Owners::fell`).
    #[test]
    fn the_roster_graveyard_is_read_off_the_tick() {
        let dir = root("graveyard");
        let entry = |level: u8| lw_protocol::auth::FallenEntry { when: 1, class: 0, level, prestige: 0, elixirs: 0, kills: 3, place: "Realm".into() };
        crate::graveyard::bury(&dir, "ann", &entry(7));
        let mut c = Claims::start(Store::new(&dir, "w1"));
        c.roster("ann", 5);
        let news = wait_news(&mut c);
        let Some(News::Roster { account, tag: 5, fallen, .. }) = news.into_iter().next() else { panic!("no roster") };
        assert_eq!((account.as_str(), fallen.len(), fallen[0].level), ("ann", 1, 7));
        let mut owners = crate::characters::Owners::default();
        owners.set_fallen("ann", fallen);
        owners.fell("ann", entry(9));
        let out = owners.roster_saved("ann", &[], lw_protocol::auth::ACC_OK);
        let r = lw_protocol::auth::Roster::decode(&out[2..]).expect("a roster");
        assert_eq!(r.fallen.iter().map(|f| f.level).collect::<Vec<_>>(), vec![9, 7], "newest first, no file read");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A player reconnects while the first claim is still waiting on the disk: no second
    /// claim goes out, and the one answer lets both attempts in.
    #[test]
    fn a_reconnect_during_a_pending_claim_waits_for_the_same_claim() {
        let dir = root("reconnect");
        let mut c = Claims::start(Store::new(&dir, "w1"));
        c.stall(Duration::from_millis(300));
        assert!(c.ask("ann", 0, &[]));
        assert!(c.pending("ann"));
        // The reconnect, and a third try, while the disk is still stuck.
        assert!(!c.ask("ann", 0, &[]));
        assert!(!c.ask("ann", 0, &[]));
        assert!(c.news().is_empty(), "no answer before the disk has done it");
        let news = wait_news(&mut c);
        let claims: Vec<&Got> = news.iter().filter_map(|n| if let News::Acquired { account, got } = n { (account == "ann").then_some(got) } else { None }).collect();
        assert_eq!(claims.len(), 1);
        assert!(matches!(claims[0], Got::Claimed));
        assert!(!c.pending("ann"));
        // The file names this world, and it is on disk before the answer came.
        assert_eq!(Store::new(&dir, "w1").read("ann").unwrap().holder, "w1");
        // Asked again now (the player signs in once more): the account is simply this world's.
        assert!(c.ask("ann", 0, &[]));
        let again = wait_news(&mut c);
        assert!(again.iter().any(|n| matches!(n, News::Acquired { got: Got::Have(_), .. })));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A take-over from a world that is not running: the file names this world when the
    /// answer comes, and nothing of the characters is lost.
    #[test]
    fn a_take_over_answers_once_the_file_is_this_worlds() {
        let dir = root("takeover");
        let s = crate::persist::Saved { name: "Bo".into(), account: "bo".into(), class: lw_kernel::class::KNIGHT, level: 4, bank: 777, ..Default::default() };
        assert!(Store::new(&dir, "w2").write("bo", &(crate::store::header("w2", 3) + &crate::persist::line(&s))));
        // w2's presence file is missing: it is not running.
        match acquire(&Store::new(&dir, "w1"), "bo", 0, &["w1".to_string(), "w2".to_string()]) {
            Got::TookOver { from, account } => {
                assert_eq!(from, "w2");
                assert_eq!(account.chars.iter().map(|c| c.bank).sum::<i64>(), 777);
            }
            other => panic!("{other:?}"),
        }
        let a = Store::new(&dir, "w1").read("bo").unwrap();
        assert_eq!((a.holder.as_str(), a.daily, a.chars.len()), ("w1", 3, 1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The disk stops answering for two seconds: handing over claims, listing requests and
    /// reading files cost the tick thread nothing.
    #[test]
    fn a_stuck_disk_does_not_hold_the_ticks() {
        let dir = root("stall");
        let mut c = Claims::start(Store::new(&dir, "w1"));
        c.stall(Duration::from_secs(2));
        let t = Instant::now();
        for i in 0..40 {
            c.ask(&format!("p{}", i % 7), 0, &[]);
            c.list_wants();
            c.read_files(dir.join("restart"), dir.join("soon"), dir.join("tuning.cfg"), vec![dir.join("admins.txt")]);
            c.roster("p1", i);
            let _ = c.news();
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(ms < 200.0, "40 ticks' disk work took {ms:.0} ms with the disk stuck");
        // Once the disk answers, every claim does (one per account), and nothing is lost.
        assert!(c.settle(Duration::from_secs(10)));
        let news = c.news();
        let claimed = news.iter().filter(|n| matches!(n, News::Acquired { .. })).count();
        assert_eq!(claimed, 7);
        assert_eq!(news.iter().filter(|n| matches!(n, News::Wants(_))).count(), 1);
        assert_eq!(news.iter().filter(|n| matches!(n, News::Files { .. })).count(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
