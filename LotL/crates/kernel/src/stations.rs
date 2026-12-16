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
            ws::OP_FORGE | ws::OP_SCRAP | ws::OP_SMELT | ws::OP_BLUEPRINT => FORGE,
            ws::OP_ENCHANT => ENCHANT,
            ws::OP_CRAFT | ws::OP_TOOL => BENCH,
            ws::OP_BREW | ws::OP_COOK => ALCHEMY,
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
                // S61 candidate (`--recipe-candidate`, off by default): more materials and bars.
                let (cost, bars) = if self.econ_cfg.recipes {
                    let (m, b) = crate::progression::station_upgrade_cost(station, to);
                    (m, Some(b))
                } else {
                    (ws::upgrade_cost(station, to), None)
                };
                if !self.has_materials(id, cost) || !has_ingots(&c.pack, bars) {
                    return;
                }
                self.burn_materials(id, cost);
                burn_ingots(&mut self.chars[i].pack, bars);
                let m = self.workshop_mut(id);
                m.upgrading = Some(station);
                m.done_at = tick + secs(ws::upgrade_secs(to));
                m.rev += 1;
            }
            ws::OP_FORGE => {
                let slot = a as usize;
                let Some(&g) = c.equip.get(slot) else { return };
                let Ok((to, ore)) = ws::forge_plan(g, tier) else { return };
                if self.econ_cfg.upgrade_bars {
                    // S59 candidate (`--upgrade-candidate`, off by default): bars of the
                    // item tier's metal and essence instead of iron ore.
                    let it_tier = item::item(g).map_or(0, |it| it.tier);
                    let bars = Some((crate::progression::upgrade_metal(it_tier), crate::progression::upgrade_bars(it_tier, to)));
                    let essence = crate::progression::upgrade_essence(it_tier, to);
                    if !has_ingots(&c.pack, bars) || c.inv[ESSENCE] < essence {
                        return;
                    }
                    self.burn_materials(id, [0, 0, essence]);
                    burn_ingots(&mut self.chars[i].pack, bars);
                } else {
                    if c.inv[ORE] < ore {
                        return;
                    }
                    self.burn_materials(id, [0, ore, 0]);
                }
                let ch = &mut self.chars[i];
                ch.equip[slot] = item::forge_rarity(g, roll(c.seed ^ g, tick, P_FORGE));
                ch.inv_rev += 1;
                ch.recompute();
            }
            ws::OP_SCRAP => {
                let slot = a as usize;
                let Some(&g) = c.pack.get(slot) else { return };
                let Some(mut back) = ws::scrap_yield(g) else { return };
                // S59 candidate (`--upgrade-candidate`, off by default): the forge's share comes
                // back as the bars its rarity takes under the candidate, not as iron ore.
                let mut bars: Option<(u8, u32)> = None;
                let mut bars2: Option<(u8, u32)> = None;
                if self.econ_cfg.scrap {
                    // S61 candidate (`--scrap-candidate`, off by default): a small share of the
                    // item's own recipe, whichever recipes this world runs.
                    let Some((m, b1, b2)) = self.scrap_recipe(g) else { return };
                    let pct = |n: u32| n * crate::progression::SCRAP_PCT_CANDIDATE / 100;
                    back = m.map(pct);
                    bars = b1.map(|(k, n)| (k, pct(n))).filter(|b| b.1 > 0);
                    bars2 = b2.map(|(k, n)| (k, pct(n))).filter(|b| b.1 > 0);
                    if let (Some(a), Some(b)) = (bars, bars2) {
                        if a.0 == b.0 {
                            bars = Some((a.0, a.1 + b.1));
                            bars2 = None;
                        }
                    }
                } else if self.econ_cfg.upgrade_bars {
                    let Some(it) = item::item(g) else { return };
                    let pct = |n: u32| (n * ws::SCRAP_PCT + 50) / 100;
                    back[1] = pct(ws::bench_cost(it.tier)[1]).max(1);
                    let n = pct((1..=it.mods.rarity).map(|to| crate::progression::upgrade_bars(it.tier, to)).sum());
                    bars = (n > 0).then_some((crate::progression::upgrade_metal(it.tier), n));
                }
                // Only if all of it fits, once the item's slot is free.
                let mut after = c;
                after.pack[slot] = 0;
                if (0..3).any(|k| back[k] > 0 && after.stock_room(k) < back[k]) {
                    return;
                }
                if let Some((metal, n)) = bars {
                    if item::id_room(&after.pack, item::base(item::ingot(metal, 1))) < n {
                        return;
                    }
                    if let Some((m2, n2)) = bars2 {
                        let mut tmp = after.pack;
                        item::stack_id_into(&mut tmp, item::base(item::ingot(metal, 1)), n);
                        if item::id_room(&tmp, item::base(item::ingot(m2, 1))) < n2 {
                            return;
                        }
                    }
                } else if let Some((m2, n2)) = bars2 {
                    if item::id_room(&after.pack, item::base(item::ingot(m2, 1))) < n2 {
                        return;
                    }
                }
                let ch = &mut self.chars[i];
                ch.pack[slot] = 0;
                ch.inv_rev += 1;
                for (metal, n) in [bars, bars2].into_iter().flatten() {
                    item::stack_id_into(&mut ch.pack, item::base(item::ingot(metal, 1)), n);
                }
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
                // S61 candidate (`--recipe-candidate`, off by default): bars of the tier's metal.
                let (cost, ingots) = if self.econ_cfg.recipes {
                    let (m, bars) = crate::progression::bench_cost(b);
                    (m, Some(bars))
                } else {
                    (ws::bench_cost(b), ws::bench_ingots(b))
                };
                if !self.has_materials(id, cost) || !has_ingots(&c.pack, ingots) {
                    return;
                }
                self.burn_materials(id, cost);
                let ch = &mut self.chars[i];
                burn_ingots(&mut ch.pack, ingots);
                // Paying may have freed a slot before the one found.
                let free = ch.pack.iter().position(|&x| x == 0).unwrap_or(free);
                ch.pack[free] = made;
                ch.inv_rev += 1;
                self.legacy_mut(id).made(item::def_id(made));
            }
            ws::OP_TOOL => {
                if a > item::ROD || b >= item::TOOL_TIERS || ws::metal_tier(b) > tier {
                    return;
                }
                let (cost, ingots) = ws::tool_cost(a, b);
                if !self.has_materials(id, cost) || !has_ingots(&c.pack, ingots) {
                    return;
                }
                // Room once it is paid for: a free slot now, or one the payment empties.
                let mut after = c.pack;
                burn_ingots(&mut after, ingots);
                (0..3).for_each(|k| {
                    item::stack_out(&mut after, k as u8, cost[k]);
                });
                if !after.contains(&0) {
                    return;
                }
                self.burn_materials(id, cost);
                let ch = &mut self.chars[i];
                burn_ingots(&mut ch.pack, ingots);
                if let Some(free) = ch.pack.iter().position(|&x| x == 0) {
                    ch.pack[free] = item::tool(a, b);
                }
                ch.inv_rev += 1;
                self.legacy_mut(id).made(item::def_id(item::tool(a, b)));
            }
            ws::OP_SMELT => {
                if a as usize >= item::METALS || ws::metal_tier(a) > tier {
                    return;
                }
                let n = (b as u32).min(ws::smelt_most(&c.pack, a));
                if n == 0 {
                    return;
                }
                // Ore out first, so its slot can take the ingots; what still does not fit is
                // not smelted.
                let ingot = item::base(item::ingot(a, 1));
                let mut after = c.pack;
                let ore = item::ore(a, 1);
                let take = |pack: &mut [Gear], n: u32| {
                    if let Some(sid) = item::bank_stack(ore) {
                        item::id_out(pack, sid, n * ws::SMELT_ORE);
                    }
                    item::id_out(pack, item::base(item::resource(item::RES_COAL, 1)), n * ws::smelt_coal(a));
                };
                take(&mut after, n);
                if item::id_room(&after, ingot) < n {
                    return;
                }
                if a == 1 {
                    // Iron ore is the old material: through the stock count and the ledger.
                    self.burn_materials(id, [0, n * ws::SMELT_ORE, 0]);
                    let ch = &mut self.chars[i];
                    item::id_out(&mut ch.pack, item::base(item::resource(item::RES_COAL, 1)), n * ws::smelt_coal(a));
                } else {
                    take(&mut self.chars[i].pack, n);
                }
                let ch = &mut self.chars[i];
                item::stack_id_into(&mut ch.pack, ingot, n);
                ch.inv_rev += 1;
                self.legacy_mut(id).made_n(item::def_id(item::ingot(a, 1)), n);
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
                self.legacy_mut(id).made_n(item::def_id(item::consumable(brew.kind)), n);
            }
            ws::OP_BLUEPRINT => {
                let content = self.content.clone();
                let Some(bp) = content.blueprints.get(a as usize).filter(|r| r.tier <= tier) else { return };
                // Known to the account: its record holds the kills.
                if !bp.known(&self.legacy(id)) {
                    return;
                }
                let ingot = item::base(item::ingot(bp.metal, 1));
                // S61 candidate (`--recipe-candidate`, off by default): more ingots and essence.
                let (bp_ingots, bp_essence) = if self.econ_cfg.recipes {
                    (bp.ingots as u32 * crate::progression::BLUEPRINT_INGOTS_X, bp.essence as u32 * crate::progression::BLUEPRINT_ESSENCE_X)
                } else {
                    (bp.ingots as u32, bp.essence as u32)
                };
                let part = bp.component.and_then(|d| c.pack.iter().position(|&g| g != 0 && item::stack_count(g) <= 1 && item::def_id(g) == d));
                if item::id_total(&c.pack, ingot) < bp_ingots || !self.has_materials(id, [0, 0, bp_essence]) || bp.component.is_some() && part.is_none() {
                    return;
                }
                // What it burns leaves the pack first, so the room that makes counts.
                let mut pack = c.pack;
                item::id_out(&mut pack, ingot, bp_ingots);
                if let Some(p) = part {
                    pack[p] = 0;
                }
                if !pack.iter().any(|&g| g == 0) {
                    return;
                }
                // The essence is a stack in the pack too: burn it, then work on what is left.
                self.burn_materials(id, [0, 0, bp_essence]);
                let ch = &mut self.chars[i];
                item::id_out(&mut ch.pack, ingot, bp_ingots);
                if let Some(p) = part {
                    ch.pack[p] = 0;
                }
                let Some(free) = ch.pack.iter().position(|&g| g == 0) else { return };
                ch.pack[free] = item::def_gear(bp.def);
                ch.inv_rev += 1;
                self.legacy_mut(id).made(bp.def);
            }
            ws::OP_COOK => {
                let Some(cook) = ws::COOKS.get(a as usize).filter(|r| r.tier <= tier) else { return };
                let n = (b as u32).clamp(1, 10);
                let cost = [cook.herbs * n, 0, cook.essence * n];
                if !cook.held(&c.pack, n) || !self.has_materials(id, cost) {
                    return;
                }
                // The fish come out first, so the room they leave counts.
                let food = item::base(item::food(cook.food, 1));
                let mut pack = c.pack;
                cook.take(&mut pack, n);
                if item::id_room(&pack, food) < n {
                    return;
                }
                // Herbs and essence are stacks in the pack too: burn them, then work on what
                // is left (writing the copy back would have put them back).
                self.burn_materials(id, cost);
                let ch = &mut self.chars[i];
                cook.take(&mut ch.pack, n);
                item::stack_id_into(&mut ch.pack, food, n);
                ch.inv_rev += 1;
                self.legacy_mut(id).made_n(item::def_id(item::food(cook.food, 1)), n);
            }
            _ => {}
        }
    }
}

