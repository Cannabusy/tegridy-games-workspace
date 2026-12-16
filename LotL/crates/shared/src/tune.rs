//! Live tuning: numbers an admin can change on a running world from the dev client
//! (`lotl-dev`), without a restart or a new build.
//!
//! Each knob is a whole number with a default, a range and a tab it shows under. The kernel
//! reads them where the matching rule is (`World::tune`); a knob at its default changes
//! nothing, so a world nobody has tuned plays exactly as the constants say.
//!
//! The server sends every player the whole table when they join and whenever it changes
//! (`S_LIVE`), because a few knobs change what the client predicts for itself: move speed,
//! fire rate, mana cost and cooldown. The rest only matter on the server, but one table is
//! simpler than two.
//!
//! Boosts are timed multipliers on top (XP, loot, materials, daily gold): the server turns
//! them on and off by the clock; the kernel only sees the percentage.
//!
//! Saved as `key = value` lines (`tuning.cfg` beside `users.tsv`), defaults left out, so a
//! knob added later starts at its default and one removed is ignored.

use crate::class::CLASS_COUNT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    Pct,
    Secs,
    Num,
    Gold,
    Flag,
}

impl Unit {
    pub fn suffix(self) -> &'static str {
        match self {
            Unit::Pct => "%",
            Unit::Secs => "s",
            Unit::Gold => "g",
            Unit::Num | Unit::Flag => "",
        }
    }
}

pub struct Knob {
    pub key: &'static str,
    pub tab: usize,
    pub label: &'static str,
    pub def: i32,
    pub min: i32,
    pub max: i32,
    pub step: i32,
    pub unit: Unit,
}

pub const TABS: [&str; 8] = ["World", "Combat", "Loot", "Economy", "Realms", "Dungeons", "Permadeath", "Softcore"];
pub const T_WORLD: usize = 0;
pub const T_COMBAT: usize = 1;
pub const T_LOOT: usize = 2;
pub const T_ECONOMY: usize = 3;
pub const T_REALMS: usize = 4;
pub const T_DUNGEONS: usize = 5;
pub const T_PERMADEATH: usize = 6;
pub const T_SOFTCORE: usize = 7;

const fn k(key: &'static str, tab: usize, label: &'static str, def: i32, min: i32, max: i32, step: i32, unit: Unit) -> Knob {
    Knob { key, tab, label, def, min, max, step, unit }
}

// World
pub const XP: usize = 0;
pub const MON_HP: usize = 1;
pub const MON_DMG: usize = 2;
pub const MON_SPEED: usize = 3;
pub const MON_SIGHT: usize = 4;
pub const MON_RESPAWN: usize = 5;
pub const ROAMERS: usize = 6;
pub const RESPAWN: usize = 7;
// Combat
pub const DMG: usize = 8;
pub const ABILITY: usize = 9;
pub const HEAL: usize = 10;
pub const RATE: usize = 11;
pub const SPEED: usize = 12;
pub const MANA: usize = 13;
pub const COOLDOWN: usize = 14;
// Loot
pub const GEAR: usize = 15;
pub const POTIONS: usize = 16;
pub const MATS: usize = 17;
pub const ELIXIRS: usize = 18;
pub const POUCH: usize = 19;
pub const PORTALS: usize = 20;
pub const DUNGEON_LOOT: usize = 21;
pub const BAG_SECS: usize = 22;
pub const LOOT_SHARE: usize = 23;
pub const XP_SHARE: usize = 24;
// Economy
pub const DAILY_GOLD: usize = 25;
pub const START_GOLD: usize = 26;
pub const TAX: usize = 27;
pub const BUY_LIMITS: usize = 28;
pub const BUY_HOURS: usize = 29;
pub const DRIFT_SECS: usize = 30;
// Realms
pub const ELITES: usize = 31;
pub const COLLAPSE: usize = 32;
pub const WARN_SECS: usize = 33;
pub const ABYSS_SECS: usize = 34;
pub const IDLE_SECS: usize = 35;
pub const REALM_CAP: usize = 36;
// Dungeons
pub const PARTY_HP: usize = 37;
pub const DUNGEON_CAP: usize = 38;
pub const ABYSS_CAP: usize = 39;
pub const DUNGEON_HP: usize = 40;
pub const DUNGEON_DMG: usize = 41;
pub const DUNGEON_SECS: usize = 42;
pub const CLEARED_SECS: usize = 43;
// Combat, added later (indices never move).
/// Healing a character takes in at full strength each second, in percent of its class's
/// cap (`class::HEAL_CAP_PCT`).
pub const HEAL_CAP: usize = 44;
/// In combat (hit within `COMBAT_SECS`), Vitality heals at this percent of its normal speed.
/// Nothing else is slowed: potions, abilities, life steal, Healing and mana are untouched.
pub const COMBAT_REGEN: usize = 45;
pub const COMBAT_SECS: usize = 46;

