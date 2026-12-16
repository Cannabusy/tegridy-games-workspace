//! Loot configuration, explicit for every danger ring 1-20 (Austin, "Protocol 107 Stability
//! Review and Next Development Authorization" §2, 2026-12-15).
//!
//! A kill's loot is worked out in separate steps, each with its own piece here:
//!
//! - **Probability**: how often each thing drops at all. `RINGS` (ordinary gear and potion
//!   chances, materials) by ring 1-20, the fixed odds next to it (pouch, elixirs, Bank
//!   Expansion, Untiered), and each dungeon's own table (`dungeon::Loot::per_1000`).
//! - **Selection**: which item. `item::drop_for` (tier from danger, slot from the monster's loot
//!   theme, class), `item::potion_drop`, and the pools below (`Pool`, `pick`).
//! - **Quantity**: how many. Materials one each, bosses' stacks (`boss_materials`), a boss's
//!   second piece.
//! - **Quality**: rarity (`Quality`), set by named profiles; a dungeon table row may roll one or
//!   keep a fixed rarity (`Finish`).
//! - **Enchantment eligibility**: whether the rarity's slots get enchantments, and whether the
//!   unique ones may appear (`Enchants`).
//! - **Character mode**: the mode's multiplier per reward category (`loot_category`,
//!   `tune::Tune::mode_pct`, `mode_copies`), applied once to each dropped thing.
//! - **Loot bonuses**: the looter's luck (`Character::loot_pct`), the server's Loot boost and
//!   the Dungeon loot knob (`chance_per_1000`).
//!
//! Danger and equipment tier stay independent: a monster's **tier** (its realm ring, or its
//! dungeon's tier) picks its row of `RINGS`; its **danger** (its ring, or its dungeon's danger
//! when higher) picks the gear tier it drops (`item::gear_tier_for`).
//!
//! Nothing here changes a probability. Rings 11-20 carry the values ring 10 gave them before
//! the table was explicit (the code clamped them to ring 10); the proposals for them are for
//! Austin to decide (`docs/loot-config.md`).

use crate::item::{self, DefId, Gear};
use crate::rng::{below, mix};
use crate::tune as tn;

/// Danger rings: 1-20.
pub const RING_COUNT: usize = 20;

/// One ring's ordinary drop chances (in percent, for a monster that is not a boss) and its
/// materials (in percent, each of herb, ore and essence rolled on its own; bosses add stacks
/// by `boss_materials`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Ring {
    pub gear_pct: u32,
    pub potion_pct: u32,
    pub herb_pct: u32,
    pub ore_pct: u32,
    pub essence_pct: u32,
}

const fn r(gear_pct: u32, potion_pct: u32, herb_pct: u32, ore_pct: u32, essence_pct: u32) -> Ring {
    Ring { gear_pct, potion_pct, herb_pct, ore_pct, essence_pct }
}

/// The table, ring 1 first. Gear and potion chances of rings 11-20 are ring 10's (11% and 6%):
/// what they were while the code clamped rings past 10 to 10. Materials were already per ring.
pub const RINGS: [Ring; RING_COUNT] = [
    r(5, 9, 12, 8, 0),
    r(5, 9, 8, 12, 2),
    r(6, 8, 5, 14, 5),
    r(6, 8, 3, 15, 8),
    r(7, 8, 2, 15, 11),
    r(7, 7, 2, 15, 13),
    r(8, 7, 1, 15, 15),
    r(9, 7, 1, 14, 16),
    r(10, 6, 1, 14, 18),
    r(11, 6, 1, 13, 19),
    // 11-20: chances as ring 10 until Austin sets them.
    r(11, 6, 1, 13, 20),
    r(11, 6, 1, 12, 21),
    r(11, 6, 1, 12, 22),
    r(11, 6, 1, 11, 23),
    r(11, 6, 1, 11, 24),
    r(11, 6, 1, 10, 25),
    r(11, 6, 1, 10, 26),
    r(11, 6, 1, 9, 27),
    r(11, 6, 1, 9, 28),
    r(11, 6, 1, 8, 30),
];

/// The row of a monster of `tier` (clamped to 1-20, the whole scale).
pub const fn ring(tier: u8) -> &'static Ring {
    let t = if tier == 0 { 1 } else if tier as usize > RING_COUNT { RING_COUNT as u8 } else { tier };
    &RINGS[t as usize - 1]
}

/// The ordinary gear chances of every ring, as a plain array (tools and tests).
pub const GEAR_PCT: [u32; RING_COUNT] = {
    let mut a = [0; RING_COUNT];
    let mut i = 0;
    while i < RING_COUNT {
        a[i] = RINGS[i].gear_pct;
        i += 1;
    }
    a
};

/// The ordinary potion chances of every ring.
pub const POTION_PCT: [u32; RING_COUNT] = {
    let mut a = [0; RING_COUNT];
    let mut i = 0;
    while i < RING_COUNT {
        a[i] = RINGS[i].potion_pct;
        i += 1;
    }
    a
};

/// Each ring's material chances, (herb, ore, essence).
pub const MATERIALS: [(u32, u32, u32); RING_COUNT] = {
    let mut a = [(0, 0, 0); RING_COUNT];
    let mut i = 0;
    while i < RING_COUNT {
        a[i] = (RINGS[i].herb_pct, RINGS[i].ore_pct, RINGS[i].essence_pct);
        i += 1;
    }
    a
};

// ---- Bonuses -----------------------------------------------------------------------------

/// An ordinary gear or potion chance, per thousand, with every bonus on it: the ring's
/// `pct`, the Dungeon loot knob inside a dungeon (`boost`, 100 outside), the looter's luck
/// (`lucky`, 100 plain), the Gear or Potions knob (`knob`, 100 plain) and the server's Loot
/// boost (`luck`, 100 plain). Integer steps in this order, as the game always did them.
pub const fn chance_per_1000(pct: u32, boost: u32, lucky: u32, knob: u32, luck: u32) -> u32 {
    (pct * 10 * boost / 100 * lucky / 100) * knob / 100 * luck / 100
}

/// A dungeon table row's chance per thousand with the looter's luck and the Loot boost.
pub const fn table_per_1000(per_1000: u16, lucky: u32, luck: u32) -> u32 {
    per_1000 as u32 * lucky / 100 * luck / 100
}

/// `chance_per_1000`'s bonus steps on a chance `x` in any unit: the same integer steps, in the
/// same order.
const fn bonused(x: u32, boost: u32, lucky: u32, knob: u32, luck: u32) -> u32 {
    (x * boost / 100 * lucky / 100) * knob / 100 * luck / 100
}

/// An ordinary gear or potion chance given in basis points (`bp`, per 10,000), with every
/// bonus on it, per 10,000: rolled as `below(r, 10_000) < chance`. The whole per-mille part
/// (`bp / 10`) goes through `chance_per_1000`'s steps exactly as the game always did them and
/// is scaled by ten; the basis points left over (`bp % 10`) are added at per-10,000 resolution.
///
/// For a chance in whole per mille (every live value: whole percent) this is exactly ten times
/// `chance_per_1000`, and `below(r, 10_000) < 10 * c` holds for the very same rolls as
/// `below(r, 1000) < c` (`below` scales the high 32 bits: both are `h < ceil(c * 2^32 / 1000)`),
/// so the game drops exactly what it dropped before (`loot::tests::basis_points_roll_as_before`).
pub const fn chance_per_10000(bp: u32, boost: u32, lucky: u32, knob: u32, luck: u32) -> u32 {
    bonused(bp / 10, boost, lucky, knob, luck) * 10 + bonused(bp % 10, boost, lucky, knob, luck)
}

// ---- Character mode ----------------------------------------------------------------------

/// The reward category (`tune::M_*`) a dropped thing is scaled by for its looter's character
/// mode, or none for what is never scaled (potions, keys, eggs, tokens). One category each: a
/// world event boss's gear is an event reward; else a forge plan, a stat elixir, a set piece,
/// an untiered piece, tiered gear of T7 and above ("rare"), ordinary gear; a gold pouch is
/// currency.
pub fn loot_category(g: Gear, event: bool) -> Option<usize> {
    let it = item::item(g)?;
    if g == item::GOLD_POUCH as Gear {
        return Some(tn::M_GOLD);
    }
    match it.slot {
        item::PLAN => Some(tn::M_PLAN),
        item::ELIXIR if g != item::FORTUNE_ELIXIR as Gear => Some(tn::M_ELIXIR),
        item::WEAPON | item::ABILITY | item::ARMOR | item::RING => Some(if event {
            tn::M_EVENT
        } else if crate::set::of(item::def_id(g)).is_some() {
            tn::M_SET
        } else if it.tier >= item::UT_TIER {
            tn::M_UT
        } else if it.tier >= 7 {
            tn::M_RARE
        } else {
            tn::M_GEAR
        }),
        _ => None,
    }
}

