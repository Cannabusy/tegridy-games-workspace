//! Live control from the dev client (`lotl-dev`, `lw_protocol::dev`): the knobs, boosts and
//! projectile/enemy edits a world runs with, and the realm and dungeon controls.
//!
//! Everything changed is kept in `tuning.cfg` beside `users.tsv`, so every world on the
//! machine runs the same numbers: the world an admin is connected to writes the file, the
//! others read it again within a second (by its modified time). A restart keeps it all.
//! Delete the file (or press "Reset all") to go back to the pack and the constants.
//!
//! Players are sent the same text (`S_LIVE`) whenever it changes and when they join.

use lw_kernel::content::Content;
use lw_kernel::world::World;
use lw_protocol::dev::*;
use lw_kernel::live::Live;
use lw_kernel::tune::{self, Tune, BOOSTS, KNOBS};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

pub const FILE: &str = "tuning.cfg";
/// At most this many projectile and enemy edits (each a line of the file and of `S_LIVE`).
pub const EDITS_MAX: usize = 4000;
/// The longest a boost may run, in minutes (a week).
pub const BOOST_MINUTES_MAX: i32 = 7 * 24 * 60;

pub struct LiveStore {
    path: PathBuf,
    /// The pack as the files have it: edits are made on top of this, never on each other.
    pub base: Arc<Content>,
    pub live: Live,
    stamp: Option<SystemTime>,
    /// Goes up with every change; the frame carries `S_LIVE` at this revision.
    pub rev: u32,
    pub msg: Arc<(u32, Vec<u8>)>,
    /// The game thread's store (SEC-08): writes wait here for the disk thread, and the file
    /// is read by the claims thread (`tick_fed`). None: read and written here.
    fed: Option<Vec<crate::sidedisk::Job>>,
}

pub fn unix_now() -> u64 {
    crate::admin::unix_now()
}

impl LiveStore {
    pub fn open(dir: &std::path::Path, base: Arc<Content>) -> LiveStore {
        let mut s = LiveStore { path: dir.join(FILE), base, live: Live::default(), stamp: None, rev: 0, msg: Arc::new((0, Vec::new())), fed: None };
        s.read();
        s
    }

    fn read(&mut self) {
        self.stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        self.live = Live::from_text(&std::fs::read_to_string(&self.path).unwrap_or_default());
        self.bump();
    }

    fn bump(&mut self) {
        self.rev = self.rev.wrapping_add(1);
        self.msg = Arc::new((self.rev, live_msg(&self.live.to_text())));
    }

    /// For the game thread: from now on written through `take_writes`, read with `tick_fed`.
    pub fn fed(mut self) -> LiveStore {
        self.fed = Some(Vec::new());
        self
    }

    pub fn take_writes(&mut self) -> Vec<crate::sidedisk::Job> {
        self.fed.as_mut().map(std::mem::take).unwrap_or_default()
    }

    fn save(&mut self) {
        if let Some(w) = self.fed.as_mut() {
            w.push(crate::sidedisk::Job::Write { path: self.path.clone(), body: self.live.to_text() });
            return;
        }
        let tmp = self.path.with_extension("tmp");
        if std::fs::write(&tmp, self.live.to_text()).and_then(|_| std::fs::rename(&tmp, &self.path)).is_ok() {
            self.stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        }
    }

    /// Put the current knobs and edits into the world.
    pub fn install(&self, w: &mut World) {
        w.set_tune(self.live.tune);
        w.content = Arc::new(self.live.apply(&self.base));
    }

    /// Once a second: another world changed the file, or a boost ran out. Returns lines to
    /// announce (a boost that ended), and whether anything changed.
    #[allow(dead_code)]
    pub fn tick(&mut self, w: &mut World) -> (Vec<String>, bool) {
        let stamp = std::fs::metadata(&self.path).and_then(|m| m.modified()).ok();
        let mut changed = false;
        if stamp != self.stamp {
            self.read();
            self.install(w);
            changed = true;
        }
        let (news, more) = self.tick_fed(w, None);
        (news, changed || more)
    }

    /// `tick` with the file read elsewhere (the claims thread, `claims.rs`): `text` is the
    /// file when its date changed (another world's edit, or this world's own write coming
    /// back), None otherwise, so the game thread never asks the disk (SEC-08).
    pub fn tick_fed(&mut self, w: &mut World, text: Option<String>) -> (Vec<String>, bool) {
        let mut changed = false;
        if let Some(text) = text.filter(|t| *t != self.live.to_text()) {
            self.live = Live::from_text(&text);
            self.bump();
            changed = true;
        }
        let mut news = Vec::new();
        let now = unix_now();
        let before = self.live.tune.boost;
        if self.live.tune.expire(now) {
            for (j, b) in before.iter().enumerate() {
                if b.1 != 0 && now >= b.1 {
                    news.push(format!("The {} boost has ended.", BOOSTS[j]));
                }
            }
            self.save();
            self.bump();
            changed = true;
        }
        if changed {
            self.install(w);
        }
        (news, changed)
    }

