//! The eight stats, what each one does, and the classes.
//!
//! The stat formulas are the ones Realm of the Mad God uses (RealmEye wiki, "Character Stats"):
//!
//! | Stat | Effect |
//! |---|---|
//! | HP, MP | Maximum health and mana |
//! | ATT | Weapon damage x (0.5 + ATT / 50). Abilities ignore it |
//! | DEF | Each point removes 1 damage from a hit, never more than 90% of it |
//! | SPD | 4 + 5.6 x SPD / 75 tiles a second |
//! | DEX | 1.5 + 6.5 x DEX / 75 attacks a second, times the weapon's rate of fire |
//! | VIT | 2 + 0.2407 x VIT health a second |
//! | WIS | 0.5 + 0.12 x WIS mana a second, and stronger abilities past 50 |
//!
//! The classes, their numbers, weapons and abilities are this game's own.

use crate::fx::*;
use crate::rng::{below, mix};
use crate::content::Content;
use crate::shot::*;

pub const TICK_HZ: u32 = 30;

/// A character's hit circle, in tenths of a tile, around its position. The position is the
/// middle of the body (the client draws the sprite around it), so the circle covers the body,
/// not the feet. The kernel's `CHAR_RADIUS` is this. 0.4 tiles was the width of a body's
/// torso (the class sprites are about 0.8 tiles across without their weapons), so a bullet
/// that visibly misses the body misses. The client draws each sprite centred on it at every
/// facing (`Atlas::body_offset`), so it stays centred however the character or camera turns.
/// Austin (2026-12-11): 0.4 was too hard to dodge in; 0.34 is about 3-4 px less at the usual zoom.
pub const CHAR_HIT_X100: i32 = 34;

/// A health potion restores this share of maximum health; a mana potion this share of mana.
pub const POTION_HEAL_PCT: i32 = 40;
/// Tinctures: how long they last, and what they do.
pub const TINCTURE_SECS: u32 = 8;

pub const POTION_MANA_PCT: i32 = 50;
pub const CHAR_HIT_TILES: f32 = CHAR_HIT_X100 as f32 / 100.0;

/// Player-versus-player combat. Off for good (Austin, 2026-12-14: no PvP, unless one day an
/// arena event): players' shots pass through each other everywhere. The one-on-one lock and
/// the PvP gold drop stay in the code for such an event, which would also say where it holds
/// (server and client must agree, so it lives in this shared crate).
pub const PVP_ENABLED: bool = false;

/// Seconds after any teleport before the next (home with R, or to a friend or clan member).
/// The kernel's `TELEPORT_COOLDOWN` is this, in ticks.
pub const TELEPORT_COOLDOWN_SECS: u32 = 10;
pub const MAX_LEVEL: u16 = 20;
pub const MAX_WEAPON: u8 = 6;

pub const STAT_COUNT: usize = 8;
pub const HP: usize = 0;
pub const MP: usize = 1;
pub const ATT: usize = 2;
pub const DEF: usize = 3;
pub const SPD: usize = 4;
pub const DEX: usize = 5;
pub const VIT: usize = 6;
pub const WIS: usize = 7;
pub const STAT_NAMES: [&str; STAT_COUNT] = ["HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"];
pub type Stats = [u16; STAT_COUNT];

// ---- Prestige -------------------------------------------------------------------------------

/// Prestige: a character at `MAX_LEVEL` can go back to level 1 at the Ascendant in Pocket Dim
/// and pick one stat to raise for good. Per character, never carried to another, and lost if
/// the character dies somewhere permadeath. At most this many times.
pub const PRESTIGE_MAX: u8 = 20;
/// How much one prestige pick adds to each stat. Health and mana count in bigger numbers than
/// the rest (a level gives 20-30 health but 0-3 attack), so a pick there is worth five.
pub const PRESTIGE_GAIN: [u16; STAT_COUNT] = [5, 5, 1, 1, 1, 1, 1, 1];
/// Picks per stat, as saved and sent.
pub type Prestige = [u8; STAT_COUNT];

/// How many times a character has prestiged.
pub fn prestiges(p: &Prestige) -> u8 {
    p.iter().map(|&n| n as u32).sum::<u32>().min(255) as u8
}

/// What the prestige picks add to each stat.
pub fn prestige_bonus(p: &Prestige) -> Stats {
    std::array::from_fn(|i| p[i] as u16 * PRESTIGE_GAIN[i])
}

// ---- Elixirs (permanent stat potions) -------------------------------------------------------

/// Elixirs drunk per stat, as saved and sent. Each raises its stat for good by
/// `ELIXIR_GAIN` (the same as a prestige pick: five for health and mana, one for the rest),
/// up to the class's cap in that stat (`ELIXIR_CAP`). A permadeath or a prestige wipes them.
pub type Elixirs = [u8; STAT_COUNT];
pub const ELIXIR_GAIN: [u16; STAT_COUNT] = PRESTIGE_GAIN;

/// How many elixirs of each stat a class can drink. Each class leans into what it is for:
/// tanks take more health, defence and vitality; shooters more dexterity and speed; the healer
/// more mana and wisdom. Defence caps low everywhere: it takes flat damage off every hit.
//                                       HP  MP ATT DEF SPD DEX VIT WIS
pub const ELIXIR_CAP: [[u8; STAT_COUNT]; CLASS_COUNT] = [
    /* Paladin      */ [25, 15, 15, 8, 22, 22, 28, 25],
    /* Knight       */ [30, 28, 12, 8, 16, 16, 25, 30],
    /* Soldier      */ [25, 28, 20, 6, 15, 25, 15, 28],
    /* Archer       */ [20, 15, 25, 5, 20, 10, 15, 15],
    /* Gunslinger   */ [20, 30, 20, 5, 25, 25, 15, 28],
    /* Death Knight */ [30, 28, 30, 4, 16, 22, 22, 30],
    /* Hunter       */ [20, 15, 25, 5, 15, 20, 15, 15],
    /* Riot Officer */ [35, 10, 15, 12, 15, 15, 25, 10],
    /* Wizard       */ [25, 25, 20, 5, 20, 25, 15, 18],
    /* Ninja        */ [30, 28, 25, 6, 20, 25, 20, 30],
    /* Bard         */ [25, 25, 15, 5, 15, 22, 15, 25],
    /* Rogue        */ [25, 20, 15, 5, 22, 25, 12, 20],
    /* Priest       */ [25, 25, 20, 5, 18, 20, 15, 25],
    /* Warrior      */ [30, 28, 24, 6, 16, 16, 25, 15],
    /* Assassin     */ [25, 20, 20, 5, 22, 25, 12, 20],
    /* Necromancer  */ [25, 25, 25, 5, 16, 20, 15, 25],
    /* Mage         */ [25, 25, 20, 5, 18, 22, 15, 25],
    /* Witch        */ [25, 20, 20, 5, 30, 25, 12, 20],
    /* Sorcerer     */ [25, 25, 25, 5, 20, 20, 25, 18],
    /* Summoner     */ [25, 25, 18, 5, 20, 25, 15, 25],
    /* Samurai      */ [30, 28, 15, 6, 18, 20, 20, 15],
    /* Druid        */ [25, 20, 20, 5, 20, 22, 15, 32],
];

/// How many elixirs of `stat` this class may drink.
pub fn elixir_cap(class: u8, stat: usize) -> u8 {
    ELIXIR_CAP[class as usize % CLASS_COUNT][stat % STAT_COUNT]
}

/// What the elixirs drunk add to each stat.
pub fn elixir_bonus(e: &Elixirs) -> Stats {
    std::array::from_fn(|i| e[i] as u16 * ELIXIR_GAIN[i])
}

/// How many elixirs in all.
pub fn elixirs_drunk(e: &Elixirs) -> u32 {
    e.iter().map(|&n| n as u32).sum()
}

pub const CLASS_COUNT: usize = 22;
/// Slot 0 was the Priest; the Paladin has it now (the same healer's numbers, with art).
pub const PALADIN: u8 = 0;
pub const PRIEST: u8 = PALADIN;
pub const PRIEST_CLASS: u8 = 12;
pub const WARRIOR: u8 = 13;
pub const ASSASSIN: u8 = 14;
pub const NECROMANCER: u8 = 15;
pub const MAGE: u8 = 16;
pub const WITCH: u8 = 17;
pub const SORCERER: u8 = 18;
pub const SUMMONER: u8 = 19;
pub const SAMURAI: u8 = 20;
pub const DRUID: u8 = 21;
pub const KNIGHT: u8 = 1;
/// Class slot 2 was the Wizard; the Soldier has it now.
pub const SOLDIER: u8 = 2;
pub const ARCHER: u8 = 3;
/// Slots 4-7 (the wire carries three bits of class; their items have ids of their own from
/// 142, see `item.rs`).
pub const GUNSLINGER: u8 = 4;
pub const DEATH_KNIGHT: u8 = 5;
pub const HUNTER: u8 = 6;
/// The Hunter's old name, for code written before Austin renamed the class.
pub const ARBALEST: u8 = HUNTER;
pub const RIOT: u8 = 7;
/// The four classes of 2026-12-13 (Austin). Their weapons and abilities are on the second
/// page of item ids (`item::weapon_id`). Ids 6 and 7 stay retired, never reused.
pub const WIZARD: u8 = 8;
pub const NINJA: u8 = 9;
pub const BARD: u8 = 10;
pub const ROGUE: u8 = 11;

