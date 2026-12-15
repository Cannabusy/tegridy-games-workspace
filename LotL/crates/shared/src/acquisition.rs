//! Untiered acquisition classes (Austin, "Protocol 107 Completion Review" §4, 2026-12-15).
//!
//! Every Untiered item has one **acquisition class**: what kind of place it is meant to come
//! from. The class is data. A few items have theirs **assigned** here, by intent (`ASSIGNED`);
//! every other item's class is **derived** from the sources it has today
//! (`class_of`): the general Untiered pool, content pools, dungeon table rows and recipes. So
//! an item added later gets a class without anyone writing one, and the source register
//! (`docs/untiered-source-register.md`, `lw_kernel::sources`) lists it.
//!
//! An item assigned any class but `General` is kept out of the general Untiered pool
//! (`item::ut_pool`, drawn by world event bosses and the Abyss's last boss): that is how the
//! six signature unique rewards stay in their bosses' tables only. Nothing else moves between
//! pools here.

use crate::item::{self, DefId};

/// What kind of place an Untiered item is meant to come from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash, PartialOrd, Ord)]
pub enum Acq {
    /// The general Untiered pool (world event bosses, the Abyss's last boss).
    General,
    /// A region's pool (monsters of one kind of region out in the realm).
    Regional,
    /// One dungeon: its monsters, a dungeon pool.
    Dungeon,
    /// One boss (or a few named bosses): its own table rows or pool.
    BossExclusive,
    /// World events: an event pool.
    Event,
    /// A holiday season, a seasonal collectible: its identity is fixed.
    Seasonal,
    /// Exceptional drops, each set on its own.
    Megarare,
    /// Only made, at the Forge, from a recipe.
    CraftedExclusive,
    /// No longer dropped or made: kept for the copies that exist.
    Legacy,
}

pub const ACQS: [(&str, Acq); 9] = [
    ("general", Acq::General),
    ("regional", Acq::Regional),
    ("dungeon", Acq::Dungeon),
    ("boss-exclusive", Acq::BossExclusive),
    ("event", Acq::Event),
    ("seasonal", Acq::Seasonal),
    ("megarare", Acq::Megarare),
    ("crafted-exclusive", Acq::CraftedExclusive),
    ("legacy", Acq::Legacy),
];

pub fn acq_name(a: Acq) -> &'static str {
    ACQS.iter().find(|(_, x)| *x == a).map_or("?", |(n, _)| n)
}

/// An Untiered item whose class is set by intent, not worked out from its sources.
#[derive(Clone, Copy, Debug)]
pub struct Assigned {
    /// Its `items.json` key (never renamed: `item::KEPT_KEY_NAMES`).
    pub key: &'static str,
    pub class: Acq,
    /// One of the signature unique rewards: its quality is fixed or set on its own
    /// (`loot::RowProfiles::signature`), and it never enters a generic pool.
    pub signature: bool,
    /// Why, and who decided.
    pub why: &'static str,
}

/// The assigned classes. The six signature unique rewards (Austin, Protocol 107 §3 and the
/// completion review §4: they must not enter generic loot pools): each drops from its own
/// dungeon's boss table only (and Event Horizon also from its plan-only Forge recipe, an
/// approved alternate path the register lists).
pub const ASSIGNED: [Assigned; 6] = [
    Assigned { key: "poison-vial-of-black-rot", class: Acq::BossExclusive, signature: true, why: "signature unique of the Quarantine Sector (Patient Zero); Austin, completion review §4" },
    Assigned { key: "staff-event-horizon", class: Acq::BossExclusive, signature: true, why: "signature unique of the Dead Observatory (The Last Astronomer), plus its plan-only recipe; Austin, completion review §4" },
    Assigned { key: "greatsword-realitybreaker", class: Acq::BossExclusive, signature: true, why: "signature unique of Convergence (The Architect); Austin, completion review §4" },
    Assigned { key: "orb-the-origin", class: Acq::BossExclusive, signature: true, why: "signature unique of Convergence (The Architect); Austin, completion review §4" },
    Assigned { key: "robe-mantle-of-creation", class: Acq::BossExclusive, signature: true, why: "signature unique of Convergence (The Architect); Austin, completion review §4" },
    Assigned { key: "ring-architect-s-seal", class: Acq::BossExclusive, signature: true, why: "signature unique of Convergence (The Architect); Austin, completion review §4" },
];

