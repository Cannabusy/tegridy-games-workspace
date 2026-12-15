//! Clans: groups of players, across every world on this machine (there are no parties; the
//! friends list covers the rest).
//!
//! Like friends, clans live in plain files in the accounts folder, so every world sees the
//! same clans without knowing where the others listen:
//!
//! * `clans/<slug>.tsv`: one clan: `name`, then a `member, name, rank` line per member and an
//!   `invite, name, expires (unix seconds)` line per open invite. Written whole and renamed
//!   into place; re-read when its time stamp changes.
//! * `clanmail/<world>/<n>.msg`: a clan line for that world's members (`slug, kind, class,
//!   from, text`), so clan chat reaches members playing on another world.
//!
//! Everyone sees the clan's members and where they are in Social > Clan (`S_CLAN`). Members
//! are drawn solid (no fade), glow light blue, show as light blue dots on the minimap and can
//! be teleported to, like friends.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::SystemTime;

use crate::sidedisk::{Job, News, SideDisk};
use crate::social::{Online, Out, Social};
use lw_protocol::chat::{clan_name_ok, encode_line, ClanView, Friend, CLAN_MAX, CLAN_NAME_MAX, CLAN_NAME_MIN, FRIEND_AWAY, FRIEND_HERE, FRIEND_OFF, KIND_CLAN, KIND_NOTICE, NOBODY, RANK_LEADER, RANK_MEMBER, RANK_NAMES, RANK_OFFICER};

/// An invite stands this long.
const INVITE_SECS: u64 = 3 * 24 * 3600;
/// The most open invites one clan has at once.
const INVITES_MAX: usize = 30;

pub const HELP: &str = "Clan: /c message, /clan create name, /clan invite player, /clan join clan, /clan decline clan, /clan leave, /clan kick player, /clan promote player, /clan demote player, /clan leader player, /clan disband.";

#[derive(Clone, Debug, Default, PartialEq)]
struct Clan {
    name: String,
    /// Each member's name (their account's username) and rank, oldest first.
    members: Vec<(String, u8)>,
    /// Invited players and when the invite ends.
    invites: Vec<(String, u64)>,
}

impl Clan {
    fn parse(body: &str) -> Option<Clan> {
        let mut c = Clan::default();
        for l in body.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            match f[..] {
                ["name", name] => c.name = name.to_string(),
                ["member", name, rank] => c.members.push((name.to_string(), rank.parse().unwrap_or(RANK_MEMBER).min(RANK_LEADER))),
                ["invite", name, until] => c.invites.push((name.to_string(), until.parse().unwrap_or(0))),
                _ => {}
            }
        }
        (!c.name.is_empty() && !c.members.is_empty()).then_some(c)
    }

    fn body(&self) -> String {
        let mut s = format!("name\t{}\n", self.name);
        for (n, r) in &self.members {
            s += &format!("member\t{n}\t{r}\n");
        }
        for (n, until) in &self.invites {
            s += &format!("invite\t{n}\t{until}\n");
        }
        s
    }

    fn at(&self, name: &str) -> Option<usize> {
        self.members.iter().position(|(n, _)| n.eq_ignore_ascii_case(name))
    }

    fn rank(&self, name: &str) -> Option<u8> {
        self.at(name).map(|i| self.members[i].1)
    }

    fn invited(&self, name: &str, now: u64) -> bool {
        self.invites.iter().any(|(n, until)| n.eq_ignore_ascii_case(name) && *until > now)
    }
}

fn now() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

pub struct Clans {
    dir: PathBuf,
    mail: PathBuf,
    world: String,
    slug: String,
    /// Every clan, by slug, with the time stamp of the file it was read from.
    cache: HashMap<String, (Option<SystemTime>, Clan)>,
    /// The view last sent to each character, so only changes go out.
    sent: HashMap<u32, Vec<u8>>,
    mail_n: u64,
    /// The disk work (`sidedisk.rs`): the game thread reads the clans folder and the clan
    /// mail through it, a scan or a mail read at a time, and writes through it.
    disk: SideDisk,
    scans_sent: u64,
    waiting_scan: bool,
    waiting_mail: bool,
    mail_in: Vec<String>,
    /// Clans changed here, by the last scan asked for before the change: a scan that old
    /// may not have seen it, so its view of that clan is not taken.
    dirty: HashMap<String, u64>,
}

