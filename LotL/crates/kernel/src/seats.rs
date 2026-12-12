//! The fixed-population rule.
//!
//! A world has `residents` residents and `free` more slots for players: `cap` in all.
//! The first `free` visitors take the free slots; each one past that takes a resident's
//! place, since players come first:
//!
//! ```text
//! awake residents - residents winding down == residents - max(0, online visitors - free)
//! ```
//!
//! A visitor who needs a resident's place sends an idle resident on break. If none is idle,
//! one resident is asked to wind down: it finishes what it is doing, returns to town and logs
//! out like a player would.

use crate::brain::Activity;
use crate::config::*;
use crate::director::Director;
use crate::rng::{below, roll};
use crate::world::{Kind, World};

#[derive(Default, Clone, Copy, Debug)]
pub struct SeatStats {
    pub logins: u32,
    pub logouts: u32,
    /// Displacements served at once by a resident that was already idle.
    pub immediate: u32,
    /// Displacements that had to wait for a resident to wind down.
    pub wound_down: u32,
    pub wind_ticks_total: u64,
    pub wind_ticks_max: u32,
}

#[derive(Clone, Copy)]
struct Winding {
    resident: u32,
    since: u32,
}

pub struct Seats {
    pub cap: u32,
    pub residents: u32,
    /// Places for players besides the residents' (`WORLD_CAP` - residents): the first this
    /// many players take empty places, each one after takes a resident's.
    pub free: u32,
    pub visitor_cap: u32,
    pub visitors_online: u32,
    pub stats: SeatStats,
    winding: Vec<Winding>,
    resting: Vec<u32>,
}

impl Seats {
    pub fn new(residents: u32) -> Self {
        let free = WORLD_CAP.saturating_sub(residents).max(FREE_SLOTS);
        let cap = residents + free;
        Self {
            cap,
            residents,
            free,
            visitor_cap: cap,
            visitors_online: 0,
            stats: SeatStats::default(),
            winding: Vec::new(),
            resting: Vec::new(),
        }
    }

    pub fn has_room(&self) -> bool {
        self.visitors_online < self.visitor_cap
    }

    pub fn resting(&self) -> usize {
        self.resting.len()
    }

    pub fn winding(&self) -> usize {
        self.winding.len()
    }

    /// Admit a visitor now, then free a seat by sending one resident on break.
    pub fn visitor_login(&mut self, world: &mut World, dir: &mut Director, visitor: u32) {
        let tick = world.tick;
        world.set_online(visitor, true);
        dir.brains[visitor as usize].wake(tick);
        self.visitors_online += 1;
        self.stats.logins += 1;
        if self.visitors_online <= self.free {
            return;
        }

        // Residents holding a seat who have not already been asked to leave. One who has only
        // just come back from a break is passed over, so breaks are shared around.
        let seated = |c: &&crate::world::Character| {
            c.kind == Kind::Resident && c.online && !self.winding.iter().any(|w| w.resident == c.id)
        };
        let rested = |id: u32| {
            let b = &dir.brains[id as usize];
            b.rests == 0 || tick - b.awake_since >= REST_GRACE
        };
        let mut awake: Vec<u32> = world.chars.iter().filter(seated).map(|c| c.id).filter(|&id| rested(id)).collect();
        if awake.is_empty() {
            awake = world.chars.iter().filter(seated).map(|c| c.id).collect();
        }
        let idle: Vec<u32> = awake.iter().copied().filter(|&id| dir.brains[id as usize].interruptible()).collect();
        if !idle.is_empty() {
            // Rule: a random resident who is not in the middle of something.
            let r = roll(world.cfg.seed, tick, P_SEAT + visitor);
            let pick = idle[below(r, idle.len() as u32) as usize];
            self.rest(world, dir, pick);
            self.stats.immediate += 1;
        } else if let Some(&pick) = awake.iter().min_by_key(|&&id| (dir.brains[id as usize].awake_since, id)) {
            // Nobody is idle: whoever has been awake longest finishes up and logs out.
            dir.brains[pick as usize].wind_down = true;
            self.winding.push(Winding { resident: pick, since: tick });
        }
    }

    /// The visitor leaves; a resident takes the seat back.
    pub fn visitor_logout(&mut self, world: &mut World, dir: &mut Director, visitor: u32) {
        let tick = world.tick;
        world.set_online(visitor, false);
        self.visitors_online -= 1;
        self.stats.logouts += 1;
        if self.visitors_online < self.free {
            return;
        }
        if let Some(w) = self.winding.pop() {
            // Someone was still on their way out: they can stay after all.
            let brain = &mut dir.brains[w.resident as usize];
            brain.wind_down = false;
            if brain.activity == Activity::LogOut {
                brain.wake(tick);
            }
        } else if !self.resting.is_empty() {
            // Whoever has rested longest comes back first.
            let back = self.resting.remove(0);
            world.set_online(back, true);
            dir.brains[back as usize].wake(tick);
        }
    }

    /// Once per tick: take residents offline when they have finished winding down.
    pub fn update(&mut self, world: &mut World, dir: &mut Director) {
        let tick = world.tick;
        let mut i = 0;
        while i < self.winding.len() {
            let Winding { resident, since } = self.winding[i];
            let waited = tick - since;
            let done = dir.brains[resident as usize].activity == Activity::LogOut;
            // Past the deadline, leave from anywhere safe; far past it, leave regardless.
            let overdue = waited >= WIND_DOWN_DEADLINE && world.in_town(world.chars[resident as usize].pos);
            if done || overdue || waited >= WIND_DOWN_DEADLINE * 2 {
                self.winding.swap_remove(i);
                self.stats.wound_down += 1;
                self.stats.wind_ticks_total += waited as u64;
                self.stats.wind_ticks_max = self.stats.wind_ticks_max.max(waited);
                self.rest(world, dir, resident);
            } else {
                i += 1;
            }
        }
    }

    fn rest(&mut self, world: &mut World, dir: &mut Director, resident: u32) {
        world.set_online(resident, false);
        let brain = &mut dir.brains[resident as usize];
        brain.wind_down = false;
        brain.activity = Activity::Idle;
        brain.rests += 1;
        self.resting.push(resident);
    }

    /// Residents holding a seat right now (awake and not on their way out).
    pub fn claimed(&self, world: &World) -> u32 {
        let awake = world.chars.iter().filter(|c| c.kind == Kind::Resident && c.online).count() as u32;
        awake - self.winding.len() as u32
    }

    pub fn assert_invariant(&self, world: &World) {
        let claimed = self.claimed(world);
        assert_eq!(claimed, self.residents - self.visitors_online.saturating_sub(self.free), "seat invariant broken at tick {}", world.tick);
    }
}
