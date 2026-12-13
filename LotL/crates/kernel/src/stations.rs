//! The hideout's crafting stations: tier upgrades that take time, and the jobs each station
//! does. The rules and prices are shared with the client in `lw_shared::workshop`; this is
//! the authority that checks where a player stands and what they hold, and rolls results.

use super::*;
use crate::workshop::{self as ws, Workshop, ALCHEMY, BENCH, ENCHANT, FORGE, STATIONS};

// Roll purposes, apart from every other kind of decision.
const P_FORGE: u32 = 1800;
const P_ENCHANT: u32 = 1801;

impl World {
    /// A character's stations (every one at tier 1 if it never upgraded any).
    pub fn workshop(&self, id: u32) -> Workshop {
        self.workshops.get(id as usize).copied().unwrap_or_default()
    }

    fn workshop_mut(&mut self, id: u32) -> &mut Workshop {
        if self.workshops.len() <= id as usize {
            self.workshops.resize(id as usize + 1, Workshop::default());
        }
        &mut self.workshops[id as usize]
    }

    /// Whole seconds until a character's station upgrade is done (0 with none).
    pub fn workshop_secs(&self, id: u32) -> u32 {
        let w = self.workshop(id);
        if w.upgrading.is_none() { 0 } else { w.done_at.saturating_sub(self.tick).div_ceil(TICK_HZ) }
    }

    /// Put a saved character's stations back; an upgrade keeps the time it had left.
    pub fn restore_workshop(&mut self, id: u32, mut w: Workshop, secs_left: u32) {
        w.done_at = self.tick + secs(secs_left);
        w.rev += 1;
        *self.workshop_mut(id) = w;
    }

    /// Stations are the account's, like pets: the character that plays gets the best of each,
    /// and an upgrade under way goes with them.
    pub fn move_workshop(&mut self, from: u32, to: u32) {
        if from == to || self.workshop(from).is_plain() {
            return;
        }
        let src = std::mem::take(self.workshop_mut(from));
        let dst = self.workshop_mut(to);
        for s in 0..STATIONS {
            dst.tiers[s] = dst.tiers[s].max(src.tiers[s]);
        }
        if let (None, Some(s)) = (dst.upgrading, src.upgrading) {
            if dst.tiers[s as usize] < ws::MAX_TIER {
                dst.upgrading = Some(s);
                dst.done_at = src.done_at;
            }
        }
        dst.rev += 1;
        self.workshop_mut(from).rev = src.rev + 1;
    }

    /// Once a tick: upgrades that are done.
    pub(super) fn workshops_step(&mut self) {
        let tick = self.tick;
        for w in self.workshops.iter_mut() {
            if let Some(s) = w.upgrading.filter(|_| tick >= w.done_at) {
                w.tiers[s as usize] = (w.tiers[s as usize] + 1).min(ws::MAX_TIER);
                w.upgrading = None;
                w.rev += 1;
            }
        }
    }

    /// Has the character these materials (herb, ore, essence)?
    fn has_materials(&self, id: u32, cost: ws::Cost) -> bool {
        let c = &self.chars[id as usize];
        cost.iter().enumerate().all(|(k, &n)| c.inv[k] >= n)
    }

    /// Use materials up (they leave the economy).
    fn burn_materials(&mut self, id: u32, cost: ws::Cost) {
        for (k, &n) in cost.iter().enumerate() {
            if n > 0 {
                let taken = self.chars[id as usize].take_stock(k, n);
                self.ledger.burned[k] += taken as u64;
            }
        }
    }

