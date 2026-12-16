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
    /// CD-05 (continuation directive 2026-12-16 §5): dungeon clear coin rolls (`--dungeon-coins`)
    /// for players of this mode: rolls made, stacks won, their gold before the mode's currency
    /// multiplier, and the gold Table B expects for those rolls (chance x mean stack, summed by
    /// each roll's danger). Won against expected checks the issuance against the table whatever
    /// the mix of dangers played; the minted gold is `mint_dungeon_coins` in currency.tsv.
    pub coin_rolls: u64,
    pub coin_stacks: u64,
    pub coin_gold: i64,
    pub coin_expected: i64,
    /// SB-06 (Austin 2026-12-16 22:19 UTC §6): the same four by the dungeon's danger (index
    /// danger, 0 unused): rolls, stacks won, gold won, gold expected. Written to
    /// coins-by-danger.tsv (`Econ::coin_danger_lines`).
    pub coin_by_danger: [[i64; 4]; 21],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Econ {
    pub by: [Counts; 2],
    /// Gold and items made by the admin tools (stability pass, 2026-12-14): in the ledger, never
    /// in a mode's counters. The receiver is a tester from then on.
    pub admin_gold: i64,
    pub admin_items: u64,
    /// Currency accounting (P121 §36, ECON-011): every gold the ledger mints or burns, by why,
    /// all characters (residents and testers too), from the world's start. The mint flows sum to
    /// `ledger.gold_minted` and the burn flows to `ledger.gold_burned` (tested), so nothing is
    /// left uncounted.
    pub flow: [i64; FLOWS.len()],
}

/// The currency flows (`Econ::flow`), minted first (`MINTS` of them), then burned.
pub const FLOWS: [&str; 26] = [
    // Minted: new gold.
    "mint_start_gold", "mint_restored", "mint_escrow_restored", "mint_insurance_refund", "mint_daily_login", "mint_calendar", "mint_missions",
    "mint_pass_free", "mint_pass_premium", "mint_pouch", "mint_dungeon_coins", "mint_gold_packs", "mint_admin",
    // Burned: gold out of the game (or out of this world: evict and restore move it to another).
    "burn_restored", "burn_escrow_evicted", "burn_start_gold_back", "burn_death_coins", "burn_bag_coins", "burn_market_tax", "burn_shop",
    "burn_upgrade", "burn_bank_expansion", "burn_pass_purchase", "burn_pet_fees", "burn_station_fees", "burn_other",
];
pub const MINTS: usize = 13;
pub const F_START: usize = 0;
pub const F_RESTORED: usize = 1;
pub const F_ESCROW_RESTORED: usize = 2;
pub const F_INSURANCE: usize = 3;
pub const F_DAILY: usize = 4;
pub const F_CALENDAR: usize = 5;
pub const F_MISSIONS: usize = 6;
pub const F_PASS_FREE: usize = 7;
pub const F_PASS_PREMIUM: usize = 8;
pub const F_POUCH: usize = 9;
pub const F_DUNGEON_COINS: usize = 10;
pub const F_GOLD_PACKS: usize = 11;
pub const F_ADMIN: usize = 12;
pub const B_RESTORED: usize = 13;
pub const B_ESCROW_EVICTED: usize = 14;
pub const B_START_BACK: usize = 15;
pub const B_DEATH: usize = 16;
pub const B_BAGS: usize = 17;
pub const B_TAX: usize = 18;
pub const B_SHOP: usize = 19;
pub const B_UPGRADE: usize = 20;
pub const B_BANK: usize = 21;
pub const B_PASS: usize = 22;
pub const B_PETS: usize = 23;
pub const B_STATIONS: usize = 24;
pub const B_OTHER: usize = 25;

