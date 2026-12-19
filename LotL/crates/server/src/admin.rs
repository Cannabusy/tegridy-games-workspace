//! Admins and bans: two small lists of account names beside `users.tsv`, shared by every
//! world on the machine.
//!
//! `admins.txt` holds the accounts that may open the admin panel (one name a line, `#` starts
//! a comment). A server that finds none writes it naming nobody, and says how to add one
//! (OPS-01: it used to name the owner's account, which anyone could then register on a fresh
//! server). An existing file is never changed at start. `bans.txt` holds
//! banned accounts; the sign-in thread refuses them. Both are read again whenever the file
//! changes. Off the tick (the sign-in thread) that is checked when someone asks; the game
//! thread's lists are `fed`: the claims thread reads the files once a second and hands over
//! what changed (`feed`), and their writes go to a disk thread (`take_writes`), so an admin
//! request or a chat line costs the tick no `stat()` and no write (SEC-08).
//!
//! Being an admin is decided here and nowhere else: every admin request is checked against the
//! list on the server, whatever the client shows.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// A list of lowercase account names in a text file, read again when the file changes.
pub struct NameList {
    path: PathBuf,
    names: BTreeSet<String>,
    stamp: Option<SystemTime>,
    /// The comment line the file starts with when written.
    header: &'static str,
    /// Fed (the game thread): the file's text as last read, and writes waiting for the disk
    /// thread. None: read and written here (the sign-in thread).
    fed: Option<Fed>,
}

/// A list kept by the game thread: never reads or writes the disk itself (SEC-08).
#[derive(Default)]
struct Fed {
    /// The file's text when it was last read (None: missing).
    seen: Option<String>,
    writes: Vec<crate::sidedisk::Job>,
}

impl Fed {
    /// Whether `text`, read from the file, is news: a stale read of what this list wrote
    /// over is not (the list's own write comes back as text equal to its names).
    fn news(&mut self, text: Option<String>) -> Option<String> {
        if text == self.seen {
            return None;
        }
        self.seen = text.clone();
        Some(text.unwrap_or_default())
    }
}

const ADMINS_HEADER: &str = "# Accounts that may open the admin panel (/admin in chat), one a line. Managed from the admin panel.";
/// Under the heading of a new, empty list: how to name the first admin.
const ADMINS_HOW: &str = "# Nobody is an admin yet. Add an account name on its own line below (read again when this file changes).";
const BANS_HEADER: &str = "# Banned accounts, one a line. Managed from the admin panel.";

impl NameList {
    pub fn open(path: PathBuf, header: &'static str) -> NameList {
        let mut l = NameList { path, names: BTreeSet::new(), stamp: None, header, fed: None };
        l.refresh();
        l
    }

    /// For the game thread: from now on fed by `feed` and written through `take_writes`.
    pub fn fed(mut self) -> NameList {
        self.fed = Some(Fed { seen: std::fs::read_to_string(&self.path).ok(), writes: Vec::new() });
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file's text as the claims thread read it (None: missing).
    pub fn feed(&mut self, text: Option<String>) {
        if let Some(text) = self.fed.as_mut().and_then(|f| f.news(text)) {
            self.names = parse_names(&text);
        }
    }

    /// Writes for the disk thread.
    pub fn take_writes(&mut self) -> Vec<crate::sidedisk::Job> {
        self.fed.as_mut().map(|f| std::mem::take(&mut f.writes)).unwrap_or_default()
    }

    /// The admin list. A missing file is written naming nobody (never a default account);
    /// with no admin listed the server says how to add one.
    pub fn admins(dir: &Path) -> NameList {
        let path = dir.join("admins.txt");
        if !path.exists() {
            let _ = std::fs::create_dir_all(dir);
            let _ = std::fs::write(&path, format!("{ADMINS_HEADER}\n{ADMINS_HOW}\n"));
        }
        let mut l = NameList::open(path, ADMINS_HEADER);
        if l.names().is_empty() {
            println!("  admins: none. To make an account an admin, add its name on a line of {} (no restart needed)", l.path.display());
        }
        l
    }

    /// The admin list, read only (the sign-in thread, for maintenance mode): a missing file
    /// is nobody, and is not written.
    pub fn admins_read(dir: &Path) -> NameList {
        NameList::open(dir.join("admins.txt"), ADMINS_HEADER)
    }

    pub fn bans(dir: &Path) -> NameList {
        NameList::open(dir.join("bans.txt"), BANS_HEADER)
    }

    fn refresh(&mut self) {
        if self.fed.is_some() {
            return;
        }
        let stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if stamp.is_some() && stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.names = parse_names(&std::fs::read_to_string(&self.path).unwrap_or_default());
    }

    pub fn has(&mut self, account: &str) -> bool {
        self.refresh();
        self.names.contains(&account.to_ascii_lowercase())
    }

    pub fn names(&mut self) -> Vec<String> {
        self.refresh();
        self.names.iter().cloned().collect()
    }

    /// Add or remove a name and write the file. True if the list changed.
    pub fn set(&mut self, account: &str, present: bool) -> bool {
        self.refresh();
        let name = account.to_ascii_lowercase();
        let changed = if present { self.names.insert(name) } else { self.names.remove(&name) };
        if changed {
            let mut text = format!("{}\n", self.header);
            for n in &self.names {
                text += n;
                text.push('\n');
            }
            if let Some(f) = self.fed.as_mut() {
                f.writes.push(crate::sidedisk::Job::Write { path: self.path.clone(), body: text });
            } else {
                let tmp = self.path.with_extension("tmp");
                if std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.path)).is_ok() {
                    self.stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
                }
            }
        }
        changed
    }
}

