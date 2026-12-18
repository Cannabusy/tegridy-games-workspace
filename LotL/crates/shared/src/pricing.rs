//! Pricing layers (Austin's Economy Architecture directive, 2026-12-15, "Pricing architecture"
//! and "Item valuation"; Register 3 S48).
//!
//! The game has several different prices, and before this module they were one number
//! (`town::default_price`) used for everything. Each layer now has its own function, so one
//! can change without moving another:
//!
//! | Layer | Function | What it is for |
//! |---|---|---|
//! | Base value | `base_value` | a plain (Common, unenchanted) piece's stock worth: `items.json` `value`, else the code's tables |
//! | Initial guide price | `initial_guide` | where the Market's guide starts and drifts back to: an `items.json` `guide`, else the stock worth |
//! | NPC purchase price | `npc_purchase_price` | what the Pocket Dim shop asks (`town::shop_cost`) |
//! | NPC sell value | `npc_sell_value` | what an NPC pays a player: none, the shop never buys (Austin) |
//! | Current player-market price | kernel `Exchange::guide`, `Exchange::quote` | where trading has moved the guide; best bid, ask and last trade |
//! | Historical completed trades | `TradeStats` (kernel `Exchange::history`, server `market-prices.tsv`) | count, units, low, high, mean, last |
//! | Individual equipment valuation | `equipment_value` | one piece with its rarity and enchantments (`town::default_price` of the piece) |
//! | Rarity and enchantment valuation | `town::rarity_pct`, `town::enchant_mult` | the multipliers alone |
//! | Acquisition and utility inputs | `ValuationInputs` | what a valuation should weigh; data for the audit, never used to set a price |
//!
//! **No layer limits what players pay each other.** The Market takes any price from 1 to the
//! technical limit `town::MAX_PRICE`, and a player trade has no price at all; nothing here
//! clamps a player's price to a guide (checked by `guide_prices_never_limit_player_prices`
//! in `kernel/tests/economic_integrity.rs`).
//!
//! Live prices are unchanged by this module: with no `items.json` row setting a `guide` (as
//! shipped), `initial_guide` is the old default worth exactly.

use crate::{acquisition, item, town};

/// A thing's plain stock worth: a Market code with its rarity and enchantments taken off.
pub fn base_value(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> i64 {
    town::price_in(town::plain(code), dungeons)
}

/// One piece's own worth, with its rarity and enchantments (`town::default_price` of it, keys
/// by their dungeon). For a plain thing, its base value.
pub fn equipment_value(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> i64 {
    town::price_in(code, dungeons)
}

/// The design's own guide-price override (`items.json` `"guide"`), for a gear or item code.
/// Stackable goods and eggs are Market codes, not designs, and have none.
pub fn guide_override(code: u64) -> Option<i64> {
    if code & town::STACKABLE != 0 {
        return None;
    }
    let it = item::item(code).filter(|it| it.slot != item::COIN)?;
    crate::itemdef::guide_of(it.design())
}

/// Where the Market's guide price for `code` starts, and what it drifts back toward: the
/// design's `guide` override when its row sets one (times the piece's rarity and enchantment
/// multipliers, as the stock worth is), else its stock worth (`town::price_in`), as before.
/// At least 1. A guide price is a reference only: it never limits a player's price.
pub fn initial_guide(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> i64 {
    // An `items.json` row's own `guide` (a hand edit) wins, then the day-zero baseline table,
    // then the stock worth.
    let over = guide_override(code).and_then(|g| item::item(code).map(|it| if it.slot <= item::RING { town::rarity_worth(g, &it) } else { g }));
    over.or_else(|| baseline_price(code)).unwrap_or_else(|| town::price_in(code, dungeons)).clamp(1, town::MAX_PRICE)
}

// ---- ECON-BASE: the day-zero baseline price table (on by default since 2026-12-18) ----------
//
// One table for the whole process (shipped in the build; the server may load its content
// folder's copy once at start, before any world runs),
// keyed by Market code: `tools/valuation/baseline.py` writes it from the measured hours
// (docs/economy-baseline-2026-12-18.md) as `content/economy/baseline-prices.tsv`. It replaces
// only where the Market's guide starts and drifts back to (`initial_guide`); shop prices,
// insurance, stock worths and every player's price are untouched, and nothing limits a price.

static BASELINE: std::sync::OnceLock<(std::collections::HashMap<u64, i64>, u64)> = std::sync::OnceLock::new();

/// Parses a baseline table: one `code_hex<TAB>value` a line (more columns, `#` comments and a
/// header are ignored). Gear codes are also filed under their listing (`town::listing`).
pub fn parse_baseline(text: &str) -> Result<std::collections::HashMap<u64, i64>, String> {
    let mut m = std::collections::HashMap::new();
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("code") {
            continue;
        }
        let mut f = line.split('\t');
        let (Some(c), Some(v)) = (f.next(), f.next()) else { return Err(format!("line {}: want code<TAB>value", n + 1)) };
        let code = u64::from_str_radix(c.trim(), 16).map_err(|e| format!("line {}: code {c:?}: {e}", n + 1))?;
        let v: f64 = v.trim().parse().map_err(|e| format!("line {}: value {v:?}: {e}", n + 1))?;
        if !(v >= 1.0) || v > town::MAX_PRICE as f64 {
            return Err(format!("line {}: value {v} outside 1..{}", n + 1, town::MAX_PRICE));
        }
        m.insert(code, v.round() as i64);
        m.entry(town::listing(code)).or_insert(v.round() as i64);
    }
    Ok(m)
}

/// The table every build ships with (Austin switched the day-zero prices on, 2026-12-18 23:18
/// UTC): server and client read the same one, so the item viewer and the Market's first price
/// show what the server's guides start at.
pub const SHIPPED_BASELINE: &str = include_str!("../../../content/economy/baseline-prices.tsv");

fn fnv(text: &str) -> u64 {
    // FNV-1a of the text, so a world can tell whether its guides were reset to this table.
    text.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3))
}

