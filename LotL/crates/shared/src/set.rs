//! Equipment sets: one system for every set (class, family, dungeon, boss; any size), and
//! for an item's own effect: that is a set of one piece.
//!
//! A set is a list of item designs and a list of thresholds. Wearing `pieces` or more of the
//! designs gives that threshold's bonus, and thresholds are **cumulative**: four pieces give
//! the two-piece and three-piece bonuses too. A bonus is stats, a weapon damage percentage,
//! and at most one proc: a device (`device.rs`) left when something happens. Devices are the
//! shared primitive for zones, auras, bursts, minions and traps, so a set mechanic is a row,
//! never code for one set.
//!
//! Sets are content (`world.json` `sets`). What a character gets is worked out from what it
//! wears every time its stats are (`bonus`), so swapping gear can never apply one twice.

use crate::class::STAT_COUNT;
use crate::item::{DefId, Gear};
use std::sync::{Arc, RwLock};

/// When a proc fires.
pub const ON_ABILITY: u8 = 0;
pub const ON_KILL: u8 = 1;
/// When the wearer takes a hit: the device is left where they stand.
pub const ON_HIT: u8 = 2;
/// A secondary attack: every so many weapon volleys, the device is left where the wearer stands.
pub const ON_ATTACK: u8 = 3;
/// Mana spent: every `Proc::mana` mana the wearer spends on abilities, the device is left
/// where they stand (the spending carries over; nothing else fills it).
pub const ON_MANA: u8 = 4;
/// A movement ability (a step, dash or blink: `Ability::blink`): every so many of them.
pub const ON_MOVE: u8 = 5;
pub const ON_NAMES: [&str; 6] = ["ability", "kill", "hit", "attack", "mana", "move"];
/// How many triggers a character counts (`Character::set_count`).
pub const ON_COUNT: usize = 6;

/// Item effects a threshold can give: the same effects enchantments give (`item::Effect`,
/// with the same caps), plus mana back for each ability used. By row key in `world.json`.
pub const FX_COUNT: usize = 20;
pub const FX_NAMES: [&str; FX_COUNT] = [
    "lifesteal_pct",
    "mana_per_hit",
    "boss_damage_pct",
    "execute_pct",
    "crit_pct",
    "second_wind_pct",
    "potency_pct",
    "regen_hp",
    "regen_mp",
    "mana_refund_pct",
    "status_resist_pct",
    "summon_power_pct",
    "equalize_pct",
    "elite_damage_pct",
    "cursed_damage_pct",
    "gather_yield_pct",
    "gather_speed_pct",
    "potion_power_pct",
    "buff_duration_pct",
    "potion_save_pct",
];
pub const FX_REFUND: usize = 9;
/// Enemy status effects on the wearer last this much shorter (at most `RESIST_MAX`).
pub const FX_RESIST: usize = 10;
pub const RESIST_MAX: i32 = 60;
/// Summon Power: what the wearer's minions and turrets (devices that follow or fire) do, in
/// percent added.
pub const FX_SUMMON: usize = 11;
/// Equilibrium: this percent of the gap between the wearer's highest and lowest of Attack,
/// Defence, Speed, Dexterity, Vitality and Wisdom moves from the highest to the lowest,
/// `EQUALIZE_MAX` points at most (a conversion: the highest gives what the lowest gets).
pub const FX_EQUAL: usize = 12;
pub const EQUALIZE_MAX: i32 = 12;
/// Weapon hits on elites (a dungeon's listed elites, and bosses) do this percent more.
pub const FX_ELITE: usize = 13;
/// Weapon hits on a Cursed enemy do this percent more.
pub const FX_CURSED: usize = 14;
/// The most the elite and Cursed bonuses can reach from everything worn, each.
pub const TARGET_DAMAGE_MAX: i32 = 50;