fn parse_names(text: &str) -> BTreeSet<String> {
    text.lines().map(|l| l.split('#').next().unwrap_or("").trim().to_ascii_lowercase()).filter(|l| !l.is_empty()).collect()
}

/// Muted accounts (`mutes.tsv` beside `users.tsv`, shared by every world on the machine):
/// `account, until (unix seconds, 0 = until lifted), by, reason` a line. A muted account can
/// still play, trade and use its lists, but says nothing in world chat, whispers or clan chat.
/// Read again when the file changes; ended mutes drop out on the next write.
pub struct MuteList {
    path: PathBuf,
    /// The comment line the file starts with when written.
    header: &'static str,
    /// Account (lowercase) to (until, by, reason).
    mutes: std::collections::BTreeMap<String, (u64, String, String)>,
    stamp: Option<SystemTime>,
    fed: Option<Fed>,
}

/// Maintenance mode (OPS-11): while this file is in the accounts folder (beside `users.tsv`),
/// every world on the machine refuses sign-ins and new accounts of everyone but admins
/// (`ACC_BUSY`, "The server is busy. Try again in a moment."). Players already in play stay.
pub const MAINTENANCE_FILE: &str = "maintenance";

pub fn unix_now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl MuteList {
    pub fn open(dir: &Path) -> MuteList {
        MuteList::open_at(dir.join("mutes.tsv"), MUTES_HEADER)
    }

    /// The same layout in another file (`bans.tsv`, OPS-10).
    fn open_at(path: PathBuf, header: &'static str) -> MuteList {
        let mut l = MuteList { path, header, mutes: Default::default(), stamp: None, fed: None };
        l.refresh();
        l
    }

    /// The account's entry has an end, and it has passed.
    fn ended(&mut self, account: &str, now: u64) -> bool {
        self.refresh();
        self.mutes.get(&account.to_ascii_lowercase()).is_some_and(|m| m.0 != 0 && m.0 <= now)
    }

    /// The account's entry: (until, by, reason).
    fn entry(&mut self, account: &str) -> Option<(u64, String, String)> {
        self.refresh();
        self.mutes.get(&account.to_ascii_lowercase()).cloned()
    }

    /// For the game thread, as `NameList::fed`.
    pub fn fed(mut self) -> MuteList {
        self.fed = Some(Fed { seen: std::fs::read_to_string(&self.path).ok(), writes: Vec::new() });
        self
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn feed(&mut self, text: Option<String>) {
        if let Some(text) = self.fed.as_mut().and_then(|f| f.news(text)) {
            self.parse(&text);
        }
    }

    pub fn take_writes(&mut self) -> Vec<crate::sidedisk::Job> {
        self.fed.as_mut().map(|f| std::mem::take(&mut f.writes)).unwrap_or_default()
    }

    fn refresh(&mut self) {
        if self.fed.is_some() {
            return;
        }
        let stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        if stamp.is_some() && stamp == self.stamp {
            return;
        }
        self.stamp = stamp;
        self.parse(&std::fs::read_to_string(&self.path).unwrap_or_default());
    }

    fn parse(&mut self, text: &str) {
        self.mutes = text
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| {
                let f: Vec<&str> = l.splitn(4, '\t').collect();
                let account = f.first()?.trim().to_ascii_lowercase();
                (!account.is_empty()).then(|| (account, (f.get(1).and_then(|u| u.trim().parse().ok()).unwrap_or(0), f.get(2).unwrap_or(&"").to_string(), f.get(3).unwrap_or(&"").to_string())))
            })
            .collect();
    }

    /// Seconds left on the account's mute: None if it is not muted, `MUTE_FOREVER` if the
    /// mute lasts until lifted.
    pub fn left(&mut self, account: &str) -> Option<u32> {
        self.refresh();
        let &(until, ..) = self.mutes.get(&account.to_ascii_lowercase())?;
        if until == 0 {
            return Some(lw_protocol::admin::MUTE_FOREVER);
        }
        let now = unix_now();
        (until > now).then(|| (until - now).min(lw_protocol::admin::MUTE_FOREVER as u64 - 1) as u32)
    }

    /// Every account muted now, with the seconds left on each.
    pub fn list(&mut self) -> Vec<(String, u32)> {
        self.refresh();
        let names: Vec<String> = self.mutes.keys().cloned().collect();
        names.into_iter().filter_map(|n| Some((n.clone(), self.left(&n)?))).collect()
    }

    /// Mute for `minutes` (0: until lifted), or lift the mute (`minutes` None). True if the
    /// list changed.
    pub fn set(&mut self, account: &str, minutes: Option<u32>, by: &str, reason: &str) -> bool {
        self.refresh();
        let now = unix_now();
        self.mutes.retain(|_, m| m.0 == 0 || m.0 > now);
        let name = account.to_ascii_lowercase();
        let changed = match minutes {
            Some(m) => {
                let until = if m == 0 { 0 } else { now + m as u64 * 60 };
                self.mutes.insert(name, (until, by.to_string(), reason.replace(['\t', '\n'], " "))).is_none_or(|old| old.0 != until)
            }
            None => self.mutes.remove(&name).is_some(),
        };
        let mut text = format!("{}\n", self.header);
        for (n, (until, by, why)) in &self.mutes {
            text += &format!("{n}\t{until}\t{by}\t{why}\n");
        }
        if let Some(f) = self.fed.as_mut() {
            f.writes.push(crate::sidedisk::Job::Write { path: self.path.clone(), body: text });
        } else {
            let tmp = self.path.with_extension("tmp");
            if std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &self.path)).is_ok() {
                self.stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
            }
        }
        changed
    }
}