impl Clans {
    pub fn new(accounts: PathBuf, world: &str) -> Clans {
        let slug = crate::worlds::slug(world);
        let (dir, mail) = (accounts.join("clans"), accounts.join("clanmail"));
        let _ = std::fs::create_dir_all(&dir);
        let _ = std::fs::create_dir_all(mail.join(&slug));
        let mut c = Clans {
            dir,
            mail,
            world: world.to_string(),
            slug,
            cache: HashMap::new(),
            sent: HashMap::new(),
            mail_n: 0,
            disk: SideDisk::start("clans"),
            scans_sent: 0,
            waiting_scan: false,
            waiting_mail: false,
            mail_in: Vec::new(),
            dirty: HashMap::new(),
        };
        // At start, on the spot: nobody plays yet.
        c.read_all();
        c
    }

    /// Take in what the disk thread has read of the clans folder and clan mail, and ask for
    /// the next scan. Never waits: the clans are as of the last scan that came back.
    fn scan(&mut self) {
        for n in self.disk.news() {
            match n {
                News::Scan { seq, changed, seen } => {
                    self.waiting_scan = false;
                    let fresh = |dirty: &HashMap<String, u64>, slug: &str| dirty.get(slug).is_none_or(|&d| seq > d);
                    for (slug, body) in changed {
                        if !fresh(&self.dirty, &slug) {
                            continue;
                        }
                        match body.as_deref().and_then(Clan::parse) {
                            Some(clan) => {
                                self.cache.insert(slug, (None, clan));
                            }
                            None => {
                                self.cache.remove(&slug);
                            }
                        }
                    }
                    let dirty = &self.dirty;
                    self.cache.retain(|k, _| seen.contains(k) || !fresh(dirty, k));
                    self.dirty.retain(|_, d| seq <= *d);
                }
                News::Mail(bodies) => {
                    self.waiting_mail = false;
                    self.mail_in.extend(bodies);
                }
                _ => {}
            }
        }
        if !self.waiting_scan {
            self.waiting_scan = true;
            self.scans_sent += 1;
            self.disk.send(Job::Scan { dir: self.dir.clone(), seq: self.scans_sent });
        }
    }

    /// Tests: wait for the disk thread, then take in what it read.
    #[cfg(test)]
    pub fn settle(&mut self) {
        self.disk.settle();
        self.scan();
        self.disk.settle();
        self.scan();
    }

