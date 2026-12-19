//! S59 candidate progression switches (Austin's amendment P121-A §3, §4 and §6, 2026-12-16):
//! danger-dependent rarity for ordinary equipment, a per-resource gathering scale, and forge
//! upgrades paid in refined bars. **Every value here is a candidate, not approved.** Each
//! switch is off by default (`EconConfig::LIVE`), and with all of them off the game is today's,
//! byte for byte (`kernel/tests/econ_progression.rs` pins it against main 6a56d85).
//!
//! Server flags (test servers only): `--rarity-candidate`, `--gather-candidate`,
//! `--upgrade-candidate`; since S61 (Austin's 2026-12-16 answer) also `--rarity-b`,
//! `--recipe-candidate`, `--scrap-candidate` (and `--egg-formula-d`, `pet.rs`). Measurements: `docs/economy-progression-2026-12-16.md`.

use crate::item;

/// Rarity, Common to Divine, in parts per million.
pub type Ppm = [u32; 5];

/// Draw a rarity (0 Common .. 4 Divine) from a parts-per-million row with roll `r`.
pub fn pick_ppm(p: &Ppm, r: u64) -> u8 {
    let x = crate::rng::below(r, 1_000_000);
    let mut acc = 0;
    for (i, &v) in p.iter().enumerate() {
        acc += v;
        if x < acc {
            return i as u8;
        }
    }
    4
}

/// An absolute rarity table for ordinary equipment (a monster that is not a boss, realm or
/// dungeon), by encounter danger 1-20, conditional on a piece dropping at all.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RarityTable {
    pub id: &'static str,
    pub rows: [Ppm; 20],
}

impl RarityTable {
    /// The row of danger `danger` (clamped to 1-20).
    pub const fn row(&self, danger: u8) -> Ppm {
        let d = if danger == 0 { 1 } else if danger > 20 { 20 } else { danger };
        self.rows[d as usize - 1]
    }
}

const fn two(p: Ppm) -> [Ppm; 2] {
    [p, p]
}

/// Austin's §3 table, as written (85% / 13% / 1.95% / 0.049% / 0.001% at danger 1-2, ...,
/// 35% / 38% / 23.2% / 3.5% / 0.3% at danger 20). Every row sums to 1,000,000.
pub const RARITY_P121A: RarityTable = RarityTable {
    id: "p121a",
    rows: {
        let b: [[Ppm; 2]; 9] = [
            two([850_000, 130_000, 19_500, 490, 10]),
            two([800_000, 170_000, 29_000, 980, 20]),
            two([750_000, 200_000, 48_000, 1_950, 50]),
            two([700_000, 230_000, 66_500, 3_400, 100]),
            two([650_000, 260_000, 84_500, 5_300, 200]),
            two([600_000, 280_000, 112_000, 7_700, 300]),
            two([550_000, 300_000, 138_000, 11_500, 500]),
            two([500_000, 320_000, 162_000, 17_200, 800]),
            two([450_000, 340_000, 185_000, 23_800, 1_200]),
        ];
        let mut rows = [[0; 5]; 20];
        let mut i = 0;
        while i < 9 {
            rows[2 * i] = b[i][0];
            rows[2 * i + 1] = b[i][1];
            i += 1;
        }
        rows[18] = [400_000, 360_000, 210_000, 28_000, 2_000];
        rows[19] = [350_000, 380_000, 232_000, 35_000, 3_000];
        rows
    },
};

// ---- Rarity B (Austin approved the B structure 2026-12-16; numbers still candidates) -----------
//
// Austin, 2026-12-16 (answer on register LOOT-005): "approve b, divines/legendarys should be
// really rare, some people should be able to go days or weeks without receiving one for a
// divine maybe even a full month never seeing one drop obviously also influenced by
// tier/difficulty/drop rate boost". B = ordinary monsters by danger AND bosses by danger (a
// boss rolls the ordinary row `B_BOSS_LEAD` dangers up). Uncommon and Rare are §3's; Legendary
// and Divine are far rarer than §3, rising geometrically with danger (Legendary 50 to 700 ppm,
// Divine 1 to 100 ppm of pieces, danger 1 to 20; continued past 20 for bosses). Sized so that
// at danger 20 a fresh character (700 kills/h) waits ~19 h on average for a Legendary and
// ~130 h for a Divine, an endgame one (2,600 kills/h) ~5 h and ~35 h (p90 ~80 h, about a
// month of evenings); lower danger far longer. Luck boosts shorten it by their x1.545.
// Measured: `econ_progression.rs` `measure_rarity_b`.

/// A boss rolls the ordinary B row this many dangers up.
pub const B_BOSS_LEAD: u8 = 4;

/// Rarity B for ordinary equipment, danger 1-20 (Common, Uncommon, Rare, Legendary, Divine ppm).
pub const RARITY_B: RarityTable = RarityTable {
    id: "b",
    rows: [
        [850_449, 130_000, 19_500, 50, 1],
        [850_442, 130_000, 19_500, 57, 1],
        [800_932, 170_000, 29_000, 66, 2],
        [800_922, 170_000, 29_000, 76, 2],
        [751_910, 200_000, 48_000, 87, 3],
        [751_897, 200_000, 48_000, 100, 3],
        [703_381, 230_000, 66_500, 115, 4],
        [703_363, 230_000, 66_500, 132, 5],
        [655_341, 260_000, 84_500, 152, 7],
        [655_316, 260_000, 84_500, 175, 9],
        [607_788, 280_000, 112_000, 201, 11],
        [607_756, 280_000, 112_000, 230, 14],
        [561_717, 300_000, 138_000, 265, 18],
        [561_673, 300_000, 138_000, 304, 23],
        [517_620, 320_000, 162_000, 350, 30],
        [517_560, 320_000, 162_000, 402, 38],
        [474_491, 340_000, 185_000, 461, 48],
        [474_408, 340_000, 185_000, 530, 62],
        [429_313, 360_000, 210_000, 609, 78],
        [387_200, 380_000, 232_000, 700, 100],
    ],
};

/// Rarity B for a boss's equipment by the boss's danger 1-20: the ordinary row
/// `B_BOSS_LEAD` dangers up, continued past 20 on the same Legendary and Divine curves.
pub const RARITY_B_BOSS: RarityTable = RarityTable {
    id: "b-boss",
    rows: [
        [751_910, 200_000, 48_000, 87, 3],
        [751_897, 200_000, 48_000, 100, 3],
        [703_381, 230_000, 66_500, 115, 4],
        [703_363, 230_000, 66_500, 132, 5],
        [655_341, 260_000, 84_500, 152, 7],
        [655_316, 260_000, 84_500, 175, 9],
        [607_788, 280_000, 112_000, 201, 11],
        [607_756, 280_000, 112_000, 230, 14],
        [561_717, 300_000, 138_000, 265, 18],
        [561_673, 300_000, 138_000, 304, 23],
        [517_620, 320_000, 162_000, 350, 30],
        [517_560, 320_000, 162_000, 402, 38],
        [474_491, 340_000, 185_000, 461, 48],
        [474_408, 340_000, 185_000, 530, 62],
        [429_313, 360_000, 210_000, 609, 78],
        [387_200, 380_000, 232_000, 700, 100],
        [387_069, 380_000, 232_000, 804, 127],
        [386_914, 380_000, 232_000, 924, 162],
        [386_731, 380_000, 232_000, 1_062, 207],
        [386_516, 380_000, 232_000, 1_220, 264],
    ],
};

/// The live ordinary and boss rarity distributions written as parts per million (exact from
/// `loot::Q_ORDINARY` [40, 35, 25, 2] and `loot::Q_BOSS` [70, 50, 35, 6], chained), for tables
/// and tools. The game rolls the chain itself; these are its exact outcome.
pub fn chain_ppm(q: crate::loot::Quality) -> Ppm {
    let mut out = [0u32; 5];
    let mut reach = 1_000_000u64; // ppm reaching rarity `least`
    let least = q.least.min(4) as usize;
    for i in least..5 {
        let up = if i < 4 { q.odds[i] as u64 } else { 0 };
        let stay = reach * (100 - up.min(100)) / 100;
        out[i] = stay as u32;
        reach -= stay;
    }
    out[4] += reach as u32;
    out
}

// ---- Gathering ------------------------------------------------------------------------------

/// The S59 gathering candidate: percent of each node kind's yield (`gather::KINDS`: copper,
/// iron, silver, gold, cobalt, crimsonite, riftstone, coal, fishing), applied to the working's
/// count before the character mode and the worn Prospector yield, with the fraction rolled
/// for. Chosen from the measured live route rates so an advanced miner (Prospector 2 pieces)
/// lands inside Austin's §4 target band per metal. Coal follows the metals it is burnt with;
/// fishing is unchanged (report only).
pub const GATHER_P121A: [u32; crate::gather::KINDS] = [19, 20, 21, 21, 20, 20, 18, 16, 100];