/// An account's ban, in words, for the offline tools (`opstools::inspect`).
pub fn ban_words(dir: &Path, account: &str, now: u64) -> String {
    BanList::open(dir).words(account, now)
}

const MUTES_HEADER: &str = "# Muted accounts: account, until (unix seconds, 0 = until lifted), by, reason. Managed from the admin panel.";
const BAN_DETAILS_HEADER: &str = "# Bans' details (OPS-10): account, until (unix seconds, 0 = until lifted), by, reason. Who is banned is bans.txt; an ended ban is lifted at the next change.";

/// Bans (OPS-10): `bans.txt` names the banned accounts, as before (so a build from before reads
/// every ban, temporary ones as lasting); `bans.tsv` beside it holds each one's end (0: until
/// lifted), who banned and why. A ban whose end has passed no longer counts, at sign-in or in
/// the panel, and is taken out of both files at the next ban or unban.
pub struct BanList {
    names: NameList,
    details: MuteList,
}

impl BanList {
    pub fn open(dir: &Path) -> BanList {
        BanList { names: NameList::bans(dir), details: MuteList::open_at(dir.join("bans.tsv"), BAN_DETAILS_HEADER) }
    }

    /// For the game thread, as `NameList::fed`.
    pub fn fed(self) -> BanList {
        BanList { names: self.names.fed(), details: self.details.fed() }
    }

    /// `bans.txt`, then `bans.tsv`: the files the claims thread reads for `feed`.
    pub fn paths(&self) -> [PathBuf; 2] {
        [self.names.path().to_path_buf(), self.details.path().to_path_buf()]
    }

    pub fn feed(&mut self, names: Option<String>, details: Option<String>) {
        self.names.feed(names);
        self.details.feed(details);
    }

    pub fn take_writes(&mut self) -> Vec<crate::sidedisk::Job> {
        let mut w = self.details.take_writes();
        w.extend(self.names.take_writes());
        w
    }

    /// Banned now: listed, and its end (if any) still ahead.
    pub fn has(&mut self, account: &str) -> bool {
        self.names.has(account) && !self.details.ended(account, unix_now())
    }

    /// Every account banned now.
    pub fn names(&mut self) -> Vec<String> {
        let now = unix_now();
        let all = self.names.names();
        all.into_iter().filter(|n| !self.details.ended(n, now)).collect()
    }