/// How many copies of one dropped thing the looter gets for a mode percentage `pct`: below
/// 100 the chance it is kept, above 100 the chance of one more (four at most). `r` is the
/// thing's own roll.
pub fn mode_copies(pct: u32, r: u64) -> u32 {
    (pct / 100 + (below(r, 100) < pct % 100) as u32).min(4)
}

// ---- Quality and enchantments ------------------------------------------------------------

/// A rarity distribution: from rarity `least`, the chance in parts per million
/// (`ODDS_SCALE`) of each step up (Uncommon, Rare, Legendary, Divine), each tried only if the
/// one before it succeeded. Parts per million since 2026-12-16 (Amendment A §3 needs
/// 0.001%); a whole-percent odd `p` is `p * 10_000` and rolls bit for bit as before, because
/// `below(r, 100) < p` and `below(r, 1_000_000) < p * 10_000` are the same test.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quality {
    pub odds: [u32; 4],
    pub least: u8,
}

/// What a `Quality` step odd is out of: parts per million.
pub const ODDS_SCALE: u32 = 1_000_000;

/// Four whole-percent step odds in `ODDS_SCALE` units.
pub const fn pct4(p: [u32; 4]) -> [u32; 4] {
    [p[0] * 10_000, p[1] * 10_000, p[2] * 10_000, p[3] * 10_000]
}

/// An ordinary monster's gear.
pub const Q_ORDINARY: Quality = Quality { odds: pct4([40, 35, 25, 2]), least: 0 };
/// A boss's gear.
pub const Q_BOSS: Quality = Quality { odds: pct4([70, 50, 35, 6]), least: 0 };
/// An Untiered piece: at least Rare.
pub const Q_UNTIERED: Quality = Quality { odds: pct4([100, 100, 40, 10]), least: 2 };
/// The Abyss's last boss: the killer's own piece (at least Rare, Legendary half the time).
pub const Q_FINAL_OWN_BEST: Quality = Quality { odds: pct4([100, 100, 50, 25]), least: 2 };
/// The Abyss's last boss: its other two pieces (at least Uncommon).
pub const Q_FINAL_OTHER: Quality = Quality { odds: pct4([100, 50, 35, 10]), least: 1 };
/// Always Common.
pub const Q_COMMON: Quality = Quality { odds: [0; 4], least: 0 };

/// A set piece from a dungeon table under the candidate configuration (Austin's §3 "set
/// equipment: configurable set profile"): at least Rare, Legendary and Divine a little less
/// often than an Untiered piece. Claude's provisional value, for the comparison only.
pub const Q_SET: Quality = Quality { odds: pct4([100, 100, 30, 5]), least: 2 };

/// The named profiles, for content files (`"quality": "boss"`) and exports. `"plain"` (no
/// rarity roll at all, `Finish::Plain`) is a name too, read by the content parser.
pub const QUALITIES: [(&str, Quality); 7] = [
    ("ordinary", Q_ORDINARY),
    ("boss", Q_BOSS),
    ("untiered", Q_UNTIERED),
    ("final-own", Q_FINAL_OWN_BEST),
    ("final-other", Q_FINAL_OTHER),
    ("common", Q_COMMON),
    ("set", Q_SET),
];

/// Which enchantments the slots a rarity opens may take.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Enchants {
    /// Every slot gets one; a Legendary or Divine may get a unique one (the game's rule for
    /// every rolled drop).
    #[default]
    Full,
    /// Every slot gets one, never a unique.
    NoUnique,
    /// The slots stay empty: the item keeps its rarity (and the forge and enchanting table can
    /// fill them later).
    None,
}

pub const ENCHANTS: [(&str, Enchants); 3] = [("full", Enchants::Full), ("no-unique", Enchants::NoUnique), ("none", Enchants::None)];

/// How a dungeon table row's item comes out of the bag.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Finish {
    /// Not said here: the next rule that says decides (a boss's or the dungeon's rule, the
    /// pool's finish, then the loot configuration's profile for what the item is,
    /// `LootConfig::item_finish`). The live configuration's profiles are all `Plain`, so a row
    /// that says nothing drops exactly as every row always did. Applied unresolved, as `Plain`.
    #[default]
    Auto,
    /// As designed, Common with no enchantments: what every table row gave until rows could
    /// say otherwise. World.json `"quality": "plain"`.
    Plain,
    /// Rarity rolled by a distribution, enchantments by eligibility.
    Rolled(Quality, Enchants),
    /// A fixed rarity, its slots filled by eligibility (a fixed-quality exception).
    Fixed(u8, Enchants),
}

impl Finish {
    /// `base` (a plain item) given this finish, from roll `r`. `Plain` returns it unchanged.
    pub fn apply(self, base: Gear, r: u64) -> Gear {
        match self {
            Finish::Auto | Finish::Plain => base,
            Finish::Rolled(q, e) => item::finish(base, q, e, r),
            Finish::Fixed(rarity, e) => item::finish(base, Quality { odds: [0; 4], least: rarity }, e, r),
        }
    }
}

/// A finish in words, for tools and exports: `auto`, `plain`, `rolled <profile>, <enchants>`
/// or `fixed <rarity>, <enchants>`.
pub fn finish_words(f: Finish) -> String {
    let en = |e: Enchants| ENCHANTS.iter().find(|(_, x)| *x == e).map_or("?", |(n, _)| n);
    match f {
        Finish::Auto => "auto".into(),
        Finish::Plain => "plain".into(),
        Finish::Rolled(q, e) => format!("rolled {}, enchants {}", QUALITIES.iter().find(|(_, x)| *x == q).map_or_else(|| format!("{:?} from {}", q.odds, q.least), |(n, _)| n.to_string()), en(e)),
        Finish::Fixed(r, e) => format!("fixed {}, enchants {}", item::RARITY_NAMES[(r as usize).min(4)], en(e)),
    }
}

// ---- Configurations ----------------------------------------------------------------------
//
// Austin's "Protocol 107 Completion Review" §2-3 (2026-12-15). A loot configuration is data: a
// name, the ordinary gear and potion chances of every ring in basis points, which input picks a
// kill's rewards, and the quality profile of everything a dungeon can drop. `LIVE` is what the
// game does today (every probability as before); `CANDIDATE` is the experimental one Austin
// asked to be compared against it. A world runs `LIVE` unless the server is started with
// `--loot-candidate` (`World::loot`). Encounter danger, equipment tier and reward profile stay
// three separate inputs; each dungeon and each of its bosses may override the configuration's
// choice (`LootRule`, world.json), and every override is optional with a default that leaves
// the dungeon dropping as it does today.

/// What picks part of a kill's rewards: its **tier** (its realm ring, or its dungeon's tier,
/// 1-10 for every dungeon today) or its **encounter danger** (its ring, or its dungeon's
/// danger when that is higher, 1-20).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Select {
    Tier,
    Danger,
}

pub const SELECTS: [(&str, Select); 2] = [("tier", Select::Tier), ("danger", Select::Danger)];

impl Select {
    pub const fn pick(self, tier: u8, danger: u8) -> u8 {
        match self {
            Select::Tier => tier,
            Select::Danger => danger,
        }
    }

    pub fn name(self) -> &'static str {
        SELECTS.iter().find(|(_, x)| *x == self).map_or("?", |(n, _)| n)
    }
}

/// How the ordinary roll's tiered gear (`item::drop_for_q`) comes out: a rarity distribution
/// and which enchantments it may take.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GearFinish {
    pub q: Quality,
    pub e: Enchants,
}

impl GearFinish {
    /// A gear finish from a content `Finish`: a rolled one as it is, a fixed rarity as a
    /// distribution that starts there and never climbs; `Auto` and `Plain` say nothing.
    pub fn from_finish(f: Finish) -> Option<GearFinish> {
        match f {
            Finish::Rolled(q, e) => Some(GearFinish { q, e }),
            Finish::Fixed(r, e) => Some(GearFinish { q: Quality { odds: [0; 4], least: r }, e }),
            Finish::Auto | Finish::Plain => None,
        }
    }
}

