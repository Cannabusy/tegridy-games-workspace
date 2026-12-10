//! Pets in the world: buying and hatching eggs, the Pet Sitter's services, and what an active
//! pet does for its owner every tick.
//!
//! The rules of what a pet *is* (species, rarities, abilities, prices) are shared with the
//! client in `lw_shared::pet`. This module is the authority that rolls and applies them. A
//! pet has no body in the simulation: it acts from its owner's position, and the client draws
//! it trotting alongside. Its attacks are ordinary volleys owned by its owner, so hits, kills
//! and loot go through exactly the same code as the owner's own shots.

use super::*;
use crate::pet::{self, Book, Egg, ABILITY_KINDS, FOCUS, FORAGER, FORTUNE, GUARD, INSIGHT, MAX_EGGS, MAX_LEVEL, MAX_PETS, MEND, POUNCE, RARITIES, VOLLEY};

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

/// A volley a pet made: clients draw it from the pet, and colour a ring by its `shot`
/// (`RING_MEND`, `RING_FOCUS`) when it is not bullets.
pub const V_PET: u8 = 0x40;
pub const RING_MEND: u8 = 1;
pub const RING_FOCUS: u8 = 2;

// Roll purposes, apart from every other kind of decision.
const P_PET_EGG: u32 = 1700;
const P_PET_HATCH: u32 = 1701;
const P_PET_FIND: u32 = 1702;
const P_PET_REROLL: u32 = 1703;

/// The shots pets attack with, by id in the content pack. A pack without them falls back on
/// the first shot.
const POUNCE_SHOT: &str = "claw";
const VOLLEY_SHOT: &str = "bone-shard";

impl World {
    /// A character's eggs and pets, if it has ever had any.
    pub fn pet_book(&self, id: u32) -> Option<&Book> {
        self.pets.get(id as usize)
    }

    fn book_mut(&mut self, id: u32) -> &mut Book {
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
        book.hatch_at = self.tick + secs(secs_left.min(pet::HATCH_SECS));
        book.rev += 1;
        book.cd = Default::default();
        *self.book_mut(id) = book;
    }

    /// Can this character deal with the Pet Sitter: in its hideout, by her or the incubator?
    pub fn at_sitter(&self, id: u32) -> bool {
        pet::at_pets(&self.terrain, self.chars[id as usize].pos)
    }

    /// Pay the Pet Sitter: carried gold first, then the bank. Burned: it leaves the economy.
    fn pay(&mut self, id: u32, price: i64) -> bool {
        let c = &mut self.chars[id as usize];
        if price <= 0 || c.gold + c.bank < price {
            return price <= 0;
        }
        let from_gold = c.gold.min(price);
        c.gold -= from_gold;
        c.bank -= price - from_gold;
        self.ledger.gold_burned += price;
        true
    }