/// The S59 gathering candidate's working time in seconds by node kind (live: 3 for every
/// kind, `gather::GATHER_SECS`): longer for the better metals, so the miner's time, not only
/// the count, is the investment. Fishing unchanged.
pub const GATHER_SECS_P121A: [u32; crate::gather::KINDS] = [20, 22, 24, 26, 28, 32, 36, 24, 3];

/// Austin's §4 targets, ore an active hour (low, high), by metal.
pub const ORE_TARGETS: [(u32, u32); item::METALS] = [(450, 500), (425, 475), (400, 450), (375, 425), (350, 400), (275, 350), (200, 300)];

// ---- Forge upgrades in bars -----------------------------------------------------------------

/// The bar (ingot) metal a forge upgrade of an item of `item_tier` takes under the candidate:
/// copper to T2, iron T3, silver T4, gold T5, cobalt T6, crimsonite T7-T8, riftsteel T9 and up
/// (the workbench's ingot ladder, `workshop::bench_ingots`).
pub const fn upgrade_metal(item_tier: u8) -> u8 {
    match item_tier {
        0..=2 => 0,
        3 => 1,
        4 => 2,
        5 => 3,
        6 => 4,
        7 | 8 => 5,
        _ => 6,
    }
}

/// Austin's §6 shape (10 / 30 / 120 / 350 bars from Common to Divine), as shares of 510.
pub const UPGRADE_SHAPE: [u32; 4] = [10, 30, 120, 350];

/// The candidate's total bars and essence, Common to Divine, by item tier T0-T10 (Untiered and
/// anything above T10 as T10, to be set one by one), sized to Austin's §6 hours for the player
/// who pays them: T0 2 h, T1 2.5, T2 3, T3 3.5 (T1-T3 2-4 h), T4 5, T5 6, T6 7 (4-8 h), T7 10,
/// T8 13 (8-15 h), T9 20 (15-25 h), T10 37.5 (25-50 h). 60% of the hours are bars (self-farmed
/// at the candidate's advanced gathering rate of the tier's metal, `CANDIDATE_ORE_H`, two ore a
/// bar and a coal a bar from cobalt up) and 40% essence (Austin 2026-12-16: essence is a real
/// time cost, "15 essence is like a couple drops"), at the essence income of the payer
/// (`payer_essence_h`). `upgrade_hours` gives the hours; a test holds them in the bands and
/// the essence share at a third or more.
pub const UPGRADE_TOTAL_BARS: [u32; 11] = [292, 364, 437, 470, 645, 720, 483, 628, 817, 1_081, 2_027];
pub const UPGRADE_TOTAL_ESSENCE: [u32; 11] = [62, 77, 92, 108, 154, 218, 353, 588, 874, 1_512, 3_150];

/// The player who pays for a tier's gear (forge, bench, blueprint): fresh, 700 kills an hour,
/// at the ring where that tier drops (rings 5-20; below ring 5 essence hardly drops, 0-8% a
/// kill, so the floor is ring 5). Its essence comes one a kill at the ring's chance
/// (`loot::MATERIALS`): ring 5 77 an hour, ring 10 133, ring 20 210.
pub const PAYER_RING: [u8; 11] = [5, 5, 5, 5, 5, 6, 9, 12, 15, 18, 20];
pub const PAYER_KILLS_H: u32 = 700;
/// The endgame kill rate the measurements also report (S42 back-to-back farming).
pub const ENDGAME_KILLS_H: u32 = 2_600;

/// Essence an active hour at `ring` and `kills_h` kills an hour.
pub fn essence_h(ring: u8, kills_h: u32) -> f64 {
    kills_h as f64 * crate::loot::MATERIALS[(ring.clamp(1, 20) - 1) as usize].2 as f64 / 100.0
}

/// The payer's essence an hour for gear of `item_tier`.
pub fn payer_essence_h(item_tier: u8) -> f64 {
    essence_h(PAYER_RING[(item_tier as usize).min(10)], PAYER_KILLS_H)
}

/// Self-farmed hours of one bar of `metal` at the candidate gathering rate (ore and coal).
pub fn bar_hours(metal: u8) -> f64 {
    let m = (metal as usize).min(item::METALS - 1);
    crate::workshop::SMELT_ORE as f64 / CANDIDATE_ORE_H[m] as f64 + crate::workshop::smelt_coal(m as u8) as f64 / CANDIDATE_ORE_H[item::METALS] as f64
}

/// Ore an active hour for the advanced miner (Prospector 2 pieces) with `--gather-candidate`,
/// measured by `econ_progression.rs` `measure_gathering` (2026-12-16): copper .. riftstone, coal.
pub const CANDIDATE_ORE_H: [u32; item::METALS + 1] = [486, 448, 430, 400, 368, 318, 255, 307];

/// The same miner, live (no candidate): iron ore an hour is what the live forge burns.
pub const LIVE_ORE_H: [u32; item::METALS + 1] = [8_387, 6_741, 6_621, 6_107, 6_326, 6_177, 5_444, 5_043];

/// Self-farmed hours for the candidate's whole Common-to-Divine upgrade of an `item_tier`
/// piece: its bars' ore and coal at `CANDIDATE_ORE_H` (essence, a kill material, apart).
pub fn upgrade_hours(item_tier: u8) -> f64 {
    let bars: u32 = (1..=4).map(|to| upgrade_bars(item_tier, to)).sum();
    let ess: u32 = (1..=4).map(|to| upgrade_essence(item_tier, to)).sum();
    bars as f64 * bar_hours(upgrade_metal(item_tier)) + ess as f64 / payer_essence_h(item_tier)
}

/// The live forge's Common-to-Divine hours for the same piece: `workshop::forge_ore` iron ore
/// at the live advanced iron rate.
pub fn live_upgrade_hours(item_tier: u8) -> f64 {
    (1..=4).map(|to| crate::workshop::forge_ore(item_tier, to)).sum::<u32>() as f64 / LIVE_ORE_H[1] as f64
}

/// Bars of `upgrade_metal(item_tier)` to raise an item to rarity `to` (1-4) under the
/// candidate: the tier's total split by `UPGRADE_SHAPE`, rounded.
pub fn upgrade_bars(item_tier: u8, to: u8) -> u32 {
    let total = UPGRADE_TOTAL_BARS[(item_tier as usize).min(10)];
    let step = UPGRADE_SHAPE[(to.clamp(1, 4) - 1) as usize];
    (total * step + 255) / 510
}

/// No forge step or bench recipe asks for less essence than this: a handful of drops is not a
/// cost (Austin 2026-12-16, "15 essence is like a couple drops").
pub const ESSENCE_MIN: u32 = 20;

/// Essence beside the bars: the tier's `UPGRADE_TOTAL_ESSENCE` split by `UPGRADE_SHAPE`, at
/// least `ESSENCE_MIN`.
pub fn upgrade_essence(item_tier: u8, to: u8) -> u32 {
    let total = UPGRADE_TOTAL_ESSENCE[(item_tier as usize).min(10)];
    let step = UPGRADE_SHAPE[(to.clamp(1, 4) - 1) as usize];
    ((total * step + 255) / 510).max(ESSENCE_MIN)
}

// ---- Recipes and scrap by tier (Austin 2026-12-16; candidates, off) --------------------------
//
// Austin, 2026-12-16: "crafting recipes should be relative to the rarity/tier/difficulty
// everything currently costs practically nothing and resources are extremely easy to get an
// abundance of. scrapping items for example should give far less and be based on the actual
// items craft recipe". `--recipe-candidate`: the workbench, station upgrades and blueprints
// cost bars of the tier's metal and more kill materials; `--scrap-candidate`: scrapping gives
// back `SCRAP_PCT_CANDIDATE` of the item's own recipe (its blueprint for an Untiered piece
// that has one, else its bench recipe) and of the forge path its rarity took. Every number is
// Claude's candidate for Austin's review.

/// The bench under the candidate: a Common piece costs this percent of the tier's whole
/// Common-to-Divine bars and essence, so it keeps the upgrade's 60/40 split of hours between
/// bars and essence (T1 about half an hour of inputs, T6 an hour, T10 5.6 hours).
pub const BENCH_PCT: u32 = 15;

/// The workbench under `--recipe-candidate`: bars of the tier's metal and essence, no herb and
/// no Iron Ore (Austin 2026-12-16: "crafting cost still says iron ore instead of ingots").
pub fn bench_cost(item_tier: u8) -> (crate::workshop::Cost, (u8, u32)) {
    let t = (item_tier as usize).min(10);
    let bars = (UPGRADE_TOTAL_BARS[t] * BENCH_PCT / 100).max(5);
    let ess = (UPGRADE_TOTAL_ESSENCE[t] * BENCH_PCT / 100).max(ESSENCE_MIN);
    ([0, 0, ess], (upgrade_metal(item_tier), bars))
}

