//! Friends and whispers, across every world on this machine.
//!
//! The worlds on one machine share the accounts folder (where `users.tsv` lives), and talk
//! through it with plain files, so no world has to know where the others listen:
//!
//! * `friends/<account>.txt`: an account's friends, one name a line. An account plays on one
//!   world at a time, so only that world writes its file.
//! * `presence/<world>.tsv`: who is online on each world, rewritten every few seconds. A
//!   file not touched for a while is a world that has stopped.
//! * `mail/<world>/<n>.msg`: whispers for players on that world, one file each, written
//!   whole and then renamed into place so the reader never sees half of one.
//!
//! The game thread never touches these files itself in the regular refreshes: the reading and
//! writing is done by a thread of its own (`sidedisk.rs`), and what it read is picked up on a
//! later refresh. Admin renames and the account-name check of `/add` and `/ignore` still read
//! on the spot (rare, and only on a request).

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::sidedisk::{Job, News, SideDisk};
use std::time::{Duration, SystemTime};

use lw_protocol::chat::{encode_friends, encode_ignores, encode_line, Friend, IGNORE_MAX, FRIEND_AWAY, FRIEND_HERE, FRIEND_OFF, FRIENDS_MAX, KIND_FROM, KIND_NOTICE, KIND_TO, NOBODY};

/// A presence file older than this is a world that is gone.
const STALE: Duration = Duration::from_secs(12);

/// Someone online on this world: their account (lowercase), name and character.
pub struct Online {
    pub account: String,
    pub name: String,
    pub ch: u32,
    pub class: u8,
}

pub struct Social {
    dir: PathBuf,
    world: String,
    slug: String,
    /// Friends of the accounts that have played here since the start, by account.
    lists: HashMap<String, Vec<String>>,
    /// The friends list last sent to each character, so only changes go out.
    sent: HashMap<u32, Vec<u8>>,
    /// Who is online on the other worlds: account to (name, world).
    away: HashMap<String, (String, String)>,
    /// Ignore lists, by account (`ignore/<account>.txt`), and the one last sent to each
    /// character.
    ignores: HashMap<String, Vec<String>>,
    sent_ignores: HashMap<u32, Vec<u8>>,
    mail_n: u64,
    disk: SideDisk,
    /// Whispers from other worlds read by the disk thread, not yet handed out.
    mail_in: Vec<String>,
    /// A presence round or a mail read is out with the disk thread.
    waiting_presence: bool,
    waiting_mail: bool,
    /// Lists asked of the disk thread: (LIST_FRIENDS or LIST_IGNORE, account).
    loading: HashSet<(u8, String)>,
}

const LIST_FRIENDS: u8 = 0;
const LIST_IGNORE: u8 = 1;


/// What the game thread should send: (to this character or everyone, message).
pub type Out = Vec<(u32, Vec<u8>)>;

impl Social {
    /// Put a fallen character in its account's Graveyard, on the disk thread.
    pub fn bury(&self, accounts_dir: &std::path::Path, account: &str, entry: lw_protocol::auth::FallenEntry) {
        self.disk.send(Job::Bury { dir: accounts_dir.to_path_buf(), account: account.to_string(), entry });
    }

    pub fn new(dir: PathBuf, world: &str) -> Social {
        let slug = crate::worlds::slug(world);
        for sub in ["friends", "presence", "ignore"] {
            let _ = std::fs::create_dir_all(dir.join(sub));
        }
        let _ = std::fs::create_dir_all(dir.join("mail").join(&slug));
        Social {
            dir,
            world: world.to_string(),
            slug,
            lists: HashMap::new(),
            sent: HashMap::new(),
            away: HashMap::new(),
            ignores: HashMap::new(),
            sent_ignores: HashMap::new(),
            mail_n: 0,
            disk: SideDisk::start("friends"),
            mail_in: Vec::new(),
            waiting_presence: false,
            waiting_mail: false,
            loading: HashSet::new(),
        }
    }

    fn list_path(&self, account: &str) -> PathBuf {
        self.dir.join("friends").join(format!("{}.txt", crate::worlds::slug(account)))
    }