    pub(super) fn pet_command(&mut self, id: u32, op: u8, arg: u8) {
        let tick = self.tick;
        let seed = self.chars[id as usize].seed;
        let near = self.at_sitter(id);
        let book = self.book_mut(id).clone();
        let i = arg as usize;
        let changed = match op {
            PET_BUY if near && i < RARITIES && book.eggs.len() < MAX_EGGS => {
                let bought = self.pay(id, pet::EGG_PRICE[i]);
                if bought {
                    let look = pet::egg_look(i as u8, roll(seed, tick, P_PET_EGG));
                    self.book_mut(id).eggs.push(Egg { rarity: i as u8, look });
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
                }
                paid
            }
            PET_REROLL if near && i < book.pets.len() => {
                let paid = self.pay(id, pet::reroll_price(book.pets[i].rarity));
                if paid {
                    let b = self.book_mut(id);
                    pet::roll_skills(&mut b.pets[i], roll(seed, tick, P_PET_REROLL));
                    if b.active == Some(arg) {
                        b.cd = Default::default();
                    }
                }
                paid
            }
            PET_RELEASE if near && i < book.pets.len() => {
                let b = self.book_mut(id);
                b.pets.remove(i);
                b.active = match b.active {
                    Some(a) if a == arg => None,
                    Some(a) if a > arg => Some(a - 1),
                    other => other,
                };
                true
            }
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
        let content = self.content.clone();
        for id in 0..self.pets.len() {
            if self.pets[id].incubating.is_none() && self.pets[id].active.is_none() {
                continue;
            }
            let c = self.chars[id];

            // Hatching: as soon as there is room for one more pet.
            let b = &mut self.pets[id];
            if let (Some(egg), true) = (b.incubating, tick >= b.hatch_at && b.pets.len() < MAX_PETS) {
                b.pets.push(pet::hatch(egg, roll(c.seed, tick, P_PET_HATCH)));
                b.incubating = None;
                if b.active.is_none() {
                    b.active = Some(b.pets.len() as u8 - 1);
                }
                b.rev += 1;
            }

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
                                ch.hp = (ch.hp + add).min(max);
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
                                pierced: [NONE; 6],
                                life: 10,
                                far: 0,
                            });
                        }
                        now < max
                    }
                    POUNCE | VOLLEY => {
                        let reach = if kind == POUNCE { pet::POUNCE_REACH } else { pet::VOLLEY_REACH };
                        let target = self.nearest_monster(c.pos, reach);
                        if let Some(at) = target {
                            let name = if kind == POUNCE { POUNCE_SHOT } else { VOLLEY_SHOT };
                            let shot = content.shots.iter().position(|d| d.id == name).unwrap_or(0) as u8;
                            let aim = c.pos.angle_to(at);
                            // A pounce lands where the enemy stands: it starts a tile short of it.
                            let origin = if kind == POUNCE {
                                let d = c.pos.dist2(at).isqrt();
                                c.pos.step(aim, (d - ONE as i64).max(0))
                            } else {
                                c.pos
                            };
                            let v = Volley {
                                origin,
                                start: tick,
                                base: aim,
                                spread: 0,
                                count: 1,
                                shot,
                                dmg: pet::strike_damage(power, c.level),
                                owner: c.id,
                                hostile: false,
                                live: 1,
                                flags: V_EVENT | V_PET | if content.shot(shot).pierce { V_PIERCE } else { 0 },
                                stun: 0,
                                pierced: [NONE; 6],
                                life: content.shot(shot).life,
                                far: 0,
                            };
                            self.volleys.push(v);
                            self.new_volleys.push(v);
                            self.spawned.push(origin);
                        }
                        target.is_some()
                    }
                    _ => false,
                };
                // Nothing to do: look again in a fifth of a second rather than every tick.
                self.pets[id].cd[s] = if acted { period } else { 6 };
            }
        }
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

    /// A kill by `owner`: its pet's Fortune and Insight pay out, and an egg may turn up.
    pub(super) fn pets_on_kill(&mut self, owner: u32, monster: u32, tier: u8, boss: bool) {
        let Some(c) = self.chars.get(owner as usize).copied() else { return };
        let p = self.pet_book(owner).and_then(|b| b.active_pet()).copied();
        let pct = |kind: u8| p.map_or(0, |p| pet::percent(p.power(kind)));
        let (fortune, insight, forager) = (pct(FORTUNE), pct(INSIGHT), pct(FORAGER));
        // Fortune pays gold only to residents' pets: players get gold from the Market.
        if fortune > 0 && c.kind == Kind::Resident {
            let extra = monster_gold(tier) * fortune as i64 / 100;
            self.chars[owner as usize].gold += extra;
            self.ledger.gold_minted += extra;
        }
        if insight > 0 {
            self.chars[owner as usize].xp += xp_per_kill(tier) * insight as u32 / 100;
        }
        // Eggs are for players: residents have no use for them.
        if c.kind != Kind::Visitor {
            return;
        }
        let r = roll(self.cfg.seed ^ ((monster as u64) << 8), self.tick, P_PET_FIND);
        if below(r, 10_000) < pet::egg_chance(tier, boss) * (100 + forager as u32) / 100 && self.pet_book(owner).map_or(0, |b| b.eggs.len()) < MAX_EGGS {
            let rarity = pet::found_rarity(tier, boss, mix(r));
            let b = self.book_mut(owner);
            b.eggs.push(Egg { rarity, look: pet::egg_look(rarity, mix(r ^ 0xE66)) });
            b.rev += 1;
        }
    }

    /// Damage after the active pet's Guard.
    pub(super) fn pet_guard(&self, id: u32, dmg: i32) -> i32 {
        let guard = self.pet_book(id).and_then(|b| b.active_pet()).map_or(0, |p| pet::percent(p.power(GUARD)).min(pet::GUARD_CAP));
        if guard > 0 { (dmg - dmg * guard / 100).max(1) } else { dmg }
    }
}