    /// Read the whole clans folder on the spot (at start only).
    fn read_all(&mut self) {
        let Ok(dir) = std::fs::read_dir(&self.dir) else { return };
        let mut seen = Vec::new();
        for e in dir.flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "tsv") {
                continue;
            }
            let Some(slug) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
            let stamp = e.metadata().and_then(|m| m.modified()).ok();
            seen.push(slug.clone());
            if self.cache.get(&slug).is_some_and(|(s, _)| *s == stamp && stamp.is_some()) {
                continue;
            }
            match std::fs::read_to_string(&path).ok().as_deref().and_then(Clan::parse) {
                Some(clan) => {
                    self.cache.insert(slug, (stamp, clan));
                }
                None => {
                    self.cache.remove(&slug);
                }
            }
        }
        self.cache.retain(|k, _| seen.contains(k));
    }

    fn save(&mut self, slug: &str, clan: Clan) {
        let path = self.dir.join(format!("{slug}.tsv"));
        self.disk.send(Job::Write { path, body: clan.body() });
        self.dirty.insert(slug.to_string(), self.scans_sent);
        self.cache.insert(slug.to_string(), (None, clan));
    }

    /// A character was renamed by an admin: its clan membership and invites follow it.
    pub fn rename(&mut self, old: &str, new: &str) {
        self.scan();
        let slugs: Vec<String> = self.cache.iter().filter(|(_, (_, c))| c.at(old).is_some() || c.invites.iter().any(|(n, _)| n.eq_ignore_ascii_case(old))).map(|(k, _)| k.clone()).collect();
        for slug in slugs {
            let mut clan = self.cache[&slug].1.clone();
            let names = clan.members.iter_mut().map(|(n, _)| n).chain(clan.invites.iter_mut().map(|(n, _)| n));
            for n in names.filter(|n| n.eq_ignore_ascii_case(old)) {
                *n = new.to_string();
            }
            self.save(&slug, clan);
        }
        self.sent.clear();
    }

    fn disband(&mut self, slug: &str) {
        self.disk.send(Job::Remove(self.dir.join(format!("{slug}.tsv"))));
        self.dirty.insert(slug.to_string(), self.scans_sent);
        self.cache.remove(slug);
    }

    /// The clan `name` is in: its slug.
    fn of(&self, name: &str) -> Option<String> {
        self.cache.iter().find(|(_, (_, c))| c.at(name).is_some()).map(|(k, _)| k.clone())
    }

    /// The clan this player is in (its slug), if any: compare two to tell clanmates apart
    /// without a scan of every clan for each pair.
    pub fn clan_of(&self, name: &str) -> Option<String> {
        self.of(name)
    }

    /// Are these two players in the same clan?
    pub fn same(&self, a: &str, b: &str) -> bool {
        self.of(a).is_some_and(|k| self.cache[&k].1.at(b).is_some())
    }

    /// A line to every member of clan `slug`: here directly, on other worlds by mail.
    fn tell(&mut self, slug: &str, kind: u8, class: u8, id: u16, from: &str, text: &str, online: &[Online], social: &Social) -> Out {
        let Some((_, clan)) = self.cache.get(slug) else { return Vec::new() };
        let mut out = Vec::new();
        let mut worlds: Vec<String> = Vec::new();
        for (n, _) in &clan.members {
            if let Some(o) = online.iter().find(|o| o.name.eq_ignore_ascii_case(n)) {
                out.push((o.ch, encode_line(kind, class, id, from, text)));
            } else if let Some(w) = social.world_of(n).filter(|w| !worlds.contains(w)) {
                worlds.push(w);
            }
        }
        for w in worlds {
            self.mail_n += 1;
            let folder = self.mail.join(crate::worlds::slug(&w));
            let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            let tmp = folder.join(format!("{}-{}-{}.tmp", self.slug, stamp, self.mail_n));
            let body = format!("{slug}\t{kind}\t{class}\t{from}\t{}", text.replace(['\t', '\n'], " "));
            let to = tmp.with_extension("msg");
            self.disk.send(Job::WriteAs { tmp, to, body });
        }
        out
    }

    /// Clan lines from other worlds for members here.
    pub fn mail(&mut self, online: &[Online]) -> Out {
        let mut out = Vec::new();
        self.scan();
        if !self.waiting_mail {
            self.waiting_mail = true;
            self.disk.send(Job::Mail { dir: self.mail.join(&self.slug) });
        }
        for body in std::mem::take(&mut self.mail_in) {
            let f: Vec<&str> = body.splitn(5, '\t').collect();
            let [slug, kind, class, from, text] = f[..] else { continue };
            let Some((_, clan)) = self.cache.get(slug) else { continue };
            for o in online.iter().filter(|o| clan.at(&o.name).is_some()) {
                out.push((o.ch, encode_line(kind.parse().unwrap_or(KIND_CLAN), class.parse().unwrap_or(0), NOBODY, from, text)));
            }
        }
        out
    }

    /// `/c text` from `who`.
    pub fn say(&mut self, who: &Online, text: &str, online: &[Online], social: &Social) -> Out {
        self.scan();
        match self.of(&who.name) {
            Some(slug) => self.tell(&slug, KIND_CLAN, who.class, who.ch as u16, &who.name, text, online, social),
            None => vec![(who.ch, encode_line(KIND_NOTICE, 0, NOBODY, "", "You are not in a clan. Social > Clan to found or join one."))],
        }
    }

    /// `/clan verb arg` from `who`.
    pub fn command(&mut self, who: &Online, verb: &str, arg: &str, online: &[Online], social: &Social) -> Out {
        self.scan();
        let me = who.ch;
        let note = |t: &str| vec![(me, encode_line(KIND_NOTICE, 0, NOBODY, "", t))];
        let t = now();
        let mine = self.of(&who.name);
        let clan = mine.as_ref().map(|k| self.cache[k].1.clone());
        let my_rank = clan.as_ref().and_then(|c| c.rank(&who.name)).unwrap_or(RANK_MEMBER);
        // A member of my clan named in `arg`: (index, their name, rank).
        let target = clan.as_ref().and_then(|c| c.at(arg).map(|i| (i, c.members[i].0.clone(), c.members[i].1)));
        let mut out = match (verb.to_ascii_lowercase().as_str(), mine, clan) {
            ("create" | "found" | "new", Some(_), Some(c)) => note(&format!("You are already in {}. Leave it first.", c.name)),
            ("create" | "found" | "new", None, _) => {
                let name = arg.split_whitespace().collect::<Vec<_>>().join(" ");
                let slug = crate::worlds::slug(&name);
                if !clan_name_ok(&name) {
                    note(&format!("A clan name is {CLAN_NAME_MIN} to {CLAN_NAME_MAX} letters, digits and spaces."))
                } else if self.cache.contains_key(&slug) {
                    note(&format!("There is already a clan called {}.", self.cache[&slug].1.name))
                } else {
                    // Any invites the founder had are dropped: they chose their own clan.
                    self.drop_invites(&who.name);
                    self.save(&slug, Clan { name: name.clone(), members: vec![(who.name.clone(), RANK_LEADER)], invites: Vec::new() });
                    note(&format!("You founded the clan {name}. Invite players with /clan invite name, talk with /c message."))
                }
            }
            ("invite" | "add", Some(slug), Some(mut c)) => {
                let real = social.account_name(arg);
                match real {
                    _ if my_rank < RANK_OFFICER => note("Only the leader and officers can invite."),
                    _ if c.members.len() >= CLAN_MAX => note(&format!("Your clan is full ({CLAN_MAX}).")),
                    None => note(&format!("There is no player called {arg}.")),
                    Some(real) if c.at(&real).is_some() => note(&format!("{real} is already in your clan.")),
                    Some(real) if self.of(&real).is_some() => note(&format!("{real} is already in a clan.")),
                    Some(real) => {
                        c.invites.retain(|(n, until)| !n.eq_ignore_ascii_case(&real) && *until > t);
                        if c.invites.len() >= INVITES_MAX {
                            c.invites.remove(0);
                        }
                        c.invites.push((real.clone(), t + INVITE_SECS));
                        let name = c.name.clone();
                        self.save(&slug, c);
                        let mut out = self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{} invited {real} to the clan.", who.name), online, social);
                        // They hear of it from their Social tab (the client says so in chat).
                        if online.iter().all(|o| !o.name.eq_ignore_ascii_case(&real)) && social.world_of(&real).is_none() {
                            out.extend(note(&format!("{real} is offline; the invite to {name} waits 3 days.")));
                        }
                        out
                    }
                }
            }
            ("join" | "accept", None, _) => {
                let open: Vec<String> = self.cache.iter().filter(|(_, (_, c))| c.invited(&who.name, t)).map(|(k, _)| k.clone()).collect();
                let pick = if arg.is_empty() && open.len() == 1 { Some(open[0].clone()) } else { open.iter().find(|k| **k == crate::worlds::slug(arg)).cloned() };
                match pick {
                    None if open.is_empty() => note("No clan has invited you."),
                    None => note("Which clan? /clan join name (see Social > Clan)."),
                    Some(slug) => {
                        let mut c = self.cache[&slug].1.clone();
                        if c.members.len() >= CLAN_MAX {
                            note(&format!("{} is full.", c.name))
                        } else {
                            c.invites.retain(|(n, until)| !n.eq_ignore_ascii_case(&who.name) && *until > t);
                            c.members.push((who.name.clone(), RANK_MEMBER));
                            let name = c.name.clone();
                            self.save(&slug, c);
                            self.drop_invites(&who.name);
                            self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{} joined {name}. Say hello with /c message.", who.name), online, social)
                        }
                    }
                }
            }
            ("join" | "accept", Some(_), Some(c)) => note(&format!("You are already in {}. Leave it first.", c.name)),
            ("decline" | "refuse", _, _) => {
                let slug = crate::worlds::slug(arg);
                match self.cache.get(&slug).map(|(_, c)| c.clone()).filter(|c| c.invited(&who.name, t)) {
                    Some(mut c) => {
                        c.invites.retain(|(n, _)| !n.eq_ignore_ascii_case(&who.name));
                        let name = c.name.clone();
                        self.save(&slug, c);
                        note(&format!("You declined the invite to {name}."))
                    }
                    None => note("That clan has not invited you."),
                }
            }
            ("leave" | "quit", Some(slug), Some(mut c)) => {
                let name = c.name.clone();
                let out = self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{} left {name}.", who.name), online, social);
                c.members.retain(|(n, _)| !n.eq_ignore_ascii_case(&who.name));
                if c.members.is_empty() {
                    self.disband(&slug);
                    return note(&format!("You left {name}, its last member; the clan is no more."));
                }
                let mut out = out;
                // A leader who leaves hands the clan on: to the oldest officer, else the oldest member.
                if my_rank == RANK_LEADER {
                    let heir = c.members.iter().position(|m| m.1 == RANK_OFFICER).unwrap_or(0);
                    c.members[heir].1 = RANK_LEADER;
                    let heir = c.members[heir].0.clone();
                    self.save(&slug, c);
                    out.extend(self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{heir} now leads {name}."), online, social));
                } else {
                    self.save(&slug, c);
                }
                out
            }
            ("kick" | "remove", Some(slug), Some(mut c)) => match target {
                _ if my_rank < RANK_OFFICER => note("Only the leader and officers can remove members."),
                None => note(&format!("{arg} is not in your clan.")),
                Some((_, ref n, _)) if n.eq_ignore_ascii_case(&who.name) => note("To leave, use /clan leave."),
                Some((_, _, r)) if r >= my_rank => note("You can only remove members of a lower rank."),
                Some((i, n, _)) => {
                    let out = self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{} removed {n} from the clan.", who.name), online, social);
                    c.members.remove(i);
                    self.save(&slug, c);
                    out
                }
            },
            ("promote" | "demote", Some(slug), Some(mut c)) => {
                let up = verb.eq_ignore_ascii_case("promote");
                match target {
                    _ if my_rank < RANK_LEADER => note("Only the leader can promote and demote."),
                    None => note(&format!("{arg} is not in your clan.")),
                    Some((_, _, RANK_LEADER)) => note("Hand the clan on with /clan leader name."),
                    Some((_, ref n, r)) if (up && r == RANK_OFFICER) || (!up && r == RANK_MEMBER) => note(&format!("{n} is already {}.", if up { "an officer" } else { "a member" })),
                    Some((i, n, _)) => {
                        c.members[i].1 = if up { RANK_OFFICER } else { RANK_MEMBER };
                        let rank = RANK_NAMES[c.members[i].1 as usize];
                        self.save(&slug, c);
                        self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{n} is now {} {rank}.", if up { "an" } else { "a" }), online, social)
                    }
                }
            }
            ("leader" | "transfer", Some(slug), Some(mut c)) => match target {
                _ if my_rank < RANK_LEADER => note("Only the leader can hand the clan on."),
                None => note(&format!("{arg} is not in your clan.")),
                Some((_, ref n, _)) if n.eq_ignore_ascii_case(&who.name) => note("You already lead it."),
                Some((i, n, _)) => {
                    c.members[i].1 = RANK_LEADER;
                    if let Some(j) = c.at(&who.name) {
                        c.members[j].1 = RANK_OFFICER;
                    }
                    let name = c.name.clone();
                    self.save(&slug, c);
                    self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{} handed {name} to {n}.", who.name), online, social)
                }
            },
            ("disband", Some(slug), Some(c)) if my_rank == RANK_LEADER => {
                let out = self.tell(&slug, KIND_NOTICE, 0, NOBODY, "", &format!("{} disbanded {}.", who.name, c.name), online, social);
                self.disband(&slug);
                out
            }
            ("disband", Some(_), Some(_)) => note("Only the leader can disband the clan."),
            ("invite" | "add" | "leave" | "quit" | "kick" | "remove" | "promote" | "demote" | "leader" | "transfer" | "disband", None, _) => note("You are not in a clan."),
            _ => note(HELP),
        };
        out.extend(self.refresh(online, social));
        out
    }

    /// Take back every invite `name` has: they joined or founded a clan.
    fn drop_invites(&mut self, name: &str) {
        let t = now();
        let with: Vec<String> = self.cache.iter().filter(|(_, (_, c))| c.invited(name, t)).map(|(k, _)| k.clone()).collect();
        for k in with {
            let mut c = self.cache[&k].1.clone();
            c.invites.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
            self.save(&k, c);
        }
    }

    /// A character came online: send its clan.
    pub fn joined(&mut self, ch: u32) {
        self.sent.remove(&ch);
    }

    /// Every few seconds: read the clans again and send any clan view that has changed.
    pub fn refresh(&mut self, online: &[Online], social: &Social) -> Out {
        self.scan();
        let t = now();
        let mut out = Vec::new();
        for o in online {
            let mut v = ClanView::default();
            if let Some(slug) = self.of(&o.name) {
                let c = &self.cache[&slug].1;
                v.name = c.name.clone();
                v.rank = c.rank(&o.name).unwrap_or(RANK_MEMBER);
                for (n, r) in &c.members {
                    let f = if online.iter().any(|p| p.name.eq_ignore_ascii_case(n)) {
                        Friend { name: n.clone(), state: FRIEND_HERE, world: self.world.clone() }
                    } else if let Some(w) = social.world_of(n) {
                        Friend { name: n.clone(), state: FRIEND_AWAY, world: w }
                    } else {
                        Friend { name: n.clone(), state: FRIEND_OFF, world: String::new() }
                    };
                    v.members.push((f, *r));
                }
            } else {
                v.invites = self.cache.values().filter(|(_, c)| c.invited(&o.name, t)).map(|(_, c)| c.name.clone()).collect();
                v.invites.sort();
            }
            let bytes = v.encode();
            if self.sent.get(&o.ch) != Some(&bytes) {
                self.sent.insert(o.ch, bytes.clone());
                out.push((o.ch, bytes));
            }
        }
        self.sent.retain(|ch, _| online.iter().any(|o| o.ch == *ch));
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_protocol::chat::decode_line;

    fn on(name: &str, ch: u32) -> Online {
        Online { account: name.to_ascii_lowercase(), name: name.into(), ch, class: 0 }
    }

    fn said(out: &Out, ch: u32) -> Vec<String> {
        out.iter().filter(|(to, _)| *to == ch).filter_map(|(_, b)| decode_line(b)).map(|l| l.text).collect()
    }

    #[test]
    fn found_invite_join_lead_and_leave() {
        let dir = std::env::temp_dir().join(format!("lotl-clans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("users.tsv"), "user=Austin\tpass=x\nuser=Bob\tpass=x\nuser=Cy\tpass=x\n").unwrap();
        let social = Social::new(dir.clone(), "World 1");
        let mut clans = Clans::new(dir.clone(), "World 1");
        let (a, b, c) = (on("Austin", 1), on("Bob", 2), on("Cy", 3));
        let online = vec![on("Austin", 1), on("Bob", 2), on("Cy", 3)];

        clans.command(&a, "create", "x!", &online, &social);
        assert!(clans.of("Austin").is_none());
        clans.command(&a, "create", "Iron  Wolves", &online, &social);
        assert_eq!(clans.of("austin").as_deref(), Some("iron-wolves"));
        // Bob can't invite (not in it), Austin can; Bob sees the invite in his view.
        let out = clans.command(&a, "invite", "bob", &online, &social);
        let view = out.iter().find(|(to, m)| *to == 2 && m[0] == lw_protocol::chat::S_CLAN).map(|(_, m)| ClanView::decode(m).unwrap()).unwrap();
        assert_eq!(view.invites, vec!["Iron Wolves".to_string()]);
        let out = clans.command(&b, "join", "", &online, &social);
        assert!(said(&out, 1).iter().any(|t| t.contains("Bob joined")));
        assert!(clans.same("Austin", "bob") && !clans.same("Austin", "Cy"));
        // Members can't kick; clan chat reaches members only.
        assert!(said(&clans.command(&b, "kick", "Austin", &online, &social), 2)[0].contains("Only the leader"));
        let out = clans.say(&b, "hi", &online, &social);
        assert_eq!((said(&out, 1), said(&out, 3).len()), (vec!["hi".to_string()], 0));
        // Promote, then the leader leaves: the officer leads.
        clans.command(&a, "promote", "Bob", &online, &social);
        clans.command(&a, "leave", "", &online, &social);
        let c2 = &clans.cache["iron-wolves"].1;
        assert_eq!((c2.members.len(), c2.rank("Bob")), (1, Some(RANK_LEADER)));
        // Another world reading the same folder sees the same clan.
        clans.settle();
        let other = Clans::new(dir.clone(), "World 2");
        assert!(other.of("bob").is_some());
        // The last member leaving ends the clan.
        clans.command(&b, "leave", "", &online, &social);
        clans.settle();
        assert!(clans.cache.is_empty() && !dir.join("clans/iron-wolves.tsv").exists());
        let _ = c;
        let _ = std::fs::remove_dir_all(&dir);
    }
}
