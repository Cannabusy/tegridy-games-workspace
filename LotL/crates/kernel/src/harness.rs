//! A complete world for tests, soaks and benchmarks: kernel, residents, seat manager, and
//! scripted stand-in visitors who log in and out on a seeded schedule.
//!
//! Stand-in visitors reuse the resident brain. They exist to exercise the seat rule and the
//! session API until real connections arrive in Phase 1.

use crate::brain::Activity;
use crate::config::*;
use crate::director::Director;
use crate::rng::{below, mix, roll};
use crate::seats::Seats;
use crate::world::{Kind, World};

/// A place residents can be summoned to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    /// A dungeon instance, by pocket slot.
    Dungeon(usize),
    Realm(usize),
}

pub struct VisitorPlan {
    pub id: u32,
    pub seed: u64,
    pub online: bool,
    pub leaving: bool,
    pub next_login: u32,
    pub logout_at: u32,
}

/// Session and away-time ranges for stand-in visitors, in ticks.
#[derive(Clone, Copy, Debug)]
pub struct Script {
    pub session: (u32, u32),
    pub away: (u32, u32),
}

pub struct Harness {
    pub world: World,
    pub director: Director,
    pub seats: Seats,
    pub plans: Vec<VisitorPlan>,
    pub script: Script,
    /// Assert the seat invariant every tick and the ledger every 10 seconds.
    pub audit: bool,
}

fn between(r: u64, range: (u32, u32)) -> u32 {
    range.0 + below(r, range.1.saturating_sub(range.0) + 1)
}

impl Harness {
    pub fn new(cfg: WorldConfig, content: std::sync::Arc<crate::content::Content>, visitor_accounts: u32) -> Self {
        let seed = cfg.seed;
        let mut world = World::new(cfg, content);
        let mut director = Director::default();
        for i in 0..cfg.seats {
            let s = mix(seed ^ (0xA000_0000 + i as u64));
            let id = world.add_character(Kind::Resident, s, crate::class::seeded_class(s));
            world.set_online(id, true);
            director.add(s);
            director.brains[id as usize].wake(0);
        }
        let mut plans = Vec::new();
        for i in 0..visitor_accounts {
            let s = mix(seed ^ (0xB000_0000 + i as u64));
            let id = world.add_character(Kind::Visitor, s, crate::class::seeded_class(s));
            director.add(s);
            let next_login = below(roll(s, 0, P_VISIT), secs(600));
            plans.push(VisitorPlan { id, seed: s, online: false, leaving: false, next_login, logout_at: 0 });
        }
        Harness {
            world,
            director,
            seats: Seats::new(cfg.seats),
            plans,
            script: Script { session: (secs(600), secs(2400)), away: (secs(300), secs(1800)) },
            audit: false,
        }
    }

    /// Benchmark set-up: give every character a seeded level and matching weapon, so the world
    /// starts with all tiers in play instead of everyone at level 1.
    pub fn mature(&mut self) {
        for id in 0..self.world.chars.len() as u32 {
            let r = mix(self.world.chars[id as usize].seed ^ 0x5EED);
            let level = 1 + below(r, MAX_LEVEL as u32) as u16;
            let weapon = ((level - 1) / 4) as u8;
            self.world.grant_maturity(id, level, weapon);
        }
    }

    pub fn step(&mut self) {
        self.run_script();
        self.world.step();
        self.director.run(&mut self.world);
        crate::prof::mark(14);
        self.seats.update(&mut self.world, &mut self.director);
        crate::prof::mark(15);
        if self.audit {
            self.seats.assert_invariant(&self.world);
            if self.world.tick % secs(10) == 0 {
                self.world.audit().expect("ledger conservation");
            }
        }
    }

    fn run_script(&mut self) {
        let tick = self.world.tick;
        for p in &mut self.plans {
            if !p.online {
                if tick >= p.next_login && self.seats.has_room() {
                    self.seats.visitor_login(&mut self.world, &mut self.director, p.id);
                    p.online = true;
                    p.leaving = false;
                    p.logout_at = tick + between(roll(p.seed, tick, P_VISIT + 1), self.script.session);
                }
            } else if !p.leaving {
                if tick >= p.logout_at {
                    // Like a player deciding to stop: finish up, head to town, log out.
                    self.director.brains[p.id as usize].wind_down = true;
                    p.leaving = true;
                }
            } else if self.director.brains[p.id as usize].activity == Activity::LogOut {
                self.seats.visitor_logout(&mut self.world, &mut self.director, p.id);
                p.online = false;
                p.next_login = tick + between(roll(p.seed, tick, P_VISIT + 2), self.script.away);
            }
        }
    }

