//! Ore veins and fishing spots (see `lw_shared::gather`): who is working which node, and which
//! nodes are spent for whom.

use super::*;
use crate::gather::{self as ga, Node, View};

const P_GATHER: u32 = 1950;

/// One character's gathering.
#[derive(Clone, Copy, Debug, Default)]
pub struct Gathering {
    pub state: u8,
    pub node: Option<Node>,
    /// The tick the work ends.
    pub until: u32,
    /// What the last finished work gave.
    pub item: item::Id,
    pub count: u32,
    /// Seconds for the client: the work's length, or until a spent node is back.
    pub secs: u32,
    /// Bumped whenever this changes, so the server knows to send it.
    pub rev: u32,
}

impl World {
    fn gathering_mut(&mut self, id: u32) -> &mut Gathering {
        if self.gathering.len() <= id as usize {
            self.gathering.resize(id as usize + 1, Gathering::default());
        }
        &mut self.gathering[id as usize]
    }

    fn gather_say(&mut self, id: u32, state: u8, node: Option<Node>, secs: u32) {
        let g = self.gathering_mut(id);
        *g = Gathering { state, node, secs, rev: g.rev.wrapping_add(1), ..Gathering::default() };
    }

    /// A character's gathering as the client is told it.
    pub fn gather_view(&self, id: u32) -> (u32, View) {
        let g = self.gathering.get(id as usize).copied().unwrap_or_default();
        let n = g.node.unwrap_or(Node { kind: 0, x: 0, y: 0 });
        (g.rev, View { state: g.state, kind: n.kind, x: n.x, y: n.y, secs: g.secs.min(u16::MAX as u32) as u16, item: g.item, count: g.count.min(u16::MAX as u32) as u16 })
    }

    /// F by a node: start working it, if the character has the tool, the node is not spent
    /// for them and the pack could take what it gives.
    pub(crate) fn gather_start(&mut self, id: u32) {
        let Some(c) = self.chars.get(id as usize).filter(|c| c.alive()) else { return };
        if self.gathering.get(id as usize).is_some_and(|g| g.state == ga::WORKING) {
            return;
        }
        // A dungeon objective in reach comes first: no tool, nothing to carry.
        if let Some((_, at, secs_)) = self.objective_near(c.pos) {
            let node = Node { kind: ga::OBJECTIVE, x: at.x.div_euclid(ONE), y: at.y.div_euclid(ONE) };
            self.gather_say(id, ga::WORKING, Some(node), secs_ as u32);
            self.gathering[id as usize].until = self.tick + secs(secs_ as u32);
            return;
        }
        let Some(node) = ga::nearest(&self.terrain, c.pos) else { return self.gather_say(id, ga::NOTHING_HERE, None, 0) };
        let (tool, tier) = node.tool();
        if item::best_tool(&c.pack, tool).is_none_or(|t| t < tier) {
            return self.gather_say(id, ga::NEED_TOOL, Some(node), 0);
        }
        let tick = self.tick;
        if let Some(&ready) = self.spent_nodes.get(&(id, node.x, node.y)).filter(|&&ready| ready > tick) {
            return self.gather_say(id, ga::SPENT, Some(node), (ready - tick).div_ceil(TICK_HZ));
        }
        // Room for the least it could give: a free slot, or a stack of it with room.
        let (thing, _) = ga::roll(node.kind, tier, 0);
        let room = c.pack.contains(&0) || (node.kind != ga::FISHING_SPOT && item::bank_stack(thing).is_some_and(|sid| item::id_room(&c.pack, sid) > 0));
        if !room {
            return self.gather_say(id, ga::PACK_FULL, Some(node), 0);
        }
        // Gathering speed (`set::FX_GATHER_SPEED`, Prospector): the work takes 100 / (100 +
        // speed) as long. A fraction of a tick left over is rolled for, so small bonuses count
        // on average instead of rounding away.
        let speed = (c.set_fx[crate::set::FX_GATHER_SPEED] as u32).min(crate::set::UTILITY_MAX as u32);
        // S59 candidate (`--gather-candidate`, off by default): a longer working by node kind.
        let base = match self.econ_cfg.gather_pct {
            Some(_) => crate::progression::GATHER_SECS_P121A[node.kind as usize % ga::KINDS],
            None => ga::GATHER_SECS,
        };
        let work = secs(base) * 100;
        let r = roll(self.cfg.seed ^ ((id as u64) << 40) ^ (node.x as u32 as u64) << 20 ^ node.y as u32 as u64, tick, P_GATHER);
        let ticks = work / (100 + speed) + (below(mix(r ^ 0x5BED), 100 + speed) < work % (100 + speed)) as u32;
        self.gather_say(id, ga::WORKING, Some(node), ticks.div_ceil(TICK_HZ));
        self.gathering[id as usize].until = tick + ticks;
    }