/// Station tier upgrades under `--recipe-candidate` (Austin 2026-12-16: "upgrading tier should
/// just cost a shit ton of essence ... it should take dedication"): essence and bars only.
/// Tier 2 is paid by a character at ring 5 (77 essence an hour fresh): 1,000 essence is 13 h,
/// 600 iron bars 2.7 h, 15.7 h in all. Tier 3 (the forge's Divine, the bench's T5-T10) at ring
/// 10 (133 an hour fresh): 4,000 essence 30 h, 1,500 gold bars 7.5 h, 37.6 h. Plus the timer.
pub const STATION_ESSENCE: [u32; 2] = [1_000, 4_000];
pub const STATION_BARS: [(u8, u32); 2] = [(1, 600), (3, 1_500)];
/// The ring each station tier's payer plays (essence income).
pub const STATION_PAYER_RING: [u8; 2] = [5, 10];

pub fn station_upgrade_cost(_station: u8, to: u8) -> (crate::workshop::Cost, (u8, u32)) {
    let k = (to >= 3) as usize;
    ([0, 0, STATION_ESSENCE[k]], STATION_BARS[k])
}

/// Blueprints (Untiered pieces) under `--recipe-candidate`: ingots x5 of the row, and essence
/// for at least 40% of the hours (payer at ring 20, `payer_essence_h(10)`), never less than
/// x10 of the row.
pub const BLUEPRINT_INGOTS_X: u32 = 5;
pub const BLUEPRINT_ESSENCE_X: u32 = 10;

pub fn blueprint_cost(bp: &crate::workshop::Blueprint) -> (u32, u32) {
    let ingots = bp.ingots as u32 * BLUEPRINT_INGOTS_X;
    let bar_h = ingots as f64 * bar_hours(bp.metal);
    let ess = (bar_h * 2.0 / 3.0 * payer_essence_h(10)).ceil() as u32;
    (ingots, ess.max(bp.essence as u32 * BLUEPRINT_ESSENCE_X))
}

/// Gathering tools under `--recipe-candidate`: no Iron Ore. The first pickaxe and rod take
/// 20 herb (ring 1 drops herb on 12% of kills; essence not at all); every other tool 25 bars a
/// tier of its own metal (the live ingot metal) and 40 essence a tier.
pub fn tool_cost(kind: u8, tier: u8) -> (crate::workshop::Cost, Option<(u8, u32)>) {
    let (_, ingots) = crate::workshop::tool_cost(kind, tier);
    if tier == 0 { ([20, 0, 0], None) } else { ([0, 0, 40 * tier as u32], ingots.map(|(m, _)| (m, 25 * tier as u32))) }
}

/// `--kill-ore-candidate`: kills drop Iron Ore this percent as often as live (ring 5 15% a kill
/// becomes 3%), and bosses' big material stacks keep this percent of their ore. Live, an
/// endgame character (2,600 kills an hour) picks up 210-390 iron ore an hour from kills alone,
/// next to the 425-475 an hour iron mining band; with this, 42-78.
pub const KILL_ORE_PCT: u32 = 20;

/// Scrapping under `--scrap-candidate` gives back this percent of the item's recipe (live 15).
pub const SCRAP_PCT_CANDIDATE: u32 = 5;

// ---- The switches ---------------------------------------------------------------------------

/// Which S59 candidates a world runs. `LIVE`: none.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EconConfig {
    /// Ordinary equipment rarity by danger instead of `loot::Q_ORDINARY` (`--rarity-candidate`).
    pub rarity: Option<&'static RarityTable>,
    /// Gathering yield percent per node kind (`--gather-candidate`).
    pub gather_pct: Option<[u32; crate::gather::KINDS]>,
    /// Forge upgrades paid in bars and essence instead of iron ore (`--upgrade-candidate`).
    pub upgrade_bars: bool,
    /// Boss equipment rarity by danger instead of `loot::Q_BOSS` (`--rarity-b`, with `rarity`
    /// set to `RARITY_B`).
    pub boss_rarity: Option<&'static RarityTable>,
    /// Bench, station upgrades and blueprints by tier (`--recipe-candidate`).
    pub recipes: bool,
    /// Scrap gives back `SCRAP_PCT_CANDIDATE` of the item's own recipe (`--scrap-candidate`).
    pub scrap: bool,
    /// Kills drop Iron Ore this percent as often, bosses' big stacks this percent as large
    /// (`--kill-ore-candidate`): kill ore otherwise rivals the mining band (GATH-002).
    pub kill_ore_pct: Option<u32>,
    /// REV-010 (`--divine-catalyst`, `CATALYST_X`; 0 off): kills and bosses drop a Divine
    /// Catalyst at this many times rarity B's Divine gear chance, and the forge's Legendary to
    /// Divine step takes one.
    pub catalyst_x: u32,
    /// REV-012 (`--abyss-finale`): the Abyss's last boss draws each player's three pieces from
    /// `FINALE_OWN` (their own piece) and `FINALE_OTHER` (the other two) instead of the chained
    /// `loot::Q_FINAL_*` odds, which give about 0.69 Legendary and 0.16 Divine a clear.
    pub finale: bool,
    /// LOOT-011/014 candidate (`--ut-exclusive`): the Untiered items the acquisition review
    /// recommends for a class (batches A, B, C, E, F: 95 items with their own dungeon rows or
    /// recipe) roll a blank when the general pool picks them, instead of dropping. Nothing is
    /// redistributed: every other item keeps its chance; the pool just drops less often.
    pub ut_exclusive: bool,
    /// REV-019 candidate (`--ut-rare`): an Untiered item's own dungeon table rows roll
    /// `UT_ROW_DIV` times less often (a named piece from 1.4-5 h of clears to tens of hours), and
    /// its blueprint uses up a copy of its own plan (a drop-only input from the same dungeon,
    /// whose rows roll `UT_PLAN_DIV` times less often), so crafting lands near dropping.
    pub ut_rare: bool,
    /// ECON-010 candidate (`--dungeon-coins`, P121 §16): kills stop dropping Gold Pouches, and
    /// the boss that clears an ordinary dungeon gives each of its looters a personal roll for a
    /// physical coin stack (`DUNGEON_COINS` by the dungeon's danger), independent of every luck
    /// bonus. Pouches already owned still open as before.
    pub dungeon_coins: bool,
    /// DR-02 (`--market-rarity`, off): a listed piece of equipment keeps its rarity, so each
    /// rarity of a design has its own Market book (`town::listing`); enchantments are still
    /// wiped. Off, the Market lists plain as before. Either way, offers saved with a rarity read
    /// back with it.
    pub market_rarity: bool,
    /// SB-01 candidate (`--ut-homes`, off; Austin 2026-12-16 22:19 UTC §1): every Untiered
    /// dungeon table row rolls at its `homes_per_1000` (world.json; Austin's acquisition-time
    /// categories) instead of `per_1000`. Rows that only exist for the candidate carry
    /// `per_1000` 0, so they never roll with it off.
    pub ut_homes: bool,
    /// SB-02 candidate (`--boss-redistribution`, off; option B+C, §2): bosses of ordinary
    /// dungeons at danger 10-20 draw Legendary and Divine `BC_BOSS_PCT` times as often, and the
    /// open world's ordinary kills at danger 10-20 `BC_OPEN_PCT` percent as often (the share
    /// taken off or added on goes to or from Common). Event bosses, the Abyss and its finale,
    /// dungeon trash, table rows and catalysts are untouched.
    pub boss_redistribution: bool,
    /// SB-03 candidate (`--forge-f1`, off; F1, §3, with Austin's D1/D3/D4 of 2026-12-17): the
    /// forge's Legendary and Divine steps take catalysts by item tier (`F1_CATALYSTS`), and
    /// catalysts drop at `CATALYST_X_F1` times their own table (`CATALYST_PPM`) instead of
    /// `CATALYST_X`, doubled at danger 10-15 (`F1_CATALYST_DANGER_PCT`).
    /// Steps always succeed; nothing is destroyed.
    pub forge_f1: bool,
    /// CLASS-001 (`--bear-daze`, off; Austin 2026-12-17 08:43 UTC approved for private testing
    /// after review): the live Bear form's claws Daze what they hit for 1 s (the `bear-daze` row
    /// of world.json `forms`, the live `bear` row plus `"inflict"`). Bosses shrug Daze off
    /// (`status::BOSS_IMMUNE`). Not an economy switch; it rides on the same server.args path.
    pub bear_daze: bool,
    /// CLASS-002 (`--inspired-dmg`, off; Austin 2026-12-17 18:12 UTC approved for private testing
    /// after review): Inspired also raises weapon damage by `INSPIRED_DMG_PCT`. Inspired is one
    /// status bit, so several Bards never stack it.
    pub inspired_dmg: bool,
    /// CLASS-001 targeted candidates (off; not the whole `druid_forms_c` rework): the Wolf form
    /// uses the `wolf-c` row (`--druid-wolf-c`), the Bear form the `bear-c` row (`--druid-bear-c`,
    /// which carries Daze itself).
    pub druid_wolf_c: bool,
    pub druid_bear_c: bool,
    /// Vanish regen candidate (`--regen-after-hurt`, off; the reviewer asked for it 2026-12-17 19:05 UTC): an
    /// ordinary monster that has lost every target heals only `REGEN_AFTER_HURT_SECS` after it
    /// last lost health, instead of at once. Bosses keep their calm wait.
    pub regen_after_hurt: bool,
    /// PC-02/PC-04 candidate (`--older-dungeon-loot`, off; Austin 2026-12-17 18:00 UTC §2, §4):
    /// the seven rebuilt older dungeons roll their `older_loot` rows (world.json; their own
    /// Untiered row, forge plan and signature row), blueprints marked `"candidate"` exist, and
    /// the Abyss's stage bosses (not its throne) give each looter the stage's rows and one piece
    /// for their class on `ABYSS_STAGE_PIECE`. Off, none of those rows, blueprints or pieces
    /// exist for the game. The finale (`finale`, `FINALE_*`) is never touched.
    pub older_dungeon_loot: bool,
    /// ECON-BASE candidate (`--fewer-drops`, off; Austin's day-zero baseline 2026-12-18): an
    /// open-world ordinary kill drops `FEWER_DROPS_OPEN_PCT` percent of today's equipment and
    /// found eggs by danger, and an ordinary kill inside a dungeon `FEWER_DROPS_DUNGEON_PCT`,
    /// while each surviving piece or egg is that much likelier to be Legendary or Divine, so
    /// Legendary and Divine per kill do not change. Bosses, elites, dungeon tables, the Abyss
    /// stages and the finale are not touched. Docs: economy-baseline-2026-12-18.md.
    pub fewer_drops: bool,
    /// D-BASE-3 candidate (`--ut-forge-categories`, off; needs `--forge-f1`; Austin 2026-12-19
    /// 00:16 UTC): an Untiered piece's Legendary and Divine steps take catalysts by its
    /// acquisition category (`UT_FORGE_BY_CATEGORY`, items.json `"ut_category"`) instead of the
    /// flat Untiered 3/10, and its forge ingots and essence are those of the category's tier.
    pub ut_forge_categories: bool,
    /// D-BASE-3 tiered option 3 (`--forge-low-steps`, off; Austin's card 2026-12-19 08:41 UTC,
    /// "Cut Common to Rare materials only"): a tiered piece's Common-to-Uncommon and
    /// Uncommon-to-Rare forge steps take `FORGE_LOW_STEP_PCT` of their ingots and essence, so
    /// they cost about what they add at the day-zero guides. Legendary and Divine steps,
    /// catalysts and Untiered pieces are unchanged.
    pub forge_low_steps: bool,
}