const G: i32 = crate::town::GOLD_SCALE as i32;

/// Every knob, in the order the dev client shows them. Never renumber: the index is what
/// goes on the wire (a change bumps `PROTOCOL`), the key is what is saved.
/// Reward multipliers by character mode (Austin, 2026-12-14): fourteen knobs for permadeath
/// from `MODE_BASE`, then fourteen for softcore. The first of each is the mode's multiplier
/// for everything; each of the others is one reward category, and overrides it unless it is
/// below zero ("follows All rewards": shown as -5%, one step under 0). `Tune::mode_pct` reads them. A reward is put in one
/// category and scaled once.
pub const MODE_BASE: usize = 47;
// Combat candidates of DR-12 (2026-12-16), after the mode knobs; both off by default, so a
// world nobody has tuned plays as before. docs/class-druid-bard-dr12-2026-12-16.md.
/// 1: a Druid's Wolf and Bear Charms give the candidate rows `wolf-c` and `bear-c` of
/// world.json's `forms` instead of `wolf` and `bear`; 2: the Hawk Charm gives `hawk-c` too.
pub const DRUID_FORMS_C: usize = 75;
/// Inspired (the Bard's Ballad) also adds this percent to weapon damage (0: range only).
pub const INSPIRED_DMG: usize = 76;
pub const MODE_FIELDS: usize = 14;
pub const M_ALL: usize = 0;
pub const M_XP: usize = 1;
pub const M_GEAR: usize = 2;
pub const M_RARE: usize = 3;
pub const M_UT: usize = 4;
pub const M_SET: usize = 5;
pub const M_ELIXIR: usize = 6;
pub const M_PLAN: usize = 7;
pub const M_GATHER: usize = 8;
pub const M_BOSS_MATS: usize = 9;
pub const M_EVENT: usize = 10;
pub const M_GOLD: usize = 11;
pub const M_QUEST: usize = 12;
pub const M_SEASON: usize = 13;

