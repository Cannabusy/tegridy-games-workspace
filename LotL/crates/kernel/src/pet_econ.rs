//! Egg and pet lifecycle telemetry (Austin's directive of 2026-12-15, §3 "Add complete egg and
//! pet lifecycle telemetry"; Register 3 S46). Kept apart from `econ.rs` on purpose: its own
//! counters, its own columns appended at the end of `economy.tsv`.
//!
//! Every egg made, moved and lost, and every pet hatched, levelled, rerolled and released, is
//! counted as it happens, by **who** did it: permadeath players, softcore players, residents
//! (bots), testers (`Character.tester`: god mode or the admin free shop, for good) and admin
//! grants. Residents and testers are never mixed into the players' rows, as in `econ.rs`;
//! unlike `econ.rs`, residents get a row of their own, because they find eggs and only sell
//! them (Austin: resident activity is measured separately from genuine player activity).
//!
//! The ledger side (`Ledger::eggs`): every egg and pet that comes into this world (made, or
//! restored from a save) is minted, every one that leaves (hatched, lost, destroyed, or taken
//! to another world) is burned, by rarity. `World::pet_audit` checks the eggs and pets held
//! against it. It is not part of `World::audit` (it is new; tests call it), and restored and
//! evicted eggs are counted on their own so they never look like production.
//!
//! Counters run from when the world started, like `econ.rs`: rates are differences between
//! lines of `economy.tsv`.

use super::*;
use crate::pet::RARITIES;

pub const PERMADEATH: usize = 0;
pub const SOFTCORE: usize = 1;
pub const RESIDENT: usize = 2;
pub const TESTER: usize = 3;
pub const ADMIN: usize = 4;
pub const WHO: usize = 5;
/// Row names in `economy.tsv`. The first two and `admin` are the rows `econ.rs` already
/// writes; `resident` and `tester` are new rows whose `econ.rs` columns are all 0.
pub const WHO_NAMES: [&str; WHO] = ["permadeath", "softcore", "resident", "tester", "admin"];

/// A count for each egg or pet rarity, Common to Divine.
pub type ByRarity = [u64; RARITIES];

/// Where an egg came from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Src {
    /// The killing blow's roll on an ordinary kill (`World::pets_on_kill`).
    Kill,
    /// The same on a boss.
    Boss,
    /// A loot roll that names an egg: a world event boss's looter egg, or a dungeon table row.
    Loot,
    /// The battle pass, the login calendar or a mission (`World::give_reward`).
    Journey,
    /// Bought from the Pet Sitter (the incubator), for gold that is burned.
    Incubator,
    /// The admin tools (free shop, AD_ITEM).
    Admin,
}