/// `--fewer-drops`: the percent of today's ordinary pieces and found eggs an open-world
/// ordinary kill still gives, by danger 1-20 (Austin 2026-12-18 22:18 UTC: cut where needed, not
/// early progression; most at the top, where a kill already drops twice as often and the pieces
/// are worth the most). Legendary and Divine per kill are kept (`thin_top`).
pub const FEWER_DROPS_OPEN_PCT: [u32; 20] = [60, 60, 50, 50, 40, 40, 30, 30, 25, 25, 20, 20, 17, 17, 15, 15, 15, 15, 15, 15];
/// `--fewer-drops`: the same for an ordinary kill inside a dungeon or the Abyss (its boss,
/// table rows and stage pieces are untouched). All 100 (no cut): measured with an organised
/// four, dungeons need all their trash loot to pay Austin's ~1.25x of the realm hour (REV-102).
pub const FEWER_DROPS_DUNGEON_PCT: [u32; 20] = [100; 20];

/// The percent kept at `danger` (1-20) from a `FEWER_DROPS_*_PCT` table.
pub fn fewer_drops_keep(table: &[u32; 20], danger: u8) -> u32 {
    table[(danger.clamp(1, 20) - 1) as usize]
}

/// `row` when only `keep` percent of pieces drop (`--fewer-drops`): Legendary and Divine
/// 100/`keep` times likelier (Common gives way first, Uncommon and Rare keep their share of the
/// rest), so the row still sums to a million and Legendary and Divine per kill do not change.
pub fn thin_top(row: Ppm, keep: u32) -> Ppm {
    if keep >= 100 || keep == 0 {
        return row;
    }
    let up = |p: u32, room: u64| (p as u64 * 100 / keep as u64).min(room) as u32;
    let l = up(row[3], 1_000_000);
    let d = up(row[4], 1_000_000 - l as u64);
    let rest = 1_000_000 - l - d;
    let low = row[0] as u64 + row[1] as u64 + row[2] as u64;
    if low == 0 {
        return [rest, 0, 0, l, d];
    }
    let u = (row[1] as u64 * rest as u64 / low) as u32;
    let r = (row[2] as u64 * rest as u64 / low) as u32;
    [rest - u - r, u, r, l, d]
}

/// PC-04 (`--older-dungeon-loot`): the rarity of the one piece a looter gets from the Abyss's
/// stage bosses, in stage order (the Abyssal Gate, the Halls of Cinder): Uncommon or Rare, never
/// Legendary or Divine. Those stay on the throne (`FINALE_OWN`, `FINALE_OTHER`), so a party that
/// leaves after the stages takes no jackpot with it. The Halls' row is the richer by more than
/// the Halls take longer, so going on always pays more per second than stopping (tested with
/// the measured stage times; docs/older-dungeon-rewards-2026-12-17.md).
pub const ABYSS_STAGE_PIECE: [Ppm; 2] = [[0, 900_000, 100_000, 0, 0], [0, 400_000, 600_000, 0, 0]];

/// SB-02 (`--boss-redistribution`): Legendary and Divine multipliers in percent for a boss of an
/// ordinary dungeon at danger 10-20, sized so an organised four's measured clear rate (DR-12
/// route controller and resident runs after the piercing fix, 5 min between runs; the slowest
/// dungeon at that danger), counting the trash's own unchanged loot (12 kills a clear), pays
/// 1.25x an open-world hour at the same danger after `BC_OPEN_PCT`: 1,500 kills an hour at
/// danger 10-15 (intermediate players), 2,600 at 16-20 (tools/valuation/combined.py, SB-04).
pub const BC_BOSS_PCT: [(u32, u32); 11] = [
    (430, 290), (450, 290), (500, 320), (510, 330), (460, 300), (450, 300),
    (870, 570), (880, 580), (900, 600), (940, 620), (1_360, 900),
];
/// SB-02: the open world's ordinary Legendary and Divine at danger 10-20, in percent (Austin's
/// D2, 2026-12-17: 65, not 48, so solo players are not punished at low population).
pub const BC_OPEN_PCT: u32 = 65;

/// `row` with its Legendary and Divine scaled by `l` and `d` percent; Common takes up the
/// difference so the row still sums to a million.
pub const fn scale_top(row: Ppm, l: u32, d: u32) -> Ppm {
    let nl = (row[3] as u64 * l as u64 / 100) as u32;
    let nd = (row[4] as u64 * d as u64 / 100) as u32;
    let common = row[0] + row[3] + row[4] - nl - nd;
    [common, row[1], row[2], nl, nd]
}

/// SB-02: the rarity row a boss of an ordinary dungeon (`boss`) or an open-world ordinary kill
/// (`!boss`) draws at `danger` under `--boss-redistribution`; `row` below danger 10.
pub const fn redistributed(row: Ppm, danger: u8, boss: bool) -> Ppm {
    if danger < 10 {
        return row;
    }
    let i = if danger > 20 { 10 } else { danger as usize - 10 };
    if boss {
        scale_top(row, BC_BOSS_PCT[i].0, BC_BOSS_PCT[i].1)
    } else {
        scale_top(row, BC_OPEN_PCT, BC_OPEN_PCT)
    }
}

/// ECON-010 (`--dungeon-coins`): Table B (DR-05, Austin approved 2026-12-16 17:01 UTC) by
/// dungeon danger 1-20: (chance in percent, least gold, most gold), the amount uniform between
/// them. Rare jackpot stacks: at danger 20 that is 4,418 gold expected a clear for each looter
/// before the character mode's currency multiplier (§16's old table gave 34,500).
pub const DUNGEON_COINS: [(u32, i64, i64); 20] = [
    (2, 1_000, 17_500),
    (2, 1_000, 18_000),
    (2, 1_000, 18_500),
    (2, 1_000, 19_000),
    (2, 4_000, 71_500),
    (2, 4_500, 81_500),
    (2, 4_500, 81_500),
    (2, 4_500, 81_500),
    (3, 4_500, 86_500),
    (3, 4_500, 86_500),
    (3, 4_500, 86_500),
    (3, 4_500, 86_500),
    (3, 8_500, 159_500),
    (3, 8_500, 163_000),
    (3, 8_500, 163_000),
    (3, 9_000, 169_000),
    (3, 14_000, 266_000),
    (3, 14_000, 270_000),
    (3, 14_500, 277_000),
    (3, 14_500, 280_000),
];