/// A dungeon's, or one of its bosses', own reward rule (world.json, all optional). Each field
/// left empty falls through to the next rule: a boss's rule, then its dungeon's, then the loot
/// configuration. Every shipped dungeon leaves them all empty.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct LootRule {
    /// Which input picks the row of the ring table its ordinary gear and potion chances come
    /// from (`"chances_by"`).
    pub chances_by: Option<Select>,
    /// Which input picks the tier of the gear it drops (`"gear_tier_by"`).
    pub gear_tier_by: Option<Select>,
    /// Which input picks the ring row its ordinary **potion** chance comes from
    /// (`"potions_by"`, S45). Unset at every level: the potion chance follows `chances_by`, as
    /// it always did.
    pub potions_by: Option<Select>,
    /// How its tiered gear comes out (`"gear_finish": {"quality": ..., "enchants": ...}`). A
    /// dungeon's applies to its monsters that are not bosses; a boss's to that boss.
    pub gear: Option<GearFinish>,
    /// How its table rows come out when a row says nothing (`"loot_finish"`). A boss's applies
    /// to the rows it leaves.
    pub rows: Option<Finish>,
}

impl LootRule {
    pub fn is_empty(&self) -> bool {
        *self == LootRule::default()
    }
}

/// The default finish of a dungeon table row by what its item is (Austin's §3 profiles).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct RowProfiles {
    /// Ordinary tiered equipment.
    pub tiered: Finish,
    /// Ordinary Untiered equipment.
    pub untiered: Finish,
    /// A piece of a set (`set::of`).
    pub set: Finish,
    /// A signature unique (`acquisition::Assigned::signature`), unless `LootConfig::items`
    /// names it.
    pub signature: Finish,
    /// A megarare (acquisition class `Megarare`), unless `items` names it: each is meant to be
    /// set on its own.
    pub megarare: Finish,
    /// A seasonal collectible (acquisition class `Seasonal`): its identity is fixed.
    pub seasonal: Finish,
    /// Consumables, materials, plans, keys, eggs and tokens: never rolled (their category's
    /// rule is quantity one, as designed).
    pub consumable: Finish,
}

/// What a dungeon table row's item is, for its default profile (`RowProfiles`).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKind {
    Tiered,
    Untiered,
    Set,
    Signature,
    Megarare,
    Seasonal,
    Consumable,
}

pub const ROW_KINDS: [(&str, RowKind); 7] = [
    ("tiered", RowKind::Tiered),
    ("untiered", RowKind::Untiered),
    ("set", RowKind::Set),
    ("signature", RowKind::Signature),
    ("megarare", RowKind::Megarare),
    ("seasonal", RowKind::Seasonal),
    ("consumable", RowKind::Consumable),
];

/// What `def` is, as a table row's item.
pub fn row_kind(def: DefId) -> RowKind {
    let Some(it) = item::item(item::def_gear(def)) else { return RowKind::Consumable };
    if it.slot > item::RING {
        return RowKind::Consumable;
    }
    if let Some(a) = crate::acquisition::assigned(def) {
        if a.signature {
            return RowKind::Signature;
        }
        match a.class {
            crate::acquisition::Acq::Megarare => return RowKind::Megarare,
            crate::acquisition::Acq::Seasonal => return RowKind::Seasonal,
            _ => {}
        }
    }
    if crate::set::of(def).is_some() {
        RowKind::Set
    } else if it.untiered() {
        RowKind::Untiered
    } else {
        RowKind::Tiered
    }
}

/// A named loot configuration.
#[derive(Clone, Copy, Debug)]
pub struct LootConfig {
    /// Its id (`--loot-candidate` selects `"candidate"`), and a name for people.
    pub id: &'static str,
    pub name: &'static str,
    /// Ordinary gear and potion chances of a monster that is not a boss, rings 1-20, in basis
    /// points (per 10,000), before bonuses (`chance_per_10000`).
    pub gear_bp: [u32; RING_COUNT],
    pub potion_bp: [u32; RING_COUNT],
    /// Which input picks the ring row (`chances_by`) and the gear tier (`gear_tier_by`),
    /// unless a dungeon or boss says otherwise.
    pub chances_by: Select,
    pub gear_tier_by: Select,
    /// Which input picks the ring row of the ordinary potion chance, unless a dungeon or boss
    /// says otherwise; `None`: the same row as the gear chance (`chances_by`), as live. S45
    /// (Austin, 2026-12-15 13:39 §1: "Preserve the existing 10.5% potion chance in affected
    /// event dungeons independently of equipment danger scaling").
    pub potions_by: Option<Select>,
    /// How tiered gear comes out: a realm monster that is not a boss, a dungeon monster that is
    /// not a boss, any boss (dungeon or realm).
    pub realm_gear: GearFinish,
    pub dungeon_gear: GearFinish,
    pub boss_gear: GearFinish,
    /// Dungeon table rows' default finish by what the item is.
    pub rows: RowProfiles,
    /// Items set one by one (`items.json` key, finish): signature uniques and megarares.
    /// Comes before `rows`.
    pub items: &'static [(&'static str, Finish)],
    /// Danger-based rarity (Amendment A §3, 2026-12-16): when set, a monster that is not a boss
    /// (realm or dungeon) rolls its tiered gear's rarity by row `danger - 1` instead of
    /// `realm_gear` / `dungeon_gear`'s distribution (its enchantment eligibility stays). A
    /// dungeon's or boss's own `gear_finish` rule still wins. None: as live.
    pub ordinary_by_danger: Option<&'static [Quality; RING_COUNT]>,
    /// The same for bosses (`boss_gear`), evaluated apart from ordinary monsters (A §3).
    pub boss_by_danger: Option<&'static [Quality; RING_COUNT]>,
}

/// Amendment A §3's experimental ordinary table (Austin, 2026-12-16), conditional on a gear
/// drop, as step odds in parts per million. Absolute shares by danger (Common / Uncommon /
/// Rare / Legendary / Divine): 1-2 85/13/1.95/0.049/0.001; 3-4 80/17/2.9/0.098/0.002; 5-6
/// 75/20/4.8/0.195/0.005; 7-8 70/23/6.65/0.34/0.01; 9-10 65/26/8.45/0.53/0.02; 11-12
/// 60/28/11.2/0.77/0.03; 13-14 55/30/13.8/1.15/0.05; 15-16 50/32/16.2/1.72/0.08; 17-18
/// 45/34/18.5/2.38/0.12; 19 40/36/21/2.8/0.2; 20 35/38/23.2/3.5/0.3. `tests` checks the
/// shares back to 0.0001%. Live ordinary gear is Legendary 3.43% and Divine 0.07% at every
/// danger, the candidate's danger 20.
pub const AMD_A3_ORDINARY: [Quality; RING_COUNT] = {
    const B: [[u32; 4]; 11] = [
        [150_000, 133_333, 25_000, 20_000],
        [200_000, 150_000, 33_333, 20_000],
        [250_000, 200_000, 40_000, 25_000],
        [300_000, 233_333, 50_000, 28_571],
        [350_000, 257_143, 61_111, 36_364],
        [400_000, 300_000, 66_667, 37_500],
        [450_000, 333_333, 80_000, 41_667],
        [500_000, 360_000, 100_000, 44_444],
        [550_000, 381_818, 119_048, 48_000],
        [600_000, 400_000, 125_000, 66_667],
        [650_000, 415_385, 140_741, 78_947],
    ];
    let mut a = [Q_COMMON; RING_COUNT];
    let mut d = 0;
    while d < RING_COUNT {
        // Danger 1-18 in pairs, 19 and 20 alone.
        let band = if d < 18 { d / 2 } else { d - 9 };
        a[d] = Quality { odds: B[band], least: 0 };
        d += 1;
    }
    a
};

/// Claude's provisional boss companion to `AMD_A3_ORDINARY` (not Austin's numbers): a boss at
/// danger `d` rolls the ordinary table four dangers up (capped at 20), and danger 17-20 bosses
/// twice danger 20's Legendary and Divine (25/38/29.4/7/0.6). Live bosses are Legendary 11.5%
/// and Divine 0.735% at every danger.
pub const AMD_A3_BOSS: [Quality; RING_COUNT] = {
    let mut a = [Q_COMMON; RING_COUNT];
    let mut d = 0;
    while d < RING_COUNT {
        a[d] = if d >= 16 { Quality { odds: [750_000, 493_333, 205_405, 78_947], least: 0 } } else { AMD_A3_ORDINARY[d + 4] };
        d += 1;
    }
    a
};

const fn bp_of(pct: [u32; RING_COUNT]) -> [u32; RING_COUNT] {
    let mut a = [0; RING_COUNT];
    let mut i = 0;
    while i < RING_COUNT {
        a[i] = pct[i] * 100;
        i += 1;
    }
    a
}