    pub(super) fn workshop_command(&mut self, id: u32, op: u8, a: u8, b: u8) {
        let i = id as usize;
        let tick = self.tick;
        let c = self.chars[i];
        // Only in the hideout, at the station the request is for, and not while it is being
        // upgraded.
        let Some(at) = ws::near(&self.terrain, c.pos).filter(|_| c.alive()) else { return };
        let w = self.workshop(id);
        let station = match op {
            ws::OP_UPGRADE => a,
            ws::OP_FORGE | ws::OP_SCRAP => FORGE,
            ws::OP_ENCHANT => ENCHANT,
            ws::OP_CRAFT => BENCH,
            ws::OP_BREW => ALCHEMY,
            _ => return,
        };
        if station != at || w.upgrading == Some(station) {
            return;
        }
        let tier = w.tier(station);
        match op {
            ws::OP_UPGRADE => {
                let to = tier + 1;
                if w.upgrading.is_some() || to > ws::MAX_TIER {
                    return;
                }
                let cost = ws::upgrade_cost(station, to);
                if !self.has_materials(id, cost) {
                    return;
                }
                self.burn_materials(id, cost);
                let m = self.workshop_mut(id);
                m.upgrading = Some(station);
                m.done_at = tick + secs(ws::upgrade_secs(to));
                m.rev += 1;
            }
            ws::OP_FORGE => {
                let slot = a as usize;
                let Some(&g) = c.equip.get(slot) else { return };
                let Ok((_, ore)) = ws::forge_plan(g, tier) else { return };
                if c.inv[ORE] < ore {
                    return;
                }
                self.burn_materials(id, [0, ore, 0]);
                let ch = &mut self.chars[i];
                ch.equip[slot] = item::forge_rarity(g, roll(c.seed ^ g, tick, P_FORGE));
                ch.inv_rev += 1;
                ch.recompute();
            }
            ws::OP_SCRAP => {
                let slot = a as usize;
                let Some(&g) = c.pack.get(slot) else { return };
                let Some(back) = ws::scrap_yield(g) else { return };
                // Only if all of it fits, once the item's slot is free.
                let mut after = c;
                after.pack[slot] = 0;
                if (0..3).any(|k| back[k] > 0 && after.stock_room(k) < back[k]) {
                    return;
                }
                let ch = &mut self.chars[i];
                ch.pack[slot] = 0;
                ch.inv_rev += 1;
                for (k, &n) in back.iter().enumerate() {
                    let given = ch.give_stock(k, n);
                    self.ledger.minted[k] += given as u64;
                }
            }
            ws::OP_ENCHANT => {
                let slot = a as usize;
                let Some(it) = c.equip.get(slot).and_then(|&g| item::item(g)) else { return };
                if it.slot > item::RING || it.mods.rarity == 0 {
                    return;
                }
                if b == 0 {
                    let fee = ws::enchant_gold(it.tier);
                    let ch = &mut self.chars[i];
                    if !ch.pay(fee) {
                        return;
                    }
                    self.ledger.gold_burned += fee;
                } else {
                    let essence = ws::enchant_essence(it.tier, it.mods.rarity);
                    if c.inv[ESSENCE] < essence {
                        return;
                    }
                    self.burn_materials(id, [0, 0, essence]);
                }
                let ch = &mut self.chars[i];
                ch.equip[slot] = item::reroll_luck(c.equip[slot], ws::enchant_luck(tier), roll(c.seed ^ c.equip[slot], tick, P_ENCHANT));
                ch.inv_rev += 1;
                ch.recompute();
            }
            ws::OP_CRAFT => {
                if b > ws::bench_cap(tier) {
                    return;
                }
                let (Some(made), Some(free)) = (ws::bench_item(c.class, a, b), c.pack.iter().position(|&x| x == 0)) else { return };
                let cost = ws::bench_cost(b);
                if !self.has_materials(id, cost) {
                    return;
                }
                self.burn_materials(id, cost);
                let ch = &mut self.chars[i];
                ch.pack[free] = made;
                ch.inv_rev += 1;
            }
            ws::OP_BREW => {
                let Some(brew) = ws::BREWS.get(a as usize).filter(|r| r.tier <= tier) else { return };
                let room = c.quick_room(brew.kind) + c.pack.iter().filter(|&&x| x == 0).count() as u32;
                let n = (b as u32).clamp(1, 10).min(room);
                let cost = [brew.herbs * n, 0, brew.essence * n];
                if n == 0 || !self.has_materials(id, cost) {
                    return;
                }
                self.burn_materials(id, cost);
                let ch = &mut self.chars[i];
                if brew.kind == 0 {
                    let minted = give_potions(ch, n);
                    self.ledger.minted[POTION] += minted as u64;
                } else {
                    let placed = ch.quick_give(brew.kind, n);
                    for _ in placed..n {
                        if let Some(free) = ch.pack.iter().position(|&x| x == 0) {
                            ch.pack[free] = item::consumable(brew.kind);
                        }
                    }
                    ch.inv_rev += 1;
                }
            }
            _ => {}
        }
    }
}