/// The dungeon coin row for a dungeon of `danger` (clamped to 1-20).
pub const fn dungeon_coin_row(danger: u8) -> (u32, i64, i64) {
    let d = if danger < 1 { 1 } else if danger > 20 { 20 } else { danger };
    DUNGEON_COINS[d as usize - 1]
}

/// One looter's coin stack for clearing a dungeon of `danger`, or none: a roll in 100 against
/// the row's chance, then a uniform amount (`r` is the looter's own roll).
pub fn dungeon_coins_roll(danger: u8, r: u64) -> Option<i64> {
    let (pct, lo, hi) = dungeon_coin_row(danger);
    if crate::rng::below(r, 100) >= pct {
        return None;
    }
    Some(lo + crate::rng::below(crate::rng::mix(r ^ 0xC014), (hi - lo + 1) as u32) as i64)
}

/// `--ut-rare`: Untiered table rows roll this many times less often.
pub const UT_ROW_DIV: u32 = 25;
/// `--ut-rare`: forge plan table rows roll this many times less often.
pub const UT_PLAN_DIV: u32 = 20;

/// REV-012 finale row, the player's own piece: at least Rare, Legendary 5%, Divine 0.75%.
pub const FINALE_OWN: Ppm = [0, 0, 942_500, 50_000, 7_500];
/// REV-012 finale row, each of the other two pieces: at least Uncommon, Legendary 2.5%,
/// Divine 0.375%. All three: 0.10 Legendary and 0.015 Divine a clear (one Divine in about 67
/// clears; REV-017 took it down from 0.12 / 0.018). Measured against the real clear and collapse in docs/abyss-finale-rev012-2026-12-16.md.
pub const FINALE_OTHER: Ppm = [0, 600_000, 371_250, 25_000, 3_750];

/// The finale's expected Legendary and Divine pieces per clear per player: (own, other, other).
pub fn finale_per_clear() -> (f64, f64) {
    let l = (FINALE_OWN[3] + 2 * FINALE_OTHER[3]) as f64 / 1e6;
    let d = (FINALE_OWN[4] + 2 * FINALE_OTHER[4]) as f64 / 1e6;
    (l, d)
}

/// The Divine Catalyst drops this many times as often as a Divine piece under rarity B.
pub const CATALYST_X: u32 = 10;

/// SB-03 (`--forge-f1`): catalysts drop this many times `CATALYST_PPM` instead of `CATALYST_X`.
pub const CATALYST_X_F1: u32 = 3;

/// Catalysts the forge takes to raise a piece to `to`.
pub const fn catalysts_for(to: u8) -> u32 {
    if to == item::MAX_RARITY { 1 } else { 0 }
}

/// SB-03 + Austin's D1/D4 (2026-12-17 08:43 UTC, `--forge-f1`): catalysts for the Legendary and
/// the Divine step by item tier (index = tier, `item::UT_TIER` last). T6-T7 1 and 2, T8 1 and 3,
/// T9-T10 2 and 4, Untiered 3 and 10. T0-T5 follow T6-T7 (Austin named none for them). Success
/// stays certain; lower steps take none.
pub const F1_CATALYSTS: [(u32, u32); 12] = [
    (1, 2), (1, 2), (1, 2), (1, 2), (1, 2), (1, 2), (1, 2), (1, 2), (1, 3), (2, 4), (2, 4), (3, 10),
];

/// D-BASE-3 candidate (`--ut-forge-categories`; Austin 2026-12-19 00:16 UTC, his "initial
/// candidate", provisional): by Untiered acquisition category (`itemdef::UT_CATEGORIES` order:
/// Accessible, Desirable, Rare endgame, Exceptional, Mega-rare, Mythical), the Legendary and
/// Divine step's catalysts and the item tier whose ingots and essence every forge step takes.
/// Catalysts are Austin's numbers. The material tiers are Claude's, so that no step costs
/// several times what it adds at the day-zero valuations (tools/valuation/forge_ut.py,
/// docs/forge-categories-2026-12-19.md): today every Untiered pays T10 amounts, which alone
/// exceed what an Accessible or Desirable piece gains. An Untiered row without a category keeps
/// the flat F1 Untiered rule.
pub const UT_FORGE_BY_CATEGORY: [(u8, u32, u32); 6] = [(5, 0, 0), (8, 0, 1), (9, 0, 1), (10, 1, 1), (10, 1, 3), (10, 3, 10)];

/// `--forge-low-steps`: percent of a tiered piece's forge ingots and essence (by item tier
/// T0-T10) that the steps to Uncommon and Rare take (at least 1 ingot; essence keeps
/// `ESSENCE_MIN`). Fitted by tools/valuation/forge_ut.py to about 0.9x the value each step adds
/// at the day-zero guides (today 2.5-24x). T0-T3 stay above 1x: Austin's 20-essence minimum
/// alone is more than those steps add.
pub const FORGE_LOW_STEP_PCT: [u32; 11] = [15, 25, 25, 30, 10, 9, 4, 7, 10, 12, 7];

/// Catalysts the F1 forge takes to raise a piece of `tier` to `to`.
pub const fn catalysts_for_f1(tier: u8, to: u8) -> u32 {
    let (l, d) = F1_CATALYSTS[if (tier as usize) < F1_CATALYSTS.len() { tier as usize } else { F1_CATALYSTS.len() - 1 }];
    match to {
        3 => l,
        4 => d,
        _ => 0,
    }
}

/// Austin's D3 (2026-12-17): under `--forge-f1` the catalyst drops this many percent as often as
/// `CATALYST_X_F1` x `CATALYST_PPM` gives, by danger 1-20: doubled at 10-15 so an intermediate
/// player can forge on his own; 16-20 unchanged.
pub const F1_CATALYST_DANGER_PCT: [u32; 20] = [100, 100, 100, 100, 100, 100, 100, 100, 100, 200, 200, 200, 200, 200, 200, 100, 100, 100, 100, 100];

/// The catalyst's own drop table by danger 1-20, in ppm of a gear drop (ordinary) and of a boss
/// piece (boss): today's rarity B Divine shares, written out so that a later change to gear
/// rarity (`--boss-redistribution`, a new table) never moves forging (Austin 2026-12-16 §3).
pub const CATALYST_PPM: [[u32; 2]; 20] = {
    let mut t = [[0u32; 2]; 20];
    let mut d = 0;
    while d < 20 {
        t[d] = [RARITY_B.rows[d][4], RARITY_B_BOSS.rows[d][4]];
        d += 1;
    }
    t
};

/// One kill's chance of a Divine Catalyst, in parts per 10^10: the gear chance (per 10,000)
/// times `CATALYST_PPM` times `x`; a boss's 1.5 pieces on the boss column.
pub fn catalyst_chance(danger: u8, boss: bool, gear_per_10000: u32, x: u32) -> u64 {
    let row = CATALYST_PPM[(danger.clamp(1, 20) - 1) as usize];
    if boss {
        row[1] as u64 * 15 / 10 * 10_000 * x as u64
    } else {
        gear_per_10000 as u64 * row[0] as u64 * x as u64
    }
}

/// `--inspired-dmg`: how much harder an Inspired character's weapon hits (percent).
pub const INSPIRED_DMG_PCT: i32 = 20;

impl EconConfig {
    /// How much harder an Inspired character's weapon hits (percent): `INSPIRED_DMG_PCT` under
    /// `--inspired-dmg`, else the dev knob `tune::INSPIRED_DMG` (`knob`). The kernel's rule and
    /// the Ballad's tooltip both read it (GPL-05).
    pub fn inspired_pct(&self, knob: i32) -> i32 {
        if self.inspired_dmg {
            INSPIRED_DMG_PCT
        } else {
            knob
        }
    }
}

/// `--regen-after-hurt`: seconds an ordinary monster must go unhurt before it heals.
pub const REGEN_AFTER_HURT_SECS: u32 = 8;