    /// Where `at` is, for filling it with residents: the dungeon instance or open realm it is
    /// in, how many are there now and how many it takes. None in Pocket Dim, the hideout or a
    /// realm that is closing.
    pub fn fill_place(&self, at: crate::fx::V2) -> Option<(Place, usize, usize)> {
        let w = &self.world;
        if w.in_town(at) {
            return None;
        }
        if let Some(slot) = w.terrain.pocket_at(at) {
            let kind = w.instances.get(slot).filter(|i| i.open)?.dungeon;
            return Some((Place::Dungeon(slot), w.players_in(slot), w.dungeon_cap(kind)));
        }
        let k = w.terrain.realm_of(at).filter(|&k| w.realm_open(k))?;
        Some((Place::Realm(k), w.realm_population(k), w.tune.get(crate::tune::REALM_CAP).max(1) as usize))
    }

    /// Admin: bring up to `n` residents to `at`, never past the place's cap (dungeon 50, Abyss
    /// 200, realm 200 by default; see `fill_place`). Those in Pocket Dim or out in a realm go
    /// first, the highest level first; ones already in a dungeon are left in theirs. Returns
    /// how many came, or why none could.
    pub fn summon_residents(&mut self, at: crate::fx::V2, n: usize) -> Result<usize, &'static str> {
        use crate::fx::{tiles, Angle};
        let Some((place, have, cap)) = self.fill_place(at) else { return Err("Stand in a dungeon or an open realm.") };
        let room = cap.saturating_sub(have).min(n);
        if room == 0 {
            return Err("It is full.");
        }
        let w = &self.world;
        let mut pick: Vec<(bool, std::cmp::Reverse<u16>, usize)> = w
            .chars
            .iter()
            .enumerate()
            .filter(|&(id, c)| c.online && c.alive() && c.kind == Kind::Resident && !self.director.manual[id] && !self.director.brains[id].wind_down)
            .filter(|(_, c)| match place {
                Place::Dungeon(slot) => w.terrain.pocket_at(c.pos) != Some(slot),
                Place::Realm(k) => w.terrain.realm_of(c.pos) != Some(k) || w.terrain.pocket_at(c.pos).is_some(),
            })
            .map(|(id, c)| (w.terrain.pocket_at(c.pos).is_some() && !w.terrain.in_hideout(c.pos), std::cmp::Reverse(c.level), id))
            .collect();
        pick.sort_unstable();
        pick.retain(|p| !p.0);
        pick.truncate(room);
        for (i, &(_, _, id)) in pick.iter().enumerate() {
            // A ring round the admin, where the floor is open; otherwise right on the spot.
            let r = mix(self.world.cfg.seed ^ (id as u64) << 24 ^ self.world.tick as u64);
            let spot = at.step((r & 0xFFFF) as Angle, (tiles(1) + (i % 3) as i32 * tiles(1) / 2) as i64);
            let spot = if self.world.terrain.line_open(at, spot, crate::fx::ONE / 3, true) { spot } else { at };
            let from = self.world.chars[id].pos;
            let home = if self.world.terrain.realm_of(from).is_some_and(|k| self.world.realm_open(k)) && self.world.terrain.pocket_at(from).is_none() { from } else { self.world.spawn_point(id as u32) };
            let c = &mut self.world.chars[id];
            if matches!(place, Place::Dungeon(_)) {
                c.return_to = home;
            }
            c.pos = spot;
            let me = self.world.chars[id];
            self.director.brains[id].summoned(&me, &self.world.senses(), self.world.tick);
        }
        Ok(pick.len())
    }

    /// Admin: every resident in the same dungeon or realm as `at` goes home to Pocket Dim.
    /// Returns how many were sent.
    pub fn send_residents_home(&mut self, at: crate::fx::V2) -> usize {
        let Some((place, ..)) = self.fill_place(at) else { return 0 };
        let w = &self.world;
        let ids: Vec<usize> = (0..w.chars.len())
            .filter(|&id| {
                let c = &w.chars[id];
                c.online && c.kind == Kind::Resident && !self.director.manual[id] && match place {
                    Place::Dungeon(slot) => w.terrain.pocket_at(c.pos) == Some(slot),
                    Place::Realm(k) => w.terrain.realm_of(c.pos) == Some(k) && w.terrain.pocket_at(c.pos).is_none(),
                }
            })
            .collect();
        for &id in &ids {
            self.director.brains[id].send_home();
        }
        ids.len()
    }

    pub fn state_hash(&self) -> u64 {
        mix(self.world.state_hash() ^ mix(self.director.state_hash()) ^ self.seats.resting() as u64)
    }
}