const PLAIN_ROWS: RowProfiles = RowProfiles { tiered: Finish::Plain, untiered: Finish::Plain, set: Finish::Plain, signature: Finish::Plain, megarare: Finish::Plain, seasonal: Finish::Plain, consumable: Finish::Plain };

/// What the game does today: the ring table (`RINGS`) in basis points, rewards picked by tier,
/// gear tier by danger, realm and dungeon monsters' gear by the ordinary profile, bosses' by the
/// boss profile, every table row plain. `loot::tests::live_is_todays_loot` pins it.
pub const LIVE: LootConfig = LootConfig {
    id: "live",
    name: "Live (today's loot)",
    gear_bp: bp_of(GEAR_PCT),
    potion_bp: bp_of(POTION_PCT),
    chances_by: Select::Tier,
    gear_tier_by: Select::Danger,
    potions_by: None,
    realm_gear: GearFinish { q: Q_ORDINARY, e: Enchants::Full },
    dungeon_gear: GearFinish { q: Q_ORDINARY, e: Enchants::Full },
    boss_gear: GearFinish { q: Q_BOSS, e: Enchants::Full },
    rows: PLAIN_ROWS,
    items: &[],
    ordinary_by_danger: None,
    boss_by_danger: None,
};

/// Austin's experimental configuration (§2-3, 2026-12-15), **not approved for production**:
///
/// - Danger 11-20 ordinary gear 11%, 11.5%, 12% ... 15%, 15%; potions 6% (rings 1-10 as live).
/// - Dungeon gear chances picked by encounter danger: a danger 11-20 dungeon uses rings
///   11-20's gear chance (its tier still picks materials, potion kind, eggs and elixirs,
///   unchanged). The potion chance stays on the tier's row (`potions_by`, S45), as live.
/// - Ordinary tiered dungeon equipment by the boss profile; dungeon table rows by what they
///   are: tiered gear the boss profile, Untiered the Untiered profile, set pieces the set
///   profile (`Q_SET`), signature uniques a fixed Rare without unique enchantments (each may
///   be set on its own in `items`), megarares as designed until each is set, seasonal
///   collectibles as designed (fixed identity), consumables and materials as designed.
///
/// Named Untiered, set, elixir, egg and blueprint chances are not raised: no table row, pool,
/// elixir, egg or plan chance differs from `LIVE`.
pub const CANDIDATE: LootConfig = LootConfig {
    id: "candidate",
    name: "Candidate (Protocol 107 completion review §2-3, experimental)",
    gear_bp: {
        let mut a = bp_of(GEAR_PCT);
        let c = [1100, 1150, 1200, 1250, 1300, 1350, 1400, 1450, 1500, 1500];
        let mut i = 0;
        while i < 10 {
            a[10 + i] = c[i];
            i += 1;
        }
        a
    },
    potion_bp: {
        let mut a = bp_of(POTION_PCT);
        let mut i = 10;
        while i < RING_COUNT {
            a[i] = 600;
            i += 1;
        }
        a
    },
    chances_by: Select::Danger,
    gear_tier_by: Select::Danger,
    // S45: potions keep the tier's row while gear follows encounter danger, so no dungeon's
    // potion chance falls because its gear row moved up.
    potions_by: Some(Select::Tier),
    realm_gear: GearFinish { q: Q_ORDINARY, e: Enchants::Full },
    dungeon_gear: GearFinish { q: Q_BOSS, e: Enchants::Full },
    boss_gear: GearFinish { q: Q_BOSS, e: Enchants::Full },
    rows: RowProfiles {
        tiered: Finish::Rolled(Q_BOSS, Enchants::Full),
        untiered: Finish::Rolled(Q_UNTIERED, Enchants::Full),
        set: Finish::Rolled(Q_SET, Enchants::Full),
        signature: Finish::Fixed(2, Enchants::NoUnique),
        megarare: Finish::Plain,
        seasonal: Finish::Plain,
        consumable: Finish::Plain,
    },
    items: &[],
    ordinary_by_danger: None,
    boss_by_danger: None,
};

/// Amendment A §3 candidate A (2026-12-16), **experimental, off**: live in every respect but
/// ordinary (non-boss) tiered gear rarity, which follows `AMD_A3_ORDINARY` by danger. Bosses
/// as live.
pub const RARITY_A: LootConfig = LootConfig {
    id: "rarity-a",
    name: "Rarity by danger, ordinary monsters (Amendment A §3, experimental)",
    ordinary_by_danger: Some(&AMD_A3_ORDINARY),
    ..LIVE
};

/// Candidate B, **experimental, off**: candidate A plus bosses by `AMD_A3_BOSS`.
pub const RARITY_B: LootConfig = LootConfig {
    id: "rarity-b",
    name: "Rarity by danger, ordinary monsters and bosses (Amendment A §3 + Claude's boss table, experimental)",
    ordinary_by_danger: Some(&AMD_A3_ORDINARY),
    boss_by_danger: Some(&AMD_A3_BOSS),
    ..LIVE
};

/// Every configuration, `LIVE` first.
pub const CONFIGS: [&LootConfig; 4] = [&LIVE, &CANDIDATE, &RARITY_A, &RARITY_B];

pub fn config(id: &str) -> Option<&'static LootConfig> {
    CONFIGS.iter().copied().find(|c| c.id == id)
}

/// What a kill's rewards go by, once every rule has had its say.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct KillRules {
    /// The ring row (1-20) its ordinary gear chance comes from.
    pub ring: u8,
    /// The ring row (1-20) its ordinary potion chance comes from (`ring` unless a
    /// `potions_by` says otherwise).
    pub potion_ring: u8,
    /// What its gear tier goes by (`item::gear_tier_for`).
    pub gear_danger: u8,
    /// How its tiered gear comes out.
    pub gear: GearFinish,
}

impl LootConfig {
    /// The ordinary gear and potion chances of ring `ring` (clamped to 1-20), in basis points.
    pub const fn ring_bp(&self, ring: u8) -> (u32, u32) {
        let t = if ring == 0 { 1 } else if ring as usize > RING_COUNT { RING_COUNT as u8 } else { ring };
        (self.gear_bp[t as usize - 1], self.potion_bp[t as usize - 1])
    }

    /// The rules of a kill of enemy `kind` (a boss or not), of `tier` and effective `danger`,
    /// in `dungeon` (none: out in the realm or a world event).
    pub fn kill_rules(&self, dungeon: Option<&crate::dungeon::DungeonDef>, kind: u16, boss: bool, tier: u8, danger: u8) -> KillRules {
        let none = LootRule::default();
        let (d, b) = match dungeon {
            Some(d) => (&d.rule, d.boss_rule(kind).unwrap_or(&none)),
            None => (&none, &none),
        };
        let chances_by = b.chances_by.or(d.chances_by).unwrap_or(self.chances_by);
        // An explicit `potions_by` (boss, dungeon, configuration) wins; else the potion row is
        // the gear row.
        let potions_by = b.potions_by.or(d.potions_by).or(self.potions_by).unwrap_or(chances_by);
        let tier_by = b.gear_tier_by.or(d.gear_tier_by).unwrap_or(self.gear_tier_by);
        let row = (danger.clamp(1, RING_COUNT as u8) - 1) as usize;
        let by = |base: GearFinish, t: Option<&[Quality; RING_COUNT]>| t.map_or(base, |t| GearFinish { q: t[row], e: base.e });
        let gear = if boss {
            b.gear.unwrap_or_else(|| by(self.boss_gear, self.boss_by_danger))
        } else if dungeon.is_some() {
            b.gear.or(d.gear).unwrap_or_else(|| by(self.dungeon_gear, self.ordinary_by_danger))
        } else {
            by(self.realm_gear, self.ordinary_by_danger)
        };
        KillRules { ring: chances_by.pick(tier, danger), potion_ring: potions_by.pick(tier, danger), gear_danger: tier_by.pick(tier, danger), gear }
    }

    /// A kill's ordinary gear chance (from its `ring`) and potion chance (from its
    /// `potion_ring`), in basis points before bonuses.
    pub const fn kill_bp(&self, r: &KillRules) -> (u32, u32) {
        (self.ring_bp(r.ring).0, self.ring_bp(r.potion_ring).1)
    }