    fn list(&mut self, account: &str) -> &mut Vec<String> {
        if !self.lists.contains_key(account) {
            let names = std::fs::read_to_string(self.list_path(account)).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).take(FRIENDS_MAX).collect();
            self.lists.insert(account.to_string(), names);
        }
        self.lists.get_mut(account).unwrap()
    }

    fn save(&mut self, account: &str) {
        let body: String = self.list(account).iter().map(|n| format!("{n}\n")).collect();
        self.disk.send(Job::Write { path: self.list_path(account), body });
    }

    fn ignore_path(&self, account: &str) -> PathBuf {
        self.dir.join("ignore").join(format!("{}.txt", crate::worlds::slug(account)))
    }

    /// Take in what the disk thread has read: other worlds' presence, mail, lists.
    fn pump(&mut self) {
        for n in self.disk.news() {
            match n {
                News::Presence(files) => {
                    self.waiting_presence = false;
                    self.away.clear();
                    for (slug, body) in files {
                        // The world's own name is on its first line.
                        let mut lines = body.lines();
                        let world = lines.next().and_then(|l| l.strip_prefix("#world\t")).unwrap_or(&slug).to_string();
                        for l in lines {
                            if let Some((account, name)) = l.split_once('\t') {
                                self.away.insert(account.to_string(), (name.to_string(), world.clone()));
                            }
                        }
                    }
                }
                News::Mail(bodies) => {
                    self.waiting_mail = false;
                    self.mail_in.extend(bodies);
                }
                News::Loaded(kind, account, body) => {
                    self.loading.remove(&(kind, account.clone()));
                    let max = if kind == LIST_FRIENDS { FRIENDS_MAX } else { IGNORE_MAX };
                    let names: Vec<String> = body.lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).take(max).collect();
                    // A list already read on the spot (a request came first) is newer.
                    let map = if kind == LIST_FRIENDS { &mut self.lists } else { &mut self.ignores };
                    map.entry(account).or_insert(names);
                }
                News::Scan { .. } => {}
            }
        }
    }

    /// Ask the disk thread for the lists of anyone online not read yet. True if all are in.
    fn preload(&mut self, online: &[Online]) -> bool {
        let mut all = true;
        for o in online {
            for kind in [LIST_FRIENDS, LIST_IGNORE] {
                let have = if kind == LIST_FRIENDS { self.lists.contains_key(&o.account) } else { self.ignores.contains_key(&o.account) };
                if have {
                    continue;
                }
                all = false;
                if self.loading.insert((kind, o.account.clone())) {
                    let path = if kind == LIST_FRIENDS { self.list_path(&o.account) } else { self.ignore_path(&o.account) };
                    self.disk.send(Job::Load { path, kind, key: o.account.clone() });
                }
            }
        }
        all
    }

    /// Tests: wait for the disk thread, then take in what it read.
    #[cfg(test)]
    pub fn settle(&mut self) {
        self.disk.settle();
        self.pump();
    }

    /// A character was renamed by an admin: put the new name in every friends and ignore list
    /// on disk, and send the lists again.
    pub fn rename(&mut self, old: &str, new: &str) {
        for sub in ["friends", "ignore"] {
            let Ok(dir) = std::fs::read_dir(self.dir.join(sub)) else { continue };
            for e in dir.flatten() {
                let path = e.path();
                let Ok(text) = std::fs::read_to_string(&path) else { continue };
                if !text.lines().any(|l| l.trim().eq_ignore_ascii_case(old)) {
                    continue;
                }
                let body: String = text.lines().map(|l| if l.trim().eq_ignore_ascii_case(old) { format!("{new}\n") } else { format!("{l}\n") }).collect();
                let _ = std::fs::write(&path, body);
            }
        }
        self.lists.clear();
        self.ignores.clear();
        self.sent.clear();
        self.sent_ignores.clear();
    }

    /// The name an account was made with, from the accounts file, if there is one.
    pub fn account_name(&self, name: &str) -> Option<String> {
        let users = std::fs::read_to_string(self.dir.join("users.tsv")).ok()?;
        users.lines().filter_map(|l| l.split('\t').find_map(|f| f.strip_prefix("user="))).find(|u| u.eq_ignore_ascii_case(name)).map(String::from)
    }

    /// `account`'s friends list, lowercased.
    pub fn friends_lower(&mut self, account: &str) -> Vec<String> {
        self.list(account).iter().map(|n| n.to_ascii_lowercase()).collect()
    }

    /// Is `name` on `account`'s friends list?
    pub fn is_friend(&mut self, account: &str, name: &str) -> bool {
        self.list(account).iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    /// The world another server says this player is on, if any.
    pub fn world_of(&self, name: &str) -> Option<String> {
        self.away.get(&name.to_ascii_lowercase()).map(|(_, w)| w.clone())
    }

    /// A character came online: send its friends and ignore lists.
    pub fn joined(&mut self, ch: u32) {
        self.sent.remove(&ch);
        self.sent_ignores.remove(&ch);
    }

    fn ignore_list(&mut self, account: &str) -> &mut Vec<String> {
        if !self.ignores.contains_key(account) {
            let path = self.ignore_path(account);
            let names = std::fs::read_to_string(path).unwrap_or_default().lines().map(str::trim).filter(|l| !l.is_empty()).map(String::from).take(IGNORE_MAX).collect();
            self.ignores.insert(account.to_string(), names);
        }
        self.ignores.get_mut(account).unwrap()
    }

    /// Does `account` ignore the player called `name`?
    pub fn ignores(&mut self, account: &str, name: &str) -> bool {
        self.ignore_list(account).iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    /// `/ignore name` or `/unignore name` from `who`.
    pub fn ignore(&mut self, who: &Online, name: &str, add: bool) -> Out {
        let notice = |text: String| vec![(who.ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &text))];
        let at = self.ignore_list(&who.account).iter().position(|n| n.eq_ignore_ascii_case(name));
        let msg = match (add, at) {
            (false, None) => return notice(format!("You are not ignoring {name}.")),
            (false, Some(at)) => format!("{} is no longer ignored.", self.ignore_list(&who.account).remove(at)),
            (true, Some(_)) => return notice(format!("You already ignore {name}.")),
            (true, None) if name.eq_ignore_ascii_case(&who.name) || name.eq_ignore_ascii_case(&who.account) => return notice("You can't ignore yourself.".into()),
            (true, None) if self.ignore_list(&who.account).len() >= IGNORE_MAX => return notice(format!("Your ignore list is full ({IGNORE_MAX}).")),
            (true, None) => {
                let Some(real) = self.account_name(name) else { return notice(format!("There is no player called {name}.")) };
                self.ignore_list(&who.account).push(real.clone());
                format!("You will no longer see chat or whispers from {real}.")
            }
        };
        let body: String = self.ignore_list(&who.account).iter().map(|n| format!("{n}\n")).collect();
        self.disk.send(Job::Write { path: self.ignore_path(&who.account), body });
        let list = self.ignore_list(&who.account).clone();
        let bytes = encode_ignores(&list);
        self.sent_ignores.insert(who.ch, bytes.clone());
        let mut out = notice(msg);
        out.push((who.ch, bytes));
        out
    }

    /// `/add name` or `/del name` from `who`.
    pub fn change(&mut self, who: &Online, name: &str, add: bool, online: &[Online]) -> Out {
        let notice = |text: String| vec![(who.ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &text))];
        let list = self.list(&who.account);
        let at = list.iter().position(|n| n.eq_ignore_ascii_case(name));
        if !add {
            let Some(at) = at else { return notice(format!("{name} is not on your friends list.")) };
            let gone = list.remove(at);
            self.save(&who.account);
            self.sent.remove(&who.ch);
            let mut out = notice(format!("{gone} removed from your friends."));
            out.extend(self.refresh(online));
            return out;
        }
        if at.is_some() {
            return notice(format!("{name} is already your friend."));
        }
        if list.len() >= FRIENDS_MAX {
            return notice(format!("Your friends list is full ({FRIENDS_MAX})."));
        }
        if name.eq_ignore_ascii_case(&who.name) || name.eq_ignore_ascii_case(&who.account) {
            return notice("You are always your own friend.".into());
        }
        let Some(real) = self.account_name(name) else { return notice(format!("There is no player called {name}.")) };
        self.list(&who.account).push(real.clone());
        self.save(&who.account);
        self.sent.remove(&who.ch);
        let mut out = notice(format!("{real} added to your friends."));
        out.extend(self.refresh(online));
        out
    }

    /// `/w name text` from `who`: to them here, by mail on another world, or a notice that
    /// they are not on.
    pub fn whisper(&mut self, who: &Online, name: &str, text: &str, online: &[Online]) -> Out {
        if let Some(to) = online.iter().find(|o| o.account.eq_ignore_ascii_case(name) || o.name.eq_ignore_ascii_case(name)) {
            // Ignored: the sender sees it sent, the other never gets it.
            if self.ignores(&to.account, &who.name) {
                return vec![(who.ch, encode_line(KIND_TO, to.class, to.ch as u16, &to.name, text))];
            }
            return vec![(to.ch, encode_line(KIND_FROM, who.class, who.ch as u16, &who.name, text)), (who.ch, encode_line(KIND_TO, to.class, to.ch as u16, &to.name, text))];
        }
        if let Some((to_name, world)) = self.away.get(&name.to_ascii_lowercase()).cloned() {
            self.mail_n += 1;
            let folder = self.dir.join("mail").join(crate::worlds::slug(&world));
            let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            let tmp = folder.join(format!("{}-{}-{}.tmp", self.slug, stamp, self.mail_n));
            let body = format!("{}\t{}\t{}\t{}\t{}", to_name.to_ascii_lowercase(), who.name, who.class, self.world, text.replace(['\t', '\n'], " "));
            let to = tmp.with_extension("msg");
            self.disk.send(Job::WriteAs { tmp, to, body });
            return vec![(who.ch, encode_line(KIND_TO, 0, NOBODY, &to_name, text))];
        }
        vec![(who.ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &format!("{name} is not online.")))]
    }

    /// Whispers from other worlds for players here.
    pub fn mail(&mut self, online: &[Online]) -> Out {
        self.pump();
        if !self.waiting_mail {
            self.waiting_mail = true;
            self.disk.send(Job::Mail { dir: self.dir.join("mail").join(&self.slug) });
        }
        self.preload(online);
        let mut out = Vec::new();
        let mut later = Vec::new();
        for body in std::mem::take(&mut self.mail_in) {
            let f: Vec<&str> = body.splitn(5, '\t').collect();
            let [to, from, class, _world, text] = f[..] else { continue };
            if let Some(o) = online.iter().find(|o| o.account == to) {
                // Their ignore list is still being read: hand this one out next time.
                if !self.ignores.contains_key(&o.account) {
                    later.push(body.clone());
                    continue;
                }
                if self.ignores(&o.account.clone(), from) {
                    continue;
                }
                out.push((o.ch, encode_line(KIND_FROM, class.parse().unwrap_or(0), NOBODY, from, text)));
            }
        }
        self.mail_in = later;
        out
    }

    /// Every few seconds: say who is on here, read who is on elsewhere, and send any friends
    /// list that has changed.
    pub fn refresh(&mut self, online: &[Online]) -> Out {
        // Ours: the world's name first, then account and name a line.
        // Who is on elsewhere comes from the last round; this one is handed over for later.
        self.pump();
        if !self.waiting_presence {
            self.waiting_presence = true;
            let body = format!("#world\t{}\n{}", self.world, online.iter().map(|o| format!("{}\t{}\n", o.account, o.name)).collect::<String>());
            self.disk.send(Job::Presence { dir: self.dir.join("presence"), me: self.slug.clone(), body, stale: STALE });
        }
        self.preload(online);

        let mut out = Vec::new();
        let here: HashMap<&str, &Online> = online.iter().map(|o| (o.account.as_str(), o)).collect();
        for o in online {
            // Lists still being read go out on a later refresh.
            let Some(names) = self.lists.get(&o.account).cloned() else { continue };
            let list: Vec<Friend> = names
                .into_iter()
                .map(|name| {
                    let key = name.to_ascii_lowercase();
                    if here.contains_key(key.as_str()) {
                        Friend { name, state: FRIEND_HERE, world: self.world.clone() }
                    } else if let Some((_, world)) = self.away.get(&key) {
                        Friend { name, state: FRIEND_AWAY, world: world.clone() }
                    } else {
                        Friend { name, state: FRIEND_OFF, world: String::new() }
                    }
                })
                .collect();
            let bytes = encode_friends(&list);
            if self.sent.get(&o.ch) != Some(&bytes) {
                self.sent.insert(o.ch, bytes.clone());
                out.push((o.ch, bytes));
            }
        }
        self.sent.retain(|ch, _| online.iter().any(|o| o.ch == *ch));
        for o in online {
            if !self.sent_ignores.contains_key(&o.ch) {
                let Some(list) = self.ignores.get(&o.account).cloned() else { continue };
                let bytes = encode_ignores(&list);
                self.sent_ignores.insert(o.ch, bytes.clone());
                out.push((o.ch, bytes));
            }
        }
        self.sent_ignores.retain(|ch, _| online.iter().any(|o| o.ch == *ch));
        out
    }
}