    /// Carry out a request that changes the live table. Returns the note for the dev client
    /// and a line to announce to the world, if any. Requests that are not about the table
    /// (`DV_ADMIN`, `DV_REALM`, ...) are the caller's.
    pub fn handle(&mut self, w: &mut World, r: &DevReq) -> (String, Option<String>) {
        let mut announce = None;
        let note = match r.op {
            DV_KNOB => {
                let i = r.a as usize;
                if i >= tune::COUNT {
                    return ("No such setting.".into(), None);
                }
                let mut t = self.live.tune;
                if !t.set(i, r.b) {
                    return (String::new(), None);
                }
                self.live.tune = t;
                format!("{} = {}", knob_label(i), show(i, t.get(i)))
            }
            DV_BOOST => {
                let j = r.a as usize;
                if j >= BOOSTS.len() {
                    return ("No such boost.".into(), None);
                }
                let minutes = r.text.trim().parse::<i32>().unwrap_or(0).clamp(0, BOOST_MINUTES_MAX);
                let pct = r.b.clamp(0, tune::BOOST_MAX);
                if minutes == 0 || pct == 100 {
                    if self.live.tune.boost[j].1 == 0 {
                        return (String::new(), None);
                    }
                    self.live.tune.boost[j] = (100, 0);
                    announce = Some(format!("The {} boost has ended.", BOOSTS[j]));
                    format!("{} boost off", BOOSTS[j])
                } else {
                    self.live.tune.boost[j] = (pct, unix_now() + minutes as u64 * 60);
                    let x = if pct % 100 == 0 { format!("x{}", pct / 100) } else { format!("{pct}%") };
                    announce = Some(format!("{} boost: {x} for {}!", BOOSTS[j], duration(minutes as u64 * 60)));
                    format!("{} boost {x} for {}", BOOSTS[j], duration(minutes as u64 * 60))
                }
            }
            DV_EDIT => {
                let Some((k, v)) = r.text.split_once('=') else { return ("Edit needs key=value.".into(), None) };
                let (k, v) = (k.trim(), v.trim());
                if self.live.edits.len() >= EDITS_MAX && !self.live.edits.contains_key(k) {
                    return (format!("At most {EDITS_MAX} edits."), None);
                }
                if !self.live.edit(&self.base, k, v) {
                    return (String::new(), None);
                }
                format!("{k} = {v}")
            }
            DV_RESET => {
                let what = r.text.trim();
                let before = self.live.clone();
                match what {
                    "all" => self.live = Live::default(),
                    "classes" => {
                        for i in KNOBS.len()..tune::COUNT {
                            self.live.tune.set(i, Tune::default_of(i));
                        }
                    }
                    "boosts" => self.live.tune.boost = Tune::default().boost,
                    t if t.starts_with("tab.") => {
                        let tab = t[4..].parse::<usize>().unwrap_or(usize::MAX);
                        for (i, k) in KNOBS.iter().enumerate().filter(|(_, k)| k.tab == tab) {
                            self.live.tune.set(i, k.def);
                        }
                    }
                    t if t.starts_with("shot.") || t.starts_with("enemy.") => {
                        self.live.reset(t);
                    }
                    _ => return ("Nothing to reset.".into(), None),
                }
                if self.live == before {
                    return (String::new(), None);
                }
                format!("Reset {what}")
            }
            _ => return (String::new(), None),
        };
        self.save();
        self.bump();
        self.install(w);
        (note, announce)
    }
}

pub fn knob_label(i: usize) -> String {
    match KNOBS.get(i) {
        Some(k) => k.label.to_string(),
        None => {
            let j = i - KNOBS.len();
            format!("{} {}", lw_kernel::class::CLASSES[j / tune::CLASS_FIELDS.len()].name, tune::CLASS_FIELDS[j % tune::CLASS_FIELDS.len()].to_ascii_lowercase())
        }
    }
}

pub fn show(i: usize, v: i32) -> String {
    match KNOBS.get(i).map(|k| k.unit) {
        Some(tune::Unit::Flag) => (if v != 0 { "on" } else { "off" }).into(),
        Some(u) => format!("{v}{}", u.suffix()),
        None => format!("{v}%"),
    }
}