const fn deg(d: i32) -> Angle {
    (d * 65536 / 360) as Angle
}

/// What a class's weapon type does. The equipped weapon's tier scales the damage; the shot
/// type (see `shot.rs`) says how the projectile flies and looks.
pub struct Weapon {
    pub name: &'static str,
    pub shot: u8,
    pub shots: u8,
    /// Angle between neighbouring shots.
    pub spread: Angle,
    /// Damage of one shot at weapon tier 0, before Attack: a roll between these, inclusive.
    pub dmg: (i32, i32),
    pub rate_pct: u32,
}

impl Weapon {
    /// `shot` is one of `shot::PLAYER_SHOTS`; this is where it is in the content pack.
    pub fn shot_in(&self, content: &Content) -> u16 {
        content.player_shots[self.shot as usize % content.player_shots.len()]
    }

    pub fn range(&self, content: &Content) -> Fx {
        content.shot(self.shot_in(content)).range()
    }
}

impl Ability {
    pub fn shot_in(&self, content: &Content) -> u16 {
        content.player_shots[self.shot as usize % content.player_shots.len()]
    }
}

/// What a class's ability item does. The equipped item's tier scales its power.
pub struct Ability {
    pub name: &'static str,
    pub item: &'static str,
    pub what: &'static str,
    pub cost: u16,
    pub cooldown: u16,
    /// Health restored to the caster and to allies within `heal_radius`: `heal + WIS`, then
    /// `ability_heal`'s scaling.
    pub heal: i32,
    pub heal_radius: Fx,
    /// The volley it fires, if `shots` is not zero.
    pub shot: u8,
    pub shots: u8,
    /// Angle between neighbouring shots; 0 with several shots is a full ring.
    pub spread: Angle,
    pub dmg: i32,
    pub dmg_per_level: i32,
    /// Ticks a monster it hits is stunned for.
    pub stun: u16,
    /// How far from the caster the volley may start, toward the cursor. 0: at the caster.
    pub reach: Fx,
    /// Status effects it gives (`status::*`, or `NO_STATUS`) and for how long, in tenths
    /// of a second: to the caster, to allies within `heal_radius` (the caster included), and
    /// to enemies its volley hits.
    pub on_self: (u8, u8),
    pub on_allies: (u8, u8),
    pub on_hit: (u8, u8),
    /// The caster first steps this far toward the cursor in an instant (0: stays put),
    /// stopping at anything that blocks.
    pub blink: Fx,
    /// A device it places where the volley would start (`device.rs`; the id of a row of
    /// world.json's `devices`), or "". Its power is the ability's damage, or its heal.
    pub device: &'static str,
    /// A form the caster takes (`form.rs`; the id of a row of world.json's `forms`), or "",
    /// and for how many tenths of a second.
    pub form: (&'static str, u16),
    /// Hold and release: ticks of holding the key for full power, and that power in percent
    /// (of damage, healing and what it places). (0, ..): it casts the moment the key goes down.
    pub charge: (u16, u16),
    /// A status effect the caster has for as long as the key is held (hold and release).
    pub on_hold: u8,
    /// Its heal also removes every harmful effect from those it reaches.
    pub cleanse: bool,
    /// Drain: the heal is not given when it is cast. Each enemy its volley strikes, up to
    /// this many, gives a third of the heal to the caster and to allies within `heal_radius`
    /// of the caster. 0: an ordinary heal.
    pub leech: u8,
    /// A shield instead of a heal: the heal number is not healed but stands in front of the
    /// health of everyone it reaches (Warded) for this many tenths of a second, soaking
    /// damage until it is used up. Shields do not add up: the larger one stays.
    pub ward: u16,
    /// Hold to channel: while the key stays down it casts again every this many ticks, each
    /// cast at its cost; the cooldown starts when the key is let go. 0: not channelled.
    pub channel: u16,
    /// Mark and return: a step (`blink`) leaves a mark where the caster stood for this many
    /// tenths of a second; pressing the key again while it lasts brings them back, free.
    pub recall: u16,
    /// Detonates Hex (the Mage's orb, `HEX_*`): each enemy its volley strikes takes more damage
    /// the more Hex it carries, and is Cursed or Petrified by how much; its Hex is spent.
    pub hex: bool,
}

// ---- Hex (Mage, CLASS-008, Austin 2026-12-18) ------------------------------------------------
// The Mage's weapon builds Hex on what it hits, 0-100 on each enemy; the orb detonates it.
// First-pass numbers (Claude's), for playtesting.

/// The most Hex an enemy can carry.
pub const HEX_MAX: u8 = 100;
/// Hex each weapon hit of a Mage adds.
pub const HEX_PER_HIT: u8 = 7;
/// Hex stays put this long after the last hit that added to it, then fades.
pub const HEX_HOLD_SECS: u32 = 4;
/// How fast it fades after that, per second.
pub const HEX_FADE_PER_SEC: u32 = 25;
/// A detonation's extra damage at full Hex, in percent of the orb's damage (scaled linearly).
pub const HEX_BURST_PCT: i32 = 300;
/// From this much Hex a detonation Curses (takes a quarter more damage), for this long (tenths).
pub const HEX_CURSE_AT: u8 = 50;
pub const HEX_CURSE_X10: u32 = 40;
/// At this much Hex it Petrifies as well (no moving or shooting, a tenth less damage taken).
pub const HEX_PETRIFY_AT: u8 = 100;
pub const HEX_PETRIFY_X10: u32 = 20;

/// Whether this class's weapon hits build Hex.
pub const fn builds_hex(class_id: u8) -> bool {
    class_id == MAGE
}

/// Hex an enemy carries now: `hex` as last set, `since` ticks ago.
pub fn hex_now(hex: u8, since: u32) -> u8 {
    let hold = HEX_HOLD_SECS * TICK_HZ;
    if since <= hold {
        return hex;
    }
    let gone = (since - hold) as u64 * HEX_FADE_PER_SEC as u64 / TICK_HZ as u64;
    (hex as u64).saturating_sub(gone) as u8
}

/// A detonation's damage against an enemy carrying `hex`.
pub fn hex_burst_dmg(dmg: i32, hex: u8) -> i32 {
    (dmg as i64 * (100 + HEX_BURST_PCT as i64 * hex.min(HEX_MAX) as i64 / HEX_MAX as i64) / 100).min(i32::MAX as i64) as i32
}

/// What a detonation leaves on an enemy carrying `hex`: (status, tenths of a second).
pub fn hex_effects(hex: u8) -> impl Iterator<Item = (u8, u32)> {
    [(HEX_CURSE_AT, CURSED, HEX_CURSE_X10), (HEX_PETRIFY_AT, crate::status::PETRIFIED, HEX_PETRIFY_X10)].into_iter().filter(move |e| hex >= e.0).map(|e| (e.1, e.2))
}

/// How far from its mark a caster may be and still return to it (`Ability::recall`).
pub const RECALL_REACH: Fx = tiles(14);

/// One tick of a channelled ability (`Ability::channel`), the same on the server and in the
/// client's prediction: letting go of the key ends the channel and starts the cooldown.
pub fn channel_step(key: bool, channeling: &mut bool, cd: &mut u16, cooldown: u16) {
    if *channeling && !key {
        *channeling = false;
        *cd = cooldown;
    }
}

/// The wait after a cast: the channel's beat while the key is held, else the cooldown.
pub fn cast_wait(a: &Ability, channeling: &mut bool, cooldown: u16) -> u16 {
    *channeling = a.channel > 0;
    if a.channel > 0 { a.channel } else { cooldown }
}

/// One tick of the ability key for an ability that may be held (`Ability::charge`), the same
/// on the server and in the client's prediction. `ready`: it could be cast now (cooldown,
/// mana, not silenced). `held` counts the ticks the key has been down. Returns the power in
/// percent when it casts this tick.
pub fn charge_step(a: &Ability, key: bool, ready: bool, held: &mut u16) -> Option<u32> {
    if a.charge.0 == 0 {
        return (key && ready).then_some(100);
    }
    if key && ready {
        *held = (*held + 1).min(a.charge.0);
        return None;
    }
    // Let go (or stopped from casting): what was held is spent either way.
    let h = std::mem::take(held) as u32;
    (h > 0 && ready).then(|| 100 + (a.charge.1 as u32).saturating_sub(100) * h / a.charge.0 as u32)
}

pub const NO_STATUS: u8 = 255;
const NONE_FOR: (u8, u8) = (NO_STATUS, 0);

use crate::status::{ARMORED, ARMOR_BROKEN, BERSERK, BLEEDING, CURSED, DAMAGING, EXPOSED, HEALING, INSPIRED, INVISIBLE, PARALYZED, POISONED, SLOWED, SPEEDY, WEAK};

const NO_ABILITY: Ability = Ability {
    name: "",
    item: "",
    what: "",
    cost: 0,
    cooldown: 0,
    heal: 0,
    heal_radius: 0,
    shot: 0,
    shots: 0,
    spread: 0,
    dmg: 0,
    dmg_per_level: 0,
    stun: 0,
    reach: 0,
    on_self: NONE_FOR,
    on_allies: NONE_FOR,
    on_hit: NONE_FOR,
    blink: 0,
    device: "",
    form: ("", 0),
    charge: (0, 0),
    on_hold: NO_STATUS,
    cleanse: false,
    leech: 0,
    ward: 0,
    channel: 0,
    recall: 0,
    hex: false,
};

pub struct ClassDef {
    pub name: &'static str,
    pub blurb: &'static str,
    /// Stats at level 1.
    pub base: Stats,
    /// Gained on each level: a roll between these, inclusive.
    pub gain: [(u8, u8); STAT_COUNT],
    pub weapon: Weapon,
    pub ability: Ability,
}

pub const CLASSES: [ClassDef; CLASS_COUNT] = [
    ClassDef {
        name: "Paladin",
        blurb: "Fights at close range in heavy armour and heals self and allies.",
        //      HP   MP   ATT DEF SPD DEX VIT WIS
        base: [130, 110, 10, 4, 12, 11, 10, 18],
        gain: [(20, 28), (5, 10), (1, 2), (0, 2), (0, 2), (0, 2), (0, 2), (1, 3)],
        weapon: Weapon { name: "Greatsword", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (34, 50), rate_pct: 100 },
        ability: Ability { name: "Mend", item: "Relic", what: "Heals all nearby and makes them Damaging", cost: 35, cooldown: 60, heal: 40, heal_radius: tiles(5), on_allies: (DAMAGING, 40), ..NO_ABILITY },
    },
    ClassDef {
        name: "Knight",
        blurb: "Fights at close range in very heavy armour and stuns enemies with a shield bash.",
        base: [160, 80, 12, 8, 10, 10, 14, 8],
        gain: [(24, 32), (2, 6), (1, 2), (1, 2), (0, 2), (0, 2), (1, 3), (0, 1)],
        weapon: Weapon { name: "Sword", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (38, 56), rate_pct: 100 },
        ability: Ability { name: "Shield Bash", item: "Shield", what: "A cone that stuns", cost: 30, cooldown: 60, shot: SHIELD_WAVE, shots: 5, spread: deg(12), dmg: 55, dmg_per_level: 6, stun: 75, ..NO_ABILITY },
    },
    ClassDef {
        name: "Soldier",
        blurb: "Fires modern rifles fast and far, and throws grenades that leave enemies exposed.",
        base: [130, 90, 12, 4, 13, 14, 10, 10],
        gain: [(20, 28), (3, 8), (1, 3), (0, 2), (0, 2), (1, 2), (0, 2), (0, 2)],
        weapon: Weapon { name: "Rifle", shot: RIFLE_ROUND, shots: 1, spread: 0, dmg: (14, 20), rate_pct: 170 },
        ability: Ability { name: "Frag Grenade", item: "Grenade", what: "Thrown where you aim; the blast leaves enemies Exposed", cost: 35, cooldown: 45, dmg: 40, dmg_per_level: 5, reach: tiles(7), device: "frag-grenade", ..NO_ABILITY },
    },
    ClassDef {
        name: "Archer",
        blurb: "Attacks from long range with arrows that pass through, and pins enemies down.",
        base: [120, 90, 12, 3, 14, 14, 10, 10],
        gain: [(20, 28), (3, 8), (1, 3), (0, 2), (1, 2), (1, 2), (0, 2), (0, 2)],
        weapon: Weapon { name: "Bow", shot: ARROW, shots: 3, spread: deg(7), dmg: (8, 13), rate_pct: 100 },
        ability: Ability { name: "Longshot", item: "Quiver", what: "A heavy piercing arrow that pins (Paralyzed)", cost: 30, cooldown: 45, shot: HEAVY_ARROW, shots: 1, dmg: 110, dmg_per_level: 12, on_hit: (PARALYZED, 15), ..NO_ABILITY },
    },
    ClassDef {
        name: "Sheriff",
        blurb: "Fires handguns at medium range and empties the whole cylinder in a cone.",
        base: [120, 90, 13, 3, 15, 15, 10, 10],
        gain: [(20, 28), (3, 8), (1, 3), (0, 2), (1, 2), (1, 2), (0, 2), (0, 2)],
        weapon: Weapon { name: "Pistol", shot: PISTOL_ROUND, shots: 2, spread: deg(4), dmg: (9, 14), rate_pct: 140 },
        ability: Ability { name: "Fan the Hammer", item: "Speedloader", what: "Six rounds in a fan; you go Berserk", cost: 30, cooldown: 40, shot: PISTOL_ROUND, shots: 6, spread: deg(9), dmg: 42, dmg_per_level: 5, on_self: (BERSERK, 40), ..NO_ABILITY },
    },
    ClassDef {
        name: "Death Knight",
        blurb: "Cleaves at close range and drains life from enemies to heal self.",
        base: [170, 80, 14, 7, 10, 8, 13, 8],
        gain: [(24, 32), (2, 6), (1, 2), (0, 2), (0, 2), (0, 2), (1, 3), (0, 1)],
        weapon: Weapon { name: "Greatsword", shot: GREAT_CLEAVE, shots: 3, spread: deg(16), dmg: (22, 32), rate_pct: 75 },
        ability: Ability { name: "Soul Reap", item: "Skull", what: "A ring of souls that Curses; each enemy struck heals you", cost: 35, cooldown: 60, heal: 25, heal_radius: tiles(1), shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 45, dmg_per_level: 5, on_hit: (CURSED, 40), leech: 3, ..NO_ABILITY },
    },
    ClassDef {
        name: "Hunter",
        blurb: "Heavy bolts that punch through. Long reach, slow to load.",
        base: [125, 90, 14, 3, 12, 11, 10, 10],
        gain: [(20, 28), (3, 8), (1, 3), (0, 2), (0, 2), (1, 2), (0, 2), (0, 2)],
        weapon: Weapon { name: "Crossbow", shot: CROSSBOW_BOLT, shots: 1, spread: 0, dmg: (36, 52), rate_pct: 70 },
        ability: Ability { name: "Bolt Storm", item: "Bolt Case", what: "Five piercing bolts that break armour", cost: 35, cooldown: 50, shot: CROSSBOW_BOLT, shots: 5, spread: deg(8), dmg: 70, dmg_per_level: 7, on_hit: (ARMOR_BROKEN, 30), ..NO_ABILITY },
    },
    ClassDef {
        name: "Riot Officer",
        blurb: "Baton and riot shield. Hard to kill, stuns what it hits.",
        base: [180, 70, 10, 10, 11, 11, 15, 6],
        gain: [(24, 32), (2, 5), (1, 2), (1, 2), (0, 2), (0, 2), (1, 3), (0, 1)],
        weapon: Weapon { name: "Baton", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (30, 44), rate_pct: 110 },
        ability: Ability { name: "Shield Charge", item: "Riot Shield", what: "A wide cone that stuns; you are Armored", cost: 30, cooldown: 55, shot: SHIELD_WAVE, shots: 7, spread: deg(12), dmg: 45, dmg_per_level: 5, stun: 90, on_self: (ARMORED, 40), ..NO_ABILITY },
    },
    // The four below were shaped against the reference pack (2026-12-13): a caster with low
    // health and long reach, a fast swordsman whose cuts pass through, a support archer, and
    // the quickest class with a mid-range blade. Weapon numbers are for tier 0.
    ClassDef {
        name: "Wizard",
        blurb: "Deals damage from a long distance and blasts enemies with powerful spells.",
        //      HP   MP   ATT DEF SPD DEX VIT WIS
        base: [105, 130, 14, 2, 11, 13, 8, 16],
        gain: [(20, 26), (6, 11), (1, 2), (0, 2), (0, 2), (1, 3), (0, 2), (1, 2)],
        weapon: Weapon { name: "Staff", shot: STAFF_WAVE, shots: 2, spread: 0, dmg: (13, 22), rate_pct: 100 },
        ability: Ability { name: "Arcane Burst", item: "Spellbook", what: "A ring of sparks where you aim", cost: 35, cooldown: 45, shot: SOUL_SPARK, shots: 14, spread: 0, dmg: 48, dmg_per_level: 5, reach: tiles(8), ..NO_ABILITY },
    },
    ClassDef {
        name: "Ninja",
        blurb: "Relies on speed and skill, using katanas and ninja stars to deal big damage.",
        base: [150, 80, 11, 4, 15, 10, 12, 9],
        gain: [(22, 30), (2, 6), (1, 3), (0, 2), (1, 2), (1, 3), (1, 2), (1, 2)],
        weapon: Weapon { name: "Katana", shot: KATANA_SLASH, shots: 1, spread: 0, dmg: (32, 48), rate_pct: 100 },
        ability: Ability { name: "Star Throw", item: "Shuriken", what: "Hold to run fast; let go to throw a star, harder the longer you held", cost: 30, cooldown: 40, shot: SHURIKEN, shots: 1, dmg: 70, dmg_per_level: 7, charge: (45, 220), on_hold: SPEEDY, ..NO_ABILITY },
    },
    ClassDef {
        name: "Bard",
        blurb: "Plays a lute to inspire allies and enhance their combat capabilities.",
        base: [120, 120, 12, 2, 13, 10, 8, 14],
        gain: [(21, 28), (5, 10), (1, 2), (0, 2), (1, 2), (1, 3), (0, 2), (1, 3)],
        weapon: Weapon { name: "Bow", shot: ARROW, shots: 2, spread: deg(5), dmg: (10, 15), rate_pct: 100 },
        ability: Ability { name: "Ballad", item: "Lute", what: "All nearby are Inspired: their shots fly farther", cost: 35, cooldown: 60, heal_radius: tiles(5), on_allies: (INSPIRED, 50), ..NO_ABILITY },
    },
    ClassDef {
        name: "Rogue",
        blurb: "Relies on speed to deal damage at medium range while avoiding attacks.",
        base: [120, 85, 13, 2, 17, 14, 8, 9],
        gain: [(21, 29), (3, 7), (1, 2), (0, 2), (1, 2), (1, 3), (0, 2), (0, 2)],
        weapon: Weapon { name: "Dagger", shot: DAGGER_STAB, shots: 1, spread: 0, dmg: (27, 41), rate_pct: 110 },
        ability: Ability { name: "Vanish", item: "Cloak", what: "Invisible: monsters lose you (bosses still see)", cost: 40, cooldown: 150, on_self: (INVISIBLE, 40), ..NO_ABILITY },
    },
    // The ten of 2026-12-13 (Austin's roster), shaped against the reference pack. First pass:
    // lightning does not chain, spirits are a burst, forms are buffs, the prism leaves no decoy.
    ClassDef {
        name: "Priest",
        blurb: "Attacks at long range and can heal self and allies.",
        base: [105, 130, 12, 2, 12, 12, 8, 18],
        gain: [(20, 26), (6, 11), (1, 3), (0, 2), (1, 2), (1, 2), (0, 2), (1, 3)],
        weapon: Weapon { name: "Wand", shot: WAND_BOLT, shots: 1, spread: 0, dmg: (24, 36), rate_pct: 100 },
        ability: Ability { name: "Prayer", item: "Tome", what: "Heals and cleanses all nearby and leaves them Healing", cost: 35, cooldown: 60, heal: 45, heal_radius: tiles(5), on_allies: (HEALING, 30), cleanse: true, ..NO_ABILITY },
    },
    ClassDef {
        name: "Warrior",
        blurb: "Wears strong armour; a war cry makes allies hit harder.",
        base: [165, 80, 14, 6, 10, 10, 14, 8],
        gain: [(24, 32), (2, 6), (1, 3), (0, 2), (0, 2), (0, 2), (1, 3), (0, 2)],
        weapon: Weapon { name: "Sword", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (38, 56), rate_pct: 100 },
        ability: Ability { name: "War Cry", item: "Helm", what: "All nearby are Damaging; you go Speedy", cost: 35, cooldown: 90, heal_radius: tiles(5), on_self: (SPEEDY, 40), on_allies: (DAMAGING, 40), ..NO_ABILITY },
    },
    ClassDef {
        name: "Assassin",
        blurb: "Fights from medium range and uses poison to damage enemies over time.",
        base: [120, 95, 13, 2, 15, 14, 8, 11],
        gain: [(21, 28), (4, 8), (1, 3), (0, 2), (1, 2), (1, 3), (0, 2), (1, 2)],
        weapon: Weapon { name: "Dagger", shot: DAGGER_STAB, shots: 1, spread: 0, dmg: (27, 41), rate_pct: 110 },
        ability: Ability { name: "Poison Vial", item: "Poison", what: "Bursts where you aim; leaves enemies Poisoned", cost: 35, cooldown: 45, shot: FRAG_SHARD, shots: 12, spread: 0, dmg: 28, dmg_per_level: 3, reach: tiles(7), on_hit: (POISONED, 60), ..NO_ABILITY },
    },
    ClassDef {
        name: "Necromancer",
        blurb: "Drains life from enemies to heal self and allies.",
        base: [105, 130, 14, 2, 11, 12, 8, 17],
        gain: [(20, 26), (6, 11), (1, 3), (0, 2), (0, 2), (1, 2), (0, 2), (1, 3)],
        weapon: Weapon { name: "Staff", shot: STAFF_WAVE, shots: 2, spread: 0, dmg: (13, 22), rate_pct: 100 },
        ability: Ability { name: "Drain", item: "Skull", what: "A ring of souls where you aim; each enemy struck heals all near you", cost: 40, cooldown: 60, heal: 28, heal_radius: tiles(4), shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 40, dmg_per_level: 4, reach: tiles(8), leech: 4, ..NO_ABILITY },
    },
    ClassDef {
        name: "Mage",
        blurb: "Builds Hex on enemies with a staff, then detonates it with a crystal orb.",
        base: [105, 130, 13, 2, 12, 13, 8, 17],
        gain: [(20, 26), (6, 11), (1, 2), (0, 2), (1, 2), (1, 3), (0, 2), (1, 3)],
        weapon: Weapon { name: "Staff", shot: STAFF_WAVE, shots: 2, spread: 0, dmg: (13, 22), rate_pct: 100 },
        ability: Ability { name: "Detonate", item: "Orb", what: "Detonates Hex where you aim: more Hex, more damage; Curses at 50, Petrifies at 100", cost: 40, cooldown: 90, shot: SOUL_SPARK, shots: 16, spread: 0, dmg: 15, dmg_per_level: 2, reach: tiles(8), hex: true, ..NO_ABILITY },
    },
    ClassDef {
        name: "Witch",
        blurb: "Fights with a dagger while using a magical prism to slip away from enemies.",
        base: [120, 90, 13, 2, 16, 14, 8, 11],
        gain: [(21, 28), (3, 7), (1, 3), (0, 2), (1, 2), (1, 3), (0, 2), (1, 2)],
        weapon: Weapon { name: "Dagger", shot: DAGGER_STAB, shots: 1, spread: 0, dmg: (27, 41), rate_pct: 110 },
        ability: Ability { name: "Mirror Step", item: "Prism", what: "Step to where you aim, unseen, leaving a decoy behind", cost: 35, cooldown: 75, on_self: (INVISIBLE, 20), blink: tiles(7), device: "decoy", ..NO_ABILITY },
    },
    ClassDef {
        name: "Sorcerer",
        blurb: "Fires blasts of lightning from a scepter through enemies.",
        base: [105, 130, 13, 2, 12, 12, 12, 15],
        gain: [(20, 26), (6, 11), (1, 3), (0, 2), (1, 2), (1, 2), (1, 3), (1, 2)],
        weapon: Weapon { name: "Wand", shot: WAND_BOLT, shots: 1, spread: 0, dmg: (24, 36), rate_pct: 100 },
        ability: Ability { name: "Lightning", item: "Scepter", what: "Two bolts that jump from enemy to enemy", cost: 35, cooldown: 45, shot: CHAIN_BOLT, shots: 2, spread: deg(8), dmg: 70, dmg_per_level: 7, ..NO_ABILITY },
    },
    ClassDef {
        name: "Summoner",
        blurb: "Calls spirits that fight alongside and boost damage output.",
        base: [105, 130, 12, 2, 12, 14, 8, 17],
        gain: [(20, 26), (6, 11), (1, 2), (0, 2), (1, 2), (1, 3), (0, 2), (1, 3)],
        weapon: Weapon { name: "Wand", shot: WAND_BOLT, shots: 1, spread: 0, dmg: (24, 36), rate_pct: 100 },
        ability: Ability { name: "Summon", item: "Mace", what: "Calls a wisp that follows you and fights; three at most", cost: 40, cooldown: 60, dmg: 36, dmg_per_level: 4, reach: tiles(2), device: "wisp-minion", ..NO_ABILITY },
    },
    ClassDef {
        name: "Samurai",
        blurb: "Dashes and slashes enemies at close range to bolster combat effectiveness.",
        base: [150, 80, 13, 5, 13, 11, 12, 8],
        gain: [(23, 31), (2, 6), (1, 3), (0, 2), (1, 2), (1, 2), (1, 2), (0, 2)],
        weapon: Weapon { name: "Katana", shot: KATANA_SLASH, shots: 1, spread: 0, dmg: (32, 48), rate_pct: 100 },
        ability: Ability { name: "Dash", item: "Sheath", what: "Dash to where you aim and cut wide; leaves enemies Exposed", cost: 30, cooldown: 45, shot: KATANA_SLASH, shots: 5, spread: deg(24), dmg: 60, dmg_per_level: 6, on_hit: (EXPOSED, 30), blink: tiles(5), ..NO_ABILITY },
    },
    ClassDef {
        name: "Druid",
        blurb: "Shapeshifts between forms to adapt to any battle.",
        base: [125, 100, 12, 3, 13, 12, 10, 12],
        gain: [(21, 28), (4, 8), (1, 2), (0, 2), (1, 2), (1, 3), (0, 2), (1, 2)],
        weapon: Weapon { name: "Wand", shot: WAND_BOLT, shots: 1, spread: 0, dmg: (24, 36), rate_pct: 100 },
        ability: Ability { name: "Wolf Form", item: "Charm", what: "Become a wolf: fast, with quick claws", cost: 35, cooldown: 90, form: ("wolf", 80), ..NO_ABILITY },
    },
];

// ---- Ability styles ---------------------------------------------------------------------------

/// How many styles each class's ability item comes in besides its standard one.
pub const STYLES: usize = 3;

/// Other styles of each class's ability: the same item kind and tier with another effect, one
/// for each way to play (damage, control, support, speed, fury). An item's style is its
/// `Mods::variant` (0 standard, 1-3 these), so it survives the Market and the bank. A player
/// carries a few in the pack and swaps mid-fight with the pack keys (1-0, -, =); the cooldown
/// belongs to the character, so swapping never resets it. The item is named
/// "<name> of <style>" (`STYLE_NAMES`).
pub const STYLE_NAMES: [[&str; STYLES]; CLASS_COUNT] = [
    ["Valor", "Swiftness", "Warding"],
    ["the Bulwark", "Rallying", "Sundering"],
    ["Clusters", "the Sentry", "Fire"],
    ["Volleys", "Seeking", "Snares"],
    ["Execution", "Quickdraw", "Ricochets"],
    ["Dread", "Blood", "Grasping"],
    ["Siege", "Barbs", "Pinning"],
    ["Shock", "Holding", "Tear Gas"],
    ["Frost", "Hexes", "Force"],
    ["Shadows", "Venom", "the Wind"],
    ["Vigor", "War", "Discord"],
    ["Ambush", "Smoke", "Haste"],
    ["Grace", "Zeal", "Judgment"],
    ["Fury", "Iron", "Thunder"],
    ["Venom", "Nerve Toxin", "Rot"],
    ["Dread", "Blood", "Grasping"],
    ["Unraveling", "Slowing", "the Nova"],
    ["Shadows", "Flight", "Trickery"],
    ["Storms", "Sparks", "Ruin"],
    ["Swarms", "Guardians", "Hunger"],
    ["the Gale", "Focus", "Bleeding"],
    ["the Bear", "the Hawk", "the Serpent"],
];

pub const ABILITY_STYLES: [[Ability; STYLES]; CLASS_COUNT] = [
    // Paladin: the Relic's blessing, three other ways.
    [
        Ability { name: "Valor", item: "Relic", what: "An aura round you: all nearby go Berserk", cost: 40, cooldown: 120, device: "valor-aura", ..NO_ABILITY },
        Ability { name: "Swiftness", item: "Relic", what: "All nearby go Speedy", cost: 30, cooldown: 90, heal_radius: tiles(5), on_allies: (SPEEDY, 50), ..NO_ABILITY },
        Ability { name: "Warding", item: "Relic", what: "An aura round you that mends and Armors", cost: 40, cooldown: 120, heal: 15, device: "warding-aura", ..NO_ABILITY },
    ],
    // Knight.
    [
        Ability { name: "Bulwark", item: "Shield", what: "A shield over all nearby that soaks damage", cost: 45, cooldown: 100, heal: 100, heal_radius: tiles(4), ward: 60, ..NO_ABILITY },
        Ability { name: "Rally", item: "Shield", what: "A short cone; you go Berserk", cost: 30, cooldown: 90, shot: SHIELD_WAVE, shots: 3, spread: deg(12), dmg: 35, dmg_per_level: 4, on_self: (BERSERK, 40), ..NO_ABILITY },
        Ability { name: "Sunder", item: "Shield", what: "A hard cone that breaks armour", cost: 35, cooldown: 60, shot: SHIELD_WAVE, shots: 5, spread: deg(10), dmg: 75, dmg_per_level: 8, on_hit: (ARMOR_BROKEN, 30), ..NO_ABILITY },
    ],
    // Soldier.
    [
        Ability { name: "Cluster Bomb", item: "Grenade", what: "Bursts, then scatters three bomblets", cost: 40, cooldown: 60, dmg: 40, dmg_per_level: 5, reach: tiles(7), device: "cluster-bomb", ..NO_ABILITY },
        Ability { name: "Sentry", item: "Grenade", what: "A turret that stands and shoots", cost: 40, cooldown: 120, dmg: 40, dmg_per_level: 5, reach: tiles(2), device: "turret", ..NO_ABILITY },
        Ability { name: "Incendiary", item: "Grenade", what: "A blast that Curses and leaves fire", cost: 45, cooldown: 60, dmg: 45, dmg_per_level: 6, reach: tiles(7), device: "fire-bomb", ..NO_ABILITY },
    ],
    // Archer.
    [
        Ability { name: "Volley", item: "Quiver", what: "Five arrows in a fan", cost: 35, cooldown: 45, shot: HEAVY_ARROW, shots: 5, spread: deg(9), dmg: 60, dmg_per_level: 7, ..NO_ABILITY },
        Ability { name: "Seeker", item: "Quiver", what: "An arrow that hunts the nearest enemy", cost: 30, cooldown: 30, dmg: 90, dmg_per_level: 10, reach: tiles(1), device: "seeker", ..NO_ABILITY },
        Ability { name: "Snare", item: "Quiver", what: "A trap where you aim that Slows", cost: 30, cooldown: 60, dmg: 70, dmg_per_level: 8, reach: tiles(7), device: "snare-trap", ..NO_ABILITY },
    ],
    // Gunslinger.
    [
        Ability { name: "Execution", item: "Speedloader", what: "One heavy round; leaves it Exposed", cost: 35, cooldown: 60, shot: PISTOL_ROUND, shots: 1, dmg: 160, dmg_per_level: 16, on_hit: (EXPOSED, 40), ..NO_ABILITY },
        Ability { name: "Quickdraw", item: "Speedloader", what: "Three rounds; you go Speedy", cost: 30, cooldown: 75, shot: PISTOL_ROUND, shots: 3, spread: deg(6), dmg: 35, dmg_per_level: 4, on_self: (SPEEDY, 40), ..NO_ABILITY },
        Ability { name: "Ricochet", item: "Speedloader", what: "A ring of rounds that Weaken", cost: 35, cooldown: 60, shot: PISTOL_ROUND, shots: 10, spread: 0, dmg: 35, dmg_per_level: 4, on_hit: (WEAK, 30), ..NO_ABILITY },
    ],
    // Death Knight.
    [
        Ability { name: "Dread", item: "Skull", what: "A ring of souls that Weakens", cost: 35, cooldown: 60, shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 40, dmg_per_level: 5, on_hit: (WEAK, 40), ..NO_ABILITY },
        Ability { name: "Blood Rite", item: "Skull", what: "You hit harder (Damaging)", cost: 30, cooldown: 120, on_self: (DAMAGING, 50), ..NO_ABILITY },
        Ability { name: "Grasp", item: "Skull", what: "A cone of souls that stuns and Slows", cost: 35, cooldown: 75, shot: SOUL_SPARK, shots: 5, spread: deg(10), dmg: 40, dmg_per_level: 5, stun: 60, on_hit: (SLOWED, 40), ..NO_ABILITY },
    ],
    // Hunter.
    [
        Ability { name: "Siege Bolt", item: "Bolt Case", what: "One huge bolt; leaves it Exposed", cost: 40, cooldown: 60, shot: CROSSBOW_BOLT, shots: 1, dmg: 190, dmg_per_level: 18, on_hit: (EXPOSED, 40), ..NO_ABILITY },
        Ability { name: "Barbs", item: "Bolt Case", what: "Three bolts that Curse", cost: 35, cooldown: 50, shot: CROSSBOW_BOLT, shots: 3, spread: deg(8), dmg: 65, dmg_per_level: 7, on_hit: (CURSED, 30), ..NO_ABILITY },
        Ability { name: "Pinning", item: "Bolt Case", what: "Five bolts that pin (Paralyzed)", cost: 35, cooldown: 75, shot: CROSSBOW_BOLT, shots: 5, spread: deg(8), dmg: 40, dmg_per_level: 4, on_hit: (PARALYZED, 15), ..NO_ABILITY },
    ],
    // Riot Officer.
    [
        Ability { name: "Taser", item: "Riot Shield", what: "One shot that stuns long", cost: 30, cooldown: 75, shot: PISTOL_ROUND, shots: 1, dmg: 40, dmg_per_level: 4, stun: 150, ..NO_ABILITY },
        Ability { name: "Hold the Line", item: "Riot Shield", what: "All nearby are Armored", cost: 35, cooldown: 90, heal_radius: tiles(5), on_allies: (ARMORED, 40), ..NO_ABILITY },
        Ability { name: "Tear Gas", item: "Riot Shield", what: "A ring that Slows", cost: 35, cooldown: 75, shot: SHIELD_WAVE, shots: 10, spread: 0, dmg: 25, dmg_per_level: 3, on_hit: (SLOWED, 40), ..NO_ABILITY },
    ],
    // Wizard.
    [
        Ability { name: "Frost Burst", item: "Spellbook", what: "A ring where you aim that Slows", cost: 35, cooldown: 50, shot: SOUL_SPARK, shots: 14, spread: 0, dmg: 34, dmg_per_level: 4, reach: tiles(8), on_hit: (SLOWED, 30), ..NO_ABILITY },
        Ability { name: "Hex", item: "Spellbook", what: "A ring where you aim that Curses", cost: 40, cooldown: 60, shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 30, dmg_per_level: 3, reach: tiles(8), on_hit: (CURSED, 40), ..NO_ABILITY },
        Ability { name: "Force Wave", item: "Spellbook", what: "A hard cone from your hands; leaves enemies Weak", cost: 35, cooldown: 45, shot: SOUL_SPARK, shots: 7, spread: deg(10), dmg: 62, dmg_per_level: 6, on_hit: (WEAK, 30), ..NO_ABILITY },
    ],
    // Ninja.
    [
        Ability { name: "Shadow Stars", item: "Shuriken", what: "Three stars in a fan", cost: 30, cooldown: 40, shot: SHURIKEN, shots: 3, spread: deg(10), dmg: 55, dmg_per_level: 6, ..NO_ABILITY },
        Ability { name: "Venom Star", item: "Shuriken", what: "A star that leaves enemies Bleeding", cost: 30, cooldown: 45, shot: SHURIKEN, shots: 1, dmg: 80, dmg_per_level: 8, on_hit: (BLEEDING, 40), ..NO_ABILITY },
        Ability { name: "Wind Step", item: "Shuriken", what: "You go Berserk", cost: 30, cooldown: 90, on_self: (BERSERK, 40), ..NO_ABILITY },
    ],
    // Bard.
    [
        Ability { name: "Song of Vigor", item: "Lute", what: "Hold: a song that keeps mending all nearby; you are Slowed", cost: 12, cooldown: 90, heal: 10, heal_radius: tiles(5), channel: 10, on_hold: SLOWED, ..NO_ABILITY },
        Ability { name: "War Song", item: "Lute", what: "All nearby go Berserk", cost: 40, cooldown: 90, heal_radius: tiles(5), on_allies: (BERSERK, 30), ..NO_ABILITY },
        Ability { name: "Discord", item: "Lute", what: "A ring of sour notes; leaves enemies Weak", cost: 35, cooldown: 50, shot: LUTE_NOTE, shots: 10, spread: 0, dmg: 40, dmg_per_level: 4, on_hit: (WEAK, 40), ..NO_ABILITY },
    ],
    // Rogue.
    [
        Ability { name: "Ambush", item: "Cloak", what: "You are Damaging", cost: 35, cooldown: 120, on_self: (DAMAGING, 40), ..NO_ABILITY },
        Ability { name: "Smoke Bomb", item: "Cloak", what: "A ring of blades that Slows", cost: 35, cooldown: 50, shot: DAGGER_STAB, shots: 10, spread: 0, dmg: 36, dmg_per_level: 4, on_hit: (SLOWED, 30), ..NO_ABILITY },
        Ability { name: "Haste", item: "Cloak", what: "You go Speedy", cost: 25, cooldown: 90, on_self: (SPEEDY, 50), ..NO_ABILITY },
    ],
    // Priest.
    [
        Ability { name: "Grace", item: "Tome", what: "A big heal for all nearby", cost: 45, cooldown: 90, heal: 70, heal_radius: tiles(5), ..NO_ABILITY },
        Ability { name: "Zeal", item: "Tome", what: "A small heal; all nearby are Damaging", cost: 40, cooldown: 90, heal: 15, heal_radius: tiles(5), on_allies: (DAMAGING, 40), ..NO_ABILITY },
        Ability { name: "Judgment", item: "Tome", what: "A ring of light where you aim that Weakens", cost: 35, cooldown: 50, shot: WAND_BOLT, shots: 10, spread: 0, dmg: 38, dmg_per_level: 4, reach: tiles(7), on_hit: (WEAK, 30), ..NO_ABILITY },
    ],
    // Warrior.
    [
        Ability { name: "Fury", item: "Helm", what: "All nearby go Berserk", cost: 40, cooldown: 90, heal_radius: tiles(5), on_allies: (BERSERK, 30), ..NO_ABILITY },
        Ability { name: "Iron Will", item: "Helm", what: "All nearby are Armored", cost: 35, cooldown: 90, heal_radius: tiles(5), on_allies: (ARMORED, 40), ..NO_ABILITY },
        Ability { name: "Thunderclap", item: "Helm", what: "A ring that stuns", cost: 35, cooldown: 60, shot: SHIELD_WAVE, shots: 10, spread: 0, dmg: 40, dmg_per_level: 4, stun: 60, ..NO_ABILITY },
    ],
    // Assassin.
    [
        Ability { name: "Venom", item: "Poison", what: "One vial that hits hard and leaves enemies Bleeding", cost: 30, cooldown: 45, shot: FRAG_SHARD, shots: 6, spread: 0, dmg: 55, dmg_per_level: 6, reach: tiles(7), on_hit: (BLEEDING, 40), ..NO_ABILITY },
        Ability { name: "Nerve Toxin", item: "Poison", what: "Bursts where you aim; pins enemies (Paralyzed)", cost: 40, cooldown: 75, shot: FRAG_SHARD, shots: 10, spread: 0, dmg: 20, dmg_per_level: 2, reach: tiles(7), on_hit: (PARALYZED, 15), ..NO_ABILITY },
        Ability { name: "Rot", item: "Poison", what: "Bursts where you aim; breaks armour", cost: 35, cooldown: 60, shot: FRAG_SHARD, shots: 10, spread: 0, dmg: 24, dmg_per_level: 3, reach: tiles(7), on_hit: (ARMOR_BROKEN, 40), ..NO_ABILITY },
    ],
    // Necromancer.
    [
        Ability { name: "Dread", item: "Skull", what: "A ring of souls where you aim that Curses", cost: 40, cooldown: 60, shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 34, dmg_per_level: 4, reach: tiles(8), on_hit: (CURSED, 40), ..NO_ABILITY },
        Ability { name: "Blood Rite", item: "Skull", what: "A big heal for all near you", cost: 45, cooldown: 90, heal: 55, heal_radius: tiles(4), ..NO_ABILITY },
        Ability { name: "Grasp", item: "Skull", what: "A ring of souls where you aim that Slows", cost: 35, cooldown: 50, shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 34, dmg_per_level: 4, reach: tiles(8), on_hit: (SLOWED, 40), ..NO_ABILITY },
    ],
    // Mage: every orb detonates Hex; each style adds its own rider.
    [
        Ability { name: "Unravel", item: "Orb", what: "Detonates Hex where you aim and leaves enemies Exposed", cost: 40, cooldown: 90, shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 13, dmg_per_level: 2, reach: tiles(8), on_hit: (EXPOSED, 40), hex: true, ..NO_ABILITY },
        Ability { name: "Slow Time", item: "Orb", what: "Detonates Hex where you aim and slows time for enemies", cost: 40, cooldown: 90, shot: SOUL_SPARK, shots: 12, spread: 0, dmg: 12, dmg_per_level: 2, reach: tiles(8), on_hit: (crate::status::TEMPORAL_SLOW, 30), hex: true, ..NO_ABILITY },
        Ability { name: "Hex Nova", item: "Orb", what: "A wide detonation of Hex where you aim", cost: 45, cooldown: 90, shot: SOUL_SPARK, shots: 24, spread: 0, dmg: 12, dmg_per_level: 2, reach: tiles(9), hex: true, ..NO_ABILITY },
    ],
    // Witch.
    [
        Ability { name: "Shadow Step", item: "Prism", what: "Step to where you aim, Damaging; press again to step back", cost: 35, cooldown: 75, on_self: (DAMAGING, 30), blink: tiles(7), recall: 40, ..NO_ABILITY },
        Ability { name: "Flight", item: "Prism", what: "A long step; you go Speedy", cost: 30, cooldown: 60, on_self: (SPEEDY, 30), blink: tiles(10), ..NO_ABILITY },
        Ability { name: "Trick", item: "Prism", what: "Step toward your aim and burst into a ring of blades that Slows", cost: 35, cooldown: 60, shot: DAGGER_STAB, shots: 10, spread: 0, dmg: 34, dmg_per_level: 4, on_hit: (SLOWED, 30), blink: tiles(6), ..NO_ABILITY },
    ],
    // Sorcerer.
    [
        Ability { name: "Storm", item: "Scepter", what: "Hold: lightning keeps striking where you aim; you are Slowed", cost: 14, cooldown: 50, shot: WAND_BOLT, shots: 8, spread: 0, dmg: 18, dmg_per_level: 2, reach: tiles(7), channel: 10, on_hold: SLOWED, ..NO_ABILITY },
        Ability { name: "Spark", item: "Scepter", what: "One heavy bolt that stuns", cost: 30, cooldown: 45, shot: WAND_BOLT, shots: 1, dmg: 110, dmg_per_level: 11, stun: 45, ..NO_ABILITY },
        Ability { name: "Ruin", item: "Scepter", what: "Five bolts in a fan that leave enemies Exposed", cost: 35, cooldown: 60, shot: WAND_BOLT, shots: 5, spread: deg(6), dmg: 46, dmg_per_level: 5, on_hit: (EXPOSED, 40), ..NO_ABILITY },
    ],
    // Summoner.
    [
        Ability { name: "Swarm", item: "Mace", what: "Calls a small quick spirit; five at most", cost: 25, cooldown: 30, dmg: 30, dmg_per_level: 3, reach: tiles(2), device: "swarmling", ..NO_ABILITY },
        Ability { name: "Guardian", item: "Mace", what: "Calls a guardian that draws enemies and Armors allies", cost: 45, cooldown: 150, reach: tiles(2), device: "guardian", ..NO_ABILITY },
        Ability { name: "Hunger", item: "Mace", what: "Calls a wisp that fights and mends; two at most", cost: 40, cooldown: 75, dmg: 30, dmg_per_level: 3, reach: tiles(2), device: "leech-wisp", ..NO_ABILITY },
    ],
    // Samurai.
    [
        Ability { name: "Gale", item: "Sheath", what: "A long dash, Speedy; press again to dash back", cost: 30, cooldown: 60, on_self: (SPEEDY, 40), blink: tiles(8), recall: 30, ..NO_ABILITY },
        Ability { name: "Focus", item: "Sheath", what: "You go Berserk", cost: 30, cooldown: 90, on_self: (BERSERK, 40), ..NO_ABILITY },
        Ability { name: "Open Vein", item: "Sheath", what: "Dash and cut wide; leaves enemies Bleeding", cost: 30, cooldown: 50, shot: KATANA_SLASH, shots: 5, spread: deg(24), dmg: 45, dmg_per_level: 5, on_hit: (BLEEDING, 40), blink: tiles(5), ..NO_ABILITY },
    ],
    // Druid.
    [
        Ability { name: "Bear Form", item: "Charm", what: "Become a bear: slow, tough, heavy claws", cost: 35, cooldown: 90, form: ("bear", 80), ..NO_ABILITY },
        Ability { name: "Hawk Form", item: "Charm", what: "Become a hawk: fast, shooting from range", cost: 35, cooldown: 90, form: ("hawk", 80), ..NO_ABILITY },
        Ability { name: "Serpent Form", item: "Charm", what: "A ring of venom; leaves enemies Poisoned", cost: 35, cooldown: 50, shot: FRAG_SHARD, shots: 12, spread: 0, dmg: 34, dmg_per_level: 4, on_hit: (POISONED, 50), ..NO_ABILITY },
    ],
];

/// An ability's text as the player reads it: an ability that Inspires allies adds how much
/// harder Inspired shots hit when the world turns that on (`EconConfig::inspired_pct`, GPL-05;
/// 0 when off or not known, as on character select).
pub fn ability_text(a: &Ability, inspired_pct: i32) -> String {
    if a.on_allies.0 == INSPIRED && inspired_pct > 0 {
        format!("{} and hit {inspired_pct}% harder", a.what)
    } else {
        a.what.to_string()
    }
}

/// A class's ability in style `style` (0 the standard one).
pub fn ability_style(class_id: u8, style: u8) -> &'static Ability {
    match style as usize {
        1..=STYLES => &ABILITY_STYLES[class_id as usize % CLASS_COUNT][style as usize - 1],
        _ => &class(class_id).ability,
    }
}