pub const KNOBS: [Knob; 77] = [
    k("xp", T_WORLD, "XP", 100, 0, 1000, 10, Unit::Pct),
    k("enemy_hp", T_WORLD, "Enemy health", 100, 10, 1000, 10, Unit::Pct),
    k("enemy_dmg", T_WORLD, "Enemy damage", 100, 0, 1000, 10, Unit::Pct),
    k("enemy_speed", T_WORLD, "Enemy speed", 100, 25, 300, 5, Unit::Pct),
    k("enemy_sight", T_WORLD, "Enemy sight", 100, 25, 300, 10, Unit::Pct),
    k("enemy_respawn", T_WORLD, "Enemy respawn", 20, 1, 600, 5, Unit::Secs),
    k("roamers", T_WORLD, "Roamers (new realms)", 100, 0, 300, 10, Unit::Pct),
    k("respawn", T_WORLD, "Player respawn", 6, 0, 60, 1, Unit::Secs),
    k("dmg", T_COMBAT, "Weapon damage", 100, 0, 1000, 10, Unit::Pct),
    k("ability", T_COMBAT, "Ability damage", 100, 0, 1000, 10, Unit::Pct),
    k("heal", T_COMBAT, "Healing", 100, 0, 1000, 10, Unit::Pct),
    k("rate", T_COMBAT, "Fire rate", 100, 25, 400, 5, Unit::Pct),
    k("speed", T_COMBAT, "Move speed", 100, 25, 300, 5, Unit::Pct),
    k("mana", T_COMBAT, "Mana cost", 100, 0, 400, 10, Unit::Pct),
    k("cooldown", T_COMBAT, "Ability cooldown", 100, 10, 400, 10, Unit::Pct),
    k("gear", T_LOOT, "Gear drops", 100, 0, 1000, 10, Unit::Pct),
    k("potions", T_LOOT, "Potion drops", 100, 0, 1000, 10, Unit::Pct),
    k("materials", T_LOOT, "Material drops", 100, 0, 1000, 10, Unit::Pct),
    k("elixirs", T_LOOT, "Elixir drops", 100, 0, 1000, 10, Unit::Pct),
    k("pouch", T_LOOT, "Gold pouch drops", 100, 0, 1000, 10, Unit::Pct),
    k("portals", T_LOOT, "Dungeon portal drops", 100, 0, 1000, 10, Unit::Pct),
    k("dungeon_loot", T_LOOT, "Dungeon loot", 150, 0, 1000, 10, Unit::Pct),
    k("bag_secs", T_LOOT, "Bag lifetime", 120, 10, 600, 10, Unit::Secs),
    k("loot_share", T_LOOT, "Loot share line", 5, 0, 100, 1, Unit::Pct),
    k("xp_share", T_LOOT, "Helper XP", 50, 0, 100, 5, Unit::Pct),
    k("daily_gold", T_ECONOMY, "Daily gold", 25 * G, 0, 100_000 * G, 5 * G, Unit::Gold),
    k("start_gold", T_ECONOMY, "Starting gold", 0, 0, 100_000 * G, 50 * G, Unit::Gold),
    k("tax", T_ECONOMY, "Market tax", 2, 0, 50, 1, Unit::Pct),
    k("buy_limits", T_ECONOMY, "Buy limits", 100, 10, 1000, 10, Unit::Pct),
    k("buy_hours", T_ECONOMY, "Buy limit window", 4, 1, 48, 1, Unit::Num),
    k("drift_secs", T_ECONOMY, "Price drift every", 300, 30, 3600, 30, Unit::Secs),
    k("elites", T_REALMS, "Elites to close", 90, 1, 999, 5, Unit::Num),
    k("collapse", T_REALMS, "Realms collapse", 1, 0, 1, 1, Unit::Flag),
    k("warn_secs", T_REALMS, "Close warning", 30, 5, 600, 5, Unit::Secs),
    k("abyss_secs", T_REALMS, "Abyss time", 900, 60, 3600, 60, Unit::Secs),
    k("idle_secs", T_REALMS, "Empty realm closes", 120, 10, 3600, 10, Unit::Secs),
    k("realm_cap", T_REALMS, "Realm cap", 200, 1, 200, 10, Unit::Num),
    k("party_hp", T_DUNGEONS, "Health per player", 70, 0, 300, 10, Unit::Pct),
    k("dungeon_cap", T_DUNGEONS, "Dungeon cap", 50, 1, 200, 5, Unit::Num),
    k("abyss_cap", T_DUNGEONS, "Abyss cap", 200, 1, 200, 10, Unit::Num),
    k("dungeon_hp", T_DUNGEONS, "Enemy health", 100, 10, 1000, 10, Unit::Pct),
    k("dungeon_dmg", T_DUNGEONS, "Enemy damage", 100, 0, 1000, 10, Unit::Pct),
    k("dungeon_secs", T_DUNGEONS, "Time limit", 600, 60, 3600, 60, Unit::Secs),
    k("cleared_secs", T_DUNGEONS, "Close after clear", 40, 5, 600, 5, Unit::Secs),
    k("heal_cap", T_COMBAT, "Healing cap", 100, 10, 1000, 10, Unit::Pct),
    k("combat_regen", T_COMBAT, "Regen in combat", 50, 0, 100, 5, Unit::Pct),
    k("combat_secs", T_COMBAT, "In combat for", crate::status::IN_COMBAT_SECS as i32, 0, 60, 1, Unit::Secs),    k("pd_all", T_PERMADEATH, "All rewards", 100, 0, 1000, 5, Unit::Pct),
    k("pd_xp", T_PERMADEATH, "Experience", -5, -5, 1000, 5, Unit::Pct),
    k("pd_gear", T_PERMADEATH, "Ordinary equipment", -5, -5, 1000, 5, Unit::Pct),
    k("pd_rare", T_PERMADEATH, "Rare equipment (T7+)", -5, -5, 1000, 5, Unit::Pct),
    k("pd_untiered", T_PERMADEATH, "Untiered equipment", -5, -5, 1000, 5, Unit::Pct),
    k("pd_set", T_PERMADEATH, "Set equipment", -5, -5, 1000, 5, Unit::Pct),
    k("pd_elixirs", T_PERMADEATH, "Stat elixirs", -5, -5, 1000, 5, Unit::Pct),
    k("pd_plans", T_PERMADEATH, "Forge plans", -5, -5, 1000, 5, Unit::Pct),
    k("pd_gathering", T_PERMADEATH, "Gathering", -5, -5, 1000, 5, Unit::Pct),
    k("pd_boss_mats", T_PERMADEATH, "Boss materials", -5, -5, 1000, 5, Unit::Pct),
    k("pd_event", T_PERMADEATH, "Event rewards", -5, -5, 1000, 5, Unit::Pct),
    k("pd_gold", T_PERMADEATH, "Currency", -5, -5, 1000, 5, Unit::Pct),
    k("pd_quest", T_PERMADEATH, "Quest rewards", -5, -5, 1000, 5, Unit::Pct),
    k("pd_season", T_PERMADEATH, "Seasonal rewards", -5, -5, 1000, 5, Unit::Pct),
    k("sc_all", T_SOFTCORE, "All rewards", 100, 0, 1000, 5, Unit::Pct),
    k("sc_xp", T_SOFTCORE, "Experience", 50, -5, 1000, 5, Unit::Pct),
    k("sc_gear", T_SOFTCORE, "Ordinary equipment", -5, -5, 1000, 5, Unit::Pct),
    k("sc_rare", T_SOFTCORE, "Rare equipment (T7+)", 25, -5, 1000, 5, Unit::Pct),
    k("sc_untiered", T_SOFTCORE, "Untiered equipment", 25, -5, 1000, 5, Unit::Pct),
    k("sc_set", T_SOFTCORE, "Set equipment", 25, -5, 1000, 5, Unit::Pct),
    k("sc_elixirs", T_SOFTCORE, "Stat elixirs", 25, -5, 1000, 5, Unit::Pct),
    k("sc_plans", T_SOFTCORE, "Forge plans", 25, -5, 1000, 5, Unit::Pct),
    k("sc_gathering", T_SOFTCORE, "Gathering", -5, -5, 1000, 5, Unit::Pct),
    k("sc_boss_mats", T_SOFTCORE, "Boss materials", -5, -5, 1000, 5, Unit::Pct),
    k("sc_event", T_SOFTCORE, "Event rewards", -5, -5, 1000, 5, Unit::Pct),
    k("sc_gold", T_SOFTCORE, "Currency", -5, -5, 1000, 5, Unit::Pct),
    k("sc_quest", T_SOFTCORE, "Quest rewards", -5, -5, 1000, 5, Unit::Pct),
    k("sc_season", T_SOFTCORE, "Seasonal rewards", -5, -5, 1000, 5, Unit::Pct),
    k("druid_forms_c", T_COMBAT, "Druid form candidate (1 Wolf+Bear, 2 +Hawk)", 0, 0, 2, 1, Unit::Num),
    k("inspired_dmg", T_COMBAT, "Inspired weapon damage", 0, 0, 100, 5, Unit::Pct),
];