    /// How an item comes out of a dungeon table row or a pool when nothing nearer says: its
    /// own line in `items`, else the profile for what it is.
    pub fn item_finish(&self, def: DefId) -> Finish {
        if !self.items.is_empty() {
            if let Some(key) = item::def_key(def) {
                if let Some(&(_, f)) = self.items.iter().find(|(k, _)| *k == key) {
                    return f;
                }
            }
        }
        let r = &self.rows;
        match row_kind(def) {
            RowKind::Tiered => r.tiered,
            RowKind::Untiered => r.untiered,
            RowKind::Set => r.set,
            RowKind::Signature => r.signature,
            RowKind::Megarare => r.megarare,
            RowKind::Seasonal => r.seasonal,
            RowKind::Consumable => r.consumable,
        }
    }

    /// The finish of a dungeon table row `l` of dungeon `d` that gives `def`: the row's own,
    /// else the rule of the boss that leaves it, else the dungeon's, else its pool's (`pool`,
    /// for a row that names one), else `item_finish`.
    pub fn row_finish(&self, d: &crate::dungeon::DungeonDef, l: &crate::dungeon::Loot, pool: Option<Finish>, def: DefId) -> Finish {
        let said = |f: Option<Finish>| f.filter(|f| *f != Finish::Auto);
        said(Some(l.finish)).or_else(|| said(d.boss_rule(l.from).and_then(|b| b.rows))).or_else(|| said(d.rule.rows)).or_else(|| said(pool)).unwrap_or_else(|| self.item_finish(def))
    }
}

// ---- Pools -------------------------------------------------------------------------------

/// What a pool is for. Each kind is rolled where its kind says: a region's pool by monsters in
/// that region, a dungeon's by its monsters, a boss's by that boss alone, an event's by its
/// event's bosses, the general Untiered pool by world event bosses and the Abyss's last boss,
/// the exceptional (megarare) ones where their row places them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PoolKind {
    Untiered,
    Region,
    Dungeon,
    Boss,
    Event,
    Exceptional,
}

pub const POOL_KINDS: [(&str, PoolKind); 6] = [
    ("untiered", PoolKind::Untiered),
    ("region", PoolKind::Region),
    ("dungeon", PoolKind::Dungeon),
    ("boss", PoolKind::Boss),
    ("event", PoolKind::Event),
    ("exceptional", PoolKind::Exceptional),
];

pub fn pool_kind_name(k: PoolKind) -> &'static str {
    POOL_KINDS.iter().find(|(_, x)| *x == k).map_or("?", |(n, _)| n)
}

/// A pool: items with explicit weights (an item of weight 2 is picked twice as often as one of
/// weight 1, and that is the only way one is), and how what is picked comes out.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Pool {
    pub id: String,
    pub kind: PoolKind,
    pub entries: Vec<(DefId, u32)>,
    pub finish: Finish,
}

/// Where a pool is rolled.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RollAt {
    /// Kills of this enemy (a boss-exclusive pool on a boss).
    Enemy(u16),
    /// Kills out in the realm in this kind of region (`zones::THEME_IDS`).
    Region(u8),
    /// Kills inside this dungeon.
    Dungeon(u8),
    /// World event bosses: 0 any, 1 an ordinary world event's, 2 a holiday season's.
    Event(u8),
    /// Every kill (exceptional and megarare rows).
    Anywhere,
}

/// A roll on a pool: rolled on its own for every looter of a kill that matches `at`, with
/// `per_1000` before luck (`table_per_1000`); `bosses_only` limits it to bosses.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct PoolRoll {
    pub pool: u16,
    pub at: RollAt,
    pub per_1000: u16,
    pub bosses_only: bool,
}

/// What a kill is, for matching `PoolRoll::at`.
#[derive(Clone, Copy, Debug, Default)]
pub struct KillPlace {
    pub kind: u16,
    pub boss: bool,
    /// Out in the realm: the kind of region it fell in.
    pub region: Option<u8>,
    pub dungeon: Option<u8>,
    pub event: u8,
}

impl PoolRoll {
    pub fn applies(&self, k: &KillPlace) -> bool {
        if self.bosses_only && !k.boss {
            return false;
        }
        match self.at {
            RollAt::Enemy(e) => k.kind == e,
            RollAt::Region(t) => k.region == Some(t),
            RollAt::Dungeon(d) => k.dungeon == Some(d),
            RollAt::Event(0) => k.event > 0,
            RollAt::Event(e) => k.event == e,
            RollAt::Anywhere => true,
        }
    }
}

/// The items `rolls` give one looter of a kill at `place`, from the kill's gear roll `g`, with
/// the looter's luck (`lucky`) and the Loot boost (`luck`). Each matching row rolls on its own.
pub fn pool_drops(cfg: &LootConfig, pools: &[Pool], rolls: &[PoolRoll], place: &KillPlace, lucky: u32, luck: u32, g: u64, out: &mut Vec<Gear>) {
    for (n, roll) in rolls.iter().enumerate().filter(|(_, r)| r.applies(place)) {
        let salt = (n as u64 + 1) << 24;
        if below(mix(g ^ 0x9001_0000 ^ salt), 1000) < table_per_1000(roll.per_1000, lucky, luck) {
            if let Some(x) = pools.get(roll.pool as usize).and_then(|p| p.draw_in(cfg, mix(g ^ 0x9002_0000 ^ salt))) {
                out.push(x);
            }
        }
    }
}

/// One entry of `entries` by weight, from roll `r`: the index. With every weight 1 this is
/// `r % len`, the plain uniform pick.
pub fn pick(weights: &[u32], r: u64) -> Option<usize> {
    let total: u64 = weights.iter().map(|&w| w as u64).sum();
    if total == 0 {
        return None;
    }
    let mut at = r % total;
    for (i, &w) in weights.iter().enumerate() {
        if at < w as u64 {
            return Some(i);
        }
        at -= w as u64;
    }
    None
}

impl Pool {
    /// One item from the pool, finished as the pool says, from roll `r`.
    pub fn draw(&self, r: u64) -> Option<Gear> {
        self.draw_as(self.finish, r)
    }

    /// One item from the pool, finished by `finish` (a dungeon row's own finish, which wins
    /// over the pool's), from roll `r`.
    pub fn draw_as(&self, finish: Finish, r: u64) -> Option<Gear> {
        let def = self.pick_def(r)?;
        Some(finish.apply(item::def_gear(def), Pool::finish_roll(r)))
    }

    /// The design `draw` and `draw_as` pick from roll `r`, before it is finished.
    pub fn pick_def(&self, r: u64) -> Option<DefId> {
        let w: Vec<u32> = self.entries.iter().map(|e| e.1).collect();
        Some(self.entries[pick(&w, mix(r ^ 0x9001))?].0)
    }

    /// The roll the drawn item is finished with.
    pub fn finish_roll(r: u64) -> u64 {
        mix(r ^ 0x9002)
    }

    /// One item from the pool under configuration `cfg`: the pool's finish, or (`Auto`) the
    /// configuration's for the item drawn.
    pub fn draw_in(&self, cfg: &LootConfig, r: u64) -> Option<Gear> {
        let def = self.pick_def(r)?;
        let f = if self.finish == Finish::Auto { cfg.item_finish(def) } else { self.finish };
        Some(f.apply(item::def_gear(def), Pool::finish_roll(r)))
    }