/// Why an egg left the game other than by hatching.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gone {
    /// In a pack destroyed by a death (softcore: the pack; permadeath: everything carried).
    Death,
    /// In a loot bag that expired, was pushed out by a newer one, or went with its realm; or
    /// with nowhere to go when a damaged save's offer was paid out.
    Destroyed,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PetCounts {
    /// Eggs made, by source and rarity.
    pub kill: ByRarity,
    pub boss: ByRarity,
    pub loot: ByRarity,
    pub journey: ByRarity,
    pub incubator: ByRarity,
    pub admin: ByRarity,
    /// Gold paid to the Pet Sitter for eggs (burned).
    pub incubator_gold: i64,
    /// A resident's find with its egg basket full: rolled, never made.
    pub no_room: ByRarity,
    /// Eggs offered on the Market (from the basket, or egg items from the pack).
    pub listed: ByRarity,
    /// Eggs sold on the Market (counted on the seller), and their gold before tax.
    pub sold: ByRarity,
    pub sold_gold: i64,
    /// Eggs bought on the Market (counted on the buyer), and the gold paid.
    pub bought: ByRarity,
    pub bought_gold: i64,
    /// Egg items handed over in a player-to-player trade (`barter.rs`): given and received.
    pub traded_out: ByRarity,
    pub traded_in: ByRarity,
    /// Eggs hatched, by the egg's rarity; of those, how many hatched a rarity higher; and the
    /// pets that came out, by the pet's rarity.
    pub hatched: ByRarity,
    pub hatched_up: ByRarity,
    pub pets_hatched: ByRarity,
    /// Pets released (destroyed, nothing back), by rarity.
    pub released: ByRarity,
    /// Pet rerolls and level-ups, by the pet's rarity, and the gold they burned.
    pub rerolls: ByRarity,
    pub reroll_gold: i64,
    pub levels: ByRarity,
    pub level_gold: i64,
    /// Eggs destroyed by deaths, and otherwise (`Gone`).
    pub lost_to_death: ByRarity,
    pub destroyed: ByRarity,
    /// Eggs and pets that came with a character restored from a save, or left with one going to
    /// another world (or replaced by a restore): transfers, not production or loss.
    pub restored: ByRarity,
    pub evicted: ByRarity,
    pub pets_restored: ByRarity,
    pub pets_evicted: ByRarity,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct PetEcon {
    pub by: [PetCounts; WHO],
}

/// The ledger's eggs and pets, by rarity (`Ledger::eggs`).
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct EggLedger {
    pub eggs_minted: ByRarity,
    pub eggs_burned: ByRarity,
    pub pets_minted: ByRarity,
    pub pets_burned: ByRarity,
}

/// The columns appended to `economy.tsv`, in order, after every column `econ.rs` writes. Each
/// by-rarity value is written `C/U/R/L/D` (Common to Divine, five integers).
pub const COLUMNS: [&str; 31] = [
    "egg_kill", "egg_boss", "egg_loot", "egg_journey", "egg_incubator", "egg_admin", "egg_incubator_gold", "egg_no_room",
    "egg_listed", "egg_sold", "egg_sold_gold", "egg_bought", "egg_bought_gold", "egg_traded_out", "egg_traded_in",
    "egg_hatched", "egg_hatched_up", "pet_hatched", "pet_released", "pet_rerolls", "pet_reroll_gold", "pet_levels", "pet_level_gold",
    "egg_lost_to_death", "egg_destroyed", "egg_restored", "egg_evicted", "pet_restored", "pet_evicted",
    "eggs_held", "pets_held",
];

fn r5(a: &ByRarity) -> String {
    format!("{}/{}/{}/{}/{}", a[0], a[1], a[2], a[3], a[4])
}

impl PetCounts {
    /// Every egg made, whatever the source.
    pub fn made(&self) -> ByRarity {
        std::array::from_fn(|r| self.kill[r] + self.boss[r] + self.loot[r] + self.journey[r] + self.incubator[r] + self.admin[r])
    }

    /// This row's `COLUMNS` values, tab-separated, with the eggs and pets it holds now.
    pub fn cells(&self, eggs_held: &ByRarity, pets_held: &ByRarity) -> String {
        let c = self;
        [
            r5(&c.kill), r5(&c.boss), r5(&c.loot), r5(&c.journey), r5(&c.incubator), r5(&c.admin), c.incubator_gold.to_string(), r5(&c.no_room),
            r5(&c.listed), r5(&c.sold), c.sold_gold.to_string(), r5(&c.bought), c.bought_gold.to_string(), r5(&c.traded_out), r5(&c.traded_in),
            r5(&c.hatched), r5(&c.hatched_up), r5(&c.pets_hatched), r5(&c.released), r5(&c.rerolls), c.reroll_gold.to_string(), r5(&c.levels), c.level_gold.to_string(),
            r5(&c.lost_to_death), r5(&c.destroyed), r5(&c.restored), r5(&c.evicted), r5(&c.pets_restored), r5(&c.pets_evicted),
            r5(eggs_held), r5(pets_held),
        ]
        .join("\t")
    }
}

impl PetEcon {
    /// `base` is what `Econ::lines(lead, ..)` wrote (one line a mode, then `admin`): this
    /// appends this module's `COLUMNS` to each of its lines, by the line's row name, and adds a
    /// `resident` and a `tester` line whose `econ.rs` columns are 0. `held` is
    /// `World::egg_stock`. Works whatever columns `econ.rs` has.
    pub fn extend_lines(&self, base: &str, lead: &str, held: &([ByRarity; WHO], [ByRarity; WHO])) -> String {
        let skip = lead.matches('\t').count();
        let mut out = String::new();
        let mut width = 0;
        for line in base.lines() {
            let fields: Vec<&str> = line.split('\t').collect();
            width = fields.len().saturating_sub(skip);
            let name = fields.get(skip).copied().unwrap_or("");
            let who = WHO_NAMES.iter().position(|&n| n == name);
            out += line;
            out.push('\t');
            out += &match who {
                Some(w) => self.by[w].cells(&held.0[w], &held.1[w]),
                None => PetCounts::default().cells(&[0; RARITIES], &[0; RARITIES]),
            };
            out.push('\n');
        }
        for w in [RESIDENT, TESTER] {
            out += lead;
            out += WHO_NAMES[w];
            for _ in 1..width {
                out += "\t0";
            }
            out.push('\t');
            out += &self.by[w].cells(&held.0[w], &held.1[w]);
            out.push('\n');
        }
        out
    }

    /// The header columns to append after `econ::COLUMNS`.
    pub fn header() -> String {
        COLUMNS.join("\t")
    }
}

/// The eggs among some items, by rarity.
pub fn eggs_in<'a>(items: impl IntoIterator<Item = &'a Gear>) -> ByRarity {
    let mut n = [0; RARITIES];
    for &g in items {
        if let Some(r) = egg_item_rarity(g) {
            n[r as usize] += 1;
        }
    }
    n
}