/// Per class, on top of the Combat tab's: weapon damage, fire rate, ability damage.
pub const CLASS_FIELDS: [&str; 3] = ["Damage", "Fire rate", "Ability"];
pub const CLASS_KEYS: [&str; 3] = ["dmg", "rate", "ability"];
pub const C_DMG: usize = 0;
pub const C_RATE: usize = 1;
pub const C_ABILITY: usize = 2;
pub const CLASS_MIN: i32 = 0;
pub const CLASS_MAX: i32 = 1000;

/// Timed boosts: a percentage until a time (unix seconds).
pub const BOOSTS: [&str; 4] = ["XP", "Loot", "Materials", "Daily gold"];
pub const BOOST_KEYS: [&str; 4] = ["xp", "loot", "materials", "daily_gold"];
pub const B_XP: usize = 0;
pub const B_LOOT: usize = 1;
pub const B_MATS: usize = 2;
pub const B_GOLD: usize = 3;
pub const BOOST_MAX: i32 = 1000;

pub const COUNT: usize = KNOBS.len() + CLASS_COUNT * CLASS_FIELDS.len();

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Tune {
    v: [i32; COUNT],
    /// Each boost's percentage (100: none) and when it ends (unix seconds; 0: off).
    pub boost: [(i32, u64); BOOSTS.len()],
}

impl Default for Tune {
    fn default() -> Self {
        let mut v = [100; COUNT];
        for (i, k) in KNOBS.iter().enumerate() {
            v[i] = k.def;
        }
        Tune { v, boost: [(100, 0); BOOSTS.len()] }
    }
}

/// `x` times `pct` percent, in 64 bits.
#[inline]
pub fn pct(x: i64, pct: i32) -> i64 {
    x * pct as i64 / 100
}

impl Tune {
    #[inline]
    pub fn get(&self, k: usize) -> i32 {
        self.v[k]
    }