impl EconConfig {
    pub const LIVE: EconConfig = EconConfig { rarity: None, gather_pct: None, upgrade_bars: false, boss_rarity: None, recipes: false, scrap: false, kill_ore_pct: None, catalyst_x: 0, finale: false, ut_exclusive: false, ut_rare: false, dungeon_coins: false, market_rarity: false, ut_homes: false, boss_redistribution: false, forge_f1: false, bear_daze: false, inspired_dmg: false, druid_wolf_c: false, druid_bear_c: false, regen_after_hurt: false, older_dungeon_loot: false, fewer_drops: false, ut_forge_categories: false, forge_low_steps: false };
    pub const ALL: EconConfig = EconConfig { rarity: Some(&RARITY_P121A), gather_pct: Some(GATHER_P121A), upgrade_bars: true, boss_rarity: None, recipes: false, scrap: false, kill_ore_pct: None, catalyst_x: 0, finale: false, ut_exclusive: false, ut_rare: false, dungeon_coins: false, market_rarity: false, ut_homes: false, boss_redistribution: false, forge_f1: false, bear_daze: false, inspired_dmg: false, druid_wolf_c: false, druid_bear_c: false, regen_after_hurt: false, older_dungeon_loot: false, fewer_drops: false, ut_forge_categories: false, forge_low_steps: false };
    /// Everything Austin's 2026-12-16 answer asks for: rarity B, gathering, bars, recipes, scrap.
    pub const B_ALL: EconConfig = EconConfig { rarity: Some(&RARITY_B), gather_pct: Some(GATHER_P121A), upgrade_bars: true, boss_rarity: Some(&RARITY_B_BOSS), recipes: true, scrap: true, kill_ore_pct: Some(KILL_ORE_PCT), catalyst_x: 0, finale: false, ut_exclusive: false, ut_rare: false, dungeon_coins: false, market_rarity: false, ut_homes: false, boss_redistribution: false, forge_f1: false, bear_daze: false, inspired_dmg: false, druid_wolf_c: false, druid_bear_c: false, regen_after_hurt: false, older_dungeon_loot: false, fewer_drops: false, ut_forge_categories: false, forge_low_steps: false };
    /// What the private server runs since REV-010 if the reviewer switches the catalyst on.
    pub const B_CAT: EconConfig = EconConfig { catalyst_x: CATALYST_X, ..EconConfig::B_ALL };

    pub fn is_live(&self) -> bool {
        *self == Self::LIVE
    }

    /// From server arguments: `--rarity-candidate`, `--gather-candidate`, `--upgrade-candidate`.
    pub fn from_args(args: &[String]) -> EconConfig {
        let on = |f: &str| args.iter().any(|a| a == f);
        let b = on("--rarity-b");
        EconConfig {
            rarity: if b { Some(&RARITY_B) } else { on("--rarity-candidate").then_some(&RARITY_P121A) },
            gather_pct: on("--gather-candidate").then_some(GATHER_P121A),
            upgrade_bars: on("--upgrade-candidate"),
            boss_rarity: b.then_some(&RARITY_B_BOSS),
            recipes: on("--recipe-candidate"),
            scrap: on("--scrap-candidate"),
            kill_ore_pct: on("--kill-ore-candidate").then_some(KILL_ORE_PCT),
            catalyst_x: match (on("--divine-catalyst"), on("--forge-f1")) {
                (true, true) => CATALYST_X_F1,
                (true, false) => CATALYST_X,
                _ => 0,
            },
            finale: on("--abyss-finale"),
            ut_exclusive: on("--ut-exclusive"),
            ut_rare: on("--ut-rare"),
            dungeon_coins: on("--dungeon-coins"),
            market_rarity: on("--market-rarity"),
            ut_homes: on("--ut-homes"),
            boss_redistribution: on("--boss-redistribution"),
            forge_f1: on("--forge-f1") && on("--divine-catalyst"),
            bear_daze: on("--bear-daze"),
            inspired_dmg: on("--inspired-dmg"),
            druid_wolf_c: on("--druid-wolf-c"),
            druid_bear_c: on("--druid-bear-c"),
            regen_after_hurt: on("--regen-after-hurt"),
            older_dungeon_loot: on("--older-dungeon-loot"),
            fewer_drops: on("--fewer-drops"),
            forge_low_steps: on("--forge-low-steps"),
            ut_forge_categories: on("--ut-forge-categories") && on("--forge-f1") && on("--divine-catalyst"),
        }
    }

    pub fn describe(&self) -> String {
        let mut v = Vec::new();
        if let Some(t) = self.rarity {
            v.push(format!("rarity table {}", t.id));
        }
        if self.gather_pct.is_some() {
            v.push("gathering scale p121a".to_string());
        }
        if self.upgrade_bars {
            v.push("forge upgrades in bars".to_string());
        }
        if let Some(t) = self.boss_rarity {
            v.push(format!("boss rarity {}", t.id));
        }
        if self.recipes {
            v.push("recipes by tier".to_string());
        }
        if self.scrap {
            v.push(format!("scrap {}% of the recipe", SCRAP_PCT_CANDIDATE));
        }
        if let Some(p) = self.kill_ore_pct {
            v.push(format!("kill ore {p}%"));
        }
        if self.catalyst_x > 0 {
            v.push(format!("divine catalyst x{}", self.catalyst_x));
        }
        if self.finale {
            v.push("abyss finale row".to_string());
        }
        if self.ut_exclusive {
            v.push("untiered exclusives off the general pool".to_string());
        }
        if self.ut_rare {
            v.push(format!("untiered rows /{UT_ROW_DIV}, plan rows /{UT_PLAN_DIV}, blueprints use up their plan"));
        }
        if self.dungeon_coins {
            v.push("dungeon clear coin stacks instead of kill gold pouches".to_string());
        }
        if self.market_rarity {
            v.push("Market keeps rarity on listings".to_string());
        }
        if self.ut_homes {
            v.push("untiered home rows by acquisition category".to_string());
        }
        if self.boss_redistribution {
            v.push(format!("danger 10-20 boss rarity up, open world {BC_OPEN_PCT}%"));
        }
        if self.forge_f1 {
            v.push(format!("forge F1: catalysts by tier (T6-7 1/2, T8 1/3, T9-10 2/4, Untiered 3/10), catalysts x{CATALYST_X_F1} (x2 at danger 10-15)"));
        }
        if self.forge_low_steps {
            v.push("tiered forge steps to Uncommon and Rare at a fraction of their materials".to_string());
        }
        if self.ut_forge_categories {
            v.push("Untiered forge by acquisition category (catalysts 0/0, 0/1, 0/1, 1/1, 1/3, 3/10; T5/T8/T9/T10 materials)".to_string());
        }
        if self.bear_daze {
            v.push("Bear form claws Daze 1 s".to_string());
        }
        if self.inspired_dmg {
            v.push(format!("Inspired weapon damage +{INSPIRED_DMG_PCT}%"));
        }
        if self.druid_wolf_c {
            v.push("Druid Wolf form: wolf-c row".to_string());
        }
        if self.druid_bear_c {
            v.push("Druid Bear form: bear-c row".to_string());
        }
        if self.regen_after_hurt {
            v.push(format!("monsters heal only {REGEN_AFTER_HURT_SECS} s after last hurt"));
        }
        if self.older_dungeon_loot {
            v.push("older dungeon loot rows, their forge plans and Abyss stage rewards".to_string());
        }
        if self.fewer_drops {
            v.push("ordinary pieces and found eggs cut by danger in the open world (60% kept at danger 1 to 15% from 15), Legendary/Divine per kill kept".to_string());
        }
        if v.is_empty() { "live".to_string() } else { v.join(", ") }
    }

    // ---- What things cost under this configuration (one place for the kernel and the client) --

    /// The crafting switches as one byte for the client (`S_WORKSHOP`, appended after the
    /// stations; an old server sends none and the client reads it as live): bit 0 forge in
    /// bars, bit 1 recipes by tier, bit 2 scrap from the recipe, bit 3 the Divine catalyst.
    /// Bit 7 (protocol 137): `--older-dungeon-loot`, so the Plans tab lists its blueprints.
    pub fn craft_bits(&self) -> u8 {
        self.upgrade_bars as u8 | (self.recipes as u8) << 1 | (self.scrap as u8) << 2 | ((self.catalyst_x > 0) as u8) << 3 | (self.ut_rare as u8) << 4 | (self.market_rarity as u8) << 5 | (self.forge_f1 as u8) << 6 | (self.older_dungeon_loot as u8) << 7
    }

    /// The second crafting byte (`S_WORKSHOP`, after the Pet Sitter byte; an older server sends
    /// none and the client reads it as 0): bit 0 `--ut-forge-categories`, bit 1 `--forge-low-steps`,
    /// bit 2 `--inspired-dmg` (GPL-05: the Ballad's tooltip; an older client ignores the bit).
    pub fn craft_bits2(&self) -> u8 {
        self.ut_forge_categories as u8 | (self.forge_low_steps as u8) << 1 | (self.inspired_dmg as u8) << 2
    }

    /// `from_craft_bits` with the second byte too.
    pub fn from_craft_bytes(b: u8, b2: Option<u8>) -> EconConfig {
        let c = EconConfig::from_craft_bits(b);
        let b2 = b2.unwrap_or(0);
        EconConfig { ut_forge_categories: c.forge_f1 && b2 & 1 != 0, forge_low_steps: b2 & 2 != 0, inspired_dmg: b2 & 4 != 0, ..c }
    }

    /// The other side of `craft_bits`: a configuration with only those switches (the client
    /// shows costs; it never rolls loot or gathers).
    pub fn from_craft_bits(b: u8) -> EconConfig {
        EconConfig { upgrade_bars: b & 1 != 0, recipes: b & 2 != 0, scrap: b & 4 != 0, catalyst_x: if b & 8 != 0 { CATALYST_X } else { 0 }, ut_rare: b & 16 != 0, market_rarity: b & 32 != 0, forge_f1: b & 64 != 0 && b & 8 != 0, older_dungeon_loot: b & 128 != 0, ..EconConfig::LIVE }
    }

