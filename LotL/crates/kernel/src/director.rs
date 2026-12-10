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

    pub fn run(&mut self, world: &mut World) {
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
