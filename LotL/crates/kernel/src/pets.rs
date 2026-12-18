//! Pets in the world: buying and hatching eggs, the Pet Sitter's services, and what an active
//! pet does for its owner every tick.
//!
//! The rules of what a pet *is* (species, rarities, abilities, prices) are shared with the
//! client in `lw_shared::pet`. This module is the authority that rolls and applies them. A
//! pet has no body in the simulation: it acts from its owner's position, and the client draws
//! it trotting alongside. Its attacks are ordinary volleys owned by its owner, so hits, kills
//! and loot go through exactly the same code as the owner's own shots.

use super::*;
use crate::pet::{self, Book, Egg, ABILITY_KINDS, BARRAGE, FOCUS, FORAGER, FURY, GUARD, INSIGHT, MAX_EGGS, MAX_LEVEL, MAX_PETS, MEND, POUNCE, RARITIES, STATIC, VOLLEY};

/// Buy an egg of rarity `arg` from the Pet Sitter.
pub const PET_BUY: u8 = 1;
/// Put egg `arg` in the incubator.
pub const PET_INCUBATE: u8 = 2;
/// Have pet `arg` follow you (255: none).
pub const PET_ACTIVE: u8 = 3;
/// Raise pet `arg` a level.
pub const PET_UPGRADE: u8 = 4;
/// Roll all of pet `arg`'s abilities again.
pub const PET_REROLL: u8 = 5;
/// Let pet `arg` go.
pub const PET_RELEASE: u8 = 6;
/// Take egg `arg` out of the egg basket, back into the pack as an egg item (Austin
/// 2026-12-18: to sell or trade it, or make room). Its look is rolled again if it goes back in.
pub const PET_TAKE_EGG: u8 = 7;

/// A volley a pet made: clients draw it from the pet, and colour a ring by its `shot`
/// (`RING_MEND`, `RING_FOCUS`) when it is not bullets.
pub const V_PET: u8 = 0x40;
pub const RING_MEND: u16 = 1;
pub const RING_FOCUS: u16 = 2;

// Roll purposes, apart from every other kind of decision.
/// Retired 2026-12-18 (the Pet Sitter's eggs are mystery eggs, no roll): never reuse it.
#[allow(dead_code)]
const P_PET_EGG: u32 = 1700;
const P_PET_HATCH: u32 = 1701;
const P_PET_FIND: u32 = 1702;
const P_PET_REROLL: u32 = 1703;
const P_PET_STUN: u32 = 1704;

/// The shots pets attack with, by id in the content pack. A pack without them falls back on
/// the first shot.
const POUNCE_SHOT: &str = "claw";
const VOLLEY_SHOT: &str = "bone-shard";
const STATIC_SHOT: &str = "spell-spark";
const FURY_SHOT: &str = "frag-shard";
/// Static stuns one zap in four, for a second.
const STATIC_STUN: u16 = TICK_HZ as u16;

impl World {
    /// A character's eggs and pets, if it has ever had any.
    pub fn pet_book(&self, id: u32) -> Option<&Book> {
        self.pets.get(id as usize)
    }

    pub(super) fn book_mut(&mut self, id: u32) -> &mut Book {
        if self.pets.len() <= id as usize {
            self.pets.resize(id as usize + 1, Book::default());
        }
        &mut self.pets[id as usize]
    }

    /// Whole seconds until a character's incubating egg hatches (0 with none).
    pub fn pet_hatch_secs(&self, id: u32) -> u32 {
        self.pet_book(id).filter(|b| b.incubating.is_some()).map_or(0, |b| b.hatch_at.saturating_sub(self.tick).div_ceil(TICK_HZ))
    }

    /// Put a saved character's pets back. The egg in the incubator keeps the time it had left.
    pub fn restore_pets(&mut self, id: u32, mut book: Book, secs_left: u32) {
        // What it held before leaves the books, what the save brings comes in (S46).
        let (old_eggs, old_pets) = book_counts(self.pet_book(id));
        self.pets_evicted(id, &old_eggs, &old_pets);
        let (eggs, pets) = book_counts(Some(&book));
        self.pets_restored(id, &eggs, &pets);
        book.hatch_at = self.tick + secs(secs_left.min(pet::HATCH_SECS));
        book.rev += 1;
        book.cd = Default::default();
        *self.book_mut(id) = book;
    }