/// Whether a monster kind counts as an elite for `FX_ELITE`: every boss, and every kind a
/// dungeon lists among its elites.
pub fn is_elite(content: &crate::content::Content, kind: u16) -> bool {
    content.monster(kind).boss || content.dungeons.iter().any(|d| d.elites.contains(&kind))
}
/// Gathering (ore, coal and fish from the map's nodes): this percent more of what a node
/// gives, and this percent faster work. Nothing else: no gold, experience, drops or rewards.
pub const FX_GATHER_YIELD: usize = 15;
pub const FX_GATHER_SPEED: usize = 16;
/// Health and mana potions restore this percent more.
pub const FX_POTION_POWER: usize = 17;
/// Temporary consumables (tinctures and food) last this percent longer.
pub const FX_DURATION: usize = 18;
/// The chance in percent that drinking an eligible potion (health, mana, a tincture) leaves
/// it in the pack. Never elixirs, Fortune, pouches, containers or anything that pays.
pub const FX_POTION_SAVE: usize = 19;
/// The most any of the consumable and gathering effects can reach from everything worn.
pub const UTILITY_MAX: i32 = 100;
/// The most `FX_POTION_SAVE` can reach: a potion is always used up at least half the time.
pub const POTION_SAVE_MAX: i32 = 50;

/// An effect in a player's words ("Life steal 3%"), for a tooltip line.
pub fn fx_text(i: usize, v: i32) -> String {
    match i {
        0 => format!("Life steal {v}%"),
        1 => format!("+{v} mana a hit"),
        2 => format!("+{v}% damage to bosses"),
        3 => format!("+{v}% damage to the wounded"),
        4 => format!("Critical hits +{v}%"),
        5 => format!("Second wind {v}%"),
        6 => format!("+{v}% ability power"),
        7 => format!("+{v} health regen"),
        8 => format!("+{v} mana regen"),
        9 => format!("{v}% mana back on an ability"),
        FX_RESIST => format!("Debuffs {v}% shorter"),
        FX_SUMMON => format!("+{v}% Summon Power"),
        FX_EQUAL => format!("Moves {v}% of the gap from your highest combat stat to your lowest ({EQUALIZE_MAX} at most)"),
        FX_ELITE => format!("+{v}% damage to elites and bosses"),
        FX_CURSED => format!("+{v}% damage to Cursed enemies"),
        FX_GATHER_YIELD => format!("+{v}% gathering yield"),
        FX_GATHER_SPEED => format!("+{v}% gathering speed"),
        FX_POTION_POWER => format!("Health and mana potions +{v}%"),
        FX_DURATION => format!("Tinctures and food last {v}% longer"),
        FX_POTION_SAVE => format!("{v}% chance a potion is not used up"),
        _ => String::new(),
    }
}

impl Threshold {
    /// What it gives, one short line each; `device` gives a device row's name.
    pub fn lines(&self, device: &dyn Fn(&str) -> String) -> Vec<String> {
        let mut out = Vec::new();
        let stats: Vec<String> = self.stats.iter().enumerate().filter(|(_, &v)| v != 0).map(|(k, v)| format!("{}{v} {}", if *v > 0 { "+" } else { "" }, crate::class::STAT_NAMES[k])).collect();
        if !stats.is_empty() {
            out.push(stats.join("  "));
        }
        if self.dmg_pct != 0 {
            out.push(format!("{}{}% weapon damage", if self.dmg_pct > 0 { "+" } else { "" }, self.dmg_pct));
        }
        out.extend(self.fx.iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, &v)| fx_text(i, v as i32)));
        if let Some(p) = &self.proc {
            let nth = |n: u8| match n {
                1 => String::new(),
                2 => "2nd ".to_string(),
                3 => "3rd ".to_string(),
                n => format!("{n}th "),
            };
            let when = match p.on {
                ON_MANA => format!("Every {} mana spent", p.mana),
                ON_ABILITY => format!("Every {}ability", nth(p.every)),
                ON_KILL if p.status != crate::class::NO_STATUS => format!("Every {}kill of a {} enemy", nth(p.every), crate::status::NAMES.get(p.status as usize).copied().unwrap_or("marked")),
                ON_KILL => format!("Every {}kill", nth(p.every)),
                ON_ATTACK => format!("Every {}attack", nth(p.every)),
                ON_MOVE => format!("Every {}movement ability", nth(p.every)),
                _ => format!("Every {}hit taken", nth(p.every)),
            };
            let what = if p.echo_ticks > 0 { format!("the attack again {} later at {}% damage", secs_text(p.echo_ticks), p.power_pct) } else { device(&p.device) };
            let mut line = format!("{when}: {what}");
            if p.at_reach {
                line.push_str(" at the end of its reach");
            }
            if p.spreads > 0 {
                line.push_str(&format!(", which spreads from each poisoned enemy it kills, {} time{} at most", p.spreads, if p.spreads == 1 { "" } else { "s" }));
                if p.chain_targets > 0 {
                    line.push_str(&format!(", {} new enemies each", p.chain_targets));
                }
                if p.chain_total > 0 {
                    line.push_str(&format!(", {} in all", p.chain_total));
                }
                if p.chain_keep_pct < 100 {
                    line.push_str(&format!(", {}% as strong each time", p.chain_keep_pct));
                }
            }
            if p.cooldown_ticks > 0 {
                line.push_str(&format!(" (at most once every {})", secs_text(p.cooldown_ticks)));
            }
            out.push(line);
        }
        out
    }
}