    /// Each tick: finish the work that is due, drop the work of anyone who walked off or died.
    pub(crate) fn gather_step(&mut self) {
        let tick = self.tick;
        for i in 0..self.gathering.len() {
            let g = self.gathering[i];
            let (true, Some(node)) = (g.state == ga::WORKING, g.node) else { continue };
            let id = i as u32;
            let Some(c) = self.chars.get(i) else { continue };
            if !c.alive() || !c.online || c.pos.dist2(node.pos()) > sq(ga::REACH + ONE / 2) {
                self.gather_say(id, ga::MOVED_AWAY, Some(node), 0);
                continue;
            }
            if tick < g.until {
                continue;
            }
            if node.kind == ga::OBJECTIVE {
                // Set right: it goes, and with the last of them its boss's seal.
                match self.objective_near(node.pos()) {
                    Some((slot, _, _)) => {
                        // Its boss's loot is this character's too, and it counts as support.
                        let boss = self.devices[slot].foe;
                        if !self.helped.contains(&(boss, id)) {
                            self.helped.push((boss, id));
                        }
                        self.support(id, crate::config::SUPPORT_OBJECTIVE);
                        self.devices[slot].live = false;
                        self.gather_say(id, ga::DONE, Some(node), 0);
                    }
                    None => self.gather_say(id, ga::MOVED_AWAY, Some(node), 0),
                }
                continue;
            }
            let (tool, _) = node.tool();
            let Some(tier) = item::best_tool(&c.pack, tool) else {
                self.gather_say(id, ga::NEED_TOOL, Some(node), 0);
                continue;
            };
            let r = roll(self.cfg.seed ^ ((id as u64) << 40) ^ (node.x as u32 as u64) << 20 ^ node.y as u32 as u64, tick, P_GATHER);
            let (thing, n) = ga::roll(node.kind, tier, r);
            // S59 candidate (`--gather-candidate`, off by default): the node kind's yield
            // percent, the fraction rolled for on its own salt; a working still gives one.
            let n = match self.econ_cfg.gather_pct {
                Some(pct) => {
                    let s = n * pct[node.kind as usize % ga::KINDS];
                    (s / 100 + (below(mix(r ^ 0x5959_6A7E), 100) < s % 100) as u32).max(1)
                }
                None => n,
            };
            // The character mode's gathering multiplier and the worn gathering yield
            // (`set::FX_GATHER_YIELD`, Prospector), multiplied, once: one roll for the
            // fraction, so a small bonus is worth its share on average (unbiased); a working
            // always gives one. Only what the node gives: no gold, experience or drops.
            let mode = self.tune.mode_pct(c.soft, crate::tune::M_GATHER);
            let gear = 100 + (c.set_fx[crate::set::FX_GATHER_YIELD] as u32).min(crate::set::UTILITY_MAX as u32);
            let n = if gear == 100 {
                n * mode / 100 + (below(mix(r ^ 0x6A7E), 100) < n * mode % 100) as u32
            } else {
                let scaled = n * mode * gear;
                scaled / 10_000 + (below(mix(r ^ 0x6A7E), 10_000) < scaled % 10_000) as u32
            }
            .max(1);
            let pos = c.pos;
            // Iron ore is the old material: it goes through the stock count and the ledger.
            let given = match item::material_of(thing) {
                Some(k) => {
                    let given = self.chars[i].give_stock(k as usize, n);
                    self.ledger.minted[k as usize] += given as u64;
                    given
                }
                None => item::bank_stack(thing).map_or(0, |sid| item::stack_id_into(&mut self.chars[i].pack, sid, n)),
            };
            if let Some(e) = self.econ_of(id) {
                e.gathered += given as u64;
            }
            // What the pack could not take lies in a bag at the player's feet.
            if given < n {
                match item::material_of(thing) {
                    Some(k) => self.drop_material(id, pos, k, n - given),
                    None => self.drop_item(id, pos, item::with_stack(thing, n - given)),
                }
            }
            self.chars[i].inv_rev += 1;
            self.spent_nodes.insert((id, node.x, node.y), tick + secs(ga::RESPAWN_SECS));
            let g = self.gathering_mut(id);
            *g = Gathering { state: ga::DONE, node: Some(node), item: item::base(thing), count: n, secs: ga::RESPAWN_SECS, rev: g.rev.wrapping_add(1), ..Gathering::default() };
        }
        // Now and then, forget nodes that are back.
        if tick % (TICK_HZ * 60) == 0 {
            self.spent_nodes.retain(|_, ready| *ready > tick);
        }
    }
}