    /// Pets are the account's, like its gold: when another of its characters plays, its eggs,
    /// incubator and pets go over to that one (as many as fit; the rest stay where they were).
    pub fn move_pets(&mut self, from: u32, to: u32) {
        if from == to || self.pet_book(from).is_none_or(|b| b.is_empty()) {
            return;
        }
        let mut src = std::mem::take(self.book_mut(from));
        let dst = self.book_mut(to);
        let was_active = src.active.and_then(|i| src.pets.get(i as usize)).copied();
        while dst.pets.len() < MAX_PETS && !src.pets.is_empty() {
            dst.pets.push(src.pets.remove(0));
        }
        while dst.eggs.len() < MAX_EGGS && !src.eggs.is_empty() {
            dst.eggs.push(src.eggs.remove(0));
        }
        if dst.incubating.is_none() {
            if let Some(e) = src.incubating.take() {
                dst.incubating = Some(e);
                dst.hatch_at = src.hatch_at;
            }
        }
        if dst.active.is_none() {
            dst.active = was_active.and_then(|p| dst.pets.iter().position(|q| *q == p)).map(|i| i as u8);
        }
        dst.rev += 1;
        src.active = None;
        src.rev += 1;
        *self.book_mut(from) = src;
    }

    /// Can this character deal with the Pet Sitter: in its hideout, by her or the incubator?
    pub fn at_sitter(&self, id: u32) -> bool {
        pet::at_pets(&self.terrain, self.chars[id as usize].pos)
    }

    /// Pay the Pet Sitter: banked coins first, then carried ones. Burned: it leaves the economy.
    fn pay(&mut self, id: u32, price: i64) -> bool {
        let c = &mut self.chars[id as usize];
        if price <= 0 || !c.pay(price) {
            return price <= 0;
        }
        self.burn_gold(crate::world::econ::B_PETS, price);
        true
    }

    pub(super) fn pet_command(&mut self, id: u32, op: u8, arg: u8) {
        let tick = self.tick;
        let seed = self.chars[id as usize].seed;
        let near = self.at_sitter(id);
        let book = self.book_mut(id).clone();
        let i = arg as usize;
        let changed = match op {
            // The egg configuration may keep the rarest eggs out of the incubator (S46).
            PET_BUY if near && i < RARITIES && self.egg_cfg.sells(i as u8) && book.eggs.len() < MAX_EGGS => {
                let bought = self.pay(id, pet::EGG_PRICE[i]);
                if bought {
                    // The Pet Sitter's eggs are mystery eggs (any family), as its window shows.
                    self.book_mut(id).eggs.push(Egg::of(i as u8, pet::FAMILY_ANY));
                    self.egg_bought_npc(id, i as u8, pet::EGG_PRICE[i]);
                }
                bought
            }
            PET_INCUBATE if near && book.incubating.is_none() && i < book.eggs.len() => {
                let b = self.book_mut(id);
                b.incubating = Some(b.eggs.remove(i));
                b.hatch_at = tick + secs(pet::HATCH_SECS);
                true
            }
            PET_ACTIVE if arg == 255 || i < book.pets.len() => {
                let b = self.book_mut(id);
                b.active = (arg != 255).then_some(arg);
                b.cd = Default::default();
                true
            }
            PET_UPGRADE if near && i < book.pets.len() && book.pets[i].level < MAX_LEVEL => {
                let p = book.pets[i];
                let paid = self.pay(id, pet::upgrade_price(p.rarity, p.level));
                if paid {
                    self.book_mut(id).pets[i].level += 1;
                    self.pet_levelled(id, p.rarity, pet::upgrade_price(p.rarity, p.level));
                }
                paid
            }
            PET_REROLL if near && i < book.pets.len() => {
                let paid = self.pay(id, pet::reroll_price(book.pets[i].rarity));
                if paid {
                    self.pet_rerolled(id, book.pets[i].rarity, pet::reroll_price(book.pets[i].rarity));
                    let b = self.book_mut(id);
                    pet::roll_skills(&mut b.pets[i], roll(seed, tick, P_PET_REROLL));
                    if b.active == Some(arg) {
                        b.cd = Default::default();
                    }
                }
                paid
            }
            PET_RELEASE if near && i < book.pets.len() => {
                self.pet_released(id, book.pets[i].rarity);
                let b = self.book_mut(id);
                b.pets.remove(i);
                b.active = match b.active {
                    Some(a) if a == arg => None,
                    Some(a) if a > arg => Some(a - 1),
                    other => other,
                };
                true
            }
            PET_TAKE_EGG if near && i < book.eggs.len() => match self.chars[id as usize].pack.iter().position(|&g| g == 0) {
                Some(slot) => {
                    // It keeps its family, and so its picture (Austin 2026-12-18).
                    let egg = self.book_mut(id).eggs.remove(i);
                    let c = &mut self.chars[id as usize];
                    c.pack[slot] = crate::item::egg_item_of(egg.rarity, egg.family());
                    c.inv_rev += 1;
                    true
                }
                None => {
                    self.refuse(id as usize, town::REFUSE_PACK_FULL);
                    false
                }
            },
            _ => false,
        };
        if changed {
            self.book_mut(id).rev += 1;
        }
    }