impl Ability {
    /// Does casting it reach allies (a heal or a blessing)?
    pub fn blesses(&self) -> bool {
        (self.heal > 0 && self.leech == 0) || self.on_allies.0 != NO_STATUS || self.cleanse
    }
}

pub fn class(id: u8) -> &'static ClassDef {
    &CLASSES[id as usize % CLASS_COUNT]
}

/// The classes that can be played, in the order the character screen shows them.
/// Hunter and Riot Officer were retired (Austin, 2026-12-13): their ids, numbers and gear
/// families stay so old saves still read, but nobody can make, play, drop or buy them.
pub const PLAYABLE: [u8; 20] = [
    ROGUE, WIZARD, PRIEST_CLASS, WARRIOR, ASSASSIN, NECROMANCER, MAGE, WITCH, SORCERER, NINJA, BARD, SUMMONER, SAMURAI, DRUID, SOLDIER, GUNSLINGER, ARCHER, KNIGHT, PALADIN,
    DEATH_KNIGHT,
];

pub fn playable(id: u8) -> bool {
    PLAYABLE.contains(&id)
}

/// The class a seeded character plays: how residents come to be a mix of the playable ones.
pub fn seeded_class(seed: u64) -> u8 {
    PLAYABLE[below(mix(seed ^ 0xC1A5_5E5), PLAYABLE.len() as u32) as usize]
}

