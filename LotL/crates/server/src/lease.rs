//! A world's hold on its accounts (SEC-03).
//!
//! Another world takes an account over when the world that holds it looks stopped: its
//! presence file (`presence/<world>.tsv`) has not been touched for `store::TAKEOVER_AFTER`
//! (60 s). A world that was only paused (`kill -STOP`, a frozen VM, a disk that stopped
//! answering) used to wake up and play on with accounts that were no longer its own: a player
//! still connected there could hand an item to a friend, the friend's file was saved with it,
//! and the world that took the account over had it too. One item in two accounts.
//!
//! So a world keeps a lease and acts only while it is unbroken:
//!
//! * a thread of its own (not behind the friends and clan jobs) touches the presence file every
//!   `RENEW` and notes when that worked;
//! * the tick acts only while the last renewal is younger than `LAPSE` (6 s, a tenth of the
//!   time another world waits) and no renewal came after a gap longer than that (each such gap
//!   starts a new `epoch`);
//! * once it lapses the world stops: no command, no step, no save (`Fence`), until the lease
//!   has been whole again for `SETTLE` and the claims thread has read every account file it
//!   holds; accounts whose file names another world are let go of then (their players are
//!   told they signed in elsewhere) without a save;
//! * the saver refuses a batch built under an earlier epoch, and reports any account whose
//!   file another world holds (`store::Refused`), which the tick lets go of the same way;
//! * a pause that fell inside a tick (the tick began with the lease whole and ended without it)
//!   can have moved something between a lost account and a kept one after the take-over. That
//!   world cannot tell what, so if it then finds an account lost it stops (a panic, SEC-07) and
//!   starts again from its last save, which is whole.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering::*};
use std::sync::{Arc, Weak};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// How often the presence file is touched.
pub const RENEW: Duration = Duration::from_secs(1);
/// A lease not renewed for this long is lapsed: the world stops acting.
pub const LAPSE: Duration = Duration::from_secs(6);
/// After a lapse, the lease must be whole again this long before the files are read: a world
/// that read this world's presence as stale just before it was renewed has had time to finish
/// writing what it took over.
pub const SETTLE: Duration = Duration::from_secs(2);

// The other worlds wait ten times as long as this world does before acting on a silence.
const _: () = assert!(LAPSE.as_secs() * 10 <= crate::store::TAKEOVER_AFTER.as_secs());

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64)
}

struct Inner {
    path: PathBuf,
    /// Unix ms of the last renewal that reached the file.
    renewed: AtomicU64,
    /// Bumped by a renewal that came after a gap longer than `LAPSE`.
    epoch: AtomicU64,
    /// Unix ms when the current epoch began.
    since: AtomicU64,
    /// Tests: renewals skipped while set (a paused process).
    #[cfg(test)]
    held: std::sync::atomic::AtomicBool,
}

#[derive(Clone)]
pub struct Lease {
    inner: Arc<Inner>,
}

/// Touch the presence file (made if missing; its contents are the friends list's business).
fn touch(path: &Path, at: SystemTime) -> bool {
    if let Some(dir) = path.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    std::fs::OpenOptions::new().write(true).create(true).truncate(false).open(path).and_then(|f| f.set_modified(at)).is_ok()
}

impl Inner {
    fn renew(&self) {
        #[cfg(test)]
        if self.held.load(SeqCst) {
            return;
        }
        let at = SystemTime::now();
        let ms = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64);
        if !touch(&self.path, at) {
            return;
        }
        if ms.saturating_sub(self.renewed.load(SeqCst)) > LAPSE.as_millis() as u64 {
            // A gap: whatever the tick began under is over. The epoch moves before the time
            // does, so a tick that reads the new time also reads the new epoch.
            self.epoch.fetch_add(1, SeqCst);
            self.since.store(ms, SeqCst);
        }
        self.renewed.store(ms, SeqCst);
    }
}

impl Lease {
    /// Start renewing `presence/<me>.tsv` under `presence`; the first renewal is done here.
    pub fn start(presence: &Path, me: &str) -> Lease {
        let ms = now_ms();
        let inner = Arc::new(Inner {
            path: presence.join(format!("{me}.tsv")),
            renewed: AtomicU64::new(0),
            epoch: AtomicU64::new(0),
            since: AtomicU64::new(ms),
            #[cfg(test)]
            held: std::sync::atomic::AtomicBool::new(false),
        });
        // A first renewal that works is not a gap.
        if touch(&inner.path, SystemTime::now()) {
            inner.renewed.store(ms, SeqCst);
        }
        let weak: Weak<Inner> = Arc::downgrade(&inner);
        let _ = std::thread::Builder::new().name("lease".into()).spawn(move || loop {
            std::thread::sleep(RENEW);
            let Some(inner) = weak.upgrade() else { return };
            inner.renew();
        });
        Lease { inner }
    }