    /// Once a tick, after characters act: eggs hatch, and active pets heal, restore and fight.
    pub(super) fn pets_step(&mut self) {
        let tick = self.tick;
        let town = self.town;
        let up = self.egg_cfg.hatch_up;
        for id in 0..self.pets.len() {
            if self.pets[id].incubating.is_none() && self.pets[id].active.is_none() {
                continue;
            }
            let c = self.chars[id];

            // Hatching: as soon as there is room for one more pet.
            let b = &mut self.pets[id];
            if let (Some(egg), true) = (b.incubating, tick >= b.hatch_at && b.pets.len() < MAX_PETS) {
                let born = pet::hatch_with(egg, roll(c.seed, tick, P_PET_HATCH), up);
                b.pets.push(born);
                b.incubating = None;
                if b.active.is_none() {
                    b.active = Some(b.pets.len() as u8 - 1);
                }
                b.rev += 1;
                self.egg_hatched(id as u32, egg.rarity, born.rarity);
            }
            let b = &mut self.pets[id];

            let Some(p) = b.active_pet().copied() else { continue };
            if !c.online || c.dead_until != 0 || in_safe(town, c.pos) {
                continue;
            }
            for s in 0..pet::MAX_ABILITIES {
                let kind = p.skills[s].kind;
                if kind == 0 || kind > ABILITY_KINDS || pet::ability(kind).period == 0 {
                    continue;
                }
                if self.pets[id].cd[s] > 0 {
                    self.pets[id].cd[s] -= 1;
                    continue;
                }
                let power = pet::skill_power(&p.skills[s], p.rarity, p.level);
                let period = pet::ability(kind).period;
                let acted = match kind {
                    MEND | FOCUS => {
                        let ch = &mut self.chars[id];
                        let (now, max) = if kind == MEND { (ch.hp, ch.max_hp()) } else { (ch.mp, ch.max_mp()) };
                        if now < max {
                            let add = (max * pet::percent(power) / 100).max(1);
                            if kind == MEND {
                                // Within the owner's healing cap, like any heal over time.
                                ch.soak(add);
                            } else {
                                ch.mp = (ch.mp + add).min(max);
                            }
                            self.new_volleys.push(Volley {
                                origin: c.pos,
                                start: tick,
                                base: 0,
                                spread: 0,
                                count: 0,
                                shot: if kind == MEND { RING_MEND } else { RING_FOCUS },
                                dmg: 0,
                                owner: c.id,
                                hostile: false,
                                live: 0,
                                flags: V_EVENT | V_HEAL | V_PET,
                                stun: 0,
                                pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0),
                                life: 10,
                                far: 0,
                            });
                        }
                        now < max
                    }
                    POUNCE | VOLLEY | BARRAGE => {
                        let reach = match kind {
                            POUNCE => pet::POUNCE_REACH,
                            BARRAGE => pet::BARRAGE_REACH,
                            _ => pet::VOLLEY_REACH,
                        };
                        let target = self.nearest_monster(c.pos, reach);
                        if let Some(at) = target {
                            let aim = c.pos.angle_to(at);
                            let dmg = pet::strike_damage(power, c.level);
                            match kind {
                                // A pounce lands where the enemy stands: it starts a tile short of it.
                                POUNCE => {
                                    let d = c.pos.dist2(at).isqrt();
                                    self.pet_volley(&c, c.pos.step(aim, (d - ONE as i64).max(0)), aim, 1, 0, POUNCE_SHOT, dmg, 0);
                                }
                                BARRAGE => self.pet_volley(&c, c.pos, aim, 3, 2400, VOLLEY_SHOT, dmg, 0),
                                _ => self.pet_volley(&c, c.pos, aim, 1, 0, VOLLEY_SHOT, dmg, 0),
                            }
                        }
                        target.is_some()
                    }
                    STATIC => {
                        let near = self.nearest_monster(c.pos, pet::STATIC_REACH).is_some();
                        if near {
                            let stun = if below(roll(c.seed, tick, P_PET_STUN), 4) == 0 { STATIC_STUN } else { 0 };
                            self.pet_volley(&c, c.pos, (tick as u16).wrapping_mul(2731), 8, 8192, STATIC_SHOT, pet::strike_damage(power, c.level), stun);
                        }
                        near
                    }
                    _ => false,
                };
                // Nothing to do: look again in a fifth of a second rather than every tick.
                self.pets[id].cd[s] = if acted { period } else { 6 };
            }

            // Rising Fury charges while its owner stands still, and goes off when they move.
            if let Some(s) = p.skills.iter().find(|s| s.kind == FURY) {
                let b = &mut self.pets[id];
                if c.pos == b.still_at {
                    b.charge = (b.charge + 1).min(pet::FURY_FULL);
                } else {
                    let charge = std::mem::take(&mut b.charge);
                    b.still_at = c.pos;
                    if charge >= pet::FURY_MIN && self.nearest_monster(c.pos, pet::FURY_REACH).is_some() {
                        let power = pet::skill_power(s, p.rarity, p.level) * charge as i32 / pet::FURY_FULL as i32;
                        self.pet_volley(&c, c.pos, 0, 16, 4096, FURY_SHOT, pet::strike_damage(power, c.level), 0);
                    }
                }
            }
        }
    }

    /// A pet's volley from `origin`: `count` shots `spread` apart around `aim`, made by its owner.
    #[allow(clippy::too_many_arguments)]
    fn pet_volley(&mut self, c: &Character, origin: V2, aim: u16, count: u8, spread: u16, name: &str, dmg: i32, stun: u16) {
        let shot = self.content.shots.iter().position(|d| d.id == name).unwrap_or(0) as u16;
        let def = self.content.shot(shot);
        let v = Volley {
            origin,
            start: self.tick,
            base: aim,
            spread,
            count,
            shot,
            dmg,
            owner: c.id,
            hostile: false,
            live: if count >= 64 { !0 } else { (1u64 << count) - 1 },
            flags: V_EVENT | V_PET | if def.pierce { V_PIERCE } else { 0 },
            stun,
            pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0),
            life: def.life,
            far: 0,
        };
        self.volleys.push(v);
        self.new_volleys.push(v);
        self.spawned.push(origin);
    }

    /// The nearest living monster within `reach` of `pos`, by last tick's monster grid.
    fn nearest_monster(&self, pos: V2, reach: Fx) -> Option<V2> {
        let (mut best, mut best_d) = (None, sq(reach));
        let mons = &self.monsters;
        self.mon_grid.around(pos, reach, |m| {
            let m = &mons[m as usize];
            let d = m.pos.dist2(pos);
            if m.respawn_at == 0 && d <= best_d {
                best_d = d;
                best = Some(m.pos);
            }
        });
        best
    }

    /// A kill by `owner`: its pet's Insight pays out, and an egg may turn up. A player's egg
    /// drops in the loot bag, like all loot; a resident's goes straight into its basket (it
    /// sells eggs at the Market, `Brain::trade_goods`).
    /// `tier` and `danger` are the monster's (its danger, or its tier when higher): the live
    /// formula goes by tier, Formula C by danger (`pet::EggConfig::kill_egg`, S46).
    pub(super) fn pets_on_kill(&mut self, owner: u32, monster: u32, tier: u8, danger: u8, boss: bool) {
        let Some(c) = self.chars.get(owner as usize).copied() else { return };
        let p = self.pet_book(owner).and_then(|b| b.active_pet()).copied();
        let pct = |kind: u8| p.map_or(0, |p| pet::percent(p.power(kind)));
        let (insight, forager) = (pct(INSIGHT), pct(FORAGER));
        if insight > 0 {
            self.chars[owner as usize].xp += xp_per_kill(tier) * insight as u32 / 100;
        }
        // Residents find eggs too: they sell them at the Market (`Brain::trade_goods`).
        let _ = c;
        let r = roll(self.cfg.seed ^ ((monster as u64) << 8), self.tick, P_PET_FIND);
        // ECON-BASE candidate (`--fewer-drops`, off): ordinary kills find `keep` percent of
        // today's eggs, each that much likelier Legendary or Divine (bosses untouched).
        let keep = match (self.econ_cfg.fewer_drops, boss) {
            (true, false) if self.monsters[monster as usize].pocket == 255 => crate::progression::fewer_drops_keep(&crate::progression::FEWER_DROPS_OPEN_PCT, danger),
            (true, false) => crate::progression::fewer_drops_keep(&crate::progression::FEWER_DROPS_DUNGEON_PCT, danger),
            _ => 100,
        };
        if let Some(rarity) = self.egg_cfg.kill_egg_thinned(tier, danger, boss, forager as u32, keep, r) {
            let src = if boss { crate::world::pet_econ::Src::Boss } else { crate::world::pet_econ::Src::Kill };
            if c.kind == Kind::Visitor {
                let at = self.monsters[monster as usize].pos;
                // Counted before the drop: a full set of bags may push out an older one.
                self.egg_made(owner, rarity, src, 1);
                // A family drawn from the same roll (a quarter are mystery eggs).
                self.drop_item(owner, at, crate::item::egg_item_of(rarity, below(mix(r ^ 0xFA3), pet::EGG_FAMILIES as u32) as u8));
            } else if self.pet_book(owner).map_or(0, |b| b.eggs.len()) < MAX_EGGS {
                let b = self.book_mut(owner);
                b.eggs.push(Egg { rarity, look: pet::egg_look(rarity, mix(r ^ 0xE66)) });
                b.rev += 1;
                self.egg_made(owner, rarity, src, 1);
            } else {
                self.egg_no_room(owner, rarity);
            }
        }
    }

    /// Damage after the active pet's Guard.
    pub(super) fn pet_guard(&self, id: u32, dmg: i32) -> i32 {
        let guard = self.pet_book(id).and_then(|b| b.active_pet()).map_or(0, |p| pet::percent(p.power(GUARD)).min(pet::GUARD_CAP));
        if guard > 0 { (dmg - dmg * guard / 100).max(1) } else { dmg }
    }
}

/// The eggs (basket and incubator) and pets in a book, by rarity.
pub(super) fn book_counts(b: Option<&Book>) -> ([u64; RARITIES], [u64; RARITIES]) {
    let (mut eggs, mut pets) = ([0; RARITIES], [0; RARITIES]);
    if let Some(b) = b {
        for e in b.eggs.iter().chain(b.incubating.iter()) {
            eggs[(e.rarity as usize).min(RARITIES - 1)] += 1;
        }
        for p in &b.pets {
            pets[(p.rarity as usize).min(RARITIES - 1)] += 1;
        }
    }
    (eggs, pets)
}