pub fn duration(secs: u64) -> String {
    match secs {
        s if s >= 86_400 && s % 86_400 == 0 => format!("{} day{}", s / 86_400, if s / 86_400 == 1 { "" } else { "s" }),
        s if s >= 3_600 && s % 3_600 == 0 => format!("{} hour{}", s / 3_600, if s / 3_600 == 1 { "" } else { "s" }),
        s if s >= 3_600 => format!("{}h {}m", s / 3_600, s % 3_600 / 60),
        s => format!("{} minutes", (s / 60).max(1)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_are_saved_installed_and_read_by_other_worlds() {
        let dir = std::env::temp_dir().join(format!("lotl-dev-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let base = Arc::new(Content::shipped());
        let mut a = LiveStore::open(&dir, base.clone());
        let mut w = World::new(lw_kernel::config::WorldConfig::for_seats(5, 8), base.clone());
        let rev = a.rev;
        let (note, _) = a.handle(&mut w, &DevReq::new(DV_KNOB, tune::XP as u16, 300, ""));
        assert_eq!(note, "XP = 300%");
        assert_eq!(w.tune.get(tune::XP), 300);
        assert!(a.rev != rev && a.msg.1[0] == S_LIVE);
        let (_, said) = a.handle(&mut w, &DevReq::new(DV_BOOST, tune::B_LOOT as u16, 200, "60"));
        assert_eq!(said.as_deref(), Some("Loot boost: x2 for 1 hour!"));
        assert_eq!(w.tune.boost(tune::B_LOOT), 200);
        a.handle(&mut w, &DevReq::new(DV_EDIT, 0, 0, "shot.arrow.speed = 250"));
        assert_eq!(w.content.shots.iter().find(|s| s.id == "arrow").unwrap().speed_x10, 250);
        // Another world on the machine opens the same file.
        let mut b = LiveStore::open(&dir, base.clone());
        let mut w2 = World::new(lw_kernel::config::WorldConfig::for_seats(6, 8), base.clone());
        b.install(&mut w2);
        assert_eq!(w2.tune.get(tune::XP), 300);
        assert_eq!(w2.content.shots.iter().find(|s| s.id == "arrow").unwrap().speed_x10, 250);
        // Resetting the shot and then everything puts the pack back.
        a.handle(&mut w, &DevReq::new(DV_RESET, 0, 0, "shot.arrow"));
        assert_eq!(*w.content.shots, *base.shots);
        a.handle(&mut w, &DevReq::new(DV_RESET, 0, 0, "all"));
        assert_eq!(w.tune, Tune::default());
        // An ended boost goes off by itself.
        a.live.tune.boost[0] = (200, 1);
        let (news, changed) = a.tick(&mut w);
        assert!(changed && news[0].contains("XP"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod pause_probe {
    use super::*;
    use std::time::Instant;

    /// Times each piece of the status+friends phase on its own (run by hand:
    /// `cargo test --release -p lw-server pause_probe -- --ignored --nocapture`).
    #[test]
    #[ignore]
    fn status_friends_pieces() {
        let dir = std::env::temp_dir().join("lotl-pause-probe");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let base = Arc::new(Content::shipped());
        let mut w = World::new(lw_kernel::config::WorldConfig::for_seats(5, 8), base.clone());
        let mut a = LiveStore::open(&dir, base.clone());
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        // 1. live.tick with nothing changed.
        let t = Instant::now();
        for _ in 0..100 {
            a.tick(&mut w);
        }
        println!("live.tick, no change: {:.3} ms each", ms(t) / 100.0);
        // 2. install alone (a changed tuning file or an ended boost).
        let t = Instant::now();
        a.install(&mut w);
        println!("install (content rebuilt): {:.1} ms", ms(t));
        // 3. A boost that ends: expire, save, bump, install.
        a.live.tune.boost[0] = (200, 1);
        let t = Instant::now();
        let (news, changed) = a.tick(&mut w);
        println!("live.tick, boost ended: {:.1} ms (changed {changed}, {:?})", ms(t), news);
        // 4. Another world wrote the file: read + install.
        a.live.tune.boost[1] = (200, unix_now() + 3600);
        a.save();
        let mut b = LiveStore::open(&dir, base.clone());
        std::thread::sleep(std::time::Duration::from_millis(20));
        a.live.tune.boost[1] = (0, 0);
        a.save();
        let t = Instant::now();
        let (_, changed) = b.tick(&mut w);
        println!("live.tick, file changed by another world: {:.1} ms (changed {changed})", ms(t));
        // 5. Social and clans with 2 worlds' presence files and 50 friends lists.
        let mut s = crate::social::Social::new(dir.clone(), "probe");
        let mut c = crate::clans::Clans::new(dir.clone(), "probe");
        std::fs::write(dir.join("presence").join("other.tsv"), "#world\tother\nbob\tBob\n").unwrap();
        let online: Vec<crate::social::Online> = (0..50).map(|i| crate::social::Online { account: format!("acc{i}"), name: format!("Acc{i}"), ch: i, class: 0 }).collect();
        let t = Instant::now();
        for _ in 0..100 {
            s.mail(&online);
            s.refresh(&online);
            c.mail(&online);
            c.refresh(&online, &s);
        }
        println!("social+clans mail+refresh, 50 online: {:.3} ms each", ms(t) / 100.0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