    pub fn total_weight(&self) -> u64 {
        self.entries.iter().map(|e| e.1 as u64).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rings_one_to_ten_are_what_they_were() {
        // The tables these replaced (item::GEAR_DROP_PCT, POTION_DROP_PCT, config::DROPS).
        assert_eq!(GEAR_PCT[..10], [5, 5, 6, 6, 7, 7, 8, 9, 10, 11]);
        assert_eq!(POTION_PCT[..10], [9, 9, 8, 8, 8, 7, 7, 7, 6, 6]);
        assert_eq!(
            MATERIALS,
            [
                (12, 8, 0), (8, 12, 2), (5, 14, 5), (3, 15, 8), (2, 15, 11), (2, 15, 13), (1, 15, 15), (1, 14, 16), (1, 14, 18), (1, 13, 19),
                (1, 13, 20), (1, 12, 21), (1, 12, 22), (1, 11, 23), (1, 11, 24), (1, 10, 25), (1, 10, 26), (1, 9, 27), (1, 9, 28), (1, 8, 30),
            ]
        );
    }

    #[test]
    fn rings_past_ten_keep_ring_ten_chances() {
        // What the clamp gave them: no probability changed by making the table explicit.
        for t in 11..=20u8 {
            assert_eq!((ring(t).gear_pct, ring(t).potion_pct), (RINGS[9].gear_pct, RINGS[9].potion_pct), "ring {t}");
        }
        assert_eq!(ring(0), ring(1));
        assert_eq!(ring(25), ring(20));
    }

    #[test]
    fn chance_is_the_old_expression() {
        for pct in [5u32, 11] {
            for boost in [100u32, 150] {
                for lucky in [100u32, 160, 175] {
                    for knob in [0u32, 100, 250] {
                        for luck in [100u32, 200] {
                            let old = (pct * 10 * boost / 100 * lucky / 100) * knob / 100 * luck / 100;
                            assert_eq!(chance_per_1000(pct, boost, lucky, knob, luck), old);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn weighted_pick_is_uniform_with_unit_weights() {
        for len in 1..60usize {
            let w = vec![1; len];
            for r in 0..500u64 {
                let x = mix(r);
                assert_eq!(pick(&w, x), Some((x % len as u64) as usize));
            }
        }
        assert_eq!(pick(&[], 5), None);
        assert_eq!(pick(&[0, 0], 5), None);
        // Weight 2 is twice as likely, exactly.
        let mut n = [0u32; 2];
        for r in 0..30_000u64 {
            n[pick(&[1, 2], r).unwrap()] += 1;
        }
        assert_eq!((n[0], n[1]), (10_000, 20_000));
    }

    #[test]
    fn untiered_pool_lists_each_item_once() {
        let _c = crate::content::Content::shipped();
        for &k in crate::class::PLAYABLE.iter() {
            let pool = item::ut_pool(k);
            let mut seen = std::collections::HashSet::new();
            for &(g, w) in &pool {
                assert!(seen.insert(item::def_id(g)), "class {k}: {:?} listed twice", item::item(g).map(|i| i.name()));
                assert_eq!(w, 1, "class {k}: a weight other than 1 must be written in ut_pool");
            }
        }
    }

    #[test]
    fn shipped_dungeon_rows_are_plain_and_have_no_pools() {
        // Nothing in the pack changed how it drops: no row, dungeon or boss says how, so the
        // live configuration's profiles decide, and they give every row its own item plain.
        let c = crate::content::Content::shipped();
        assert!(c.dungeons.iter().flat_map(|d| &d.loot).all(|l| l.finish == Finish::Auto && l.pool.is_none()));
        assert!(c.dungeons.iter().all(|d| d.rule.is_empty() && d.boss_rules.is_empty()));
        assert!(c.pools.is_empty() && c.pool_rolls.is_empty());
        for d in &c.dungeons {
            for l in &d.loot {
                assert_eq!(LIVE.row_finish(d, l, None, l.def), Finish::Plain, "{}", d.id);
            }
        }
    }

    /// `chance_per_10000` with `below(r, 10_000)` drops on exactly the rolls `chance_per_1000`
    /// with `below(r, 1000)` did, for every whole-percent chance and every bonus: the live
    /// configuration's basis points change no roll.
    #[test]
    fn basis_points_roll_as_before() {
        for pct in 0..=40u32 {
            for boost in [1u32, 100, 150, 300] {
                for lucky in [100u32, 103, 115, 160, 175, 200] {
                    for knob in [0u32, 50, 100, 250, 1000] {
                        for luck in [100u32, 150, 200, 500] {
                            let old = chance_per_1000(pct, boost, lucky, knob, luck);
                            let new = chance_per_10000(pct * 100, boost, lucky, knob, luck);
                            assert_eq!(new, old * 10, "{pct}% {boost} {lucky} {knob} {luck}");
                        }
                    }
                }
            }
        }
        // `below(r, 1000) < c` and `below(r, 10_000) < 10c` hold for the same rolls: at the
        // boundary of every chance up to 3,000 per mille, and on random rolls.
        for c in 0..3000u32 {
            let edge = ((c as u64) << 32).div_ceil(1000);
            for h in [edge.saturating_sub(1), edge, edge + 1].into_iter().filter(|&h| h < 1 << 32) {
                let r = h << 32 | 0xDEAD;
                assert_eq!(below(r, 1000) < c, below(r, 10_000) < 10 * c, "c {c} h {h}");
            }
        }
        for i in 0..200_000u64 {
            let r = mix(i);
            let c = (i % 1200) as u32;
            assert_eq!(below(r, 1000) < c, below(r, 10_000) < 10 * c);
        }
        // A basis point past a whole per mille adds its own share.
        assert_eq!(chance_per_10000(1150, 100, 100, 100, 100), 1150);
        assert_eq!(chance_per_10000(1155, 100, 100, 100, 100), 1155);
        // With a bonus the per-mille part floors as `chance_per_1000` always did (115 x 1.5 =
        // 172 per mille), and the leftover basis points are scaled on their own.
        assert_eq!(chance_per_10000(1150, 150, 100, 100, 100), 1720);
        assert_eq!(chance_per_10000(1155, 150, 100, 100, 100), 1727);
    }

    /// The live configuration is today's loot: the ring table, tier for the chances, danger
    /// for the gear tier, the ordinary and boss profiles, every row plain, no item of its own.
    #[test]
    fn live_is_todays_loot() {
        for ring in 1..=RING_COUNT as u8 {
            assert_eq!(LIVE.ring_bp(ring), (ring_of(ring).gear_pct * 100, ring_of(ring).potion_pct * 100));
        }
        assert_eq!(LIVE.ring_bp(0), LIVE.ring_bp(1));
        assert_eq!(LIVE.ring_bp(30), LIVE.ring_bp(20));
        assert_eq!(LIVE.rows, PLAIN_ROWS);
        assert!(LIVE.items.is_empty());
        assert_eq!(LIVE.potions_by, None, "live potions follow the gear row");
        let c = crate::content::Content::shipped();
        let ord = GearFinish { q: Q_ORDINARY, e: Enchants::Full };
        let boss = GearFinish { q: Q_BOSS, e: Enchants::Full };
        for (i, d) in c.dungeons.iter().enumerate() {
            let kinds: Vec<u16> = std::iter::once(d.minion).chain(d.minions.iter().copied()).chain(d.elites.iter().copied()).chain([d.boss]).collect();
            for k in kinds {
                let b = c.monster(k).boss;
                let tier = d.tier;
                let danger = d.danger.max(d.tier);
                let r = LIVE.kill_rules(Some(c.dungeon(i as u8)), k, b, tier, danger);
                assert_eq!(r, KillRules { ring: tier, potion_ring: tier, gear_danger: danger, gear: if b { boss } else { ord } }, "{} {k}", d.id);
            }
        }
        for t in 1..=20u8 {
            assert_eq!(LIVE.kill_rules(None, 0, false, t, t), KillRules { ring: t, potion_ring: t, gear_danger: t, gear: ord });
            assert_eq!(LIVE.kill_rules(None, 0, true, t, t), KillRules { ring: t, potion_ring: t, gear_danger: t, gear: boss });
        }
        // Every design a dungeon or pool could give comes out plain.
        for &d in crate::acquisition::untiered_defs().iter() {
            assert_eq!(LIVE.item_finish(d), Finish::Plain);
        }
    }

    fn ring_of(t: u8) -> &'static Ring {
        ring(t)
    }

    #[test]
    fn drop_for_q_is_drop_for_with_the_old_profiles() {
        for i in 0..20_000u64 {
            let r = mix(i ^ 0xD20F);
            let (danger, boss, theme) = ((i % 20) as u8 + 1, i % 3 == 0, (i % 7) as u8);
            let q = if boss { Q_BOSS } else { Q_ORDINARY };
            assert_eq!(item::drop_for(danger, boss, Some((i % 22) as u8), theme, r), item::drop_for_q(danger, boss, Some((i % 22) as u8), theme, GearFinish { q, e: Enchants::Full }, r));
        }
    }

    /// The candidate holds Austin's numbers, raises nothing else, and picks dungeon rewards by
    /// encounter danger.
    #[test]
    fn candidate_is_the_directive() {
        let gear = [1100, 1150, 1200, 1250, 1300, 1350, 1400, 1450, 1500, 1500];
        for ring in 1..=20u8 {
            let (g, p) = CANDIDATE.ring_bp(ring);
            if ring <= 10 {
                assert_eq!((g, p), LIVE.ring_bp(ring), "ring {ring} as live");
            } else {
                assert_eq!((g, p), (gear[ring as usize - 11], 600), "ring {ring}");
            }
        }
        assert_eq!((CANDIDATE.chances_by, CANDIDATE.gear_tier_by), (Select::Danger, Select::Danger));
        assert_eq!(CANDIDATE.realm_gear, LIVE.realm_gear);
        assert_eq!(CANDIDATE.boss_gear, LIVE.boss_gear);
        assert_eq!(CANDIDATE.dungeon_gear.q, Q_BOSS);
        assert_eq!(CANDIDATE.potions_by, Some(Select::Tier));
        let c = crate::content::Content::shipped();
        let obs = c.dungeons.iter().position(|d| d.id == "dead-observatory").unwrap() as u8;
        let d = c.dungeon(obs);
        let r = CANDIDATE.kill_rules(Some(d), d.minion, false, d.tier, d.danger);
        assert_eq!((r.ring, r.potion_ring, r.gear_danger, r.gear.q), (12, 10, 12, Q_BOSS));
        // A danger 9 event dungeon: gear from ring 9 (10%: 15% with the Dungeon loot knob),
        // potions still ring 7's 7% (10.5% with the knob), as live.
        let vow = c.dungeons.iter().position(|d| d.id == "the-broken-vow").unwrap() as u8;
        let d = c.dungeon(vow);
        let r = CANDIDATE.kill_rules(Some(d), d.minion, false, d.tier, d.danger.max(d.tier));
        assert_eq!((r.ring, r.potion_ring), (9, 7));
        assert_eq!(CANDIDATE.kill_bp(&r), (1000, 700));
        assert_eq!(chance_per_10000(CANDIDATE.kill_bp(&r).1, 150, 100, 100, 100), 1050);
        // Rows by what they are.
        let key = |k: &str| c.items.by_key(k).unwrap().def;
        assert_eq!(CANDIDATE.item_finish(key("staff-event-horizon")), Finish::Fixed(2, Enchants::NoUnique));
        assert_eq!(CANDIDATE.item_finish(key("staff-dead-star")), Finish::Rolled(Q_SET, Enchants::Full));
        assert_eq!(CANDIDATE.item_finish(key("plan-forge-plan-8")), Finish::Plain);
        assert_eq!(row_kind(key("ring-heart-of-the-mountain")), RowKind::Set, "a shared set's ring");
        assert_eq!(row_kind(key("helm-crown-of-the-unbowed")), RowKind::Untiered);
        assert_eq!(CANDIDATE.item_finish(key("helm-crown-of-the-unbowed")), Finish::Rolled(Q_UNTIERED, Enchants::Full));
    }

    /// S45: under the candidate no dungeon's or realm monster's ordinary potion chance differs
    /// from live, for any enemy of any dungeon (the potion row is the tier's in both), while the
    /// gear row still follows encounter danger.
    #[test]
    fn candidate_potions_follow_tier_not_gear_danger() {
        let c = crate::content::Content::shipped();
        let mut moved = 0;
        for (i, d) in c.dungeons.iter().enumerate() {
            let danger = d.danger.max(d.tier);
            let kinds: Vec<u16> = std::iter::once(d.minion).chain(d.minions.iter().copied()).chain(d.elites.iter().copied()).chain([d.boss]).collect();
            for k in kinds {
                let b = c.monster(k).boss;
                let (l, n) = (LIVE.kill_rules(Some(c.dungeon(i as u8)), k, b, d.tier, danger), CANDIDATE.kill_rules(Some(c.dungeon(i as u8)), k, b, d.tier, danger));
                assert_eq!(LIVE.kill_bp(&l).1, CANDIDATE.kill_bp(&n).1, "{} {k}: potion chance as live", d.id);
                assert_eq!(n.ring, danger, "{}: gear row by danger", d.id);
                moved += (n.ring != l.ring) as u32;
            }
        }
        assert!(moved > 0, "the gear row still moves somewhere");
        for t in 1..=RING_COUNT as u8 {
            assert_eq!(LIVE.kill_bp(&LIVE.kill_rules(None, 0, false, t, t)).1, CANDIDATE.kill_bp(&CANDIDATE.kill_rules(None, 0, false, t, t)).1);
        }
        // Live: `kill_bp` is `ring_bp` of the one row, for every kill.
        for t in 1..=RING_COUNT as u8 {
            for dg in t..=RING_COUNT as u8 {
                let r = LIVE.kill_rules(None, 0, false, t, dg);
                assert_eq!(LIVE.kill_bp(&r), LIVE.ring_bp(r.ring));
            }
        }
    }

    /// A boss's rule beats its dungeon's, the dungeon's beats the configuration, and a row's
    /// own finish beats them all; and they survive writing and reading world.json.
    #[test]
    fn rules_override_in_order_and_round_trip() {
        let mut c = crate::content::Content::shipped();
        let i = c.dungeons.iter().position(|d| d.id == "dead-observatory").unwrap();
        let (minion, boss) = (c.dungeons[i].minion, c.dungeons[i].boss);
        c.dungeons[i].rule = LootRule { chances_by: Some(Select::Danger), gear_tier_by: Some(Select::Tier), potions_by: None, gear: Some(GearFinish { q: Q_BOSS, e: Enchants::NoUnique }), rows: Some(Finish::Rolled(Q_UNTIERED, Enchants::Full)) };
        c.dungeons[i].boss_rules.push((boss, LootRule { chances_by: Some(Select::Tier), gear_tier_by: None, potions_by: Some(Select::Danger), gear: Some(GearFinish { q: Q_UNTIERED, e: Enchants::None }), rows: Some(Finish::Fixed(3, Enchants::NoUnique)) }));
        let row = c.dungeons[i].loot.iter().position(|l| l.from == boss).unwrap();
        c.dungeons[i].loot[row].finish = Finish::Plain;
        let files = c.to_files();
        let back = crate::content::Content::parse(&files).expect("parses");
        assert_eq!(back.dungeons[i].rule, c.dungeons[i].rule);
        assert_eq!(back.dungeons[i].boss_rules, c.dungeons[i].boss_rules);
        assert_eq!(back.dungeons[i].loot, c.dungeons[i].loot);
        assert_eq!(back.to_files(), files);
        let d = &back.dungeons[i];
        let m = LIVE.kill_rules(Some(d), minion, false, d.tier, d.danger);
        assert_eq!((m.ring, m.gear_danger, m.gear), (d.danger, d.tier, GearFinish { q: Q_BOSS, e: Enchants::NoUnique }));
        let b = LIVE.kill_rules(Some(d), boss, true, d.tier, d.danger);
        assert_eq!((b.ring, b.gear_danger, b.gear), (d.tier, d.tier, GearFinish { q: Q_UNTIERED, e: Enchants::None }));
        // Potions: the minion's follow the dungeon's `chances_by` (no `potions_by` anywhere);
        // the boss's own `potions_by` beats its own `chances_by`.
        assert_eq!((m.potion_ring, b.potion_ring), (d.danger, d.danger));
        assert_eq!(CANDIDATE.kill_rules(Some(d), boss, true, d.tier, d.danger).potion_ring, d.danger, "a boss's potions_by beats the configuration's");
        // Rows: the row's own Plain; another of the boss's rows, the boss's; a minion's, the
        // dungeon's.
        assert_eq!(LIVE.row_finish(d, &d.loot[row], None, d.loot[row].def), Finish::Plain);
        let other = d.loot.iter().enumerate().find(|(n, l)| *n != row && l.from == boss).unwrap().1;
        assert_eq!(LIVE.row_finish(d, other, None, other.def), Finish::Fixed(3, Enchants::NoUnique));
        let mrow = d.loot.iter().find(|l| l.from != boss).unwrap();
        assert_eq!(LIVE.row_finish(d, mrow, None, mrow.def), Finish::Rolled(Q_UNTIERED, Enchants::Full));
    }

    #[test]
    fn rule_fields_are_checked() {
        let mut c = crate::content::Content::shipped();
        let base = c.to_files();
        let bad = |world: String| crate::content::Content::parse(&crate::content::Files { world, ..base.clone() }).is_err();
        let w = base.world.replacen("\"id\": \"dead-observatory\",", "\"id\": \"dead-observatory\", \"chances_by\": \"level\",", 1);
        assert_ne!(w, base.world);
        assert!(bad(w));
        let w = base.world.replacen("\"id\": \"dead-observatory\",", "\"id\": \"dead-observatory\", \"boss_loot\": [{\"enemy\": \"the-last-astronomer\", \"quality\": \"boss\"}],", 1);
        assert!(bad(w), "a boss rule's unknown field");
        let w = base.world.replacen("\"id\": \"dead-observatory\",", "\"id\": \"dead-observatory\", \"boss_loot\": [{\"enemy\": \"the-last-astronomer\", \"chances_by\": \"danger\"}],", 1);
        let ok = crate::content::Content::parse(&crate::content::Files { world: w, ..base.clone() }).expect("a boss rule parses");
        let i = ok.dungeons.iter().position(|d| d.id == "dead-observatory").unwrap();
        assert_eq!(ok.dungeons[i].boss_rules[0].1.chances_by, Some(Select::Danger));
        c.dungeons.clear();
    }

    /// The six signature unique rewards are in no class's general Untiered pool, and nothing
    /// else left it: every other item a class could draw before still draws, weight 1.
    #[test]
    fn signature_uniques_are_out_of_the_general_pool() {
        let _c = crate::content::Content::shipped();
        let six: Vec<DefId> = crate::acquisition::ASSIGNED.iter().filter(|a| a.signature).map(|a| _c.items.by_key(a.key).unwrap().def).collect();
        assert_eq!(six.len(), 6);
        for &k in crate::class::PLAYABLE.iter() {
            let pool: Vec<DefId> = item::ut_pool(k).iter().map(|e| item::def_id(e.0)).collect();
            let all: Vec<DefId> = item::ut_for(k).iter().map(|&g| item::def_id(g)).collect();
            assert!(six.iter().all(|d| !pool.contains(d)), "class {k}");
            assert_eq!(pool, all.into_iter().filter(|d| !six.contains(d)).collect::<Vec<_>>(), "class {k}: only the six left");
        }
        for &d in &six {
            assert_eq!(row_kind(d), RowKind::Signature);
            assert!(crate::acquisition::is_signature(d));
        }
    }

    #[test]
    fn pools_and_finishes_round_trip_through_the_files() {
        let mut c = crate::content::Content::shipped();
        let before = c.to_files();
        let d0 = c.dungeons.iter().position(|d| !d.loot.is_empty()).unwrap();
        let def = c.dungeons[d0].loot[0].def;
        c.pools.push(Pool { id: "test-pool".into(), kind: PoolKind::Exceptional, entries: vec![(def, 3)], finish: Finish::Rolled(Q_BOSS, Enchants::NoUnique) });
        c.pool_rolls.push(PoolRoll { pool: 0, at: RollAt::Anywhere, per_1000: 2, bosses_only: true });
        c.pool_rolls.push(PoolRoll { pool: 0, at: RollAt::Event(2), per_1000: 7, bosses_only: false });
        c.dungeons[d0].loot[0].finish = Finish::Fixed(2, Enchants::None);
        if c.dungeons[d0].loot.len() > 1 {
            c.dungeons[d0].loot[1].finish = Finish::Rolled(Quality { odds: pct4([10, 20, 30, 1]), least: 1 }, Enchants::Full);
            c.dungeons[d0].loot[1].pool = Some(0);
            c.dungeons[d0].loot[1].def = 0;
        }
        let files = c.to_files();
        assert_ne!(files, before);
        let back = crate::content::Content::parse(&files).expect("parses");
        assert_eq!(back.pools, c.pools);
        assert_eq!(back.pool_rolls, c.pool_rolls);
        assert_eq!(back.dungeons[d0].loot, c.dungeons[d0].loot);
        assert_eq!(back.to_files(), files);
    }

    #[test]
    fn finishes_do_what_they_say() {
        let c = crate::content::Content::shipped();
        let def = c.dungeons.iter().flat_map(|d| &d.loot).map(|l| l.def).find(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.slot <= item::RING)).unwrap();
        let base = item::def_gear(def);
        assert_eq!(Finish::Plain.apply(base, 7), base);
        for r in 0..300u64 {
            let x = item::item(Finish::Fixed(2, Enchants::None).apply(base, mix(r))).unwrap();
            assert_eq!(x.mods.rarity, 2);
            assert!(x.mods.iter().all(|e| e.kind == 0), "no enchantments");
            assert_eq!(item::def_id(item::plain_gear(Finish::Fixed(2, Enchants::None).apply(base, mix(r)))), def, "still itself");
            let y = item::item(Finish::Fixed(3, Enchants::NoUnique).apply(base, mix(r))).unwrap();
            assert_eq!(y.mods.rarity, 3);
            assert!(y.mods.iter().all(|e| e.kind == 0 || !e.def().unique()), "no unique");
            let z = item::item(Finish::Rolled(Q_UNTIERED, Enchants::Full).apply(base, mix(r))).unwrap();
            assert!(z.mods.rarity >= 2);
        }
        // A pool draws by weight and finishes what it draws.
        let pool = Pool { id: "p".into(), kind: PoolKind::Boss, entries: vec![(def, 1)], finish: Finish::Fixed(1, Enchants::Full) };
        assert_eq!(item::item(pool.draw(3).unwrap()).unwrap().mods.rarity, 1);
    }

    #[test]
    fn pool_rolls_match_their_place() {
        let k = KillPlace { kind: 5, boss: true, region: Some(2), dungeon: None, event: 0 };
        let roll = |at, bosses_only| PoolRoll { pool: 0, at, per_1000: 1000, bosses_only };
        assert!(roll(RollAt::Enemy(5), false).applies(&k));
        assert!(!roll(RollAt::Enemy(6), false).applies(&k));
        assert!(roll(RollAt::Region(2), true).applies(&k));
        assert!(!roll(RollAt::Dungeon(0), false).applies(&k));
        assert!(!roll(RollAt::Event(0), false).applies(&k));
        assert!(roll(RollAt::Event(1), false).applies(&KillPlace { event: 1, ..k }));
        assert!(!roll(RollAt::Event(2), false).applies(&KillPlace { event: 1, ..k }));
        assert!(!roll(RollAt::Anywhere, true).applies(&KillPlace { boss: false, ..k }));
    }

    /// Amendment A §3: the table's absolute shares come back to Austin's numbers.
    #[test]
    fn amendment_a3_table_matches_austins_shares() {
        let want: [(u8, [f64; 5]); 11] = [
            (1, [85.0, 13.0, 1.95, 0.049, 0.001]),
            (3, [80.0, 17.0, 2.9, 0.098, 0.002]),
            (5, [75.0, 20.0, 4.8, 0.195, 0.005]),
            (7, [70.0, 23.0, 6.65, 0.34, 0.01]),
            (9, [65.0, 26.0, 8.45, 0.53, 0.02]),
            (11, [60.0, 28.0, 11.2, 0.77, 0.03]),
            (13, [55.0, 30.0, 13.8, 1.15, 0.05]),
            (15, [50.0, 32.0, 16.2, 1.72, 0.08]),
            (17, [45.0, 34.0, 18.5, 2.38, 0.12]),
            (19, [40.0, 36.0, 21.0, 2.8, 0.2]),
            (20, [35.0, 38.0, 23.2, 3.5, 0.3]),
        ];
        let share = |q: Quality| {
            let mut p = [0.0; 5];
            let mut reach = 100.0;
            for r in 0..4 {
                let o = q.odds[r] as f64 / ODDS_SCALE as f64;
                p[r] = reach * (1.0 - o);
                reach *= o;
            }
            p[4] = reach;
            p
        };
        for (d, w) in want {
            for dd in [d, if d < 19 { d + 1 } else { d }] {
                let got = share(AMD_A3_ORDINARY[dd as usize - 1]);
                for r in 0..5 {
                    assert!((got[r] - w[r]).abs() < 0.0001, "danger {dd} rarity {r}: {} vs {}", got[r], w[r]);
                }
            }
        }
        // Bosses: never below the ordinary table at the same danger.
        for d in 0..RING_COUNT {
            assert!(share(AMD_A3_BOSS[d])[3] + share(AMD_A3_BOSS[d])[4] >= share(AMD_A3_ORDINARY[d])[3] + share(AMD_A3_ORDINARY[d])[4]);
        }
    }

    /// The rarity candidates change only gear rarity: chances, rows and live stay put, and a
    /// dungeon's own gear rule still wins.
    #[test]
    fn rarity_candidates_change_only_rarity() {
        for c in [&RARITY_A, &RARITY_B] {
            assert_eq!((c.gear_bp, c.potion_bp, c.rows, c.chances_by, c.potions_by), (LIVE.gear_bp, LIVE.potion_bp, LIVE.rows, LIVE.chances_by, LIVE.potions_by));
            let r = c.kill_rules(None, 0, false, 3, 3);
            assert_eq!(r.gear.q, AMD_A3_ORDINARY[2]);
        }
        assert_eq!(RARITY_A.kill_rules(None, 0, true, 3, 3).gear.q, Q_BOSS, "A leaves bosses live");
        assert_eq!(RARITY_B.kill_rules(None, 0, true, 3, 3).gear.q, AMD_A3_BOSS[2]);
        assert_eq!(LIVE.kill_rules(None, 0, false, 3, 3).gear.q, Q_ORDINARY);
        assert_eq!(config("rarity-a").map(|c| c.id), Some("rarity-a"));
    }
}