/// A resident's name, made from its seed: two or three syllables, capitalised.
pub fn resident_name(seed: u64) -> String {
    const A: [&str; 24] = ["Ka", "Bor", "Thel", "Mi", "Ra", "Vos", "Lin", "Dar", "Ae", "Gro", "Sel", "Tor", "Ny", "Fen", "Ul", "Jas", "Rho", "Ze", "Cal", "Ivo", "Bra", "Hed", "Quin", "Ost"];
    const B: [&str; 16] = ["ra", "dan", "len", "ko", "mir", "eth", "us", "ia", "rok", "wyn", "do", "sa", "ter", "vin", "ga", "nor"];
    const C: [&str; 8] = ["", "", "", "x", "n", "s", "th", "k"];
    let mut x = seed ^ 0x9E37_79B9_7F4A_7C15;
    let mut next = |n: usize| {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        (x % n as u64) as usize
    };
    let mut name = format!("{}{}{}", A[next(A.len())], B[next(B.len())], C[next(C.len())]);
    if next(4) == 0 {
        name.push_str(B[next(B.len())]);
    }
    name
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_protocol::chat::decode_line;
    use std::time::Instant;

    fn on(name: &str, ch: u32) -> Online {
        Online { account: name.to_ascii_lowercase(), name: name.into(), ch, class: 0 }
    }

    /// Two worlds on one folder: presence, friends and whispers go through the disk thread,
    /// and arrive a refresh later.
    #[test]
    fn friends_and_whispers_between_worlds() {
        let dir = std::env::temp_dir().join(format!("lotl-social-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("users.tsv"), "user=Austin\tpass=x\nuser=Bob\tpass=x\n").unwrap();
        let (mut w1, mut w2) = (Social::new(dir.clone(), "World 1"), Social::new(dir.clone(), "World 2"));
        let (a, b) = (vec![on("Austin", 1)], vec![on("Bob", 7)]);
        // First refresh hands the presence over; the lists are read meanwhile.
        w1.refresh(&a);
        w2.refresh(&b);
        w1.settle();
        w2.settle();
        w1.refresh(&a);
        w2.refresh(&b);
        w1.settle();
        assert_eq!(w1.world_of("bob").as_deref(), Some("World 2"));
        let out = w1.change(&a[0], "bob", true, &a);
        assert!(out.iter().filter_map(|(_, m)| decode_line(m)).any(|l| l.text.contains("Bob added")));
        w1.settle();
        assert_eq!(std::fs::read_to_string(dir.join("friends/austin.txt")).unwrap(), "Bob\n");
        // A whisper to Bob on World 2 is mail, read there on its next mail round.
        w1.whisper(&a[0], "Bob", "hi", &a);
        w1.settle();
        w2.mail(&b);
        w2.settle();
        let got = w2.mail(&b);
        assert_eq!(got.iter().filter_map(|(to, m)| (*to == 7).then(|| decode_line(m)).flatten()).map(|l| l.text).collect::<Vec<_>>(), vec!["hi".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The disk stopping for two seconds (as the test server's did for 0.65 and 1.1 s) does
    /// not stop the refreshes: they hand work over and return.
    #[test]
    fn a_stuck_disk_does_not_hold_the_game() {
        let dir = std::env::temp_dir().join(format!("lotl-social-stall-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut s = Social::new(dir.clone(), "World 1");
        let online: Vec<Online> = (0..50).map(|i| on(&format!("P{i}"), i)).collect();
        s.refresh(&online);
        s.settle();
        s.disk.send(Job::Stall(Duration::from_secs(2)));
        let t = Instant::now();
        for _ in 0..20 {
            s.mail(&online);
            s.refresh(&online);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(ms < 200.0, "20 refreshes took {ms:.0} ms with the disk stuck");
        s.settle();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