    /// Ended bans out of both files, before a write.
    fn prune(&mut self) {
        let now = unix_now();
        for n in self.names.names() {
            if self.details.ended(&n, now) {
                self.names.set(&n, false);
                self.details.set(&n, None, "", "");
            }
        }
    }

    /// Ban for `minutes` (0: until lifted), by `by`, for `reason`. True if it was news (not
    /// banned before, or banned for another length).
    pub fn ban(&mut self, account: &str, minutes: u32, by: &str, reason: &str) -> bool {
        self.prune();
        let was = self.has(account);
        let changed = self.details.set(account, Some(minutes), by, reason);
        self.names.set(account, true) || changed || !was
    }

    /// Lift a ban. True if there was one.
    pub fn unban(&mut self, account: &str) -> bool {
        self.prune();
        let had = self.names.set(account, false);
        self.details.set(account, None, "", "");
        had
    }

    /// The ban in words: none, or until when (or until lifted), by whom, why.
    pub fn words(&mut self, account: &str, now: u64) -> String {
        if !self.names.has(account) {
            return "none".into();
        }
        let Some((until, by, why)) = self.details.entry(account) else { return "banned (until lifted; no details: banned before OPS-10)".into() };
        let why = if why.is_empty() { String::new() } else { format!(", reason: {why}") };
        let by = if by.is_empty() { String::new() } else { format!(" by {by}") };
        match until {
            0 => format!("banned until lifted{by}{why}"),
            u if u <= now => format!("ended {} UTC (lifted at the next ban change){by}{why}", crate::reports::stamp_at(u as i64)),
            u => format!("banned until {} UTC ({} left){by}{why}", crate::reports::stamp_at(u as i64), mute_words((u - now).min(MUTE_FOREVER_SECS) as u32).trim_start_matches("for ").replace(" more", "")),
        }
    }
}

const MUTE_FOREVER_SECS: u64 = lw_protocol::admin::MUTE_FOREVER as u64 - 1;

/// An admin's text for a ban or mute by name (OPS-10): `account [length] [reason...]`, where
/// a length is minutes, hours or days (`30m`, `12h`, `7d`) or `perm`. Account names have no
/// spaces, so an old client's plain name reads as before. (account, minutes if given, reason).
pub fn parse_sanction(text: &str, with_account: bool) -> (String, Option<u32>, String) {
    let mut words = text.split_whitespace().peekable();
    let account = if with_account { words.next().unwrap_or("").to_ascii_lowercase() } else { String::new() };
    let minutes = words.peek().and_then(|w| length_minutes(w));
    if minutes.is_some() {
        words.next();
    }
    let reason: String = words.collect::<Vec<_>>().join(" ").chars().take(120).collect();
    (account, minutes, reason)
}

/// `30m`, `12h`, `7d` in minutes (at most a year); `perm` is 0 (until lifted).
fn length_minutes(w: &str) -> Option<u32> {
    let w = w.to_ascii_lowercase();
    if w == "perm" || w == "permanent" {
        return Some(0);
    }
    let unit = match w.chars().last()? {
        'm' => 1u64,
        'h' => 60,
        'd' => 1440,
        _ => return None,
    };
    let n: u64 = w[..w.len() - 1].parse().ok().filter(|&n| n > 0)?;
    Some((n * unit).min(60 * 24 * 365) as u32)
}