/// A character's stats are a pure function of class, seed and level: each level's gains are
/// rolled from the seed, so two characters of one class differ a little, for life, and the
/// stats never need saving.
pub fn stats_at(class_id: u8, seed: u64, level: u16) -> Stats {
    let def = class(class_id);
    let mut s = def.base;
    for lv in 2..=level.clamp(1, MAX_LEVEL) {
        for (i, &(lo, hi)) in def.gain.iter().enumerate() {
            let r = mix(seed ^ 0x57A7_0000 ^ ((lv as u64) << 8) ^ i as u64);
            s[i] += lo as u16 + below(r, (hi - lo) as u32 + 1) as u16;
        }
    }
    for (i, v) in s.iter_mut().enumerate() {
        *v = (*v).min(base_cap(class_id, i));
    }
    s
}

/// The most a class's own stats reach from levelling (Austin, 2026-12-13: cap the classes' base
/// stats so none is overpowered; gear, prestige and elixirs still add on top, uncapped): the
/// level-20 value of an average roll. A lucky roller gets there sooner; nobody passes it.
pub fn base_cap(class_id: u8, stat: usize) -> u16 {
    let def = class(class_id);
    let (lo, hi) = def.gain[stat % STAT_COUNT];
    def.base[stat % STAT_COUNT] + (MAX_LEVEL - 1) * (lo as u16 + hi as u16) / 2
}