/// Sets the process's table from `text` instead of the shipped one (the server, from its
/// content folder, at start before any world runs). Once only, and only before anything has
/// read the table; a second call is refused. Returns how many codes it prices.
pub fn set_baseline_prices(text: &str) -> Result<usize, String> {
    let m = parse_baseline(text)?;
    let n = m.len();
    BASELINE.set((m, fnv(text))).map_err(|_| "the baseline table is already set".to_string())?;
    Ok(n)
}

fn baseline() -> &'static (std::collections::HashMap<u64, i64>, u64) {
    BASELINE.get_or_init(|| (parse_baseline(SHIPPED_BASELINE).expect("the shipped baseline table parses"), fnv(SHIPPED_BASELINE)))
}

/// The baseline guide of a Market code, if the table prices it.
pub fn baseline_price(code: u64) -> Option<i64> {
    baseline().0.get(&code).copied()
}

/// The table's hash (the shipped one unless the server set another).
pub fn baseline_hash() -> Option<u64> {
    Some(baseline().1)
}

/// What the Pocket Dim shop asks for one, if it sells it.
pub fn npc_purchase_price(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> Option<i64> {
    town::shop_cost(code, dungeons)
}

/// What an NPC pays a player for one: nothing ever (Austin, 2026-12-12: the shop never buys;
/// gold only changes hands between players). Kept as its own layer so a buy-back, if one is
/// ever approved, has one place to live.
pub fn npc_sell_value(_code: u64) -> Option<i64> {
    None
}

// ---- Completed trades ------------------------------------------------------------------------

/// Running statistics of the completed trades of one thing (kernel `Exchange::history`, kept
/// in memory since the world started; the server's `market-prices.tsv` keeps the hourly
/// history on disk). Gold sums are 128-bit, so no volume can overflow them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TradeStats {
    pub trades: u64,
    pub qty: u64,
    pub gold: i128,
    pub low: i64,
    pub high: i64,
    pub last: i64,
}

impl TradeStats {
    pub fn add(&mut self, price: i64, qty: u32) {
        if self.trades == 0 || price < self.low {
            self.low = price;
        }
        self.high = self.high.max(price);
        self.last = price;
        self.trades += 1;
        self.qty += qty as u64;
        self.gold += price as i128 * qty as i128;
    }

