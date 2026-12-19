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

    /// Use materials up (they leave the economy).
    fn burn_materials(&mut self, id: u32, cost: ws::Cost) {
        for (k, &n) in cost.iter().enumerate() {
            if n > 0 {
                let taken = self.chars[id as usize].take_stock(k, n);
                self.ledger.burned[k] += taken as u64;
            }
        }
    }

    /// Scrap the gear in pack slot `slot` of character `id` at the forge (`ws::OP_SCRAP`, and
    /// each slot of `ws::OP_SCRAP_MANY`). Whether it was scrapped: only if all it gives back fits.
    fn scrap_one(&mut self, id: u32, slot: usize) -> bool {
        let i = id as usize;
        let c = self.chars[i];
        let Some(&g) = c.pack.get(slot) else { return false };
        // S59/S61 candidates (off by default): bars for the forge's share
        // (`--upgrade-candidate`), a small share of the item's own recipe
        // (`--scrap-candidate`); `EconConfig::scrap_back`, which the client shows too.
        let content = self.content.clone();
        let Some((back, [bars, bars2])) = self.econ_cfg.scrap_back(g, &content.blueprints) else { return false };
        // Only if all of it fits, once the item's slot is free.
        let mut after = c;
        after.pack[slot] = 0;
        if (0..3).any(|k| back[k] > 0 && after.stock_room(k) < back[k]) {
            return false;
        }
        if let Some((metal, n)) = bars {
            if item::id_room(&after.pack, item::base(item::ingot(metal, 1))) < n {
                return false;
            }
            if let Some((m2, n2)) = bars2 {
                let mut tmp = after.pack;
                item::stack_id_into(&mut tmp, item::base(item::ingot(metal, 1)), n);
                if item::id_room(&tmp, item::base(item::ingot(m2, 1))) < n2 {
                    return false;
                }
            }
        } else if let Some((m2, n2)) = bars2 {
            if item::id_room(&after.pack, item::base(item::ingot(m2, 1))) < n2 {
                return false;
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
        true
    }

    /// A station job; a refused one tells the player why (QA-02, `town::REFUSE_*`).
    pub(super) fn workshop_command(&mut self, id: u32, op: u8, a: u8, b: u8) {
        if let Err(why) = self.workshop_job(id, op, a, b) {
            self.refuse(id as usize, why);
        }
    }

    /// The first thing a cost asks for that the character lacks: kill materials, then bars.
    fn short_of(&self, id: u32, cost: ws::Cost, bars: Option<(u8, u32)>) -> Result<(), u8> {
        let c = &self.chars[id as usize];
        if let Some(k) = (0..3).find(|&k| c.inv[k] < cost[k]) {
            return Err(town::short_material(k));
        }
        match bars {
            Some((metal, _)) if !has_ingots(&c.pack, bars) => Err(town::short_resource(item::RES_INGOT + metal)),
            _ => Ok(()),
        }
    }

    fn workshop_job(&mut self, id: u32, op: u8, a: u8, b: u8) -> Result<(), u8> {
        use crate::town::{REFUSE_BUSY, REFUSE_MAXED, REFUSE_NOTHING, REFUSE_NOT_FOR, REFUSE_NOT_HERE, REFUSE_NO_GOLD, REFUSE_NO_PART, REFUSE_PACK_FULL, REFUSE_TIER, REFUSE_UNKNOWN};
        let i = id as usize;
        let tick = self.tick;
        let c = self.chars[i];
        // Only in the hideout, at the station the request is for, and not while it is being
        // upgraded.
        let Some(at) = ws::near(&self.terrain, c.pos).filter(|_| c.alive()) else { return Err(REFUSE_NOT_HERE) };
        let w = self.workshop(id);
        let station = match op {
            ws::OP_UPGRADE => a,
            ws::OP_FORGE | ws::OP_SCRAP | ws::OP_SCRAP_MANY | ws::OP_SMELT | ws::OP_BLUEPRINT => FORGE,
            ws::OP_ENCHANT => ENCHANT,
            ws::OP_CRAFT | ws::OP_TOOL => BENCH,
            ws::OP_BREW | ws::OP_COOK => ALCHEMY,
            _ => return Err(REFUSE_NOT_FOR),
        };
        if station != at {
            return Err(REFUSE_NOT_HERE);
        }
        if w.upgrading == Some(station) {
            return Err(REFUSE_BUSY);
        }
        let tier = w.tier(station);
        match op {
            ws::OP_UPGRADE => {
                let to = tier + 1;
                if w.upgrading.is_some() {
                    return Err(REFUSE_BUSY);
                }
                if to > ws::MAX_TIER {
                    return Err(REFUSE_MAXED);
                }
                // S61 candidate (`--recipe-candidate`, off by default): more materials and bars.
                let (cost, bars) = self.econ_cfg.station(station, to);
                self.short_of(id, cost, bars)?;
                self.burn_materials(id, cost);
                burn_ingots(&mut self.chars[i].pack, bars);
                let m = self.workshop_mut(id);
                m.upgrading = Some(station);
                m.done_at = tick + secs(ws::upgrade_secs(to));
                m.rev += 1;
            }
            ws::OP_FORGE => {
                let slot = a as usize;
                let Some(&g) = c.equip.get(slot).filter(|&&g| g != 0) else { return Err(REFUSE_NOT_FOR) };
                // S59 candidate (`--upgrade-candidate`, off by default): bars of the item tier's
                // metal and essence instead of iron ore (`EconConfig::forge_cost`).
                let Ok((_, cost, bars)) = self.econ_cfg.forge_cost(g, tier) else { return Err(REFUSE_NOT_FOR) };
                // REV-010 candidate (`--divine-catalyst`, off): the Divine step takes a catalyst.
                let catalyst = item::base(item::resource(item::RES_CATALYST, 1));
                let cats = self.econ_cfg.forge_catalysts(g);
                self.short_of(id, cost, bars)?;
                if item::id_total(&c.pack, catalyst) < cats {
                    return Err(town::short_resource(item::RES_CATALYST));
                }
                self.burn_materials(id, cost);
                burn_ingots(&mut self.chars[i].pack, bars);
                item::id_out(&mut self.chars[i].pack, catalyst, cats);
                let ch = &mut self.chars[i];
                ch.equip[slot] = item::forge_rarity(g, roll(c.seed ^ g, tick, P_FORGE));
                ch.inv_rev += 1;
                ch.recompute();
            }
            ws::OP_SCRAP => {
                if !self.scrap_one(id, a as usize) {
                    return Err(REFUSE_NOT_FOR);
                }
            }
            // Several at once (Austin 2026-12-18): `a` picks eight pack slots (`a` x 8 on), `b`
            // is which of them. The client sends up to three of these for a 20-slot pack.
            ws::OP_SCRAP_MANY => {
                let mut any = false;
                for k in 0..8usize {
                    if b & 1 << k != 0 {
                        any |= self.scrap_one(id, a as usize * 8 + k);
                    }
                }
                if !any {
                    return Err(REFUSE_NOTHING);
                }
            }
            ws::OP_ENCHANT => {
                let slot = a as usize;
                let Some(it) = c.equip.get(slot).and_then(|&g| item::item(g)) else { return Err(REFUSE_NOT_FOR) };
                if it.slot > item::RING || it.mods.rarity == 0 {
                    return Err(REFUSE_NOT_FOR);
                }
                if b == 0 {
                    let fee = ws::enchant_gold(it.tier);
                    let ch = &mut self.chars[i];
                    if !ch.pay(fee) {
                        return Err(REFUSE_NO_GOLD);
                    }
                    self.burn_gold(crate::world::econ::B_STATIONS, fee);
                } else {
                    let essence = ws::enchant_essence(it.tier, it.mods.rarity);
                    if c.inv[ESSENCE] < essence {
                        return Err(town::short_material(ESSENCE));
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
                    return Err(REFUSE_TIER);
                }
                let Some(made) = ws::bench_item(c.class, a, b) else { return Err(REFUSE_NOT_FOR) };
                let Some(free) = c.pack.iter().position(|&x| x == 0) else { return Err(REFUSE_PACK_FULL) };
                // The bench makes the highest piece a class has up to tier `b` (abilities stop at
                // T8); it is paid at the tier of what it makes, never of what was asked for
                // (REV-102: a T9/T10 ability request charged T9/T10 and gave the T8 ability).
                let b = item::item(made).map_or(b, |it| it.tier.min(b));
                // S61 candidate (`--recipe-candidate`, off by default): bars of the tier's metal.
                let (cost, ingots) = self.econ_cfg.bench(b);
                self.short_of(id, cost, ingots)?;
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
                if a > item::ROD || b >= item::TOOL_TIERS {
                    return Err(REFUSE_NOT_FOR);
                }
                if ws::metal_tier(b) > tier {
                    return Err(REFUSE_TIER);
                }
                let (cost, ingots) = self.econ_cfg.tool(a, b);
                self.short_of(id, cost, ingots)?;
                // Room once it is paid for: a free slot now, or one the payment empties.
                let mut after = c.pack;
                burn_ingots(&mut after, ingots);
                (0..3).for_each(|k| {
                    item::stack_out(&mut after, k as u8, cost[k]);
                });
                if !after.contains(&0) {
                    return Err(REFUSE_PACK_FULL);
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
                if a as usize >= item::METALS {
                    return Err(REFUSE_NOT_FOR);
                }
                if ws::metal_tier(a) > tier {
                    return Err(REFUSE_TIER);
                }
                let n = (b as u32).min(ws::smelt_most(&c.pack, a));
                if n == 0 {
                    // Short of ore, or else of coal.
                    let ore = item::bank_stack(item::ore(a, 1)).map_or(0, |sid| item::id_total(&c.pack, sid));
                    return Err(if ore < ws::SMELT_ORE {
                        if a == 1 { town::short_material(ORE) } else { town::short_resource(if a == 0 { 0 } else { a - 1 }) }
                    } else {
                        town::short_resource(item::RES_COAL)
                    });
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
                    return Err(REFUSE_PACK_FULL);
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
                let Some(brew) = ws::BREWS.get(a as usize) else { return Err(REFUSE_NOT_FOR) };
                if brew.tier > tier {
                    return Err(REFUSE_TIER);
                }
                let room = c.quick_room(brew.kind) + c.pack.iter().filter(|&&x| x == 0).count() as u32;
                let n = (b as u32).clamp(1, 10).min(room);
                let cost = [brew.herbs * n, 0, brew.essence * n];
                if n == 0 {
                    return Err(REFUSE_PACK_FULL);
                }
                self.short_of(id, cost, None)?;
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
                // A candidate's blueprint (`--older-dungeon-loot`, off) does not exist with its flag off.
                let Some(bp) = content.blueprints.get(a as usize).filter(|r| self.econ_cfg.blueprint_on(r)) else { return Err(REFUSE_NOT_FOR) };
                if bp.tier > tier {
                    return Err(REFUSE_TIER);
                }
                // REV-019 candidate (`--ut-rare`): the blueprint uses up a copy of its plan, and
                // holding one is as good as knowing it.
                let plan_code = item::plan(a).filter(|_| self.econ_cfg.blueprint_takes_plan());
                let plan_at = plan_code.and_then(|p| c.pack.iter().position(|&g| g != 0 && item::def_id(g) == item::def_id(p)));
                if plan_code.is_some() && plan_at.is_none() {
                    return Err(REFUSE_UNKNOWN);
                }
                // Known to the account: its record holds the kills.
                if !bp.known(&self.legacy(id)) && plan_at.is_none() {
                    return Err(REFUSE_UNKNOWN);
                }
                let ingot = item::base(item::ingot(bp.metal, 1));
                // S61 candidate (`--recipe-candidate`, off by default): more ingots and essence.
                let (bp_ingots, bp_essence) = self.econ_cfg.blueprint(bp);
                let part = bp.component.and_then(|d| c.pack.iter().position(|&g| g != 0 && item::stack_count(g) <= 1 && item::def_id(g) == d));
                if item::id_total(&c.pack, ingot) < bp_ingots {
                    return Err(town::short_resource(item::RES_INGOT + bp.metal));
                }
                self.short_of(id, [0, 0, bp_essence], None)?;
                if bp.component.is_some() && part.is_none() {
                    return Err(REFUSE_NO_PART);
                }
                // What it burns leaves the pack first, so the room that makes counts.
                let mut pack = c.pack;
                item::id_out(&mut pack, ingot, bp_ingots);
                if let Some(p) = plan_at {
                    pack[p] = 0;
                }
                if let Some(p) = part {
                    pack[p] = 0;
                }
                if !pack.iter().any(|&g| g == 0) {
                    return Err(REFUSE_PACK_FULL);
                }
                // The essence is a stack in the pack too: burn it, then work on what is left.
                self.burn_materials(id, [0, 0, bp_essence]);
                let ch = &mut self.chars[i];
                item::id_out(&mut ch.pack, ingot, bp_ingots);
                if let Some(p) = plan_at {
                    ch.pack[p] = 0;
                }
                if let Some(p) = part {
                    ch.pack[p] = 0;
                }
                let Some(free) = ch.pack.iter().position(|&g| g == 0) else { return Err(REFUSE_PACK_FULL) };
                ch.pack[free] = item::def_gear(bp.def);
                ch.inv_rev += 1;
                self.legacy_mut(id).made(bp.def);
            }
            ws::OP_COOK => {
                let Some(cook) = ws::COOKS.get(a as usize) else { return Err(REFUSE_NOT_FOR) };
                if cook.tier > tier {
                    return Err(REFUSE_TIER);
                }
                let n = (b as u32).clamp(1, 10);
                let cost = [cook.herbs * n, 0, cook.essence * n];
                if let Some((k, _)) = cook.takes().find(|&(k, each)| item::id_total(&c.pack, item::base(item::resource(k, 1))) < each * n) {
                    return Err(town::short_resource(k));
                }
                self.short_of(id, cost, None)?;
                // The fish come out first, so the room they leave counts.
                let food = item::base(item::food(cook.food, 1));
                let mut pack = c.pack;
                cook.take(&mut pack, n);
                if item::id_room(&pack, food) < n {
                    return Err(REFUSE_PACK_FULL);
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
        Ok(())
    }
}

/// Does this pack hold the ingots a recipe asks for?
impl World {
    /// What `g` took to make, under this world's recipes (S61, `--scrap-candidate`): kill
    /// materials, and up to two kinds of bars: its making (its blueprint if it is an Untiered
    /// piece with one, else its workbench recipe) and the forge path its rarity took.
    pub fn scrap_recipe(&self, g: Gear) -> Option<(ws::Cost, Option<(u8, u32)>, Option<(u8, u32)>)> {
        self.econ_cfg.recipe_of(g, &self.content.blueprints)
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