// ---- What each stat does ----------------------------------------------------------------------

/// SPD: distance per tick. 4 + 5.6 x SPD / 75 tiles a second.
pub fn move_speed(spd: u16) -> Fx {
    (ONE as i64 * (3000 + 56 * spd as i64) / (750 * TICK_HZ as i64)) as Fx
}

/// DEX: ticks between attacks, in 1/256 of a tick so no rate is rounded away.
/// 1.5 + 6.5 x DEX / 75 attacks a second, times the weapon's rate of fire.
pub fn fire_period_q8(dex: u16, rate_pct: u32) -> u16 {
    let milli_aps = (4500 + 260 * dex as u64) / 3 * rate_pct as u64 / 100;
    (TICK_HZ as u64 * 256 * 1000 / milli_aps.max(1)).clamp(256, 65535) as u16
}

/// ATT: weapon damage in percent. 0.5 + ATT / 50.
pub fn attack_pct(att: u16) -> i32 {
    50 + 2 * att as i32
}

/// DEF: one point off per point of defence, but a tenth of the hit always lands.
pub fn after_defense(dmg: i32, def: i32) -> i32 {
    (dmg - def).max((dmg + 9) / 10).max(1)
}

/// VIT: health per second, in thousandths. 2 + 0.2407 x VIT.
pub fn hp_regen_milli(vit: u16) -> u32 {
    2000 + 2407 * vit as u32 / 10
}