/// The rarity of an egg item, or of an egg Market code.
pub fn egg_item_rarity(g: Gear) -> Option<u8> {
    if g == 0 {
        return None;
    }
    town::egg_of(g).or_else(|| item::item(g).and_then(|it| it.egg_rarity())).filter(|&r| (r as usize) < RARITIES)
}

fn egg_code_rarity(code: u64) -> Option<u8> {
    town::egg_of(code).or_else(|| if code & town::STACKABLE == 0 { item::item(code).and_then(|it| it.egg_rarity()) } else { None }).filter(|&r| (r as usize) < RARITIES)
}

fn add(a: &mut ByRarity, b: &ByRarity) {
    for r in 0..RARITIES {
        a[r] += b[r];
    }
}

impl World {
    /// Whose row an action of `id` counts on.
    pub fn pet_who(&self, id: u32) -> usize {
        match self.chars.get(id as usize) {
            Some(c) if c.kind == Kind::Resident => RESIDENT,
            Some(c) if c.tester => TESTER,
            Some(c) => c.soft as usize,
            // A bag nobody owns (`PUBLIC`): counted with permadeath players.
            None => PERMADEATH,
        }
    }

    fn pet_row(&mut self, id: u32) -> &mut PetCounts {
        let w = self.pet_who(id);
        &mut self.pet_econ.by[w]
    }

    /// An egg of `rarity` made for `id` from `src` (in the ledger).
    pub(super) fn egg_made(&mut self, id: u32, rarity: u8, src: Src, n: u64) {
        let r = (rarity as usize).min(RARITIES - 1);
        self.ledger.eggs.eggs_minted[r] += n;
        let row = if src == Src::Admin { &mut self.pet_econ.by[ADMIN] } else { self.pet_row(id) };
        let slot = match src {
            Src::Kill => &mut row.kill,
            Src::Boss => &mut row.boss,
            Src::Loot => &mut row.loot,
            Src::Journey => &mut row.journey,
            Src::Incubator => &mut row.incubator,
            Src::Admin => &mut row.admin,
        };
        slot[r] += n;
    }