    /// The forge's next rarity for `g` with a forge of `tier`: the rarity it goes to, kill
    /// materials (herb, ore, essence) and bars, or why not.
    pub fn forge_cost(&self, g: crate::item::Gear, tier: u8) -> Result<(u8, crate::workshop::Cost, Option<(u8, u32)>), &'static str> {
        let (to, ore) = crate::workshop::forge_plan(g, tier)?;
        if self.upgrade_bars {
            let it = item::item(g).ok_or("Wear something to work on it")?;
            let (b, e) = self.forge_amounts(&it, to);
            Ok((to, [0, 0, e], Some((upgrade_metal(self.forge_tier(&it)), b))))
        } else {
            Ok((to, [0, ore, 0], None))
        }
    }

    /// Is this blueprint part of the game? A row marked `"candidate"` (world.json) only under
    /// `--older-dungeon-loot`: off, it cannot be forged, is not listed and sets no scrap.
    pub fn blueprint_on(&self, bp: &crate::workshop::Blueprint) -> bool {
        !bp.candidate || self.older_dungeon_loot
    }

    /// Does a blueprint use up a copy of its plan (`--ut-rare`)?
    pub fn blueprint_takes_plan(&self) -> bool {
        self.ut_rare
    }

    /// The thousandths a table row rolls on: 1,000 live; with `--ut-rare`, `UT_ROW_DIV` x 1,000
    /// for an Untiered item and `UT_PLAN_DIV` x 1,000 for a forge plan (`World::roll_loot`, the
    /// drop calculator).
    pub fn table_scale(&self, row_item: crate::item::DefId) -> u64 {
        if !self.ut_rare {
            return 1000;
        }
        match item::item(item::def_gear(row_item)) {
            Some(it) if it.untiered() => 1000 * UT_ROW_DIV as u64,
            Some(it) if it.slot == item::PLAN => 1000 * UT_PLAN_DIV as u64,
            _ => 1000,
        }
    }

    /// The catalyst multiplier at `danger`: `catalyst_x`, doubled at danger 10-15 under F1 (D3).
    pub fn catalyst_x_at(&self, danger: u8) -> u32 {
        if self.forge_f1 {
            self.catalyst_x * F1_CATALYST_DANGER_PCT[(danger.clamp(1, 20) - 1) as usize] / 100
        } else {
            self.catalyst_x
        }
    }

    /// The acquisition category the forge prices `it` by: an Untiered piece's, under
    /// `--ut-forge-categories` (None otherwise, and for a row without one).
    pub fn ut_category(&self, it: &item::Item) -> Option<u8> {
        if self.ut_forge_categories && it.untiered() {
            crate::itemdef::ut_category_of(it.design()).filter(|&c| (c as usize) < UT_FORGE_BY_CATEGORY.len())
        } else {
            None
        }
    }

    /// The item tier whose forge ingots and essence `it` takes: its own, or under
    /// `--ut-forge-categories` its Untiered category's (`UT_FORGE_BY_CATEGORY`).
    pub fn forge_tier(&self, it: &item::Item) -> u8 {
        self.ut_category(it).map_or(it.tier, |c| UT_FORGE_BY_CATEGORY[c as usize].0)
    }

    /// The forge ingots and essence of the step to `to` on `it` (the bars candidate): its forge
    /// tier's amounts, cut for a tiered piece's low steps under `--forge-low-steps`.
    pub fn forge_amounts(&self, it: &item::Item, to: u8) -> (u32, u32) {
        let t = self.forge_tier(it);
        let (b, e) = (upgrade_bars(t, to), upgrade_essence(t, to));
        if self.forge_low_steps && !it.untiered() && to <= 2 {
            let p = FORGE_LOW_STEP_PCT[(t as usize).min(10)];
            (((b * p + 50) / 100).max(1), ((e * p + 50) / 100).max(ESSENCE_MIN))
        } else {
            (b, e)
        }
    }

    /// Divine Catalysts the forge's next step on `g` takes (`--divine-catalyst`).
    pub fn forge_catalysts(&self, g: crate::item::Gear) -> u32 {
        match item::item(g) {
            Some(it) if self.catalyst_x > 0 && it.slot <= item::RING => {
                let to = it.mods.rarity + 1;
                match self.ut_category(&it) {
                    Some(c) => {
                        let (_, l, d) = UT_FORGE_BY_CATEGORY[c as usize];
                        match to {
                            3 => l,
                            4 => d,
                            _ => 0,
                        }
                    }
                    None if self.forge_f1 => catalysts_for_f1(it.tier, to),
                    None => catalysts_for(to),
                }
            }
            _ => 0,
        }
    }

    /// The workbench recipe for a piece of `item_tier`.
    pub fn bench(&self, item_tier: u8) -> (crate::workshop::Cost, Option<(u8, u32)>) {
        if self.recipes {
            let (m, b) = bench_cost(item_tier);
            (m, Some(b))
        } else {
            (crate::workshop::bench_cost(item_tier), crate::workshop::bench_ingots(item_tier))
        }
    }

    /// Taking `station` up to tier `to`.
    pub fn station(&self, station: u8, to: u8) -> (crate::workshop::Cost, Option<(u8, u32)>) {
        if self.recipes {
            let (m, b) = station_upgrade_cost(station, to);
            (m, Some(b))
        } else {
            (crate::workshop::upgrade_cost(station, to), None)
        }
    }

    /// A blueprint's ingots and essence.
    pub fn blueprint(&self, bp: &crate::workshop::Blueprint) -> (u32, u32) {
        if self.recipes {
            blueprint_cost(bp)
        } else {
            (bp.ingots as u32, bp.essence as u32)
        }
    }

    /// A gathering tool (pickaxe or rod) of `tier`.
    pub fn tool(&self, kind: u8, tier: u8) -> (crate::workshop::Cost, Option<(u8, u32)>) {
        if self.recipes { tool_cost(kind, tier) } else { crate::workshop::tool_cost(kind, tier) }
    }

    /// What `g` took to make (S61): kill materials, its making's bars (its blueprint if it is
    /// an Untiered piece with one, else its workbench recipe) and its forge path's bars.
    pub fn recipe_of(&self, g: crate::item::Gear, blueprints: &[crate::workshop::Blueprint]) -> Option<(crate::workshop::Cost, Option<(u8, u32)>, Option<(u8, u32)>)> {
        let it = item::item(g).filter(|it| it.slot <= item::RING)?;
        let def = item::def_id(g);
        let (mut m, made_bars) = if let Some(bp) = blueprints.iter().find(|b| b.def == def && self.blueprint_on(b)) {
            let (ing, ess) = self.blueprint(bp);
            ([0, 0, ess], Some((bp.metal, ing)))
        } else {
            self.bench(it.tier)
        };
        let forge_bars = if self.upgrade_bars {
            let ft = self.forge_tier(&it);
            let n: u32 = (1..=it.mods.rarity).map(|to| self.forge_amounts(&it, to).0).sum();
            m[2] += (1..=it.mods.rarity).map(|to| self.forge_amounts(&it, to).1).sum::<u32>();
            (n > 0).then_some((upgrade_metal(ft), n))
        } else {
            m[1] += (1..=it.mods.rarity).map(|r| crate::workshop::forge_ore(it.tier, r)).sum::<u32>();
            None
        };
        Some((m, made_bars, forge_bars))
    }

    /// What scrapping `g` gives back: kill materials and up to two kinds of bars (one kind when
    /// both are the same metal). None for anything but gear.
    pub fn scrap_back(&self, g: crate::item::Gear, blueprints: &[crate::workshop::Blueprint]) -> Option<(crate::workshop::Cost, [Option<(u8, u32)>; 2])> {
        let mut back = crate::workshop::scrap_yield(g)?;
        let it = item::item(g)?;
        // UPG-006: the candidate recipes have no herb or ore, so the live scrap (a share of the
        // old herb-and-ore recipe) would make them from nothing; with them, scrap follows the
        // recipe too.
        if self.scrap || self.recipes {
            let (mut m, mut b1, b2) = self.recipe_of(g, blueprints)?;
            // `--forge-low-steps`: a tiered piece's workbench share counts at the low steps'
            // percent, as its forge share already does, so scrapping a plain Common-Rare piece
            // never hands back more than it is worth (at the day-zero guides it gave 1-11x).
            let def = item::def_id(g);
            if self.forge_low_steps && !it.untiered() && !blueprints.iter().any(|b| b.def == def && self.blueprint_on(b)) {
                let p = FORGE_LOW_STEP_PCT[(it.tier as usize).min(10)];
                let (mb, bb) = self.bench(it.tier);
                for i in 0..m.len() {
                    m[i] = m[i] - mb[i] + mb[i] * p / 100;
                }
                b1 = bb.map(|(k, n)| (k, n * p / 100));
            }
            let pct = |n: u32| n * SCRAP_PCT_CANDIDATE / 100;
            let mut bars = [b1.map(|(k, n)| (k, pct(n))).filter(|b| b.1 > 0), b2.map(|(k, n)| (k, pct(n))).filter(|b| b.1 > 0)];
            if let [Some(a), Some(b)] = bars {
                if a.0 == b.0 {
                    bars = [Some((a.0, a.1 + b.1)), None];
                }
            }
            Some((m.map(pct), bars))
        } else if self.upgrade_bars {
            // S59: the forge's share comes back as bars, not as iron ore.
            let pct = |n: u32| (n * crate::workshop::SCRAP_PCT + 50) / 100;
            back[1] = pct(crate::workshop::bench_cost(it.tier)[1]).max(1);
            let ft = self.forge_tier(&it);
            let n = pct((1..=it.mods.rarity).map(|to| self.forge_amounts(&it, to).0).sum());
            Some((back, [(n > 0).then_some((upgrade_metal(ft), n)), None]))
        } else {
            Some((back, [None, None]))
        }
    }

    /// The flags that select this configuration, for a world server's children.
    pub const FLAGS: [&'static str; 25] = ["--rarity-candidate", "--gather-candidate", "--upgrade-candidate", "--rarity-b", "--recipe-candidate", "--scrap-candidate", "--kill-ore-candidate", "--divine-catalyst", "--abyss-finale", "--ut-exclusive", "--ut-rare", "--dungeon-coins", "--market-rarity", "--ut-homes", "--boss-redistribution", "--forge-f1", "--bear-daze", "--inspired-dmg", "--druid-wolf-c", "--druid-bear-c", "--regen-after-hurt", "--older-dungeon-loot", "--fewer-drops", "--ut-forge-categories", "--forge-low-steps"];
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn class_candidate_flags_parse_and_are_forwarded() {
        let a = |v: &[&str]| EconConfig::from_args(&v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        let c = a(&["--inspired-dmg", "--druid-wolf-c"]);
        assert!(c.inspired_dmg && c.druid_wolf_c && !c.druid_bear_c && !c.bear_daze);
        assert!(!a(&[]).inspired_dmg && !EconConfig::LIVE.druid_bear_c);
        for f in ["--inspired-dmg", "--druid-wolf-c", "--druid-bear-c", "--regen-after-hurt"] {
            assert!(EconConfig::FLAGS.contains(&f), "{f} reaches child worlds");
        }
        assert_eq!(INSPIRED_DMG_PCT, 20);
    }

    #[test]
    fn rows_sum_to_a_million_and_rarity_climbs_with_danger() {
        for d in 1..=20u8 {
            let r = RARITY_P121A.row(d);
            assert_eq!(r.iter().sum::<u32>(), 1_000_000, "danger {d}");
            if d > 1 {
                let p = RARITY_P121A.row(d - 1);
                assert!(r[3] >= p[3] && r[4] >= p[4] && r[0] <= p[0], "danger {d}");
            }
        }
    }

    #[test]
    fn rarity_b_rows_sum_climb_and_bosses_lead() {
        for d in 1..=20u8 {
            for t in [&RARITY_B, &RARITY_B_BOSS] {
                assert_eq!(t.row(d).iter().sum::<u32>(), 1_000_000, "{} danger {d}", t.id);
            }
            if d > 1 {
                let (r, p) = (RARITY_B.row(d), RARITY_B.row(d - 1));
                assert!(r[3] > p[3] && r[4] >= p[4], "danger {d}");
            }
            if d + B_BOSS_LEAD <= 20 {
                assert_eq!(RARITY_B_BOSS.row(d), RARITY_B.row(d + B_BOSS_LEAD));
            }
            // Far rarer than the §3 table at every danger.
            assert!(RARITY_B.row(d)[3] * 4 < RARITY_P121A.row(d)[3] && RARITY_B.row(d)[4] < RARITY_P121A.row(d)[4], "danger {d}");
        }
        // Danger 20, endgame 2,600 kills/h at 11% gear: a Divine takes ~35 active hours.
        let per_h = 2_600.0 * 0.11 * RARITY_B.row(20)[4] as f64 / 1e6;
        assert!((25.0..50.0).contains(&(1.0 / per_h)), "{:.1} h", 1.0 / per_h);
    }

    /// GPL-05: `--inspired-dmg` reaches the client in the second crafting byte, and the
    /// Ballad's text and the kernel read the same number.
    #[test]
    fn inspired_damage_rides_the_second_craft_byte() {
        let on = EconConfig { inspired_dmg: true, ..EconConfig::LIVE };
        assert_eq!(on.craft_bits2(), 4);
        assert!(EconConfig::from_craft_bytes(0, Some(on.craft_bits2())).inspired_dmg);
        assert!(!EconConfig::from_craft_bytes(0, None).inspired_dmg);
        assert_eq!(on.inspired_pct(0), INSPIRED_DMG_PCT);
        assert_eq!(EconConfig::LIVE.inspired_pct(7), 7);
        let ballad = &crate::class::class(crate::class::BARD).ability;
        assert_eq!(crate::class::ability_text(ballad, 0), ballad.what);
        assert!(!ballad.what.contains("enabled"));
        assert!(crate::class::ability_text(ballad, 20).ends_with("and hit 20% harder"));
    }

    #[test]
    fn craft_bits_round_trip_and_live_is_zero() {
        assert_eq!(EconConfig::LIVE.craft_bits(), 0);
        assert_eq!(EconConfig::from_craft_bits(0), EconConfig::LIVE);
        for b in 0..8u8 {
            assert_eq!(EconConfig::from_craft_bits(b).craft_bits(), b);
        }
        let all = EconConfig::from_craft_bits(EconConfig::B_ALL.craft_bits());
        assert!(all.upgrade_bars && all.recipes && all.scrap);
    }

    #[test]
    fn live_chains_as_ppm() {
        assert_eq!(chain_ppm(crate::loot::Q_ORDINARY), [600_000, 260_000, 105_000, 34_300, 700]);
        assert_eq!(chain_ppm(crate::loot::Q_BOSS), [300_000, 350_000, 227_500, 115_150, 7_350]);
        assert_eq!(chain_ppm(crate::loot::Q_ORDINARY).iter().sum::<u32>(), 1_000_000);
    }

    #[test]
    fn upgrade_hours_are_in_austins_bands() {
        let bands = [(1.5, 4.0), (2.0, 4.0), (2.0, 4.0), (2.0, 4.0), (4.0, 8.0), (4.0, 8.0), (4.0, 8.0), (8.0, 15.0), (8.0, 15.0), (15.0, 25.0), (25.0, 50.0)];
        for t in 0..=10u8 {
            let h = upgrade_hours(t);
            let (lo, hi) = bands[t as usize];
            assert!(h >= lo && h <= hi, "T{t}: {h:.1} h outside {lo}-{hi}");
            assert!(live_upgrade_hours(t) < 1.0, "live T{t} is under an hour of mining");
            // Essence is at least a third of the hours (REVIEW-CHARTER §3.4).
            let ess: u32 = (1..=4).map(|to| upgrade_essence(t, to)).sum();
            assert!(ess as f64 / payer_essence_h(t) >= h / 3.0, "T{t}: essence share");
            // The bench: bars and essence only, essence a third or more of its hours.
            let (m, (metal, bars)) = bench_cost(t);
            assert_eq!((m[0], m[1]), (0, 0), "T{t}: no herb or Iron Ore on the bench");
            let bench_h = bars as f64 * bar_hours(metal) + m[2] as f64 / payer_essence_h(t);
            assert!(m[2] as f64 / payer_essence_h(t) >= bench_h / 3.0, "T{t}: bench essence share");
        }
        // Station tiers: no ore, 10+ h for tier 2 and 30+ h for tier 3 for their payer.
        for to in [2u8, 3] {
            let (m, (metal, bars)) = station_upgrade_cost(0, to);
            assert_eq!((m[0], m[1]), (0, 0));
            let ess_h = m[2] as f64 / essence_h(STATION_PAYER_RING[(to - 2) as usize], PAYER_KILLS_H);
            let h = ess_h + bars as f64 * bar_hours(metal);
            assert!(h >= if to == 2 { 10.0 } else { 30.0 } && ess_h >= h / 3.0, "station tier {to}: {h:.1} h");
        }
        for t in 0..4u8 {
            assert_eq!(tool_cost(crate::item::PICKAXE, t).0[1], 0, "no Iron Ore on tools");
        }
    }

    #[test]
    fn pick_ppm_matches_its_row() {
        let row = RARITY_P121A.row(20);
        let mut n = [0u32; 5];
        for i in 0..1_000_000u64 {
            n[pick_ppm(&row, crate::rng::mix(i)) as usize] += 1;
        }
        for k in 0..5 {
            let diff = (n[k] as i64 - row[k] as i64).abs();
            assert!(diff < 2_000 + row[k] as i64 / 50, "rarity {k}: {} vs {}", n[k], row[k]);
        }
    }
}
