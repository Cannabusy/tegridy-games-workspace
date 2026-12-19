//! The authoritative world: all game rules and the 30 Hz tick.
//!
//! The world knows nothing about sockets or AI. Everything that acts in it, resident or
//! visitor, does so through `set_input` and `command`, and perceives it through `Senses`.

use crate::class::*;
use crate::config::*;
use crate::content::Content;
use crate::dungeon;
use crate::fx::*;
use crate::grid::Grid;
use crate::status;
use crate::item::{self, Effect, Gear, AT_BAG, AT_PACK, AT_QUICK, BAG_SLOTS, EQUIP_SLOTS, PACK_SLOTS, QUICK_MAX, QUICK_SLOTS};
use crate::exchange::Exchange;
use crate::market::{Market, Refund, Side};
use crate::town::{self, Station, OFFER_SLOTS, VAULT_MAX, VAULT_START, VAULT_STEP};
use crate::monster::{deg_x10, Aim, Attack, Move};
use crate::rng::{below, mix, roll, StateHash};
use crate::shot::shot_pos;
use std::sync::Arc;
use crate::terrain::{self, move_step, walk_step, Terrain, REALMS};
use crate::nav::Nav;
use crate::tune::{self as tn, Tune};

/// Pets: eggs, the incubator, and the companions that follow and help their owners.
#[path = "pets.rs"]
pub mod pets;

#[path = "dormancy.rs"]
pub mod dormancy;
/// The hideout's crafting stations: forge, workbench, enchanting and alchemy tables.
#[path = "stations.rs"]
pub mod stations;
/// Item instance ids: which copy of a piece of gear someone owns.
#[path = "copies.rs"]
pub mod copies;
/// Loot bags saved with their owners, put back after a restart or a hand-over (D4).
#[path = "bag_store.rs"]
pub mod bag_store;
/// The hideout's training dummies and the `/dps` meter.
#[path = "dummies.rs"]
pub mod dummies;
/// Ore veins and fishing spots.
#[path = "gather.rs"]
pub mod gathering;
/// Player-to-player trades in Pocket Dim.
#[path = "barter.rs"]
pub mod barter;

#[path = "journeys.rs"]
pub mod journeys;
/// Minions, turrets, decoys, traps, thrown explosives, totems and auras.
#[path = "devices.rs"]
pub mod devices;

/// Economy telemetry by character mode.
#[path = "econ.rs"]
pub mod econ;
/// The resident economy apart from the players', and abuse telemetry (S48).
#[path = "watch.rs"]
pub mod watch;

/// Character modes: the Fatekeeper's conversion, checked on the server, and its history.
#[path = "modes.rs"]
pub mod modes;
/// Egg and pet lifecycle telemetry, apart from `econ` (Register 3 S46).
#[path = "pet_econ.rs"]
pub mod pet_econ;

pub const NONE: u32 = u32::MAX;
/// The owner of a bag anyone may open: what a permadeath leaves where the character fell.
pub const PUBLIC: u32 = u32::MAX - 1;
/// How long a permadeath's bags lie there for anyone to find.
pub const PUBLIC_BAG_TTL: u32 = secs(300);
/// After Stasis wears off, a monster cannot be put in Stasis again for this long.
pub const STASIS_IMMUNE_SECS: u32 = 4;

/// A character that died for good (`World::fall_for_good`), as it was: for the Graveyard.
#[derive(Clone, Copy, Debug)]
pub struct Fallen {
    pub id: u32,
    pub class: u8,
    pub level: u16,
    pub prestige: Prestige,
    pub elixirs: Elixirs,
    pub kills: u32,
    /// The player whose shot killed it, or `NONE` for a monster.
    pub by: u32,
    pub pos: V2,
    pub tick: u32,
    /// How many items it left on the ground.
    pub items: u32,
    /// How many insured items it kept.
    pub kept: u32,
}
/// The `camp` of a monster that roams its danger ring instead of guarding a place: when it
/// dies it comes back somewhere else in the ring, out of every player's sight.
pub const ROAMER: u32 = u32::MAX - 1;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Resident,
    Visitor,
}

/// The unreliable input stream: latest value wins, one per tick.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Input {
    pub mv: Option<Angle>,
    pub aim: Angle,
    pub fire: bool,
    /// Use the class ability, aimed along `aim`.
    pub ability: bool,
    /// How far away the cursor is, in quarter tiles: where a placed ability lands.
    pub reach: u8,
}

/// One quick slot: the consumable kind in it (`item::POTION_NAMES`) and how many.
pub type Quick = (u8, u8);

/// The reliable request stream, applied in submission order at the start of the next tick.
/// Where a set proc's count starts again.
const SET_COUNT_WRAP: u8 = 240;

/// How much longer temporary consumables last from these set effects, in percent, capped.
fn duration_pct(fx: &[i32; crate::set::FX_COUNT]) -> u32 {
    fx[crate::set::FX_DURATION].clamp(0, crate::set::UTILITY_MAX) as u32
}
/// How many times an enemy may change form in one fight (`Phase::becomes`).
const MAX_FORMS: u8 = 4;

#[derive(Clone, Copy, Debug)]
pub enum Command {
    /// Drink a health potion (a player's from whichever quick slot holds one).
    UsePotion,
    /// Drink a mana potion.
    UseMana,
    /// Drink a tincture: 0 Fury, 1 Warding.
    UseTincture(u8),
    /// Drink whatever is in this quick slot.
    UseQuick(u8),
    /// At a crafting station in the hideout: see `workshop::OP_*`.
    Workshop { op: u8, a: u8, b: u8 },
    /// The Ascendant, in town: a character at the highest level goes back to level 1 and
    /// raises this stat for good (`class::PRESTIGE_GAIN`), up to `PRESTIGE_MAX` times.
    Prestige { stat: u8 },
    /// F by an ore vein or a fishing spot: work it (`gathering`).
    Gather,
    /// The Fatekeeper, in town: insure the item at worn/pack address `at` (`item::AT_*`)
    /// against the next death, for `town::insurance_cost` gold.
    Insure { at: u8 },
    Deposit,
    Craft { potions: u32 },
    Upgrade,
    CancelOrders,
    Place { item: usize, side: Side, qty: u32, price: i64 },
    /// Leave the realm for the lobby, at once, from anywhere.
    Recall,
    /// To where another character stands, if they are out in an open realm and you are not
    /// in a dungeon, once every `TELEPORT_COOLDOWN`. The server only sends it for friends.
    TeleportTo { target: u32 },
    /// To waystone `index` of the realm you are out in, once you have reached it there, once
    /// every `TELEPORT_COOLDOWN` (Austin, 2026-12-14).
    Waystone { index: u8 },
    /// Step through a portal: the lobby's into the realm, or a dungeon's where one stands.
    EnterRealm,
    /// Use up an item in the pack: a key opens a portal to its dungeon where you stand; a
    /// potion goes into its quick slot.
    UseItem { slot: u8 },
    /// Swap two slots: worn (0..4), pack (4..16), or the loot bag underfoot (16..24). A potion
    /// moved onto a quick slot (24 health, 25 mana) joins its stack; one moved off leaves it.
    MoveItem { from: u8, to: u8 },
    /// Something at the Pet Sitter, or choosing which pet follows: see `pets::PET_*`.
    Pet { op: u8, arg: u8 },
    /// Move between a bank slot and a pack slot (255: the first free one there), at the bank
    /// chest. `into_bank` says which way: a material joins a stack of the same where it lands
    /// (with 255, every stack of it first), the rest stays; anything else swaps.
    Vault { slot: u16, pack: u8, into_bank: bool },
    /// Take `amount` coins out of the bank into the pack (onto its coin stack, else a free
    /// slot), at the chest; 0 takes them all (up to a stack's cap). Putting coins in is
    /// `Vault { into_bank: true }` with the pack slot that holds them.
    BankCoins { amount: i64 },
    /// Split `amount` coins off the stack in pack slot `slot` into a free pack slot, anywhere
    /// (0: half of it). Only less than the whole stack, and only with a free slot.
    SplitCoins { slot: u8, amount: i64 },
    /// Buy from the shop, in a safe place.
    ShopBuy { code: u64, qty: u32 },
    /// A gold package from the Esc menu's Shop (`town::GOLD_PACKS`). No payment backend yet:
    /// the gold is simply granted, anywhere.
    BuyGold { pack: u8 },
    /// Daily missions, the battle pass: see `journey::OP_*`.
    Journey { op: u8, a: u8, b: u8 },
    /// Swap two bank slots (dragging within the bank).
    VaultSwap { a: u16, b: u16 },
    /// Swap bank slot `slot` with worn slot `worn`, at a chest (see `TR_VAULT_WEAR`).
    VaultWear { slot: u16, worn: u8 },
    /// Eight more bank slots for `town::VAULT_UPGRADE_PRICE` gold.
    VaultUpgrade,
    /// Tidy the bank (`item::bank_order`): materials merged into full stacks, then gear,
    /// keys and the rest by kind and best tier first, empty slots at the end.
    VaultSort,
    /// Sell what is in a pack slot to the shop.
    /// Place a Market offer in an empty slot.
    Offer { slot: u8, code: u64, buy: bool, qty: u32, price: i64 },
    AbortOffer { slot: u8 },
    /// Take what waits in an offer slot: coins to the bank, goods to the pack.
    Collect { slot: u8 },
    /// Look up the market for one thing: it is reported back with the trade state.
    Quote { code: u64 },
    /// Ask another player to trade, in Pocket Dim; if they asked first, the trade opens.
    BarterAsk { target: u32 },
    /// Put the item in this pack slot on the open trade, or take it back off.
    BarterOffer { pack: u8 },
    /// Accept the open trade as it stands at this offer revision.
    BarterAccept { rev: u32 },
    /// Close the open trade, or withdraw an ask.
    BarterCancel,
}

#[derive(Clone, Copy, Debug)]
pub struct Character {
    pub id: u32,
    pub kind: Kind,
    pub seed: u64,
    pub online: bool,
    pub pos: V2,
    pub class: u8,
    /// The eight stats at this level. `stats[HP]` and `stats[MP]` are the maximums.
    pub stats: Stats,
    pub hp: i32,
    pub mp: i32,
    pub level: u16,
    pub xp: u32,
    /// Prestige picks per stat: added to the stats for life, lost on a permadeath death.
    pub prestige: Prestige,
    /// Elixirs drunk per stat: added to the stats for life, up to the class's caps; lost on a
    /// permadeath and on a prestige.
    pub elixirs: Elixirs,
    /// Ticks of play left on an Elixir of Fortune (`item::LOOT_BOOST_PCT` more loot).
    pub luck: u32,
    /// The food it has eaten (`item::FOODS` index plus one; 0: none) and the ticks it lasts.
    /// One at a time: another replaces it.
    /// Set by an admin for testing: nothing hurts it, and its health and mana stay full.
    pub god: bool,
    /// Softcore: death is not for good (`World::fall_soft`), drops are rarer, experience halved.
    pub soft: bool,
    /// It began as a permadeath character and was converted at the Fatekeeper: never
    /// eligible for permadeath-only records.
    pub converted: bool,
    /// It has had god mode or the admin free shop: left out of the economy's statistics and
    /// of the account record from then on (`econ.rs`).
    pub tester: bool,
    /// Where a Potion of Recall takes it: the spot it last died at or went home from, and
    /// what stood there (`World::place_tag`; 0: nowhere).
    pub recall_to: V2,
    pub recall_tag: u64,
    pub food: u8,
    pub food_ticks: u32,
    pub weapon: u8,
    /// The coins in the bank: one stack, shown as the bank's first slot (it takes no room).
    /// Carried coins are `item::coins` stacks in the pack. Spending draws on the bank first,
    /// then the pack (`pay`); gold coming in (Market takings, rewards) goes to the bank.
    pub bank: i64,
    pub inv: [u32; ITEM_COUNT],
    /// Worn: weapon, ability, armour, ring. 0 is an empty slot.
    pub equip: [Gear; EQUIP_SLOTS],
    pub pack: [Gear; PACK_SLOTS],
    /// A resident's mana potions. (A player's are in its quick slots.)
    pub mana_pots: u32,
    pub mana_cd: u16,
    /// A player's quick slots: (consumable kind, how many), each stack up to `QUICK_MAX`, any
    /// kind in any slot. Health potions are a ledgered good, so a player's `inv[POTION]` is
    /// always the health potions across these slots (residents drink from `inv[POTION]`).
    pub quick: [Quick; QUICK_SLOTS],
    /// Status effects, ticks left of each (`status::*`).
    pub status: status::Statuses,
    /// Ticks during which each hard effect (`status::HARD`) cannot land on it again.
    pub guard: status::Statuses,
    /// The last enemy bullets that passed through it (`Volley::bullet_key`): enemy shots
    /// pierce, so each bullet hurts each character once, and a crowd cannot shield the rest.
    pub pierced_by: [u32; PIERCE_MEMORY],
    /// Where it stood at the end of its last step: a jump from there is a teleport, after
    /// which it is Invincible for a moment.
    pub last_pos: V2,
    /// Ticks until the armour's Second Wind can fire again.
    pub wind_cd: u16,
    /// Healing it can still take in at full strength (`class::heal_cap_pct`): refilled five
    /// times a second up to one second's worth; past it healing counts for a quarter.
    pub heal_left: i32,
    /// Goes up whenever worn items, the pack or this character's loot bags change.
    pub inv_rev: u32,
    /// Where this character stepped into the dungeon it is in: where leaving returns it to.
    pub return_to: V2,
    pub input: Input,
    /// Until the next attack, in 1/256 of a tick: below 256 means ready.
    pub fire_cd: u16,
    pub ability_cd: u16,
    /// Ticks the ability key has been held, for an ability that is held and released.
    pub held: u16,
    pub potion_cd: u16,
    /// Thousandths of a point of regeneration not yet paid out.
    pub hp_milli: u16,
    pub mp_milli: u16,
    /// Counts attacks, wrapping: lets a client draw another character's shots on time.
    pub shot_count: u8,
    /// The form it is in (`form.rs`: 0 none, else the pack's row plus one), until this tick,
    /// and whether Hexed put it there (so it ends with Hexed).
    /// Weapon damage its worn sets add, in percent (`set.rs`), and how many times its set's
    /// proc has been counted toward its next firing. Both follow from what is worn.
    pub set_dmg: i16,
    pub set_count: [u8; crate::set::ON_COUNT],
    /// Procs with an internal cooldown (`set::Proc::cooldown_ticks`): the worn piece whose
    /// proc it is, and the tick it may fire again. A few at most are ever worn.
    pub proc_ready: [(item::DefId, u32); 4],
    /// Mana spent on abilities toward the next mana proc (`set::ON_MANA`).
    pub mana_spent: u32,
    /// A worn set answers the wearer's attacks (`set::ON_ATTACK`), kept by `recompute`.
    pub set_attack: bool,
    /// Weapon attacks toward the next attack echo (`set::Proc::echo_ticks`, Echo Chamber).
    /// Its own count, set back to 0 by `recompute` whenever no echo is worn, so taking the
    /// piece off and on again can never bank attacks toward an echo.
    pub echo_count: u8,
    /// Item effects its worn sets give (`set::FX_NAMES`).
    pub set_fx: [i16; crate::set::FX_COUNT],
    pub form: u8,
    pub form_until: u32,
    pub form_hexed: bool,
    /// 0 while alive, otherwise the tick of respawn.
    pub dead_until: u32,
    pub last_hit: u32,
    /// No teleport (home, to a friend or to a waystone) before this tick: `TELEPORT_COOLDOWN`
    /// after the last.
    pub tp_ready: u32,
    /// The waystones this character has reached, per realm: that island's seed and one bit a
    /// waystone (`Terrain::realm_waystones` order). A new island in the realm has another seed,
    /// so what was reached in the old one counts for nothing (Austin, 2026-12-14: kept per
    /// realm, wiped when the realm closes). Not saved: realms never outlive the server.
    pub waystones: [(u64, u64); REALMS],
    /// The one player this character is locked in a fight with, until `foe_until`.
    pub foe: u32,
    pub foe_until: u32,
    pub kills: u32,
    pub deaths: u32,
    pub shots: u32,
    pub hits_taken: u32,
    /// The tick from which a `WhenHit` enchantment may trigger again.
    pub when_hit_at: u32,
    /// What is left of a shield in front of its health (`Ability::ward`), while Warded.
    pub ward: i32,
    /// The ability key was down last tick; a channel is running (`Ability::channel`).
    pub key_was: bool,
    pub channeling: bool,
    /// Where a step left its mark and until which tick it may be returned to (`Ability::recall`).
    pub mark: (V2, u32),
    /// Its class's mastery rank on this account (`legacy::mastery_bonus`); kept in step by
    /// `World::sync_mastery`.
    pub mastery: u8,
    /// Support points (`config::SUPPORT_LOOT`) and the tick they were last earned.
    pub support: u32,
    pub support_at: u32,
}

impl Character {
    /// Whether a worn piece's proc may fire now, by its internal cooldown; if it may, the
    /// cooldown starts. A proc without one always may.
    pub fn proc_gate(&mut self, p: &crate::set::Proc, piece: item::DefId, tick: u32) -> bool {
        if p.cooldown_ticks == 0 {
            return true;
        }
        let slot = match self.proc_ready.iter().position(|e| e.0 == piece) {
            Some(i) => i,
            // A piece not seen yet takes the slot that is free, or the one that is ready soonest.
            None => self.proc_ready.iter().enumerate().min_by_key(|(_, e)| (e.0 != 0, e.1)).map_or(0, |(i, _)| i),
        };
        let e = &mut self.proc_ready[slot];
        if e.0 == piece && tick < e.1 {
            return false;
        }
        *e = (piece, tick + p.cooldown_ticks as u32);
        true
    }

    /// Loot drop rate in per cent (100 = normal): Fortunate enchantments (`item::LOOT_ENCHANT_MAX`
    /// a piece) plus an Elixir of Fortune while it lasts.
    pub fn loot_pct(&self) -> u32 {
        100 + self.worn_sum(Effect::Loot).max(0) as u32 + if self.luck > 0 { item::LOOT_BOOST_PCT } else { 0 }
    }

    /// The coins carried in the pack.
    pub fn pack_coins(&self) -> i64 {
        self.pack.iter().filter_map(|&g| item::coins_of(g)).sum()
    }

    /// All the gold this character can spend: the bank's coins and the pack's.
    pub fn purse(&self) -> i64 {
        self.bank + self.pack_coins()
    }

    /// Pay `n` gold, from the bank first and then the pack's coins; nothing is taken unless
    /// all of it can be. The caller burns or moves it in the ledger.
    pub fn pay(&mut self, n: i64) -> bool {
        if n < 0 || self.purse() < n {
            return false;
        }
        let from_bank = n.min(self.bank);
        self.bank -= from_bank;
        let mut left = n - from_bank;
        for g in self.pack.iter_mut() {
            if left == 0 {
                break;
            }
            if let Some(have) = item::coins_of(*g) {
                let k = have.min(left);
                *g = item::coins(have - k);
                left -= k;
                self.inv_rev += 1;
            }
        }
        true
    }

    /// Put `n` coins in the pack: onto its coin stack (up to `item::COIN_MAX`), then into a
    /// free slot. Returns what did not fit.
    pub fn carry_coins(&mut self, n: i64) -> i64 {
        let mut left = n.max(0);
        for g in self.pack.iter_mut() {
            if left == 0 {
                break;
            }
            if let Some(have) = item::coins_of(*g) {
                let k = left.min(item::COIN_MAX - have);
                *g = item::coins(have + k);
                left -= k;
            }
        }
        for g in self.pack.iter_mut() {
            if left == 0 {
                break;
            }
            if *g == 0 {
                let k = left.min(item::COIN_MAX);
                *g = item::coins(k);
                left -= k;
            }
        }
        if left != n {
            self.inv_rev += 1;
        }
        left
    }

    /// Fold the pack's coin stacks into as few as they fit in.
    pub fn merge_coins(&mut self) {
        if self.pack.iter().filter(|&&g| item::coins_of(g).is_some()).count() < 2 {
            return;
        }
        let total = self.pack_coins();
        for g in self.pack.iter_mut().filter(|g| item::coins_of(**g).is_some()) {
            *g = 0;
        }
        let left = self.carry_coins(total);
        debug_assert_eq!(left, 0, "the stacks fit where they were");
    }

    /// How many of this consumable kind the quick slots could still take.
    pub fn quick_room(&self, kind: u8) -> u32 {
        self.quick.iter().filter(|q| q.1 == 0 || q.0 == kind).map(|q| QUICK_MAX - q.1 as u32).sum()
    }

    /// How many of this consumable kind are in the quick slots.
    pub fn quick_count(&self, kind: u8) -> u32 {
        self.quick.iter().filter(|q| q.1 > 0 && q.0 == kind).map(|q| q.1 as u32).sum()
    }

    /// Put up to `n` of a consumable into the quick slots: onto stacks of its kind first, then
    /// empty slots. Returns how many went in. Keeps `inv[POTION]` in step (not the ledger).
    pub fn quick_give(&mut self, kind: u8, n: u32) -> u32 {
        let mut left = n;
        for pass in 0..2 {
            for q in self.quick.iter_mut() {
                if left > 0 && (pass == 0 && q.1 > 0 && q.0 == kind || pass == 1 && q.1 == 0) {
                    let k = left.min(QUICK_MAX - q.1 as u32);
                    *q = (kind, q.1 + k as u8);
                    left -= k;
                }
            }
        }
        let placed = n - left;
        if kind == 0 {
            self.inv[POTION] += placed;
        }
        self.inv_rev += (placed > 0) as u32;
        placed
    }

    /// Take up to `n` of a consumable out of the quick slots, last slot first. Returns how many.
    pub fn quick_take(&mut self, kind: u8, n: u32) -> u32 {
        let mut left = n;
        for q in self.quick.iter_mut().rev() {
            if left > 0 && q.1 > 0 && q.0 == kind {
                let k = left.min(q.1 as u32);
                q.1 -= k as u8;
                left -= k;
            }
        }
        let taken = n - left;
        if kind == 0 {
            self.inv[POTION] -= taken;
        }
        self.inv_rev += (taken > 0) as u32;
        taken
    }

    /// Take up to `n` of a crafting material (`HERB`, `ORE`, `ESSENCE`): a player's from its
    /// pack stacks, a resident's from its count. Keeps `inv` in step (not the ledger).
    pub fn take_stock(&mut self, k: usize, n: u32) -> u32 {
        let taken = if self.kind == Kind::Visitor { item::stack_out(&mut self.pack, k as u8, n) } else { n.min(self.inv[k]) };
        self.inv[k] -= taken;
        self.inv_rev += (taken > 0) as u32;
        taken
    }

    /// Room for a crafting material: a player's pack stacks and empty slots, a resident's
    /// without limit.
    pub fn stock_room(&self, k: usize) -> u32 {
        if self.kind == Kind::Visitor { item::stack_room(&self.pack, k as u8) } else { u32::MAX }
    }

    /// Give up to `n` of a crafting material (as `stock_room` allows). Returns how many.
    pub fn give_stock(&mut self, k: usize, n: u32) -> u32 {
        let given = if self.kind == Kind::Visitor { item::stack_into(&mut self.pack, k as u8, n) } else { n };
        self.inv[k] += given;
        self.inv_rev += (given > 0) as u32;
        given
    }

    /// Eat food `kind` (`item::FOODS`): its bonus for its minutes, in place of any other food.
    pub fn eat(&mut self, kind: u8) {
        let k = kind as usize % item::FOOD_KINDS;
        (self.food, self.food_ticks) = (k as u8 + 1, self.lasting(secs(item::FOODS[k].mins as u32 * 60)));
        self.recompute();
        self.inv_rev += 1;
    }

    /// Put saved food back: its kind plus one and the seconds it had left.
    pub fn restore_food(&mut self, food: u8, left_secs: u32) {
        if let Some(f) = item::FOODS.get((food as usize).wrapping_sub(1)).filter(|_| left_secs > 0) {
            // At most what it could have lasted with what is worn now (Alchemist's longer food).
            let longest = f.mins as u32 * 60 * (100 + duration_pct(&crate::set::bonus(&self.equip).fx)) / 100;
            (self.food, self.food_ticks) = (food, secs(left_secs.min(longest)));
            self.recompute();
            self.inv_rev += 1;
        }
    }

    /// Whether drinking this consumable kind now would do anything.
    pub fn can_drink(&self, kind: u8) -> bool {
        match kind {
            0 => self.potion_cd == 0 && self.hp < self.max_hp() && !status::has(self.smask(), status::SICK),
            1 => self.mana_cd == 0 && self.mp < self.max_mp(),
            2 => self.status[status::DAMAGING as usize] == 0,
            3 => self.status[status::ARMORED as usize] == 0,
            _ => false,
        }
    }

    /// The consumable's effect (the caller has taken it from wherever it was). Health and
    /// mana potions restore more with `set::FX_POTION_POWER`, tinctures last longer with
    /// `set::FX_DURATION` (Alchemist); the cooldowns are the same either way.
    fn drink(&mut self, kind: u8) {
        let power = 100 + (self.set_fx[crate::set::FX_POTION_POWER] as i32).clamp(0, crate::set::UTILITY_MAX);
        match kind {
            0 => {
                let max = self.max_hp();
                self.hp = (self.hp + (max as i64 * POTION_HEAL_PCT as i64 * power as i64 / 10_000) as i32).min(max);
                self.potion_cd = POTION_CD;
            }
            1 => {
                let max = self.max_mp();
                self.mp = (self.mp + (max as i64 * POTION_MANA_PCT as i64 * power as i64 / 10_000) as i32).min(max);
                self.mana_cd = POTION_CD;
            }
            // A tincture: one at a time of each kind.
            _ => {
                let ticks = self.lasting(secs(TINCTURE_SECS)).min(u16::MAX as u32) as u16;
                status::give(&mut self.status, [status::DAMAGING, status::ARMORED][kind as usize & 1], ticks)
            }
        }
        self.inv_rev += 1;
    }

    /// A temporary consumable's ticks (a tincture, food) after what is worn lengthens them
    /// (`set::FX_DURATION`).
    pub fn lasting(&self, ticks: u32) -> u32 {
        ticks * (100 + duration_pct(&self.set_fx.map(|v| v as i32))) / 100
    }

    /// Whether drinking this potion leaves it where it was (`set::FX_POTION_SAVE`, Alchemist):
    /// health and mana potions and tinctures only. Elixirs, Fortune, pouches, containers and
    /// anything else that pays are never drunk through here, so never kept. The effect and its
    /// cooldown come all the same, so nothing can be drunk faster.
    pub fn keeps_potion(&self, seed: u64, tick: u32, kind: u8) -> bool {
        let chance = (self.set_fx[crate::set::FX_POTION_SAVE] as u32).min(crate::set::POTION_SAVE_MAX as u32);
        kind <= 3 && chance > 0 && below(roll(seed ^ (self.id as u64) << 24 ^ kind as u64, tick, P_POTION), 100) < chance
    }

    pub fn max_hp(&self) -> i32 {
        self.stats[HP] as i32
    }

    pub fn max_mp(&self) -> i32 {
        self.stats[MP] as i32
    }

    /// Status effects on it, one bit each.
    pub fn smask(&self) -> status::Mask {
        status::mask(&self.status)
    }

    pub fn speed(&self) -> Fx {
        let m = self.smask();
        status::move_speed(move_speed(status::spd(self.stats[SPD], m)), m)
    }

    /// Every worn item's enchantments with this effect, summed, after the effect's cap
    /// (`item::effect_cap`).
    /// What its worn sets give of an enchantment effect (before the cap).
    pub fn set_effect(&self, e: Effect) -> i32 {
        crate::set::fx_of(e).map_or(0, |i| self.set_fx[i] as i32)
    }

    pub fn worn_sum(&self, e: Effect) -> i32 {
        item::capped(e, self.equip.iter().filter_map(|&g| item::item(g)).map(|i| i.mods.sum(e)).sum::<i32>() + self.set_effect(e))
    }

    /// The ability its worn ability item gives (its style), or the class's standard one.
    pub fn ability(&self) -> &'static Ability {
        item::worn_ability(self.class, self.equip[item::ABILITY as usize])
    }

    /// One second's worth of healing at full strength, in points.
    pub fn heal_cap(&self, knob_pct: i32) -> i32 {
        (self.max_hp() as i64 * heal_cap_pct(self.class) as i64 * knob_pct as i64 / 10_000).max(1) as i32
    }

    /// Heal by `amount` from something that heals over time: in full while `heal_left` lasts,
    /// a quarter past it. Returns what it healed.
    pub fn soak(&mut self, amount: i32) -> i32 {
        if amount <= 0 || self.hp >= self.max_hp() {
            return 0;
        }
        let full = amount.min(self.heal_left.max(0));
        self.heal_left -= full;
        let got = (full + (amount - full) * OVERHEAL_PCT / 100).min(self.max_hp() - self.hp);
        self.hp += got;
        got
    }

    /// Wisdom as abilities see it: raised by Attuned enchantments (RotMG's stat-mod
    /// multiplier).
    pub fn ability_wis(&self) -> u16 {
        (self.stats[WIS] as i32 * (100 + self.worn_sum(Effect::StatMod)) / 100).clamp(0, 9999) as u16
    }

    pub fn weapon_def(&self) -> &'static Weapon {
        wielded(self.class, self.equip[0])
    }

    pub fn fire_period(&self) -> u16 {
        let (dex, rate) = status::fire(self.stats[DEX], self.fire_spec().rate_pct, self.smask());
        fire_period_q8(dex, rate)
    }

    /// How the worn weapon fires, its enchantments included.
    pub fn fire_spec(&self) -> item::FireSpec {
        item::fire_spec(self.class, self.equip[0])
    }

    /// The worn weapon's enchantments.
    pub fn weapon_mods(&self) -> item::Mods {
        item::item(self.equip[0]).map_or(item::Mods::default(), |i| i.mods)
    }

    pub fn can_fire(&self) -> bool {
        self.fire_cd < 256
    }

    /// How long an enemy's status effect lasts on this character, in tenths of a second,
    /// after what it wears shortens it (`set::FX_RESIST`, Nullstone).
    pub fn resisted(&self, secs_x10: u32) -> u32 {
        (secs_x10 * (100 - (self.set_fx[crate::set::FX_RESIST] as i32).clamp(0, crate::set::RESIST_MAX)) as u32 / 100).max(1)
    }

    /// Expected damage per second against no Defence, for a resident's planning.
    pub fn dps(&self) -> i64 {
        let w = self.fire_spec();
        weapon_avg(self.weapon_def(), self.weapon, self.stats[ATT]) as i64 * (100 + self.weapon_mods().sum(Effect::Damage)) as i64 / 100 * w.dmg_pct as i64 / 100 * w.shots as i64 * 256 * TICK_HZ as i64
            / self.fire_period() as i64
    }

    /// Tier of the worn ability item, or None with the slot empty.
    pub fn ability_tier(&self) -> Option<u8> {
        item::item(self.equip[item::ABILITY as usize]).map(|i| i.power())
    }

    /// Stats from class, seed and level, plus prestige and what is worn. Health and mana keep
    /// their values, capped at the new maximums.
    pub fn recompute(&mut self) {
        let mut s = stats_at(self.class, self.seed, self.level);
        for (v, b) in s.iter_mut().zip(prestige_bonus(&self.prestige)) {
            *v += b;
        }
        for (v, b) in s.iter_mut().zip(elixir_bonus(&self.elixirs)) {
            *v += b;
        }
        // Class mastery: the account's, small, and for good.
        for (v, b) in s.iter_mut().zip(crate::legacy::mastery_bonus(self.mastery)) {
            *v += b as u16;
        }
        // What worn gear adds, then the enchantments that work on that: more of a stat's
        // gear bonus (Relative), or part of one stat's bonus turned into another (Convert).
        let mut gear = [0i32; STAT_COUNT];
        for worn in self.equip.iter().filter_map(|&id| item::item(id)) {
            for (g, bonus) in gear.iter_mut().zip(worn.bonus()) {
                *g += bonus as i32;
            }
        }
        // Sets: read afresh from what is worn, so a swap can never leave a bonus behind.
        let sets = crate::set::bonus(&self.equip);
        for (g, bonus) in gear.iter_mut().zip(sets.stats) {
            *g += bonus;
        }
        self.set_dmg = sets.dmg_pct.clamp(-100, 1000) as i16;
        for (o, v) in self.set_fx.iter_mut().zip(sets.fx) {
            *o = v.clamp(0, 1000) as i16;
        }
        for on in 0..crate::set::ON_COUNT {
            if !sets.procs.iter().any(|p| p.0.on as usize == on) {
                self.set_count[on] = 0;
                if on == crate::set::ON_MANA as usize {
                    self.mana_spent = 0;
                }
            }
        }
        self.set_attack = sets.procs.iter().any(|p| p.0.on == crate::set::ON_ATTACK);
        if !sets.procs.iter().any(|p| p.0.echo_ticks > 0) {
            self.echo_count = 0;
        }
        let base = gear;
        let (mut rel, mut conv) = ([0i32; STAT_COUNT], [[0i32; STAT_COUNT]; STAT_COUNT]);
        for worn in self.equip.iter().filter_map(|&id| item::item(id)) {
            for (e, v) in worn.mods.effects() {
                match e {
                    Effect::Relative(st) => rel[st] += v,
                    Effect::Convert(a, b) => conv[a][b] += v,
                    _ => {}
                }
            }
        }
        // Each percentage is capped across the worn items (`item::effect_cap`).
        for st in 0..STAT_COUNT {
            gear[st] += base[st].max(0) * item::capped(Effect::Relative(st), rel[st]) / 100;
            for b in 0..STAT_COUNT {
                if conv[st][b] != 0 {
                    let moved = base[st].max(0) * item::capped(Effect::Convert(st, b), conv[st][b]) / 100;
                    gear[st] -= moved;
                    gear[b] += moved * item::stat_unit(b) / item::stat_unit(st);
                }
            }
        }
        // Gear adds in full (Austin, 2026-12-13: the cap is on the class's own stats,
        // `class::base_cap`, so gear builds can stand out).
        // Food adds flat, after everything gear does.
        if let Some(f) = item::FOODS.get((self.food as usize).wrapping_sub(1)).filter(|_| self.food_ticks > 0) {
            for (st, v) in f.stats {
                gear[st] += v as i32;
            }
        }
        for (stat, g) in s.iter_mut().zip(gear) {
            *stat = (*stat as i32 + g).clamp(0, 9999) as u16;
        }
        // Equilibrium (`set::FX_EQUAL`): a conversion. Part of the gap between the highest and
        // the lowest of the six combat stats moves from the highest to the lowest, capped, so
        // the total stays the same (2026-12-15; it used to add to the lowest). The first of
        // equal stats is taken, so the result is the same every time.
        let eq = self.set_fx[crate::set::FX_EQUAL] as i32;
        if eq > 0 {
            let (lo, hi) = (ATT..STAT_COUNT).fold((ATT, ATT), |(lo, hi), k| (if s[k] < s[lo] { k } else { lo }, if s[k] > s[hi] { k } else { hi }));
            let moved = ((s[hi] - s[lo]) as i32 * eq.min(50) / 100).min(crate::set::EQUALIZE_MAX) as u16;
            s[lo] += moved;
            s[hi] -= moved;
        }
        self.stats = s;
        self.weapon = item::item(self.equip[0]).map_or(0, |i| i.power());
        self.hp = self.hp.min(self.max_hp());
        self.mp = self.mp.min(self.max_mp());
    }

    /// Recompute stats, and fill health and mana.
    fn refresh(&mut self) {
        self.recompute();
        self.hp = self.max_hp();
        self.mp = self.max_mp();
    }

    pub fn alive(&self) -> bool {
        self.dead_until == 0
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Camp {
    pub pos: V2,
    pub tier: u8,
    /// Which realm it is in.
    pub realm: u8,
    /// A boss lives here.
    pub boss: bool,
}

/// Loot on the ground. Only the character whose kill it came from can see or open it, except
/// a `PUBLIC` bag (a permadeath's), which anyone can.
#[derive(Clone, Copy, Debug)]
pub struct Bag {
    pub pos: V2,
    pub items: [Gear; BAG_SLOTS],
    pub owner: u32,
    pub expires: u32,
    /// The instance id beside each slot (`copies.rs`).
    pub tags: [copies::Tag; BAG_SLOTS],
    /// A restored bag waiting for its owner to be online (`bag_store.rs`): the seconds it has
    /// left once put down. 0 for a bag lying in the world.
    pub waiting: u32,
}

/// How long a bag holding these lasts: a brown bag the Bag lifetime knob (`BAG_TTL`, 2 min by
/// default), every other colour (`item::bag_lasts_long`) 2.5 times that (5 min).
fn bag_ttl(items: &[Gear], secs_: i32) -> u32 {
    let base = secs(secs_.max(1) as u32);
    if item::bag_lasts_long(item::bag_color(items)) { base * BAG_TTL_LONG / BAG_TTL } else { base }
}

/// What a dying monster's loot table needs to know, for each character who rolls it.
/// LOOT-003 sources (`World::loot_log`): an ordinary kill, a realm elite (a lair's boss), a
/// dungeon's boss or miniboss, a world event boss, the Abyss's last boss, the general Untiered
/// pool (event and last boss), and dungeon table rows or content pools.
pub const LOOT_SRC_ORDINARY: u8 = 0;
pub const LOOT_SRC_ELITE: u8 = 1;
pub const LOOT_SRC_DUNGEON_BOSS: u8 = 2;
pub const LOOT_SRC_EVENT: u8 = 3;
pub const LOOT_SRC_FINAL: u8 = 4;
pub const LOOT_SRC_UT_POOL: u8 = 5;
pub const LOOT_SRC_TABLE: u8 = 6;
pub const LOOT_SRC_NAMES: [&str; 7] = ["ordinary kill", "realm elite", "dungeon boss", "event boss", "Abyss last boss", "Untiered pool", "dungeon table / pool"];

struct KillLoot {
    idx: u32,
    tier: u8,
    boss: bool,
    loot: u8,
    /// Which enemy it was, for its dungeon's own loot table.
    kind: u16,
    pocket: u8,
    at: V2,
    final_boss: bool,
    /// The world event's boss: 1 an ordinary one, 2 a holiday season's.
    event: u8,
    /// What its gear drops go by (`item::gear_tier_for`): its tier, or its dungeon's danger
    /// when that is higher (11-20).
    danger: u8,
    /// The boss whose death clears an ordinary dungeon (the last of its cast; not the Abyss).
    clears: bool,
}

/// A way into a dungeon instance. It does not last.
#[derive(Clone, Copy, Debug)]
pub struct Portal {
    pub pos: V2,
    pub dungeon: u8,
    pub pocket: u8,
    pub expires: u32,
}

/// One dungeon instance: a pocket of the map, its monsters, and whether it is in use.
#[derive(Clone, Copy, Debug)]
pub struct Instance {
    pub open: bool,
    pub dungeon: u8,
    pub close_at: u32,
    /// Index of its first monster, and how many it has: the minions (and the Abyss's stage
    /// bosses) at the pocket's homes, then the boss.
    pub first: u32,
    pub count: u32,
    /// What its map was generated from. Clients are told it by the portal.
    pub seed: u32,
    /// The tick it was opened at.
    pub opened: u32,
}

/// A place the realm's seed chose for a standing portal, which reopens after a rest.
#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub pos: V2,
    pub dungeon: u8,
    pub next: u32,
    /// An Overgrown site past the Wilderness Ditch: its portal stands for good, and a fresh
    /// instance opens behind it as soon as the last one closes.
    pub fixed: bool,
    /// The realm it stands in: it opens portals only while that realm is up.
    pub realm: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Monster {
    pub camp: u32,
    /// The dungeon pocket it belongs to, or 255 for the open realm.
    pub pocket: u8,
    /// Which of the content pack's enemies it is.
    pub kind: u16,
    /// Its current phase, and ticks spent fighting in it: attacks are timed off this clock.
    pub phase: u8,
    pub clock: u32,
    pub tier: u8,
    /// What its health, damage and Defence go by (`monster_hp` and the rest): its tier,
    /// or a dungeon's `danger` when that is higher (up to 20).
    pub danger: u8,
    pub home: V2,
    pub pos: V2,
    pub hp: i32,
    pub target: u32,
    pub fire_cd: u16,
    pub volleys: u32,
    /// 0 while alive, otherwise the tick of respawn.
    pub respawn_at: u32,
    /// Stunned until this tick: no moving, no firing.
    pub stun_until: u32,
    /// Stasis cannot land again before this tick (it lasts, then the monster is immune a while).
    pub stasis_free: u32,
    /// Hex a Mage's weapon built on it (`class::HEX_*`), as of tick `hex_at`; read it with
    /// `Monster::hex` (it fades on its own after a while).
    pub hex: u8,
    pub hex_at: u32,
    /// Status effects, ticks left of each (`status::*`): what players' hits put on it.
    pub status: status::Statuses,
    /// What it loses each second while Bleeding or Poisoned (`status::MONSTER_DOT`), and whose
    /// doing that is.
    pub dot: i32,
    pub dot_by: u32,
    /// The last draining cast that took health from it (a volley's key): one cast counts an
    /// enemy once, however many of its bullets strike it.
    pub leeched: u32,
    /// Contagion (`set::Proc::spreads`): how many times the poison it carries has spread
    /// before it (0: it did not come from a spreading device).
    pub infect: u8,
    /// The contagion chain its Poisoned came from (`World::chains`; 0: none). With `infect`,
    /// the generation of the device that gave it.
    pub chain: u32,
    /// Where it is walking to get around a wall, when `way_on`; see `kernel::nav`.
    pub way: V2,
    pub way_on: bool,
    /// Its last step got it nowhere (a wall or corner): plan a way round at once.
    pub stuck: bool,
    /// Could it see its target (no wall between) when it last looked?
    pub sees: bool,
    /// Health scale in percent: dungeon monsters grow with the party inside (`party_hp_pct`).
    pub hp_pct: u16,
    /// Ticks since it last had a target (capped): a boss only heals once it has been calm for
    /// `BOSS_CALM_SECS`.
    pub calm: u16,
    /// The tick it last lost health (`--regen-after-hurt`: an ordinary monster heals only
    /// `REGEN_AFTER_HURT_SECS` after this).
    pub hurt_at: u32,
    /// Ticks it has been fighting without a rest: what `Enrage` counts.
    pub fight: u32,
    /// The phase whose opening (guard, shield, adds, hazard) has happened, plus one; 0: none.
    pub staged: u8,
    /// What is left of its phase's shield, and the tick its time runs out. (On a fallen add,
    /// `shield_until` is when it fell: its place is free a second later.)
    pub shield: i32,
    pub shield_until: u32,
    /// The monster that called it in (an add), or NONE.
    pub master: u32,
    /// Its stagger meter (`monster::Stagger`): damage taken since `stagger_from`; nothing
    /// fills it before `stagger_rest`.
    pub stagger: i32,
    pub stagger_from: u32,
    pub stagger_rest: u32,
    /// Enemy forms (`Phase::becomes`): how many times it has changed this fight, and the
    /// enemy row it was before the first.
    pub forms: u8,
    pub first_kind: u16,
    /// The last piercing player volleys that struck it (`Volley::volley_key`) and, for each,
    /// which of its bullets did: a piercing bullet strikes each monster once, however many it
    /// passes through at the same time and however many other piercing bullets are inside it.
    pub struck_by: [u32; MON_PIERCE_MEMORY],
    pub struck_bits: [u64; MON_PIERCE_MEMORY],
}

/// One firing event. Every bullet in it is a pure function of these fields and the tick,
/// so a client that receives the volley can draw and collide all of its bullets by itself.
#[derive(Clone, Copy, Debug)]
pub struct Volley {
    pub origin: V2,
    pub start: u32,
    pub base: Angle,
    pub spread: Angle,
    pub count: u8,
    /// Which of the content pack's shots its bullets are: speed, life, size and path.
    pub shot: u16,
    pub dmg: i32,
    pub owner: u32,
    pub hostile: bool,
    /// Bit i is set while bullet i has not hit anything.
    pub live: u64,
    pub flags: u8,
    /// Ticks a monster hit by this volley is stunned for.
    pub stun: u16,
    /// How long its bullets live, in ticks: the shot type's life, stretched by a weapon's
    /// range enchantment. `far` is that stretch in tenths, for clients (see `VF_FAR_SHIFT`).
    pub life: u16,
    pub far: u8,
    /// Chaining shots only (`V_CHAIN`): the monsters the chain has already struck. A
    /// piercing bullet's memory is on the monsters it struck (`Monster::struck_by`).
    pub pierced: [u32; 6],
    /// A status effect its bullets give what they hit (`status::*`; `u8::MAX`: none), for
    /// this many tenths of a second.
    pub inflict: u8,
    pub inflict_x10: u8,
    /// Jumps a chaining shot has left (`ShotDef::chain`), once it is a jump itself
    /// (`V_CHAIN`): then `pierced` holds the monsters the chain has already struck.
    pub chain: u8,
    /// Drain (`Ability::leech`): health each enemy struck gives back, and how many more may.
    pub leech: (u16, u8),
}

/// The bullets carry on through what they hit.
pub const V_PIERCE: u8 = 1;
/// Sent to clients as an event even though a character fired it: an ability.
pub const V_EVENT: u8 = 2;
/// Not bullets at all: a healing ring, for clients to draw.
pub const V_HEAL: u8 = 4;
/// A weapon's attack: the weapon's on-hit enchantments apply.
pub const V_WEAPON: u8 = 8;
/// One jump of a chaining shot: it never strikes what the chain already struck.
pub const V_CHAIN: u8 = 0x20;
/// A Mage's orb: each enemy struck detonates its Hex (`class::HEX_*`). Kernel only.
pub const V_HEX: u8 = 0x80;

impl Monster {
    /// The Hex it carries at `tick` (`class::hex_now`).
    #[inline]
    pub fn hex(&self, tick: u32) -> u8 {
        if self.hex == 0 { 0 } else { crate::class::hex_now(self.hex, tick.wrapping_sub(self.hex_at)) }
    }

    /// Whether bullet `bit` of the piercing volley `key` has struck it.
    #[inline]
    pub fn struck(&self, key: u32, bit: u64) -> bool {
        self.struck_by.iter().position(|&k| k == key).is_some_and(|i| self.struck_bits[i] & bit != 0)
    }

    /// Remember that bullet `bit` of the piercing volley `key` struck it: the volley's entry if
    /// it has one, else a new entry in place of the oldest.
    pub fn strike(&mut self, key: u32, bit: u64) {
        if let Some(i) = self.struck_by.iter().position(|&k| k == key) {
            self.struck_bits[i] |= bit;
        } else {
            self.struck_by.rotate_right(1);
            self.struck_bits.rotate_right(1);
            (self.struck_by[0], self.struck_bits[0]) = (key, bit);
        }
    }

    /// A monster at full health at `home`.
    pub fn new(camp: u32, pocket: u8, kind: u16, tier: u8, home: V2, content: &Content) -> Monster {
        let mut m = Monster { camp, pocket, kind, phase: 0, clock: 0, tier, danger: tier, home, pos: home, hp: 0, target: NONE, fire_cd: 0, volleys: 0, respawn_at: 0, stun_until: 0, stasis_free: 0, hex: 0, hex_at: 0, status: [0; status::COUNT], dot: 0, dot_by: NONE, leeched: 0, infect: 0, chain: 0, way: home, way_on: false, stuck: false, sees: true, hp_pct: 100, calm: 0, hurt_at: 0, fight: 0, staged: 0, shield: 0, shield_until: 0, master: NONE, stagger: 0, stagger_from: 0, stagger_rest: 0, forms: 0, first_kind: kind, struck_by: [0; MON_PIERCE_MEMORY], struck_bits: [0; MON_PIERCE_MEMORY] };
        m.hp = m.max_hp(content);
        m
    }

    /// What players are shown of its encounter state (`protocol::MS_*`): staggered after
    /// its shield broke, untouchable, shielded, enraged; 0 for none of these.
    pub fn state(&self, content: &Content, tick: u32) -> u8 {
        let def = content.monster(self.kind);
        let shielded_phase = def.phases.get(self.phase as usize).is_some_and(|p| p.shield.is_some());
        let exposed = status::has(status::mask(&self.status), status::EXPOSED);
        if tick < self.stun_until && exposed && ((shielded_phase && self.shield == 0 && self.staged != 0) || (def.stagger.is_some() && tick < self.stagger_rest)) {
            4
        } else if status::has(status::mask(&self.status), status::INVULNERABLE) {
            2
        } else if self.shield > 0 {
            1
        } else if def.enrage.is_some_and(|e| self.fight >= secs(e.secs as u32)) {
            3
        } else {
            0
        }
    }

    /// Back to the enemy row it was before its first form (`Phase::becomes`).
    fn unform(&mut self) {
        if self.forms > 0 {
            (self.kind, self.forms) = (self.first_kind, 0);
        }
        (self.stagger, self.stagger_rest) = (0, 0);
    }

    pub fn max_hp(&self, content: &Content) -> i32 {
        (monster_hp(self.danger) as i64 * content.monster(self.kind).hp_pct as i64 * self.hp_pct as i64 / 10_000) as i32
    }
}

/// A dungeon monster's health, in percent, with `n` characters (players or residents) in
/// its dungeon: each one past the first adds `PARTY_HP_PCT`, counting up to `PARTY_HP_MAX`.
pub fn party_hp_pct(n: usize) -> u16 {
    party_hp_pct_at(n, PARTY_HP_PCT)
}

/// The same with `per` percent a character (the live "Health per player" knob).
pub fn party_hp_pct_at(n: usize, per: u32) -> u16 {
    (100 + per * (n.clamp(1, PARTY_HP_MAX) as u32 - 1)).min(u16::MAX as u32) as u16
}

impl Volley {
    /// A number for bullet `b` of this volley, the same every tick it lives.
    pub fn bullet_key(&self, b: u8) -> u32 {
        // The shot type too, so a weapon volley and a cast fired from the same spot in the
        // same tick are different bullets; and whether it is a device's, so an Echo Chamber
        // echo fired in the tick of a new attack, from the same spot at the same aim, is not
        // taken for that attack's bullet and lost (S39, 2026-12-15).
        let k = (self.start as u64) << 32 ^ (self.origin.x as u32 as u64) << 16 ^ self.origin.y as u32 as u64 ^ (self.base as u64) << 48 ^ (self.owner as u64) << 8 ^ b as u64 ^ (self.shot as u64) << 22 ^ ((self.flags & devices::V_DEVICE) as u64) << 56;
        (crate::rng::mix(k) >> 16) as u32 | 1
    }

    /// A number for the whole volley (its bullet 0's key): with a bullet's index, what a
    /// monster remembers of the piercing bullets that struck it (`Monster::struck_by`).
    pub fn volley_key(&self) -> u32 {
        self.bullet_key(0)
    }

    #[inline]
    pub fn angle(&self, i: u8) -> Angle {
        let offset = (2 * i as i32 - (self.count as i32 - 1)) * self.spread as i32 / 2;
        self.base.wrapping_add(offset as u16)
    }

    /// Position of bullet `i` at `age` ticks after the volley started.
    #[inline]
    pub fn bullet_at(&self, content: &Content, i: u8, age: u32) -> V2 {
        shot_pos(content.shot(self.shot), self.origin, self.angle(i), i, age)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct MonsterView {
    pub id: u32,
    pub pos: V2,
    pub hp: i32,
    pub tier: u8,
    /// It guards a boss lair (the boss or its guards): one to take on in a group.
    pub lair: bool,
    /// Nothing can hurt it just now (a survival phase, guards still standing): what a player
    /// sees as the pale ring round it.
    pub untouchable: bool,
}

/// Ground a player can see is about to hurt, or hurts now: an enemy's telegraph, pool or
/// trap. What the client draws, and so what a resident may know.
#[derive(Clone, Copy, Debug)]
pub struct HazardView {
    pub pos: V2,
    /// `device::MARK_*`: a ring round `pos`, or a cone or line from it along `heading`.
    pub shape: u8,
    pub len: Fx,
    /// A cone's whole arc in degrees; a line's whole width in tenths of a tile.
    pub width: u16,
    pub heading: Angle,
    /// Ticks it has been showing.
    pub age: u16,
    /// Players' shots can break it (`DeviceDef.hp`).
    pub breakable: bool,
}

impl HazardView {
    /// How deep inside it a spot is (0: outside): how far there is to go to be out of it.
    pub fn depth(&self, p: V2, margin: Fx) -> Fx {
        let d = self.pos.dist2(p).isqrt() as Fx;
        let reach = self.len + margin;
        if d >= reach {
            return 0;
        }
        let gap = self.pos.angle_to(p).wrapping_sub(self.heading);
        let gap = (gap as i64).min(65536 - gap as i64);
        match self.shape {
            crate::device::MARK_CONE => {
                let half = self.width as i64 * 65536 / 720;
                // The arc's edge, as a distance sideways at this range (10430 units a radian).
                let side = (d as i64 * (half - gap) / 10430) as Fx + margin;
                if d > ONE / 2 && side <= 0 { 0 } else { side.max(1).min(reach - d) }
            }
            crate::device::MARK_LINE => {
                if gap > 16384 {
                    return 0;
                }
                let across = (d as i64 * gap.min(16384) / 10430) as Fx;
                let half = tenths(self.width as i32) / 2 + margin;
                if across >= half { 0 } else { (half - across).min(reach - d) }
            }
            _ => reach - d,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BulletView {
    pub pos: V2,
    /// Displacement per tick.
    pub vel: V2,
    pub radius: Fx,
    pub age: u16,
    pub life: u16,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Quote {
    pub bid: i64,
    pub ask: i64,
    pub last: i64,
}

/// Every unit of gold and every item is minted and burned here. Nothing else creates value.
#[derive(Clone, Copy, Debug, Default)]
pub struct Ledger {
    pub gold_minted: i64,
    pub gold_burned: i64,
    pub minted: [u64; ITEM_COUNT],
    pub burned: [u64; ITEM_COUNT],
    /// Eggs and pets, by rarity (S46): checked by `World::pet_audit`, not by `audit`.
    pub eggs: pet_econ::EggLedger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Milestone {
    Level(u16),
    TierKill(u8),
    Weapon(u8),
}

/// A world first. The chronicle is the raw material for history, criers and chatter.
#[derive(Clone, Copy, Debug)]
pub struct ChronicleEntry {
    pub tick: u32,
    pub who: u32,
    pub what: Milestone,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TickStats {
    pub bullets: u32,
    pub volleys: u32,
    pub engaged: u32,
    pub deaths: u32,
}

pub struct World {
    pub cfg: WorldConfig,
    /// For screenshots and tests: where the realm portal drops everyone (in tiles), instead
    /// of the landing glade. The server sets it from `LOTL_LANDING=x,y`.
    pub landing_at: Option<(i32, i32)>,
    /// Each realm's collapse: elites slain since it last opened, the tick it collapses (0
    /// while it is not collapsing) and the tick it opens again (0 while it is open).
    pub elites: [u32; REALMS],
    pub closing_at: [u32; REALMS],
    pub closed_until: [u32; REALMS],
    /// Which realms are up. The first always is; another opens when those before it fill
    /// (`REALM_CAP`), and closes again after standing empty for `REALM_IDLE_SECS`.
    pub realm_up: [bool; REALMS],
    pub realm_empty_since: [u32; REALMS],
    /// The Abyss gates standing open, a bit for each, by realm.
    pub gates_open: [u8; REALMS],
    /// Where each realm's camps and monsters sit (`RealmBlock`).
    pub realm_blocks: [RealmBlock; REALMS],
    /// How many islands each realm has had: the next one's seed is `realm_seed_n(.., made)`.
    pub realm_made: [u32; REALMS],
    /// Realms being rebuilt on the side (`regen_async`): the new island arrives here.
    realm_next: [Option<std::sync::mpsc::Receiver<terrain::Island>>; REALMS],
    /// Build new islands on a thread of their own, not in the tick (servers: a full island
    /// takes a few hundred milliseconds). Off by default, so tests stay deterministic.
    pub regen_async: bool,
    /// Counts realm rebuilds: a server sends clients the new seeds and camps when it moves.
    pub map_rev: u32,
    /// The content pack this world runs: its shots, enemies and dungeons. Swapping it for
    /// another between ticks is allowed (the editor does), as long as every monster's kind
    /// still exists in the new one.
    pub content: Arc<Content>,
    /// Live tuning (`lw_shared::tune`): set by the server from the dev client. At its
    /// defaults it changes nothing.
    pub tune: Tune,
    /// The loot configuration kills roll by (`loot::LootConfig`): `loot::LIVE`, unless the
    /// server was started with `--loot-candidate` (`loot::CANDIDATE`, experimental, for
    /// balancing tests only). Server-side only: the client never rolls loot.
    pub loot: &'static crate::loot::LootConfig,
    /// The egg configuration (`pet::EggConfig`): `pet::EGG_LIVE` unless the server was started
    /// with `--egg-formula-c`, `--egg-incubator-top` or `--egg-hatch-up` (experimental, S46).
    pub egg_cfg: crate::pet::EggConfig,
    /// S59 candidates (rarity by danger, gathering scale, forge upgrades in bars), all off by
    /// default (`progression::EconConfig::LIVE`); set by the server's `--*-candidate` flags.
    pub econ_cfg: crate::progression::EconConfig,
    /// `--ut-exclusive`: the items that roll a blank in the general Untiered pool, worked out
    /// once from the content on first use (`sources::exclusive_candidates`).
    ut_blank: Option<std::sync::Arc<std::collections::BTreeSet<crate::item::DefId>>>,
    /// LOOT-003 measurement only (None in play): every kill's loot before the mode multiplier,
    /// as (source, danger, looter's loot percent, resident, item); `LOOT_SRC_*` name the sources.
    pub loot_log: Option<Vec<(u8, u8, u32, bool, item::Gear)>>,
    pub tick: u32,
    pub side: Fx,
    pub terrain: Terrain,
    /// The lobby's centre: the one safe place, where characters appear and return to.
    pub town: V2,
    pub bags: Vec<Bag>,
    /// Goes up whenever a `PUBLIC` bag comes, changes or goes: everyone's inventory is resent.
    pub public_rev: u32,
    /// Characters that died for good since the server last looked (it takes them).
    pub fallen: Vec<Fallen>,
    /// Set when something happened that must reach the disk now, not at the next timed save
    /// (a softcore death: a crash before the save would bring the destroyed pack back). The
    /// server takes it and saves at once.
    pub save_soon: bool,
    /// Goods from damaged saves that had nowhere to go (`pay_out_offer`): for the operators.
    pub unplaced: u64,
    /// Gold paid back for insurance cover bought before insurance was removed.
    pub insurance_refunded: i64,
    /// Who has hurt each wounded monster and how much (by monster index): who shares its
    /// loot and XP when it dies. Dropped when it dies or heals back to full.
    pub dealt: std::collections::HashMap<u32, Vec<(u32, i32)>>,
    pub portals: Vec<Portal>,
    pub instances: Vec<Instance>,
    /// Live dungeon layouts (EDIT-004): overlays the server keeps in its data folder, saved by
    /// admins in game. Each overrides the content pack's overlay for its dungeon at the next
    /// opening. Set by the server; the kernel never reads files.
    pub layouts: Vec<lw_shared::layout::Overlay>,
    /// Per instance slot: the overlay it was laid with, where that is not what the content
    /// pack says (a live layout, or an admin's edits in this opening), and a count that moves
    /// on whenever it changes. Clients inside are sent it (`S_LAYOUT`): they lay the same.
    pub slot_layout: Vec<Option<lw_shared::layout::Overlay>>,
    pub slot_layout_ver: Vec<u32>,
    /// The realm prefabs (places) new islands are built with: the content pack's, with the
    /// ones admins edited live (EDIT-009) in their place. Set through `set_place`.
    pub places: Vec<terrain::PoiDef>,
    /// Moves on whenever a place is edited live: the server sends the edited places to
    /// everyone (`S_PLACE`), and clients lay them as the server did.
    pub places_ver: u32,
    pub sites: Vec<Site>,
    pub chars: Vec<Character>,
    pub camps: Vec<Camp>,
    pub monsters: Vec<Monster>,
    pub volleys: Vec<Volley>,
    pub market: Market,
    /// The players' Market (the residents' commodity market is `market`).
    pub exchange: Exchange,
    /// Each character's bank: six chests of eight slots, kept in their hideout.
    /// Each character's bank: its length is how many slots it has (`town::VAULT_START` and
    /// up, a multiple of `town::VAULT_STEP`).
    pub vaults: Vec<Vec<Gear>>,
    /// Item instance ids, beside every slot that can hold gear (`copies.rs`).
    pub inst: copies::Instances,
    /// Each character's insured items (the Fatekeeper): kept through the next death, then
    /// the cover is used up. Matched by value, so an item that leaves (sold, traded) or changes
    /// (forged, re-enchanted: it is worth more now) is no longer covered; `prune_insured`
    /// drops such entries.
    pub insured: Vec<Vec<Gear>>,
    /// Each character's mode changes, oldest first (`modes`; saved as `modes=`). By id;
    /// missing: none.
    pub mode_history: Vec<Vec<modes::ModeChange>>,
    /// The tick each character last went offline (their Market offers pause after days away).
    pub away_since: Vec<i64>,
    /// What each character last looked up on the exchange.
    pub watching: Vec<u64>,
    /// The last bank/shop/Market refusal per character: why (`town::REFUSE_*`) and a count
    /// that changes with each, so the same reason twice still reaches the client (REV-016).
    pub trade_refused: Vec<(u8, u8)>,
    /// Characters whose saved loot bags were just put down at their feet (`place_waiting_bags`),
    /// and how many: the server tells them where those bags came from (Austin 2026-12-18 saw
    /// bags in Pocket Dim at login and could not tell why).
    pub bags_returned: Vec<(u32, u8)>,
    pub ledger: Ledger,
    pub chronicle: Vec<ChronicleEntry>,
    /// Each character's eggs and pets, by character id (shorter when the last have none).
    pub pets: Vec<crate::pet::Book>,
    /// Each character's crafting stations (by id; missing: all at tier 1).
    pub workshops: Vec<crate::workshop::Workshop>,
    /// Each character's `/dps` meter (grown as needed; see `dummies`).
    pub dps: Vec<dummies::Dps>,
    /// Each character's gathering (grown as needed; see `gathering`).
    pub gathering: Vec<gathering::Gathering>,
    /// Pieces taken from each node (GATH-011), by (realm seed, tile x, tile y); saved with the
    /// world (`nodes_text`). A node's capacity is rolled from the same key.
    pub nodes_taken: std::collections::BTreeMap<(u64, i32, i32), u16>,
    /// Bumped whenever a node gives a piece (the server saves when it moves).
    pub nodes_rev: u32,
    /// Each character's daily missions, battle pass and login calendar (the account's,
    /// with whoever plays; by id, missing: none yet).
    pub journeys: Vec<crate::journey::Journey>,
    /// Each account's permanent record (`legacy.rs`), held by its playing character.
    pub legacies: Vec<crate::legacy::Legacy>,
    /// Who asked to see their record, how many times and at which tick (`ask_legacy`): the
    /// server sends it for a few ticks after. Not saved.
    pub legacy_asks: Vec<(u32, u32)>,
    /// Today, as the server's clock says (UTC days since 1970; 0 until it says), and the
    /// holiday season it falls in.
    pub today: u32,
    pub season: u8,
    /// The world event: a boss out in a realm for a while.
    pub event: journeys::WorldEvent,
    /// Lines for everyone (world events), for the server to put in chat.
    pub news: Vec<String>,
    /// Open player-to-player trades (`barter`), asks waiting for an answer, and per character
    /// the trade state's revision and how their last trade ended (and with whom).
    pub barters: Vec<barter::Barter>,
    pub barter_asks: Vec<barter::Ask>,
    /// Finished player-to-player trades, oldest first, for the server's `trades.tsv` (OPS-08):
    /// drained by the server; the oldest half goes if it is not (`barter::DONE_MAX`).
    pub barters_done: Vec<barter::Done>,
    pub barter_rev: Vec<u32>,
    pub barter_end: Vec<(u8, u32)>,
    pub stats: TickStats,
    /// Things destroyed by softcore deaths since the world began (pack items and quick-slot
    /// consumables), for tests and the economy report.
    pub lost_to_death: u64,
    /// What players made, spent and lost, by character mode (`econ.rs`).
    pub econ: econ::Econ,
    /// Which currency flow a reward's gold counts toward (`econ::FLOWS`), set by its caller.
    pub(crate) reward_flow: usize,
    /// Eggs and pets made, moved and lost, by who (`pet_econ.rs`, S46).
    pub pet_econ: pet_econ::PetEcon,
    /// The residents' economy and the abuse signals (`watch.rs`).
    pub watch: watch::Watch,
    /// Origins of the volleys created this tick: what replication would send as events.
    pub spawned: Vec<V2>,
    /// The volleys created this tick, in full: replication sends each one once as an event.
    pub new_volleys: Vec<Volley>,
    /// Everything characters have left standing (`devices.rs`); a slot with `live` false is free.
    pub devices: Vec<devices::Device>,
    /// Where this tick's decoys stand, and how many devices enemy bullets can hit.
    taunts: Vec<V2>,
    /// Monsters whose adds were alive last tick (`Adds::guarded`), and this tick's phase
    /// openings waiting for the monster pass to end: adds to call, hazards to place.
    warded: Vec<u32>,
    /// Bosses whose dungeon objectives still stand (as of the last device pass).
    sealed: Vec<u32>,
    /// DUNG-015: per instance slot, whether its hall's gate stands shut (its boss is sealed).
    /// Sent to clients with the portals (`hall_bits`).
    pub hall_shut: Vec<bool>,
    calls: Vec<(u32, crate::monster::Adds)>,
    hazards: Vec<(u32, crate::monster::Hazard)>,
    /// Telegraphed attacks whose mark is showing: (monster, phase, attack, aim, tick made).
    /// The attack fires at this aim when its time comes; one not listed does not fire.
    winds: Vec<(u32, u8, u8, Angle, u32)>,
    /// Devices to place after the character pass: owner, kind, where, power, the piece whose
    /// proc it is, its contagion generation and its chain (`chains`; 0 none).
    deploys: Vec<(u32, u16, V2, i32, item::DefId, u8, u32)>,
    /// Attack echoes waiting to fire (Echo Chamber): the tick, the wearer, the worn piece whose
    /// echo it is, and the volley to fire again (its damage already the echo's share). One
    /// whose wearer has died, left or taken the piece off by then does not fire.
    pub(crate) echoes: Vec<(u32, u32, item::DefId, Volley)>,
    /// Set while a device's own damage is being dealt: a kill it makes fires no set proc, so
    /// what a proc leaves can never feed itself.
    pub(crate) by_device: bool,
    targets: u32,
    /// Enemy devices with health this tick: hazards players can destroy.
    foe_targets: u32,
    /// The hit being applied ignores Defence: set round a bullet's hit by the volley step.
    armor_pierce: bool,
    /// The hit behind the status effect being given, and whose it was: what a monster's
    /// Bleeding or Poisoned is a share of (`inflict_monster`).
    dot_from: (i32, u32),
    /// The spread count of the device whose pulse is giving a status right now (contagion),
    /// and of the device whose pulse is hurting a monster right now; 0 otherwise.
    pub(crate) dot_gen: u8,
    /// The contagion chain whose device is giving Poisoned right now (0: none).
    pub(crate) dot_chain: u32,
    /// Monsters whose Hex an orb detonated this tick, and how much (`hex_detonate`): every
    /// spark of the burst that lands this tick counts the same Hex; it is spent, and its
    /// Curse or Petrify given, once the tick's bullets are done (`hex_flush`).
    hex_spent: Vec<(u32, u8)>,
    /// Live contagion chains (`set::Proc::spreads`), by id: each started by one kill and
    /// bounded by its proc's limits. Dropped `CHAIN_IDLE` after their last infection.
    pub chains: std::collections::BTreeMap<u32, devices::Chain>,
    pub(crate) chain_next: u32,
    commands: Vec<(u32, Command)>,
    char_grid: Grid,
    /// Every living online character, town included: what residents steer around.
    crowd_grid: Grid,
    mon_grid: Grid,
    /// Idle monsters out of everyone's reach, skipped by the step (dormancy.rs).
    pub dorm: dormancy::Dormancy,
    bullet_grid: Grid,
    bullets: Vec<BulletView>,
    entries: Vec<(u32, V2)>,
    refunds: Vec<Refund>,
    /// Heals cast this tick: where, how far, how much, and a status they give (or `u8::MAX`)
    /// for how many ticks.
    heals: Vec<(V2, Fx, i32, u8, u16, bool, u32, u16)>,
    /// Who set right an objective of which boss: its loot is theirs too, if they are near.
    pub helped: Vec<(u32, u32)>,
    /// Where the visitors in the realm are this tick: nothing spawns within sight of them.
    hide: Vec<V2>,
    /// Which `WARM_CHUNK`-tile squares have a character within `WARM_REACH` squares this tick.
    /// A monster idling anywhere else is out of everyone's sight and reach: it skips its turn.
    warm: Vec<bool>,
    nav: Nav,
    level_seen: [bool; MAX_LEVEL as usize + 1],
    tier_seen: [bool; MAX_TIER as usize + 1],
    weapon_seen: [bool; MAX_WEAPON as usize + 1],
}

/// One bit per bullet of a volley.
#[inline]
fn live_mask(count: u8) -> u64 {
    if count >= 64 { !0 } else { (1u64 << count) - 1 }
}

#[inline]
fn in_safe(town: V2, p: V2) -> bool {
    p.dist2(town) <= sq(TOWN_RADIUS)
}

/// Swept test: does the segment p0..p1 pass within `r` of `c`? Stops fast bullets tunnelling.
#[inline]
fn seg_hit(p0: V2, p1: V2, c: V2, r: Fx) -> bool {
    let (dx, dy) = ((p1.x - p0.x) as i64, (p1.y - p0.y) as i64);
    let (fx, fy) = ((c.x - p0.x) as i64, (c.y - p0.y) as i64);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0 { 0 } else { ((fx * dx + fy * dy) * 4096 / len2).clamp(0, 4096) };
    let (qx, qy) = (fx - dx * t / 4096, fy - dy * t / 4096);
    qx * qx + qy * qy <= r as i64 * r as i64
}

/// Harsh ground (sand, snow, swamp) has its own kind of monster in each tier.
fn harsh(tile: u8) -> bool {
    matches!(tile, terrain::SAND | terrain::SNOW | terrain::SWAMP)
}

/// A random spot in danger ring `tier` for a monster to appear: open ground, not hard against
/// a wall, not in a boss lair, and out of sight of everyone in `hide`. A few tries from roll
/// `r`; None when they all fail (the caller tries again later).
fn find_spot(map: &Terrain, realm_k: usize, tier: u8, r: u64, hide: &[V2]) -> Option<V2> {
    let (island, realm) = (map.island, map.realm_center(realm_k));
    let band = terrain::ring_band(island);
    for attempt in 0..12u64 {
        let rr = mix(r ^ attempt.wrapping_mul(0x9E37_79B9));
        let dist = terrain::ring_start(island, tier as i32) + ONE + below(rr, (band - 2 * ONE).max(ONE) as u32) as Fx;
        let at = realm.step((rr >> 16 & 0xFFFF) as Angle, dist as i64);
        let t = map.at(at);
        if terrain::blocked(t) || matches!(t, terrain::SHALLOW | terrain::MARBLE) || map.ring(at) != tier {
            continue;
        }
        let near_wall = [(ONE, 0), (-ONE, 0), (0, ONE), (0, -ONE)].iter().any(|&(dx, dy)| map.at(V2::new(at.x + dx, at.y + dy)) == terrain::WALL);
        if near_wall || map.lair_at(at).is_some() || hide.iter().any(|h| h.dist2(at) < sq(SPAWN_HIDE)) {
            continue;
        }
        return Some(at);
    }
    None
}

/// The first island number from `from` on whose seed gives realm `k` a name `taken` says no.
fn unique_name_n(seed: u64, k: usize, from: u32, taken: impl Fn(usize) -> bool) -> u32 {
    (from..from + 1000).find(|&n| !taken(terrain::realm_name_index(terrain::realm_seed_n(seed, k, n)))).unwrap_or(from)
}

/// Where one realm's camps and monsters sit in `World::camps` and `World::monsters`: a block
/// each, with room to spare, so a realm rebuilt from a new seed fits back in the same place.
#[derive(Clone, Copy, Default, Debug)]
pub struct RealmBlock {
    pub camps: u32,
    pub camp_cap: u32,
    pub mons: u32,
    pub mon_cap: u32,
    /// How many of the block's monsters are real (the rest are spare room, always asleep).
    pub live: u32,
}

/// `World::monster_tag` worked out once for a pass over every monster.
pub struct MonsterTags {
    blocks: [(u32, u32); REALMS],
    end: u32,
    widest: u32,
}

impl MonsterTags {
    pub fn tag(&self, i: usize) -> u16 {
        let i = i as u32;
        if i < self.end {
            if let Some(&(from, _)) = self.blocks.iter().find(|&&(from, to)| i >= from && i < to) {
                return (i - from) as u16 & 0x7FFF;
            }
        }
        (self.widest + i.saturating_sub(self.end)) as u16 & 0x7FFF
    }
}

/// A camp slot nobody uses: spare room in a realm's block.
pub const NO_CAMP: Camp = Camp { pos: V2 { x: 0, y: 0 }, tier: 0, realm: u8::MAX, boss: false };

fn block_cap(n: usize) -> u32 {
    (n + n / 4 + 16) as u32
}

/// A monster slot nobody uses: asleep for good.
fn dormant(content: &Content) -> Monster {
    let mut m = Monster::new(NONE, 255, 0, 1, V2::new(0, 0), content);
    (m.hp, m.respawn_at) = (1, u32::MAX);
    m
}

/// Put a realm's camps and monsters (their camps counted from the block's start) in its block,
/// spare room asleep. More than fits (a rare seed) is left out.
fn lay_block(camps: &mut [Camp], monsters: &mut [Monster], b: &mut RealmBlock, c: Vec<Camp>, m: Vec<Monster>, content: &Content) {
    let (c0, m0) = (b.camps as usize, b.mons as usize);
    for k in 0..b.camp_cap as usize {
        camps[c0 + k] = c.get(k).copied().unwrap_or(NO_CAMP);
    }
    let live = m.len().min(b.mon_cap as usize);
    for k in 0..b.mon_cap as usize {
        monsters[m0 + k] = match m.get(k) {
            Some(&mon) if k < live => {
                let mut mon = mon;
                if mon.camp != ROAMER && mon.camp != NONE {
                    if mon.camp as usize >= b.camp_cap as usize {
                        mon.camp = NONE;
                    } else {
                        mon.camp += b.camps;
                    }
                }
                mon
            }
            _ => dormant(content),
        };
    }
    b.live = live as u32;
}

/// Everything that lives in realm `rk` as its island stands now: hunting grounds, lair bosses
/// and guards, point-of-interest camps, roamers, and the standing dungeon portals. Monsters'
/// camps count from 0 (`lay_block` moves them to the realm's block).
fn realm_stock(terrain: &Terrain, rk: usize, cfg: &WorldConfig, content: &Content, places: &[terrain::PoiDef], roamers_pct: i32) -> (Vec<Camp>, Vec<Monster>, Vec<Site>) {
    let seed = terrain.realm_seeds[rk];
    let inner = terrain::RING_INNER;
    let band = terrain::ring_band(cfg.side_tiles);
    let (mut camps, mut monsters) = (Vec::new(), Vec::new());
    let realm = terrain.realm_center(rk);
    // Hunting grounds: points over the danger rings where residents go to hunt. Nothing is
    // tied to them; the monsters roam whole rings (below).
    for k in 0..cfg.camps {
        let r = roll(seed, k, P_CAMP);
        let tier = 1 + below(r, MAX_TIER as u32) as u8;
        let dist = inner + band * (tier as i32 - 1) + below(roll(seed, k, P_CAMP + 1), band as u32) as Fx;
        // On open ground, never in a lair or against a wall: residents walk to these.
        let pos = find_spot(terrain, rk, tier, roll(seed, k, P_CAMP + 2), &[]).unwrap_or_else(|| realm.step((r & 0xFFFF) as Angle, dist as i64));
        camps.push(Camp { pos, tier, boss: false, realm: rk as u8 });
    }
    // Boss lairs: the boss in the middle of its arena, two guards with it. The further out
    // the lair, the later in the list of lair bosses its boss comes from.
    for (n, lair) in terrain.lairs.iter().filter(|l| l.realm as usize == rk).enumerate() {
        let k = camps.len() as u32;
        let (pos, tier) = (lair.center(), lair.ring.clamp(1, MAX_TIER));
        let r = roll(seed ^ 0x1A12, n as u32, P_CAMP);
        // The list of lair bosses spreads over rings 3-10; past 10 the last ones stand (and
        // most outer regions name a boss of their own).
        let span = 8;
        let pick = ((tier.min(10) as usize).saturating_sub(3) * content.lairs.len() / span + (r & 1) as usize).min(content.lairs.len() - 1);
        // A region with a boss of its own keeps its lairs for it: demon lords in hellscapes.
        let zone = terrain.zone(pos);
        let boss = content.regions.get(zone as usize).and_then(|reg| reg.boss).unwrap_or(content.lairs[pick]);
        monsters.push(Monster::new(k, 255, boss, tier, pos, content));
        for g in 0..2u64 {
            let home = V2::new(pos.x + if g == 0 { -tiles(3) } else { tiles(3) }, pos.y + tiles(2));
            monsters.push(Monster::new(k, 255, content.kind_in(tier, zone, false, mix(r ^ g)), tier, home, content));
        }
        camps.push(Camp { pos, tier, boss: true, realm: rk as u8 });
    }
    // Points of interest hold camps of their own, as dangerous as the ring they stand in,
    // of the enemies the prefab names (or the ring's own).
    for (s, site) in terrain.pois.iter().filter(|p| p.realm as usize == rk).enumerate() {
        let Some(def) = places.get(site.def as usize) else { continue };
        for (j, &(cx, cy)) in def.camps.iter().enumerate() {
            let k = camps.len() as u32;
            let pos = V2::new(tiles(site.corner.0 + cx as i32) + ONE / 2, tiles(site.corner.1 + cy as i32) + ONE / 2);
            let tier = site.ring.clamp(1, MAX_TIER);
            for m in 0..4u32 {
                let rr = roll(seed ^ 0x9015, (s as u32) << 8 | (j as u32) << 3 | m, P_CAMP + 3);
                let mut home = pos.step((rr & 0xFFFF) as Angle, (ONE / 2 + below(rr, tiles(2) as u32) as Fx) as i64);
                if terrain::blocked(terrain.at(home)) || !terrain.line_open(pos, home, 0, true) {
                    home = pos;
                }
                let kind = if def.kinds.is_empty() { content.kind_in(tier, terrain.zone(home), false, mix(rr ^ 7)) } else { def.kinds[below(mix(rr), def.kinds.len() as u32) as usize] };
                monsters.push(Monster::new(k, 255, kind, tier, home, content));
            }
            camps.push(Camp { pos, tier, boss: false, realm: rk as u8 });
        }
    }
    // Roamers: every danger ring holds monsters in proportion to its land, scattered over
    // the whole ring. Each comes back somewhere new in its ring when killed.
    let island = cfg.side_tiles;
    for tier in 1..=MAX_TIER {
        let (r0, r1) = ((terrain::ring_start(island, tier as i32) >> FX_SHIFT) as i64, ((terrain::ring_start(island, tier as i32) + band) >> FX_SHIFT) as i64);
        let area = 355 * (r1 * r1 - r0 * r0) / 113;
        // The first rings, where everyone starts, are kept busier than their land alone
        // would make them.
        let busy = [300, 250, 200, 150, 120].get(tier as usize - 1).copied().unwrap_or(100);
        let count = (area * ROAMERS_PER_MTILE as i64 * busy / 100 / 1_000_000 * roamers_pct as i64 / 100) as u32;
        for j in 0..count {
            let r = roll(seed ^ 0x40A3 ^ (tier as u64) << 40, j, P_CAMP + 5);
            let mut m = Monster::new(ROAMER, 255, content.kind_for(tier, false), tier, realm, content);
            match find_spot(terrain, rk, tier, r, &[]) {
                Some(at) => {
                    (m.home, m.pos) = (at, at);
                    m.kind = content.kind_in(tier, terrain.zone(at), harsh(terrain.at(at)), mix(r ^ 0x4B));
                    m.hp = m.max_hp(content);
                }
                None => m.respawn_at = SPAWN_RETRY,
            }
            monsters.push(m);
        }
    }
    let mut sites = Vec::new();
    // Standing portals: a few sites per dungeon that has them, placed by the seed.
    for (d, def) in content.dungeons.iter().enumerate().filter(|(_, def)| def.in_world) {
        for k in 0..(cfg.camps / 40).max(2) {
            let r = roll(seed ^ 0x517E, d as u32 * 64 + k, P_CAMP);
            let dist = inner + band * (def.tier as i32 - 1).min(MAX_TIER as i32 - 1) + below(r >> 16, band as u32) as Fx;
            sites.push(Site { pos: realm.step((r & 0xFFFF) as Angle, dist as i64), dungeon: d as u8, next: secs(5 + 9 * k), fixed: false, realm: rk as u8 });
        }
    }
    // Overgrown sites (Austin): the realm's seed scatters `OVERGROWN_PER_REALM` of them
    // through its rings past the Wilderness Ditch, each to one of the Overgrown dungeons, in
    // the ring of its tier where it can.
    let overgrown: Vec<usize> = (0..content.dungeons.len()).filter(|&d| content.dungeons[d].overgrown()).collect();
    if !overgrown.is_empty() {
        let mut taken: Vec<V2> = Vec::new();
        for k in 0..dungeon::OVERGROWN_PER_REALM as u32 {
            let r = roll(seed ^ 0x0F6A, k, P_CAMP);
            let d = overgrown[below(r, overgrown.len() as u32) as usize];
            let tier = content.dungeons[d].tier.max(terrain::OUTER_RING as u8);
            // Not on top of each other: other sites count as spots to keep away from.
            // Room round it for the portal's art (three tiles wide): no wall close by.
            let clear = |p: &V2| (-3..=3).all(|dy| (-3..=3).all(|dx| !terrain::blocked(terrain.at(V2::new(p.x + tiles(dx), p.y + tiles(dy))))));
            let spot = (0..24u64).find_map(|a| find_spot(terrain, rk, tier, mix(r ^ a << 20), &taken).filter(|p| clear(p) && taken.iter().all(|t| t.dist2(*p) > sq(tiles(40)))));
            let spot = spot.or_else(|| (0..8u64).find_map(|a| find_spot(terrain, rk, tier, mix(r ^ a << 20), &taken)));
            let spot = spot.or_else(|| (terrain::OUTER_RING as u8..=MAX_TIER).find_map(|t| find_spot(terrain, rk, t, mix(r ^ 0xF00), &taken)));
            if let Some(pos) = spot {
                taken.push(pos);
                sites.push(Site { pos, dungeon: d as u8, next: secs(1 + k), fixed: true, realm: rk as u8 });
            }
        }
    }
    (camps, monsters, sites)
}

impl World {
    pub fn new(cfg: WorldConfig, content: Arc<Content>) -> World {
        // Each realm's first island, from a seed whose name no other realm has (Austin's names).
        let mut seeds = [0u64; REALMS];
        let mut made = [1u32; REALMS];
        for k in 0..REALMS {
            let n = unique_name_n(cfg.seed, k, 0, |i| (0..k).any(|j| terrain::realm_name_index(seeds[j]) == i));
            (seeds[k], made[k]) = (terrain::realm_seed_n(cfg.seed, k, n), n + 1);
        }
        let terrain = Terrain::generate_with(cfg.seed, seeds, cfg.side_tiles, &content.pois);
        let places = content.pois.clone();
        let side = tiles(terrain.side);
        let town = terrain.lobby();

        // Each realm's camps, monsters and standing portals, in a block of its own with room
        // to spare: a realm is rebuilt in its block every time it opens again (`install_realm`).
        let (mut camps, mut monsters, mut sites) = (Vec::new(), Vec::new(), Vec::new());
        let mut blocks = [RealmBlock::default(); REALMS];
        for rk in 0..REALMS {
            let (c, m, s) = realm_stock(&terrain, rk, &cfg, &content, &places, 100);
            let b = RealmBlock { camps: camps.len() as u32, camp_cap: block_cap(c.len()), mons: monsters.len() as u32, mon_cap: block_cap(m.len()), live: 0 };
            camps.resize(camps.len() + b.camp_cap as usize, NO_CAMP);
            monsters.resize(monsters.len() + b.mon_cap as usize, dormant(&content));
            blocks[rk] = b;
            lay_block(&mut camps, &mut monsters, &mut blocks[rk], c, m, &content);
            sites.extend(s);
        }
        // Only the first realm is up at the start; the others sleep until they open.
        for b in &blocks[1..] {
            for m in &mut monsters[b.mons as usize..(b.mons + b.mon_cap) as usize] {
                m.respawn_at = u32::MAX;
            }
        }

        // Every dungeon pocket has its monsters from the start, dormant until a portal opens it.
        let mut instances = Vec::new();
        for (i, p) in terrain.pockets.iter().enumerate() {
            // The hideout's slot is never free for a dungeon: it is held open for good.
            let hideout = i == terrain.hideout_slot();
            instances.push(Instance { open: hideout, dungeon: 0, close_at: if hideout { u32::MAX } else { 0 }, first: monsters.len() as u32, count: p.homes.len() as u32 + 1, seed: 0, opened: 0 });
            for &home in p.homes.iter().chain(std::iter::once(&p.boss)) {
                let mut m = Monster::new(0, i as u8, 0, 1, home, &content);
                (m.hp, m.respawn_at) = (1, u32::MAX);
                monsters.push(m);
            }
        }
        World {
            landing_at: None,
            elites: [0; REALMS],
            closing_at: [0; REALMS],
            closed_until: [0; REALMS],
            realm_up: std::array::from_fn(|k| k == 0),
            realm_empty_since: [0; REALMS],
            gates_open: [0; REALMS],
            realm_blocks: blocks,
            realm_made: made,
            realm_next: std::array::from_fn(|_| None),
            regen_async: false,
            tune: Tune::default(),
            loot: &crate::loot::LIVE,
            egg_cfg: crate::pet::EGG_LIVE,
            econ_cfg: crate::progression::EconConfig::LIVE,
            ut_blank: None,
            loot_log: None,
            map_rev: 0,
            cfg,
            content,
            tick: 0,
            side,
            terrain,
            town,
            bags: Vec::new(),
            public_rev: 0,
            fallen: Vec::new(),
            save_soon: false,
            unplaced: 0,
            insurance_refunded: 0,
            dealt: std::collections::HashMap::new(),
            portals: Vec::new(),
            slot_layout: vec![None; instances.len()],
            slot_layout_ver: vec![0; instances.len()],
            layouts: Vec::new(),
            places,
            places_ver: 0,
            instances,
            sites,
            chars: Vec::new(),
            camps,
            monsters,
            volleys: Vec::new(),
            market: Market::default(),
            exchange: Exchange::new(),
            vaults: Vec::new(),
            inst: copies::Instances::default(),
            insured: Vec::new(),
            mode_history: Vec::new(),
            away_since: Vec::new(),
            watching: Vec::new(),
            trade_refused: Vec::new(),
            bags_returned: Vec::new(),
            ledger: Ledger::default(),
            chronicle: Vec::new(),
            pets: Vec::new(),
            workshops: Vec::new(),
            dps: Vec::new(),
            gathering: Vec::new(),
            nodes_taken: Default::default(),
            nodes_rev: 0,
            journeys: Vec::new(),
            legacies: Vec::new(),
            legacy_asks: Vec::new(),
            today: 0,
            season: 0,
            event: Default::default(),
            news: Vec::new(),
            barters: Vec::new(),
            barter_asks: Vec::new(),
            barters_done: Vec::new(),
            barter_rev: Vec::new(),
            barter_end: Vec::new(),
            stats: TickStats::default(),
            lost_to_death: 0,
            econ: econ::Econ::default(),
            reward_flow: econ::F_MISSIONS,
            pet_econ: pet_econ::PetEcon::default(),
            watch: watch::Watch::default(),
            spawned: Vec::new(),
            new_volleys: Vec::new(),
            devices: Vec::new(),
            taunts: Vec::new(),
            warded: Vec::new(),
            sealed: Vec::new(),
            hall_shut: Vec::new(),
            calls: Vec::new(),
            hazards: Vec::new(),
            winds: Vec::new(),
            deploys: Vec::new(),
            echoes: Vec::new(),
            by_device: false,
            targets: 0,
            foe_targets: 0,
            armor_pierce: false,
            dot_from: (0, NONE),
            dot_gen: 0,
            dot_chain: 0,
            hex_spent: Vec::new(),
            chains: std::collections::BTreeMap::new(),
            chain_next: 0,
            commands: Vec::new(),
            char_grid: Grid::new(side, 2),
            crowd_grid: Grid::new(side, 2),
            mon_grid: Grid::new(side, 2),
            dorm: dormancy::Dormancy::new(),
            bullet_grid: Grid::new(side, 3),
            bullets: Vec::new(),
            entries: Vec::new(),
            refunds: Vec::new(),
            heals: Vec::new(),
            helped: Vec::new(),
            hide: Vec::new(),
            warm: Vec::new(),
            nav: Nav::default(),
            level_seen: [false; MAX_LEVEL as usize + 1],
            tier_seen: [false; MAX_TIER as usize + 1],
            weapon_seen: [false; MAX_WEAPON as usize + 1],
        }
    }

    // ---- The public surface every session uses, resident or visitor -------------------------

    pub fn add_character(&mut self, kind: Kind, seed: u64, class_id: u8) -> u32 {
        let id = self.chars.len() as u32;
        let mut inv = [0; ITEM_COUNT];
        inv[POTION] = START_POTIONS;
        // Players start with none (`START_GOLD`, Austin 2026-12-13); residents with none either
        // (`RESIDENT_GOLD`, P121 §14).
        let start_gold = if kind == Kind::Resident { RESIDENT_GOLD } else { self.start_gold() };
        self.mint_gold(econ::F_START, start_gold);
        if kind == Kind::Resident {
            self.watch.resident_market.granted_gold += start_gold;
        }
        self.ledger.minted[POTION] += START_POTIONS as u64;
        self.chars.push(Character {
            id,
            kind,
            seed,
            online: false,
            pos: self.spawn_point(id),
            class: class_id % CLASS_COUNT as u8,
            stats: class(class_id).base,
            hp: class(class_id).base[HP] as i32,
            mp: class(class_id).base[MP] as i32,
            level: 1,
            xp: 0,
            prestige: [0; STAT_COUNT],
            elixirs: [0; STAT_COUNT],
            luck: 0,
            food: 0,
            food_ticks: 0,
            weapon: 0,
            bank: start_gold,
            inv,
            equip: item::starter(class_id),
            // One key to start with, to the dungeon no monster or site leads to.
            pack: std::array::from_fn(|i| if i == 0 && kind == Kind::Visitor { item::key(3) } else { 0 }),
            mana_pots: 0,
            mana_cd: 0,
            quick: [(0, 0); QUICK_SLOTS],
            status: [0; status::COUNT],
            guard: [0; status::COUNT],
            pierced_by: [0; PIERCE_MEMORY],
            last_pos: V2::new(0, 0),
            wind_cd: 0,
            heal_left: 0,
            inv_rev: 1,
            return_to: V2::new(0, 0),
            input: Input::default(),
            fire_cd: 0,
            ability_cd: 0,
            held: 0,
            potion_cd: 0,
            hp_milli: 0,
            mp_milli: 0,
            shot_count: 0,
            set_dmg: 0,
            set_count: [0; crate::set::ON_COUNT],
            proc_ready: [(0, 0); 4],
            mana_spent: 0,
            set_attack: false,
            set_fx: [0; crate::set::FX_COUNT],
            echo_count: 0,
            form: 0,
            form_until: 0,
            form_hexed: false,
            god: false,
            soft: false,
            converted: false,
            tester: false,
            recall_to: V2::default(),
            recall_tag: 0,
            dead_until: 0,
            last_hit: 0,
            tp_ready: 0,
            waystones: [(0, 0); REALMS],
            foe: NONE,
            foe_until: 0,
            kills: 0,
            deaths: 0,
            shots: 0,
            hits_taken: 0,
            when_hit_at: 0,
            ward: 0,
            key_was: false,
            channeling: false,
            mark: (V2::default(), 0),
            mastery: 0,
            support: 0,
            support_at: 0,
        });
        self.market.fills.push([0; ITEM_COUNT * 2]);
        self.exchange.add_trader();
        self.vaults.push(vec![0; VAULT_START]);
        self.insured.push(Vec::new());
        self.away_since.push(self.tick as i64);
        self.watching.push(0);
        self.trade_refused.push((0, 0));
        if kind == Kind::Visitor {
            // A player starts with health and mana potions in the first two quick slots.
            let c = &mut self.chars[id as usize];
            c.inv[POTION] = 0;
            self.ledger.burned[POTION] += START_POTIONS as u64 - c.quick_give(0, START_POTIONS) as u64;
            c.quick_give(1, START_POTIONS);
        }
        self.chars[id as usize].refresh();
        id
    }

    /// Benchmark helper: start a character part-way through its career.
    pub fn grant_maturity(&mut self, id: u32, level: u16, weapon: u8) {
        let c = &mut self.chars[id as usize];
        c.level = level.clamp(1, MAX_LEVEL);
        let tier = weapon.min(MAX_WEAPON);
        c.equip = [item::weapon(c.class, tier), item::ability(c.class, (tier / 2).min(5)), item::armor(c.class, tier), 0];
        c.refresh();
        let start_gold = if self.chars[id as usize].kind == Kind::Resident { RESIDENT_GOLD } else { self.start_gold() };
        let c = &mut self.chars[id as usize];
        c.bank += start_gold;
        let n = if c.kind == Kind::Visitor { c.quick_give(0, 5) } else { c.inv[POTION] += 5; 5 };
        self.mint_gold(econ::F_START, start_gold);
        if self.chars[id as usize].kind == Kind::Resident {
            self.watch.resident_market.granted_gold += start_gold;
        }
        self.ledger.minted[POTION] += n as u64;
    }

    /// Put a saved character back as it was. The ledger is adjusted by the difference from
    /// what the character holds now, so the conservation audit still balances.
    #[allow(clippy::too_many_arguments)]
    pub fn restore_character(&mut self, id: u32, level: u16, xp: u32, gold: i64, bank: i64, inv: [u32; ITEM_COUNT], equip: [Gear; EQUIP_SLOTS], pack: [Gear; PACK_SLOTS], quick: [Quick; QUICK_SLOTS]) {
        let (mut inv, mut pack) = (inv, pack);
        // Egg items carried before leave the egg books; those the save brings come in (S46).
        let had = pet_econ::eggs_in(self.chars[id as usize].equip.iter().chain(self.chars[id as usize].pack.iter()));
        self.pets_evicted(id, &had, &[0; crate::pet::RARITIES]);
        let c = &mut self.chars[id as usize];
        if c.kind == Kind::Visitor {
            // A player's materials are its pack stacks. A save from before held only counts:
            // those become stacks, as far as the pack has room.
            for k in [HERB, ORE, ESSENCE] {
                if item::stack_total(&pack, k as u8) == 0 {
                    item::stack_into(&mut pack, k as u8, inv[k]);
                }
                inv[k] = item::stack_total(&pack, k as u8);
            }
        }
        let quick = quick.map(|(k, n)| if k < item::QUICK_KINDS { (k, n.min(QUICK_MAX as u8)) } else { (0, 0) });
        if c.kind == Kind::Visitor {
            inv[POTION] = quick.iter().filter(|q| q.0 == 0).map(|q| q.1 as u32).sum();
        }
        // Coins: old saves' carried gold goes to the bank; a stack over the cap is capped and
        // the rest banked too.
        let mut bank = bank.max(0) + gold.max(0);
        let pack = pack.map(|g| match item::coins_of(g) {
            Some(n) if n > item::COIN_MAX => {
                bank += n - item::COIN_MAX;
                item::coins(item::COIN_MAX)
            }
            _ => g,
        });
        let new_coins: i64 = pack.iter().filter_map(|&g| item::coins_of(g)).sum();
        let delta = (bank + new_coins) - (c.bank + c.pack_coins());
        if delta >= 0 {
            self.ledger.gold_minted += delta;
            self.econ.flow[econ::F_RESTORED] += delta;
        } else {
            self.ledger.gold_burned -= delta;
            self.econ.flow[econ::B_RESTORED] -= delta;
        }
        for item in 0..ITEM_COUNT {
            if inv[item] >= c.inv[item] {
                self.ledger.minted[item] += (inv[item] - c.inv[item]) as u64;
            } else {
                self.ledger.burned[item] += (c.inv[item] - inv[item]) as u64;
            }
        }
        c.level = level.clamp(1, MAX_LEVEL);
        c.xp = xp;
        (c.bank, c.inv) = (bank, inv);
        // Only what exists, and only what this class can wear, goes back on.
        for (slot, &id) in equip.iter().enumerate() {
            c.equip[slot] = if item::item(id).is_some_and(|i| i.fits(c.class, slot as u8)) { id } else { 0 };
        }
        c.pack = pack.map(|id| if item::item(id).is_some() { id } else { 0 });
        let brought = pet_econ::eggs_in(c.equip.iter().chain(c.pack.iter()));
        let c = &mut self.chars[id as usize];
        if c.kind == Kind::Visitor {
            c.quick = quick;
        } else {
            c.mana_pots = quick.iter().filter(|q| q.0 == 1).map(|q| q.1 as u32).sum();
        }
        c.inv_rev += 1;
        c.refresh();
        self.pets_restored(id, &brought, &[0; crate::pet::RARITIES]);
    }

    /// Put a saved character's prestige back (after `restore_character`). Picks past the
    /// limit are dropped, last stats first.
    pub fn restore_prestige(&mut self, id: u32, saved: Prestige) {
        let c = &mut self.chars[id as usize];
        let mut left = PRESTIGE_MAX as u32;
        c.prestige = saved.map(|n| {
            let k = (n as u32).min(left);
            left -= k;
            k as u8
        });
        c.inv_rev += 1;
        c.refresh();
    }

    /// Put a saved character's elixirs back (after `restore_character`), each stat capped
    /// at what its class may drink.
    pub fn restore_elixirs(&mut self, id: u32, saved: Elixirs) {
        let c = &mut self.chars[id as usize];
        let class = c.class;
        c.elixirs = std::array::from_fn(|k| saved[k].min(elixir_cap(class, k)));
        c.inv_rev += 1;
        c.refresh();
    }

    /// Drop insurance entries for items the character no longer holds (worn or in the pack),
    /// each entry matched to one held item.
    pub fn prune_insured(&mut self, id: u32) {
        let (Some(c), Some(list)) = (self.chars.get(id as usize), self.insured.get_mut(id as usize)) else { return };
        let mut held: Vec<Gear> = c.equip.iter().chain(c.pack.iter()).copied().filter(|&g| g != 0).collect();
        list.retain(|g| match held.iter().position(|h| h == g) {
            Some(p) => {
                held.swap_remove(p);
                true
            }
            None => false,
        });
    }

    /// Put a saved character's insured items and Fortune time back (after `restore_character`).
    ///
    /// Insurance is gone (Austin, 2026-12-14 22:03 UTC: softcore already keeps what is worn).
    /// Cover bought before is paid back into the bank at what it costs now, through the
    /// ledger, and nothing stays insured.
    pub fn restore_insurance(&mut self, id: u32, saved: Vec<Gear>, luck_secs: u32) {
        self.insured[id as usize] = saved;
        self.prune_insured(id);
        let refund: i64 = std::mem::take(&mut self.insured[id as usize]).iter().filter_map(|&g| town::insurance_cost(g, &self.content.dungeons)).sum();
        self.chars[id as usize].bank += refund;
        self.mint_gold(econ::F_INSURANCE, refund);
        self.insurance_refunded += refund;
        let c = &mut self.chars[id as usize];
        c.luck = secs(luck_secs.min(item::LOOT_BOOST_SECS));
        c.inv_rev += 1;
    }

    /// What stands at `p`, as a number that changes when it is gone: a realm's island (its
    /// seed) or an open dungeon instance (its seed, marked). 0 in Pocket Dim, the hideout and
    /// anywhere a Potion of Recall cannot lead.
    pub fn place_tag(&self, p: V2) -> u64 {
        if self.terrain.in_hideout(p) || self.in_town(p) {
            return 0;
        }
        if let Some(pk) = self.terrain.pocket_at(p) {
            return self.instances.get(pk).filter(|i| i.open).map_or(0, |i| i.seed as u64 | 1 << 63);
        }
        match self.terrain.realm_of(p) {
            Some(k) if self.realm_open(k) => self.terrain.realm_seeds[k] | 1,
            _ => 0,
        }
    }

    /// Remember where `id` stands as the place its Potion of Recall leads back to.
    fn mark_recall(&mut self, id: u32) {
        let p = self.chars[id as usize].pos;
        let tag = self.place_tag(p);
        if tag != 0 {
            let c = &mut self.chars[id as usize];
            (c.recall_to, c.recall_tag) = (p, tag);
        }
    }

    /// Whether `id`'s Potion of Recall would work now: it stands in Pocket Dim, has a place
    /// to go back to, that place still stands, and it has room.
    pub fn can_recall(&self, id: u32) -> bool {
        let c = &self.chars[id as usize];
        if c.recall_tag == 0 || !self.in_town(c.pos) || self.terrain.in_hideout(c.pos) || self.place_tag(c.recall_to) != c.recall_tag {
            return false;
        }
        match self.terrain.pocket_at(c.recall_to) {
            Some(pk) => self.players_in(pk) < self.dungeon_cap(self.instances[pk].dungeon),
            None => self.terrain.realm_of(c.recall_to).is_some_and(|k| self.realm_population(k) < self.tune.get(tn::REALM_CAP) as usize),
        }
    }

    /// Drink a Potion of Recall (the caller takes it from where it was, on true): back to
    /// `recall_to`, if `can_recall`.
    fn recall_potion(&mut self, id: u32) -> bool {
        if !self.can_recall(id) {
            return false;
        }
        let c = &mut self.chars[id as usize];
        c.inv_rev += 1;
        c.pos = c.recall_to;
        c.recall_tag = 0;
        true
    }

    /// An admin's free shop: put `count` of design `def` in `id`'s pack. Stacking things come
    /// as a stack (materials through the ledger), anything else as one piece. The name of
    /// what was given, or why not.
    pub fn admin_give(&mut self, id: u32, def: item::DefId, count: u32) -> Result<String, &'static str> {
        let gear = item::def_gear(def);
        let it = item::item(gear).filter(|_| item::def_id(gear) == def).ok_or("Not an item.")?;
        let count = count.clamp(1, 999);
        self.note_cause(id, copies::Cause::Admin, 0);
        let name = if it.slot == item::KEY { format!("{} Key", self.content.dungeon(it.kind).name) } else { it.name() };
        let c = self.chars.get_mut(id as usize).ok_or("No such player.")?;
        let given = match it.slot {
            item::COIN => return Err("Give gold with the gold buttons."),
            item::MATERIAL => {
                let k = (it.kind as usize).min(2);
                let n = c.give_stock(k, count);
                self.ledger.minted[k] += n as u64;
                n
            }
            item::RESOURCE | item::FOOD => item::stack_id_into(&mut c.pack, it.id, count),
            item::POTION => {
                let mut n = 0;
                for slot in c.pack.iter_mut().filter(|g| **g == 0).take(count.min(8) as usize) {
                    *slot = gear;
                    n += 1;
                }
                n
            }
            _ => match c.pack.iter().position(|&g| g == 0) {
                Some(slot) => {
                    c.pack[slot] = gear;
                    1
                }
                None => 0,
            },
        };
        if given == 0 {
            return Err("Their pack is full.");
        }
        self.econ.admin_items += given as u64;
        if let Some(r) = pet_econ::egg_item_rarity(gear) {
            self.egg_made(id, r, pet_econ::Src::Admin, given as u64);
        }
        let c = &mut self.chars[id as usize];
        c.inv_rev += 1;
        self.sync_stock(id);
        Ok(if given > 1 { format!("{given} {name}") } else { name })
    }

    /// Whether dying here is for good. Austin (2026-12-13): at any level, anywhere (the old
    /// max-level gate is gone). Only players: residents are the world's population and keep
    /// their levels.
    pub fn permadeath(&self, id: u32) -> bool {
        let c = &self.chars[id as usize];
        c.kind == Kind::Visitor && !c.soft && self.permadeath_at(c.pos)
    }

    /// Where a death is for good: everywhere for now. A safe area (an arena, say) would say
    /// false here.
    pub fn permadeath_at(&self, _p: V2) -> bool {
        true
    }

    /// A softcore death (Austin's directive, 2026-12-14): what is worn stays, with level,
    /// experience, elixirs and prestige. Everything else carried is gone for good: the whole
    /// pack, its coins and the quick slots are destroyed here, in the same step as the death,
    /// and never touch the ground, so nobody can pick them up and no reconnect brings them
    /// back. Only what the Fatekeeper covers stays (and the cover is used up). The bank
    /// is not touched.
    fn fall_soft(&mut self, id: u32) {
        self.note_cause(id, copies::Cause::Death, 0);
        self.insured[id as usize].clear();
        let eggs = pet_econ::eggs_in(self.chars[id as usize].pack.iter());
        self.eggs_gone(id, &eggs, pet_econ::Gone::Death);
        let c = &mut self.chars[id as usize];
        let (mut lost, mut coins) = (0u32, 0i64);
        for g in c.pack.iter_mut().filter(|g| **g != 0) {
            coins += item::coins_of(*g).unwrap_or(0);
            lost += 1;
            *g = 0;
        }
        lost += c.quick.iter().map(|q| q.1 as u32).sum::<u32>();
        c.quick = [(0, 0); QUICK_SLOTS];
        let potions = std::mem::take(&mut c.inv[POTION]);
        c.inv_rev += 1;
        self.ledger.burned[POTION] += potions as u64;
        self.burn_gold(econ::B_DEATH, coins);
        self.sync_stock(id);
        self.lost_to_death += lost as u64;
        if let Some(e) = self.econ_of(id) {
            e.lost_to_death += lost as u64;
            e.gold_removed += coins;
        }
        // On disk now: a crash before the next timed save must not bring the pack back.
        self.save_soon = true;
    }

    /// A permadeath (Austin, 2026-12-14 22:03 UTC): everything worn and carried (pack, coins,
    /// quick slots) is destroyed for good in the same step; nothing is left on the ground. The
    /// character's prestige and elixirs are gone and it starts over in its slot at level 1
    /// with a starter kit. The bank and what the account keeps are untouched. What it was goes
    /// to `fallen`, for the Graveyard; what was destroyed is counted in the statistics.
    fn fall_for_good(&mut self, id: u32, by: u32) {
        self.note_cause(id, copies::Cause::Death, 0);
        self.insured[id as usize].clear();
        let c = self.chars[id as usize];
        self.eggs_gone(id, &pet_econ::eggs_in(c.equip.iter().chain(c.pack.iter())), pet_econ::Gone::Death);
        let held = c.equip.iter().chain(c.pack.iter()).filter(|&&g| g != 0);
        let coins: i64 = held.clone().filter_map(|&g| item::coins_of(g)).sum();
        let lost = held.count() as u64 + c.quick.iter().map(|q| q.1 as u64).sum::<u64>();
        self.fallen.push(Fallen { id, class: c.class, level: c.level, prestige: c.prestige, elixirs: c.elixirs, kills: c.kills, by, pos: c.pos, tick: self.tick, items: lost as u32, kept: 0 });
        // Health potions in the quick slots are a ledgered good, and so are carried coins.
        self.ledger.burned[POTION] += c.inv[POTION] as u64;
        self.burn_gold(econ::B_DEATH, coins);
        self.lost_to_death += lost;
        if let Some(e) = self.econ_of(id) {
            e.lost_to_death += lost;
            e.gold_removed += coins;
        }
        let c = &mut self.chars[id as usize];
        c.equip = item::starter(c.class);
        c.pack = [0; PACK_SLOTS];
        c.quick = [(0, 0); QUICK_SLOTS];
        c.inv[POTION] = 0;
        c.prestige = [0; STAT_COUNT];
        c.elixirs = [0; STAT_COUNT];
        c.level = 1;
        c.xp = 0;
        c.weapon = 0;
        c.inv_rev += 1;
        c.refresh();
        self.sync_stock(id);
    }

    /// Put one more enemy into the realm at `pos`, belonging to no camp: it does not come
    /// back when killed. For tools and tests; the game itself spawns from camps and dungeons.
    pub fn spawn_monster(&mut self, kind: u16, tier: u8, pos: V2) -> u32 {
        let mut m = Monster::new(NONE, 255, kind, tier.clamp(1, MAX_TIER), pos, &self.content);
        m.hp = m.max_hp(&self.content);
        self.monsters.push(m);
        self.monsters.len() as u32 - 1
    }

    /// Hurt a character as if a monster's shot hit it. For tools and tests.
    pub fn wound(&mut self, id: u32, dmg: i32) {
        self.hurt_character(id, dmg);
    }

    /// Hit a monster as if `owner` had shot it. For tools and tests.
    pub fn strike(&mut self, idx: u32, owner: u32, dmg: i32) {
        self.hurt_monster(idx, owner, dmg, 0, true);
    }

    /// Put a status effect on a monster as if a hit had given it. For tools and tests.
    /// Put a character in a form for a while (tests and tools; abilities use `Ability.form`).
    pub fn transform(&mut self, id: u32, form: u8, secs_x10: u32) {
        let until = self.tick + status::ticks(secs_x10) as u32;
        if let Some(c) = self.chars.get_mut(id as usize).filter(|c| !c.form_hexed) {
            (c.form, c.form_until) = (form, until);
        }
    }

    /// An enemy's status effect on a character, by the players' rules (tests and tools).
    pub fn afflict_character(&mut self, id: u32, which: u8, secs_x10: u32) {
        let c = &mut self.chars[id as usize];
        status::give_player(&mut c.status, &mut c.guard, which, secs_x10);
    }

    pub fn afflict(&mut self, idx: u32, which: u8, secs_x10: u32) {
        self.inflict_monster(idx, which, secs_x10);
    }

    pub fn set_online(&mut self, id: u32, on: bool) {
        let spawn = self.spawn_point(id);
        self.away_since[id as usize] = self.tick as i64;
        if on {
            let taxed = self.exchange.taxed;
            self.exchange.set_paused(id, false);
            self.burn_gold(econ::B_TAX, self.exchange.taxed - taxed);
        }
        let c = &mut self.chars[id as usize];
        c.online = on;
        c.input = Input::default();
        if on {
            c.pos = spawn;
            c.dead_until = 0;
            c.refresh();
            self.place_waiting_bags(id);
        }
    }

    /// One walking step for an online, living character outside the tick, by the tick's own
    /// rules (`walk`): the server's catch-up input, a second queued input applied in one tick,
    /// walks through this (SEC-09: it used the bare speed, so Confused steering, form speed
    /// and the live move-speed knob did not apply to it).
    pub fn extra_step(&mut self, id: u32, mv: Option<Angle>) {
        let Some(c) = self.chars.get(id as usize) else { return };
        if !c.online || c.dead_until != 0 {
            return;
        }
        let pos = walk(c, mv, &self.tune, &self.content, &self.terrain);
        self.chars[id as usize].pos = pos;
    }

    pub fn set_input(&mut self, id: u32, input: Input) {
        self.chars[id as usize].input = input;
    }

    pub fn command(&mut self, id: u32, cmd: Command) {
        self.commands.push((id, cmd));
    }

    pub fn senses(&self) -> Senses<'_> {
        Senses(self)
    }

    /// Safe places: the lobby, and the hideout.
    pub fn in_town(&self, p: V2) -> bool {
        in_safe(self.town, p) || self.terrain.in_hideout(p)
    }

    /// Put a saved bank and saved exchange offers back. Gold and goods the offers hold are
    /// minted through the ledger, like everything else a restore brings back.
    pub fn restore_trade(&mut self, id: u32, vault: &[Gear], offers: &[(usize, crate::exchange::Offer)]) {
        // A saved bank keeps its size (old saves had six chests of eight: 48 slots).
        let size = (vault.len().div_ceil(VAULT_STEP).max(1) * VAULT_STEP).min(VAULT_MAX);
        let size = size.max(self.vaults[id as usize].len());
        let had = pet_econ::eggs_in(self.vaults[id as usize].iter());
        self.pets_evicted(id, &had, &[0; crate::pet::RARITIES]);
        self.vaults[id as usize] = (0..size).map(|k| vault.get(k).copied().filter(|&v| item::item(v).is_some()).unwrap_or(0)).collect();
        let brought = pet_econ::eggs_in(self.vaults[id as usize].iter());
        self.pets_restored(id, &brought, &[0; crate::pet::RARITIES]);
        // Every saved offer comes back with what it holds (economy audit finding 10). One that
        // cannot have its old slot (taken, or out of range) takes a free one; one whose thing
        // can no longer be listed comes back closed, its unsold goods or unspent gold waiting
        // to be collected; one with no free slot at all is paid out to its owner.
        for &(slot, o) in offers {
            if o.code == 0 {
                continue;
            }
            let free = |w: &World, s: usize| s < OFFER_SLOTS && w.exchange.offers[id as usize][s].code == 0;
            let at = if free(self, slot) { Some(slot) } else { (0..OFFER_SLOTS).find(|&s| free(self, s)) };
            self.mint_gold(econ::F_ESCROW_RESTORED, o.held_gold());
            if let Some(r) = pet_econ::egg_item_rarity(o.code) {
                let mut n = [0; crate::pet::RARITIES];
                n[r as usize] = o.held_items() as u64;
                self.pets_restored(id, &n, &[0; crate::pet::RARITIES]);
            }
            let stack = o.code & town::STACKABLE != 0 && town::egg_of(o.code).is_none();
            if stack {
                self.ledger.minted[(o.code & !town::STACKABLE) as usize] += o.held_items() as u64;
            }
            match at {
                Some(s) if town::tradeable(town::plain(o.code)) => self.exchange.restore(id, s, o),
                Some(s) => self.exchange.restore_closed(id, s, o),
                None => self.pay_out_offer(id, o),
            }
        }
        self.exchange.rev[id as usize] += 1;
    }

    /// An offer that has nowhere to go back to, paid to its owner: its gold to the bank, its
    /// goods into the stock, the egg basket, the bank chests or the pack, whichever takes
    /// them. Anything with no room at all leaves through the ledger and is counted in
    /// `unplaced` (for the operators; only a damaged save can get here).
    fn pay_out_offer(&mut self, id: u32, o: crate::exchange::Offer) {
        let (gold, mut items) = (o.held_gold(), o.held_items());
        self.chars[id as usize].bank += gold;
        if let Some(r) = town::egg_of(o.code) {
            let b = self.book_mut(id);
            for _ in 0..items {
                b.eggs.push(crate::pet::Egg::of(r, crate::pet::FAMILY_ANY)); // Market eggs trade by rarity: mystery eggs.
            }
            b.rev += 1;
            items = 0;
        } else if o.code & town::STACKABLE != 0 {
            let k = (o.code & !town::STACKABLE) as usize;
            let c = &mut self.chars[id as usize];
            let given = match k {
                POTION => give_potions(c, items),
                k if k < POTION => c.give_stock(k, items),
                _ => {
                    c.inv[k] += items;
                    items
                }
            };
            self.ledger.burned[k] += (items - given) as u64;
            self.unplaced += (items - given) as u64;
            items = 0;
        }
        // DR-02: a piece listed with its rarity is paid out with it.
        let code = town::listing(o.code);
        for _ in 0..items {
            let v = &mut self.vaults[id as usize];
            if let Some(k) = v.iter().position(|&x| x == 0) {
                v[k] = code;
            } else if let Some(k) = self.chars[id as usize].pack.iter().position(|&x| x == 0) {
                self.chars[id as usize].pack[k] = code;
            } else {
                self.unplaced += 1;
                self.eggs_gone(id, &pet_econ::eggs_in([code].iter()), pet_econ::Gone::Destroyed);
            }
        }
        self.chars[id as usize].inv_rev += 1;
    }

    /// Take everything a character has out of this world, because it is going to play on
    /// another one, which restores it from the save: gold, goods, bank, Market offers, pets,
    /// stations and prestige all leave through the ledger (the other world mints them back as
    /// it restores). The character stays here, empty and offline, to be filled again if it
    /// comes back.
    pub fn evict(&mut self, id: u32) {
        if id as usize >= self.chars.len() || self.chars[id as usize].online {
            return;
        }
        for slot in 0..OFFER_SLOTS {
            let o = self.exchange.withdraw(id, slot);
            self.burn_gold(econ::B_ESCROW_EVICTED, o.held_gold());
            if let Some(r) = pet_econ::egg_item_rarity(o.code) {
                let mut n = [0; crate::pet::RARITIES];
                n[r as usize] = o.held_items() as u64;
                self.pets_evicted(id, &n, &[0; crate::pet::RARITIES]);
            }
            if o.code & town::STACKABLE != 0 && town::egg_of(o.code).is_none() {
                self.ledger.burned[(o.code & !town::STACKABLE) as usize] += o.held_items() as u64;
            }
        }
        self.exchange.bought.retain(|&(who, _), _| who != id);
        // Its own loot bags go with it, in the save (D4): left here, they would be picked up
        // twice if it came back.
        self.take_bags(id);
        self.restore_character(id, 1, 0, 0, 0, [0; ITEM_COUNT], [0; EQUIP_SLOTS], [0; PACK_SLOTS], Default::default());
        let had = pet_econ::eggs_in(self.vaults[id as usize].iter());
        self.pets_evicted(id, &had, &[0; crate::pet::RARITIES]);
        self.vaults[id as usize] = vec![0; VAULT_START];
        self.restore_pets(id, Default::default(), 0);
        self.restore_workshop(id, Default::default(), 0);
        self.restore_prestige(id, Default::default());
        self.restore_journey(id, Default::default());
        self.restore_elixirs(id, Default::default());
        self.restore_insurance(id, Vec::new(), 0);
        self.exchange.rev[id as usize] += 1;
    }

    /// Move everything one character keeps in town to another of the same account: banked
    /// coins and the coins in its pack, bank chests and Market offers. An account has one
    /// purse, held by whichever of its characters played last, so the playing character
    /// always holds all of the account's gold. What does not fit stays where it was. Nothing
    /// is minted.
    pub fn move_purse(&mut self, from: u32, to: u32) {
        if from == to || from as usize >= self.chars.len() || to as usize >= self.chars.len() {
            return;
        }
        // REV-046: the two characters are one owner on the Market from now on.
        self.exchange.link_owner(from, to);
        self.note_cause(to, copies::Cause::Account, 0);
        let f = &mut self.chars[from as usize];
        let gold = f.bank + f.pack_coins();
        f.bank = 0;
        for g in f.pack.iter_mut().filter(|g| item::coins_of(**g).is_some()) {
            *g = 0;
        }
        f.inv_rev += 1;
        self.chars[to as usize].bank += gold;
        // The bigger bank of the two is the account's.
        let size = self.vaults[from as usize].len().max(self.vaults[to as usize].len());
        self.vaults[to as usize].resize(size, 0);
        for k in 0..self.vaults[from as usize].len() {
            let v = self.vaults[from as usize][k];
            if v == 0 {
                continue;
            }
            let Some(free) = self.vaults[to as usize].iter().position(|&x| x == 0) else { break };
            self.vaults[to as usize][free] = v;
            self.vaults[from as usize][k] = 0;
        }
        // A paused offer may trade on the way: its tax leaves the game (finding 4).
        let taxed = self.exchange.taxed;
        for slot in 0..OFFER_SLOTS {
            if !self.exchange.hand_over(from, slot, to) {
                break;
            }
        }
        self.burn_gold(econ::B_TAX, self.exchange.taxed - taxed);
        // Buy limits are the account's too, so a fresh character cannot buy past them
        // (Austin, 2026-12-13: make one, buy to the limit, bank it, delete it, repeat).
        self.exchange.move_limits(from, to, self.tick as i64, self.buy_window());
        self.exchange.move_recent(from, to);
        self.exchange.rev[from as usize] += 1;
        self.exchange.rev[to as usize] += 1;
        self.move_pets(from, to);
        self.move_workshop(from, to);
        self.move_journey(from, to);
        self.move_legacy(from, to);
    }

    /// The daily reward for logging in: `DAILY_GOLD` into the bank. The server decides when
    /// an account has earned it (once a day); residents get theirs once a day of uptime.
    pub fn grant_daily(&mut self, id: u32) {
        let Some(c) = self.chars.get_mut(id as usize) else { return };
        // Residents never receive issued gold (P121 §14).
        if c.kind == Kind::Resident {
            return;
        }
        let daily = self.tune.get(tn::DAILY_GOLD) as i64 * self.tune.boost(tn::B_GOLD) as i64 / 100;
        let daily = daily * self.tune.mode_pct(c.soft, tn::M_GOLD) as i64 / 100;
        c.bank += daily;
        self.mint_gold(econ::F_DAILY, daily);
        if let Some(e) = self.econ_of(id) {
            e.gold_made += daily;
        }
        self.exchange.rev[id as usize] += 1;
    }

    /// A character made on an account that already has one: the account had its starting
    /// gold already, so this one gives its own back.
    pub fn forfeit_start_gold(&mut self, id: u32) {
        let start = self.start_gold();
        let c = &mut self.chars[id as usize];
        let back = start.min(c.bank);
        c.bank -= back;
        self.burn_gold(econ::B_START_BACK, back);
    }

    /// The starting key is the account's, once, like starting gold (SEC-01, D-PRR-08): a
    /// character made on an account that already had its kit starts without it. Called right
    /// after `add_character`, before the character has done anything. The key is a stackable
    /// with no instance id and no gold value in the ledger, so nothing else is booked.
    pub fn forfeit_start_key(&mut self, id: u32) {
        let c = &mut self.chars[id as usize];
        if c.pack[0] == item::key(3) {
            c.pack[0] = 0;
            c.inv_rev += 1;
        }
    }

    /// Players a dungeon of this kind takes, from the live caps (`tune::DUNGEON_CAP`, `ABYSS_CAP`;
    /// `dungeon::cap` at their defaults).
    pub fn dungeon_cap(&self, kind: u8) -> usize {
        self.tune.get(if self.content.dungeon(kind).legendary { tn::ABYSS_CAP } else { tn::DUNGEON_CAP }).max(1) as usize
    }

    /// The Market's buy-limit window in ticks (`BUY_WINDOW` at the default four hours).
    pub fn buy_window(&self) -> i64 {
        secs(self.tune.get(tn::BUY_HOURS).max(1) as u32 * 3600) as i64
    }

    /// Install a new live tuning table. Anything that keeps a copy of a knob is updated here.
    pub fn set_tune(&mut self, t: Tune) {
        self.tune = t;
        self.exchange.tax_pct = t.get(tn::TAX) as i64;
    }

    /// Starting gold, from the live knob.
    fn start_gold(&self) -> i64 {
        self.tune.get(tn::START_GOLD) as i64
    }

    pub fn spawn_point(&self, id: u32) -> V2 {
        let r = mix(self.cfg.seed ^ ((id as u64) << 20) ^ P_SPAWN as u64);
        // Anywhere in the southern two thirds of the lobby: the portal's end is kept clear.
        let angle = (4096 + below(r >> 20, 24576)) as Angle;
        self.town.step(angle, (tiles(1) + below(r, tiles(7) as u32) as Fx) as i64)
    }

    /// Where the portal sets a character down: somewhere in the glade, different each time.
    fn landing(&self, id: u32, k: usize) -> V2 {
        // The testing drop point is for players only: residents landing in a far lair would
        // only die and crowd Pocket Dim.
        if let Some((x, y)) = self.landing_at.filter(|_| self.chars[id as usize].kind != Kind::Resident) {
            return V2::new(tiles(x) + ONE / 2, tiles(y) + ONE / 2);
        }
        let r = roll(self.cfg.seed ^ ((id as u64) << 20), self.tick, P_LAND);
        self.terrain.realm_center(k).step((r & 0xFFFF) as Angle, (tiles(3) + below(r >> 16, (terrain::GLADE_RADIUS - tiles(8)) as u32) as Fx) as i64)
    }

    // ---- The tick --------------------------------------------------------------------------

    pub fn step(&mut self) {
        crate::prof::start();
        self.tick += 1;
        let tick = self.tick;
        let content = self.content.clone();
        let tune = self.tune;
        let town = self.town;
        self.spawned.clear();
        self.new_volleys.clear();
        self.stats = TickStats::default();
        self.exchange.clock = self.tick as i64;

        // 1. Commands, in submission order.
        let mut cmds = std::mem::take(&mut self.commands);
        for (id, cmd) in cmds.drain(..) {
            // What the command did to the books is this character's doing (`econ.rs`).
            let before = (self.ledger.gold_minted, self.ledger.gold_burned, self.exchange.traded);
            let crafting = matches!(cmd, Command::Workshop { .. } | Command::Upgrade | Command::Craft { .. });
            let held = |w: &World| w.chars.get(id as usize).map_or(0, |c| c.pack.iter().filter(|&&g| g != 0).count() as u64 + c.inv[HERB] as u64 + c.inv[ORE] as u64 + c.inv[ESSENCE] as u64);
            let had = if crafting { held(self) } else { 0 };
            // ECON-012: a pack item used up by using it (not an egg, which moves to the basket),
            // and gear listed with its rarity or enchantments wiped.
            let use_slot = match cmd {
                Command::UseItem { slot } => self.chars.get(id as usize).and_then(|c| c.pack.get(slot as usize).copied()).filter(|&g| g != 0 && item::item(g).is_some_and(|it| it.egg_rarity().is_none())).map(|g| (slot, g)),
                _ => None,
            };
            let wiped = match cmd {
                Command::Offer { code, buy: false, .. } if code != self.market_key(code) && item::item(code).is_some_and(|it| it.slot <= item::RING) => Some(self.live_sells(id)),
                _ => None,
            };
            if let Some((cause, link)) = self.command_cause(id, &cmd) {
                self.note_cause(id, cause, link);
            }
            self.apply(id, cmd);
            self.sync_stock(id);
            let (made, removed, traded) = (self.ledger.gold_minted - before.0, self.ledger.gold_burned - before.1, (self.exchange.traded.0 - before.2 .0, self.exchange.traded.1 - before.2 .1));
            let used = if crafting { had.saturating_sub(held(self)) } else { 0 };
            let consumed = use_slot.is_some_and(|(slot, g)| self.chars.get(id as usize).is_some_and(|c| c.pack.get(slot as usize) != Some(&g)));
            let normalized = wiped.is_some_and(|n| self.live_sells(id) > n);
            if let Some(e) = self.econ_of(id) {
                e.consumed += consumed as u64;
                e.normalized += normalized as u64;
                e.gold_made += made;
                e.gold_removed += removed;
                e.market_units += traded.0;
                e.market_gold += traded.1;
                e.used_in_crafting += used;
            }
            if made > 0 && self.chars.get(id as usize).is_some_and(|c| c.kind == Kind::Resident) {
                self.watch.resident_market.loot_gold += made;
            }
            self.watch_command(id, made);
        }
        crate::prof::mark(0);
        self.econ_step();
        self.pet_econ_step();
        self.commands = cmds;
        self.barter_step();
        self.dps_step();
        self.gather_step();
        crate::prof::mark(1);

        // 2. Characters: respawn, cooldowns, movement, regeneration, attacks, abilities.
        let side = self.side;
        self.heals.clear();
        for i in 0..self.chars.len() {
            let mut c = self.chars[i];
            if !c.online {
                continue;
            }
            if c.dead_until != 0 {
                if tick >= c.dead_until {
                    c.dead_until = 0;
                    (c.form, c.form_hexed) = (0, false);
                    c.pos = self.spawn_point(c.id);
                    c.hp = c.max_hp();
                    c.mp = c.max_mp();
                }
                self.chars[i] = c;
                continue;
            }
            c.fire_cd = c.fire_cd.saturating_sub(256);
            c.ability_cd = c.ability_cd.saturating_sub(1);
            c.potion_cd = c.potion_cd.saturating_sub(1);
            c.mana_cd = c.mana_cd.saturating_sub(1);
            c.wind_cd = c.wind_cd.saturating_sub(1);
            c.luck = c.luck.saturating_sub(1);
            if c.food_ticks > 0 {
                c.food_ticks -= 1;
                if c.food_ticks == 0 {
                    c.food = 0;
                    c.recompute();
                    c.inv_rev += 1;
                }
            }
            status::step(&mut c.status);
            status::step(&mut c.guard);
            // An admin's god toggle: untouchable, and full of health and mana.
            if c.god {
                status::give(&mut c.status, status::INVINCIBLE, 3);
                (c.hp, c.mp) = (c.max_hp(), c.max_mp());
            }
            // Arriving somewhere new (a portal, the realm, a recall): two seconds untouchable.
            if c.pos.dist2(c.last_pos) > sq(tiles(3)) {
                status::give(&mut c.status, status::INVINCIBLE, status::ticks(20));
            }
            // Forms: Hexed holds its own for as long as it lasts; any other ends on its time.
            let hexed = status::has(c.smask(), status::HEXED) && content.hex_form() != 0;
            if hexed {
                (c.form, c.form_hexed, c.form_until) = (content.hex_form(), true, u32::MAX);
            } else if c.form != 0 && (c.form_hexed || tick >= c.form_until) {
                (c.form, c.form_hexed) = (0, false);
            }
            let form = content.form(c.form);
            c.pos = walk(&c, c.input.mv, &tune, &content, &self.terrain);
            c.last_pos = c.pos;
            let safe = in_safe(town, c.pos);
            // Waystones walked up to work for this character in this realm until it closes.
            if (tick + c.id) % 5 == 0 {
                reach_waystones(&self.terrain, &mut c);
            }

            // Regeneration, five times a second, staggered so the cost is spread over ticks.
            // Town restores a tenth of both bars a second; elsewhere it is Vitality and Wisdom.
            if (tick + c.id) % 6 == 0 {
                let (max_hp, max_mp) = (c.max_hp(), c.max_mp());
                let cap = c.heal_cap(tune.get(tn::HEAL_CAP));
                c.heal_left = (c.heal_left + cap / 5 + 1).min(cap);
                if safe {
                    c.hp = (c.hp + max_hp / 50 + 1).min(max_hp);
                    c.mp = (c.mp + max_mp / 50 + 1).min(max_mp);
                } else {
                    // Vitality and Wisdom, enchantments' flat regeneration, and Healing and
                    // Energized; Sick stops all of the health, Quiet all of the mana, and
                    // Bleeding stops Vitality and drains 20 a second (never the last point).
                    let m = c.smask();
                    // In combat (hit within the last seconds): Vitality heals at half speed.
                    let fighting = c.last_hit != 0 && tick - c.last_hit < secs(tune.get(tn::COMBAT_SECS).max(0) as u32);
                    let mut hp_milli = if status::has(m, status::BLEEDING) { 0 } else { hp_regen_milli(c.stats[VIT]) * if fighting { tune.get(tn::COMBAT_REGEN).clamp(0, 100) as u32 } else { 100 } / 100 };
                    hp_milli += 1000 * c.worn_sum(Effect::RegenHp).max(0) as u32 + if status::has(m, status::HEALING) { 20_000 } else { 0 };
                    if status::has(m, status::SICK) {
                        hp_milli = 0;
                    }
                    let mut mp_milli = mp_regen_milli(c.stats[WIS]) + 1000 * c.worn_sum(Effect::RegenMp).max(0) as u32 + if status::has(m, status::ENERGIZED) { 10_000 } else { 0 };
                    if status::has(m, status::QUIET) {
                        mp_milli = 0;
                    }
                    let hp = c.hp_milli as u32 + hp_milli / 5;
                    let mp = c.mp_milli as u32 + mp_milli / 5;
                    // Regeneration counts toward the healing cap like any other healing.
                    c.soak((hp / 1000) as i32);
                    c.mp = (c.mp + (mp / 1000) as i32).min(max_mp);
                    (c.hp_milli, c.mp_milli) = ((hp % 1000) as u16, (mp % 1000) as u16);
                    if status::has(m, status::BLEEDING) {
                        c.hp = (c.hp - 4).max(c.hp.min(1));
                    }
                    if status::has(m, status::POISONED) {
                        c.hp = (c.hp - 2).max(c.hp.min(1));
                    }
                }
            }

            // Attack: Dexterity sets the period. The fraction of a tick left over carries into
            // the next period, so the average rate is exact.
            if c.input.fire && c.can_fire() && status::can_fire(c.smask()) && !safe && c.equip[0] != 0 {
                let w = c.weapon_def();
                let spec = c.fire_spec();
                // The weapon's own look (`Content::weapon_shot`): it flies like the family's shot.
                let shot_id = spec.shot.unwrap_or_else(|| content.weapon_shot(c.equip[0], w.shot_in(&content)));
                c.fire_cd += crate::form::fire_period(tune.fire_period(c.class, c.fire_period()), form);
                c.shots += 1;
                // A form with its own attack: every client draws it from the event, since
                // none of them can tell from the attack counter what was fired.
                let own = form.and_then(|f| f.weapon);
                // Another family than the class's own fires its own way, which no client can
                // tell from the attack counter either: an event too (the wielder's client
                // drew its own already and drops the echo).
                let other = own.is_none() && item::fires_as_event(c.class, c.equip[0]);
                if own.is_none() && !other {
                    c.shot_count = c.shot_count.wrapping_add(1);
                }
                let (shot_id, spec) = match own {
                    Some((shot, shots, deg)) => (shot, item::FireSpec { shots, spread: (deg as u32 * 65536 / 360) as Angle, ..spec }),
                    None => (shot_id, spec),
                };
                // A form's own attack goes by the whole of the worn weapon's volley, so a weapon
                // that splits its damage over several shots is worth as much to a claw as any other.
                let form_dmg = form.map_or(100, |f| f.dmg_pct as i32) * if own.is_some() { w.shots.max(1) as i32 } else { 1 };
                let sharp = (100 + c.weapon_mods().sum(Effect::Damage)) * (100 + c.set_dmg as i32) / 100;
                let far = status::far(((spec.life_pct - 100) / 10).min(7) as u8, c.smask());
                // Weak: Attack counts for nothing. Damaging: a quarter more.
                let (att, damaging) = status::attack(c.stats[ATT], c.smask());
                // CLASS-002 (`--inspired-dmg`, or the dev knob `inspired_dmg`; both off by default):
                // Inspired also hits harder. One status bit: Bards never stack it.
                let inspired_pct = self.econ_cfg.inspired_pct(tune.get(tn::INSPIRED_DMG));
                let damaging = if status::has(c.smask(), status::INSPIRED) { damaging * (100 + inspired_pct) / 100 } else { damaging };
                let shot = Volley {
                    origin: c.pos,
                    start: tick,
                    base: status::aim(c.input.aim, c.smask()),
                    // A weapon's shots fly together unless it says otherwise (a staff's two bolts
                    // weave along one line); only a form's own attack may be a ring.
                    spread: if own.is_some() { ring_spread(spec.shots, spec.spread) } else { spec.spread },
                    count: spec.shots,
                    shot: shot_id,
                    dmg: (tune.weapon_dmg(c.class, weapon_roll(w, c.weapon, att, roll(c.seed, tick, P_DMG)) * sharp / 100 * damaging / 100) as i64 * form_dmg as i64 / 100 * spec.dmg_pct as i64 / 100).max(1) as i32,
                    owner: c.id,
                    hostile: false,
                    live: live_mask(spec.shots),
                    flags: V_WEAPON | if own.is_some() { V_EVENT | devices::V_DEVICE } else if other { V_EVENT } else { 0 } | if content.shot(shot_id).pierce || spec.pierce { V_PIERCE } else { 0 },
                    stun: 0,
                    life: crate::shot::stretched_life(content.shot(shot_id).life, far),
                    far,
                    // A form's own attack may inflict a status (the DR-12 candidate Bear's Daze).
                    pierced: [NONE; 6], inflict: form.filter(|_| own.is_some()).map_or(u8::MAX, |f| f.inflict.0), inflict_x10: form.filter(|_| own.is_some()).map_or(0, |f| f.inflict.1), chain: 0, leech: (0, 0),
                };
                self.volleys.push(shot);
                self.new_volleys.push(shot);
                self.spawned.push(c.pos);
                // A secondary attack (`set::ON_ATTACK`): every so many volleys a worn item
                // leaves its device where the wearer stands, at a share of the weapon's hit.
                if c.set_attack {
                    c.set_count[3] = (c.set_count[3] + 1) % SET_COUNT_WRAP;
                    let procs = crate::set::bonus(&c.equip).procs;
                    // An attack echo (Echo Chamber): every so many weapon attacks, this volley
                    // flies again a moment later at a share of its damage. It counts attacks
                    // (volleys), not bullets. The echo is not an attack: it is not counted, so
                    // it can never echo, and it fires no on-hit or on-kill effect.
                    if procs.iter().any(|p| p.0.echo_ticks > 0) {
                        c.echo_count = (c.echo_count + 1) % SET_COUNT_WRAP;
                        for (p, piece) in procs.iter().filter(|p| p.0.on == crate::set::ON_ATTACK && p.0.echo_ticks > 0) {
                            if c.echo_count % p.every == 0 && c.proc_gate(p, *piece, tick) {
                                let echo = Volley { dmg: (shot.dmg as i64 * p.power_pct as i64 / 100).max(1) as i32, flags: shot.flags & V_PIERCE | V_EVENT | devices::V_DEVICE, ..shot };
                                self.echoes.push((tick + p.echo_ticks as u32, c.id, *piece, echo));
                            }
                        }
                    }
                    for (p, piece) in procs.iter().filter(|p| p.0.on == crate::set::ON_ATTACK && p.0.echo_ticks == 0) {
                        if let (true, Some(kind)) = (c.set_count[3] % p.every == 0, content.device_id(&p.device)) {
                            if !c.proc_gate(p, *piece, tick) {
                                continue;
                            }
                            let base = weapon_avg(c.weapon_def(), c.weapon, c.stats[ATT]);
                            // At its reach: where the volley's bullets end, the middle of them.
                            let at = if p.at_reach {
                                let age = shot.life.saturating_sub(1) as u32;
                                let n = shot.count.max(1) as i64;
                                let (sx, sy) = (0..shot.count.max(1)).map(|b| shot.bullet_at(&content, b, age)).fold((0i64, 0i64), |(x, y), q| (x + q.x as i64, y + q.y as i64));
                                V2 { x: (sx / n) as Fx, y: (sy / n) as Fx }
                            } else {
                                c.pos
                            };
                            self.deploys.push((c.id, kind, at, (base as i64 * p.power_pct as i64 / 100).max(1) as i32, *piece, 0, 0));
                        }
                    }
                }
            }

            // Ability: needs its item worn, costs mana, has its own cooldown, and scales with
            // the item's tier and Wisdom. Attack does not touch it.
            // The worn item's style decides what it does (`class::ABILITY_STYLES`).
            let a = c.ability();
            let (cost, cooldown) = tune.ability_cost(item::ability_cost(c.class, c.equip[1]));
            // Hold to channel (`Ability::channel`): letting go starts the cooldown.
            crate::class::channel_step(c.input.ability, &mut c.channeling, &mut c.ability_cd, cooldown);
            // Mark and return (`Ability::recall`): a fresh press while the mark lasts steps back
            // to it, free and whatever the cooldown says; that press casts nothing.
            let pressed = c.input.ability && !c.key_was;
            c.key_was = c.input.ability;
            let back = pressed && a.recall > 0 && c.mark.1 > tick && status::can_cast(c.smask()) && c.pos.dist2(c.mark.0) <= sq(crate::class::RECALL_REACH);
            if back {
                c.pos = c.mark.0;
                c.mark.1 = 0;
                c.last_pos = c.pos;
            }
            let ready = !back && c.ability_cd == 0 && !safe && c.mp >= cost as i32 && status::can_cast(c.smask()) && form.map_or(true, |f| f.casts) && c.ability_tier().is_some();
            // Hold and release (`Ability::charge`): the longer the key was held, the more power.
            let power = charge_step(a, c.input.ability && !back, ready, &mut c.held);
            if (c.held > 0 || c.channeling) && a.on_hold != NO_STATUS {
                status::give(&mut c.status, a.on_hold, 3);
            }
            let potency = (100 + c.worn_sum(Effect::Potency)) * power.unwrap_or(100) as i32 / 100;
            if let (true, Some(tier)) = (power.is_some(), c.ability_tier()) {
                let spent = cost as i32 - cost as i32 * (c.set_fx[crate::set::FX_REFUND] as i32).min(60) / 100;
                c.mp -= spent;
                c.ability_cd = crate::class::cast_wait(a, &mut c.channeling, cooldown);
                let stood = c.pos;
                if a.recall > 0 && a.blink > 0 {
                    c.mark = (stood, tick + status::ticks(a.recall as u32) as u32);
                }
                // A step or a dash: toward the cursor in an instant, as far as the ground is open.
                if a.blink > 0 {
                    let want = (c.input.reach as Fx * ONE / 4).min(a.blink);
                    let mut gone = 0;
                    while gone < want {
                        let to = c.pos.step(c.input.aim, (ONE / 4) as i64);
                        if terrain::blocked(self.terrain.at(to)) {
                            break;
                        }
                        c.pos = to;
                        gone += ONE / 4;
                    }
                    // A step of one's own is not an arrival: it earns no two seconds untouchable.
                    c.last_pos = c.pos;
                }
                // What the ability and its item's enchantments (Rallying, Bracing) give you.
                if a.on_self.0 != NO_STATUS {
                    status::give(&mut c.status, a.on_self.0, status::ticks(a.on_self.1 as u32));
                }
                if let Some(it) = item::item(c.equip[1]) {
                    for (e, v) in it.mods.effects() {
                        if let Effect::OnAbility(st) = e {
                            status::give(&mut c.status, st, status::ticks(10 * v as u32));
                        }
                    }
                }
                let wis = c.ability_wis();
                if a.blesses() {
                    let (st, x10) = a.on_allies;
                    let amount = if a.leech > 0 { 0 } else { tune.pct(tn::HEAL, (ability_heal(a, wis, tier) * potency / 100) as i64) as i32 };
                    self.heals.push((c.pos, a.heal_radius, amount, st, status::ticks(x10 as u32), a.cleanse, c.id, status::ticks(a.ward as u32)));
                    // A ring for clients to draw.
                    self.new_volleys.push(Volley {
                        origin: c.pos,
                        start: tick,
                        base: 0,
                        spread: 0,
                        count: 0,
                        shot: 0,
                        dmg: 0,
                        owner: c.id,
                        hostile: false,
                        live: 0,
                        flags: V_EVENT | V_HEAL,
                        stun: 0,
                        life: 10,
                        far: 0,
                        pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0),
                    });
                }
                if a.shots > 0 {
                    let cast = Volley {
                        origin: ability_origin(a, c.pos, c.input.aim, c.input.reach),
                        start: tick,
                        base: c.input.aim,
                        spread: ring_spread(a.shots, a.spread),
                        count: a.shots,
                        shot: a.shot_in(&content),
                        dmg: tune.ability_dmg(c.class, ability_damage(a, c.level, wis, tier) * potency / 100),
                        owner: c.id,
                        hostile: false,
                        live: live_mask(a.shots),
                        flags: V_EVENT | if content.shot(a.shot_in(&content)).pierce { V_PIERCE } else { 0 } | if a.hex { V_HEX } else { 0 },
                        stun: a.stun,
                        life: content.shot(a.shot_in(&content)).life,
                        far: 0,
                        pierced: [NONE; 6],
                        inflict: a.on_hit.0,
                        inflict_x10: a.on_hit.1, chain: 0,
                        leech: if a.leech > 0 { ((tune.pct(tn::HEAL, (ability_heal(a, wis, tier) * potency / 100) as i64) / 3).clamp(1, u16::MAX as i64) as u16, a.leech) } else { (0, 0) },
                    };
                    self.volleys.push(cast);
                    self.new_volleys.push(cast);
                    self.spawned.push(cast.origin);
                }
                // The form it gives. Hexed is not shaken off by changing shape.
                // DR-12 candidate (`druid_forms_c`, 0 by default): the `-c` row of a form where
                // the pack has one (1: Wolf and Bear; 2: Hawk too).
                let cand = match (tune.get(tn::DRUID_FORMS_C), a.form.0) {
                    (_, "") | (0, _) => 0,
                    (1, "hawk") => 0,
                    _ => content.form_id(&format!("{}-c", a.form.0)),
                };
                // CLASS-001 (`--bear-daze`, off by default): the live Bear's row with Daze on its claws.
                // CLASS-001 targeted candidates (`--druid-wolf-c`, `--druid-bear-c`, off by default).
                let cand = match a.form.0 {
                    "wolf" if cand == 0 && self.econ_cfg.druid_wolf_c => content.form_id("wolf-c"),
                    "bear" if cand == 0 && self.econ_cfg.druid_bear_c => content.form_id("bear-c"),
                    _ => cand,
                };
                let cand = if cand == 0 && a.form.0 == "bear" && self.econ_cfg.bear_daze { content.form_id("bear-daze") } else { cand };
                if let (n @ 1.., false) = (if cand > 0 { cand } else { content.form_id(a.form.0) }, c.form_hexed) {
                    (c.form, c.form_until) = (n, tick + status::ticks(a.form.1 as u32) as u32);
                }
                // What it leaves standing: placed once everyone has moved (below).
                if let Some(kind) = content.device_id(a.device).filter(|_| !a.device.is_empty()) {
                    let power = if a.dmg > 0 { tune.ability_dmg(c.class, ability_damage(a, c.level, wis, tier) * potency / 100) } else { tune.pct(tn::HEAL, (ability_heal(a, wis, tier) * potency / 100) as i64) as i32 };
                    // After a step or a dash, it is left where the caster stood.
                    let at = if a.blink > 0 { stood } else { ability_origin(a, c.pos, c.input.aim, c.input.reach) };
                    self.deploys.push((c.id, kind, at, power, item::def_id(c.equip[1]), 0, 0));
                }
                // A worn set's proc (`set.rs`): every so many casts it leaves its device too.
                let procs = crate::set::bonus(&c.equip).procs;
                if procs.iter().any(|p| p.0.on == crate::set::ON_ABILITY) {
                    c.set_count[0] = (c.set_count[0] + 1) % SET_COUNT_WRAP;
                }
                for (p, piece) in procs.iter().filter(|p| p.0.on == crate::set::ON_ABILITY) {
                    if c.set_count[0] % p.every == 0 {
                        if let Some(kind) = content.device_id(&p.device) {
                            if !c.proc_gate(p, *piece, tick) {
                                continue;
                            }
                            let base = if a.dmg > 0 { tune.ability_dmg(c.class, ability_damage(a, c.level, wis, tier) * potency / 100) } else { weapon_avg(c.weapon_def(), c.weapon, c.stats[ATT]) };
                            let at = if a.blink > 0 { stood } else { ability_origin(a, c.pos, c.input.aim, c.input.reach) };
                            self.deploys.push((c.id, kind, at, (base as i64 * p.power_pct as i64 / 100).max(1) as i32, *piece, 0, 0));
                        }
                    }
                }
                // A movement ability (`set::ON_MOVE`: a step, dash or blink) counts on its own,
                // and leaves the device where the caster stood (Riftwalker, 2026-12-15).
                if a.blink > 0 && procs.iter().any(|p| p.0.on == crate::set::ON_MOVE) {
                    let n = crate::set::ON_MOVE as usize;
                    c.set_count[n] = (c.set_count[n] + 1) % SET_COUNT_WRAP;
                    for (p, piece) in procs.iter().filter(|p| p.0.on == crate::set::ON_MOVE) {
                        if c.set_count[n] % p.every == 0 {
                            if let (Some(kind), true) = (content.device_id(&p.device), c.proc_gate(p, *piece, tick)) {
                                let base = weapon_avg(c.weapon_def(), c.weapon, c.stats[ATT]);
                                self.deploys.push((c.id, kind, stood, (base as i64 * p.power_pct as i64 / 100).max(1) as i32, *piece, 0, 0));
                            }
                        }
                    }
                }
                // Mana spent (`set::ON_MANA`): what the cast cost counts toward the next one.
                if procs.iter().any(|p| p.0.on == crate::set::ON_MANA) {
                    c.mana_spent = c.mana_spent.saturating_add(spent.max(0) as u32);
                    for (p, piece) in procs.iter().filter(|p| p.0.on == crate::set::ON_MANA) {
                        if c.mana_spent >= p.mana as u32 {
                            c.mana_spent -= p.mana as u32;
                            c.mana_spent = c.mana_spent.min(p.mana as u32 - 1);
                            if let (true, Some(kind)) = (c.proc_gate(p, *piece, tick), content.device_id(&p.device)) {
                                self.deploys.push((c.id, kind, c.pos, (c.max_hp() as i64 * p.power_pct as i64 / 100).max(1) as i32, *piece, 0, 0));
                            }
                        }
                    }
                }
            }
            self.chars[i] = c;
        }
        self.fire_echoes();
        for k in 0..self.deploys.len() {
            let (owner, kind, at, power, gear, gen, chain) = self.deploys[k];
            if let Some(slot) = self.deploy(owner, kind, at, power, gear) {
                (self.devices[slot as usize].gen, self.devices[slot as usize].chain) = (gen, chain);
            }
        }
        self.deploys.clear();
        crate::prof::mark(2);
        self.pets_step();
        self.workshops_step();
        self.journeys_step();
        crate::prof::mark(3);

        // 3. Character grid: only those who can be shot.
        self.entries.clear();
        for c in &self.chars {
            if c.online && c.dead_until == 0 && !in_safe(town, c.pos) {
                self.entries.push((c.id, c.pos));
            }
        }
        self.char_grid.rebuild(&self.entries);
        self.entries.clear();
        for c in &self.chars {
            if c.online && c.dead_until == 0 {
                self.entries.push((c.id, c.pos));
            }
        }
        self.crowd_grid.rebuild(&self.entries);

        // Heals cast this tick reach the caster and every ally in range.
        for k in 0..self.heals.len() {
            let (pos, radius, amount, st, ticks, cleanse, by, ward) = self.heals[k];
            let chars = &mut self.chars;
            let mut points = 0;
            self.char_grid.around(pos, radius, |id| {
                let c = &mut chars[id as usize];
                if c.pos.dist2(pos) <= sq(radius) {
                    let other = (id != by) as u32;
                    // Sick: no healing takes. The healing cap holds for everyone it reaches.
                    if ward > 0 {
                        // A shield, not a heal: the larger one stays, for the new one's time.
                        if !status::has(c.smask(), status::WARDED) {
                            c.ward = 0;
                        }
                        c.ward = c.ward.max(amount);
                        c.status[status::WARDED as usize] = ward;
                        points += SUPPORT_BUFF * other;
                    } else if !status::has(c.smask(), status::SICK) {
                        points += (c.soak(amount) as i64 * 100 * SUPPORT_HEAL as i64 / c.max_hp().max(1) as i64) as u32 * other;
                    }
                    if st != NO_STATUS {
                        status::give(&mut c.status, st, ticks);
                        points += SUPPORT_BUFF * other;
                    }
                    if cleanse {
                        let mut cleared = false;
                        for s in (0..status::COUNT as u8).filter(|&s| !status::positive(s)) {
                            cleared |= c.status[s as usize] > 0;
                            c.status[s as usize] = 0;
                        }
                        points += SUPPORT_BUFF * other * cleared as u32;
                    }
                }
            });
            self.support(by, points);
        }

        crate::prof::mark(4);
        self.monsters_dot();
        crate::prof::mark(5);

        // 4. Monsters: dungeon health follows the party inside (keeping each one's share of it).
        if tick % PARTY_HP_EVERY == 0 {
            let mut inside = [0usize; 256];
            for c in self.chars.iter().filter(|c| c.online && c.dead_until == 0) {
                if let Some(p) = self.terrain.pocket_at(c.pos) {
                    inside[p.min(255)] += 1;
                }
            }
            // Live tuning (`tune::MON_HP`, `DUNGEON_HP`) scales every monster the same way.
            let (realm_hp, den_hp, party) = (tune.get(tn::MON_HP), tune.get(tn::DUNGEON_HP), tune.get(tn::PARTY_HP));
            for (i, m) in self.monsters.iter_mut().enumerate() {
                let pct = if m.pocket == 255 { realm_hp as u32 } else { party_hp_pct_at(inside[m.pocket as usize], party as u32) as u32 * den_hp as u32 / 100 }.clamp(1, u16::MAX as u32) as u16;
                if pct != m.hp_pct {
                    self.dorm.clear(i);
                    if m.hp > 0 {
                        m.hp = (m.hp as i64 * pct as i64 / m.hp_pct as i64).max(1) as i32;
                    }
                    m.hp_pct = pct;
                }
            }
        }
        crate::prof::mark(16);
        // Then respawn, target, then whatever their current phase says: move and attack.
        // Nothing appears where a visitor could see it: these are the places to keep clear of.
        self.hide.clear();
        for c in self.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor && self.terrain.pocket_at(c.pos).is_none()) {
            self.hide.push(c.pos);
        }
        self.nav.used = 0;
        let chunks = (self.terrain.side + WARM_CHUNK - 1) / WARM_CHUNK;
        // Only the chunks marked last tick are unmarked (a big map has most of a million).
        if self.warm.len() != (chunks * chunks) as usize {
            self.warm.clear();
            self.warm.resize((chunks * chunks) as usize, false);
            self.dorm.warm_list.clear();
        }
        for &k in &self.dorm.warm_list {
            self.warm[k as usize] = false;
        }
        self.dorm.warm_list.clear();
        for c in self.chars.iter().filter(|c| c.online && c.dead_until == 0) {
            let (cx, cy) = (c.pos.x / tiles(WARM_CHUNK), c.pos.y / tiles(WARM_CHUNK));
            for y in (cy - WARM_REACH).max(0)..=(cy + WARM_REACH).min(chunks - 1) {
                for x in (cx - WARM_REACH).max(0)..=(cx + WARM_REACH).min(chunks - 1) {
                    let k = (y * chunks + x) as usize;
                    if !self.warm[k] {
                        self.warm[k] = true;
                        self.dorm.warm_list.push(k as u32);
                    }
                }
            }
        }
        self.dormancy_prologue(chunks);
        crate::prof::mark(17);
        let warm = |p: V2, warm: &[bool]| {
            let (x, y) = (p.x / tiles(WARM_CHUNK), p.y / tiles(WARM_CHUNK));
            x < 0 || y < 0 || x >= chunks || y >= chunks || warm[(y * chunks + x) as usize]
        };
        let mut warding: Vec<u32> = Vec::new();
        let (len, mut next) = (self.monsters.len(), 0);
        while next < len {
            // Dormant: idle out of reach, nothing below would change it (dormancy.rs). Whole
            // runs of them are passed over without reading them.
            let i = self.dorm.next_awake(next, len);
            next = i + 1;
            if i >= len {
                break;
            }
            // Asleep until something wakes it (a realm not open, an add gone, a spent slot):
            // nothing below changes it (stage D2, 2026-12-14: three monsters in four are such
            // slots in a twenty-ring world, and copying each one out and back every tick cost
            // more than the live ones).
            if self.monsters[i].respawn_at == u32::MAX {
                self.dorm.park(i);
                continue;
            }
            let mut m = self.monsters[i];
            let def = content.monster(m.kind);
            let max_hp = m.max_hp(&content);
            // Sealed: its dungeon's objectives still stand.
            if self.sealed.contains(&(i as u32)) {
                m.status[status::INVULNERABLE as usize] = m.status[status::INVULNERABLE as usize].max(3);
            }
            // An add lasts while the one that called it lives and fights.
            if m.master != NONE && m.respawn_at == 0 {
                let boss = self.monsters[m.master as usize];
                if boss.respawn_at != 0 || boss.calm > ADDS_LINGER {
                    (m.respawn_at, m.shield_until) = (u32::MAX, tick);
                    m.target = NONE;
                    self.dealt.remove(&(i as u32));
                    self.monsters[i] = m;
                    continue;
                }
                warding.push(m.master);
            }
            if m.respawn_at != 0 {
                if tick >= m.respawn_at {
                    if m.camp == ROAMER {
                        // Back somewhere else in its ring, out of everyone's sight.
                        let r = roll(self.cfg.seed ^ (i as u64) << 24, tick, P_SPAWN + 7);
                        match find_spot(&self.terrain, self.terrain.realm_of(m.home).unwrap_or(0), m.tier, r, &self.hide) {
                            Some(at) => {
                                m.home = at;
                                m.kind = content.kind_in(m.tier, self.terrain.zone(at), harsh(self.terrain.at(at)), mix(r ^ 0x4B));
                            }
                            None => m.respawn_at = tick + SPAWN_RETRY,
                        }
                    } else if m.pocket == 255 && self.hide.iter().any(|h| h.dist2(m.home) < sq(SPAWN_HIDE)) {
                        // A camp or a lair waits until nobody is looking.
                        m.respawn_at = tick + SPAWN_RETRY;
                    }
                }
                if m.respawn_at != 0 && tick >= m.respawn_at {
                    m.respawn_at = 0;
                    m.pos = m.home;
                    m.hp = m.max_hp(&content);
                    m.target = NONE;
                    (m.phase, m.clock, m.way_on, m.sees) = (0, 0, false, true);
                    (m.fight, m.staged, m.shield) = (0, 0, 0);
                    m.unform();
                }
                self.monsters[i] = m;
                continue;
            }
            if m.target == NONE && !warm(m.pos, &self.warm) {
                // Out of everyone's sight, an enemy in another form is itself again, as hurt as it was.
                if m.forms > 0 {
                    let share = m.hp as i64 * 1000 / max_hp.max(1) as i64;
                    m.unform();
                    m.hp = (m.max_hp(&content) as i64 * share / 1000) as i32;
                    (m.phase, m.clock, m.staged) = (0, 0, 0);
                }
                // Nobody anywhere near: it stands where it is and heals, and only its strolls go
                // on (so it heads somewhere new once someone comes by). Most of a big realm is this.
                if m.camp == ROAMER && (tick + i as u32 * 37) % STROLL_EVERY == 0 {
                    let r = roll(self.cfg.seed ^ (i as u64) << 24, tick, P_SPAWN + 8);
                    let to = m.home.step((r & 0xFFFF) as Angle, (tiles(2) + below(r >> 16, tiles(4) as u32) as Fx) as i64);
                    let walk_r = def.radius().min(tenths(3));
                    if self.terrain.ring(to) == m.tier && !terrain::blocked(self.terrain.at(to)) && self.terrain.line_open(m.home, to, walk_r, true) {
                        m.home = to;
                    }
                }
                (m.hp, m.clock, m.way_on, m.stuck) = (max_hp, 0, false, false);
                status::step(&mut m.status);
                self.monsters[i] = m;
                self.maybe_sleep(i, ((m.pos.y / tiles(WARM_CHUNK)) * chunks + m.pos.x / tiles(WARM_CHUNK)) as usize);
                continue;
            }
            // A boss guarding a room (a lair, or a dungeon's boss chamber) only fights whoever
            // comes into the room, and never leaves it: it cannot be pulled through walls.
            // (A dungeon boss's room is its arena: bigger than a lair's.)
            let room = (def.boss && m.camp != NONE).then_some(m.home);
            let half = crate::config::room_half(m.pocket);
            let in_room = |p: V2, slack: Fx| room.map_or(true, |c| terrain::in_room(c, half + slack, p));
            if m.target != NONE {
                let t = &self.chars[m.target as usize];
                if !t.online || t.dead_until != 0 || (!def.boss && status::has(t.smask(), status::INVISIBLE)) || in_safe(town, t.pos) || t.pos.dist2(m.home) > sq(LEASH + (tune.pct(tn::MON_SIGHT, def.aggro() as i64) as Fx)) || !in_room(t.pos, BOSS_LEASH_SLACK) {
                    m.target = NONE;
                    m.way_on = false;
                    // A roamer that lost its quarry makes its home where it stands.
                    if m.camp == ROAMER && self.terrain.ring(m.pos) == m.tier && !terrain::blocked(self.terrain.at(m.pos)) {
                        m.home = m.pos;
                    }
                }
            }
            status::step(&mut m.status);
            if tick < m.stun_until || status::frozen(status::mask(&m.status)) {
                self.monsters[i] = m;
                continue;
            }
            if m.target == NONE && (tick + i as u32) % 10 == 0 {
                // The nearest character it can see: walls hide players.
                let (mut best, mut best_d) = (NONE, sq(tune.pct(tn::MON_SIGHT, def.aggro() as i64) as Fx));
                let (pos, chars, map) = (m.pos, &self.chars, &self.terrain);
                self.char_grid.around(pos, tune.pct(tn::MON_SIGHT, def.aggro() as i64) as Fx, |id| {
                    let p = chars[id as usize].pos;
                    let d = p.dist2(pos);
                    // An invisible character (a Rogue's cloak) is seen by bosses only.
                    let hidden = !def.boss && status::has(chars[id as usize].smask(), status::INVISIBLE);
                    if d < best_d && !hidden && in_room(p, 0) && map.line_open(pos, p, 0, false) {
                        best_d = d;
                        best = id;
                    }
                });
                m.target = best;
                m.sees = true;
            }
            // Where it is going (its target, or home), and whether a wall is in the way: then
            // it follows a path round (re-planned every `PATH_EVERY` ticks, staggered).
            let walk_r = def.radius().min(tenths(3));
            // A decoy in sight draws an ordinary enemy off whoever it is fighting.
            let lure = if m.target != NONE && !def.boss && !self.taunts.is_empty() { self.lure(m.pos, tune.pct(tn::MON_SIGHT, def.aggro() as i64) as Fx) } else { None };
            let dest = if m.target != NONE { lure.unwrap_or(self.chars[m.target as usize].pos) } else { m.home };
            let reached = m.way_on && m.pos.dist2(m.way) < sq(ONE / 4);
            if ((tick + i as u32) % PATH_EVERY == 0 || reached || m.stuck) && m.pos.dist2(dest) > sq(ONE / 2) {
                m.stuck = false;
                if m.target != NONE {
                    m.sees = self.terrain.line_open(m.pos, dest, 0, false);
                }
                if self.terrain.line_open(m.pos, dest, walk_r, true) {
                    m.way_on = false;
                } else if self.nav.used < PATHS_PER_TICK {
                    match self.nav.route(&self.terrain, m.pos, dest, walk_r) {
                        Some(w) => (m.way, m.way_on) = (w, true),
                        None => m.way_on = false,
                    }
                }
            }
            if m.way_on && m.pos.dist2(m.way) < sq(ONE / 4) {
                m.way_on = false;
            }
            let detour = m.way_on.then(|| m.pos.angle_to(m.way));
            let walk = |m: &mut Monster, a: Angle, speed: Fx, map: &Terrain| {
                let to = move_step(m.pos, Some(a), speed, map);
                if in_room(to, -ONE / 2) || !in_room(m.pos, -ONE / 2) {
                    // Hardly moving for all its trying: pressed into a wall or a corner. Plan a
                    // way round next tick instead of waiting for the next planning turn.
                    m.stuck = to.dist2(m.pos) < sq(speed / 3);
                    m.pos = to;
                }
            };
            if m.target != NONE {
                m.calm = 0;
                self.stats.engaged += 1;
                // Losing health moves it to its next phase, and each phase starts its own clock.
                let phase = def.phase_at(m.hp * 100 / max_hp);
                if phase != m.phase as usize {
                    (m.phase, m.clock) = (phase as u8, 0);
                }
                let ph = &def.phases[phase];
                m.fight = m.fight.saturating_add(1);
                // A phase's opening, once: its guard, its shield, its adds, its hazard.
                if m.staged != phase as u8 + 1 {
                    m.staged = phase as u8 + 1;
                    // An enemy form: it becomes another enemy row, as hurt as it was, and
                    // that row's phases take over from the next tick. Four changes a fight.
                    if let Some(kind) = ph.becomes.filter(|_| m.forms < MAX_FORMS) {
                        if m.forms == 0 {
                            m.first_kind = m.kind;
                        }
                        let share = m.hp as i64 * 1000 / max_hp.max(1) as i64;
                        (m.kind, m.forms, m.staged, m.clock, m.shield) = (kind, m.forms + 1, 0, 0, 0);
                        m.hp = ((m.max_hp(&content) as i64 * share / 1000) as i32).max(1);
                        m.phase = content.monster(kind).phase_at(m.hp * 100 / m.max_hp(&content).max(1)) as u8;
                        self.monsters[i] = m;
                        continue;
                    }
                    if ph.guard_x10 > 0 {
                        let s = &mut m.status[status::INVULNERABLE as usize];
                        *s = (*s).max(status::ticks(ph.guard_x10 as u32));
                    }
                    (m.shield, m.shield_until) = ph.shield.map_or((0, 0), |s| ((max_hp as i64 * s.hp_pct as i64 / 100) as i32, tick + status::ticks(s.secs_x10 as u32) as u32));
                    if let Some(a) = ph.adds {
                        self.calls.push((i as u32, a));
                        if a.guarded {
                            m.status[status::INVULNERABLE as usize] = m.status[status::INVULNERABLE as usize].max(4);
                        }
                    }
                    if let Some(h) = ph.hazard {
                        self.hazards.push((i as u32, h));
                    }
                } else if let Some(h) = ph.hazard.filter(|h| h.period > 0 && m.clock > 0 && m.clock % h.period as u32 == 0) {
                    self.hazards.push((i as u32, h));
                }
                // A shield that outlasts its clock: the enemy heals, and the shield is spent.
                if m.shield > 0 && tick >= m.shield_until {
                    m.shield = 0;
                    m.hp = (m.hp as i64 + max_hp as i64 * ph.shield.map_or(0, |s| s.heal_pct) as i64 / 100).min(max_hp as i64) as i32;
                }
                if ph.adds.is_some_and(|a| a.guarded) && self.warded.contains(&(i as u32)) {
                    m.status[status::INVULNERABLE as usize] = m.status[status::INVULNERABLE as usize].max(3);
                }
                let enraged = def.enrage.filter(|e| m.fight >= secs(e.secs as u32));
                // Temporal Slow: it lives every other tick, so it moves and attacks at half speed.
                if status::has(status::mask(&m.status), status::TEMPORAL_SLOW) && tick % 2 == 0 {
                    self.monsters[i] = m;
                    continue;
                }
                m.clock += 1;
                let tp = lure.unwrap_or(self.chars[m.target as usize].pos);
                let aim = m.pos.angle_to(tp);
                let d2 = m.pos.dist2(tp);
                let heading = match ph.movement {
                    // With a wall in the way, keeping distance means nothing: go round it.
                    _ if detour.is_some() && !matches!(ph.movement, Move::Still | Move::Blink(_)) => detour,
                    Move::Chase(keep) => (d2 > sq(tiles(keep))).then_some(aim),
                    Move::Flee(keep) => (d2 < sq(tiles(keep))).then_some(aim.wrapping_add(HALF)),
                    Move::Charge(keep) => (rushing(m.clock) || d2 > sq(tiles(keep))).then_some(aim),
                    Move::Blink(keep) => {
                        // Every beat it is somewhere else round its target, in sight of it.
                        if m.clock % crate::monster::BLINK_EVERY == 0 {
                            let r = roll(self.cfg.seed ^ (i as u64) << 24, tick, P_SPAWN + 9);
                            let to = tp.step((r & 0xFFFF) as Angle, tiles(keep) as i64);
                            if !terrain::blocked(self.terrain.at(to)) && in_room(to, -ONE / 2) && self.terrain.line_open(to, tp, walk_r, true) {
                                m.pos = to;
                            }
                        }
                        None
                    }
                    Move::Circle(keep) => Some(if d2 > sq(tiles(keep + 1)) {
                        aim
                    } else if d2 < sq(tiles(keep - 1)) {
                        aim.wrapping_add(HALF)
                    } else {
                        aim.wrapping_add(QUARTER)
                    }),
                    Move::Still => None,
                };
                // Winding up a telegraphed attack, it stands where its mark is.
                let heading = heading.filter(|_| !self.winds.iter().any(|w| w.0 == i as u32 && w.1 == phase as u8));
                if let Some(a) = heading {
                    // The same walking rule as characters: slide along a wall, never stick.
                    // Slowed: half speed. Paralyzed: none.
                    let mask = status::mask(&m.status);
                    let slow = if status::has(mask, status::PARALYZED) { 0 } else if status::has(mask, status::SLOWED) { 50 } else { 100 };
                    let rush = if matches!(ph.movement, Move::Charge(_)) && rushing(m.clock) && detour.is_none() { 3 } else { 1 };
                    walk(&mut m, a, tune.pct(tn::MON_SPEED, MON_SPEED as i64) as Fx * ph.speed_pct as Fx / 100 * slow / 100 * rush * enraged.map_or(100, |e| e.speed_pct as Fx) / 100, &self.terrain);
                }
                let before = m.pos;
                m.pos = self.spread(i as u32, m.pos, def.radius());
                if !in_room(m.pos, -ONE / 2) && in_room(before, -ONE / 2) {
                    m.pos = before;
                }
                // Nothing to shoot at through a wall; a boss's patterns go on regardless.
                if m.sees || def.boss {
                    for (k, attack) in ph.attacks.iter().enumerate() {
                        let mut locked = None;
                        if attack.warn > 0 {
                            // Its mark goes down a mark's life ahead, with the aim it will keep.
                            let ahead = self.content.device(attack.warn - 1).life as u32;
                            if (m.clock + attack.offset as u32 + ahead) % attack.period as u32 == 0 {
                                let base = self.attack_base(i as u32, attack, aim, m.clock + ahead);
                                if self.place_mark(i as u32, attack.warn - 1, m.pos, base).is_some() {
                                    self.winds.push((i as u32, phase as u8, k as u8, base, tick));
                                }
                            }
                        }
                        if (m.clock + attack.offset as u32) % attack.period as u32 == 0 {
                            if attack.warn > 0 {
                                // No warning shown (the phase began mid-beat): no attack.
                                let Some(at) = self.winds.iter().position(|w| w.0 == i as u32 && w.1 == phase as u8 && w.2 == k as u8) else { continue };
                                locked = Some(self.winds.swap_remove(at).3);
                            }
                            self.monster_attack(&m, i as u32, attack, aim, enraged.map_or(100, |e| e.dmg_pct as i32), locked);
                            m.volleys += 1;
                        }
                    }
                }
            } else {
                m.clock = 0;
                // Roamers stroll about their part of the ring now and then.
                if m.camp == ROAMER && (tick + i as u32 * 37) % STROLL_EVERY == 0 {
                    let r = roll(self.cfg.seed ^ (i as u64) << 24, tick, P_SPAWN + 8);
                    let to = m.home.step((r & 0xFFFF) as Angle, (tiles(2) + below(r >> 16, tiles(4) as u32) as Fx) as i64);
                    if self.terrain.ring(to) == m.tier && !terrain::blocked(self.terrain.at(to)) && self.terrain.line_open(m.home, to, walk_r, true) {
                        m.home = to;
                    }
                }
                let far = m.pos.dist2(m.home);
                if far > sq(ONE) {
                    let a = detour.unwrap_or_else(|| m.pos.angle_to(m.home));
                    walk(&mut m, a, tune.pct(tn::MON_SPEED, if far > sq(tiles(6)) { MON_SPEED * 2 } else { MON_SPEED } as i64) as Fx, &self.terrain);
                }
                if (tick + i as u32) % 10 == 0 {
                    m.pos = self.spread(i as u32, m.pos, def.radius());
                }
                m.calm = m.calm.saturating_add(1);
                // Rested: the fight starts over, openings and all.
                if !def.boss || m.calm as u32 >= secs(BOSS_CALM_SECS) {
                    (m.fight, m.staged, m.shield) = (0, 0, 0);
                    // An enemy in another form turns back, as hurt as it was.
                    if m.forms > 0 {
                        let share = m.hp as i64 * 1000 / max_hp.max(1) as i64;
                        m.unform();
                        m.hp = (m.max_hp(&content) as i64 * share / 1000) as i32;
                        (m.phase, m.clock) = (0, 0);
                    }
                }
                // A boss waits a while before it heals: walking away for a moment and coming
                // straight back does not undo the fight.
                // Vanish regen candidate (`--regen-after-hurt`, off): an ordinary monster that lost its
                // target (to invisibility, say) heals only once it has not been hurt for a while,
                // so a Vanish does not undo the party's work. Bosses keep `BOSS_CALM_SECS`.
                let rested = if def.boss { m.calm as u32 >= secs(BOSS_CALM_SECS) } else { !self.econ_cfg.regen_after_hurt || tick.saturating_sub(m.hurt_at) >= secs(crate::progression::REGEN_AFTER_HURT_SECS) };
                if tick % TICK_HZ == 0 && rested {
                    m.hp = (m.hp + max_hp / 10).min(max_hp);
                    // Healed whole: whoever hurt it before no longer shares it.
                    if m.hp >= max_hp && !self.dealt.is_empty() {
                        self.dealt.remove(&(i as u32));
                    }
                }
            }
            self.monsters[i] = m;
        }

        self.warded = warding;
        crate::prof::mark(6);
        self.encounter_openings();
        crate::prof::mark(7);

        // 5. Monster grid (dormant ones sit in its fixed part: dormancy.rs).
        self.dormancy_grid_sync();
        self.entries.clear();
        let (len, mut next) = (self.monsters.len(), 0);
        while next < len {
            let i = self.dorm.next_awake(next, len);
            next = i + 1;
            if i < len && self.monsters[i].respawn_at == 0 {
                self.entries.push((i as u32, self.monsters[i].pos));
            }
        }
        self.mon_grid.rebuild(&self.entries);
        crate::prof::mark(8);
        self.devices_step();
        self.halls_step();
        self.chains_step();
        crate::prof::mark(9);

        // 6. Volleys: every bullet is recomputed from its volley, swept, and tested.
        self.bullets.clear();
        let mut i = 0;
        while i < self.volleys.len() {
            let v = self.volleys[i];
            let sd = content.shot(v.shot);
            let age = tick - v.start;
            if age > v.life as u32 || v.live == 0 {
                self.volleys.swap_remove(i);
                continue;
            }
            if age == 0 {
                self.stats.bullets += v.live.count_ones();
                i += 1;
                continue;
            }
            // A beam does not fly: it is a line that hurts what stands in it, on its own beat.
            if let crate::shot::Path::Beam { every, .. } = sd.path {
                if age % every.max(2) as u32 == 0 {
                    for b in 0..v.count.min(16) {
                        self.beam_strike(&v, b);
                    }
                }
                i += 1;
                continue;
            }
            let mut live = v.live;
            for b in 0..v.count {
                let bit = 1u64 << b;
                if live & bit == 0 {
                    continue;
                }
                let (p0, p1) = (shot_pos(sd, v.origin, v.angle(b), b, age - 1), shot_pos(sd, v.origin, v.angle(b), b, age));
                // A bullet that moves more than three quarters of a tile a tick could step over a
                // wall between two ticks: for those the whole step is checked, not only its end.
                let fast = p0.dist2(p1) > sq(ONE * 3 / 4);
                let outside = p1.x < 0 || p1.y < 0 || p1.x >= side || p1.y >= side;
                if outside || !sd.passes_cover && (self.terrain.at(p1) == terrain::WALL || fast && !self.terrain.line_open(p0, p1, 0, false)) {
                    live &= !bit;
                    continue;
                }
                let reach = sd.radius() + if v.hostile { CHAR_RADIUS } else { tenths(14) };
                let min = V2::new(p0.x.min(p1.x) - reach, p0.y.min(p1.y) - reach);
                let max = V2::new(p0.x.max(p1.x) + reach, p0.y.max(p1.y) + reach);
                let mut hit = NONE;
                if v.hostile {
                    // Enemy bullets pierce: they hurt everyone in their way, once each.
                    let key = v.bullet_key(b);
                    let chars = &self.chars;
                    let mut hits = [NONE; 4];
                    self.char_grid.query(min, max, |id| {
                        let c = &chars[id as usize];
                        if c.dead_until == 0 && !c.pierced_by.contains(&key) && seg_hit(p0, p1, c.pos, reach) {
                            if let Some(free) = hits.iter_mut().find(|h| **h == NONE) {
                                *free = id;
                            }
                        }
                    });
                    for &h in hits.iter().filter(|&&h| h != NONE) {
                        let c = &mut self.chars[h as usize];
                        c.pierced_by.rotate_right(1);
                        c.pierced_by[0] = key;
                        self.armor_pierce = sd.armor_pierce;
                        self.hurt_character(h, v.dmg);
                        self.armor_pierce = false;
                        if v.inflict != u8::MAX && self.chars[h as usize].smask() & 1 << status::INVINCIBLE == 0 {
                            let c = &mut self.chars[h as usize];
                            if !content.form(c.form).is_some_and(|f| status::has(f.immune, v.inflict)) {
                                let secs = c.resisted(v.inflict_x10 as u32);
                                status::give_player(&mut c.status, &mut c.guard, v.inflict, secs);
                            }
                        }
                    }
                    self.devices_struck(p0, p1, sd.radius(), key, v.dmg);
                    self.bullets.push(BulletView {
                        pos: p1,
                        vel: V2::new(p1.x - p0.x, p1.y - p0.y),
                        radius: sd.radius(),
                        age: age as u16,
                        life: v.life,
                    });
                } else {
                    let chained = v.flags & V_CHAIN != 0;
                    // Every bullet of a piercing volley pierces, and strikes each monster it
                    // passes through once (bug B1: it used to remember only two, and only the
                    // first three bullets pierced).
                    let pierce = v.flags & V_PIERCE != 0 && !chained;
                    let (key, kbit) = if pierce { (v.volley_key(), 1u64 << b) } else { (0, 0) };
                    let mons = &self.monsters;
                    self.mon_grid.query(min, max, |id| {
                        let m = &mons[id as usize];
                        // The query reaches far enough for a boss; each monster is tested at its own size.
                        let reach = sd.radius() + content.monster(m.kind).radius();
                        if hit == NONE && !(pierce && m.struck(key, kbit)) && !(chained && v.pierced.contains(&id)) && m.respawn_at == 0 && !status::has(status::mask(&m.status), status::BANISHED) && seg_hit(p0, p1, m.pos, reach) {
                            hit = id;
                        }
                    });
                    // A hazard that can be destroyed (an enemy's device with health) is in the way.
                    if hit == NONE && self.foe_targets > 0 && self.hazards_struck(p0, p1, sd.radius(), v.bullet_key(b), v.dmg) && !pierce {
                        live &= !bit;
                    }
                    if hit != NONE {
                        if pierce {
                            self.monsters[hit as usize].strike(key, kbit);
                        } else {
                            live &= !bit;
                        }
                        self.armor_pierce = sd.armor_pierce;
                        self.by_device = v.flags & devices::V_DEVICE != 0;
                        let dmg = self.hex_detonate(hit, &v);
                        self.hurt_monster(hit, v.owner, dmg, v.stun, v.flags & V_WEAPON != 0);
                        self.by_device = false;
                        self.armor_pierce = false;
                        if v.inflict != u8::MAX {
                            self.dot_from = (v.dmg, v.owner);
                            self.inflict_monster(hit, v.inflict, v.inflict_x10 as u32);
                        }
                        // Drain: this enemy gives health back, if the cast still has some to give.
                        if self.volleys[i].leech.1 > 0 && self.monsters[hit as usize].leeched != v.bullet_key(0) {
                            self.wake(hit);
                            self.monsters[hit as usize].leeched = v.bullet_key(0);
                            self.volleys[i].leech.1 -= 1;
                            self.leech_heal(v.owner, v.leech.0 as i32);
                        }
                        // A chaining shot jumps on: one new bullet from what it struck toward
                        // the nearest enemy the chain has not touched, a little weaker.
                        let jumps = if chained { v.chain } else { sd.chain.0 };
                        if jumps > 0 && (chained || sd.chain.0 > 0) {
                            let mut struck = if chained { v.pierced } else { [NONE; 6] };
                            if let Some(free) = struck.iter_mut().find(|k| **k == NONE) {
                                *free = hit;
                                self.chain_on(&v, hit, struck, jumps);
                            }
                        }
                    } else if v.flags & V_HEAL == 0 && self.dummy_struck(v.owner, p0, p1, sd.radius()) {
                        // A training dummy in the hideout: the bullet stops, the meter counts.
                        live &= !bit;
                        self.hurt_dummy(v.owner, v.dmg, v.flags & V_WEAPON != 0);
                    } else if v.flags & V_HEAL == 0 {
                        // PvP, switched off for good (Austin, 2026-12-14). Kept for a possible arena
                        // event, which would also have to say where it holds.
                        let reach = sd.radius() + CHAR_RADIUS;
                        let chars = &self.chars;
                        if let Some(o) = chars.get(v.owner as usize).filter(|o| PVP_ENABLED && o.alive()) {
                            let free = |c: &Character, other: u32| c.foe == NONE || c.foe == other || tick >= c.foe_until;
                            self.char_grid.query(min, max, |id| {
                                let c = &chars[id as usize];
                                if hit == NONE && id != o.id && c.alive() && free(c, o.id) && free(o, id) && seg_hit(p0, p1, c.pos, reach) {
                                    hit = id;
                                }
                            });
                        }
                        if hit != NONE {
                            live &= !bit;
                            for (a, b) in [(v.owner, hit), (hit, v.owner)] {
                                let c = &mut self.chars[a as usize];
                                (c.foe, c.foe_until) = (b, tick + PVP_LOCK);
                            }
                            self.hurt_character_by(hit, v.dmg, v.owner);
                        }
                    }
                }
            }
            self.stats.bullets += live.count_ones();
            self.volleys[i].live = live;
            i += 1;
        }
        self.hex_flush();
        self.stats.volleys = self.volleys.len() as u32;
        crate::prof::mark(10);

        // 7. Index hostile bullets so residents can sense what a client would be drawing.
        self.entries.clear();
        for (i, b) in self.bullets.iter().enumerate() {
            self.entries.push((i as u32, b.pos));
        }
        self.bullet_grid.rebuild(&self.entries);
        crate::prof::mark(11);

        // 8. Housekeeping, once per second: dungeons, loot bags, market orders.
        if tick % TICK_HZ == 0 {
            self.tend_dungeons();
            self.tend_realm();
            // Market: offers of players away for days pause; guide prices drift.
            if tick % secs(60) == 0 {
                for i in 0..self.chars.len() {
                    if !self.chars[i].online && tick as i64 - self.away_since[i] >= OFFERS_PAUSE_AFTER {
                        self.exchange.set_paused(i as u32, true);
                    }
                }
            }
            if tick as u64 % (secs(tune.get(tn::DRIFT_SECS).max(1) as u32) as u64) == 0 {
                let codes: Vec<u64> = self.exchange.guides.keys().copied().collect();
                for code in codes {
                    let d = crate::pricing::initial_guide(code, &self.content.dungeons);
                    self.exchange.drift(code, d);
                }
            }
            // Residents get no daily gold (directive P121 §14, approved correction 2026-12-16).
            let mut i = 0;
            while i < self.bags.len() {
                if self.bags[i].expires <= tick {
                    match self.chars.get_mut(self.bags[i].owner as usize) {
                        Some(c) => c.inv_rev += 1,
                        None => self.public_rev += 1,
                    }
                    // Coins left on the ground (a permadeath's) go with the bag.
                    self.burn_gold(econ::B_BAGS, bag_coins(&self.bags[i]));
                    self.bag_gear_destroyed(i);
                    let (owner, eggs) = (self.bags[i].owner, pet_econ::eggs_in(self.bags[i].items.iter()));
                    self.eggs_gone(owner, &eggs, pet_econ::Gone::Destroyed);
                    // Its gear's ids end on the record (OPS-07: `bag-expired`).
                    self.empty_bag_gone(i);
                } else {
                    i += 1;
                }
            }
            let mut refunds = std::mem::take(&mut self.refunds);
            self.market.expire(tick, ORDER_TTL, &mut refunds);
            for r in refunds.drain(..) {
                self.refund(r);
            }
            self.refunds = refunds;
        }
        crate::prof::mark(12);
        // Last: every copy of gear keeps or gets its instance id, wherever this tick put it.
        self.settle_instances();
        // This tick's trades and time online, for the resident and abuse telemetry (S48).
        self.watch_step();
        crate::prof::mark(13);
    }

    /// Push a monster out of any neighbour it overlaps, so a pack spreads around its target
    /// instead of stacking on one spot. Uses last tick's monster grid (cheap, and the order is
    /// fixed, so it stays deterministic). Neighbours are seen at last tick's positions; each
    /// pushes at most half the overlap, so two monsters part over a few ticks without jitter.
    fn spread(&self, me: u32, pos: V2, radius: Fx) -> V2 {
        let reach = MON_SPACING.max(radius);
        let (mut px, mut py) = (0i64, 0i64);
        let (mons, content) = (&self.monsters, &self.content);
        self.mon_grid.around(pos, reach * 2, |id| {
            if id == me {
                return;
            }
            let o = &mons[id as usize];
            if o.respawn_at != 0 {
                return;
            }
            let want = reach.max(content.monster(o.kind).radius()) as i64;
            let (dx, dy) = ((pos.x - o.pos.x) as i64, (pos.y - o.pos.y) as i64);
            let d2 = dx * dx + dy * dy;
            if d2 >= want * want {
                return;
            }
            let d = d2.isqrt();
            if d == 0 {
                // Exactly on top of each other: part along a direction picked from the ids.
                let a = (mix((me as u64) << 32 | id as u64) & 0xFFFF) as Angle;
                let v = V2::new(0, 0).step(a, (want / 2) as i64);
                (px, py) = (px + v.x as i64, py + v.y as i64);
            } else {
                let push = (want - d) / 2;
                (px, py) = (px + dx * push / d, py + dy * push / d);
            }
        });
        if px == 0 && py == 0 {
            return pos;
        }
        // Never more than a step a tick, and never into rock.
        let cap = self.tune.pct(tn::MON_SPEED, MON_SPEED as i64 * 2).max(1);
        let len = (px * px + py * py).isqrt().max(1);
        let (px, py) = if len > cap { (px * cap / len, py * cap / len) } else { (px, py) };
        let to = V2::new(pos.x + px as Fx, pos.y + py as Fx);
        if terrain::blocked(self.terrain.at(to)) { pos } else { to }
    }

    /// Fire one attack of a monster's phase. Aimed attacks point at the target; spinning ones
    /// turn a little further every time they fire, which is what draws spirals and sweeps.
    /// What this tick's phase openings asked for: adds called in round their master, hazards
    /// put on the ground.
    fn encounter_openings(&mut self) {
        let (seed, tick) = (self.cfg.seed, self.tick);
        for k in 0..self.calls.len() {
            let (boss, a) = self.calls[k];
            let b = self.monsters[boss as usize];
            let out = self.monsters.iter().filter(|m| m.master == boss && m.respawn_at == 0).count();
            for n in 0..a.count as u32 {
                if out + n as usize >= MAX_ADDS {
                    break;
                }
                // Evenly round it, each as far out as the ground is open.
                let (turn, mut at) = ((n * 65536 / a.count as u32) as Angle, b.pos);
                for _ in 0..a.radius_x10 as i32 * 4 / 10 {
                    let next = at.step(turn, (ONE / 4) as i64);
                    if terrain::blocked(self.terrain.at(next)) {
                        break;
                    }
                    at = next;
                }
                let mut m = Monster::new(NONE, b.pocket, a.kind, b.tier, at, &self.content);
                (m.master, m.target, m.hp_pct, m.danger) = (boss, b.target, b.hp_pct, b.danger);
                m.hp = m.max_hp(&self.content);
                // A fallen add's place is free for the next one.
                match self.monsters.iter().position(|o| o.master != NONE && o.respawn_at == u32::MAX && tick >= o.shield_until.saturating_add(TICK_HZ)) {
                    Some(free) => {
                        self.wake(free as u32);
                        self.monsters[free] = m;
                    }
                    None => self.monsters.push(m),
                }
            }
        }
        self.calls.clear();
        for k in 0..self.hazards.len() {
            let (foe, h) = self.hazards[k];
            let m = self.monsters[foe as usize];
            let power = self.tune.pct(if m.pocket == 255 { tn::MON_DMG } else { tn::DUNGEON_DMG }, (monster_dmg(m.danger) * h.dmg_pct as i32 / 100) as i64) as i32;
            let centre = if h.on_target { self.chars.get(m.target as usize).map_or(m.pos, |c| c.pos) } else { m.pos };
            for n in 0..h.count as u64 {
                // On the target itself first; the rest (and all of a scattered hazard) anywhere in reach.
                let r = roll(seed ^ (foe as u64) << 24 ^ n << 8, tick, P_SPAWN + 10);
                let at = if h.on_target && n == 0 { centre } else { centre.step((r & 0xFFFF) as Angle, below(mix(r), tenths(h.radius_x10 as i32).max(1) as u32) as i64) };
                self.place_hazard(foe, h.device, at, power);
            }
        }
        self.hazards.clear();
        // A mark whose attack never came (the phase changed, the fight ended) is forgotten.
        let tick = self.tick;
        self.winds.retain(|w| tick.wrapping_sub(w.4) <= 160);
    }

    /// Which way an attack's first bullet goes, fired when the monster's phase clock reads `clock`.
    fn attack_base(&self, idx: u32, a: &Attack, aim: Angle, clock: u32) -> Angle {
        match a.aim {
            Aim::Target(offset) => aim.wrapping_add(deg_x10(offset)),
            Aim::Spin(rate) => ((clock / a.period as u32) as i64 * (rate as i64 * 65536 / 3600)) as u16,
            Aim::Fixed(d) => deg_x10(d),
            Aim::Random(arc) => {
                let r = roll(self.cfg.seed ^ (idx as u64) << 24 ^ a.offset as u64, self.tick, P_AIM + 40);
                aim.wrapping_add(deg_x10(below(r, arc.unsigned_abs().max(1)) as i32 - arc.abs() / 2))
            }
        }
    }

    fn monster_attack(&mut self, m: &Monster, idx: u32, a: &Attack, aim: Angle, rage_pct: i32, locked: Option<Angle>) {
        let base = locked.unwrap_or_else(|| self.attack_base(idx, a, aim, m.clock));
        // Dazed: half the bullets. Weak: a tenth less damage.
        let mask = status::mask(&m.status);
        let count = if status::has(mask, status::DAZED) { a.count.div_ceil(2) } else { a.count };
        let weak = if status::has(mask, status::WEAK) { 90 } else { 100 };
        let volley = Volley {
            origin: m.pos,
            start: self.tick,
            base,
            spread: ring_spread(count, a.spread()),
            count,
            shot: a.shot,
            dmg: self.tune.pct(if m.pocket == 255 { tn::MON_DMG } else { tn::DUNGEON_DMG }, (monster_dmg(m.danger) * a.dmg_pct as i32 / 100 * weak / 100 * rage_pct / 100) as i64) as i32,
            owner: NONE,
            hostile: true,
            live: live_mask(count),
            flags: 0,
            stun: 0,
            life: self.content.shot(a.shot).life,
            far: 0,
            pierced: [NONE; 6],
            inflict: a.inflict,
            inflict_x10: a.inflict_x10, chain: 0, leech: (0, 0),
        };
        self.volleys.push(volley);
        self.new_volleys.push(volley);
        self.spawned.push(m.pos);
    }

    fn hurt_character(&mut self, id: u32, dmg: i32) {
        self.hurt_character_by(id, dmg, NONE);
    }

    /// Damage a character; `by` is the player who fired, or NONE for a monster. Dying costs
    /// no gold (Austin, 2026-12-12): no carried-gold loss, no repair fee.
    fn hurt_character_by(&mut self, id: u32, dmg: i32, by: u32) {
        // The dead die once: a hit on a character that is already down does nothing, so a
        // death's losses, its Graveyard entry and its count can never happen twice.
        if !self.chars.get(id as usize).is_some_and(|c| c.alive()) {
            return;
        }
        let tick = self.tick;
        let dmg = self.pet_guard(id, dmg);
        let c = &mut self.chars[id as usize];
        // Defence, and Armored, Armor Broken, Exposed, Cursed and Invincible.
        // An armour-piercing bullet (`ShotDef::armor_pierce`) ignores the Defence.
        let def = if self.armor_pierce { 0 } else { c.stats[DEF] as i32 + self.content.form(c.form).map_or(0, |f| f.def_add as i32) };
        let mut taken = status::damage_taken(dmg, def, status::mask(&c.status));
        // Warded: the shield goes first, and the effect with it once it is empty.
        if c.status[status::WARDED as usize] > 0 && taken > 0 {
            let soaked = taken.min(c.ward.max(0));
            c.ward -= soaked;
            taken -= soaked;
            if c.ward <= 0 {
                c.status[status::WARDED as usize] = 0;
            }
        }
        c.hp -= taken;
        // In combat (`tune::COMBAT_SECS`) starts and refreshes only on damage really taken.
        if taken > 0 {
            c.last_hit = tick;
        }
        c.hits_taken += 1;
        // Enchantments that answer a hit that hurt (Ironhide, Vengeful), with a rest between.
        if taken > 0 && tick >= c.when_hit_at {
            let mut gave = false;
            for (e, v) in c.equip.iter().filter_map(|&g| item::item(g)).flat_map(|it| it.mods.effects().collect::<Vec<_>>()) {
                if let Effect::WhenHit(st) = e {
                    status::give(&mut c.status, st, status::ticks(10 * v.max(0) as u32));
                    gave = true;
                }
            }
            if gave {
                c.when_hit_at = tick + secs(item::WHEN_HIT_REST_SECS);
            }
        }
        // A worn set's proc on being hit (`set.rs`): its device, where the wearer stands.
        if taken > 0 && by == NONE {
            let procs: Vec<_> = crate::set::bonus(&c.equip).procs.into_iter().filter(|p| p.0.on == crate::set::ON_HIT).collect();
            if !procs.is_empty() {
                c.set_count[2] = (c.set_count[2] + 1) % SET_COUNT_WRAP;
                let (n, at, id, power) = (c.set_count[2], c.pos, c.id, weapon_avg(c.weapon_def(), c.weapon, c.stats[ATT]));
                for (p, src) in procs {
                    if let (true, Some(kind)) = (n % p.every == 0, self.content.device_id(&p.device)) {
                        if self.chars[id as usize].proc_gate(&p, src, tick) {
                            self.deploys.push((id, kind, at, (power as i64 * p.power_pct as i64 / 100).max(1) as i32, src, 0, 0));
                        }
                    }
                }
            }
        }
        let c = &mut self.chars[id as usize];
        // Second Wind: armour that catches its wearer when a hit leaves them low.
        if c.hp > 0 && c.wind_cd == 0 && c.hp * 100 < c.max_hp() * 30 {
            let wind = item::item(c.equip[2]).map_or(0, |i| i.mods.sum(Effect::SecondWind)) + c.set_effect(Effect::SecondWind);
            if wind > 0 {
                c.hp = (c.hp + c.max_hp() * wind / 100).min(c.max_hp());
                c.wind_cd = item::SECOND_WIND_REST;
            }
        }
        if c.hp > 0 {
            return;
        }
        // Death: respawn in town later, losing half the crafting materials carried; never any
        // gold (Austin, 2026-12-12). A player's death is for good at any level (`fall_for_good`).
        self.mark_recall(id);
        if self.permadeath(id) {
            self.fall_for_good(id, by);
        } else if self.chars[id as usize].kind == Kind::Visitor {
            self.fall_soft(id);
        }
        if let Some(e) = self.econ_of(id) {
            e.deaths += 1;
        }
        let c = &mut self.chars[id as usize];
        c.deaths += 1;
        c.dead_until = tick + secs(self.tune.get(tn::RESPAWN) as u32).max(1);
        c.input = Input::default();
        (c.foe, c.foe_until) = (NONE, 0);
        if let Some(k) = self.chars.get_mut(by as usize).filter(|_| by != NONE) {
            k.kills += 1;
            (k.foe, k.foe_until) = (NONE, 0);
        }
        let c = &mut self.chars[id as usize];
        for item in [HERB, ORE, ESSENCE] {
            let l = c.take_stock(item, c.inv[item] / 2);
            self.ledger.burned[item] += l as u64;
        }
        self.stats.deaths += 1;
    }

    /// Put a status effect on a monster, unless it is a boss and immune to that one.
    /// Drain: `amount` of health to `owner` and to allies within the heal radius of the
    /// ability they wear, by the ordinary healing rules (Sick, the healing cap).
    fn leech_heal(&mut self, owner: u32, amount: i32) {
        let Some(c) = self.chars.get(owner as usize).filter(|c| c.alive()) else { return };
        let (pos, radius) = (c.pos, c.ability().heal_radius.max(ONE));
        let chars = &mut self.chars;
        self.char_grid.around(pos, radius, |id| {
            let c = &mut chars[id as usize];
            if c.pos.dist2(pos) <= sq(radius) && !status::has(c.smask(), status::SICK) {
                c.soak(amount);
            }
        });
    }

    /// Bleeding and Poisoned on monsters: once a second each loses its share of the hit that
    /// did it (`status::MONSTER_DOT`). Poison goes past Defence; the kill is the poisoner's.
    fn monsters_dot(&mut self) {
        // Only monsters marked when their damage over time began (dormancy.rs), in index order.
        // The walk looks for the next mark only after each monster, so one marked further on
        // while it runs is still reached this tick (as the old walk over every monster did).
        let (len, mut from) = (self.monsters.len(), 0);
        while let Some(i) = self.dorm.next_dot(from) {
            from = i + 1;
            if i >= len {
                break;
            }
            let m = &self.monsters[i];
            if m.dot == 0 {
                self.dorm.unmark_dot(i);
                continue;
            }
            let mask = status::mask(&m.status);
            let (bleeding, poisoned) = (status::has(mask, status::BLEEDING), status::has(mask, status::POISONED));
            if m.respawn_at != 0 || !(bleeding || poisoned) {
                self.monsters[i].dot = 0;
                self.dorm.unmark_dot(i);
            } else if (self.tick + i as u32) % TICK_HZ == 0 {
                let (dmg, by) = (m.dot, m.dot_by);
                self.armor_pierce = poisoned;
                self.hurt_monster(i as u32, by, dmg, 0, false);
                self.armor_pierce = false;
            }
        }
    }

    /// Where beam `b` of a volley ends: its full length, or the last open ground before a wall.
    pub fn beam_end(&self, v: &Volley, b: u8) -> V2 {
        let sd = self.content.shot(v.shot);
        let far = v.bullet_at(&self.content, b, 1);
        if sd.passes_cover {
            return far;
        }
        let (aim, len) = (v.angle(b), v.origin.dist2(far));
        let mut end = v.origin;
        loop {
            let next = end.step(aim, (ONE / 4) as i64);
            if v.origin.dist2(next) > len || self.terrain.at(next) == terrain::WALL {
                return end;
            }
            end = next;
        }
    }

    /// One beat of a beam: everyone on the other side who stands in the line is hit once.
    fn beam_strike(&mut self, v: &Volley, b: u8) {
        let content = self.content.clone();
        let sd = content.shot(v.shot);
        let (p0, p1) = (v.origin, self.beam_end(v, b));
        let pad = sd.radius() + tiles(2);
        let (min, max) = (V2::new(p0.x.min(p1.x) - pad, p0.y.min(p1.y) - pad), V2::new(p0.x.max(p1.x) + pad, p0.y.max(p1.y) + pad));
        let mut hits = [NONE; 24];
        if v.hostile {
            let chars = &self.chars;
            self.char_grid.query(min, max, |id| {
                let c = &chars[id as usize];
                if c.dead_until == 0 && seg_hit(p0, p1, c.pos, sd.radius() + CHAR_RADIUS) {
                    if let Some(free) = hits.iter_mut().find(|h| **h == NONE) {
                        *free = id;
                    }
                }
            });
            for &h in hits.iter().filter(|&&h| h != NONE) {
                self.armor_pierce = sd.armor_pierce;
                self.hurt_character(h, v.dmg);
                self.armor_pierce = false;
                let c = &mut self.chars[h as usize];
                if v.inflict != u8::MAX && c.smask() & 1 << status::INVINCIBLE == 0 && !content.form(c.form).is_some_and(|f| status::has(f.immune, v.inflict)) {
                    let secs = c.resisted(v.inflict_x10 as u32);
                    status::give_player(&mut c.status, &mut c.guard, v.inflict, secs);
                }
            }
        } else {
            let mons = &self.monsters;
            self.mon_grid.query(min, max, |id| {
                let m = &mons[id as usize];
                if m.respawn_at == 0 && !status::has(status::mask(&m.status), status::BANISHED) && seg_hit(p0, p1, m.pos, sd.radius() + content.monster(m.kind).radius()) {
                    if let Some(free) = hits.iter_mut().find(|h| **h == NONE) {
                        *free = id;
                    }
                }
            });
            for &h in hits.iter().filter(|&&h| h != NONE) {
                self.armor_pierce = sd.armor_pierce;
                let dmg = self.hex_detonate(h, v);
                self.hurt_monster(h, v.owner, dmg, v.stun, v.flags & V_WEAPON != 0);
                self.armor_pierce = false;
                if v.inflict != u8::MAX && self.monsters[h as usize].respawn_at == 0 {
                    self.dot_from = (v.dmg, v.owner);
                    self.inflict_monster(h, v.inflict, v.inflict_x10 as u32);
                }
            }
        }
    }

    /// The next jump of a chaining shot (`ShotDef::chain`): from monster `from` to the nearest
    /// living monster in reach that is not in `struck` and has no wall in between.
    fn chain_on(&mut self, v: &Volley, from: u32, struck: [u32; 6], jumps: u8) {
        let content = self.content.clone();
        let sd = content.shot(v.shot);
        let (pos, range) = (self.monsters[from as usize].pos, tenths(sd.chain.1 as i32));
        let (mons, map) = (&self.monsters, &self.terrain);
        let mut best = (sq(range), NONE);
        self.mon_grid.around(pos, range, |id| {
            let m = &mons[id as usize];
            let d = m.pos.dist2(pos);
            if d < best.0 && !struck.contains(&id) && m.respawn_at == 0 && !status::untouchable(status::mask(&m.status)) && map.line_open(pos, m.pos, 0, false) {
                best = (d, id);
            }
        });
        if best.1 == NONE {
            return;
        }
        let aim = pos.angle_to(self.monsters[best.1 as usize].pos);
        // It leaves from the edge of what it struck, so no client sees it stop where it starts.
        let clear = content.monster(self.monsters[from as usize].kind).radius() + sd.radius() + tenths(3);
        let jump = Volley {
            origin: if best.0 > sq(clear * 2) { pos.step(aim, clear as i64) } else { pos },
            start: self.tick,
            base: aim,
            spread: 0,
            count: 1,
            dmg: (v.dmg as i64 * sd.chain.2 as i64 / 100).max(1) as i32,
            live: 1,
            // An event for every client, the owner's included: nobody predicted it.
            flags: (v.flags & V_WEAPON) | V_EVENT | V_CHAIN | devices::V_DEVICE,
            stun: 0,
            pierced: struck,
            chain: jumps - 1,
            ..*v
        };
        self.volleys.push(jump);
        self.new_volleys.push(jump);
    }

    /// A volley striking monster `idx`: its damage. A Mage's orb detonates the monster's Hex:
    /// every spark of it landing this tick counts the Hex it had when the first one did.
    fn hex_detonate(&mut self, idx: u32, v: &Volley) -> i32 {
        if v.flags & V_HEX == 0 {
            return v.dmg;
        }
        let hex = match self.hex_spent.iter().find(|e| e.0 == idx) {
            Some(e) => e.1,
            None => {
                let tick = self.tick;
                let Some(m) = self.monsters.get(idx as usize).filter(|m| m.respawn_at == 0) else { return v.dmg };
                let h = m.hex(tick);
                if h > 0 {
                    self.hex_spent.push((idx, h));
                }
                h
            }
        };
        crate::class::hex_burst_dmg(v.dmg, hex)
    }

    /// After the tick's bullets: each detonated Hex is spent, and what it leaves is given.
    fn hex_flush(&mut self) {
        for (idx, hex) in std::mem::take(&mut self.hex_spent) {
            let Some(m) = self.monsters.get_mut(idx as usize).filter(|m| m.respawn_at == 0) else { continue };
            m.hex = 0;
            for (st, x10) in crate::class::hex_effects(hex) {
                self.inflict_monster(idx, st, x10);
            }
        }
    }

    fn inflict_monster(&mut self, idx: u32, which: u8, secs_x10: u32) {
        self.wake(idx);
        let content = self.content.clone();
        let (tick, dot) = (self.tick, std::mem::replace(&mut self.dot_from, (0, NONE)));
        let gen = std::mem::replace(&mut self.dot_gen, 0);
        let chain = std::mem::replace(&mut self.dot_chain, 0);
        let m = &mut self.monsters[idx as usize];
        if m.respawn_at != 0 || content.monster(m.kind).immune_to(m.phase as usize, which) {
            return;
        }
        // A chain's poison marks it as that chain's (the device admitted it: `chain_admit`).
        // Other poison on an enemy already poisoned leaves the mark, so it can't restart a
        // chain; on a clean enemy it clears an old one.
        if which == status::POISONED {
            if chain != 0 {
                (m.infect, m.chain) = (gen, chain);
            } else if m.status[status::POISONED as usize] == 0 {
                (m.infect, m.chain) = (0, 0);
            }
        }
        if matches!(which, status::BLEEDING | status::POISONED) {
            let pct = if which == status::POISONED { status::MONSTER_DOT.1 } else { status::MONSTER_DOT.0 };
            if dot.0 > 0 {
                (m.dot, m.dot_by) = (m.dot.max((dot.0 * pct / 100).max(1)), dot.1);
                self.dorm.mark_dot(idx as usize);
            }
        }
        // Whatever holds it still shares one resistance window: Stasis, Time Lock, Petrify and
        // Banish can never be chained to keep an enemy out of the fight.
        if matches!(which, status::STASIS | status::TIME_LOCKED | status::BANISHED | status::PETRIFIED) {
            if tick < m.stasis_free {
                return;
            }
            m.stasis_free = tick + status::ticks(secs_x10) as u32 + secs(STASIS_IMMUNE_SECS);
            if which == status::BANISHED {
                (m.target, m.way_on) = (NONE, false);
            }
        }
        status::give(&mut m.status, which, status::ticks(secs_x10));
    }

    /// Attack echoes whose time has come fire from where their wearer stands now, along the
    /// first volley's aim, with its pattern, reach, spread and piercing (Echo Chamber).
    fn fire_echoes(&mut self) {
        if self.echoes.is_empty() {
            return;
        }
        let tick = self.tick;
        let mut k = 0;
        while k < self.echoes.len() {
            let (due, owner, piece, v) = self.echoes[k];
            if due > tick {
                k += 1;
                continue;
            }
            self.echoes.swap_remove(k);
            let Some(c) = self.chars.get(owner as usize).filter(|c| c.online && c.alive() && c.equip.iter().any(|&g| g != 0 && item::def_id(g) == piece)) else { continue };
            let echo = Volley { origin: c.pos, start: tick, ..v };
            self.spawned.push(c.pos);
            self.volleys.push(echo);
            self.new_volleys.push(echo);
        }
    }

    fn hurt_monster(&mut self, idx: u32, owner: u32, dmg: i32, stun: u16, weapon: bool) {
        self.wake(idx);
        // What is already dead takes no second blow: a kill pays its loot and its record once,
        // however many hits were on their way in the same tick.
        if self.monsters.get(idx as usize).is_none_or(|m| m.respawn_at != 0) {
            return;
        }
        let tick = self.tick;
        let seed = self.cfg.seed;
        let content = self.content.clone();
        let ap = self.armor_pierce;
        let (mut dmg, mut stun) = (dmg, stun);
        // The weapon's on-hit enchantments, and a ring's. Each hit rolls its own chances.
        let mods = if weapon { self.chars.get(owner as usize).map(|c| (c.weapon_mods(), item::item(c.equip[3]).map_or(item::Mods::default(), |i| i.mods))) } else { None };
        if let Some((wm, rm)) = mods {
            let m = &self.monsters[idx as usize];
            let def = content.monster(m.kind);
            let set_fx = self.chars[owner as usize].set_fx;
            let sum = |e: Effect| item::capped(e, wm.sum(e) + rm.sum(e) + crate::set::fx_of(e).map_or(0, |i| set_fx[i] as i32));
            let r = roll(seed ^ ((idx as u64) << 20) ^ owner as u64, tick, P_DMG + 7);
            let mut pct = 100;
            if m.hp * 100 < m.max_hp(&content) * 30 {
                pct += sum(Effect::Execute);
            }
            if def.boss {
                pct += sum(Effect::Slayer);
            }
            // Ring of the Hunt (elites and bosses) and Black Sun (Cursed enemies), 2026-12-15.
            let (elite, cursed) = (set_fx[crate::set::FX_ELITE] as i32, set_fx[crate::set::FX_CURSED] as i32);
            if elite > 0 && crate::set::is_elite(&content, m.kind) {
                pct += elite.min(crate::set::TARGET_DAMAGE_MAX);
            }
            if cursed > 0 && m.status[status::CURSED as usize] > 0 {
                pct += cursed.min(crate::set::TARGET_DAMAGE_MAX);
            }
            if (below(r, 100) as i32) < sum(Effect::Crit) {
                pct *= 2;
            }
            // In i64: a huge hit (an admin's strike) with crit and slayer must not wrap.
            dmg = (dmg as i64 * pct as i64 / 100).min(i32::MAX as i64) as i32;
            if (below(mix(r), 100) as i32) < sum(Effect::Stun) {
                stun = stun.max(TICK_HZ as u16);
            }
            // On-hit status procs (Rending, Crippling, Hexing, and awakened signatures).
            let mut procs: Vec<(u8, i32)> = Vec::new();
            for (e, v) in wm.effects().chain(rm.effects()) {
                if let Effect::Inflict(st) = e {
                    procs.push((st, v));
                }
            }
            let dealt = status::damage_taken(dmg, if ap { 0 } else { monster_def(m.danger) }, status::mask(&m.status)).min(m.hp.max(0));
            for (k, (st, chance)) in procs.into_iter().enumerate() {
                if (below(mix(r ^ (k as u64 + 1) * 0x51), 100) as i32) < chance {
                    self.inflict_monster(idx, st, item::inflict_secs_x10(st));
                }
            }
            let c = &mut self.chars[owner as usize];
            let (steal, leech) = (sum(Effect::LifeSteal), sum(Effect::ManaLeech));
            if steal > 0 && dealt > 0 {
                c.soak((dealt * steal / 100).max(1));
            }
            if leech > 0 {
                c.mp = (c.mp + leech).min(c.max_mp());
            }
        }
        // In Stasis or Invulnerable nothing lands: no damage, no stun, no loot share.
        if status::untouchable(status::mask(&self.monsters[idx as usize].status)) {
            return;
        }
        // A Mage's weapon hit builds Hex on it (`class::HEX_*`).
        if weapon && self.chars.get(owner as usize).is_some_and(|c| crate::class::builds_hex(c.class)) {
            let m = &mut self.monsters[idx as usize];
            m.hex = m.hex(tick).saturating_add(crate::class::HEX_PER_HIT).min(crate::class::HEX_MAX);
            m.hex_at = tick;
        }
        let m = &mut self.monsters[idx as usize];
        let def = content.monster(m.kind);
        let mut taken = status::damage_taken(dmg, if ap { 0 } else { monster_def(m.danger) }, status::mask(&m.status)).max(1);
        // A phase's shield takes it first. Broken in time, the enemy is staggered: stunned
        // (a boss too, in full) and Exposed for as long as the phase says.
        let soaked = taken.min(m.shield.max(0));
        if soaked > 0 {
            m.shield -= soaked;
            taken -= soaked;
            if m.shield == 0 {
                let stagger = def.phases.get(m.phase as usize).and_then(|p| p.shield).map_or(0, |s| status::ticks(s.stagger_x10 as u32));
                m.stun_until = m.stun_until.max(tick + stagger as u32);
                m.status[status::EXPOSED as usize] = m.status[status::EXPOSED as usize].max(stagger);
            }
        }
        // Its stagger meter: enough damage inside the window staggers it, like a broken shield.
        if let Some(s) = def.stagger.filter(|_| tick >= m.stagger_rest) {
            if m.stagger == 0 || tick > m.stagger_from + status::ticks(s.window_x10 as u32) as u32 {
                (m.stagger, m.stagger_from) = (0, tick);
            }
            m.stagger += taken + soaked;
            let full = (monster_hp(m.danger) as i64 * def.hp_pct as i64 * m.hp_pct as i64 / 10_000 * s.hp_pct as i64 / 100).max(1);
            if m.stagger as i64 >= full {
                let ticks = status::ticks(s.secs_x10 as u32);
                m.stun_until = m.stun_until.max(tick + ticks as u32);
                m.status[status::EXPOSED as usize] = m.status[status::EXPOSED as usize].max(ticks);
                (m.stagger, m.stagger_rest) = (0, tick + ticks as u32 + status::ticks(s.rest_x10 as u32) as u32);
            }
        }
        // Who hurt it, for sharing its loot and XP (only what it really lost counts; what a
        // shield took counts as well).
        if (owner as usize) < self.chars.len() {
            let real = taken.min(m.hp.max(0)) + soaked;
            let book = self.dealt.entry(idx).or_default();
            match book.iter_mut().find(|e| e.0 == owner) {
                Some(e) => e.1 += real,
                None => book.push((owner, real)),
            }
        }
        m.hp -= taken;
        if taken > 0 {
            m.hurt_at = self.tick;
        }
        // Bosses shrug most of a stun off.
        if stun > 0 && soaked == 0 {
            m.stun_until = tick + if def.boss { stun as u32 / 5 } else { stun as u32 };
        }
        // Hit from afar it turns on whoever hit it, unless it is a boss guarding a room and
        // the shooter is outside it (see the boss room rule in `step`).
        let guards_room = def.boss && m.camp != NONE;
        let half = crate::config::room_half(m.pocket);
        if m.target == NONE && (!guards_room || terrain::in_room(m.home, half, self.chars[owner as usize].pos)) {
            m.target = owner;
        }
        if m.hp > 0 {
            return;
        }
        let had = status::mask(&m.status);
        m.hex = 0;
        let (infected, chain) = (m.infect, m.chain);
        (m.infect, m.chain) = (0, 0);
        // In the realm monsters come back. In a dungeon they stay dead until it is opened anew.
        m.respawn_at = if m.pocket != 255 || m.camp == NONE { u32::MAX } else { tick + secs(self.tune.get(tn::MON_RESPAWN) as u32) * if def.boss { 6 } else { 1 } };
        m.target = NONE;
        m.stun_until = 0;
        (m.shield, m.shield_until) = (0, tick);
        // An enemy that changed form (`Phase::becomes`) is credited as the row it began the
        // fight as: its dungeon's loot table, kill counts, blueprints, missions and feats name
        // that one enemy whatever form it falls in (the First Beast, 2026-12-14).
        let kind = if m.forms > 0 { m.first_kind } else { m.kind };
        let (tier, at, pocket, camp) = (m.tier, m.pos, m.pocket, m.camp);
        // A boss of the Abyss (the legendary dungeon): which stage's, and whether it is the
        // last, the one on the throne.
        let inst = (pocket != 255).then(|| self.instances[pocket as usize]);
        let last = inst.is_some_and(|i| idx + 1 == i.first + i.count);
        let stage = inst.filter(|i| def.boss && content.dungeon(i.dungeon).legendary).map(|i| if last { self.legendary_chain(i.dungeon).last().copied().unwrap_or(i.dungeon) } else { self.legendary_chain(i.dungeon).into_iter().find(|&d| content.dungeon(d).boss == kind).unwrap_or(i.dungeon) });
        let final_boss = stage.is_some() && last;
        // Out in the realm, a boss with a home (a lair's) is one of the realm's elites.
        if def.boss && pocket == 255 && camp != NONE {
            self.elite_slain(at, tier);
        }
        let danger = self.monsters[idx as usize].danger.max(tier);
        self.pets_on_kill(owner, idx, tier, danger, def.boss_loot);
        // Enchantments that answer a kill (Bloodlust, Fleetfoot, Reaping), whatever worn
        // item they are on. The heal is capped across items like any percentage.
        if let Some(c) = self.chars.get_mut(owner as usize).filter(|c| c.alive()) {
            let mut heal = 0;
            for (e, v) in c.equip.iter().filter_map(|&g| item::item(g)).flat_map(|it| it.mods.effects().collect::<Vec<_>>()) {
                match e {
                    Effect::OnKill(st) => status::give(&mut c.status, st, status::ticks(10 * v.max(0) as u32)),
                    Effect::KillHeal => heal += v,
                    _ => {}
                }
            }
            if heal > 0 {
                c.hp = (c.hp + c.max_hp() * item::capped(Effect::KillHeal, heal) / 100).min(c.max_hp());
            }
        }
        // A worn set's proc on a kill (`set.rs`): its device, where the monster fell.
        if let Some(c) = self.chars.get(owner as usize).copied() {
            // A device's kill never fires a proc (so devices cannot chain), except contagion
            // (`Proc::spreads`, `devices::Chain`). An enemy a chain infected spreads that
            // chain once more when it dies, whoever's blow or poison finished it, until the
            // chain is `spreads` deep; it never starts a new chain, so nothing a chain does
            // renews its limits. A new chain starts only from a kill that is not a device's,
            // of an enemy no living chain of this character's holds.
            let ours = (chain != 0).then(|| self.chains.get(&chain)).flatten().filter(|ch| ch.owner == owner).map(|ch| ch.piece);
            let by_device = self.by_device;
            let spread_ok = |p: &crate::set::Proc, piece: item::DefId| match (chain, ours) {
                (0, _) => !by_device,
                (_, Some(of)) => of == piece && infected < p.spreads,
                // Another character's chain, or one that has ended: a kill that is not a
                // device's starts this character's own.
                (_, None) => !by_device,
            };
            let procs: Vec<_> = crate::set::bonus(&c.equip).procs.into_iter().filter(|(p, piece)| (if p.spreads > 0 { spread_ok(p, *piece) } else { !by_device }) && p.on == crate::set::ON_KILL && (p.status == NO_STATUS || had & (1 << p.status) != 0)).collect();
            let n = (c.set_count[1] + 1) % SET_COUNT_WRAP;
            if !procs.is_empty() {
                self.chars[owner as usize].set_count[1] = n;
            }
            for (p, piece) in procs {
                if let (true, Some(kind)) = (n % p.every == 0, content.device_id(&p.device)) {
                    if !self.chars[owner as usize].proc_gate(&p, piece, tick) {
                        continue;
                    }
                    let power = (weapon_avg(c.weapon_def(), c.weapon, c.stats[ATT]) as i64 * p.power_pct as i64 / 100).max(1) as i32;
                    if p.spreads == 0 {
                        self.deploys.push((owner, kind, at, power, piece, 0, 0));
                        continue;
                    }
                    // Contagion: the chain's next generation (its power kept from the kill that
                    // started it, less `chain_keep_pct` a generation), or a new chain.
                    let (id, gen) = match ours.filter(|_| chain != 0) {
                        Some(_) => (chain, infected + 1),
                        None => (self.chain_start(owner, piece, &p, power), 1),
                    };
                    if let Some(ch) = self.chains.get_mut(&id) {
                        ch.last = tick;
                        ch.devices += 1;
                        let power = (ch.base as i64 * (ch.keep_pct as i64).pow(gen as u32 - 1) / 100i64.pow(gen as u32 - 1)).max(1) as i32;
                        self.deploys.push((owner, kind, at, power, piece, gen, id));
                    }
                }
            }
        }
        self.chars[owner as usize].kills += 1;

        // Sharing (Austin, 2026-12-12). Loot: the killer, and everyone still near who dealt at
        // least `LOOT_SHARE_PCT` of its health, each roll the whole table for themselves into
        // their own bag. XP: the killer gets it all; everyone else who hurt it, or stands
        // within `XP_NEAR_RANGE`, gets `XP_SHARE_PCT` of it.
        let max_hp = self.monsters[idx as usize].max_hp(&content).max(1);
        let book = self.dealt.remove(&idx).unwrap_or_default();
        let near = |c: &Character| c.online && c.alive() && c.pos.dist2(at) <= sq(SHARE_RANGE);
        let mut looters = vec![owner];
        for &(id, d) in &book {
            if id != owner && !looters.contains(&id) && d as i64 * 100 >= max_hp as i64 * self.tune.get(tn::LOOT_SHARE) as i64 && near(&self.chars[id as usize]) {
                looters.push(id);
            }
        }
        // Support earns it as damage does: whoever kept the fight going, or set right one of
        // this boss's objectives, and is still near.
        let (tick, chars) = (self.tick, &self.chars);
        let mut supporters: Vec<u32> = self.helped.iter().filter(|h| h.0 == idx).map(|h| h.1).collect();
        self.char_grid.around(at, SHARE_RANGE, |id| {
            let c = &chars[id as usize];
            if c.support >= SUPPORT_LOOT && tick.wrapping_sub(c.support_at) <= secs(SUPPORT_SECS) {
                supporters.push(id);
            }
        });
        for id in supporters {
            if !looters.contains(&id) && near(&self.chars[id as usize]) {
                looters.push(id);
            }
        }
        self.helped.retain(|h| h.0 != idx);
        let mut helpers: Vec<u32> = book.iter().map(|e| e.0).filter(|&id| id != owner && near(&self.chars[id as usize])).collect();
        let chars = &self.chars;
        self.char_grid.around(at, XP_NEAR_RANGE, |id| {
            let c = &chars[id as usize];
            if id != owner && c.online && c.alive() && c.pos.dist2(at) <= sq(XP_NEAR_RANGE) && !helpers.contains(&id) {
                helpers.push(id);
            }
        });
        // Missions and the battle pass count it for everyone who shared it.
        let elite = def.boss && pocket == 255 && camp != NONE;
        let sharers: Vec<u32> = std::iter::once(owner).chain(helpers.iter().copied()).collect();
        self.journey_kill(&sharers, kind, elite);
        // The permanent record: a boss counts for every player who shared it, and gives
        // their class mastery by how dangerous it was.
        if def.boss {
            let danger = if pocket != 255 { self.content.dungeon(self.instances[pocket as usize].dungeon).danger as u32 } else { tier as u32 };
            for &s in &sharers {
                let c = &self.chars[s as usize];
                if c.kind == Kind::Visitor && !c.tester {
                    let class = c.class;
                    self.legacy_mut(s).slew(kind, class, danger.max(1) * crate::legacy::MASTERY_PER_DANGER);
                    self.sync_mastery(s);
                }
            }
        }
        let event = if self.is_event_boss(idx) { 1 + (self.event.season != crate::journey::SEASON_NONE) as u8 } else { 0 };
        if event > 0 {
            self.event_slain(&sharers);
        }
        let xp = (self.tune.pct(tn::XP, (xp_per_kill(tier) * def.reward_pct / 100) as i64) * self.tune.boost(tn::B_XP) as i64 / 100).min(u32::MAX as i64) as u32;
        // The character mode's experience multiplier, once, here: quest experience has its own.
        let moded = |w: &World, id: u32, xp: u64| (xp * w.tune.mode_pct(w.chars[id as usize].soft, tn::M_XP) as u64 / 100).min(u32::MAX as u64) as u32;
        let own = moded(self, owner, xp as u64);
        self.give_xp(owner, own);
        if let Some(e) = self.econ_of(owner) {
            e.kills += 1;
        }
        for &id in &helpers {
            let part = moded(self, id, xp as u64 * self.tune.get(tn::XP_SHARE) as u64 / 100);
            self.give_xp(id, part);
        }
        let g = roll(seed ^ ((idx as u64) << 8), tick, P_GEAR);
        let ctx = KillLoot { idx, tier, boss: def.boss_loot, loot: def.loot, kind, pocket, at, final_boss, event, danger: self.monsters[idx as usize].danger.max(tier), clears: def.boss && pocket != 255 && stage.is_none() && last };
        for (k, &id) in looters.iter().enumerate() {
            // The killer's rolls are the ones this kill always made; each helper's its own.
            // (The Abyss's last boss rewards everyone in its room in `legendary_stage_cleared`.)
            if k > 0 && final_boss {
                continue;
            }
            let salt = if k == 0 { 0 } else { mix((id as u64 + 1) << 32 ^ 0x5A4E) };
            self.roll_loot(id, &ctx, salt);
        }

        if !self.tier_seen[tier as usize] {
            self.tier_seen[tier as usize] = true;
            self.chronicle.push(ChronicleEntry { tick, who: owner, what: Milestone::TierKill(tier) });
        }

        // Dungeons. A cleared boss closes its instance soon after. Out in the realm, some
        // monsters rarely leave a portal to their dungeon where they fell: two pockets are
        // always held back from these, so a key can still be used.
        if pocket != 255 {
            // (In the Abyss only the one on the throne: its stage bosses just clear the way.)
            // The dungeon's own boss, the last of its cast: a miniboss on the way (an elite
            // with a boss's row) clears nothing. Real-damage runs found the Stargazer's death
            // closing the Dead Observatory under its party.
            let last = self.instances[pocket as usize].first + self.instances[pocket as usize].count - 1;
            if def.boss && (final_boss || stage.is_none() && idx == last) {
                let inst = &mut self.instances[pocket as usize];
                inst.close_at = inst.close_at.min(tick + secs(self.tune.get(tn::CLEARED_SECS) as u32));
                // A way out opens beside where it fell (Austin): nobody has to walk back to the
                // entrance or wait for the instance to close. A little off the loot.
                let (close_at, dungeon) = (inst.close_at, inst.dungeon);
                self.journey_clear(pocket, dungeon);
                self.legacy_clear(pocket, dungeon);
                let off = at.step(QUARTER * 3, tiles(3) as i64);
                let pos = if terrain::blocked(self.terrain.at(off)) || self.terrain.pocket_at(off) != Some(pocket as usize) { at } else { off };
                let pos = self.portal_spot(pos);
                self.portals.push(Portal { pos, dungeon, pocket, expires: close_at });
            }
            // A stage boss of the Abyss opens the gate out of its arena, for everyone.
            if let Some(inst) = inst.filter(|_| (pocket as usize) < REALMS && def.boss) {
                let j = (idx - inst.first) as usize;
                if let Some(gate) = self.terrain.pockets[pocket as usize].stages.iter().position(|&(_, end)| end == j) {
                    self.terrain.set_gate(pocket as usize, gate, true);
                    self.gates_open[pocket as usize] |= 1 << gate;
                }
            }
            if let Some(d) = stage {
                self.legendary_stage_cleared(pocket as usize, d, owner, at, g, tier);
            }
            return;
        }
        // A realm elite (a lair's boss, `elite_slain`) far enough out may also leave a portal
        // to a higher dungeon that names the elites (`DungeonDef::realm_elites`): a roll of its
        // own, after the dungeon's own enemies' (2026-12-14, Register 3 M4).
        let elite = def.boss && pocket == 255 && camp != NONE;
        // (A world event boss's own dungeon opens in `event_slain`, never by a roll.)
        for (d, dd) in content.dungeons.iter().enumerate().filter(|(_, dd)| !dd.event) {
            if dd.dropped_by.contains(&kind) && below(roll(seed ^ ((idx as u64) << 8), tick, P_GEAR + 1 + d as u32), 1000) < self.tune.pct(tn::PORTALS, dd.drop_per_1000 as i64) as u32 {
                self.open_instance(d as u8, at, dungeon::DROPPED_SECS, 2);
            } else if let Some(per) = dd.realm_elites.filter(|&(ring, _)| elite && tier >= ring).map(|(_, per)| per) {
                if below(roll(seed ^ ((idx as u64) << 8) ^ 0xE117E, tick, P_GEAR + 1 + d as u32), 1000) < self.tune.pct(tn::PORTALS, per as i64) as u32 {
                    self.open_instance(d as u8, at, dungeon::DROPPED_SECS, 2);
                }
            }
        }
    }

    /// Support points for `who` (`config::SUPPORT_LOOT`): they count for `SUPPORT_SECS`
    /// after the last of them was earned.
    pub(crate) fn support(&mut self, who: u32, points: u32) {
        let tick = self.tick;
        if let Some(c) = self.chars.get_mut(who as usize).filter(|_| points > 0) {
            if tick.wrapping_sub(c.support_at) > secs(SUPPORT_SECS) {
                c.support = 0;
            }
            (c.support, c.support_at) = ((c.support + points).min(100_000), tick);
        }
    }

    /// Experience for one character, with their Xp enchantments, levelling them up as far as
    /// it goes. A level nobody had reached before goes in the chronicle.
    fn give_xp(&mut self, id: u32, xp: u32) {
        let tick = self.tick;
        let c = &mut self.chars[id as usize];
        c.xp += xp * (100 + c.worn_sum(Effect::Xp).max(0) as u32) / 100;
        let before = c.level;
        while c.level < MAX_LEVEL && c.xp >= xp_need(c.level) {
            c.xp -= xp_need(c.level);
            c.level += 1;
            c.refresh();
        }
        let gained = (c.level - before) as u64;
        if gained > 0 {
            if let Some(e) = self.econ_of(id) {
                e.levels += gained;
            }
        }
        let c = &self.chars[id as usize];
        for level in before + 1..=c.level {
            if !self.level_seen[level as usize] {
                self.level_seen[level as usize] = true;
                self.chronicle.push(ChronicleEntry { tick, who: id, what: Milestone::Level(level) });
            }
        }
    }

    /// One character's own roll of a kill's loot table: materials, gear, potions and the rare
    /// extras. A visitor finds them in their own bag where the monster fell; a resident puts
    /// gear on if it is better than what it wears. `salt` 0 is the killer's roll.
    fn roll_loot(&mut self, who: u32, k: &KillLoot, salt: u64) {
        let (tick, seed, idx, tier, at, pocket) = (self.tick, self.cfg.seed, k.idx, k.tier, k.at, k.pocket);
        let lucky = self.chars[who as usize].loot_pct();
        let kill_ore = self.econ_cfg.kill_ore_pct;
        let c = &mut self.chars[who as usize];
        // Monsters pay no gold, to anyone. Gold comes from the daily login reward, the rare
        // Gold Pouch, real-money purchases and (later) the battle pass, and moves between
        // players and residents at the Market.
        let (herb, ore, essence) = DROPS[tier as usize - 1];
        let tune = self.tune;
        let mats_pct = tune.get(tn::MATS) as i64 * tune.boost(tn::B_MATS) as i64 / 100;
        let boss_mats_pct = tune.mode_pct(c.soft, tn::M_BOSS_MATS) as i64;
        let (herb, ore, essence) = (tn::pct(herb as i64, mats_pct as i32) as u32, tn::pct(ore as i64, mats_pct as i32) as u32, tn::pct(essence as i64, mats_pct as i32) as u32);
        let r = roll(seed ^ ((idx as u64) << 8) ^ salt, tick, P_LOOT);
        let visitor = c.kind == Kind::Visitor;
        let mut mats = [0u32; 3];
        for (item, pct, rr) in [(HERB, herb, r), (ORE, ore, mix(r)), (ESSENCE, essence, mix(mix(r)))] {
            let hit = match kill_ore.filter(|_| item == ORE) {
                // S62 candidate (`--kill-ore-candidate`, off): Iron Ore drops far less often.
                Some(keep) => below(rr, 10_000) < pct * keep,
                None => below(rr, 100) < pct,
            };
            if hit {
                mats[item] += 1;
            }
        }
        // Bosses leave more, and now and then a big stack (`boss_materials`).
        if k.boss || k.final_boss {
            let extra = boss_materials(tier, k.event, k.final_boss, mix(r ^ 0xB055));
            for m in 0..3 {
                let mut n = (tn::pct(extra[m] as i64, mats_pct as i32) * boss_mats_pct / 100).clamp(0, item::STACK_MAX as i64 * 4) as u32;
                if let Some(keep) = kill_ore.filter(|_| m == ORE) {
                    n = n * keep / 100;
                }
                mats[m] += n;
            }
        }
        if !visitor {
            // A resident's go straight into its stock; a player's land in the loot bag.
            for item in [HERB, ORE, ESSENCE] {
                c.inv[item] += mats[item];
                self.ledger.minted[item] += mats[item] as u64;
            }
            mats = [0; 3];
        }

        // The loot table is `item::drop_for`: what tier, slot and class (leaning on the
        // monster's loot theme: beasts leave hides, renegades guns), and how rare. Bosses
        // always drop one piece and half the time a second, plus a potion; inside a dungeon
        // everything drops half again as often.
        let g = roll(seed ^ ((idx as u64) << 8) ^ salt, tick, P_GEAR);
        // What this kill's rewards go by (`loot::LootConfig::kill_rules`): the ring row of its
        // chances (live: its tier), the danger its gear tier goes by (its effective danger) and
        // how its gear comes out, with its dungeon's and boss's own rules if they set any.
        let cfg = self.loot;
        let rarity = self.econ_cfg.rarity;
        let content = self.content.clone();
        let dungeon = (pocket != 255).then(|| self.instances[pocket as usize].dungeon);
        let rules = cfg.kill_rules(dungeon.map(|d| content.dungeon(d)), k.kind, k.boss, tier, k.danger);
        // This ring's chances (rings 1-20), in basis points: gear from the gear row, the potion
        // from the potion row (the same row unless a `potions_by` says otherwise, S45).
        let (gear_bp, potion_bp) = cfg.kill_bp(&rules);
        let boost = if pocket != 255 { tune.get(tn::DUNGEON_LOOT).max(1) as u32 } else { 100 };
        let luck = tune.boost(tn::B_LOOT) as u32;
        let mut drops: [item::Gear; 6] = [0; 6];
        // Any monster, anywhere: once in a long while, a pouch of gold.
        // (ECON-010 candidate `--dungeon-coins`, off: no pouches from kills; dungeon clears pay
        // coin stacks instead, below.)
        if tune.on(tn::POUCH) && !self.econ_cfg.dungeon_coins && below(mix(g ^ 0x9017), (item::GOLD_POUCH_ODDS as u64 * 100 / tune.get(tn::POUCH) as u64).clamp(1, u32::MAX as u64) as u32) == 0 {
            drops[4] = item::GOLD_POUCH as item::Gear;
        }
        // Elixirs: the strong monsters only, now and then; bosses ten times as often.
        let elixir_odds = item::ELIXIR_ODDS / if k.boss { 10 } else { 1 } * 100 / boost;
        if tune.on(tn::ELIXIRS) && tier >= item::ELIXIR_TIER && below(mix(g ^ 0xE11C), (elixir_odds as u64 * 100 / tune.get(tn::ELIXIRS) as u64).clamp(1, u32::MAX as u64) as u32) == 0 {
            drops[5] = item::elixir(below(mix(g ^ 0xE11D), STAT_COUNT as u32) as usize);
        }
        // The rarest thing in the game: the hardest bosses, one kill in a million.
        if k.boss && tier >= item::BANK_EXPANSION_TIER && below(mix(g ^ 0xBA4C), item::BANK_EXPANSION_ODDS) == 0 {
            drops[3] = item::BANK_EXPANSION as item::Gear;
        }
        if k.final_boss {
            // Everyone who stood in the throne room is rewarded too; this is the killer's.
            let class = c.class;
            let [a, b, c] = item::drop_final_boss_with(Some(class), self.econ_cfg.finale, mix(g));
            (drops[0], drops[1], drops[2]) = (a, b, c);
            if below(mix(g ^ 0x07A0), item::UT_FINAL_ODDS) == 0 {
                drops[4] = self.general_untiered(class, mix(g ^ 0x07A4));
            }
        } else if k.boss {
            // S61 candidate (`--rarity-b`, off by default): a boss's equipment rarity (the boss
            // profile; a dungeon or boss rule that sets its own keeps it) from rarity B's boss
            // table by danger instead of the chained boss profile.
            let boss_tab = self.econ_cfg.boss_rarity.filter(|_| rules.gear.q == crate::loot::Q_BOSS);
            // SB-02 candidate (`--boss-redistribution`, off): a boss of an ordinary dungeon (not
            // a world event's, not the Abyss's) at danger 10-20 draws more Legendary and Divine.
            let redistribute = self.econ_cfg.boss_redistribution && k.event == 0 && dungeon.is_some_and(|d| !content.dungeon(d).legendary);
            let boss_row = |t: &crate::progression::RarityTable| {
                let row = t.row(rules.gear_danger);
                if redistribute { crate::progression::redistributed(row, rules.gear_danger, true) } else { row }
            };
            let boss_piece = |r: u64| match boss_tab {
                Some(t) => item::drop_for_ppm(rules.gear_danger, true, Some(c.class), k.loot, boss_row(t), rules.gear.e, r),
                None => item::drop_for_q(rules.gear_danger, true, Some(c.class), k.loot, rules.gear, r),
            };
            drops[0] = boss_piece(mix(g));
            if below(mix(g ^ 2), 100) < (50 * lucky / 100).min(100) {
                drops[1] = boss_piece(mix(g ^ 3));
            }
            drops[2] = item::potion_drop(tier, mix(g ^ 4));
            // Now and then an Elixir of Fortune in the potion's place; world event bosses often.
            if below(mix(g ^ 0xF07E), if k.event > 0 { item::FORTUNE_EVENT_ODDS } else { item::FORTUNE_BOSS_ODDS }) == 0 {
                drops[2] = item::FORTUNE_ELIXIR as item::Gear;
            }
            if k.event > 0 {
                // A world event's boss: always two pieces, often an egg, and a holiday
                // season's boss leaves its gear a rarity better.
                if drops[1] == 0 {
                    drops[1] = boss_piece(mix(g ^ 3));
                }
                if k.event == 2 {
                    drops[0] = item::forge_rarity(drops[0], mix(g ^ 7));
                    drops[1] = item::forge_rarity(drops[1], mix(g ^ 8));
                }
                // The rarest gear in the game: an Untiered piece, now and then.
                if below(mix(g ^ 0x07A0), item::UT_EVENT_ODDS / k.event as u32) == 0 {
                    drops[4] = keep_untiered(&self.econ_cfg, &mut self.ut_blank, &self.content, item::drop_untiered(Some(c.class), mix(g ^ 0x07A4)));
                }
                let egg = below(mix(g ^ 9), 100);
                if egg < if k.event == 2 { 60 } else { 35 } {
                    let rarity = if self.egg_cfg.formula == crate::pet::EggFormula::D {
                        // S61 candidate (`--egg-formula-d`, off): Formula D's boss row.
                        crate::pet::d_found_rarity(k.danger.max(tier), true, mix(g ^ 10))
                    } else {
                        match below(mix(g ^ 10), 100) {
                            0..=4 => 3,
                            5..=29 => 2,
                            _ => 1,
                        }
                    };
                    drops[5] = item::egg_item_of(rarity, below(mix(g ^ 11), crate::pet::EGG_FAMILIES as u32) as u8);
                }
            }
        } else {
            // ECON-BASE candidate (`--fewer-drops`, off): `keep` percent of the ordinary pieces,
            // each 100/`keep` times likelier Legendary or Divine (`progression::thin_top`), so
            // those per kill stay. Only where the rarity comes from a table (rarity B, live).
            let keep = match (self.econ_cfg.fewer_drops, rarity.is_some() && rules.gear.q == crate::loot::Q_ORDINARY) {
                (true, true) if dungeon.is_none() => crate::progression::fewer_drops_keep(&crate::progression::FEWER_DROPS_OPEN_PCT, rules.gear_danger),
                (true, true) => crate::progression::fewer_drops_keep(&crate::progression::FEWER_DROPS_DUNGEON_PCT, rules.gear_danger),
                _ => 100,
            };
            if below(g, 1_000_000) < crate::loot::chance_per_10000(gear_bp, boost, lucky, tune.get(tn::GEAR) as u32, luck) * keep {
                // S59 candidate (`--rarity-candidate`, off by default): ordinary equipment's
                // rarity (the ordinary profile; a dungeon or boss rule that sets its own keeps
                // it) from an absolute table by danger instead of the chained profile.
                // SB-02 candidate (`--boss-redistribution`, off): the open world's ordinary kills
                // at danger 10-20 draw Legendary and Divine `BC_OPEN_PCT` percent as often.
                let open = self.econ_cfg.boss_redistribution && dungeon.is_none();
                drops[0] = match rarity.filter(|_| rules.gear.q == crate::loot::Q_ORDINARY) {
                    Some(t) => {
                        let row = t.row(rules.gear_danger);
                        let row = if open { crate::progression::redistributed(row, rules.gear_danger, false) } else { row };
                        let row = crate::progression::thin_top(row, keep);
                        item::drop_for_ppm(rules.gear_danger, false, Some(c.class), k.loot, row, rules.gear.e, mix(g))
                    }
                    None => item::drop_for_q(rules.gear_danger, false, Some(c.class), k.loot, rules.gear, mix(g)),
                };
            }
            if below(mix(g ^ 5), 10_000) < crate::loot::chance_per_10000(potion_bp, boost, lucky, tune.get(tn::POTIONS) as u32, luck) {
                drops[2] = item::potion_drop(tier, mix(g ^ 6));
            }
        }
        // The dungeon's own table: every row its own roll, on top of all the above. A row gives
        // its item, or one drawn from its pool, finished as the row says (plain by default).
        let mut own: Vec<item::Gear> = Vec::new();
        if let Some(d) = dungeon {
            for (n, l) in content.dungeon(d).loot.iter().enumerate().filter(|(_, l)| l.from == k.kind) {
                // REV-019 candidate (`--ut-rare`, off): an Untiered row rolls on a finer scale.
                let scale = if l.pool.is_none() { self.econ_cfg.table_scale(l.def) } else { 1000 };
                // SB-01 candidate (`--ut-homes`, off): Untiered home rows at Austin's categories.
                let per = match l.homes_per_1000 {
                    Some(h) if self.econ_cfg.ut_homes => h,
                    _ => l.per_1000,
                };
                if below(mix(g ^ 0x7AB1E ^ (n as u64 + 1) << 20), scale as u32) < crate::loot::table_per_1000(per, lucky, luck) {
                    own.push(dungeon_row_item(&content, cfg, d, l, mix(g ^ 0x7AB2E ^ (n as u64 + 1) << 20)));
                }
            }
        }
        // PC-02/PC-04 candidate (`--older-dungeon-loot`, off): the dungeon's `older_loot` rows,
        // rolled like its table on rolls of their own. In the Abyss the rows are those of the
        // stage whose boss this is, and a stage boss before the throne also gives each looter
        // one piece for their class with no Legendary or Divine (`ABYSS_STAGE_PIECE`). The
        // throne's own reward (`final_boss`, `legendary_stage_cleared`) is not touched.
        if let Some(d) = dungeon.filter(|_| self.econ_cfg.older_dungeon_loot && !k.final_boss) {
            let chain = if content.dungeon(d).legendary { self.legendary_chain(d) } else { vec![d] };
            let stage = chain.iter().position(|&s| content.dungeon(s).boss == k.kind);
            let from = stage.map_or(d, |s| chain[s]);
            for (n, l) in content.dungeon(from).older_loot.iter().enumerate().filter(|(_, l)| l.from == k.kind) {
                let scale = if l.pool.is_none() { self.econ_cfg.table_scale(l.def) } else { 1000 };
                if below(mix(g ^ 0x01DE_7AB1E ^ (n as u64 + 1) << 20), scale as u32) < crate::loot::table_per_1000(l.per_1000, lucky, luck) {
                    own.push(dungeon_row_item(&content, cfg, from, l, mix(g ^ 0x01DE_7AB2E ^ (n as u64 + 1) << 20)));
                }
            }
            if let Some(s) = stage.filter(|&s| content.dungeon(d).legendary && k.boss && !k.final_boss && s + 1 < chain.len()) {
                let class = self.chars[who as usize].class;
                own.push(item::drop_stage_piece(Some(class), crate::progression::ABYSS_STAGE_PIECE[s.min(crate::progression::ABYSS_STAGE_PIECE.len() - 1)], mix(g ^ 0x57A6_E01D)));
            }
        }
        // ECON-010 candidate (`--dungeon-coins`, off): the boss that clears an ordinary dungeon
        // gives each player who loots it a personal roll for a coin stack by the dungeon's
        // danger (P121 §16), on no luck bonus. Its gold is minted when it lands in the bag.
        if let Some(d) = dungeon.filter(|_| self.econ_cfg.dungeon_coins && k.clears && self.chars[who as usize].kind == Kind::Visitor) {
            let danger = content.dungeon(d).danger;
            let won = crate::progression::dungeon_coins_roll(danger, mix(g ^ 0xC014_57AC));
            if let Some(e) = self.econ_of(who) {
                let (pct, lo, hi) = crate::progression::dungeon_coin_row(danger);
                e.coin_rolls += 1;
                e.coin_expected += pct as i64 * (lo + hi) / 200;
                let row = &mut e.coin_by_danger[(danger as usize).min(20)];
                row[0] += 1;
                row[3] += pct as i64 * (lo + hi) / 200;
                if let Some(n) = won {
                    e.coin_stacks += 1;
                    e.coin_gold += n;
                    let row = &mut e.coin_by_danger[(danger as usize).min(20)];
                    row[1] += 1;
                    row[2] += n;
                }
            }
            if let Some(n) = won {
                own.push(item::coins(n));
            }
        }
        // REV-010 candidate (`--divine-catalyst`, off): a Divine Catalyst at ten times rarity
        // B's Divine gear chance for this danger (`progression::catalyst_chance`).
        if self.econ_cfg.catalyst_x > 0 {
            let boss = k.boss || k.final_boss;
            let per = crate::loot::chance_per_10000(gear_bp, boost, lucky, tune.get(tn::GEAR) as u32, luck);
            let p = crate::progression::catalyst_chance(rules.gear_danger, boss, per, self.econ_cfg.catalyst_x_at(rules.gear_danger));
            let r = mix(g ^ 0xCA7A_1157);
            if ((r >> 16) % 10_000_000_000) < p {
                own.push(item::resource(item::RES_CATALYST, 1));
            }
        }
        // The content's pools: region, dungeon, boss, event and exceptional rolls.
        if !content.pool_rolls.is_empty() {
            let place = crate::loot::KillPlace { kind: k.kind, boss: k.boss || k.final_boss, region: dungeon.is_none().then(|| self.terrain.zone(at)), dungeon, event: k.event };
            crate::loot::pool_drops(cfg, &content.pools, &content.pool_rolls, &place, lucky, luck, g, &mut own);
        }
        if let Some(log) = self.loot_log.as_mut() {
            let main = if k.final_boss {
                LOOT_SRC_FINAL
            } else if k.event > 0 {
                LOOT_SRC_EVENT
            } else if k.boss && pocket == 255 {
                LOOT_SRC_ELITE
            } else if k.boss {
                LOOT_SRC_DUNGEON_BOSS
            } else {
                LOOT_SRC_ORDINARY
            };
            let resident = self.chars[who as usize].kind != Kind::Visitor;
            for (n, &id) in drops.iter().enumerate().filter(|&(_, &id)| id != 0) {
                let src = if n == 4 && k.event > 0 || n == 4 && k.final_boss { LOOT_SRC_UT_POOL } else { main };
                log.push((src, k.danger.max(tier), lucky, resident, id));
            }
            for &id in &own {
                log.push((LOOT_SRC_TABLE, k.danger.max(tier), lucky, resident, id));
            }
        }
        for m in (0..3).filter(|&m| mats[m] > 0) {
            self.drop_material(who, at, m as u8, mats[m]);
        }
        // The character mode's multiplier for each thing's reward category, once, here. A
        // percentage below 100 is the chance it is kept; above 100, the chance of one more.
        let soft = self.chars[who as usize].soft;
        let event = k.event > 0;
        let mut scaled: Vec<item::Gear> = Vec::new();
        for (n, id) in drops.into_iter().chain(own).enumerate().filter(|&(_, id)| id != 0) {
            let pct = match loot_category(id, event) {
                Some(cat) => tune.mode_pct(soft, cat),
                None => 100,
            };
            let copies = crate::loot::mode_copies(pct, mix(g ^ 0x50F7C0DE ^ (n as u64) << 8));
            scaled.extend(std::iter::repeat(id).take(copies as usize));
        }
        for id in scaled {
            self.watch_loot(who, id);
            // An egg from a loot roll (a world event boss's, or a table row): S46 telemetry.
            let egg = pet_econ::egg_item_rarity(id);
            let c = &mut self.chars[who as usize];
            if c.kind == Kind::Visitor {
                if let Some(r) = egg {
                    self.egg_made(who, r, pet_econ::Src::Loot, 1);
                }
                // A dungeon clear's coin stack (ECON-010): new gold, in the ledger as it lands.
                if let Some(n) = item::coins_of(id) {
                    self.mint_gold(econ::F_DUNGEON_COINS, n);
                }
                self.drop_item(who, at, id);
            } else if let Some(found) = item::item(id) {
                let slot = found.slot as usize;
                if found.slot == item::POTION {
                    // A resident drinks from the same stacks, and does not sort loot.
                    if found.kind == 0 {
                        c.inv[POTION] += 1;
                        self.ledger.minted[POTION] += 1;
                    } else if found.kind == 1 {
                        c.mana_pots += 1;
                    }
                } else if found.fits(c.class, found.slot) && item::item(c.equip[slot]).map_or(true, |worn| found.tier > worn.tier || found.tier == worn.tier && found.mods.rarity > worn.mods.rarity) {
                    // What it wore goes in the pack, to be sold at the Market.
                    let old = c.equip[slot];
                    c.equip[slot] = id;
                    c.recompute();
                    if let Some(free) = c.pack.iter().position(|&x| x == 0).filter(|_| old != 0) {
                        c.pack[free] = old;
                    }
                } else if let Some(free) = c.pack.iter().position(|&x| x == 0).filter(|_| pocket == 255) {
                    // Realm loot it cannot use is kept to sell at the Market. (Dungeon loot
                    // is left for players to bring to market.)
                    c.pack[free] = id;
                    if let Some(r) = egg {
                        self.egg_made(who, r, pet_econ::Src::Loot, 1);
                    }
                } else if let Some(r) = egg {
                    self.egg_no_room(who, r);
                }
            }
        }
    }

    /// Open a dungeon: wake a free pocket's monsters as this dungeon's, and stand a portal at
    /// `at`. Fails when no more than `reserve` pockets are free.
    pub fn open_instance(&mut self, kind: u8, at: V2, life_secs: u32, reserve: usize) -> bool {
        // The legendary dungeon has no way in but the realm closing.
        if self.content.dungeon(kind).legendary {
            return false;
        }
        match self.open_pocket(kind, reserve, None) {
            Some(i) if i != terrain::ABYSS => {
                let at = self.portal_spot(at);
                self.portals.push(Portal { pos: at, dungeon: kind, pocket: i as u8, expires: self.tick + secs(life_secs) });
                true
            }
            _ => false,
        }
    }

    /// Where a portal opening at `at` stands: there, or the nearest spot within two tiles with
    /// no wall or water in the tiles round it, so its art does not stand in a wall (Austin).
    fn portal_spot(&self, at: V2) -> V2 {
        let clear = |p: V2| (-1..=1).all(|dy| (-1..=1).all(|dx| !terrain::blocked(self.terrain.at(V2::new(p.x + tiles(dx), p.y + tiles(dy))))));
        if clear(at) {
            return at;
        }
        let mut best: Option<(Fx, V2)> = None;
        for dy in -4..=4 {
            for dx in -4..=4 {
                let p = V2::new(at.x + dx * ONE / 2, at.y + dy * ONE / 2);
                let d = dx * dx + dy * dy;
                if d <= 16 && self.terrain.pocket_at(p) == self.terrain.pocket_at(at) && clear(p) && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, p));
                }
            }
        }
        best.map_or(at, |(_, p)| p)
    }

    /// The legendary dungeon's stages, from `first` on.
    fn legendary_chain(&self, first: u8) -> Vec<u8> {
        let mut chain = vec![first];
        while let Some(n) = self.content.dungeon(*chain.last().unwrap()).next {
            if chain.contains(&n) || chain.len() > 8 {
                break;
            }
            chain.push(n);
        }
        chain
    }

    /// The overlay open instance `slot` is laid with now: an admin's or a live layout, else the
    /// content pack's, else none.
    pub fn layout_in(&self, slot: usize) -> lw_shared::layout::Overlay {
        let kind = self.instances.get(slot).map_or(0, |i| i.dungeon);
        let id = self.content.dungeon(kind).id.clone();
        self.slot_layout.get(slot).cloned().flatten().or_else(|| self.content.layout(kind).cloned()).unwrap_or(lw_shared::layout::Overlay { dungeon: id, edits: Vec::new() })
    }

    /// The live editor (EDIT-004): lay `overlay` on open instance `slot` now, for everyone
    /// inside. Refused, and nothing changes, when the slot is not an open ordinary dungeon or
    /// the map would stop working (`layout::check`). Anyone a new wall covers steps to the
    /// nearest open tile; minions take their new homes (they walk there when they next go
    /// home).
    pub fn relay_layout(&mut self, slot: usize, overlay: lw_shared::layout::Overlay) -> Result<(), String> {
        let inst = *self.instances.get(slot).filter(|i| i.open && slot != self.terrain.hideout_slot()).ok_or("you are not in a dungeon")?;
        // The Abyss's layout goes by its first stage's dungeon (EDIT-008), as it opens.
        let d = self.content.dungeon(inst.dungeon);
        if overlay.dungeon != d.id {
            return Err("this dungeon takes no layout".into());
        }
        if overlay.edits.len() > lw_shared::layout::MAX_EDITS {
            return Err(format!("a layout holds at most {} edits", lw_shared::layout::MAX_EDITS));
        }
        let style = d.style;
        self.terrain.relay(slot, inst.seed as u64, style, &overlay)?;
        // The Abyss's gates its stage bosses have opened stay open (the map was laid afresh);
        // a sealed hall's gate stays shut.
        for gate in 0..self.terrain.pockets[slot].gates.len() {
            if slot < REALMS && self.gates_open[slot] >> gate & 1 != 0 {
                self.terrain.set_gate(slot, gate, true);
            }
        }
        if self.hall_shut.get(slot) == Some(&true) {
            self.terrain.set_gate(slot, 0, false);
        }
        let (first, count) = (inst.first as usize, inst.count as usize);
        // Anyone the new walls cover steps out to the nearest open tile (Austin 2026-12-16:
        // walls must go down wherever he draws them, monsters or not).
        let (corner, (w, h)) = (self.terrain.pockets[slot].corner, self.terrain.pockets[slot].size);
        // The map as it stands now (open gates open), not `layout_base`'s generated gates.
        let tiles: Vec<u8> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| self.terrain.tile(corner.0 + x, corner.1 + y)).collect();
        let step_out = |p: V2| -> Option<V2> {
            let (x, y) = ((p.x >> FX_SHIFT) - corner.0, (p.y >> FX_SHIFT) - corner.1);
            let at = |x: i32, y: i32| tiles.get((y * w + x) as usize).copied().filter(|_| x >= 0 && y >= 0 && x < w && y < h).unwrap_or(terrain::WALL);
            if !terrain::blocked(at(x, y)) {
                return None;
            }
            let (qx, qy) = lw_shared::layout::nearest_open(&tiles, (w, h), (x, y))?;
            Some(V2::new(((qx + corner.0) << FX_SHIFT) + ONE / 2, ((qy + corner.1) << FX_SHIFT) + ONE / 2))
        };
        for c in self.chars.iter_mut().filter(|c| self.terrain.pocket_at(c.pos) == Some(slot)) {
            if let Some(q) = step_out(c.pos) {
                c.pos = q;
            }
        }
        for m in &mut self.monsters[first..first + count] {
            if let Some(q) = step_out(m.pos) {
                m.pos = q;
            }
        }
        let homes = self.terrain.pockets[slot].homes.clone();
        for (j, m) in self.monsters[first..first + count].iter_mut().enumerate() {
            if j + 1 < count {
                if let Some(&h) = homes.get(j) {
                    m.home = h;
                }
            }
        }
        self.slot_layout[slot] = Some(overlay);
        self.slot_layout_ver[slot] = self.slot_layout_ver[slot].wrapping_add(1);
        Ok(())
    }

    /// An admin's live edit to realm prefab `def` (EDIT-009): it is laid again at every site of
    /// it in every realm at once, and every new island is built with it. Must keep the
    /// prefab's id and size (sites are placed by size). Anyone a new wall covers steps out to
    /// the nearest open tile. Refused, changing nothing, otherwise.
    pub fn set_place(&mut self, def: u8, d: terrain::PoiDef) -> Result<(), String> {
        let old = self.places.get(def as usize).ok_or("no such place")?;
        if old.id != d.id || (old.w, old.h) != (d.w, d.h) || d.cells.len() != d.w as usize * d.h as usize {
            return Err("a place keeps its size".into());
        }
        if old.camps.len() != d.camps.len() {
            return Err("a place keeps its number of camps".into());
        }
        if *old == d {
            return Ok(());
        }
        let moved: Vec<(usize, (u8, u8), (u8, u8))> = old.camps.iter().zip(&d.camps).enumerate().filter(|(_, (a, b))| a != b).map(|(j, (a, b))| (j, *a, *b)).collect();
        self.places[def as usize] = d;
        // Camps moved (EDIT-010): in every open copy the camp and its monsters' homes go along.
        for &(_, (ax, ay), (bx, by)) in &moved {
            let delta = V2::new(tiles(bx as i32 - ax as i32), tiles(by as i32 - ay as i32));
            for s in self.terrain.pois.iter().filter(|s| s.def == def) {
                let at = |x: u8, y: u8| V2::new(tiles(s.corner.0 + x as i32) + ONE / 2, tiles(s.corner.1 + y as i32) + ONE / 2);
                let (from, to) = (at(ax, ay), at(bx, by));
                let Some(k) = self.camps.iter().position(|c| c.realm == s.realm && !c.boss && c.pos == from) else { continue };
                self.camps[k].pos = to;
                for m in self.monsters.iter_mut().filter(|m| m.camp == k as u32 && m.pocket == 255) {
                    m.home = V2::new(m.home.x + delta.x, m.home.y + delta.y);
                }
            }
        }
        let changed = self.terrain.relay_place(def, &self.places[def as usize]);
        // Out of new walls: everyone and everything standing on a tile that just closed.
        let shut: std::collections::HashSet<(i32, i32)> = changed.into_iter().filter(|&(x, y)| terrain::blocked(self.terrain.tile(x, y))).collect();
        if !shut.is_empty() {
            let terrain = &self.terrain;
            let out = |p: V2| -> Option<V2> {
                let (x, y) = (p.x >> FX_SHIFT, p.y >> FX_SHIFT);
                if !shut.contains(&(x, y)) {
                    return None;
                }
                (1..40i32).find_map(|r| {
                    (-r..=r).flat_map(|dy| (-r..=r).map(move |dx| (dx, dy))).filter(|&(dx, dy)| dx.abs().max(dy.abs()) == r).find_map(|(dx, dy)| {
                        let (qx, qy) = (x + dx, y + dy);
                        (!terrain::blocked(terrain.tile(qx, qy)) && terrain.realm_of_tile(qx, qy) == terrain.realm_of_tile(x, y)).then(|| V2::new((qx << FX_SHIFT) + ONE / 2, (qy << FX_SHIFT) + ONE / 2))
                    })
                })
            };
            for c in self.chars.iter_mut() {
                if let Some(q) = out(c.pos) {
                    c.pos = q;
                }
            }
            for m in self.monsters.iter_mut() {
                if let Some(q) = out(m.pos) {
                    m.pos = q;
                }
                if let Some(q) = out(m.home) {
                    m.home = q;
                }
            }
        }
        // A moved camp's monster whose new home is not open ground goes home to the camp itself.
        if !moved.is_empty() {
            let camps = &self.camps;
            for m in self.monsters.iter_mut().filter(|m| m.pocket == 255 && (m.camp as usize) < camps.len()) {
                if terrain::blocked(self.terrain.at(m.home)) && self.terrain.poi_at(m.home, &self.places).is_some() {
                    m.home = camps[m.camp as usize].pos;
                }
            }
        }
        self.places_ver = self.places_ver.wrapping_add(1);
        Ok(())
    }

    /// Wake a free pocket as a fresh instance of dungeon `kind`, with no way in yet. Fails
    /// when no more than `reserve` pockets are free.
    /// The legendary dungeon always goes to the Abyss's great pocket, everything else to the
    /// ordinary ones.
    fn open_pocket(&mut self, kind: u8, reserve: usize, abyss: Option<usize>) -> Option<usize> {
        let legendary = self.content.dungeon(kind).legendary;
        let i = if legendary {
            abyss.filter(|&a| a < REALMS && !self.instances[a].open)?
        } else {
            let free = |(k, i): &(usize, &Instance)| *k >= REALMS && !i.open;
            if self.instances.iter().enumerate().filter(free).count() <= reserve {
                return None;
            }
            self.instances.iter().enumerate().find(free)?.0
        };
        let content = self.content.clone();
        let tick = self.tick;
        let (first, count) = (self.instances[i].first as usize, self.instances[i].count as usize);
        // A map of its own, generated for this opening and no other.
        let layout = (roll(self.cfg.seed ^ 0xD0_0D, tick, i as u32) >> 16) as u32;
        // Then its hand edits, if it has a layout overlay (EDIT-002): the client lays the same.
        // A live layout saved by an admin (EDIT-004) comes before the content pack's, and the
        // clients inside are told it.
        let live = self.layouts.iter().find(|o| o.dungeon == self.content.dungeon(kind).id).cloned();
        self.terrain.carve_with(i, layout as u64, self.content.dungeon(kind).style, live.as_ref().or(self.content.layout(kind)));
        self.slot_layout[i] = live;
        self.slot_layout_ver[i] = self.slot_layout_ver[i].wrapping_add(1);
        let life = if legendary { self.tune.get(tn::ABYSS_SECS) as u32 } else { self.tune.get(tn::DUNGEON_SECS) as u32 };
        self.instances[i] = Instance { open: true, dungeon: kind, close_at: tick + secs(life), first: first as u32, count: count as u32, seed: layout, opened: tick };
        // Stage by stage: the Abyss's stages are the legendary chain's dungeons in turn.
        let chain = self.legendary_chain(kind);
        self.wake_range(first, first + count);
        let pocket = &self.terrain.pockets[i];
        let boss_at = count - 1;
        // An ordinary dungeon with minibosses (`elites`): each stands at a home about halfway
        // from the way in to the boss.
        let mut minis: Vec<usize> = Vec::new();
        if pocket.elites.is_empty() && !content.dungeon(kind).elites.is_empty() {
            let mid = V2::new((pocket.entrance.x + pocket.boss.x) / 2, (pocket.entrance.y + pocket.boss.y) / 2);
            minis = (0..boss_at.min(pocket.homes.len())).filter(|&j| self.before_gate(i, pocket.homes[j])).collect();
            minis.sort_by_key(|&j| (pocket.homes[j].dist2(mid), j));
            minis.truncate(content.dungeon(kind).elites.len().min(3));
        }
        for (j, m) in self.monsters[first..first + count].iter_mut().enumerate() {
            let s = pocket.stages.iter().position(|&(a, b)| j >= a && j <= b).unwrap_or(0);
            let (from, to) = pocket.stages.get(s).copied().unwrap_or((0, 0));
            let d = content.dungeon(chain[s.min(chain.len() - 1)]);
            let elite = pocket.elites.iter().chain(&minis).position(|&e| e == j).filter(|_| !d.elites.is_empty());
            m.kind = if j == boss_at {
                content.dungeon(*chain.last().unwrap()).boss
            } else if j == to {
                d.boss
            } else if let Some(n) = elite {
                d.elites[n % d.elites.len()]
            } else {
                d.minion_at(j - from)
            };
            m.home = if j == boss_at { pocket.boss } else { pocket.homes[j] };
            (m.tier, m.pos, m.target, m.respawn_at, m.phase, m.clock, m.stun_until, m.way_on) = (d.tier, m.home, NONE, 0, 0, 0, 0, false);
            m.danger = d.danger.max(d.tier);
            m.status = [0; status::COUNT];
            (m.fight, m.staged, m.shield, m.master) = (0, 0, 0, NONE);
            (m.stagger, m.stagger_rest, m.forms, m.first_kind) = (0, 0, 0, m.kind);
            m.hp = m.max_hp(&content);
            self.helped.retain(|h| h.0 != (first + j) as u32);
            self.dealt.remove(&((first + j) as u32));
        }
        // Its objectives: spread along the way in, each beside a home before the hall's gate;
        // the boss is sealed, and the gate shut, until every one is set right (DUNG-015).
        let boss = (first + boss_at) as u32;
        for d in self.devices.iter_mut().filter(|d| d.foe == boss) {
            d.live = false;
        }
        let sealed = i >= REALMS && content.dungeon(kind).objective.is_some() && !self.terrain.pockets[i].gates.is_empty();
        self.set_hall(i, sealed);
        if let Some((dev, n)) = content.dungeon(kind).objective {
            let pocket = &self.terrain.pockets[i];
            let mut homes: Vec<V2> = pocket.homes[..boss_at.min(pocket.homes.len())].iter().copied().filter(|&h| self.before_gate(i, h)).collect();
            homes.sort_by_key(|h| (h.dist2(pocket.entrance), h.x, h.y));
            let spots: Vec<V2> = (1..=n as usize).filter_map(|k| homes.get(k * homes.len() / (n as usize + 1))).map(|h| V2::new(h.x + ONE, h.y)).collect();
            for at in spots {
                self.place_objective(boss, dev, at);
            }
            self.wake(boss);
            self.monsters[boss as usize].status[status::INVULNERABLE as usize] = 5;
        }
        Some(i)
    }

    /// Is `p` on the way in to ordinary instance `slot`, short of its hall's gate (DUNG-015)?
    /// Always so in the Abyss and in a slot without a gate.
    pub fn before_gate(&self, slot: usize, p: V2) -> bool {
        slot < REALMS || self.terrain.pockets.get(slot).and_then(|q| q.gates.first()).is_none_or(|g| (p.y >> FX_SHIFT) > g.3)
    }

    /// Shut or open instance `slot`'s hall gate (DUNG-015). Anyone a shutting gate would cover
    /// steps back onto the way in.
    fn set_hall(&mut self, slot: usize, shut: bool) {
        if slot < REALMS || self.terrain.pockets.get(slot).is_none_or(|p| p.gates.is_empty()) {
            return;
        }
        if self.hall_shut.len() <= slot {
            self.hall_shut.resize(self.terrain.pockets.len(), false);
        }
        self.hall_shut[slot] = shut;
        self.terrain.set_gate(slot, 0, !shut);
        if shut {
            let (x0, y, x1, _) = self.terrain.pockets[slot].gates[0];
            let under = |p: V2| (p.y >> FX_SHIFT) == y && (p.x >> FX_SHIFT) >= x0 && (p.x >> FX_SHIFT) <= x1;
            for c in self.chars.iter_mut().filter(|c| under(c.pos)) {
                c.pos.y += ONE;
            }
        }
    }

    /// Once a tick, after the device pass: a hall whose boss is no longer sealed (objectives
    /// set right or timed out, the boss gone, the instance closed) opens its gate.
    fn halls_step(&mut self) {
        for slot in 0..self.hall_shut.len() {
            if self.hall_shut[slot] {
                let inst = self.instances[slot];
                let boss = inst.first + inst.count - 1;
                if !inst.open || !self.sealed.contains(&boss) {
                    self.set_hall(slot, false);
                }
            }
        }
    }

    /// The shut hall gates, a bit per instance slot (bit `k % 8` of byte `k / 8`), for clients.
    pub fn hall_bits(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.hall_shut.len().div_ceil(8)];
        for (k, _) in self.hall_shut.iter().enumerate().filter(|(_, &s)| s) {
            out[k / 8] |= 1 << (k % 8);
        }
        out
    }

    /// A boss of the Abyss died at `at`. A stage boss only clears the way on; the one on
    /// the throne rewards everyone inside, and the realm opens again soon after.
    fn legendary_stage_cleared(&mut self, slot: usize, d: u8, killer: u32, at: V2, g: u64, tier: u8) {
        if self.content.dungeon(d).next.is_some() {
            return;
        }
        let tick = self.tick;
        let here: Vec<u32> = self.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor && c.id != killer && self.terrain.pocket_at(c.pos) == Some(slot)).map(|c| c.id).collect();
        for (k, &id) in here.iter().enumerate() {
            let class = self.chars[id as usize].class;
            for gear in item::drop_final_boss_with(Some(class), self.econ_cfg.finale, mix(g ^ (k as u64 + 1) << 16)) {
                if gear != 0 {
                    self.drop_item(id, at, gear);
                }
            }
            // Their own share of the throne's materials.
            let mats = boss_materials(tier, 0, true, mix(g ^ (k as u64 + 1) << 20 ^ 0xB055));
            let mats_pct = self.tune.get(tn::MATS) as i64 * self.tune.boost(tn::B_MATS) as i64 / 100;
            for m in 0..3 {
                let n = tn::pct(mats[m] as i64, mats_pct as i32).clamp(0, item::STACK_MAX as i64 * 4) as u32;
                if n > 0 {
                    self.drop_material(id, at, m as u8, n);
                }
            }
            // Once in a long while, an Untiered piece.
            let rr = mix(g ^ (k as u64 + 1) << 24 ^ 0x07A0);
            if below(rr, item::UT_FINAL_ODDS) == 0 {
                let ut = self.general_untiered(class, mix(rr));
                if ut != 0 {
                    self.drop_item(id, at, ut);
                }
            }
        }
        if slot < REALMS {
            self.closed_until[slot] = self.closed_until[slot].min(tick + secs(self.tune.get(tn::CLEARED_SECS) as u32));
        }
    }

    /// A general-pool Untiered piece for a looter of `class` (`item::drop_untiered`), or 0 when
    /// `--ut-exclusive` is on and the pick is one of the review's exclusives: a blank where it
    /// stood, so no other item's chance changes (LOOT-011/014 candidate).
    pub fn general_untiered(&mut self, class: u8, r: u64) -> item::Gear {
        keep_untiered(&self.econ_cfg, &mut self.ut_blank, &self.content, item::drop_untiered(Some(class), r))
    }

    /// The first stage of the legendary dungeon: legendary, and no stage leads to it.
    fn legendary_entry(&self) -> Option<u8> {
        let ds = &self.content.dungeons;
        (0..ds.len()).find(|&d| ds[d].legendary && !ds.iter().any(|o| o.next == Some(d as u8))).map(|d| d as u8)
    }

    /// An elite of a realm has fallen at `at`: one from `ELITE_RING` out is a step toward that
    /// realm's collapse. Nothing is announced: everyone sees the count (`realm_status`).
    fn elite_slain(&mut self, at: V2, ring: u8) {
        let Some(k) = self.terrain.realm_of(at) else { return };
        if ring < ELITE_RING || self.closing_at[k] != 0 || self.closed_until[k] != 0 || self.legendary_entry().is_none() {
            return;
        }
        self.elites[k] += 1;
        if self.tune.on(tn::COLLAPSE) && self.elites[k] >= self.tune.get(tn::ELITES) as u32 {
            self.closing_at[k] = self.tick + secs(self.tune.get(tn::WARN_SECS) as u32);
        }
    }

    /// Characters in realm `k` (online, alive or not).
    pub fn realm_population(&self, k: usize) -> usize {
        self.chars.iter().filter(|c| c.online && self.terrain.realm_of(c.pos) == Some(k)).count()
    }

    /// Can realm `k`'s portal be taken: up, and neither collapsing nor shut.
    /// Where `id` would land teleporting to `target`, or why not: see `Command::TeleportTo`.
    pub fn teleport_check(&self, id: u32, target: u32) -> Result<V2, &'static str> {
        let (Some(me), Some(them)) = (self.chars.get(id as usize), self.chars.get(target as usize)) else { return Err("They are not online.") };
        if !them.online || id == target {
            return Err("They are not online.");
        }
        let Some(k) = self.terrain.realm_of(them.pos).filter(|_| self.terrain.pocket_at(them.pos).is_none()) else {
            return Err("They are not out in a realm right now.");
        };
        if !self.realm_open(k) {
            return Err("Their realm is closing.");
        }
        if self.realm_population(k) >= self.tune.get(tn::REALM_CAP) as usize && self.terrain.realm_of(me.pos) != Some(k) {
            return Err("Their realm is full.");
        }
        if self.terrain.pocket_at(me.pos).is_some() && !self.terrain.in_hideout(me.pos) {
            return Err("Leave the dungeon first.");
        }
        if self.tick < me.tp_ready {
            return Err("You can teleport again in a moment.");
        }
        Ok(them.pos)
    }

    /// The waystones of the realm `id` stands in that it has reached (bit i: the realm's i-th).
    pub fn waystones_reached(&self, id: u32) -> u64 {
        let Some(c) = self.chars.get(id as usize) else { return 0 };
        match self.terrain.realm_of(c.pos).filter(|_| self.terrain.pocket_at(c.pos).is_none()) {
            Some(k) if c.waystones[k].0 == self.terrain.realm_seeds[k] => c.waystones[k].1,
            _ => 0,
        }
    }

    /// Where `id` would land teleporting to waystone `i` of the realm it stands in, or why not:
    /// see `Command::Waystone`.
    pub fn waystone_check(&self, id: u32, i: u8) -> Result<V2, &'static str> {
        let Some(me) = self.chars.get(id as usize).filter(|c| c.online) else { return Err("Not here.") };
        let Some(k) = self.terrain.realm_of(me.pos).filter(|_| self.terrain.pocket_at(me.pos).is_none()) else {
            return Err("Waystones work out in a realm.");
        };
        let Some(w) = self.terrain.realm_waystones(k).nth(i as usize) else { return Err("No such waystone.") };
        if !self.realm_open(k) {
            return Err("The realm is closing.");
        }
        if self.waystones_reached(id) & (1u64 << (i as u32 % 64)) == 0 || i as usize >= terrain::MAX_WAYSTONES {
            return Err("Reach that waystone first.");
        }
        if me.dead_until != 0 {
            return Err("Not while dead.");
        }
        if self.tick < me.tp_ready {
            return Err("You can teleport again in a moment.");
        }
        Ok(w.landing())
    }

    fn teleport_spot(&self, id: u32, target: u32) -> Option<V2> {
        self.teleport_check(id, target).ok()
    }

    /// How monster `i` is named on the wire, in 15 bits (the client adds the monster bit).
    /// A realm's monsters are numbered within their realm's block, from 0, since nobody ever
    /// sees two realms at once; everything after the blocks (dungeon pockets, event bosses,
    /// adds) is numbered past the largest block, the same for every viewer. So a world may hold
    /// far more than 32,768 monsters, as long as one realm's block plus the rest fit
    /// (`monster_tags_fit`). For many at once, `monster_tags`.
    pub fn monster_tag(&self, i: usize) -> u16 {
        self.monster_tags().tag(i)
    }

    /// `monster_tag` for a whole pass over the monsters.
    pub fn monster_tags(&self) -> MonsterTags {
        let b = &self.realm_blocks;
        MonsterTags { blocks: std::array::from_fn(|k| (b[k].mons, b[k].mons + b[k].mon_cap)), end: b.iter().map(|b| b.mons + b.mon_cap).max().unwrap_or(0), widest: b.iter().map(|b| b.mon_cap).max().unwrap_or(0) }
    }

    /// Do all the monster tags fit in 15 bits as the world stands (`monster_tag`)?
    pub fn monster_tags_fit(&self) -> bool {
        let end = self.realm_blocks.iter().map(|b| b.mons + b.mon_cap).max().unwrap_or(0) as usize;
        let widest = self.realm_blocks.iter().map(|b| b.mon_cap).max().unwrap_or(0) as usize;
        widest + self.monsters.len().saturating_sub(end) <= 0x8000
    }

    pub fn realm_open(&self, k: usize) -> bool {
        k < REALMS && self.realm_up[k] && self.closing_at[k] == 0 && self.closed_until[k] == 0
    }

    /// Residents online in realm `k`.
    pub fn realm_residents(&self, k: usize) -> usize {
        self.chars.iter().filter(|c| c.online && c.kind == Kind::Resident && self.terrain.realm_of(c.pos) == Some(k)).count()
    }

    /// The realm a resident should head for: the first open one with room under its share of
    /// residents (`RESIDENT_SHARE`), else the open one with the fewest residents. None while
    /// every realm is shut.
    pub fn realm_for_resident(&self) -> Option<usize> {
        let open: Vec<usize> = (0..REALMS).filter(|&k| self.realm_open(k)).collect();
        open.iter().copied().find(|&k| self.realm_residents(k) < RESIDENT_SHARE && self.realm_population(k) < self.tune.get(tn::REALM_CAP) as usize).or_else(|| open.iter().copied().min_by_key(|&k| self.realm_residents(k)))
    }

    /// Which lairs (boss camps) have their boss alive right now: a bit per camp, in `camps`
    /// order (bit `k % 8` of byte `k / 8`); camps without a boss are 0. The minimap shows a
    /// skull only over a living elite.
    pub fn lair_alive(&self) -> Vec<u8> {
        let mut out = vec![0u8; self.camps.len().div_ceil(8)];
        for m in self.monsters.iter().filter(|m| m.respawn_at == 0 && m.pocket == 255 && self.content.monster(m.kind).boss) {
            let k = m.camp as usize;
            if k < self.camps.len() && self.camps[k].boss {
                out[k / 8] |= 1 << (k % 8);
            }
        }
        out
    }

    /// Every realm's state as everyone is shown it, `REALM_STATE` bytes each: flags (1 up,
    /// 2 shut), its population, elites slain, elites that collapse it, seconds until it
    /// collapses (0 when it is not), and the Abyss gates standing open.
    pub fn realm_status(&self) -> [u8; REALMS * REALM_STATE] {
        let mut out = [0; REALMS * REALM_STATE];
        for k in 0..REALMS {
            let closing = if self.closing_at[k] == 0 { 0 } else { (self.closing_at[k].saturating_sub(self.tick) / TICK_HZ + 1).min(255) as u8 };
            let flags = self.realm_up[k] as u8 | ((self.closed_until[k] != 0) as u8) << 1;
            out[k * REALM_STATE..(k + 1) * REALM_STATE].copy_from_slice(&[flags, self.realm_population(k).min(255) as u8, self.elites[k].min(255) as u8, (self.tune.get(tn::ELITES) as u32).min(255) as u8, closing, self.gates_open[k]]);
        }
        out
    }

    /// Once a second: realms open as the ones before them fill and close when left empty;
    /// each collapses when its time has come, and opens again after. A realm is an instance:
    /// when it closes (or collapses) it is gone, and the next time it opens it is a new realm,
    /// from a new seed.
    fn tend_realm(&mut self) {
        let tick = self.tick;
        for k in 0..REALMS {
            self.take_island(k, false);
        }
        // Residents need a realm per `RESIDENT_SHARE` of them; players open the rest by filling.
        let residents = self.chars.iter().filter(|c| c.online && c.kind == Kind::Resident).count();
        for k in 0..REALMS {
            let pop = self.realm_population(k);
            let full = (0..k).all(|j| !self.realm_open(j) || self.realm_population(j) >= self.tune.get(tn::REALM_CAP) as usize);
            if k > 0 && !self.realm_up[k] && self.realm_ready(k) && (0..k).all(|j| self.realm_up[j]) && (full || residents > RESIDENT_SHARE * k) {
                (self.realm_up[k], self.realm_empty_since[k]) = (true, tick);
                self.wake_realm(k);
            }
            if pop > 0 || self.closed_until[k] != 0 {
                self.realm_empty_since[k] = tick;
            } else if k > 0 && self.realm_up[k] && tick >= self.realm_empty_since[k] + secs(self.tune.get(tn::IDLE_SECS) as u32) && (k + 1..REALMS).all(|j| !self.realm_up[j]) {
                self.realm_up[k] = false;
                self.elites[k] = 0;
                self.retire_realm(k);
            }
            if self.closing_at[k] != 0 && tick >= self.closing_at[k] {
                self.close_realm(k);
            }
            if self.closed_until[k] != 0 && (tick >= self.closed_until[k] || !self.instances[terrain::ABYSS + k].open) && self.realm_ready(k) {
                (self.closed_until[k], self.elites[k]) = (0, 0);
                self.wake_realm(k);
            }
        }
    }

    /// The dev client: open realm `k` now (it closes again when left empty, as usual).
    /// False if it is already up or its island is still being built.
    pub fn dev_open_realm(&mut self, k: usize) -> bool {
        if k >= REALMS || self.realm_up[k] || !self.realm_ready(k) {
            return false;
        }
        (self.realm_up[k], self.realm_empty_since[k]) = (true, self.tick);
        self.wake_realm(k);
        true
    }

    /// The dev client: close realm `k` now, as if it had stood empty (anyone in it is sent to
    /// Pocket Dim). The first realm is always up.
    pub fn dev_close_realm(&mut self, k: usize) -> bool {
        if k == 0 || k >= REALMS || !self.realm_up[k] || self.closed_until[k] != 0 {
            return false;
        }
        for id in 0..self.chars.len() {
            if self.chars[id].online && self.terrain.realm_of(self.chars[id].pos) == Some(k) {
                self.chars[id].pos = self.spawn_point(id as u32);
            }
        }
        self.realm_up[k] = false;
        (self.elites[k], self.closing_at[k]) = (0, 0);
        self.retire_realm(k);
        true
    }

    /// The dev client: start realm `k`'s collapse (the warning, then the Abyss).
    pub fn dev_collapse(&mut self, k: usize) -> bool {
        if !self.realm_open(k) || self.legendary_entry().is_none() {
            return false;
        }
        self.closing_at[k] = self.tick + secs(self.tune.get(tn::WARN_SECS) as u32);
        true
    }

    /// Is realm `k`'s next island in place (not still being built on the side)?
    pub fn realm_ready(&self, k: usize) -> bool {
        self.realm_next[k].is_none()
    }

    /// Realm `k` is gone: its monsters vanish, its portals, loot and standing sites with them,
    /// and anyone who went into a dungeon from it comes back to Pocket Dim instead. A new
    /// island is started for the next time it opens (on the side with `regen_async`).
    pub fn retire_realm(&mut self, k: usize) {
        self.event_realm_gone(k);
        let b = self.realm_blocks[k];
        self.wake_range(b.mons as usize, (b.mons + b.mon_cap) as usize);
        for i in b.mons..b.mons + b.mon_cap {
            let m = &mut self.monsters[i as usize];
            (m.respawn_at, m.target) = (u32::MAX, NONE);
            self.dealt.remove(&i);
        }
        let terrain = &self.terrain;
        self.portals.retain(|p| terrain.realm_of(p.pos) != Some(k));
        // Its loot goes as an expired bag does: coins out through the ledger (a permadeath's
        // bag can hold some; before D4 they left the audit short), gear counted destroyed.
        let mut i = 0;
        while i < self.bags.len() {
            if self.bags[i].waiting > 0 || self.terrain.realm_of(self.bags[i].pos) != Some(k) {
                i += 1;
                continue;
            }
            match self.chars.get_mut(self.bags[i].owner as usize) {
                Some(c) => c.inv_rev += 1,
                None => self.public_rev += 1,
            }
            self.burn_gold(econ::B_BAGS, bag_coins(&self.bags[i]));
            self.bag_gear_destroyed(i);
            let (owner, eggs) = (self.bags[i].owner, pet_econ::eggs_in(self.bags[i].items.iter()));
            self.eggs_gone(owner, &eggs, pet_econ::Gone::Destroyed);
            self.empty_bag_gone(i);
        }
        for id in 0..self.chars.len() {
            if self.terrain.realm_of(self.chars[id].return_to) == Some(k) {
                self.chars[id].return_to = self.spawn_point(id as u32);
            }
        }
        // The next one is another realm: a name none of the others has right now.
        let others = self.terrain.realm_seeds;
        let n = unique_name_n(self.cfg.seed, k, self.realm_made[k], |i| (0..REALMS).any(|j| j != k && terrain::realm_name_index(others[j]) == i) || i == terrain::realm_name_index(others[k]));
        let (seed, island) = (terrain::realm_seed_n(self.cfg.seed, k, n), self.cfg.side_tiles);
        self.realm_made[k] = n + 1;
        let (tx, rx) = std::sync::mpsc::channel();
        if self.regen_async {
            let places = self.places.clone();
            std::thread::spawn(move || {
                let _ = tx.send(Terrain::island(seed, island, &places));
            });
        } else {
            let _ = tx.send(Terrain::island(seed, island, &self.places));
        }
        self.realm_next[k] = Some(rx);
        self.take_island(k, !self.regen_async);
    }

    /// If realm `k`'s new island is built, put it in place with its camps, monsters (asleep
    /// until it opens) and standing sites. With `wait`, waits for it.
    fn take_island(&mut self, k: usize, wait: bool) {
        let Some(rx) = &self.realm_next[k] else { return };
        let isl = match if wait { rx.recv().map_err(|_| std::sync::mpsc::TryRecvError::Disconnected) } else { rx.try_recv() } {
            Ok(isl) => isl,
            Err(std::sync::mpsc::TryRecvError::Empty) => return,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                // The builder died: build it here rather than leave the realm shut for good.
                let seed = terrain::realm_seed_n(self.cfg.seed, k, self.realm_made[k] - 1); // the one that was lost
                Terrain::island(seed, self.cfg.side_tiles, &self.places)
            }
        };
        self.realm_next[k] = None;
        self.terrain.install(k, isl);
        // A place an admin changed while the island was built on the side: lay it as it is now
        // (EDIT-009). The realm is not open yet, so nobody stands in it.
        if self.places_ver != 0 {
            for i in 0..self.places.len() {
                self.terrain.relay_place(i as u8, &self.places[i]);
            }
        }
        let (c, m, s) = realm_stock(&self.terrain, k, &self.cfg, &self.content, &self.places, self.tune.get(tn::ROAMERS));
        let content = self.content.clone();
        let old = self.realm_blocks[k];
        self.wake_range(old.mons as usize, (old.mons + old.mon_cap) as usize);
        lay_block(&mut self.camps, &mut self.monsters, &mut self.realm_blocks[k], c, m, &content);
        let b = self.realm_blocks[k];
        for m in &mut self.monsters[b.mons as usize..(b.mons + b.mon_cap) as usize] {
            m.respawn_at = u32::MAX;
        }
        self.sites.retain(|site| site.realm as usize != k);
        self.sites.extend(s.into_iter().map(|site| Site { next: self.tick + site.next, ..site }));
        self.map_rev += 1;
    }

    /// Realm `k` opens: its monsters appear (out of sight of anyone already there).
    fn wake_realm(&mut self, k: usize) {
        let b = self.realm_blocks[k];
        let tick = self.tick;
        self.wake_range(b.mons as usize, (b.mons + b.live) as usize);
        for m in &mut self.monsters[b.mons as usize..(b.mons + b.live) as usize] {
            m.respawn_at = tick + 1;
        }
    }

    /// Is realm `k` up and not collapsed: its standing sites open portals.
    fn realm_live(&self, k: usize) -> bool {
        k < REALMS && self.realm_up[k] && self.closed_until[k] == 0
    }

    /// Collapse realm `k`: everyone in it, players and residents alike, is dragged into its
    /// Abyss, and its portal takes nobody until it is over. Leaving the Abyss (or its
    /// closing) puts you in Pocket Dim.
    pub fn close_realm(&mut self, k: usize) {
        let tick = self.tick;
        self.closing_at[k] = 0;
        self.closed_until[k] = tick + secs(self.tune.get(tn::ABYSS_SECS) as u32);
        let inside: Vec<u32> = self.chars.iter().filter(|c| c.online && c.dead_until == 0 && self.terrain.realm_of(c.pos) == Some(k)).map(|c| c.id).collect();
        let Some(slot) = self.legendary_entry().and_then(|d| self.open_pocket(d, 0, Some(terrain::ABYSS + k))) else {
            for id in inside {
                self.chars[id as usize].pos = self.spawn_point(id);
            }
            self.retire_realm(k);
            return;
        };
        self.gates_open[k] = 0;
        let d = self.instances[slot].dungeon;
        let entrance = self.terrain.pockets[slot].entrance;
        // The way back out, at the entrance (and how clients learn the map).
        self.portals.push(Portal { pos: entrance, dungeon: d, pocket: slot as u8, expires: tick + secs(self.tune.get(tn::ABYSS_SECS) as u32) });
        for (n, &id) in inside.iter().enumerate() {
            // Spread over the entrance hall, clear of the way out.
            let r = mix(self.cfg.seed ^ 0xAB55 ^ ((n as u64) << 8));
            let spot = entrance.step((r & 0xFFFF) as Angle, (tiles(2) + below(r >> 16, tiles(3) as u32) as Fx) as i64);
            let at = if terrain::blocked(self.terrain.at(spot)) { entrance } else { spot };
            let home = self.spawn_point(id);
            let c = &mut self.chars[id as usize];
            (c.return_to, c.pos) = (home, at);
        }
        // The realm itself is gone: the next one is built while the Abyss is fought.
        self.retire_realm(k);
    }

    /// How many characters are inside an instance.
    pub fn players_in(&self, slot: usize) -> usize {
        self.chars.iter().filter(|c| c.online && self.terrain.pocket_at(c.pos) == Some(slot)).count()
    }

    /// Close a dungeon: its monsters sleep, and anyone still inside is put back where they
    /// came in.
    fn close_instance(&mut self, i: usize) {
        let first = self.instances[i].first as usize;
        let count = self.instances[i].count as usize;
        self.wake_range(first, first + count);
        for m in &mut self.monsters[first..first + count] {
            (m.respawn_at, m.target) = (u32::MAX, NONE);
        }
        for k in 0..self.chars.len() {
            if self.chars[k].online && self.terrain.pocket_at(self.chars[k].pos) == Some(i) {
                self.chars[k].pos = self.chars[k].return_to;
            }
        }
        self.portals.retain(|p| p.pocket as usize != i);
        self.instances[i].open = false;
    }

    /// Once a second: portals run out, finished or abandoned instances close, sites reopen.
    fn tend_dungeons(&mut self) {
        let tick = self.tick;
        self.portals.retain(|p| p.expires > tick);
        let mut occupied = vec![false; self.instances.len()];
        for c in self.chars.iter().filter(|c| c.online) {
            if let Some(i) = self.terrain.pocket_at(c.pos) {
                occupied[i] = true;
            }
        }
        for i in 0..self.instances.len() {
            let inst = self.instances[i];
            // A legendary instance's door out stands inside it and does not count: empty, and
            // with no stage portal leading on to it, it is over.
            let reachable = self.portals.iter().any(|p| p.pocket as usize == i && self.terrain.pocket_at(p.pos) != Some(i));
            if inst.open && i != self.terrain.hideout_slot() && (tick >= inst.close_at || !reachable && !occupied[i]) {
                self.close_instance(i);
            }
        }
        // An Overgrown instance with someone inside fighting its boss does not run out on
        // them; an empty one is renewed when its time is up.
        for i in 0..self.instances.len() {
            let inst = self.instances[i];
            if inst.open && occupied[i] && self.content.dungeon(inst.dungeon).overgrown() && self.monsters[(inst.first + inst.count - 1) as usize].hp > 0 {
                self.instances[i].close_at = inst.close_at.max(tick + secs(60));
            }
        }
        for k in 0..self.sites.len() {
            let site = self.sites[k];
            if !self.realm_live(site.realm as usize) {
                continue;
            }
            if site.fixed {
                // Standing for good: reopened the moment it is gone (the same second, so the
                // portal never blinks out for anyone watching).
                if tick >= site.next && !self.portals.iter().any(|p| p.pos == site.pos) {
                    if self.open_instance(site.dungeon, site.pos, self.tune.get(tn::DUNGEON_SECS) as u32, 1) {
                        if let Some(p) = self.portals.last_mut() {
                            p.expires = u32::MAX;
                        }
                    } else {
                        self.sites[k].next = tick + secs(5);
                    }
                }
                continue;
            }
            if tick >= site.next {
                let opened = self.open_instance(site.dungeon, site.pos, dungeon::STANDING_SECS, 1);
                self.sites[k].next = tick + if opened { secs(dungeon::STANDING_SECS + dungeon::SITE_REST_SECS) } else { secs(10) };
            }
        }
    }

    /// Put an item on the ground for `owner` (never coins: see `move_item`): into their bag at this spot if one has room,
    /// otherwise a new bag. Each owner has a few bags at most; the oldest gives way.
    /// An account's permanent record (`legacy.rs`); empty if it has none yet.
    pub fn legacy(&self, id: u32) -> crate::legacy::Legacy {
        self.legacies.get(id as usize).cloned().unwrap_or_default()
    }

    /// A player opened their record: the server sends it (`legacy_asked`).
    pub fn ask_legacy(&mut self, id: u32) {
        if self.legacy_asks.len() <= id as usize {
            self.legacy_asks.resize(id as usize + 1, (0, 0));
        }
        let a = &mut self.legacy_asks[id as usize];
        *a = (a.0.wrapping_add(1).max(1), self.tick);
    }

    /// The record to send to `id` now, with the number of the asking: only for a few ticks
    /// after they asked, so a large collection is not written out every tick.
    pub fn legacy_asked(&self, id: u32) -> Option<(u32, &crate::legacy::Legacy)> {
        static EMPTY: std::sync::OnceLock<crate::legacy::Legacy> = std::sync::OnceLock::new();
        let &(n, at) = self.legacy_asks.get(id as usize)?;
        (n != 0 && self.tick.wrapping_sub(at) <= 8).then(|| (n, self.legacies.get(id as usize).unwrap_or_else(|| EMPTY.get_or_init(Default::default))))
    }

    /// The title `id`'s account wears (`feat::title`'s number; 0 none).
    pub fn title_of(&self, id: u32) -> u8 {
        self.legacies.get(id as usize).map_or(0, |l| l.title)
    }

    /// Wear the title of feat row `worn - 1`, or none with 0. Refused unless that feat is
    /// done on the account's record and gives a title.
    pub fn wear_title(&mut self, id: u32, worn: u8) {
        let content = self.content.clone();
        let ok = worn == 0 || crate::feat::title(&content.feats, worn).is_some() && self.legacies.get(id as usize).is_some_and(|l| content.feats[worn as usize - 1].done(l));
        if ok && self.title_of(id) != worn {
            let l = self.legacy_mut(id);
            l.title = worn;
            l.rev += 1;
        }
    }

    pub(crate) fn legacy_mut(&mut self, id: u32) -> &mut crate::legacy::Legacy {
        if self.legacies.len() <= id as usize {
            self.legacies.resize(id as usize + 1, Default::default());
        }
        &mut self.legacies[id as usize]
    }

    /// Put a saved record back.
    pub fn restore_legacy(&mut self, id: u32, l: crate::legacy::Legacy) {
        let rev = self.legacies.get(id as usize).map_or(0, |l| l.rev) + 1;
        *self.legacy_mut(id) = crate::legacy::Legacy { rev, ..l };
        self.sync_mastery(id);
    }

    /// Keep a character's mastery rank (and so its stats) in step with its account's record.
    pub fn sync_mastery(&mut self, id: u32) {
        let Some(c) = self.chars.get(id as usize) else { return };
        let rank = self.legacies.get(id as usize).map_or(0, |l| crate::legacy::mastery_rank(l.mastery[c.class as usize % CLASS_COUNT]));
        if c.mastery != rank {
            let c = &mut self.chars[id as usize];
            c.mastery = rank;
            c.recompute();
        }
    }

    /// The record is the account's: the playing character takes all of it.
    pub fn move_legacy(&mut self, from: u32, to: u32) {
        if from == to || self.legacies.get(from as usize).is_none_or(|l| l.is_plain()) {
            return;
        }
        let src = std::mem::take(self.legacy_mut(from));
        self.legacy_mut(to).merge(&src);
        self.sync_mastery(from);
        self.sync_mastery(to);
    }

    fn drop_item(&mut self, owner: u32, at: V2, id: Gear) {
        // The collection log: worn gear that drops for a player is found, whether or not it
        // is picked up (so nothing a player can do with a bag counts twice).
        if self.chars.get(owner as usize).is_some_and(|c| c.kind == Kind::Visitor && !c.tester) && item::item(id).is_some_and(|it| it.slot <= item::RING) {
            self.legacy_mut(owner).found(item::def_id(id));
            let rare = matches!(loot_category(id, false), Some(tn::M_RARE | tn::M_UT | tn::M_SET));
            if let Some(e) = self.econ_of(owner) {
                e.gear_dropped += 1;
                e.rare_dropped += rare as u64;
            }
        }
        let tick = self.tick;
        self.chars[owner as usize].inv_rev += 1;
        if let Some(bag) = self.bags.iter_mut().find(|b| b.owner == owner && b.pos.dist2(at) <= sq(ONE * 3 / 2) && b.items.contains(&0)) {
            let free = bag.items.iter().position(|&i| i == 0).unwrap_or(0);
            bag.items[free] = id;
            // Fresh loot gets its full time; the bag never loses time it had.
            bag.expires = bag.expires.max(tick + bag_ttl(&bag.items, self.tune.get(tn::BAG_SECS)));
            return;
        }
        if self.bags.iter().filter(|b| b.owner == owner).count() >= BAGS_PER_OWNER {
            if let Some(oldest) = (0..self.bags.len()).filter(|&i| self.bags[i].owner == owner).min_by_key(|&i| self.bags[i].expires) {
                self.burn_gold(econ::B_BAGS, bag_coins(&self.bags[oldest]));
                self.bag_gear_destroyed(oldest);
                let eggs = pet_econ::eggs_in(self.bags[oldest].items.iter());
                self.eggs_gone(owner, &eggs, pet_econ::Gone::Destroyed);
                self.empty_bag_gone(oldest);
            }
        }
        let mut items = [0; BAG_SLOTS];
        items[0] = id;
        self.bags.push(Bag { pos: at, items, owner, expires: tick + bag_ttl(&items, self.tune.get(tn::BAG_SECS)), tags: Default::default(), waiting: 0 });
    }

    /// `n` of a crafting material into the owner's loot bag here: onto stacks of it with room
    /// first, the rest as new stacks of up to `STACK_MAX`.
    fn drop_material(&mut self, owner: u32, at: V2, kind: u8, mut n: u32) {
        let near = |b: &Bag| b.owner == owner && b.pos.dist2(at) <= sq(ONE * 3 / 2);
        let (tick, bag_secs) = (self.tick, self.tune.get(tn::BAG_SECS));
        let mut topped = false;
        for b in self.bags.iter_mut().filter(|b| near(b)) {
            for g in b.items.iter_mut().filter(|g| item::material_of(**g) == Some(kind)) {
                let k = n.min(item::STACK_MAX.saturating_sub(item::stack_count(*g)));
                if k > 0 {
                    *g = item::with_stack(*g, item::stack_count(*g) + k);
                    n -= k;
                    topped = true;
                }
            }
            if topped {
                b.expires = b.expires.max(tick + bag_ttl(&b.items, bag_secs));
            }
            if n == 0 {
                break;
            }
        }
        if topped {
            self.chars[owner as usize].inv_rev += 1;
        }
        while n > 0 {
            let k = n.min(item::STACK_MAX);
            self.drop_item(owner, at, item::material(kind, k));
            n -= k;
        }
    }

    /// A player's materials are its pack stacks: after anything that may have moved some in or
    /// out (a pickup, a drop on the ground, the bank), `inv` follows them and the ledger counts
    /// the difference as found or lost.
    fn sync_stock(&mut self, id: u32) {
        let c = &mut self.chars[id as usize];
        if c.kind != Kind::Visitor {
            return;
        }
        for k in [HERB, ORE, ESSENCE] {
            let held = item::stack_total(&c.pack, k as u8);
            if held > c.inv[k] {
                self.ledger.minted[k] += (held - c.inv[k]) as u64;
            } else {
                self.ledger.burned[k] += (c.inv[k] - held) as u64;
            }
            c.inv[k] = held;
        }
    }

    /// The bag a character is standing on, if any.
    fn bag_under(&self, id: u32) -> Option<usize> {
        let pos = self.chars[id as usize].pos;
        (0..self.bags.len()).filter(|&i| (self.bags[i].owner == id || self.bags[i].owner == PUBLIC) && self.bags[i].pos.dist2(pos) <= sq(tiles(2))).min_by_key(|&i| self.bags[i].pos.dist2(pos))
    }

    /// Swap the contents of two slots, if what would end up worn may be worn.
    fn move_item(&mut self, id: u32, from: u8, to: u8) {
        if from == to {
            return;
        }
        if from >= AT_QUICK || to >= AT_QUICK {
            return self.move_quick(id, from, to);
        }
        let bag = self.bag_under(id);
        let class = self.chars[id as usize].class;
        let read = |w: &World, at: u8| -> Option<Gear> {
            let c = &w.chars[id as usize];
            match at {
                0..AT_PACK => Some(c.equip[at as usize]),
                AT_PACK..AT_BAG if ((at - AT_PACK) as usize) < PACK_SLOTS => Some(c.pack[(at - AT_PACK) as usize]),
                AT_BAG.. if ((at - AT_BAG) as usize) < BAG_SLOTS => Some(bag.map_or(0, |b| w.bags[b].items[(at - AT_BAG) as usize])),
                _ => None,
            }
        };
        let (Some(a), Some(b)) = (read(self, from), read(self, to)) else { return };
        let wearable = |at: u8, what: Gear| at >= AT_PACK || what == 0 || item::item(what).is_some_and(|i| i.fits(class, at));
        if a == 0 && b == 0 || !wearable(to, a) || !wearable(from, b) {
            return;
        }
        // Coins are never put down on the ground (only a permadeath leaves them there), but
        // can be picked up; a stack of coins dropped on another joins it.
        let (ca, cb) = (item::coins_of(a), item::coins_of(b));
        if to >= AT_BAG && ca.is_some() || from >= AT_BAG && cb.is_some() && ca.is_none() {
            return;
        }
        // Putting something down where there is no bag makes one.
        let bag = if bag.is_none() && (from >= AT_BAG || to >= AT_BAG) {
            let pos = self.chars[id as usize].pos;
            self.bags.push(Bag { pos, items: [0; BAG_SLOTS], owner: id, expires: self.tick + secs(self.tune.get(tn::BAG_SECS).max(1) as u32), tags: Default::default(), waiting: 0 });
            Some(self.bags.len() - 1)
        } else {
            bag
        };
        // A material onto a stack of the same: it joins the stack as far as there is room,
        // and the rest stays where it was. Anything else swaps.
        let (back, there) = match (item::pack_stack(a), item::pack_stack(b)) {
            (Some(x), Some(y)) if x == y => {
                let k = item::stack_count(a).min(item::STACK_MAX.saturating_sub(item::stack_count(b)));
                (item::with_stack(a, item::stack_count(a) - k), item::with_stack(b, item::stack_count(b) + k))
            }
            _ => match (ca, cb) {
                (Some(x), Some(y)) => {
                    let k = x.min(item::COIN_MAX - y);
                    (item::coins(x - k), item::coins(y + k))
                }
                _ => (b, a),
            },
        };
        for (at, what) in [(from, back), (to, there)] {
            match at {
                0..AT_PACK => self.chars[id as usize].equip[at as usize] = what,
                AT_PACK..AT_BAG => self.chars[id as usize].pack[(at - AT_PACK) as usize] = what,
                _ => {
                    if let Some(i) = bag {
                        self.bags[i].items[(at - AT_BAG) as usize] = what;
                    }
                }
            }
        }
        if let Some(i) = bag {
            self.public_rev += (self.bags[i].owner == PUBLIC) as u32;
            if self.bags[i].items == [0; BAG_SLOTS] {
                self.empty_bag_gone(i);
            }
        }
        let c = &mut self.chars[id as usize];
        c.inv_rev += 1;
        c.recompute();
    }

    /// Consumables to, from and between the quick slots. Onto one: a consumable joins the stack
    /// if the slot is empty or holds its kind (up to `QUICK_MAX`). Off one: a single one comes
    /// out as an item, into an empty pack or bag slot. Between two: the stack moves onto the
    /// other (as much as fits) or, if the kinds differ, the two swap.
    fn move_quick(&mut self, id: u32, from: u8, to: u8) {
        let bag = self.bag_under(id);
        let quick = |at: u8| (AT_QUICK..AT_QUICK + QUICK_SLOTS as u8).contains(&at).then(|| (at - AT_QUICK) as usize);
        if self.chars[id as usize].kind != Kind::Visitor {
            return;
        }
        let item_at = |w: &World, at: u8| -> Option<Gear> {
            let c = &w.chars[id as usize];
            match at {
                AT_PACK..AT_BAG => c.pack.get((at - AT_PACK) as usize).copied(),
                AT_BAG..AT_QUICK => Some(bag.map_or(0, |b| w.bags[b].items[(at - AT_BAG) as usize])),
                _ => None,
            }
        };
        match (quick(from), quick(to)) {
            (None, Some(q)) => {
                let Some(what) = item_at(self, from) else { return };
                // A potion, a tincture or a Potion of Recall.
                let Some(kind) = item::quick_kind_of(what) else { return };
                let c = &mut self.chars[id as usize];
                let (k, n) = c.quick[q];
                if n > 0 && k != kind || n as u32 >= QUICK_MAX {
                    return;
                }
                c.quick[q] = (kind, n + 1);
                if kind == 0 {
                    c.inv[POTION] += 1;
                    self.ledger.minted[POTION] += 1;
                }
                self.put(id, bag, from, 0);
            }
            (Some(q), None) => {
                let (kind, n) = self.chars[id as usize].quick[q];
                if n == 0 || item_at(self, to) != Some(0) {
                    return;
                }
                let bag = if bag.is_none() && to >= AT_BAG {
                    let pos = self.chars[id as usize].pos;
                    self.bags.push(Bag { pos, items: [0; BAG_SLOTS], owner: id, expires: self.tick + secs(self.tune.get(tn::BAG_SECS).max(1) as u32), tags: Default::default(), waiting: 0 });
                    Some(self.bags.len() - 1)
                } else {
                    bag
                };
                let c = &mut self.chars[id as usize];
                c.quick[q].1 -= 1;
                if kind == 0 {
                    c.inv[POTION] -= 1;
                    self.ledger.burned[POTION] += 1;
                }
                self.put(id, bag, to, item::consumable(kind));
            }
            (Some(a), Some(b)) => {
                let c = &mut self.chars[id as usize];
                let (x, y) = (c.quick[a], c.quick[b]);
                if y.1 == 0 || x.0 == y.0 {
                    let k = (x.1 as u32).min(QUICK_MAX - y.1 as u32) as u8;
                    c.quick[b] = (x.0, y.1 + k);
                    c.quick[a].1 -= k;
                } else {
                    c.quick.swap(a, b);
                }
            }
            _ => {}
        }
        self.chars[id as usize].inv_rev += 1;
    }

    /// Write one pack or bag slot.
    fn put(&mut self, id: u32, bag: Option<usize>, at: u8, what: Gear) {
        match at {
            AT_PACK..AT_BAG => self.chars[id as usize].pack[(at - AT_PACK) as usize] = what,
            AT_BAG..AT_QUICK => {
                if let Some(i) = bag {
                    self.public_rev += (self.bags[i].owner == PUBLIC) as u32;
                    self.bags[i].items[(at - AT_BAG) as usize] = what;
                    if self.bags[i].items == [0; BAG_SLOTS] {
                        self.empty_bag_gone(i);
                    }
                }
            }
            _ => {}
        }
    }

    fn apply(&mut self, id: u32, cmd: Command) {
        let tick = self.tick;
        let in_town = self.in_town(self.chars[id as usize].pos);
        if !self.chars[id as usize].online || self.chars[id as usize].dead_until != 0 {
            return;
        }
        // The lobby and the realm are joined by the portal one way and by recalling the other.
        match cmd {
            Command::TeleportTo { target } => {
                if let Some(to) = self.teleport_spot(id, target) {
                    let c = &mut self.chars[id as usize];
                    (c.pos, c.tp_ready) = (to, tick + TELEPORT_COOLDOWN);
                }
                return;
            }
            Command::Waystone { index } => {
                if let Ok(to) = self.waystone_check(id, index) {
                    let c = &mut self.chars[id as usize];
                    (c.pos, c.tp_ready) = (to, tick + TELEPORT_COOLDOWN);
                }
                return;
            }
            Command::Recall if self.terrain.in_hideout(self.chars[id as usize].pos) => {
                self.chars[id as usize].pos = self.spawn_point(id);
                return;
            }
            Command::EnterRealm if self.terrain.station_near(self.chars[id as usize].pos) == Some(Station::HideoutPortal) => {
                // Every player's hideout is the same room; nobody in it is sent to anyone else.
                let slot = self.terrain.hideout_slot();
                let c = &mut self.chars[id as usize];
                c.return_to = town::station_at(self.town, (town::HIDEOUT_PORTAL.0 + 2, town::HIDEOUT_PORTAL.1));
                c.pos = self.terrain.pockets[slot].entrance;
                self.exchange.rev[id as usize] += 1;
                return;
            }
            Command::Recall if !in_town => {
                // Home from anywhere out in the world, once every TELEPORT_COOLDOWN (Austin,
                // 2026-12-14: no Wilderness, no fight lock; teleports all wait the same 10 s).
                if tick < self.chars[id as usize].tp_ready {
                    return;
                }
                self.mark_recall(id);
                let to = self.spawn_point(id);
                let c = &mut self.chars[id as usize];
                (c.pos, c.tp_ready) = (to, tick + TELEPORT_COOLDOWN);
                return;
            }
            // (A dungeon portal opened by a key in Pocket Dim is taken by the arm below.)
            Command::EnterRealm if in_town && !self.terrain.in_hideout(self.chars[id as usize].pos) && !self.portals.iter().any(|p| p.pos.dist2(self.chars[id as usize].pos) <= sq(dungeon::PORTAL_REACH)) => {
                // The realm whose portal you stand at. While it is collapsing or shut, its portal
                // takes nobody: players and residents alike wait in Pocket Dim. A full realm
                // (`REALM_CAP`) takes nobody either; residents go where their share has room.
                let pos = self.chars[id as usize].pos;
                let Some(k) = (0..REALMS).filter(|&k| self.realm_up[k]).min_by_key(|&k| self.terrain.realm_portal(k).dist2(pos)) else { return };
                let resident = self.chars[id as usize].kind == Kind::Resident;
                if self.realm_open(k) && self.realm_population(k) < self.tune.get(tn::REALM_CAP) as usize && (!resident || self.realm_for_resident() == Some(k)) {
                    self.chars[id as usize].pos = self.landing(id, k);
                }
                return;
            }
            Command::Gather => self.gather_start(id),
            Command::EnterRealm => {
                let pos = self.chars[id as usize].pos;
                if let Some(inside) = self.terrain.pocket_at(pos) {
                    // The way out is where you came in (back to the spot the portal stood), or the
                    // one that opened where the boss fell.
                    let exit = self.portals.iter().any(|p| p.pocket as usize == inside && self.terrain.pocket_at(p.pos) == Some(inside) && p.pos.dist2(pos) <= sq(dungeon::PORTAL_REACH));
                    if exit || pos.dist2(self.terrain.pockets[inside].entrance) <= sq(dungeon::PORTAL_REACH) {
                        // Back where the run started: the realm, or Pocket Dim if it began there,
                        // or if that realm has since collapsed.
                        let back = self.chars[id as usize].return_to;
                        let shut = self.terrain.realm_of(back).is_some_and(|k| !self.realm_open(k));
                        self.chars[id as usize].pos = if shut { self.spawn_point(id) } else { back };
                    } else if let Some(p) = self.portals.iter().filter(|p| p.pocket as usize != inside && p.pos.dist2(pos) <= sq(dungeon::PORTAL_REACH)).min_by_key(|p| p.pos.dist2(pos)).copied() {
                        // Deeper into the legendary dungeon: the way out still leads home.
                        if self.players_in(p.pocket as usize) < self.dungeon_cap(p.dungeon) {
                            self.chars[id as usize].pos = self.terrain.pockets[p.pocket as usize].entrance;
                        }
                    }
                } else if let Some(p) = self.portals.iter().filter(|p| p.pos.dist2(pos) <= sq(dungeon::PORTAL_REACH)).min_by_key(|p| p.pos.dist2(pos)).copied() {
                    // An instance holds fifty (the Abyss 200). The portal turns the next one away.
                    if self.players_in(p.pocket as usize) < self.dungeon_cap(p.dungeon) {
                        let c = &mut self.chars[id as usize];
                        c.return_to = p.pos;
                        c.pos = self.terrain.pockets[p.pocket as usize].entrance;
                    }
                }
                return;
            }
            Command::UseItem { slot } => {
                let c = self.chars[id as usize];
                let held_code = c.pack.get(slot as usize).copied().unwrap_or(0);
                let held = item::item(held_code).filter(|_| held_code != 0);
                // A consumable is drunk on the spot (pack items are not ledgered goods).
                if let Some(item::Item { slot: item::POTION, kind, .. }) = held {
                    let (seed, tick) = (self.cfg.seed, self.tick);
                    let c = &mut self.chars[id as usize];
                    if c.can_drink(kind) {
                        if !c.keeps_potion(seed, tick, kind) {
                            c.pack[slot as usize] = 0;
                        }
                        c.drink(kind);
                    }
                    return;
                }
                // Food is eaten on the spot: one of the stack, and it replaces what was eaten before.
                if let Some(item::Item { slot: item::FOOD, kind, .. }) = held {
                    let c = &mut self.chars[id as usize];
                    let g = c.pack[slot as usize];
                    let left = item::stack_count(g).saturating_sub(1);
                    c.pack[slot as usize] = if left == 0 { 0 } else { item::with_stack(g, left) };
                    c.eat(kind);
                    return;
                }
                // A Potion of Recall: back to where it last died or went home from, if that
                // place still stands. Otherwise the potion is kept.
                if let Some(item::Item { slot: item::RECALL, .. }) = held {
                    if self.recall_potion(id) {
                        self.chars[id as usize].pack[slot as usize] = 0;
                    }
                    return;
                }
                // A plan is read: the account knows its blueprint from now on, and the paper is
                // gone. One the account already knows (by a plan or by the kills) stays in the pack.
                if let Some(item::Item { slot: item::PLAN, kind, .. }) = held {
                    // REV-019 candidate (`--ut-rare`): a plan is a Forge input, not read.
                    if self.econ_cfg.blueprint_takes_plan() {
                        return;
                    }
                    let content = self.content.clone();
                    let Some(bp) = content.blueprints.get(kind as usize) else { return };
                    if bp.known(&self.legacy(id)) {
                        return;
                    }
                    self.chars[id as usize].pack[slot as usize] = 0;
                    self.chars[id as usize].inv_rev += 1;
                    self.legacy_mut(id).learn(bp.def);
                    return;
                }
                // Gear that fits goes on, and what was worn there takes its place in the pack.
                if let Some(it) = held.filter(|it| (it.slot as usize) < EQUIP_SLOTS && it.fits(c.class, it.slot)) {
                    return self.move_item(id, AT_PACK + slot, it.slot);
                }
                // An Elixir of Fortune: more loot for half an hour of play (a second one starts
                // the half hour again).
                if let Some(item::Item { slot: item::ELIXIR, kind: item::FORTUNE_KIND, .. }) = held {
                    let c = &mut self.chars[id as usize];
                    c.pack[slot as usize] = 0;
                    c.luck = secs(item::LOOT_BOOST_SECS);
                    c.inv_rev += 1;
                    return;
                }
                // An elixir: +1 to its stat for good, while under the class's cap.
                if let Some(item::Item { slot: item::ELIXIR, kind, .. }) = held {
                    let k = kind as usize % STAT_COUNT;
                    let c = &mut self.chars[id as usize];
                    if c.elixirs[k] < elixir_cap(c.class, k) {
                        c.pack[slot as usize] = 0;
                        c.elixirs[k] += 1;
                        c.inv_rev += 1;
                        c.recompute();
                    }
                    return;
                }
                // A gold pouch: its coins, wherever you are, into the pack in its place.
                if let Some(item::Item { slot: item::TOKEN, kind: 1, .. }) = held {
                    let span = (item::GOLD_POUCH_MAX - item::GOLD_POUCH_MIN + 1) as u32;
                    let gold = item::GOLD_POUCH_MIN + below(roll(c.seed, self.tick, P_GEAR + 97), span) as i64;
                    let c = &mut self.chars[id as usize];
                    c.pack[slot as usize] = 0;
                    c.inv_rev += 1;
                    let left = c.carry_coins(gold);
                    c.bank += left;
                    self.mint_gold(econ::F_POUCH, gold);
                    self.exchange.rev[id as usize] += 1;
                    return;
                }
                // A pet egg goes into the egg basket, for the incubator, if there is room.
                if let Some(r) = held.and_then(|it| it.egg_rarity()) {
                    if self.pet_book(id).map_or(0, |b| b.eggs.len()) < crate::pet::MAX_EGGS {
                        // Its family, and so its picture, comes with it (Austin 2026-12-18).
                        let egg = crate::pet::Egg::of(r, item::egg_family(held_code));
                        let b = self.book_mut(id);
                        b.eggs.push(egg);
                        b.rev += 1;
                        self.chars[id as usize].pack[slot as usize] = 0;
                        self.chars[id as usize].inv_rev += 1;
                    }
                    return;
                }
                // A bank expansion: eight more slots, wherever you are.
                if let Some(item::Item { slot: item::TOKEN, .. }) = held {
                    if self.vaults[id as usize].len() < VAULT_MAX {
                        let n = (self.vaults[id as usize].len() + VAULT_STEP).min(VAULT_MAX);
                        self.vaults[id as usize].resize(n, 0);
                        self.chars[id as usize].pack[slot as usize] = 0;
                        self.chars[id as usize].inv_rev += 1;
                        self.exchange.rev[id as usize] += 1;
                    }
                    return;
                }
                // A key opens its dungeon where you stand, out in the realm or in Pocket Dim (to
                // farm the keys you own, Austin); not inside another, nor the hideout.
                if let Some(item::Item { slot: item::KEY, kind, .. }) = held {
                    if self.terrain.pocket_at(c.pos).is_none() && !self.content.dungeon(kind).overgrown() && self.open_instance(kind, c.pos, dungeon::KEYED_SECS, 0) {
                        self.chars[id as usize].pack[slot as usize] = 0;
                        self.chars[id as usize].inv_rev += 1;
                    }
                }
                return;
            }
            Command::MoveItem { from, to } => return self.move_item(id, from, to),
            Command::SplitCoins { slot, amount } => {
                let c = &mut self.chars[id as usize];
                let Some(have) = c.pack.get(slot as usize).and_then(|&g| item::coins_of(g)) else { return };
                let n = if amount <= 0 { have / 2 } else { amount };
                let Some(free) = c.pack.iter().position(|&g| g == 0) else { return };
                if n <= 0 || n >= have {
                    return;
                }
                c.pack[slot as usize] = item::coins(have - n);
                c.pack[free] = item::coins(n);
                c.inv_rev += 1;
                return;
            }
            Command::BarterAsk { .. } | Command::BarterOffer { .. } | Command::BarterAccept { .. } | Command::BarterCancel => return self.barter_command(id, cmd),
            Command::Pet { op, arg } => return self.pet_command(id, op, arg),
            Command::Workshop { op, a, b } => return self.workshop_command(id, op, a, b),
            Command::Journey { op, a, b } => return self.journey_command(id, op, a, b),
            // Residents trade on the same Market as players: what they want to sell and buy
            // goes in as Market offers, and each visit to town collects what came of the last.
            Command::CancelOrders => {
                if in_town {
                    self.settle_offers(id);
                }
                return;
            }
            Command::Place { item, side, qty, price } => {
                if in_town && item < ITEM_COUNT {
                    self.trade(id, Command::Offer { slot: 255, code: town::stackable(item), buy: side == Side::Buy, qty, price });
                }
                return;
            }
            Command::BuyGold { pack } => {
                let Some(p) = town::GOLD_PACKS.get(pack as usize) else { return };
                if self.chars[id as usize].kind != Kind::Visitor {
                    return;
                }
                self.chars[id as usize].bank += p.gold;
                self.mint_gold(econ::F_GOLD_PACKS, p.gold);
                self.exchange.rev[id as usize] += 1;
                self.watch_payment(id, pack as u8, p.gold);
                return;
            }
            Command::Vault { .. } | Command::BankCoins { .. } | Command::VaultSwap { .. } | Command::VaultWear { .. } | Command::VaultUpgrade | Command::VaultSort | Command::ShopBuy { .. } | Command::Offer { .. } | Command::AbortOffer { .. } | Command::Collect { .. } | Command::Quote { .. } => {
                if in_town {
                    self.trade(id, cmd);
                }
                return;
            }
            // A Potion of Recall in a quick slot: the same as from the pack.
            Command::UseQuick(q) if self.chars[id as usize].quick.get(q as usize).is_some_and(|&(k, n)| k == item::RECALL_KIND && n > 0) => {
                if self.recall_potion(id) {
                    self.chars[id as usize].quick[q as usize].1 -= 1;
                }
                return;
            }
            _ => {}
        }
        let c = &mut self.chars[id as usize];
        match cmd {
            Command::UsePotion | Command::UseMana | Command::UseTincture(_) | Command::UseQuick(_) => {
                let (slot, kind) = match cmd {
                    Command::UseQuick(q) => match c.quick.get(q as usize) {
                        Some(&(kind, n)) if n > 0 => (Some(q as usize), kind),
                        _ => return,
                    },
                    Command::UsePotion => (None, 0),
                    Command::UseMana => (None, 1),
                    Command::UseTincture(k) => (None, 2 + (k & 1)),
                    _ => return,
                };
                if !c.can_drink(kind) {
                    return;
                }
                // Alchemist: now and then the potion is drunk and still there.
                if c.keeps_potion(self.cfg.seed, self.tick, kind) {
                    let has = match slot {
                        _ if c.kind != Kind::Visitor => match kind {
                            0 => c.inv[POTION] > 0,
                            1 => c.mana_pots > 0,
                            _ => false,
                        },
                        Some(_) => true,
                        None => c.quick.iter().any(|q| q.0 == kind && q.1 > 0),
                    };
                    if has {
                        c.drink(kind);
                    }
                    return;
                }
                let had = if c.kind != Kind::Visitor {
                    match kind {
                        0 if c.inv[POTION] > 0 => c.inv[POTION] -= 1,
                        1 if c.mana_pots > 0 => c.mana_pots -= 1,
                        _ => return,
                    }
                    true
                } else if let Some(q) = slot {
                    c.quick[q].1 -= 1;
                    if kind == 0 {
                        c.inv[POTION] -= 1;
                    }
                    true
                } else {
                    c.quick_take(kind, 1) == 1
                };
                if had {
                    c.drink(kind);
                    if kind == 0 {
                        self.ledger.burned[POTION] += 1;
                    }
                }
            }
            // Only at the Ascendant, at the highest level, and not past the limit.
            Command::Prestige { stat } if in_town && c.pos.dist2(crate::town::station_at(self.terrain.lobby(), crate::town::PRESTIGE)) <= sq(crate::town::STATION_REACH) => {
                let stat = stat as usize;
                if stat >= STAT_COUNT || c.level < MAX_LEVEL || prestiges(&c.prestige) >= PRESTIGE_MAX || !c.alive() {
                    // QA-02: say why (a bad stat or a dead character is not a player's request).
                    let why = if c.level < MAX_LEVEL { town::REFUSE_LEVEL } else { town::REFUSE_MAXED };
                    if stat < STAT_COUNT && c.alive() {
                        self.refuse(id as usize, why);
                    }
                    return;
                }
                c.prestige[stat] += 1;
                // Elixirs are drunk again after each prestige.
                c.elixirs = [0; STAT_COUNT];
                c.level = 1;
                c.xp = 0;
                c.inv_rev += 1;
                c.refresh();
            }
            // Only at the Fatekeeper, alive, one cover per item held.
            // Insurance is no longer sold (Austin, 2026-12-14 22:03 UTC). The command stays
            // on the wire for old clients and does nothing.
            Command::Insure { .. } => {}
            Command::Deposit if in_town => {
                let n = c.pack_coins();
                for g in c.pack.iter_mut().filter(|g| item::coins_of(**g).is_some()) {
                    *g = 0;
                }
                c.bank += n;
                c.inv_rev += 1;
            }
            Command::Craft { potions } if in_town => {
                let n = potions.min(c.inv[HERB] / HERBS_PER_POTION);
                let n = n.min(potion_room(c));
                c.take_stock(HERB, HERBS_PER_POTION * n);
                let minted = give_potions(c, n);
                self.ledger.burned[HERB] += (HERBS_PER_POTION * n) as u64;
                self.ledger.minted[POTION] += minted as u64;
            }
            Command::Upgrade if in_town && c.weapon < MAX_WEAPON => {
                let (ore, essence, fee) = upgrade_cost(c.weapon);
                if c.inv[ORE] >= ore && c.inv[ESSENCE] >= essence && c.purse() >= fee {
                    c.take_stock(ORE, ore);
                    c.take_stock(ESSENCE, essence);
                    c.pay(fee);
                    // The smith reworks what is worn: weapon and armour both go up a tier.
                    let weapon = c.weapon + 1;
                    // Enchantments are kept, and the weapon's grow (see `item::smith_upgrade`).
                    let family = item::item(c.equip[0]).filter(|i| item::wields(c.class, i.kind)).map_or(item::WEAPON_FAMILY[c.class as usize % CLASS_COUNT], |i| i.kind);
                    c.equip[0] = item::smith_upgrade(c.equip[0], item::weapon_in(family, weapon), roll(c.seed, tick, P_GEAR + 98));
                    let armour = weapon.max(item::item(c.equip[2]).map_or(0, |i| i.tier));
                    c.equip[2] = item::with_base(c.equip[2], item::armor(c.class, armour));
                    c.inv_rev += 1;
                    c.recompute();
                    self.ledger.burned[ORE] += ore as u64;
                    self.ledger.burned[ESSENCE] += essence as u64;
                    self.burn_gold(econ::B_UPGRADE, fee);
                    if !self.weapon_seen[weapon as usize] {
                        self.weapon_seen[weapon as usize] = true;
                        self.chronicle.push(ChronicleEntry { tick, who: id, what: Milestone::Weapon(weapon) });
                    }
                }
            }
            _ => {}
        }
    }

    /// Stop every Market offer this character has, and collect what they brought in: what a
    /// resident does on each visit to town before deciding again. What was bought or sold is
    /// counted in `market.fills`, which residents learn prices from; gear bought goes on if
    /// it is better than what is worn.
    fn settle_offers(&mut self, id: u32) {
        let i = id as usize;
        for slot in 0..OFFER_SLOTS {
            let o = self.exchange.offers[i][slot];
            if o.code == 0 {
                continue;
            }
            self.exchange.abort(id, slot);
            if o.code & town::STACKABLE != 0 && o.done > 0 {
                let k = (o.code & !town::STACKABLE) as usize;
                if k < ITEM_COUNT {
                    let at = if o.buy { k } else { ITEM_COUNT + k };
                    self.market.fills[i][at] = self.market.fills[i][at].wrapping_add(o.done);
                }
            }
            self.trade(id, Command::Collect { slot: slot as u8 });
        }
        if self.chars[i].kind == Kind::Resident {
            self.wear_best_from_pack(id);
        }
    }

    /// A resident puts on anything in its pack that beats what it wears.
    fn wear_best_from_pack(&mut self, id: u32) {
        let c = &mut self.chars[id as usize];
        let better = |found: &item::Item, worn: Gear| item::item(worn).map_or(true, |w| found.tier > w.tier || found.tier == w.tier && found.mods.rarity > w.mods.rarity);
        let mut changed = false;
        for k in 0..PACK_SLOTS {
            let Some(found) = item::item(c.pack[k]) else { continue };
            if found.slot > item::RING || !found.fits(c.class, found.slot) {
                continue;
            }
            let slot = found.slot as usize;
            if better(&found, c.equip[slot]) {
                (c.equip[slot], c.pack[k]) = (c.pack[k], c.equip[slot]);
                changed = true;
            }
        }
        if changed {
            c.inv_rev += 1;
            c.recompute();
        }
    }

    /// The bank, the shop and the Market. Only ever called in a safe place.
    fn trade(&mut self, id: u32, cmd: Command) {
        let i = id as usize;
        // Residents never buy: no Market buy offers and no Shop purchases (P121 §14, approved
        // correction; Austin 2026-12-12 "bots never buy"). They still sell.
        if self.chars[i].kind == Kind::Resident && matches!(cmd, Command::Offer { buy: true, .. } | Command::ShopBuy { .. }) {
            return;
        }
        let free_pack = |c: &Character| c.pack.iter().position(|&x| x == 0);
        match cmd {
            Command::Vault { slot, pack, into_bank } => {
                // `town::BANK_FREE` (bank) or 255 (pack) means "the first free one there". Both
                // sides as u16 from here, the free one as `BANK_FREE` (banks pass 255 slots).
                let pack: u16 = if pack == 255 { town::BANK_FREE } else { pack as u16 };
                if !matches!(self.terrain.station_near(self.chars[i].pos), Some(Station::Chest(_))) {
                    return self.refuse(i, town::REFUSE_NOT_HERE);
                }
                let from = if into_bank { (pack != town::BANK_FREE).then(|| self.chars[i].pack.get(pack as usize).copied()).flatten() } else { (slot != town::BANK_FREE).then(|| self.vaults[i].get(slot as usize).copied()).flatten() };
                // Coins go onto the bank's coin stack, which takes no slot.
                if let (true, Some(n)) = (into_bank, from.and_then(item::coins_of)) {
                    let c = &mut self.chars[i];
                    c.pack[pack as usize] = 0;
                    c.bank += n;
                    c.inv_rev += 1;
                    self.exchange.rev[i] += 1;
                    return;
                }
                // A consumable stack leaving the bank comes apart: into the quick slots first,
                // then one to a free pack slot (the one dropped on, or every free one); what
                // does not fit stays banked.
                if let (false, Some(kind)) = (into_bank, from.and_then(item::consumable_of)) {
                    let g = from.unwrap_or(0);
                    let n = item::stack_count(g);
                    let c = &mut self.chars[i];
                    let mut out = if c.kind == Kind::Visitor { c.quick_give(kind, n) } else { 0 };
                    if kind == 0 {
                        self.ledger.minted[POTION] += out as u64;
                    }
                    let single = g & ((1 << item::STACK_SHIFT) - 1);
                    let spots: Vec<usize> = if pack == town::BANK_FREE { (0..PACK_SLOTS).filter(|&k| c.pack[k] == 0).collect() } else { (pack as usize..pack as usize + 1).filter(|&k| k < PACK_SLOTS && c.pack[k] == 0).collect() };
                    for k in spots {
                        if out < n {
                            c.pack[k] = single;
                            out += 1;
                        }
                    }
                    self.vaults[i][slot as usize] = item::with_stack(g, n - out);
                    c.inv_rev += 1;
                    self.exchange.rev[i] += 1;
                    return;
                }
                // A material or consumable: onto its stacks on the far side first.
                if let Some(id) = from.and_then(item::bank_stack) {
                    let n = item::stack_count(from.unwrap_or(0));
                    let far: &mut [item::Gear] = if into_bank { &mut self.vaults[i] } else { &mut self.chars[i].pack };
                    let target = if into_bank { slot } else { pack };
                    // Onto a stack of the same, it joins as far as there is room (maybe none).
                    let mut joined = target == town::BANK_FREE;
                    let moved = if target == town::BANK_FREE {
                        item::stack_id_into(far, id, n)
                    } else {
                        match far.get_mut(target as usize) {
                            Some(g) if *g != 0 && item::bank_stack(*g) == Some(id) => {
                                joined = true;
                                let k = n.min(item::STACK_MAX.saturating_sub(item::stack_count(*g)));
                                *g = item::with_stack(*g, item::stack_count(*g) + k);
                                k
                            }
                            _ => 0,
                        }
                    };
                    if joined {
                        let near = if into_bank { &mut self.chars[i].pack[pack as usize] } else { &mut self.vaults[i][slot as usize] };
                        *near = item::with_stack(*near, n - moved);
                        self.chars[i].inv_rev += 1;
                        self.exchange.rev[i] += 1;
                        return;
                    }
                }
                let slot = if slot == town::BANK_FREE { self.vaults[i].iter().position(|&v| v == 0).unwrap_or(usize::MAX) } else { slot as usize };
                let pack = if pack == town::BANK_FREE { free_pack(&self.chars[i]).unwrap_or(usize::MAX) } else { pack as usize };
                if slot >= self.vaults[i].len() || pack >= PACK_SLOTS {
                    return self.refuse(i, if into_bank { town::REFUSE_BANK_FULL } else { town::REFUSE_PACK_FULL });
                }
                let c = &mut self.chars[i];
                let banked = self.vaults[i][slot];
                self.vaults[i][slot] = c.pack[pack];
                c.pack[pack] = banked;
                c.inv_rev += 1;
                self.exchange.rev[i] += 1;
            }
            Command::BankCoins { amount } => {
                if !matches!(self.terrain.station_near(self.chars[i].pos), Some(Station::Chest(_))) {
                    return self.refuse(i, town::REFUSE_NOT_HERE);
                }
                let c = &mut self.chars[i];
                let want = if amount <= 0 { c.bank } else { amount.min(c.bank) };
                let left = c.carry_coins(want);
                c.bank -= want - left;
                self.exchange.rev[i] += 1;
            }
            Command::VaultSwap { a, b } => {
                let (a, b, n) = (a as usize, b as usize, self.vaults[i].len());
                if a < n && b < n && a != b && matches!(self.terrain.station_near(self.chars[i].pos), Some(Station::Chest(_))) {
                    let v = &mut self.vaults[i];
                    // A stack onto a stack of the same joins it as far as there is room.
                    match (item::bank_stack(v[a]), item::bank_stack(v[b])) {
                        (Some(x), Some(y)) if x == y => {
                            let k = item::stack_count(v[a]).min(item::STACK_MAX - item::stack_count(v[b]));
                            v[b] = item::with_stack(v[b], item::stack_count(v[b]) + k);
                            v[a] = item::with_stack(v[a], item::stack_count(v[a]) - k);
                        }
                        _ => v.swap(a, b),
                    }
                    self.exchange.rev[i] += 1;
                }
            }
            Command::VaultWear { slot, worn } => {
                let (k, w) = (slot as usize, worn as usize);
                if k >= self.vaults[i].len() || w >= AT_PACK as usize || !matches!(self.terrain.station_near(self.chars[i].pos), Some(Station::Chest(_))) {
                    return self.refuse(i, town::REFUSE_NOT_HERE);
                }
                let (banked, wearing) = (self.vaults[i][k], self.chars[i].equip[w]);
                let class = self.chars[i].class;
                if banked == 0 && wearing == 0 || banked != 0 && !item::item(banked).is_some_and(|it| it.fits(class, worn)) {
                    return self.refuse(i, town::REFUSE_NO_FIT);
                }
                self.vaults[i][k] = wearing;
                let c = &mut self.chars[i];
                c.equip[w] = banked;
                c.inv_rev += 1;
                c.recompute();
                self.exchange.rev[i] += 1;
            }
            Command::VaultSort => {
                if !matches!(self.terrain.station_near(self.chars[i].pos), Some(Station::Chest(_))) {
                    return self.refuse(i, town::REFUSE_NOT_HERE);
                }
                let v = &mut self.vaults[i];
                // Materials, then consumables, merged into full stacks; then the rest.
                let mut stacks: std::collections::BTreeMap<(u8, item::Id), u32> = Default::default();
                let mut rest: Vec<Gear> = Vec::new();
                for &g in v.iter().filter(|&&g| g != 0) {
                    match item::bank_stack(g) {
                        Some(id) => *stacks.entry(((item::pack_stack(g).is_none()) as u8, id)).or_default() += item::stack_count(g),
                        None => rest.push(g),
                    }
                }
                rest.sort_by_key(|&g| item::bank_order(g));
                v.iter_mut().for_each(|g| *g = 0);
                for (&(_, id), &n) in &stacks {
                    item::stack_id_into(v, id, n);
                }
                let mut at = v.iter().position(|&g| g == 0).unwrap_or(v.len());
                for g in rest {
                    if at < v.len() {
                        v[at] = g;
                        at += 1;
                    }
                }
                self.exchange.rev[i] += 1;
            }
            Command::VaultUpgrade => {
                if self.vaults[i].len() >= VAULT_MAX {
                    return self.refuse(i, town::REFUSE_BANK_MAX);
                }
                if !self.chars[i].pay(town::VAULT_UPGRADE_PRICE) {
                    return self.refuse(i, town::REFUSE_NO_GOLD);
                }
                self.burn_gold(econ::B_BANK, town::VAULT_UPGRADE_PRICE);
                let n = (self.vaults[i].len() + VAULT_STEP).min(VAULT_MAX);
                self.vaults[i].resize(n, 0);
                self.exchange.rev[i] += 1;
            }
            Command::ShopBuy { code, qty } => {
                // Anything from `town::shop_catalogue`, at `town::shop_cost`. Consumables come
                // by the handful (into the quick slots, then the pack); the rest one at a time.
                if !town::shop_catalogue(&self.content.dungeons).contains(&code) {
                    return self.refuse(i, town::REFUSE_NOT_SOLD);
                }
                let Some(each) = town::shop_cost(code, &self.content.dungeons) else { return self.refuse(i, town::REFUSE_NOT_SOLD) };
                let consumable = if code == town::stackable(POTION) { Some(0) } else { item::consumable_of(code) };
                let c = &mut self.chars[i];
                let room = match consumable {
                    Some(k) if c.kind == Kind::Visitor => c.quick_room(k) + c.pack.iter().filter(|&&x| x == 0).count() as u32,
                    Some(_) => u32::MAX,
                    None => c.pack.iter().any(|&x| x == 0) as u32,
                };
                let qty = if consumable.is_some() { qty.clamp(1, 100) } else { 1 }.min(room);
                let cost = each * qty as i64;
                if qty == 0 {
                    return self.refuse(i, town::REFUSE_PACK_FULL);
                }
                if c.purse() < cost {
                    return self.refuse(i, town::REFUSE_NO_GOLD);
                }
                match consumable {
                    Some(0) => {
                        let minted = give_potions(c, qty);
                        self.ledger.minted[POTION] += minted as u64;
                    }
                    Some(k) => {
                        let placed = if c.kind == Kind::Visitor { c.quick_give(k, qty) } else { 0 };
                        let mut left = qty - placed;
                        for x in c.pack.iter_mut().filter(|x| **x == 0) {
                            if left > 0 {
                                *x = item::consumable(k);
                                left -= 1;
                            }
                        }
                        c.inv_rev += 1;
                    }
                    None => {
                        let Some(free) = free_pack(c) else { return self.refuse(i, town::REFUSE_PACK_FULL) };
                        c.pack[free] = code;
                        c.inv_rev += 1;
                    }
                }
                c.pay(cost);
                self.burn_gold(econ::B_SHOP, cost);
                self.exchange.rev[i] += 1;
            }
            Command::Offer { slot, code, buy, qty, price } => {
                // Listed plain: enchantments and rarity are wiped (the item offered is still
                // preferred when several would do). DR-02 (`--market-rarity`): rarity is kept,
                // and a sale's code is the rarity of the pieces actually escrowed (only pieces
                // of that rarity are taken), never a rarity the client merely claims.
                // Residents only ever sell (Austin): the Market's buyers are players.
                if buy && self.chars[i].kind != Kind::Visitor {
                    return;
                }
                let picked = code;
                let code = self.market_key(code);
                // At most `town::buy_limit` bought in four hours.
                let qty = if buy { qty.min(self.exchange.buy_room(id, code, self.tick as i64, self.buy_window(), { let l = town::buy_limit(code); if l == u32::MAX { l } else { (l as u64 * self.tune.get(tn::BUY_LIMITS) as u64 / 100).clamp(1, u32::MAX as u64) as u32 } })) } else { qty };
                // 255: the first free slot.
                let slot = if slot == 255 { self.exchange.offers[i].iter().position(|o| o.code == 0).unwrap_or(OFFER_SLOTS) } else { slot as usize };
                if slot >= OFFER_SLOTS || self.exchange.offers[i][slot].code != 0 {
                    return self.refuse(i, town::REFUSE_NO_SLOT);
                }
                if buy && qty == 0 {
                    return self.refuse(i, town::REFUSE_BUY_LIMIT);
                }
                if !town::tradeable(code) || qty == 0 || qty > town::MAX_QTY || price <= 0 || price > town::MAX_PRICE {
                    return self.refuse(i, town::REFUSE_BAD_OFFER);
                }
                // Escrow first, so an offer never promises what its owner does not have.
                // Eggs leave the seller's basket.
                if let (false, Some(r)) = (buy, town::egg_of(code)) {
                    let have = self.pet_book(id).map_or(0, |b| b.eggs.iter().filter(|e| e.rarity == r).count());
                    if (have as u32) < qty {
                        return self.refuse(i, town::REFUSE_TOO_FEW);
                    }
                    let b = self.book_mut(id);
                    for _ in 0..qty {
                        if let Some(k) = b.eggs.iter().position(|e| e.rarity == r) {
                            b.eggs.remove(k);
                        }
                    }
                    b.rev += 1;
                    self.eggs_listed(id, code, qty);
                    self.seed_guide(code);
                    let taxed = self.exchange.taxed;
                    let _ = self.exchange.place(id, slot, code, buy, qty, price);
                    self.burn_gold(econ::B_TAX, self.exchange.taxed - taxed);
                    self.watching[i] = code;
                    return;
                }
                let c = &mut self.chars[i];
                let stack = (code & town::STACKABLE != 0).then(|| (code & !town::STACKABLE) as usize);
                if buy {
                    // Checked: a price near the technical limit times a quantity must never wrap.
                    let Some(cost) = price.checked_mul(qty as i64) else { return self.refuse(i, town::REFUSE_BAD_OFFER) };
                    if !c.pay(cost) {
                        return self.refuse(i, town::REFUSE_NO_GOLD);
                    }
                } else if let Some(k) = stack {
                    if c.inv[k] < qty {
                        return self.refuse(i, town::REFUSE_TOO_FEW);
                    }
                    if k == POTION && c.kind == Kind::Visitor {
                        c.quick_take(0, qty);
                    } else if k < POTION {
                        c.take_stock(k, qty);
                    } else {
                        c.inv[k] -= qty;
                    }
                } else if let Some(rid) = item::resource_of(code).map(|_| item::base(code)) {
                    // Ores, ingots, coal and fish: so many out of the pack's stacks.
                    if item::id_total(&c.pack, rid) < qty {
                        return self.refuse(i, town::REFUSE_TOO_FEW);
                    }
                    item::id_out(&mut c.pack, rid, qty);
                    c.inv_rev += 1;
                } else {
                    // Any of this item will do, enchanted or not: the one offered first, then
                    // the plainest.
                    let rarity = self.econ_cfg.market_rarity;
                    let key = |g: u64| if rarity { town::listing(g) } else { town::plain(g) };
                    let c = &mut self.chars[i];
                    let mut mine: Vec<usize> = (0..c.pack.len()).filter(|&k| c.pack[k] != 0 && key(c.pack[k]) == code).collect();
                    if (mine.len() as u32) < qty {
                        return self.refuse(i, town::REFUSE_TOO_FEW);
                    }
                    mine.sort_by_key(|&k| (c.pack[k] != picked, item::item(c.pack[k]).map_or(0, |it| it.mods.rarity), k));
                    for &k in mine.iter().take(qty as usize) {
                        c.pack[k] = 0;
                    }
                    c.inv_rev += 1;
                }
                if buy {
                    self.exchange.count_bought(id, code, self.tick as i64, self.buy_window(), qty);
                } else {
                    // An egg item offered from the pack (S46 telemetry).
                    self.eggs_listed(id, code, qty);
                }
                self.seed_guide(code);
                let taxed = self.exchange.taxed;
                let placed = self.exchange.place(id, slot, code, buy, qty, price).is_ok();
                self.burn_gold(econ::B_TAX, self.exchange.taxed - taxed);
                if placed && !buy && self.chars[i].kind == Kind::Resident {
                    self.watch.resident_market.listed_units += qty as u64;
                }
                self.watching[i] = code;
            }
            Command::AbortOffer { slot } => self.exchange.abort(id, slot as usize),
            Command::Collect { slot } => {
                let Some(o) = self.exchange.offers[i].get(slot as usize).copied().filter(|o| o.code != 0) else { return self.refuse(i, town::REFUSE_NOTHING) };
                // Eggs go to the basket, as many as it has room for.
                if let Some(r) = town::egg_of(o.code) {
                    let room = crate::pet::MAX_EGGS.saturating_sub(self.pet_book(id).map_or(0, |b| b.eggs.len())) as u32;
                    let (_, gold, items) = self.exchange.collect(id, slot as usize, room);
                    self.chars[i].bank += gold;
                    let b = self.book_mut(id);
                    for _ in 0..items {
                        b.eggs.push(crate::pet::Egg::of(r, crate::pet::FAMILY_ANY)); // Market eggs trade by rarity: mystery eggs.
                    }
                    b.rev += 1;
                    return;
                }
                let stack = (o.code & town::STACKABLE != 0).then(|| (o.code & !town::STACKABLE) as usize);
                let room = match stack {
                    Some(POTION) => potion_room(&self.chars[i]),
                    Some(k) if k < POTION => self.chars[i].stock_room(k),
                    Some(_) => u32::MAX,
                    None if item::resource_of(o.code).is_some() => item::id_room(&self.chars[i].pack, item::base(o.code)),
                    None => self.chars[i].pack.iter().filter(|&&x| x == 0).count() as u32,
                };
                let (code, gold, items) = self.exchange.collect(id, slot as usize, room);
                let c = &mut self.chars[i];
                c.bank += gold;
                match stack {
                    // Bought potions leave the ledger's count as far as they become pack items.
                    Some(POTION) => self.ledger.burned[POTION] += (items - give_potions(c, items)) as u64,
                    Some(k) if k < POTION => self.ledger.burned[k] += (items - c.give_stock(k, items)) as u64,
                    Some(k) => c.inv[k] += items,
                    None if item::resource_of(code).is_some() => {
                        item::stack_id_into(&mut c.pack, item::base(code), items);
                        c.inv_rev += (items > 0) as u32;
                    }
                    None => {
                        for _ in 0..items {
                            if let Some(free) = free_pack(c) {
                                c.pack[free] = code;
                            }
                        }
                        c.inv_rev += (items > 0) as u32;
                    }
                }
            }
            Command::Quote { code } => {
                self.watching[i] = self.market_key(code);
                self.exchange.rev[i] += 1;
            }
            _ => {}
        }
    }

    /// Give a thing its initial guide price (`pricing::initial_guide`) the first time it is offered.

    /// Records why a player's bank/shop/Market request was refused (residents are not told).
    fn refuse(&mut self, i: usize, why: u8) {
        if self.chars[i].kind == Kind::Visitor {
            let r = &mut self.trade_refused[i];
            *r = (why, r.1.wrapping_add(1));
        }
    }
    /// The Market book a code belongs to: `town::plain`, or with `--market-rarity` (DR-02)
    /// `town::listing`, which keeps equipment's rarity.
    pub fn market_key(&self, code: u64) -> u64 {
        if self.econ_cfg.market_rarity { town::listing(code) } else { town::plain(code) }
    }

    fn seed_guide(&mut self, code: u64) {
        if !self.exchange.guides.contains_key(&code) {
            let d = crate::pricing::initial_guide(code, &self.content.dungeons);
            self.exchange.guides.insert(code, d);
        }
    }

    /// A character's Market timers as a save field: how long ago (seconds, as of `now_unix`)
    /// they went offline, and their buy-limit counts (`code:started:count`, `started` in unix
    /// seconds), so a restart keeps both: `away;code:start:n,...`. Empty if there is nothing.
    pub fn market_field(&self, id: u32, now_unix: i64) -> String {
        let t = self.tick as i64;
        let unix = |at: i64| now_unix - (t - at) / TICK_HZ as i64;
        let away = if self.chars[id as usize].online { 0 } else { unix(self.away_since[id as usize]) };
        let limits: Vec<String> = self
            .exchange
            .bought
            .range((id, 0)..=(id, u64::MAX))
            .filter(|(_, &(start, n))| n > 0 && t < start + self.buy_window())
            .map(|(&(_, code), &(start, n))| format!("{code}:{}:{n}", unix(start)))
            .collect();
        if away == 0 && limits.is_empty() { String::new() } else { format!("{away};{}", limits.join(",")) }
    }

    /// Read back `market_field`, `now_unix` seconds now: time away keeps counting while the
    /// server was down, and so do buy-limit windows.
    pub fn restore_market(&mut self, id: u32, field: &str, now_unix: i64) {
        let t = self.tick as i64;
        let tick_of = |unix: i64| t - (now_unix - unix).max(0) * TICK_HZ as i64;
        let (away, limits) = field.split_once(';').unwrap_or((field, ""));
        if let Ok(a) = away.parse::<i64>() {
            if a > 0 {
                self.away_since[id as usize] = tick_of(a);
            }
        }
        for l in limits.split(',').filter(|l| !l.is_empty()) {
            let f: Vec<i64> = l.split(':').filter_map(|x| x.parse().ok()).collect();
            if let [code, start, n] = f[..] {
                if n > 0 {
                    self.exchange.bought.insert((id, code as u64), (tick_of(start), n as u32));
                }
            }
        }
    }

    /// Guide prices as text, one `code<TAB>price` a line, and read back.
    pub fn guides_text(&self) -> String {
        self.exchange.guides.iter().map(|(c, p)| format!("{c}\t{p}\n")).collect()
    }

    pub fn restore_guides(&mut self, text: &str) {
        for line in text.lines() {
            if let Some((c, p)) = line.split_once('\t') {
                if let (Ok(c), Ok(p)) = (c.trim().parse::<u64>(), p.trim().parse::<i64>()) {
                    if p > 0 && town::tradeable(c) {
                        self.exchange.guides.insert(town::listing(c), p);
                    }
                }
            }
        }
    }

    /// ECON-BASE `--baseline-prices` (off): every saved guide the baseline table prices starts
    /// again from the table's value, once per table (the server keeps a stamp). Guides are
    /// estimates: no listing, offer or player's price is touched. Returns how many moved.
    pub fn reset_guides_to_baseline(&mut self) -> usize {
        let mut n = 0;
        for (code, g) in self.exchange.guides.iter_mut() {
            if let Some(v) = crate::pricing::baseline_price(*code) {
                if *g != v {
                    *g = v;
                    n += 1;
                }
            }
        }
        if n > 0 {
            self.exchange.board_rev += 1;
        }
        n
    }

    /// A thing's guide price on the Market: where it has drifted to, else its default worth.
    pub fn guide(&self, code: u64) -> i64 {
        self.exchange.guide(code, crate::pricing::initial_guide(code, &self.content.dungeons))
    }

    /// Every price layer of a thing side by side (`pricing::Valuation`): its stock worths, the
    /// shop's price, its initial guide, where the Market's guide is now, the book, and the
    /// completed trades since the world started. For reports; nothing in play reads it.
    pub fn valuation(&self, code: u64) -> crate::pricing::Valuation {
        let mut v = crate::pricing::static_valuation(code, &self.content.dungeons);
        let listed = self.market_key(code);
        let q = self.exchange.quote(listed);
        v.market_guide = self.guide(listed);
        (v.bid, v.ask, v.last) = (q.bid, q.ask, q.last);
        v.history = self.exchange.history.get(&listed).copied().unwrap_or_default();
        v
    }

    fn refund(&mut self, r: Refund) {
        let c = &mut self.chars[r.who as usize];
        match r.side {
            Side::Buy => c.bank += r.price * r.qty as i64,
            Side::Sell if r.item == POTION => self.ledger.burned[POTION] += (r.qty - give_potions(c, r.qty)) as u64,
            Side::Sell if r.item < POTION => self.ledger.burned[r.item] += (r.qty - c.give_stock(r.item, r.qty)) as u64,
            Side::Sell => c.inv[r.item] += r.qty,
        }
    }

    // ---- Integrity -------------------------------------------------------------------------

    /// Conservation check: holdings plus escrow must equal minted minus burned.
    /// A failure means value was created or destroyed outside the ledger: a dupe bug.
    pub fn audit(&self) -> Result<(), String> {
        let gold: i64 = self.chars.iter().map(|c| c.purse()).sum::<i64>() + self.bags.iter().map(bag_coins).sum::<i64>() + self.market.escrow_gold() + self.exchange.held_gold();
        let expect = self.ledger.gold_minted - self.ledger.gold_burned;
        if gold != expect {
            return Err(format!("gold: holdings {gold} != ledger {expect}"));
        }
        for item in 0..ITEM_COUNT {
            let held: u64 = self.chars.iter().map(|c| c.inv[item] as u64).sum::<u64>() + self.market.escrow_items(item) + self.exchange.held_stack(item);
            let expect = self.ledger.minted[item] - self.ledger.burned[item];
            if held != expect {
                return Err(format!("{}: holdings {held} != ledger {expect}", ITEM_NAMES[item]));
            }
        }
        Ok(())
    }

    pub fn money_supply(&self) -> i64 {
        self.ledger.gold_minted - self.ledger.gold_burned
    }

    /// Hash of everything that defines the world. Two runs agree on this or determinism broke.
    pub fn state_hash(&self) -> u64 {
        let mut h = StateHash::new();
        h.put(self.tick as u64);
        for c in &self.chars {
            h.put(c.online as u64 | (c.level as u64) << 8 | (c.weapon as u64) << 24 | (c.xp as u64) << 32);
            h.put(c.pos.x as u32 as u64 | (c.pos.y as u32 as u64) << 32);
            h.put(c.hp as u32 as u64 | (c.dead_until as u64) << 32);
            h.put(c.mp as u32 as u64 | (c.class as u64) << 32 | (c.fire_cd as u64) << 40);
            h.put(c.bank as u64);
            for &q in &c.inv {
                h.put(q as u64);
            }
            for &g in c.equip.iter().chain(&c.pack) {
                h.put(g as u64);
            }
            h.put(c.mana_pots as u64 | (c.smask() as u64) << 32);
            h.put(c.quick.iter().fold(0u64, |a, q| a << 16 | (q.0 as u64) << 8 | q.1 as u64));
        }
        for m in &self.monsters {
            h.put(m.pos.x as u32 as u64 | (m.pos.y as u32 as u64) << 32);
            h.put(m.hp as u32 as u64 | (m.target as u64) << 32);
            h.put(m.respawn_at as u64 | (m.fire_cd as u64) << 32);
            h.put(m.stun_until as u64 | (m.phase as u64) << 32 | (m.clock as u64 & 0xFFFF) << 40);
        }
        for d in self.devices.iter().filter(|d| d.live) {
            h.put(d.pos.x as u32 as u64 | (d.pos.y as u32 as u64) << 32);
            h.put(d.hp as u32 as u64 | (d.born as u64) << 32);
        }
        for v in &self.volleys {
            h.put(v.origin.x as u32 as u64 | (v.origin.y as u32 as u64) << 32);
            h.put(v.start as u64 | (v.base as u64) << 32 | (v.count as u64) << 48);
            h.put(v.live);
        }
        for book in &self.market.books {
            for o in book.bids.iter().chain(book.asks.iter()) {
                h.put(o.who as u64 | (o.qty as u64) << 32);
                h.put(o.price as u64);
            }
            h.put(book.last as u64);
            h.put(book.volume);
        }
        h.put(self.ledger.gold_minted as u64);
        h.put(self.ledger.gold_burned as u64);
        h.0
    }

    /// For bandwidth estimates: (characters, monsters, live bullets) within view of `pos`.
    pub fn count_in_view(&self, pos: V2) -> (u32, u32, u32) {
        let r2 = sq(VIEW_RADIUS);
        let chars = self.chars.iter().filter(|c| c.online && c.pos.dist2(pos) <= r2).count() as u32;
        let (mut mons, mut bullets) = (0, 0);
        self.mon_grid.around(pos, VIEW_RADIUS, |id| {
            let m = &self.monsters[id as usize];
            mons += (m.respawn_at == 0 && m.pos.dist2(pos) <= r2) as u32;
        });
        self.bullet_grid.around(pos, VIEW_RADIUS, |i| {
            bullets += (self.bullets[i as usize].pos.dist2(pos) <= r2) as u32;
        });
        // Characters' own shots are not in the hostile-bullet index: count them directly.
        for v in self.volleys.iter().filter(|v| !v.hostile && v.live != 0) {
            bullets += (v.bullet_at(&self.content, 0, self.tick - v.start).dist2(pos) <= r2) as u32;
        }
        (chars, mons, bullets)
    }
}

/// Everything a session may perceive. A resident's brain receives only this, never `&World`:
/// the same area-of-interest data replication would send a client in the same position.
pub struct Senses<'a>(&'a World);

impl Senses<'_> {
    pub fn tick(&self) -> u32 {
        self.0.tick
    }

    pub fn town(&self) -> V2 {
        self.0.town
    }

    /// The content pack: what a weapon's shot is, as any client knows.
    pub fn content(&self) -> &Content {
        &self.0.content
    }

    pub fn in_town(&self, p: V2) -> bool {
        self.0.in_town(p)
    }

    /// The portal in Pocket Dim a resident should take, if any realm is open: see
    /// `World::realm_for_resident`.
    pub fn realm_portal(&self) -> Option<V2> {
        self.0.realm_for_resident().map(|k| self.0.terrain.realm_portal(k))
    }

    /// Which realm a spot is in.
    pub fn realm_of(&self, p: V2) -> Option<usize> {
        self.0.terrain.realm_of(p)
    }

    /// Where the lobby's portal to the realm stands.
    pub fn portal(&self) -> V2 {
        self.0.terrain.portal()
    }

    /// Can this spot be walked on? The map is static data every client holds.
    /// The map: static data every client holds too.
    pub fn terrain(&self) -> &Terrain {
        &self.0.terrain
    }

    pub fn walkable(&self, p: V2) -> bool {
        !terrain::blocked(self.0.terrain.at(p))
    }

    /// Living characters within `radius` of `pos`, other than `me`, as (id, position): who a
    /// client would see standing there.
    pub fn chars_near(&self, me: u32, pos: V2, radius: Fx, out: &mut Vec<(u32, V2)>) {
        out.clear();
        let (w, r2) = (self.0, sq(radius));
        w.crowd_grid.around(pos, radius, |id| {
            let c = &w.chars[id as usize];
            if id != me && c.pos.dist2(pos) <= r2 {
                out.push((id, c.pos));
            }
        });
    }

    /// The map is static data both sides hold, so camps are known without being in view.
    pub fn camps(&self) -> &[Camp] {
        &self.0.camps
    }

    pub fn monsters_near(&self, pos: V2, out: &mut Vec<MonsterView>) {
        out.clear();
        let (w, r2) = (self.0, sq(VIEW_RADIUS));
        w.mon_grid.around(pos, VIEW_RADIUS, |id| {
            let m = &w.monsters[id as usize];
            if m.respawn_at == 0 && m.pos.dist2(pos) <= r2 {
                out.push(MonsterView { id, pos: m.pos, hp: m.hp, tier: m.tier, lair: w.camps.get(m.camp as usize).is_some_and(|c| c.boss) && m.pocket == 255, untouchable: m.status[status::INVULNERABLE as usize] > 0 });
            }
        });
    }

    /// A monster by id, if it is alive and within view of `from`.
    pub fn monster(&self, id: u32, from: V2) -> Option<MonsterView> {
        let m = self.0.monsters.get(id as usize)?;
        (m.respawn_at == 0 && m.pos.dist2(from) <= sq(VIEW_RADIUS))
            .then_some(MonsterView { id, pos: m.pos, hp: m.hp, tier: m.tier, lair: self.0.camps.get(m.camp as usize).is_some_and(|c| c.boss) && m.pocket == 255, untouchable: m.status[status::INVULNERABLE as usize] > 0 })
    }

    /// Once the boss of the instance in `slot` is dead: the nearest way out of it to `from`
    /// (the portal that opened where it fell, or the entrance). None while it still stands.
    pub fn way_out(&self, slot: usize, from: V2) -> Option<V2> {
        let w = self.0;
        let inst = w.instances.get(slot).filter(|i| i.open && i.count > 0)?;
        let boss = &w.monsters[(inst.first + inst.count - 1) as usize];
        if boss.respawn_at == 0 {
            return None;
        }
        let entrance = w.terrain.pockets[slot].entrance;
        w.portals.iter().filter(|p| p.pocket as usize == slot && w.terrain.pocket_at(p.pos) == Some(slot)).map(|p| p.pos).chain([entrance]).min_by_key(|p| p.dist2(from))
    }

    /// While the boss of the instance in `slot` is sealed by an objective: the boss, and the
    /// nearest control to `from` that still has to be set right.
    pub fn objective(&self, slot: usize, from: V2) -> Option<(u32, V2)> {
        let w = self.0;
        let inst = w.instances.get(slot).filter(|i| i.open && i.count > 0)?;
        let boss = inst.first + inst.count - 1;
        let content = &w.content;
        w.devices.iter().filter(|d| d.live && d.foe == boss && content.device(d.kind).objective > 0).map(|d| d.pos).min_by_key(|p| p.dist2(from)).map(|p| (boss, p))
    }

    /// Is this monster alive, wherever it is: a party knows whether its boss still stands.
    pub fn monster_alive(&self, id: u32) -> bool {
        self.0.monsters.get(id as usize).is_some_and(|m| m.respawn_at == 0)
    }

    /// The enemy ground effects in view that hurt or are about to: telegraphs
    /// (`DeviceDef.mark`), pools and totems that pulse harm, traps.
    pub fn hazards_near(&self, pos: V2, out: &mut Vec<HazardView>) {
        out.clear();
        let w = self.0;
        for d in w.devices.iter().filter(|d| d.live && d.foe != NONE) {
            let def = w.content.device(d.kind);
            if def.objective > 0 || d.flying(def, w.tick) {
                continue;
            }
            let (shape, len, width) = match (&def.mark, &def.pulse, def.trigger) {
                (Some(m), _, _) => (m.shape, tenths(m.len_x10 as i32), m.width),
                (None, Some(p), _) if p.dmg_pct > 0 || p.enemy.0 != crate::class::NO_STATUS => (crate::device::MARK_RING, tenths(p.radius_x10 as i32), 0),
                (None, _, Some((_, near))) => (crate::device::MARK_RING, tenths(near as i32), 0),
                _ if def.hp > 0 => (crate::device::MARK_RING, 0, 0),
                _ => continue,
            };
            if d.pos.dist2(pos) <= sq(DANGER_RADIUS + len) {
                out.push(HazardView { pos: d.pos, shape, len, width, heading: d.heading, age: w.tick.wrapping_sub(d.born).min(60_000) as u16, breakable: def.hp > 0 && d.hp > 0 });
            }
        }
    }

    /// The most badly hurt living character within `radius` of `pos`, other than `me`: where
    /// it stands and its health in percent. A healer sees the bars of those round it.
    pub fn wounded_near(&self, me: u32, pos: V2, radius: Fx) -> Option<(V2, i32)> {
        let (w, r2) = (self.0, sq(radius));
        let mut worst: Option<(V2, i32)> = None;
        w.crowd_grid.around(pos, radius, |id| {
            let c = &w.chars[id as usize];
            if id != me && c.hp > 0 && c.pos.dist2(pos) <= r2 {
                let pct = c.hp * 100 / c.max_hp().max(1);
                if worst.is_none_or(|(_, p)| pct < p) {
                    worst = Some((c.pos, pct));
                }
            }
        });
        worst
    }

    pub fn bullets_near(&self, pos: V2, out: &mut Vec<BulletView>) {
        out.clear();
        let (w, r2) = (self.0, sq(DANGER_RADIUS));
        w.bullet_grid.around(pos, DANGER_RADIUS, |i| {
            let b = w.bullets[i as usize];
            if b.pos.dist2(pos) <= r2 {
                out.push(b);
            }
        });
    }

    /// The Market for a stackable good (herb, ore, essence, potion): best bid, best ask, and
    /// what it last sold for.
    pub fn quote(&self, item: usize) -> Quote {
        let q = self.0.exchange.quote(town::stackable(item));
        Quote { bid: q.bid, ask: q.ask, last: q.last }
    }

    /// How many eggs of each rarity a character has in its basket.
    pub fn eggs(&self, who: u32) -> [u32; crate::pet::RARITIES] {
        let mut n = [0; crate::pet::RARITIES];
        for e in self.0.pet_book(who).map_or(&[][..], |b| &b.eggs[..]) {
            if let Some(k) = n.get_mut(e.rarity as usize) {
                *k += 1;
            }
        }
        n
    }

    /// What something is worth: its Market guide price (keys start from their dungeon).
    pub fn price(&self, code: u64) -> i64 {
        self.0.guide(code)
    }

    /// The Market for anything, by its code.
    pub fn market(&self, code: u64) -> crate::exchange::Quote {
        self.0.exchange.quote(code)
    }

    /// Cumulative fills for a character: `[bought per item.., sold per item..]`.
    pub fn fills(&self, who: u32) -> [u32; ITEM_COUNT * 2] {
        self.0.market.fills[who as usize]
    }
}

/// How many health potions a character has room for: a resident without limit, a player in
/// its quick slots and then its empty pack slots.
fn potion_room(c: &Character) -> u32 {
    if c.kind != Kind::Visitor {
        return u32::MAX;
    }
    c.quick_room(0) + c.pack.iter().filter(|&&x| x == 0).count() as u32
}

/// Give a character `n` health potions (as many as `potion_room` allows): a resident's stack,
/// or a player's quick slots and then pack items. Returns how many joined `inv[POTION]`, the
/// ledgered count (potion items in the pack are not counted).
fn give_potions(c: &mut Character, n: u32) -> u32 {
    if c.kind != Kind::Visitor {
        c.inv[POTION] += n;
        return n;
    }
    let placed = c.quick_give(0, n);
    for _ in placed..n {
        if let Some(free) = c.pack.iter().position(|&x| x == 0) {
            c.pack[free] = item::HEALTH_POTION as Gear;
        }
    }
    c.inv_rev += 1;
    placed
}

/// The coins lying in a bag (only a permadeath leaves any on the ground).
/// The reward category a dropped thing is scaled by for its looter's character mode: see
/// `loot::loot_category` (moved there, 2026-12-15, so tools share it).
pub use crate::loot::loot_category;

/// A dungeon table row's item for one looter: its own item given the row's finish
/// (`loot::Finish`; plain unless the row says otherwise), or one drawn from its pool, finished
/// as the row says when it says, else as the pool says.
/// The item a dungeon table row `l` of dungeon `d` gives, from roll `r`, under loot
/// configuration `cfg`: its own item, or one drawn from its pool, finished by
/// `LootConfig::row_finish` (under the live configuration, plain unless the row, its boss or
/// its dungeon says otherwise: what every row always gave).
pub fn dungeon_row_item(content: &Content, cfg: &crate::loot::LootConfig, d: u8, l: &dungeon::Loot, r: u64) -> item::Gear {
    let dd = content.dungeon(d);
    match l.pool {
        Some(p) => content
            .pools
            .get(p as usize)
            .and_then(|pool| {
                let def = pool.pick_def(r)?;
                Some(cfg.row_finish(dd, l, Some(pool.finish), def).apply(item::def_gear(def), crate::loot::Pool::finish_roll(r)))
            })
            .unwrap_or(0),
        None => cfg.row_finish(dd, l, None, l.def).apply(item::def_gear(l.def), r),
    }
}

fn bag_coins(b: &Bag) -> i64 {
    b.items.iter().filter_map(|&g| item::coins_of(g)).sum()
}

/// Is a charger (`Move::Charge`) in the rush at the end of its cycle?
fn rushing(clock: u32) -> bool {
    clock % crate::monster::CHARGE_CYCLE >= crate::monster::CHARGE_CYCLE - crate::monster::CHARGE_RUSH
}

/// Mark every waystone of the realm `c` stands in that it is within `WAYSTONE_REACH` of. A new
/// island in that realm (another seed) starts its bits afresh.
fn reach_waystones(terrain: &Terrain, c: &mut Character) {
    let Some(k) = terrain.realm_of(c.pos).filter(|_| terrain.pocket_at(c.pos).is_none()) else { return };
    let seed = terrain.realm_seeds[k];
    if c.waystones[k].0 != seed {
        c.waystones[k] = (seed, 0);
    }
    for (i, w) in terrain.realm_waystones(k).enumerate().take(terrain::MAX_WAYSTONES) {
        if c.pos.dist2(w.center()) <= sq(terrain::WAYSTONE_REACH) {
            c.waystones[k].1 |= 1 << i;
        }
    }
}

/// `g`, a general-pool Untiered pick, or 0 when `--ut-exclusive` blanks it (`World::general_untiered`;
/// a free function so `roll_loot` can call it while it holds a character).
fn keep_untiered(cfg: &crate::progression::EconConfig, cache: &mut Option<std::sync::Arc<std::collections::BTreeSet<item::DefId>>>, content: &crate::content::Content, g: item::Gear) -> item::Gear {
    if !cfg.ut_exclusive {
        return g;
    }
    let blank = cache.get_or_insert_with(|| std::sync::Arc::new(crate::sources::exclusive_candidates(content)));
    if blank.contains(&item::def_id(g)) { 0 } else { g }
}

/// Where one step of `mv` takes character `c`: Confused steering, the form's speed and the live
/// move-speed knob over the shared `walk_step`. The one rule for every character step on the
/// server (the tick and `World::extra_step`).
fn walk(c: &Character, mv: Option<Angle>, tune: &crate::tune::Tune, content: &crate::content::Content, map: &Terrain) -> V2 {
    walk_step(c.pos, status::steer(mv, c.smask()), crate::form::speed(tune.move_speed(c.speed()), content.form(c.form)), map)
}