    /// An admin tool put `g` in `id`'s pack (server `AD_ITEM`): an egg is counted as admin-made.
    pub fn admin_item_made(&mut self, _id: u32, g: Gear) {
        self.note_cause(_id, crate::world::copies::Cause::Admin, 0);
        if let Some(r) = egg_item_rarity(g) {
            self.egg_made(_id, r, Src::Admin, 1);
        }
    }

    pub(super) fn egg_no_room(&mut self, id: u32, rarity: u8) {
        self.pet_row(id).no_room[(rarity as usize).min(RARITIES - 1)] += 1;
    }

    /// Eggs that left the game (`Gone`), out of the ledger.
    pub(super) fn eggs_gone(&mut self, id: u32, n: &ByRarity, why: Gone) {
        if n.iter().all(|&x| x == 0) {
            return;
        }
        add(&mut self.ledger.eggs.eggs_burned, n);
        let row = self.pet_row(id);
        add(if why == Gone::Death { &mut row.lost_to_death } else { &mut row.destroyed }, n);
    }

    /// Eggs and pets that came into this world with `id` from a save.
    pub(super) fn pets_restored(&mut self, id: u32, eggs: &ByRarity, pets: &ByRarity) {
        add(&mut self.ledger.eggs.eggs_minted, eggs);
        add(&mut self.ledger.eggs.pets_minted, pets);
        let row = self.pet_row(id);
        add(&mut row.restored, eggs);
        add(&mut row.pets_restored, pets);
    }

    /// Eggs and pets that left this world with `id` (or were replaced by a restore).
    pub(super) fn pets_evicted(&mut self, id: u32, eggs: &ByRarity, pets: &ByRarity) {
        add(&mut self.ledger.eggs.eggs_burned, eggs);
        add(&mut self.ledger.eggs.pets_burned, pets);
        let row = self.pet_row(id);
        add(&mut row.evicted, eggs);
        add(&mut row.pets_evicted, pets);
    }

    /// An egg of `egg` hatched into a pet of `pet`.
    pub(super) fn egg_hatched(&mut self, id: u32, egg: u8, pet: u8) {
        let (e, p) = ((egg as usize).min(RARITIES - 1), (pet as usize).min(RARITIES - 1));
        self.ledger.eggs.eggs_burned[e] += 1;
        self.ledger.eggs.pets_minted[p] += 1;
        let row = self.pet_row(id);
        row.hatched[e] += 1;
        row.hatched_up[e] += (p > e) as u64;
        row.pets_hatched[p] += 1;
    }

    pub(super) fn pet_released(&mut self, id: u32, rarity: u8) {
        let r = (rarity as usize).min(RARITIES - 1);
        self.ledger.eggs.pets_burned[r] += 1;
        self.pet_row(id).released[r] += 1;
    }

    pub(super) fn pet_levelled(&mut self, id: u32, rarity: u8, gold: i64) {
        let row = self.pet_row(id);
        row.levels[(rarity as usize).min(RARITIES - 1)] += 1;
        row.level_gold += gold;
    }

    pub(super) fn pet_rerolled(&mut self, id: u32, rarity: u8, gold: i64) {
        let row = self.pet_row(id);
        row.rerolls[(rarity as usize).min(RARITIES - 1)] += 1;
        row.reroll_gold += gold;
    }

    pub(super) fn egg_bought_npc(&mut self, id: u32, rarity: u8, gold: i64) {
        self.egg_made(id, rarity, Src::Incubator, 1);
        self.pet_row(id).incubator_gold += gold;
    }

    /// `n` eggs offered on the Market under `code` (an egg code or an egg item), if it is one.
    pub(super) fn eggs_listed(&mut self, id: u32, code: u64, n: u32) {
        if let Some(r) = egg_code_rarity(code) {
            self.pet_row(id).listed[r as usize] += n as u64;
        }
    }

