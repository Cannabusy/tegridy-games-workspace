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

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::{Duration, SystemTime};

use lw_protocol::chat::{encode_friends, encode_line, Friend, FRIEND_AWAY, FRIEND_HERE, FRIEND_OFF, FRIENDS_MAX, KIND_FROM, KIND_NOTICE, KIND_TO, NOBODY};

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
    mail_n: u64,
}

/// What the game thread should send: (to this character or everyone, message).
pub type Out = Vec<(u32, Vec<u8>)>;

impl Social {
    pub fn new(dir: PathBuf, world: &str) -> Social {
        let slug = crate::worlds::slug(world);
        for sub in ["friends", "presence"] {
            let _ = std::fs::create_dir_all(dir.join(sub));
        }
        let _ = std::fs::create_dir_all(dir.join("mail").join(&slug));
        Social { dir, world: world.to_string(), slug, lists: HashMap::new(), sent: HashMap::new(), away: HashMap::new(), mail_n: 0 }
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
        let _ = std::fs::write(self.list_path(account), body);
    }

    /// The name an account was made with, from the accounts file, if there is one.
    fn account_name(&self, name: &str) -> Option<String> {
        let users = std::fs::read_to_string(self.dir.join("users.tsv")).ok()?;
        users.lines().filter_map(|l| l.split('\t').find_map(|f| f.strip_prefix("user="))).find(|u| u.eq_ignore_ascii_case(name)).map(String::from)
    }

    /// Is `name` on `account`'s friends list?
    pub fn is_friend(&mut self, account: &str, name: &str) -> bool {
        self.list(account).iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    /// The world another server says this player is on, if any.
    pub fn world_of(&self, name: &str) -> Option<String> {
        self.away.get(&name.to_ascii_lowercase()).map(|(_, w)| w.clone())
    }

    /// A character came online: send its friends list.
    pub fn joined(&mut self, ch: u32) {
        self.sent.remove(&ch);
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
            return vec![(to.ch, encode_line(KIND_FROM, who.class, who.ch as u16, &who.name, text)), (who.ch, encode_line(KIND_TO, to.class, to.ch as u16, &to.name, text))];
        }
        if let Some((to_name, world)) = self.away.get(&name.to_ascii_lowercase()).cloned() {
            self.mail_n += 1;
            let folder = self.dir.join("mail").join(crate::worlds::slug(&world));
            let stamp = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map_or(0, |d| d.as_nanos());
            let tmp = folder.join(format!("{}-{}-{}.tmp", self.slug, stamp, self.mail_n));
            let body = format!("{}\t{}\t{}\t{}\t{}", to_name.to_ascii_lowercase(), who.name, who.class, self.world, text.replace(['\t', '\n'], " "));
            if std::fs::write(&tmp, body).is_ok() && std::fs::rename(&tmp, tmp.with_extension("msg")).is_ok() {
                return vec![(who.ch, encode_line(KIND_TO, 0, NOBODY, &to_name, text))];
            }
        }
        vec![(who.ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &format!("{name} is not online.")))]
    }

    /// Whispers from other worlds for players here.
    pub fn mail(&mut self, online: &[Online]) -> Out {
        let mut out = Vec::new();
        let Ok(dir) = std::fs::read_dir(self.dir.join("mail").join(&self.slug)) else { return out };
        for e in dir.flatten() {
            let path = e.path();
            if path.extension().is_none_or(|x| x != "msg") {
                continue;
            }
            let body = std::fs::read_to_string(&path).unwrap_or_default();
            let _ = std::fs::remove_file(&path);
            let f: Vec<&str> = body.splitn(5, '\t').collect();
            let [to, from, class, _world, text] = f[..] else { continue };
            if let Some(o) = online.iter().find(|o| o.account == to) {
                out.push((o.ch, encode_line(KIND_FROM, class.parse().unwrap_or(0), NOBODY, from, text)));
            }
        }
        out
    }

    /// Every few seconds: say who is on here, read who is on elsewhere, and send any friends
    /// list that has changed.
    pub fn refresh(&mut self, online: &[Online]) -> Out {
        // Ours: the world's name first, then account and name a line.
        let me = format!("#world\t{}\n{}", self.world, online.iter().map(|o| format!("{}\t{}\n", o.account, o.name)).collect::<String>());
        let _ = std::fs::write(self.dir.join("presence").join(format!("{}.tsv", self.slug)), me);
        self.away.clear();
        if let Ok(dir) = std::fs::read_dir(self.dir.join("presence")) {
            for e in dir.flatten() {
                let path = e.path();
                let Some(slug) = path.file_stem().and_then(|s| s.to_str()).map(String::from) else { continue };
                let fresh = e.metadata().and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|age| age < STALE);
                if slug == self.slug || !fresh {
                    continue;
                }
                let body = std::fs::read_to_string(&path).unwrap_or_default();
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

        let mut out = Vec::new();
        let here: HashMap<&str, &Online> = online.iter().map(|o| (o.account.as_str(), o)).collect();
        for o in online {
            let names = self.list(&o.account).clone();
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
        out
    }
}