/// Ticks as a player reads them: "4 s", "1.5 s"; under a second in milliseconds ("167 ms").
fn secs_text(ticks: u16) -> String {
    if ticks < 30 {
        return format!("{} ms", (ticks as u32 * 1000 + 15) / 30);
    }
    let tenths = (ticks as u32 * 10 + 15) / 30;
    if tenths % 10 == 0 { format!("{} s", tenths / 10) } else { format!("{}.{} s", tenths / 10, tenths % 10) }
}

/// An item's own effect (its set of one), as tooltip lines.
pub fn effect_lines(d: DefId, device: &dyn Fn(&str) -> String) -> Vec<String> {
    all().iter().filter(|s| s.pieces.len() == 1 && s.pieces[0] == d).flat_map(|s| s.thresholds.iter().flat_map(|t| t.lines(device)).collect::<Vec<_>>()).collect()
}

/// A set's thresholds as tooltip lines: "2: +4 SPD  +4 DEX".
pub fn set_lines(set: u16, device: &dyn Fn(&str) -> String) -> Vec<(u8, String)> {
    all().get(set as usize).map_or(Vec::new(), |s| s.thresholds.iter().map(|t| (t.pieces, t.lines(device).join(", "))).collect())
}

/// Which place in a `Bonus::fx` an enchantment effect has, if sets can give it.
pub fn fx_of(e: crate::item::Effect) -> Option<usize> {
    use crate::item::Effect::*;
    Some(match e {
        LifeSteal => 0,
        ManaLeech => 1,
        Slayer => 2,
        Execute => 3,
        Crit => 4,
        SecondWind => 5,
        Potency => 6,
        RegenHp => 7,
        RegenMp => 8,
        _ => return None,
    })
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Proc {
    pub on: u8,
    /// Every how many (abilities used, kills): 1 is every time.
    pub every: u8,
    /// `ON_KILL` only: the status the killed monster must have had (`class::NO_STATUS`: any).
    pub status: u8,
    /// The device row it leaves (its id): at the ability's origin, or where the monster died.
    pub device: String,
    /// The device's power, in percent of the ability's (or, on a kill or an attack, the
    /// weapon's) damage; on mana spent, of the wearer's maximum health.
    pub power_pct: u16,
    /// Internal cooldown in ticks: after it fires it cannot fire again for this long, however
    /// often its trigger comes (0: none).
    pub cooldown_ticks: u16,
    /// `ON_KILL` with a status only: contagion. Each enemy killed while it carries the
    /// status from this device spreads it on (a new device where it fell), at most this many
    /// times from the first; kills by the device's own damage count. 0: the device's kills
    /// never fire it (the general rule that stops devices chaining).
    pub spreads: u8,
    /// `ON_ATTACK`: the device is left where the weapon's shot ends (its full reach along the
    /// aim) instead of where the wearer stands.
    pub at_reach: bool,
    /// `ON_MANA`: how much mana spent fires it.
    pub mana: u16,
    /// `ON_ATTACK`: an attack echo instead of a device. The weapon volley that fired it is
    /// fired again this many ticks later, at `power_pct` of its damage (0: not an echo).
    pub echo_ticks: u16,
    /// Contagion safeguards (`spreads` is the deepest generation): new targets one spreading
    /// device may infect, infections one chain may make in all, and the share of its power each
    /// generation keeps, in percent.
    pub chain_targets: u8,
    pub chain_total: u16,
    pub chain_keep_pct: u8,
}

impl Proc {
    /// A proc with only the common parts set.
    pub fn new(on: u8, every: u8, device: &str, power_pct: u16) -> Proc {
        Proc { on, every, status: crate::class::NO_STATUS, device: device.into(), power_pct, cooldown_ticks: 0, spreads: 0, at_reach: false, mana: 0, echo_ticks: 0, chain_targets: 0, chain_total: 0, chain_keep_pct: 100 }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Threshold {
    pub pieces: u8,
    pub stats: [i16; STAT_COUNT],
    /// Weapon damage, in percent added.
    pub dmg_pct: i16,
    /// Item effects (`FX_NAMES`).
    pub fx: [i16; FX_COUNT],
    pub proc: Option<Proc>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SetDef {
    pub id: String,
    pub name: String,
    pub pieces: Vec<DefId>,
    pub thresholds: Vec<Threshold>,
    /// The row as written, for writing the pack back out.
    pub src: String,
}

/// What a character gets from the sets it wears.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Bonus {
    pub stats: [i32; STAT_COUNT],
    pub dmg_pct: i32,
    pub fx: [i32; FX_COUNT],
    /// Of each set worn, the proc of the highest threshold reached that has one.
    /// With a worn piece of that set: what the device it leaves belongs to.
    pub procs: Vec<(Proc, DefId)>,
    /// Each set with a piece worn: (its index, pieces worn).
    pub worn: Vec<(u16, u8)>,
}

/// The loaded pack's sets (`install`); none until a pack is loaded.
static SETS: RwLock<Option<Arc<Vec<SetDef>>>> = RwLock::new(None);

/// Make these the sets every character's gear is read against from now on.
pub fn install(sets: &[SetDef]) {
    *SETS.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(sets.to_vec()));
}

pub fn all() -> Arc<Vec<SetDef>> {
    SETS.read().unwrap_or_else(|e| e.into_inner()).clone().unwrap_or_default()
}

/// The set a design belongs to (an item's own effect, a set of one, is not one), and how
/// many pieces complete it: its last threshold (a
/// shared set lists an armour of each kind, of which one is worn).
pub fn of(d: DefId) -> Option<(u16, String, u8)> {
    all().iter().enumerate().find(|(_, s)| s.pieces.len() > 1 && s.pieces.contains(&d)).map(|(i, s)| (i as u16, s.name.clone(), s.thresholds.last().map_or(s.pieces.len() as u8, |t| t.pieces)))
}

/// What these worn items give, against `sets`. A design worn twice counts once.
pub fn bonus_in(sets: &[SetDef], equip: &[Gear]) -> Bonus {
    let mut out = Bonus::default();
    if sets.is_empty() {
        return out;
    }
    let mut worn: Vec<DefId> = equip.iter().filter(|&&g| g != 0).map(|&g| crate::item::def_id(g)).collect();
    worn.sort_unstable();
    worn.dedup();
    for (i, set) in sets.iter().enumerate() {
        let n = set.pieces.iter().filter(|d| worn.contains(d)).count() as u8;
        if n == 0 {
            continue;
        }
        out.worn.push((i as u16, n));
        for t in set.thresholds.iter().filter(|t| t.pieces <= n) {
            for (o, s) in out.stats.iter_mut().zip(t.stats) {
                *o += s as i32;
            }
            out.dmg_pct += t.dmg_pct as i32;
            for (o, s) in out.fx.iter_mut().zip(t.fx) {
                *o += s as i32;
            }
        }
        // Thresholds are listed fewest pieces first: the last one reached with a proc wins.
        let piece = set.pieces.iter().copied().find(|d| worn.contains(d)).unwrap_or(0);
        out.procs.extend(set.thresholds.iter().filter(|t| t.pieces <= n && t.proc.is_some()).last().and_then(|t| t.proc.clone()).map(|p| (p, piece)));
    }
    out
}

/// What these worn items give, against the loaded pack's sets.
pub fn bonus(equip: &[Gear]) -> Bonus {
    bonus_in(&all(), equip)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A kill proc that needs a status says so in its tooltip (stability pass).
    #[test]
    fn a_kill_proc_with_a_status_names_it() {
        let t = Threshold { pieces: 1, proc: Some(Proc { status: crate::status::CURSED, ..Proc::new(ON_KILL, 1, "x", 50) }), ..Threshold::default() };
        assert_eq!(t.lines(&|_| "Burst".to_string()), vec!["Every kill of a Cursed enemy: Burst".to_string()]);
    }

    /// The parts the six unique rewards use say what they do (Protocol 107 review).
    #[test]
    fn cooldowns_contagion_reach_and_mana_read_right() {
        let line = |p: Proc| Threshold { pieces: 1, proc: Some(p), ..Threshold::default() }.lines(&|_| "Burst".to_string()).join("");
        assert_eq!(line(Proc { cooldown_ticks: 120, ..Proc::new(ON_ABILITY, 1, "x", 35) }), "Every ability: Burst (at most once every 4 s)");
        assert_eq!(line(Proc { cooldown_ticks: 45, ..Proc::new(ON_ABILITY, 1, "x", 35) }), "Every ability: Burst (at most once every 1.5 s)");
        assert_eq!(line(Proc { status: crate::status::POISONED, spreads: 3, ..Proc::new(ON_KILL, 1, "x", 50) }), "Every kill of a Poisoned enemy: Burst, which spreads from each poisoned enemy it kills, 3 times at most");
        assert_eq!(line(Proc { at_reach: true, ..Proc::new(ON_ATTACK, 3, "x", 50) }), "Every 3rd attack: Burst at the end of its reach");
        assert_eq!(line(Proc { mana: 300, ..Proc::new(ON_MANA, 1, "x", 50) }), "Every 300 mana spent: Burst");
    }
    use crate::class::{ATT, DEX, NO_STATUS};
    use crate::item;

    fn two_sets() -> (Vec<SetDef>, [Gear; 4], [Gear; 4]) {
        let a = [item::weapon(1, 3), item::ability(1, 3), item::armor(1, 3), item::ring(2, 1)];
        let b = [item::weapon(3, 3), item::ability(3, 3), item::armor(3, 3), item::ring(5, 1)];
        let stats = |st: usize, v: i16| {
            let mut s = [0; STAT_COUNT];
            s[st] = v;
            s
        };
        let proc = Proc { status: NO_STATUS, ..Proc::new(ON_ABILITY, 3, "x", 50) };
        let set = |id: &str, pieces: [Gear; 4], st: usize| SetDef {
            id: id.into(),
            name: id.into(),
            pieces: pieces.iter().map(|&g| item::def_id(g)).collect(),
            thresholds: vec![
                Threshold { pieces: 2, stats: stats(st, 4), ..Threshold::default() },
                Threshold { pieces: 3, stats: stats(st, 6), dmg_pct: 5, ..Threshold::default() },
                Threshold { pieces: 4, proc: Some(proc.clone()), ..Threshold::default() },
            ],
            src: String::new(),
        };
        (vec![set("a", a, ATT), set("b", b, DEX)], a, b)
    }

    #[test]
    fn thresholds_add_up_and_never_twice() {
        let (sets, a, b) = two_sets();
        assert_eq!(bonus_in(&sets, &[a[0], 0, 0, 0]), Bonus { worn: vec![(0, 1)], ..Bonus::default() });
        let two = bonus_in(&sets, &[a[0], a[1], 0, 0]);
        assert_eq!((two.stats[ATT], two.dmg_pct, !two.procs.is_empty()), (4, 0, false));
        let three = bonus_in(&sets, &[a[0], a[1], a[2], 0]);
        assert_eq!((three.stats[ATT], three.dmg_pct, !three.procs.is_empty()), (10, 5, false));
        let four = bonus_in(&sets, &a);
        assert_eq!((four.stats[ATT], four.dmg_pct, four.procs.first().map(|p| p.0.every)), (10, 5, Some(3)));
        // Rarity and enchantments do not change which design a piece is.
        let fancy = a.map(|g| g | item::Mods { rarity: 2, ..item::Mods::default() }.pack());
        assert_eq!(bonus_in(&sets, &fancy), four);
        // Reading the same gear again gives the same: nothing is kept between reads.
        assert_eq!(bonus_in(&sets, &a), four);
        // Two pieces of each of two sets: both two-piece bonuses, no more.
        let mixed = bonus_in(&sets, &[a[0], a[1], b[2], b[3]]);
        assert_eq!((mixed.stats[ATT], mixed.stats[DEX], mixed.dmg_pct, !mixed.procs.is_empty(), mixed.worn.len()), (4, 4, 0, false, 2));
        // Another design of the same family is not a piece.
        assert_eq!(bonus_in(&sets, &[item::weapon(1, 4), a[1], 0, 0]).stats[ATT], 0);
    }
}