/// WIS: mana per second, in thousandths. 0.5 + 0.12 x WIS.
pub fn mp_regen_milli(wis: u16) -> u32 {
    500 + 120 * wis as u32
}

/// WIS past 50 strengthens abilities by 1% a point.
pub fn wis_pct(wis: u16) -> i32 {
    100 + (wis as i32 - 50).max(0)
}

/// How each weapon family fires in the hands of a class that was not built around it
/// (`item::WEAPON_ALSO`), by family number. A class's own family fires the class's way
/// (`ClassDef::weapon`), so nothing that existed before 2026-12-14 plays differently.
/// The four new families: Axe (two broad cleaves that pass through), Hammer (slow, ignores
/// Defence and passes through), Scythe (flies out and back, passing through), Shotgun (five pellets, short).
/// All numbers here are Claude's first picks.
pub const FAMILY_WEAPONS: [Weapon; 16] = [
    Weapon { name: "Blade", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (38, 56), rate_pct: 100 },
    Weapon { name: "Sword", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (38, 56), rate_pct: 100 },
    Weapon { name: "Rifle", shot: RIFLE_ROUND, shots: 1, spread: 0, dmg: (13, 18), rate_pct: 160 },
    Weapon { name: "Bow", shot: ARROW, shots: 3, spread: deg(7), dmg: (8, 13), rate_pct: 100 },
    Weapon { name: "Pistol", shot: PISTOL_ROUND, shots: 2, spread: deg(4), dmg: (9, 14), rate_pct: 140 },
    Weapon { name: "Greatsword", shot: GREAT_CLEAVE, shots: 3, spread: deg(16), dmg: (19, 28), rate_pct: 75 },
    Weapon { name: "Crossbow", shot: CROSSBOW_BOLT, shots: 1, spread: 0, dmg: (30, 44), rate_pct: 60 },
    Weapon { name: "Baton", shot: SWORD_SLASH, shots: 1, spread: 0, dmg: (30, 44), rate_pct: 110 },
    Weapon { name: "Staff", shot: STAFF_WAVE, shots: 2, spread: 0, dmg: (13, 22), rate_pct: 100 },
    Weapon { name: "Katana", shot: KATANA_SLASH, shots: 1, spread: 0, dmg: (32, 48), rate_pct: 100 },
    Weapon { name: "Dagger", shot: DAGGER_STAB, shots: 1, spread: 0, dmg: (27, 41), rate_pct: 110 },
    Weapon { name: "Wand", shot: WAND_BOLT, shots: 1, spread: 0, dmg: (24, 36), rate_pct: 100 },
    Weapon { name: "Axe", shot: AXE_CLEAVE, shots: 2, spread: deg(24), dmg: (20, 30), rate_pct: 90 },
    Weapon { name: "Hammer", shot: HAMMER_SMASH, shots: 1, spread: 0, dmg: (58, 80), rate_pct: 60 },
    Weapon { name: "Scythe", shot: SCYTHE_SWEEP, shots: 1, spread: 0, dmg: (38, 56), rate_pct: 65 },
    Weapon { name: "Shotgun", shot: SHOTGUN_PELLET, shots: 5, spread: deg(9), dmg: (11, 15), rate_pct: 80 },
];