    /// The current epoch (take it when the world may act, and check it with `holds`).
    pub fn epoch(&self) -> u64 {
        self.inner.epoch.load(SeqCst)
    }

    /// Whether the lease has been unbroken since `epoch` was read, and is fresh now.
    pub fn holds(&self, epoch: u64) -> bool {
        let renewed = self.inner.renewed.load(SeqCst);
        let e = self.inner.epoch.load(SeqCst);
        e == epoch && now_ms().saturating_sub(renewed) <= LAPSE.as_millis() as u64
    }

    /// Whether the lease is fresh and its epoch has run for at least `SETTLE`.
    pub fn settled(&self) -> bool {
        let e = self.epoch();
        self.holds(e) && now_ms().saturating_sub(self.inner.since.load(SeqCst)) >= SETTLE.as_millis() as u64
    }

    /// Tests: stop renewing (a paused process) or go on.
    #[cfg(test)]
    pub fn hold(&self, on: bool) {
        self.inner.held.store(on, SeqCst);
    }

    /// Tests: as if the last renewal was `ago` back (the file's time too), without waiting.
    #[cfg(test)]
    pub fn backdate(&self, ago: Duration) {
        let at = SystemTime::now() - ago;
        assert!(touch(&self.inner.path, at));
        self.inner.renewed.store(at.duration_since(UNIX_EPOCH).unwrap().as_millis() as u64, SeqCst);
    }

    /// Tests: renew now (the thread's next turn, without its wait).
    #[cfg(test)]
    pub fn renew_now(&self) {
        self.inner.renew();
    }

    /// Tests: as if the current epoch began `ago` back (skip the `SETTLE` wait).
    #[cfg(test)]
    pub fn settle_now(&self) {
        self.inner.since.store(now_ms().saturating_sub(SETTLE.as_millis() as u64), SeqCst);
    }
}

/// What the tick does about the lease, each tick.
#[derive(Debug, PartialEq, Eq)]
pub enum Act {
    /// Play on.
    Go,
    /// Do nothing this tick: the lease is lapsed or the files are being read.
    Wait,
    /// Read every held account's file now (the claims thread), under this epoch.
    Verify(u64),
}

/// Whether the world plays, and what it does after a lapse. The tick calls `begin` before it
/// changes anything and `end` after the last change, and `verified` with what the claims thread
/// read.
#[derive(Default)]
pub struct Fence {
    /// The epoch the world plays under.
    epoch: u64,
    /// Lapsed: (the lapse fell inside a tick, the epoch a read was asked under).
    lapsed: Option<(bool, Option<u64>)>,
}

/// What a read of the held files comes to.
#[derive(Debug, PartialEq, Eq)]
pub enum Verdict {
    /// Play on, after letting go of these accounts (no save of them).
    LetGo(Vec<String>),
    /// The read is stale (the lease lapsed again meanwhile): the next tick asks again.
    Again,
    /// Accounts were lost inside a tick that went on after the take-over: start again from
    /// the last save.
    Restart(Vec<String>),
}

impl Fence {
    pub fn new(lease: &Lease) -> Fence {
        Fence { epoch: lease.epoch(), lapsed: None }
    }

    pub fn lapsed(&self) -> bool {
        self.lapsed.is_some()
    }

    /// The epoch to stamp saves with.
    pub fn epoch(&self) -> u64 {
        self.epoch
    }

    /// At the start of a tick.
    pub fn begin(&mut self, lease: &Lease) -> Act {
        if self.lapsed.is_none() {
            if lease.holds(self.epoch) {
                return Act::Go;
            }
            self.lapsed = Some((false, None));
        }
        match self.lapsed {
            Some((torn, None)) if lease.settled() => {
                let e = lease.epoch();
                self.lapsed = Some((torn, Some(e)));
                Act::Verify(e)
            }
            _ => Act::Wait,
        }
    }

    /// After the last change of a tick that began with `Act::Go`.
    pub fn end(&mut self, lease: &Lease) {
        if self.lapsed.is_none() && !lease.holds(self.epoch) {
            self.lapsed = Some((true, None));
        }
    }

    /// The saver refused a batch built under `epoch` because the lease no longer held: stop,
    /// unless that lapse is already over (the batch was built before it, and the world has
    /// read its files since).
    pub fn refused(&mut self, epoch: u64) {
        if self.lapsed.is_none() && epoch == self.epoch {
            self.lapsed = Some((false, None));
        }
    }