/// How long a mute has left, in words.
pub fn mute_words(left: u32) -> String {
    match left {
        lw_protocol::admin::MUTE_FOREVER => "until an admin lifts it".into(),
        s if s >= 86_400 => format!("for {} more day{}", s.div_ceil(86_400), if s.div_ceil(86_400) == 1 { "" } else { "s" }),
        s if s >= 3_600 => format!("for {} more hour{}", s.div_ceil(3_600), if s.div_ceil(3_600) == 1 { "" } else { "s" }),
        s => format!("for {} more minute{}", s.div_ceil(60).max(1), if s.div_ceil(60) <= 1 { "" } else { "s" }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_default_persist_and_ignore_case() {
        let dir = std::env::temp_dir().join(format!("lotl-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        // OPS-01: a fresh folder has no admin at all. Before, `admins.txt` was written naming
        // the owner's account, so whoever registered that name first on a fresh server was an
        // admin.
        let mut admins = NameList::admins(&dir);
        assert!(admins.names().is_empty(), "nobody is an admin by default");
        let text = std::fs::read_to_string(dir.join("admins.txt")).unwrap_or_default();
        assert!(text.lines().all(|l| l.trim().is_empty() || l.starts_with('#')), "the file names nobody: {text:?}");
        // An existing list is left exactly as it is.
        let kept = dir.join("kept");
        std::fs::create_dir_all(&kept).unwrap();
        std::fs::write(kept.join("admins.txt"), "someone\n").unwrap();
        assert!(NameList::admins(&kept).has("Someone"));
        assert_eq!(std::fs::read_to_string(kept.join("admins.txt")).unwrap(), "someone\n");
        let mut mutes = MuteList::open(&dir);
        assert_eq!(mutes.left("bob"), None);
        assert!(mutes.set("Bob", Some(60), "staff", "spam"));
        assert!(mutes.left("BOB").is_some_and(|s| s > 3500 && s <= 3600));
        assert!(mutes.set("loud", Some(0), "staff", ""));
        assert_eq!(MuteList::open(&dir).left("loud"), Some(lw_protocol::admin::MUTE_FOREVER));
        assert_eq!(mutes.list().len(), 2);
        assert!(mutes.set("bob", None, "staff", ""));
        assert_eq!(mutes.left("bob"), None);
        assert_eq!(mute_words(3600), "for 1 more hour");
        let mut bans = NameList::bans(&dir);
        assert!(!bans.has("bob"));
        let _ = std::fs::remove_file(dir.join("bans.tsv"));
        assert!(bans.set("Bob", true) && !bans.set("bob", true));
        // Another reader (the sign-in thread) sees the change.
        assert!(NameList::bans(&dir).has("BOB"));
        assert!(bans.set("bob", false));
        assert!(!NameList::bans(&dir).has("bob"));
        // Admins given and taken from the panel are saved under the admins heading.
        assert!(admins.set("Helper", true));
        assert!(NameList::admins(&dir).has("helper"));
        assert!(std::fs::read_to_string(dir.join("admins.txt")).unwrap().starts_with("# Accounts that may open"));
        assert!(admins.set("helper", false) && !NameList::admins(&dir).has("helper"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// OPS-10: a ban carries its length, who and why; a temporary one ends by itself (at
    /// sign-in and in the panel), and ended ones leave both files at the next change. An old
    /// plain-name ban still holds. The text an admin types reads as `account [length] reason`.
    #[test]
    fn bans_carry_a_reason_and_temporary_ones_end() {
        let dir = std::env::temp_dir().join(format!("lotl-bans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        // A ban from before: a name in bans.txt and nothing else.
        std::fs::write(dir.join("bans.txt"), "# Banned accounts\nold\n").unwrap();
        let mut b = BanList::open(&dir);
        assert!(b.has("OLD"));
        assert!(b.words("old", unix_now()).starts_with("banned (until lifted"));
        assert!(b.ban("cheat", 0, "staff", "speed hack"));
        assert!(b.ban("spam", 60, "staff", "ads"));
        let mut again = BanList::open(&dir);
        assert!(again.has("cheat") && again.has("spam") && again.has("old"));
        assert!(again.words("cheat", unix_now()).contains("until lifted by staff, reason: speed hack"));
        assert!(again.words("spam", unix_now()).contains("1 hour left"), "{}", again.words("spam", unix_now()));
        // An hour later (its end written as past): not banned, at sign-in or in the panel.
        let text: String = std::fs::read_to_string(dir.join("bans.tsv")).unwrap().lines().map(|l| if l.starts_with("spam\t") { "spam\t5\tstaff\tads\n".to_string() } else { format!("{l}\n") }).collect();
        std::fs::write(dir.join("bans.tsv"), text).unwrap();
        let mut later = BanList::open(&dir);
        assert!(!later.has("spam"), "the ban ended");
        assert!(!later.names().contains(&"spam".to_string()));
        assert!(NameList::bans(&dir).has("spam"), "still listed until the next change");
        // The next change takes it out of both files; the rest stand.
        assert!(later.unban("old"));
        assert!(!NameList::bans(&dir).has("spam") && !std::fs::read_to_string(dir.join("bans.tsv")).unwrap().contains("spam"));
        assert!(BanList::open(&dir).has("cheat") && !BanList::open(&dir).has("old"));
        // What an admin types.
        assert_eq!(parse_sanction("Bob 7d botting in the realm", true), ("bob".into(), Some(7 * 1440), "botting in the realm".into()));
        assert_eq!(parse_sanction("bob", true), ("bob".into(), None, String::new()));
        assert_eq!(parse_sanction("bob perm", true), ("bob".into(), Some(0), String::new()));
        assert_eq!(parse_sanction("12h spam", false), (String::new(), Some(720), "spam".into()));
        assert_eq!(parse_sanction("hmm spam", false), (String::new(), None, "hmm spam".into()));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