/// The weapon family a class holds when it wears `worn`, if it is not the class's own.
pub fn other_family(class_id: u8, worn: crate::item::Gear) -> Option<u8> {
    let it = crate::item::item(worn).filter(|it| it.slot == crate::item::WEAPON)?;
    (it.kind != crate::item::WEAPON_FAMILY[class_id as usize % CLASS_COUNT] && crate::item::wields(class_id, it.kind)).then_some(it.kind)
}

/// How a class fires with the weapon it wears: its own way with its own family (or with
/// nothing, or something it may not wield), else the family's way (`FAMILY_WEAPONS`).
pub fn wielded(class_id: u8, worn: crate::item::Gear) -> &'static Weapon {
    match other_family(class_id, worn) {
        Some(f) => &FAMILY_WEAPONS[f as usize % FAMILY_WEAPONS.len()],
        None => &class(class_id).weapon,
    }
}

/// Damage of one volley of weapon `w`: its roll, raised 35% per weapon tier, times Attack.
pub fn weapon_roll(w: &Weapon, tier: u8, att: u16, r: u64) -> i32 {
    let (lo, hi) = w.dmg;
    let base = lo + below(r, (hi - lo + 1) as u32) as i32;
    (base * (100 + 35 * tier as i32) / 100 * attack_pct(att) / 100).max(1)
}

