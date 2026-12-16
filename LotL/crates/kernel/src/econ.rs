//! Economy telemetry by character mode (Austin's directive of 2026-12-14, section 7): what
//! the players of each mode made, spent, lost and did, counted as it happens. It restricts
//! nothing and decides nothing: Austin reads it to balance prices and drop rates by hand.
//!
//! Only real play is counted. Residents are left out, and so is every character marked as a
//! tester (`Character.tester`: it has had god mode on or taken something from the admin free
//! shop), from that moment on and for good.
//!
//! Counters run from when the world started; the server writes them to `economy.tsv` every
//! ten minutes with the time, so rates per hour are differences between lines.

use super::*;

pub const PERMADEATH: usize = 0;
pub const SOFTCORE: usize = 1;
pub const MODE_NAMES: [&str; 2] = ["permadeath", "softcore"];

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Counts {
    /// Seconds players of this mode were online, and levels they gained in them.
    pub played_secs: u64,
    pub levels: u64,
    pub kills: u64,
    /// Gold that came into being for them (daily gold, pouches, mission and pass gold, gold
    /// packs) and gold that left the game through them (shop, fees, tax, upgrades, coins lost
    /// to a softcore death).
    pub gold_made: i64,
    pub gold_removed: i64,
    /// Gear dropped for them, and how much of it was rare (T7 and above, untiered, set).
    pub gear_dropped: u64,
    pub rare_dropped: u64,
    /// Things destroyed by a softcore death or left behind by a permadeath, and things used
    /// up at a crafting station or the anvil.
    pub lost_to_death: u64,
    pub used_in_crafting: u64,
    pub deaths: u64,
    /// Dungeons cleared, and the seconds each stood open before it was (summed).
    pub clears: u64,
    pub clear_secs: u64,
    /// Market trades their offers started: units and gold.
    pub market_units: u64,
    pub market_gold: i64,
    /// Ore, coal and fish taken from veins and fishing spots.
    pub gathered: u64,
    /// The part of `gold_made` the login calendar paid (it pays outside `World::step`).
    pub calendar_gold: i64,
    /// Item lifecycle (P121 §37, ECON-012): pack items used up by using them (potions,
    /// elixirs, food, pouches, plans; an egg moved to the basket is not), worn gear destroyed
    /// in a loot bag that expired or was pushed out unopened, and gear listed on the Market
    /// with its rarity or enchantments wiped (`town::plain`).
    pub consumed: u64,
    pub destroyed: u64,
    pub normalized: u64,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Econ {
    pub by: [Counts; 2],
    /// Gold and items made by the admin tools (stability pass, 2026-12-14): in the ledger, never
    /// in a mode's counters. The receiver is a tester from then on.
    pub admin_gold: i64,
    pub admin_items: u64,
}

pub const COLUMNS: [&str; 24] = [
    "mode", "played_secs", "levels", "kills", "gold_made", "gold_removed", "gear_dropped", "rare_dropped", "lost_to_death", "used_in_crafting", "deaths", "clears", "clear_secs", "market_units", "market_gold", "gathered", "gear_held", "calendar_gold",
    // ECON-012 (appended): where the players' gear is now (worn or carried, in the bank, held
    // by the Market for their sell offers), then the lifecycle counters.
    "held_carried", "held_bank", "held_escrow", "consumed", "destroyed", "normalized",
];

impl Econ {
    /// One line per mode, tab-separated, in `COLUMNS` order after whatever `lead` is, then an
    /// `admin` line (admin gold as `gold_made`, admin items as `gear_dropped`, the rest 0).
    /// `held` is the item supply now (`World::gear_held`), `at` where it is (`World::gear_where`:
    /// carried, bank, Market escrow).
    pub fn lines(&self, lead: &str, held: [u64; 2], at: [[u64; 3]; 2]) -> String {
        let mut out = String::new();
        for (m, c) in self.by.iter().enumerate() {
            out += &format!(
                "{lead}{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                MODE_NAMES[m], c.played_secs, c.levels, c.kills, c.gold_made, c.gold_removed, c.gear_dropped, c.rare_dropped, c.lost_to_death, c.used_in_crafting, c.deaths, c.clears, c.clear_secs, c.market_units, c.market_gold, c.gathered, held[m], c.calendar_gold,
                at[m][0], at[m][1], at[m][2], c.consumed, c.destroyed, c.normalized
            );
        }
        out += &format!("{lead}admin\t0\t0\t0\t{}\t0\t{}\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\n", self.admin_gold, self.admin_items);
        out
    }
}

impl World {
    /// The counters `id` counts toward: its mode's for a player, the residents' own
    /// (`watch.rs`, S48: never a mode's) for a resident, none for a tester.
    pub(super) fn econ_of(&mut self, id: u32) -> Option<&mut Counts> {
        let c = self.chars.get(id as usize)?;
        if c.kind == Kind::Resident {
            return Some(&mut self.watch.residents);
        }
        if c.tester {
            return None;
        }
        Some(&mut self.econ.by[c.soft as usize])
    }

    /// Admin gold into `id`'s bank: in the ledger, counted as admin gold, and the receiver is a
    /// tester from now on (finding 3 of the economy audit).
    pub fn admin_gold(&mut self, id: u32, n: i64) {
        let Some(c) = self.chars.get_mut(id as usize) else { return };
        let n = n.clamp(0, i64::MAX - c.bank.max(0));
        c.bank += n;
        c.tester = true;
        self.ledger.gold_minted += n;
        self.econ.admin_gold += n;
        self.exchange.rev[id as usize] += 1;
    }

    /// Mark `id` as a tester: nothing it does counts in the economy's statistics again.
    pub fn mark_tester(&mut self, id: u32) {
        if let Some(c) = self.chars.get_mut(id as usize) {
            c.tester = true;
        }
    }

    /// The item supply by mode: pieces of gear worn, carried and banked by its players'
    /// characters in this world now (testers left out).
    pub fn gear_held(&self) -> [u64; 2] {
        let mut out = [0; 2];
        for c in self.chars.iter().filter(|c| c.kind == Kind::Visitor && !c.tester) {
            let gear = |g: &&Gear| item::item(**g).is_some_and(|it| it.slot <= item::RING);
            out[c.soft as usize] += (c.equip.iter().filter(gear).count() + c.pack.iter().filter(gear).count() + self.vaults[c.id as usize].iter().filter(gear).count()) as u64;
        }
        out
    }

    /// Where the players' worn gear is now, by mode: worn or carried, in the bank, and held by
    /// the Market for their sell offers (ECON-012). The first two sum to `gear_held`.
    pub fn gear_where(&self) -> [[u64; 3]; 2] {
        let gear = |g: &Gear| item::item(*g).is_some_and(|it| it.slot <= item::RING);
        let mut out = [[0; 3]; 2];
        for c in self.chars.iter().filter(|c| c.kind == Kind::Visitor && !c.tester) {
            let m = &mut out[c.soft as usize];
            m[0] += (c.equip.iter().filter(|g| gear(g)).count() + c.pack.iter().filter(|g| gear(g)).count()) as u64;
            m[1] += self.vaults[c.id as usize].iter().filter(|g| gear(g)).count() as u64;
            m[2] += self.exchange.offers.get(c.id as usize).map_or(0, |os| os.iter().filter(|o| o.code != 0 && !o.buy && gear(&o.code)).map(|o| o.held_items() as u64).sum());
        }
        out
    }

    /// How many sell offers `id` has standing (ECON-012: did an offer go up).
    pub(super) fn live_sells(&self, id: u32) -> usize {
        self.exchange.offers.get(id as usize).map_or(0, |os| os.iter().filter(|o| o.code != 0 && !o.buy).count())
    }

    /// Bag `i` is about to go unopened (expired, or pushed out by a newer one): its worn gear
    /// is destroyed, counted for its owner (ECON-012).
    pub(super) fn bag_gear_destroyed(&mut self, i: usize) {
        let (owner, n) = (self.bags[i].owner, self.bags[i].items.iter().filter(|&&g| item::item(g).is_some_and(|it| it.slot <= item::RING)).count() as u64);
        if n > 0 {
            if let Some(e) = self.econ_of(owner) {
                e.destroyed += n;
            }
        }
    }

    /// Once a second: time played, by mode.
    pub(super) fn econ_step(&mut self) {
        if self.tick % TICK_HZ != 0 {
            return;
        }
        for i in 0..self.chars.len() {
            let c = &self.chars[i];
            if c.online && c.kind == Kind::Visitor && !c.tester {
                self.econ.by[c.soft as usize].played_secs += 1;
            }
        }
    }
}