    /// The mean price per unit, rounded down; 0 if nothing traded.
    pub fn mean(&self) -> i64 {
        if self.qty == 0 { 0 } else { (self.gold / self.qty as i128) as i64 }
    }
}

// ---- Every layer for one thing ---------------------------------------------------------------

/// Every price layer of one thing, side by side (kernel `World::valuation`), for reports and
/// the audit package. None of these numbers is final (Austin: no prices are final until the
/// comprehensive economic assessment).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Valuation {
    pub code: u64,
    pub base_value: i64,
    pub equipment_value: i64,
    pub rarity_pct: i64,
    pub enchant_mult: i64,
    pub initial_guide: i64,
    pub guide_overridden: bool,
    pub npc_purchase: Option<i64>,
    pub npc_sell: Option<i64>,
    /// The Market's guide now, and its best bid, best ask and last trade (0: none).
    pub market_guide: i64,
    pub bid: i64,
    pub ask: i64,
    pub last: i64,
    pub history: TradeStats,
}

/// The layers that need no Market: everything but the current guide, the book and history.
pub fn static_valuation(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> Valuation {
    let it = item::item(code).filter(|_| code & town::STACKABLE == 0);
    Valuation {
        code,
        base_value: base_value(code, dungeons),
        equipment_value: equipment_value(code, dungeons),
        rarity_pct: it.as_ref().map_or(100, town::rarity_pct),
        enchant_mult: it.as_ref().map_or(1, town::enchant_mult),
        initial_guide: initial_guide(code, dungeons),
        guide_overridden: guide_override(code).is_some(),
        npc_purchase: npc_purchase_price(code, dungeons),
        npc_sell: npc_sell_value(code),
        ..Valuation::default()
    }
}

// ---- Acquisition and utility inputs ----------------------------------------------------------

/// What a valuation of one design should weigh (directive "Item valuation": acquisition
/// probability and time, eligible classes, utility, set demand, destruction, crafting, event
/// availability, renewable or discontinued supply, pet and gathering utility, Market
/// normalization). Filled from what the code knows today; a field the code cannot know yet is
/// None and is the balancing audit's to supply. **Data for reports only: no price is
/// computed from it.**
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ValuationInputs {
    pub key: String,
    /// "tiered", "untiered", "set" or "other" (`itemdef::CLASS_NAMES`).
    pub rarity_class: &'static str,
    pub tier: Option<u8>,
    /// Playable classes that can wear it (0 for things that are not worn).
    pub eligible_classes: u8,
    /// Untiered items: the acquisition class (`acquisition::class_of`).
    pub acquisition: Option<&'static str>,
    /// Part of a set (set completion demand).
    pub set_piece: bool,
    /// A gathering tool or a pet egg (gathering and pet utility).
    pub gathering_tool: bool,
    pub pet_egg: bool,
    /// The Market lists it plain (rarity and enchantments wiped: `town::plain`), so its
    /// listings cannot carry its roll.
    pub normalized_on_market: bool,
    /// Measured or exact chance per million kills of its best source, and hours to get one:
    /// not yet joined to the source register (None).
    pub acquisition_per_million: Option<u64>,
    pub expected_hours: Option<u64>,
    /// Renewable (still drops) or discontinued (no source left): `acquisition` "legacy" is
    /// discontinued; None where not known.
    pub renewable: Option<bool>,
}

/// The inputs the code knows for design `def` in pack `c`.
pub fn valuation_inputs(def: item::DefId, c: &crate::content::Content, general: &std::collections::BTreeSet<item::DefId>) -> Option<ValuationInputs> {
    let g = item::def_gear(def);
    let it = item::item(g)?;
    let row = c.items.get(def);
    let worn = it.slot <= item::RING;
    let eligible = if worn { it.wearers().len() as u8 } else { 0 };
    let untiered = worn && it.untiered();
    let acq = untiered.then(|| acquisition::acq_name(acquisition::class_of(def, c, general)));
    Some(ValuationInputs {
        key: row.map_or_else(|| item::def_key(def).unwrap_or_default(), |r| r.key.clone()),
        rarity_class: row.map_or("other", |r| crate::itemdef::CLASS_NAMES[r.class as usize % 4]),
        tier: row.and_then(|r| r.tier),
        eligible_classes: eligible,
        acquisition: acq,
        set_piece: crate::set::of(def).is_some(),
        gathering_tool: it.slot == item::TOOL,
        pet_egg: it.egg_rarity().is_some(),
        normalized_on_market: worn,
        acquisition_per_million: None,
        expected_hours: None,
        renewable: acq.map(|a| a != "legacy"),
    })
}

// ---- Organic gold generation targets (measurement only) -------------------------------------

/// One stage's proposed organic gold generation target, in gold per active hour (Austin's
/// Economy Architecture directive, "Gold"). **Proposed targets only**: nothing in the game
/// reads them to set an amount; the gold model (`kernel/tests/gold_generation.rs`,
/// docs/gold-generation-model.md) compares what the code issues against them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GoldTarget {
    pub stage: &'static str,
    /// Character levels the stage is measured on (inclusive). Exceptional farming is not a
    /// level band: it is the top tenth of measured characters at levels 17-20.
    pub levels: (u16, u16),
    pub low: i64,
    pub high: i64,
}