/// The middle of weapon `w`'s damage roll, for estimates.
pub fn weapon_avg(w: &Weapon, tier: u8, att: u16) -> i32 {
    ((w.dmg.0 + w.dmg.1) / 2 * (100 + 35 * tier as i32) / 100 * attack_pct(att) / 100).max(1)
}

/// Damage of one volley of a class's own weapon.
pub fn weapon_damage(class_id: u8, tier: u8, att: u16, r: u64) -> i32 {
    weapon_roll(&class(class_id).weapon, tier, att, r)
}

/// The middle of the class's own weapon's damage roll, for estimates.
pub fn weapon_damage_avg(class_id: u8, tier: u8, att: u16) -> i32 {
    weapon_avg(&class(class_id).weapon, tier, att)
}

/// What each tier of an ability item adds to its damage and to its healing, in percent.
pub const ABILITY_DMG_PER_TIER: i32 = 20;
pub const ABILITY_HEAL_PER_TIER: i32 = 15;

/// What an ability item's tier adds, by what the ability does (GPL-06: heals grow 15% a tier,
/// damage 20%): ("damage", 20), ("healing", 15), both, or ("power", 20) for one that does
/// neither.
pub fn ability_tier_pcts(a: &Ability) -> Vec<(&'static str, i32)> {
    let mut v = Vec::new();
    if a.dmg > 0 {
        v.push(("damage", ABILITY_DMG_PER_TIER));
    }
    if a.heal > 0 {
        v.push(("healing", ABILITY_HEAL_PER_TIER));
    }
    if v.is_empty() {
        v.push(("power", ABILITY_DMG_PER_TIER));
    }
    v
}

/// An ability's damage: its base and level growth, Wisdom past 50, and 20% a tier of the item.
pub fn ability_damage(a: &Ability, level: u16, wis: u16, tier: u8) -> i32 {
    (a.dmg + a.dmg_per_level * level as i32) * wis_pct(wis) / 100 * (100 + ABILITY_DMG_PER_TIER * tier as i32) / 100
}

/// An ability's heal: its base plus Wisdom, Wisdom past 50, and 15% a tier of the item.
/// (2026-12-13 balance pass: was base + 3 x WIS and 20% a tier, which let one healer outheal
/// a final boss standing still.) What a character can take in is capped as well
/// (`heal_cap_pct`).
pub fn ability_heal(a: &Ability, wis: u16, tier: u8) -> i32 {
    if a.heal <= 0 {
        return 0;
    }
    (a.heal + wis as i32) * wis_pct(wis) / 100 * (100 + ABILITY_HEAL_PER_TIER * tier as i32) / 100
}

/// Healing a character can take in a second from everything that heals over time (regeneration,
/// life steal, abilities, pets, the Healing status), in percent of its maximum health, before
/// the rest counts for a quarter (`OVERHEAL_PCT`). Potions, Second Wind and town do not count.
/// The healer takes in the most.
pub const HEAL_CAP_PCT: [i32; CLASS_COUNT] = [8, 6, 5, 5, 5, 7, 5, 6, 5, 5, 6, 5, 8, 6, 5, 7, 5, 5, 5, 6, 5, 6];
/// What healing past the cap still does, in percent.
pub const OVERHEAL_PCT: i32 = 25;

pub fn heal_cap_pct(class_id: u8) -> i32 {
    HEAL_CAP_PCT[class_id as usize % CLASS_COUNT]
}

/// A soft cap: up to `cap` counts in full, past it half, and never more than half again.
pub fn soft_cap(v: i32, cap: i32) -> i32 {
    if v <= cap || cap <= 0 {
        return v;
    }
    (cap + (v - cap) / 2).min(cap * 3 / 2)
}

/// The angle between neighbouring bullets: a spread of 0 with several bullets is a full ring.
pub fn ring_spread(count: u8, spread: Angle) -> Angle {
    if spread == 0 && count > 1 { (65536 / count as u32) as Angle } else { spread }
}

/// Where an ability's volley starts: at the caster, or up to `reach` toward the cursor.
/// `reach_q` is the cursor's distance in quarter tiles, as the input message carries it.
pub fn ability_origin(a: &Ability, pos: V2, aim: Angle, reach_q: u8) -> V2 {
    if a.reach == 0 {
        return pos;
    }
    pos.step(aim, (reach_q as i64 * (ONE / 4) as i64).min(a.reach as i64))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// GPL-09: an ability that puts a harmful status on its caster while held says so, and no
    /// ability text names a status it never gives.
    #[test]
    fn ability_text_names_what_it_does() {
        use crate::status::NAMES;
        for c in 0..CLASS_COUNT {
            for a in std::iter::once(&CLASSES[c].ability).chain(ABILITY_STYLES[c][..STYLES].iter()) {
                // A harmful one: the player must be told (Star Throw's Speedy reads "run fast").
                if a.on_hold != NO_STATUS && !crate::status::positive(a.on_hold) {
                    assert!(a.what.contains(NAMES[a.on_hold as usize]), "{}: {}", a.name, a.what);
                }
                let gives = [a.on_hit.0, a.on_self.0, a.on_allies.0, a.on_hold];
                if a.what.contains("Weakens") {
                    assert!(gives.contains(&crate::status::WEAK), "{}: {}", a.name, a.what);
                }
            }
        }
        assert!(!CLASSES[DEATH_KNIGHT as usize].blurb.contains("allies"));
        assert!(!CLASSES[WARRIOR as usize].blurb.contains("inspires"));
    }

    #[test]
    fn stat_formulas_match_the_reference() {
        // 75 SPD is 9.6 tiles a second; 0 is 4.
        assert_eq!(move_speed(0), ONE * 4 / 30);
        assert_eq!(move_speed(75), ONE * 96 / 300);
        // 0 DEX is 1.5 attacks a second: 20 ticks. 75 DEX is 8: 3.75 ticks.
        assert_eq!(fire_period_q8(0, 100), 20 * 256);
        assert_eq!(fire_period_q8(75, 100), 960);
        assert_eq!(attack_pct(0), 50);
        assert_eq!(attack_pct(50), 150);
        assert_eq!(after_defense(100, 30), 70);
        assert_eq!(after_defense(100, 500), 10);
        assert_eq!(hp_regen_milli(0), 2000);
        assert_eq!(mp_regen_milli(50), 6500);
    }

    #[test]
    fn stats_are_a_pure_function_and_grow() {
        for c in 0..CLASS_COUNT as u8 {
            assert_eq!(stats_at(c, 7, 1), class(c).base);
            let (a, b) = (stats_at(c, 7, 20), stats_at(c, 7, 20));
            assert_eq!(a, b);
            assert!(a[HP] > class(c).base[HP] + 19 * class(c).gain[HP].0 as u16 - 1);
            assert!(a.iter().all(|&v| v < 1000));
        }
        assert_ne!(stats_at(SOLDIER, 1, 20), stats_at(SOLDIER, 2, 20));
    }

    /// Hold and release: nothing while held, power by how long on release, and an ordinary
    /// ability is untouched by any of it.
    #[test]
    fn a_held_ability_casts_on_release_with_power_by_time() {
        let plain = NO_ABILITY;
        let mut held = 0;
        assert_eq!(charge_step(&plain, true, true, &mut held), Some(100));
        assert_eq!(charge_step(&plain, true, false, &mut held), None);
        let bow = Ability { charge: (60, 250), ..NO_ABILITY };
        let run = |ticks: u32| {
            let mut held = 0;
            for _ in 0..ticks {
                assert_eq!(charge_step(&bow, true, true, &mut held), None, "nothing while held");
            }
            (charge_step(&bow, false, true, &mut held), held)
        };
        assert_eq!(run(0), (None, 0), "never pressed");
        assert_eq!(run(1).0, Some(102));
        assert_eq!(run(30).0, Some(175));
        assert_eq!(run(60).0, Some(250));
        assert_eq!(run(600), (Some(250), 0), "full is full, and letting go spends it");
        // Silenced (or out of mana) while holding: the charge is lost, nothing is cast.
        let mut held = 0;
        for _ in 0..30 {
            charge_step(&bow, true, true, &mut held);
        }
        assert_eq!((charge_step(&bow, true, false, &mut held), held), (None, 0));
    }
}