/// Does this pack hold the ingots a recipe asks for?
impl World {
    /// What `g` took to make, under this world's recipes (S61, `--scrap-candidate`): kill
    /// materials, and up to two kinds of bars: its making (its blueprint if it is an Untiered
    /// piece with one, else its workbench recipe) and the forge path its rarity took.
    pub fn scrap_recipe(&self, g: Gear) -> Option<(ws::Cost, Option<(u8, u32)>, Option<(u8, u32)>)> {
        let it = item::item(g).filter(|it| it.slot <= item::RING)?;
        let def = item::def_id(g);
        let cfg = self.econ_cfg;
        let (mut m, made_bars) = if let Some(bp) = self.content.blueprints.iter().find(|b| b.def == def) {
            let (ing, ess) = if cfg.recipes {
                (bp.ingots as u32 * crate::progression::BLUEPRINT_INGOTS_X, bp.essence as u32 * crate::progression::BLUEPRINT_ESSENCE_X)
            } else {
                (bp.ingots as u32, bp.essence as u32)
            };
            ([0, 0, ess], Some((bp.metal, ing)))
        } else if cfg.recipes {
            let (m, b) = crate::progression::bench_cost(it.tier);
            (m, Some(b))
        } else {
            (ws::bench_cost(it.tier), ws::bench_ingots(it.tier))
        };
        let forge_bars = if cfg.upgrade_bars {
            let n: u32 = (1..=it.mods.rarity).map(|to| crate::progression::upgrade_bars(it.tier, to)).sum();
            m[2] += (1..=it.mods.rarity).map(|to| crate::progression::upgrade_essence(it.tier, to)).sum::<u32>();
            (n > 0).then_some((crate::progression::upgrade_metal(it.tier), n))
        } else {
            m[1] += (1..=it.mods.rarity).map(|r| ws::forge_ore(it.tier, r)).sum::<u32>();
            None
        };
        Some((m, made_bars, forge_bars))
    }
}

fn has_ingots(pack: &[Gear], ingots: Option<(u8, u32)>) -> bool {
    ingots.is_none_or(|(metal, n)| item::id_total(pack, item::base(item::ingot(metal, 1))) >= n)
}

fn burn_ingots(pack: &mut [Gear], ingots: Option<(u8, u32)>) {
    if let Some((metal, n)) = ingots {
        item::id_out(pack, item::base(item::ingot(metal, 1)), n);
    }
}