pub const GOLD_TARGETS: [GoldTarget; 6] = [
    GoldTarget { stage: "beginner", levels: (1, 4), low: 1_000, high: 5_000 },
    GoldTarget { stage: "early", levels: (5, 8), low: 5_000, high: 15_000 },
    GoldTarget { stage: "midgame", levels: (9, 12), low: 10_000, high: 25_000 },
    GoldTarget { stage: "late", levels: (13, 16), low: 20_000, high: 40_000 },
    GoldTarget { stage: "endgame", levels: (17, 20), low: 30_000, high: 60_000 },
    GoldTarget { stage: "exceptional", levels: (17, 20), low: 60_000, high: 100_000 },
];

/// The official baseline valuation (Austin): about one US dollar per 1,000,000 gold. A
/// reference for reports only; the gold packs (`town::GOLD_PACKS`) are its only use in play.
pub const GOLD_PER_DOLLAR: i64 = 1_000_000;

/// The ordinary stage for a character level (exceptional is chosen by measurement).
pub fn stage_of(level: u16) -> usize {
    GOLD_TARGETS[..5].iter().position(|t| level >= t.levels.0 && level <= t.levels.1).unwrap_or(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn layers_are_the_old_prices_while_no_row_overrides_a_guide() {
        let c = crate::content::Content::shipped();
        assert_eq!(crate::itemdef::guides_set(), 0, "no shipped row sets a guide price");
        let mut codes = town::catalogue();
        codes.extend(item::all_gear().into_iter().take(200).map(|g| g | 3 << 8));
        for code in codes {
            let v = static_valuation(code, &c.dungeons);
            // The guide starts at the day-zero baseline where the shipped table prices it.
            assert_eq!(v.initial_guide, baseline_price(code).map_or(town::price_in(code, &c.dungeons).max(1), |b| b.clamp(1, town::MAX_PRICE)), "{code:x}");
            assert_eq!(v.npc_purchase, town::shop_cost(code, &c.dungeons));
            assert_eq!(v.npc_sell, None, "the shop never buys");
            assert!(!v.guide_overridden);
        }
    }

    #[test]
    fn stages_cover_every_level_and_targets_rise() {
        for l in 1..=crate::class::MAX_LEVEL {
            let s = stage_of(l);
            assert!(l >= GOLD_TARGETS[s].levels.0 && l <= GOLD_TARGETS[s].levels.1);
        }
        for w in GOLD_TARGETS.windows(2) {
            assert!(w[1].low >= w[0].low && w[1].high >= w[0].high && w[0].low < w[0].high);
        }
    }

    #[test]
    fn trade_stats_never_overflow() {
        let mut t = TradeStats::default();
        for _ in 0..1000 {
            t.add(town::MAX_PRICE, town::MAX_QTY);
        }
        assert_eq!((t.low, t.high, t.mean()), (town::MAX_PRICE, town::MAX_PRICE, town::MAX_PRICE));
        t.add(5, 1);
        assert_eq!((t.low, t.last, t.trades), (5, 5, 1001));
    }
}
