//! Runs every online character's brain between ticks.
//!
//! The director is a client of the world, not part of it: it reads through `Senses` and writes
//! through `set_input` and `command`, exactly as a network session will. In Phase 0 it also
//! drives the scripted stand-in visitors, since there are no real connections yet.

use crate::brain::{Brain, Scratch};
use crate::rng::StateHash;
use crate::world::World;

#[derive(Default)]
pub struct Director {
    /// One brain per character, indexed by character id.
    pub brains: Vec<Brain>,
    /// True for a character driven by a real session: its brain is never run.
    pub manual: Vec<bool>,
    scratch: Scratch,
}

impl Director {
    pub fn add(&mut self, seed: u64) {
        self.brains.push(Brain::new(seed));
        self.manual.push(false);
    }

    /// Every few seconds: for each living lair boss, gather the residents hunting near it into
    /// a party of `PARTY_MIN` to `PARTY_MAX`, as players would call out "boss here, group up".
    fn form_parties(&mut self, world: &World) {
        use crate::config::*;
        use crate::fx::*;
        let content = &world.content;
        for (bid, m) in world.monsters.iter().enumerate() {
            if m.respawn_at != 0 || m.pocket != 255 || !content.monster(m.kind).boss {
                continue;
            }
            let Some(camp) = world.camps.get(m.camp as usize).filter(|c| c.boss) else { continue };
            let realm = world.terrain.realm_of(camp.pos);
            let mut have = 0;
            let mut free: Vec<(i64, usize)> = Vec::new();
            for (id, c) in world.chars.iter().enumerate() {
                if self.brains[id].party != crate::world::NONE && (!c.online || world.tick >= self.brains[id].party_until) {
                    self.brains[id].party = crate::world::NONE; // logged off, or waited too long
                }
                let b = &self.brains[id];
                if b.party == m.camp {
                    have += 1; // dead or alive, still in the party until it leaves it
                    continue;
                }
                if !c.online || self.manual[id] || !c.alive() || c.kind != crate::world::Kind::Resident {
                    continue;
                }
                let d = c.pos.dist2(camp.pos);
                if b.party == crate::world::NONE
                    && matches!(b.activity, crate::brain::Activity::Hunt | crate::brain::Activity::ToHunt)
                    && d <= sq(tiles(PARTY_REACH))
                    && world.terrain.pocket_at(c.pos).is_none()
                    && world.terrain.realm_of(c.pos) == realm
                    && c.level + 3 >= tier_level(camp.tier)
                {
                    free.push((d, id));
                }
            }
            if have + free.len() < PARTY_MIN {
                continue;
            }
            free.sort_unstable();
            for &(_, id) in free.iter().take(PARTY_MAX.saturating_sub(have)) {
                let b = &mut self.brains[id];
                (b.party, b.party_boss, b.party_until, b.party_in) = (m.camp, bid as u32, world.tick + secs(PARTY_WAIT_SECS), false);
            }
        }
    }

    pub fn run(&mut self, world: &mut World) {
        if world.tick % crate::config::secs(5) == 3 {
            self.form_parties(world);
        }
        for id in 0..world.chars.len() {
            let me = world.chars[id];
            if !me.online || self.manual[id] {
                continue;
            }
            let input = self.brains[id].think(&me, &world.senses(), &mut self.scratch);
            world.set_input(id as u32, input);
            for cmd in self.scratch.commands.drain(..) {
                world.command(id as u32, cmd);
            }
        }
    }

    pub fn state_hash(&self) -> u64 {
        let mut h = StateHash::new();
        for b in &self.brains {
            b.hash_into(&mut h);
        }
        h.0
    }
}