/// Where the gold is now (ECON-011, P121 §36), after the flows on a `currency.tsv` line.
pub const HOLDINGS: [&str; 22] = [
    "human_carried", "human_bank", "human_escrow", "human_active", "resident_carried", "resident_bank", "resident_escrow", "tester_held", "on_ground", "supply", "unreconciled",
    // ECON-014 (P121 §39): the players' (not testers') wealth distribution in gold (carried, bank
    // and escrow per character), the share the richest 1% and 10% hold, the Gini coefficient in
    // per-mille, and the rare gear they hold (T7+, Untiered, set pieces: worn, carried, banked).
    "wealth_players", "wealth_p25", "wealth_median", "wealth_p75", "wealth_p90", "wealth_p99", "wealth_max", "top1_share_permille", "top10_share_permille", "gini_permille", "rare_held",
];

/// The wealth columns of `HOLDINGS` from players' gold (any order): count, p25, median, p75,
/// p90, p99, max, the top 1% and top 10% shares and the Gini coefficient (both per-mille).
pub fn wealth_stats(mut w: Vec<i64>) -> [i64; 10] {
    if w.is_empty() {
        return [0; 10];
    }
    w.sort_unstable();
    let n = w.len();
    let at = |q: usize| w[((n - 1) * q / 100).min(n - 1)];
    let total: i128 = w.iter().map(|&x| x.max(0) as i128).sum();
    let top = |k: usize| -> i64 {
        if total == 0 {
            return 0;
        }
        let k = k.max(1).min(n);
        (w[n - k..].iter().map(|&x| x.max(0) as i128).sum::<i128>() * 1000 / total) as i64
    };
    // Gini = sum_i (2i - n - 1) x_i / (n * sum x), x sorted ascending, i from 1.
    let gini = if total == 0 { 0 } else { (w.iter().enumerate().map(|(i, &x)| (2 * (i as i128 + 1) - n as i128 - 1) * x.max(0) as i128).sum::<i128>() * 1000 / (n as i128 * total)) as i64 };
    [n as i64, at(25), at(50), at(75), at(90), at(99), w[n - 1], top(n.div_ceil(100)), top(n.div_ceil(10)), gini]
}

impl Default for Econ {
    fn default() -> Econ {
        Econ { by: [Counts::default(); 2], admin_gold: 0, admin_items: 0, flow: [0; FLOWS.len()] }
    }
}

pub const COLUMNS: [&str; 28] = [
    "mode", "played_secs", "levels", "kills", "gold_made", "gold_removed", "gear_dropped", "rare_dropped", "lost_to_death", "used_in_crafting", "deaths", "clears", "clear_secs", "market_units", "market_gold", "gathered", "gear_held", "calendar_gold",
    // ECON-012 (appended): where the players' gear is now (worn or carried, in the bank, held
    // by the Market for their sell offers), then the lifecycle counters.
    "held_carried", "held_bank", "held_escrow", "consumed", "destroyed", "normalized",
    // CD-05 (appended): dungeon clear coin rolls.
    "coin_rolls", "coin_stacks", "coin_gold", "coin_expected",
];

/// SB-06: the columns of coins-by-danger.tsv after the time columns.
pub const COIN_DANGER_COLUMNS: [&str; 6] = ["mode", "danger", "rolls", "stacks", "gold_won", "gold_expected"];

impl Econ {
    /// SB-06: one line per mode and danger that has rolled since the world started, in
    /// `COIN_DANGER_COLUMNS` order after `lead` (running totals, like economy.tsv).
    pub fn coin_danger_lines(&self, lead: &str) -> String {
        let mut out = String::new();
        for (m, c) in self.by.iter().enumerate() {
            for (d, r) in c.coin_by_danger.iter().enumerate().filter(|(_, r)| r[0] > 0) {
                out += &format!("{lead}{}\t{d}\t{}\t{}\t{}\t{}\n", MODE_NAMES[m], r[0], r[1], r[2], r[3]);
            }
        }
        out
    }