    /// The reward multiplier for a character mode and a category (`M_*`), in percent: the
    /// category's own knob, or the mode's "All rewards" while that is below zero.
    pub fn mode_pct(&self, soft: bool, cat: usize) -> u32 {
        let base = MODE_BASE + soft as usize * MODE_FIELDS;
        let v = self.v[base + cat.min(MODE_FIELDS - 1)];
        (if v < 0 { self.v[base + M_ALL] } else { v }).max(0) as u32
    }

    /// Scale `x` by knob `k` (a percentage).
    #[inline]
    pub fn pct(&self, k: usize, x: i64) -> i64 {
        pct(x, self.v[k])
    }

    #[inline]
    pub fn on(&self, k: usize) -> bool {
        self.v[k] != 0
    }

    pub fn class(&self, class: u8, field: usize) -> i32 {
        self.v[KNOBS.len() + (class as usize).min(CLASS_COUNT - 1) * CLASS_FIELDS.len() + field]
    }

    pub fn class_index(class: usize, field: usize) -> usize {
        KNOBS.len() + class * CLASS_FIELDS.len() + field
    }

    /// The range of knob `i` (globals and class knobs alike).
    pub fn range(i: usize) -> (i32, i32) {
        KNOBS.get(i).map_or((CLASS_MIN, CLASS_MAX), |k| (k.min, k.max))
    }

    pub fn default_of(i: usize) -> i32 {
        KNOBS.get(i).map_or(100, |k| k.def)
    }

    pub fn key(i: usize) -> String {
        match KNOBS.get(i) {
            Some(k) => k.key.to_string(),
            None => {
                let j = i - KNOBS.len();
                format!("class.{}.{}", crate::class::CLASSES[j / CLASS_FIELDS.len()].name.to_ascii_lowercase().replace(' ', "_"), CLASS_KEYS[j % CLASS_FIELDS.len()])
            }
        }
    }

    /// Set knob `i`, kept in its range. True if it changed.
    pub fn set(&mut self, i: usize, value: i32) -> bool {
        if i >= COUNT {
            return false;
        }
        let (lo, hi) = Tune::range(i);
        let v = value.clamp(lo, hi);
        let changed = self.v[i] != v;
        self.v[i] = v;
        changed
    }

    /// The boost's percentage while it lasts (100 when off). The server turns ended ones off.
    #[inline]
    pub fn boost(&self, b: usize) -> i32 {
        self.boost[b].0
    }

    /// End every boost whose time is up. True if any ended.
    pub fn expire(&mut self, now: u64) -> bool {
        let mut any = false;
        for b in self.boost.iter_mut() {
            if b.1 != 0 && now >= b.1 {
                *b = (100, 0);
                any = true;
            }
        }
        any
    }

    /// Weapon damage for a class: the Combat knob, then the class's own.
    pub fn weapon_dmg(&self, class: u8, dmg: i32) -> i32 {
        pct(pct(dmg as i64, self.v[DMG]), self.class(class, C_DMG)) as i32
    }

    pub fn ability_dmg(&self, class: u8, dmg: i32) -> i32 {
        pct(pct(dmg as i64, self.v[ABILITY]), self.class(class, C_ABILITY)) as i32
    }

    /// A firing period (ticks x 256) at the tuned rate: faster fire is a shorter period.
    pub fn fire_period(&self, class: u8, period_q8: u16) -> u16 {
        let rate = (self.v[RATE] as i64 * self.class(class, C_RATE) as i64 / 100).max(1);
        (period_q8 as i64 * 100 / rate).clamp(1, u16::MAX as i64) as u16
    }

    pub fn move_speed(&self, speed: crate::fx::Fx) -> crate::fx::Fx {
        pct(speed as i64, self.v[SPEED]) as crate::fx::Fx
    }

    /// An ability's (mana cost, cooldown in ticks) after the Combat knobs.
    pub fn ability_cost(&self, (cost, cooldown): (u16, u16)) -> (u16, u16) {
        (pct(cost as i64, self.v[MANA]).clamp(0, u16::MAX as i64) as u16, pct(cooldown as i64, self.v[COOLDOWN]).clamp(1, u16::MAX as i64) as u16)
    }

    /// Knobs not at their default, and boosts on.
    pub fn changed(&self) -> usize {
        (0..COUNT).filter(|&i| self.v[i] != Tune::default_of(i)).count()
    }

