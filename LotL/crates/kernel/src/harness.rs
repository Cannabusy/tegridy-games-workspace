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
        self.seats.update(&mut self.world, &mut self.director);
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

    pub fn state_hash(&self) -> u64 {
        mix(self.world.state_hash() ^ mix(self.director.state_hash()) ^ self.seats.resting() as u64)
    }
}