    /// One line per mode, tab-separated, in `COLUMNS` order after whatever `lead` is, then an
    /// `admin` line (admin gold as `gold_made`, admin items as `gear_dropped`, the rest 0).
    /// `held` is the item supply now (`World::gear_held`), `at` where it is (`World::gear_where`:
    /// carried, bank, Market escrow).
    pub fn lines(&self, lead: &str, held: [u64; 2], at: [[u64; 3]; 2]) -> String {
        let mut out = String::new();
        for (m, c) in self.by.iter().enumerate() {
            out += &format!(
                "{lead}{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
                MODE_NAMES[m], c.played_secs, c.levels, c.kills, c.gold_made, c.gold_removed, c.gear_dropped, c.rare_dropped, c.lost_to_death, c.used_in_crafting, c.deaths, c.clears, c.clear_secs, c.market_units, c.market_gold, c.gathered, held[m], c.calendar_gold,
                at[m][0], at[m][1], at[m][2], c.consumed, c.destroyed, c.normalized, c.coin_rolls, c.coin_stacks, c.coin_gold, c.coin_expected
            );
        }
        out += &format!("{lead}admin\t0\t0\t0\t{}\t0\t{}\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\t0\n", self.admin_gold, self.admin_items);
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
        self.econ.flow[F_ADMIN] += n;
        self.econ.admin_gold += n;
        self.exchange.rev[id as usize] += 1;
    }

    /// New gold for `who`, minted for reason `f` (`FLOWS`).
    pub(super) fn mint_gold(&mut self, f: usize, n: i64) {
        self.ledger.gold_minted += n;
        self.econ.flow[f] += n;
    }

    /// Gold out of the game, burned for reason `f` (`FLOWS`).
    pub(super) fn burn_gold(&mut self, f: usize, n: i64) {
        self.ledger.gold_burned += n;
        self.econ.flow[f] += n;
    }

    /// One `currency.tsv` line (ECON-011, P121 §36): `lead`, the flows from the world's start
    /// (`FLOWS`), then where the gold is now (`HOLDINGS`). Humans are players' characters that
    /// are not testers; `human_active` is the part of theirs held by characters online now or
    /// within `active_secs`; residents' gold is sequestered (they never buy); `supply` is
    /// minted minus burned and `unreconciled` is supply minus everything held (0 unless a bug).
    pub fn currency_line(&self, lead: &str, active_secs: u64) -> String {
        let mut h = [0i64; HOLDINGS.len()];
        let active_ticks = active_secs as i64 * TICK_HZ as i64;
        let mut wealth = Vec::new();
        let mut rare = 0i64;
        let is_rare = |g: &Gear| *g != 0 && matches!(crate::loot::loot_category(*g, false), Some(tn::M_RARE | tn::M_UT | tn::M_SET));
        for c in &self.chars {
            let escrow = self.exchange.offers.get(c.id as usize).map_or(0, |s| s.iter().fold(0i64, |a, o| a.saturating_add(o.held_gold()))) + self.market.escrow_gold_of(c.id);
            let (carried, bank) = (c.pack_coins(), c.bank);
            let k = match (c.kind, c.tester) {
                (Kind::Resident, _) => 4,
                (_, true) => {
                    h[7] += carried + bank + escrow;
                    continue;
                }
                _ => 0,
            };
            h[k] += carried;
            h[k + 1] += bank;
            h[k + 2] += escrow;
            if k == 0 && c.kind == Kind::Visitor {
                wealth.push(carried + bank + escrow);
                rare += (c.equip.iter().filter(|g| is_rare(g)).count() + c.pack.iter().filter(|g| is_rare(g)).count() + self.vaults.get(c.id as usize).map_or(0, |v| v.iter().filter(|g| is_rare(g)).count())) as i64;
            }
            let away = self.away_since.get(c.id as usize).copied().unwrap_or(0);
            if k == 0 && (c.online || (self.tick as i64 - away) <= active_ticks) {
                h[3] += carried + bank + escrow;
            }
        }
        h[8] = self.bags.iter().map(bag_coins).sum();
        h[9] = self.money_supply();
        let held = h[0] + h[1] + h[2] + h[4] + h[5] + h[6] + h[7] + h[8];
        h[10] = h[9] - held;
        h[11..21].copy_from_slice(&wealth_stats(wealth));
        h[21] = rare;
        let mut out = lead.to_string();
        for v in self.econ.flow.iter().chain(h.iter()) {
            out += &format!("{v}\t");
        }
        out.pop();
        out.push('\n');
        out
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