    // ---- Wire: u16 count, i32 each, then each boost's (i32, u64) -------------------------

    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&(COUNT as u16).to_le_bytes());
        for v in self.v {
            out.extend_from_slice(&v.to_le_bytes());
        }
        for (p, until) in self.boost {
            out.extend_from_slice(&p.to_le_bytes());
            out.extend_from_slice(&until.to_le_bytes());
        }
    }

    pub const BYTES: usize = 2 + COUNT * 4 + BOOSTS.len() * 12;

    pub fn decode(b: &[u8]) -> Option<Tune> {
        if b.len() < Tune::BYTES || u16::from_le_bytes([b[0], b[1]]) as usize != COUNT {
            return None;
        }
        let mut t = Tune::default();
        for i in 0..COUNT {
            let at = 2 + i * 4;
            t.set(i, i32::from_le_bytes(b[at..at + 4].try_into().ok()?));
        }
        for j in 0..BOOSTS.len() {
            let at = 2 + COUNT * 4 + j * 12;
            let p = i32::from_le_bytes(b[at..at + 4].try_into().ok()?).clamp(0, BOOST_MAX);
            t.boost[j] = (p, u64::from_le_bytes(b[at + 4..at + 12].try_into().ok()?));
        }
        Some(t)
    }

    // ---- File: `key = value` lines; `boost.<key> = pct until <unix>` ----------------------

    pub fn to_text(&self) -> String {
        let mut s = String::from("# LotL live tuning, written by the dev client. Defaults are left out.\n");
        for i in 0..COUNT {
            if self.v[i] != Tune::default_of(i) {
                s += &format!("{} = {}\n", Tune::key(i), self.v[i]);
            }
        }
        for (j, &(p, until)) in self.boost.iter().enumerate() {
            if until != 0 {
                s += &format!("boost.{} = {p} until {until}\n", BOOST_KEYS[j]);
            }
        }
        s
    }

    pub fn from_text(text: &str) -> Tune {
        let mut t = Tune::default();
        for line in text.lines().map(str::trim).filter(|l| !l.is_empty() && !l.starts_with('#')) {
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            if let Some(b) = key.strip_prefix("boost.") {
                let Some(j) = BOOST_KEYS.iter().position(|k| *k == b) else { continue };
                let mut parts = value.split_whitespace();
                let p = parts.next().and_then(|p| p.parse::<i32>().ok());
                let until = parts.nth(1).and_then(|u| u.parse::<u64>().ok());
                if let (Some(p), Some(until)) = (p, until) {
                    t.boost[j] = (p.clamp(0, BOOST_MAX), until);
                }
            } else if let (Some(i), Ok(v)) = ((0..COUNT).find(|&i| Tune::key(i) == key), value.parse::<i32>()) {
                t.set(i, v);
            }
        }
        t
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_change_nothing() {
        let t = Tune::default();
        assert_eq!(t.weapon_dmg(3, 137), 137);
        assert_eq!(t.fire_period(2, 960), 960);
        assert_eq!(t.move_speed(12345), 12345);
        assert_eq!(t.ability_cost((40, 150)), (40, 150));
        assert_eq!(t.changed(), 0);
        assert_eq!(t.get(DAILY_GOLD) as i64, 25 * crate::town::GOLD_SCALE);
        assert_eq!(t.get(START_GOLD), 0, "no starting gold (Austin, 2026-12-13)");
        for (i, k) in KNOBS.iter().enumerate() {
            assert!(k.min <= k.def && k.def <= k.max, "{} default out of range", k.key);
            assert!(KNOBS.iter().skip(i + 1).all(|o| o.key != k.key), "{} twice", k.key);
        }
    }

    #[test]
    fn round_trips_on_the_wire_and_on_disk() {
        let mut t = Tune::default();
        t.set(XP, 250);
        t.set(Tune::class_index(2, C_RATE), 150);
        t.set(COLLAPSE, 0);
        t.boost[B_LOOT] = (200, 1_900_000_000);
        let mut b = Vec::new();
        t.encode(&mut b);
        assert_eq!(b.len(), Tune::BYTES);
        assert_eq!(Tune::decode(&b), Some(t));
        let text = t.to_text();
        assert!(text.contains("xp = 250") && text.contains("boost.loot = 200 until 1900000000"));
        assert_eq!(Tune::from_text(&text), t);
        assert_eq!(t.fire_period(2, 960), 640);
        // Out of range is clamped; unknown keys are ignored.
        let u = Tune::from_text("xp = 99999\nnope = 3\n");
        assert_eq!(u.get(XP), 1000);
        assert!(t.clone().expire(1_900_000_000));
    }
}
