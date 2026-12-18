//! Ore veins and fishing spots (see `lw_shared::gather`): who is working which node, and what
//! each node has left (GATH-011: finite nodes shared by everyone, saved with the world).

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
    /// Seconds for the client: a piece's length (an objective's whole length).
    pub secs: u32,
    /// Ticks the piece being worked takes in all (for the client's bar).
    pub piece: u32,
    /// What the node holds in all and has left (GATH-011).
    pub cap: u32,
    pub left: u32,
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
        let u16_of = |v: u32| v.min(u16::MAX as u32) as u16;
        (g.rev, View { state: g.state, kind: n.kind, x: n.x, y: n.y, secs: u16_of(g.secs), item: g.item, count: u16_of(g.count), left: u16_of(g.left), cap: u16_of(g.cap) })
    }

    /// The realm seed a node's tile belongs to (0 if none): with its tile, the key of what it
    /// has left in `nodes_taken`.
    fn node_key(&self, node: &Node) -> (u64, i32, i32) {
        let seed = self.terrain.realm_of_tile(node.x, node.y).map_or(0, |k| self.terrain.realm_seeds[k]);
        (seed, node.x, node.y)
    }

    /// What a node holds in all and has left (GATH-011).
    pub fn node_left(&self, node: &Node) -> (u32, u32) {
        let key = self.node_key(node);
        let cap = ga::capacity(node.kind, self.econ_cfg.gather_pct.as_ref(), ga::node_hash(key.0, node));
        (cap, cap.saturating_sub(self.nodes_taken.get(&key).copied().unwrap_or(0) as u32))
    }

    /// Ticks one piece takes this character at this node: `gather::piece_ticks` cut by
    /// gathering speed (`set::FX_GATHER_SPEED`, Prospector: 100 / (100 + speed) as long), the
    /// fraction of a tick rolled for so small bonuses count on average.
    fn piece_ticks(&self, id: u32, node: &Node, r: u64) -> u32 {
        let c = &self.chars[id as usize];
        let speed = (c.set_fx[crate::set::FX_GATHER_SPEED] as u32).min(crate::set::UTILITY_MAX as u32);
        // S59 candidate (`--gather-candidate`): a longer working by node kind.
        let base = match self.econ_cfg.gather_pct {
            Some(_) => crate::progression::GATHER_SECS_P121A[node.kind as usize % ga::KINDS],
            None => ga::GATHER_SECS,
        };
        let work = ga::piece_ticks(node.kind, base, self.econ_cfg.gather_pct.as_ref(), TICK_HZ) * 100;
        (work / (100 + speed) + (below(mix(r ^ 0x5BED), 100 + speed) < work % (100 + speed)) as u32).max(1)
    }

    fn gather_roll(&self, id: u32, node: &Node) -> u64 {
        roll(self.cfg.seed ^ ((id as u64) << 40) ^ (node.x as u32 as u64) << 20 ^ node.y as u32 as u64, self.tick, P_GATHER)
    }

    /// F by a node: start working it, if the character has the tool, the node has something
    /// left and the pack could take a piece.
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
        let (cap, left) = self.node_left(&node);
        if item::best_tool(&c.pack, tool).is_none_or(|t| t < tier) {
            self.gather_say(id, ga::NEED_TOOL, Some(node), 0);
            return self.gather_node(id, cap, left);
        }
        if left == 0 {
            self.gather_say(id, ga::SPENT, Some(node), 0);
            return self.gather_node(id, cap, 0);
        }
        if !self.gather_room(id, &node, tier) {
            self.gather_say(id, ga::PACK_FULL, Some(node), 0);
            return self.gather_node(id, cap, left);
        }
        let r = self.gather_roll(id, &node);
        let ticks = self.piece_ticks(id, &node, r);
        self.gather_say(id, ga::WORKING, Some(node), ticks.div_ceil(TICK_HZ));
        self.gather_node(id, cap, left);
        let g = &mut self.gathering[id as usize];
        (g.until, g.piece) = (self.tick + ticks, ticks);
    }

    /// Room in the pack for one more piece: a free slot, or a stack of it with room.
    fn gather_room(&self, id: u32, node: &Node, tier: u8) -> bool {
        let c = &self.chars[id as usize];
        let (thing, _) = ga::roll(node.kind, tier, 0);
        c.pack.contains(&0) || (node.kind != ga::FISHING_SPOT && item::bank_stack(thing).is_some_and(|sid| item::id_room(&c.pack, sid) > 0))
    }

    fn gather_node(&mut self, id: u32, cap: u32, left: u32) {
        let g = self.gathering_mut(id);
        (g.cap, g.left) = (cap, left);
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
            let (cap, left) = self.node_left(&node);
            if left == 0 {
                // Someone else took the last piece first.
                self.gather_say(id, ga::SPENT, Some(node), 0);
                self.gather_node(id, cap, 0);
                continue;
            }
            if !self.gather_room(id, &node, tier) {
                self.gather_say(id, ga::PACK_FULL, Some(node), 0);
                self.gather_node(id, cap, left);
                continue;
            }
            // One piece: what it is comes from the node's kind and the tool; the character
            // mode's gathering multiplier and the worn gathering yield (`set::FX_GATHER_YIELD`,
            // Prospector), multiplied, can make it more, one roll for the fraction so a small
            // bonus is worth its share on average. The node loses one piece either way. Only what
            // the node gives: no gold, experience or drops.
            let r = self.gather_roll(id, &node);
            let (thing, _) = ga::roll(node.kind, tier, r);
            let mode = self.tune.mode_pct(c.soft, crate::tune::M_GATHER);
            let gear = 100 + (c.set_fx[crate::set::FX_GATHER_YIELD] as u32).min(crate::set::UTILITY_MAX as u32);
            let scaled = mode * gear;
            let n = (scaled / 10_000 + (below(mix(r ^ 0x6A7E), 10_000) < scaled % 10_000) as u32).max(1);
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
            // A bonus piece the pack could not take lies in a bag at the player's feet.
            if given < n {
                match item::material_of(thing) {
                    Some(k) => self.drop_material(id, pos, k, n - given),
                    None => self.drop_item(id, pos, item::with_stack(thing, n - given)),
                }
            }
            self.chars[i].inv_rev += 1;
            let key = self.node_key(&node);
            *self.nodes_taken.entry(key).or_insert(0) += 1;
            self.nodes_rev = self.nodes_rev.wrapping_add(1);
            let left = left - 1;
            let ticks = self.piece_ticks(id, &node, mix(r ^ 0x9E3C));
            let g = self.gathering_mut(id);
            let had = g.count;
            *g = Gathering { state: if left == 0 { ga::DONE } else { ga::WORKING }, node: Some(node), item: item::base(thing), count: had + n, secs: ticks.div_ceil(TICK_HZ), until: tick + ticks, piece: ticks, cap, left, rev: g.rev.wrapping_add(1) };
        }
        // Now and then, forget the nodes of realms that have been rebuilt.
        if tick % (TICK_HZ * 60) == 0 {
            let seeds = self.terrain.realm_seeds;
            self.nodes_taken.retain(|k, _| seeds.contains(&k.0));
        }
    }
}

impl World {
    /// What the world's nodes have given, for its save: `seed (hex)\tx\ty\ttaken` a line.
    pub fn nodes_text(&self) -> String {
        self.nodes_taken.iter().map(|(&(seed, x, y), &n)| format!("{seed:x}\t{x}\t{y}\t{n}\n")).collect()
    }

    /// The saved nodes back, keeping only those of realms that still stand (a rebuilt realm has
    /// new nodes).
    pub fn restore_nodes(&mut self, text: &str) {
        for l in text.lines() {
            let f: Vec<&str> = l.split('\t').collect();
            let [seed, x, y, n] = f[..] else { continue };
            if let (Ok(seed), Ok(x), Ok(y), Ok(n)) = (u64::from_str_radix(seed.trim(), 16), x.trim().parse::<i32>(), y.trim().parse::<i32>(), n.trim().parse::<u16>()) {
                if self.terrain.realm_seeds.contains(&seed) {
                    self.nodes_taken.insert((seed, x, y), n);
                }
            }
        }
    }
}