    /// Egg items `from` handed `to` in a trade.
    pub(super) fn eggs_traded(&mut self, from: u32, to: u32, n: &ByRarity) {
        if n.iter().all(|&x| x == 0) {
            return;
        }
        add(&mut self.pet_row(from).traded_out, n);
        add(&mut self.pet_row(to).traded_in, n);
    }

    /// Once a tick: the Market's egg trades since the last (`Exchange::egg_fills`), on the
    /// seller's and the buyer's rows.
    pub(super) fn pet_econ_step(&mut self) {
        if self.exchange.egg_fills.is_empty() {
            return;
        }
        for (buyer, seller, code, qty, gold) in std::mem::take(&mut self.exchange.egg_fills) {
            let Some(r) = egg_code_rarity(code) else { continue };
            let s = self.pet_row(seller);
            s.sold[r as usize] += qty as u64;
            s.sold_gold += gold;
            let b = self.pet_row(buyer);
            b.bought[r as usize] += qty as u64;
            b.bought_gold += gold;
        }
    }

    /// Every egg and pet in this world now, by whose they are: egg baskets and incubators, egg
    /// items worn, carried, banked and in loot bags, and eggs the Market holds for offers.
    pub fn egg_stock(&self) -> ([ByRarity; WHO], [ByRarity; WHO]) {
        let (mut eggs, mut pets) = ([[0u64; RARITIES]; WHO], [[0u64; RARITIES]; WHO]);
        for (id, b) in self.pets.iter().enumerate() {
            let w = self.pet_who(id as u32);
            for e in b.eggs.iter().chain(b.incubating.iter()) {
                eggs[w][(e.rarity as usize).min(RARITIES - 1)] += 1;
            }
            for p in &b.pets {
                pets[w][(p.rarity as usize).min(RARITIES - 1)] += 1;
            }
        }
        for c in &self.chars {
            let w = self.pet_who(c.id);
            add(&mut eggs[w], &eggs_in(c.equip.iter().chain(c.pack.iter())));
            if let Some(v) = self.vaults.get(c.id as usize) {
                add(&mut eggs[w], &eggs_in(v.iter()));
            }
        }
        for bag in &self.bags {
            let w = self.pet_who(bag.owner);
            add(&mut eggs[w], &eggs_in(bag.items.iter()));
        }
        for (id, slots) in self.exchange.offers.iter().enumerate() {
            let w = self.pet_who(id as u32);
            for o in slots.iter().filter(|o| o.code != 0) {
                if let Some(r) = egg_code_rarity(o.code) {
                    eggs[w][r as usize] += o.held_items() as u64;
                }
            }
        }
        (eggs, pets)
    }

    /// Eggs and pets held against the ledger: what exists must be what was minted less what
    /// was burned, rarity by rarity. A failure means an egg or a pet was made or lost on a path
    /// the telemetry does not see.
    pub fn pet_audit(&self) -> Result<(), String> {
        let (eggs, pets) = self.egg_stock();
        let l = &self.ledger.eggs;
        for r in 0..RARITIES {
            let held: u64 = eggs.iter().map(|e| e[r]).sum();
            let expect = l.eggs_minted[r] as i64 - l.eggs_burned[r] as i64;
            if held as i64 != expect {
                return Err(format!("{} eggs: held {held} != ledger {expect}", crate::pet::RARITY_NAMES[r]));
            }
            let held: u64 = pets.iter().map(|p| p[r]).sum();
            let expect = l.pets_minted[r] as i64 - l.pets_burned[r] as i64;
            if held as i64 != expect {
                return Err(format!("{} pets: held {held} != ledger {expect}", crate::pet::RARITY_NAMES[r]));
            }
        }
        Ok(())
    }

    /// The lines for `economy.tsv` with this module's columns appended (`PetEcon::extend_lines`).
    pub fn economy_lines(&self, lead: &str) -> String {
        let base = self.econ.lines(lead, self.gear_held(), self.gear_where());
        self.pet_econ.extend_lines(&base, lead, &self.egg_stock())
    }
}