    /// The saver found accounts another world holds now: let go of them, unless the world is
    /// lapsed inside a tick (then it cannot tell what moved after the take-over).
    pub fn lost(&self, lost: Vec<String>) -> Verdict {
        if matches!(self.lapsed, Some((true, _))) {
            Verdict::Restart(lost)
        } else {
            Verdict::LetGo(lost)
        }
    }

    /// What the claims thread read under `epoch`: the held accounts whose file names another
    /// world.
    pub fn verified(&mut self, lease: &Lease, epoch: u64, lost: Vec<String>) -> Verdict {
        let Some((torn, Some(asked))) = self.lapsed else { return Verdict::Again };
        if asked != epoch || !lease.holds(epoch) {
            self.lapsed = Some((torn, None));
            return Verdict::Again;
        }
        if torn && !lost.is_empty() {
            return Verdict::Restart(lost);
        }
        self.lapsed = None;
        self.epoch = epoch;
        Verdict::LetGo(lost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lotl-lease-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// A pause longer than `LAPSE`: the world stops at its next tick, reads its files once the
    /// lease is whole again, and plays on under the new epoch.
    #[test]
    fn a_lapse_stops_the_world_until_its_files_are_read() {
        let d = dir("lapse");
        let lease = Lease::start(&d, "w1");
        let mut f = Fence::new(&lease);
        assert_eq!(f.begin(&lease), Act::Go);
        f.end(&lease);
        // Paused 70 s between two ticks.
        lease.hold(true);
        lease.backdate(Duration::from_secs(70));
        assert_eq!(f.begin(&lease), Act::Wait, "stale lease: no tick");
        lease.hold(false);
        lease.renew_now();
        assert_eq!(f.begin(&lease), Act::Wait, "renewed, not yet settled");
        lease.settle_now();
        let Act::Verify(e) = f.begin(&lease) else { panic!("asks for a read") };
        assert_eq!(f.begin(&lease), Act::Wait, "one read at a time");
        assert_eq!(f.verified(&lease, e, vec!["xan".into()]), Verdict::LetGo(vec!["xan".into()]));
        assert_eq!(f.begin(&lease), Act::Go);
        assert_eq!(f.epoch(), e);
        // A batch from before the lapse, refused late by the saver, changes nothing now.
        f.refused(e - 1);
        assert!(!f.lapsed());
        f.refused(e);
        assert!(f.lapsed());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The pause fell inside a tick: if an account was lost meanwhile the world restarts;
    /// if none was, it plays on.
    #[test]
    fn a_lapse_inside_a_tick_restarts_only_if_something_was_lost() {
        let d = dir("torn");
        let lease = Lease::start(&d, "w1");
        for lost in [vec!["xan".to_string()], vec![]] {
            let mut f = Fence::new(&lease);
            assert_eq!(f.begin(&lease), Act::Go);
            lease.hold(true);
            lease.backdate(Duration::from_secs(70));
            f.end(&lease);
            assert!(f.lapsed());
            lease.hold(false);
            lease.renew_now();
            lease.settle_now();
            let Act::Verify(e) = f.begin(&lease) else { panic!() };
            let v = f.verified(&lease, e, lost.clone());
            if lost.is_empty() {
                assert_eq!(v, Verdict::LetGo(vec![]));
            } else {
                assert_eq!(v, Verdict::Restart(lost));
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// A read that the lease outlived is not trusted.
    #[test]
    fn a_read_under_an_older_epoch_is_asked_again() {
        let d = dir("again");
        let lease = Lease::start(&d, "w1");
        let mut f = Fence::new(&lease);
        lease.hold(true);
        lease.backdate(Duration::from_secs(70));
        assert_eq!(f.begin(&lease), Act::Wait);
        lease.hold(false);
        lease.renew_now();
        lease.settle_now();
        let Act::Verify(e) = f.begin(&lease) else { panic!() };
        // Paused again before the answer came.
        lease.hold(true);
        lease.backdate(Duration::from_secs(70));
        lease.hold(false);
        lease.renew_now();
        assert_eq!(f.verified(&lease, e, vec![]), Verdict::Again);
        lease.settle_now();
        assert!(matches!(f.begin(&lease), Act::Verify(e2) if e2 > e));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The thread renews by itself: a lease left alone stays whole, and the file is fresh.
    #[test]
    fn the_lease_renews_itself() {
        let d = dir("renew");
        let lease = Lease::start(&d, "w1");
        let e = lease.epoch();
        std::thread::sleep(RENEW * 2 + Duration::from_millis(200));
        assert!(lease.holds(e));
        let age = std::fs::metadata(d.join("w1.tsv")).unwrap().modified().unwrap().elapsed().unwrap_or_default();
        assert!(age < RENEW * 2, "{age:?}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
