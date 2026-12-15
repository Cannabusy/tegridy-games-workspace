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

/// A rarity distribution: from rarity `least`, the chance in percent of each step up
/// (Uncommon, Rare, Legendary, Divine), each tried only if the one before it succeeded.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Quality {
    pub odds: [u32; 4],
    pub least: u8,
}

/// An ordinary monster's gear.
pub const Q_ORDINARY: Quality = Quality { odds: [40, 35, 25, 2], least: 0 };
/// A boss's gear.
pub const Q_BOSS: Quality = Quality { odds: [70, 50, 35, 6], least: 0 };
/// An Untiered piece: at least Rare.
pub const Q_UNTIERED: Quality = Quality { odds: [100, 100, 40, 10], least: 2 };
/// The Abyss's last boss: the killer's own piece (at least Rare, Legendary half the time).
pub const Q_FINAL_OWN_BEST: Quality = Quality { odds: [100, 100, 50, 25], least: 2 };
/// The Abyss's last boss: its other two pieces (at least Uncommon).
pub const Q_FINAL_OTHER: Quality = Quality { odds: [100, 50, 35, 10], least: 1 };
/// Always Common.
pub const Q_COMMON: Quality = Quality { odds: [0; 4], least: 0 };

/// The named profiles, for content files (`"quality": "boss"`) and exports.
pub const QUALITIES: [(&str, Quality); 6] = [
    ("ordinary", Q_ORDINARY),
    ("boss", Q_BOSS),
    ("untiered", Q_UNTIERED),
    ("final-own", Q_FINAL_OWN_BEST),
    ("final-other", Q_FINAL_OTHER),
    ("common", Q_COMMON),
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
    /// As designed, Common with no enchantments: what every table row gave until rows could
    /// say otherwise (and still give when they say nothing).
    #[default]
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
            Finish::Plain => base,
            Finish::Rolled(q, e) => item::finish(base, q, e, r),
            Finish::Fixed(rarity, e) => item::finish(base, Quality { odds: [0; 4], least: rarity }, e, r),
        }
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
pub fn pool_drops(pools: &[Pool], rolls: &[PoolRoll], place: &KillPlace, lucky: u32, luck: u32, g: u64, out: &mut Vec<Gear>) {
    for (n, roll) in rolls.iter().enumerate().filter(|(_, r)| r.applies(place)) {
        let salt = (n as u64 + 1) << 24;
        if below(mix(g ^ 0x9001_0000 ^ salt), 1000) < table_per_1000(roll.per_1000, lucky, luck) {
            if let Some(x) = pools.get(roll.pool as usize).and_then(|p| p.draw(mix(g ^ 0x9002_0000 ^ salt))) {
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
        let w: Vec<u32> = self.entries.iter().map(|e| e.1).collect();
        let i = pick(&w, mix(r ^ 0x9001))?;
        Some(finish.apply(item::def_gear(self.entries[i].0), mix(r ^ 0x9002)))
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
        // Nothing in the pack changed how it drops: every row still gives its own item plain.
        let c = crate::content::Content::shipped();
        assert!(c.dungeons.iter().flat_map(|d| &d.loot).all(|l| l.finish == Finish::Plain && l.pool.is_none()));
        assert!(c.pools.is_empty() && c.pool_rolls.is_empty());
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
            c.dungeons[d0].loot[1].finish = Finish::Rolled(Quality { odds: [10, 20, 30, 1], least: 1 }, Enchants::Full);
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
}