/// Every Untiered design, in `item::UT_ITEMS` order.
pub fn untiered_defs() -> Vec<DefId> {
    let mut out = Vec::with_capacity(item::UT_ITEMS.len());
    for (i, &(slot, family, _)) in item::UT_ITEMS.iter().enumerate() {
        let n = item::UT_ITEMS[..i].iter().filter(|e| e.0 == slot && e.1 == family).count() as u8;
        if let Some(g) = item::ut(slot, family, n) {
            out.push(item::def_id(g));
        }
    }
    out
}

/// The assigned designs, found once by key.
fn assigned_defs() -> &'static [(DefId, &'static Assigned)] {
    static DEFS: std::sync::OnceLock<Vec<(DefId, &'static Assigned)>> = std::sync::OnceLock::new();
    DEFS.get_or_init(|| {
        let defs = untiered_defs();
        ASSIGNED.iter().filter_map(|a| defs.iter().copied().find(|&d| item::def_key(d).as_deref() == Some(a.key)).map(|d| (d, a))).collect()
    })
}

/// `def`'s assigned class, if it has one.
pub fn assigned(def: DefId) -> Option<&'static Assigned> {
    assigned_defs().iter().find(|(d, _)| *d == def).map(|(_, a)| *a)
}

/// May `def` stand in the general Untiered pool? Unless it is assigned another class.
pub fn in_general_pool(def: DefId) -> bool {
    assigned(def).is_none_or(|a| a.class == Acq::General)
}

/// One of the signature unique rewards?
pub fn is_signature(def: DefId) -> bool {
    assigned(def).is_some_and(|a| a.signature)
}

/// Every design the general Untiered pool can give some class.
pub fn general_pool() -> std::collections::BTreeSet<DefId> {
    crate::class::PLAYABLE.iter().flat_map(|&k| item::ut_pool(k)).map(|(g, _)| item::def_id(g)).collect()
}

/// An Untiered item's class: its assigned one, or the one its sources today give it. In the
/// general pool: general. Else, by what it has: a region pool, regional; an event pool, event
/// (a holiday-only roll: seasonal); an exceptional pool, megarare; a dungeon pool or a table row
/// left by a dungeon monster that is not a boss, dungeon; table rows or pools of bosses only,
/// boss-exclusive; a recipe only, crafted-exclusive; nothing, legacy.
pub fn class_of(def: DefId, c: &crate::content::Content, general: &std::collections::BTreeSet<DefId>) -> Acq {
    use crate::loot::{PoolKind, RollAt};
    if let Some(a) = assigned(def) {
        return a.class;
    }
    if general.contains(&def) {
        return Acq::General;
    }
    let mut kinds: Vec<Acq> = Vec::new();
    for (p, pool) in c.pools.iter().enumerate().filter(|(_, p)| p.entries.iter().any(|e| e.0 == def)) {
        let rolls: Vec<_> = c.pool_rolls.iter().filter(|r| r.pool as usize == p).collect();
        kinds.push(match pool.kind {
            PoolKind::Untiered => Acq::General,
            PoolKind::Region => Acq::Regional,
            PoolKind::Event if !rolls.is_empty() && rolls.iter().all(|r| r.at == RollAt::Event(2)) => Acq::Seasonal,
            PoolKind::Event => Acq::Event,
            PoolKind::Exceptional => Acq::Megarare,
            PoolKind::Dungeon => Acq::Dungeon,
            PoolKind::Boss => Acq::BossExclusive,
        });
        // A dungeon row may name the pool too.
        for d in &c.dungeons {
            for l in d.loot.iter().filter(|l| l.pool == Some(p as u16)) {
                kinds.push(if c.monster(l.from).boss { Acq::BossExclusive } else { Acq::Dungeon });
            }
        }
    }
    for d in &c.dungeons {
        for l in d.loot.iter().filter(|l| l.pool.is_none() && l.def == def) {
            kinds.push(if c.monster(l.from).boss { Acq::BossExclusive } else { Acq::Dungeon });
        }
    }
    // The first of these it has, in this order: the widest source names it.
    for a in [Acq::General, Acq::Regional, Acq::Event, Acq::Seasonal, Acq::Megarare, Acq::Dungeon, Acq::BossExclusive] {
        if kinds.contains(&a) {
            return a;
        }
    }
    if c.blueprints.iter().any(|b| b.def == def) {
        return Acq::CraftedExclusive;
    }
    Acq::Legacy
}
