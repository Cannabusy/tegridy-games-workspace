//! Equipment. Four worn slots (weapon, ability, armour, ring), a twelve-slot pack, and two
//! quick slots for potions.
//!
//! An item's *base* is one byte. Its slot, kind, tier and name are all computed from that
//! byte, so there is no item table to keep in step between server and client, and saved ids
//! never change. What sits in a slot is a `Gear` (a u32): the base in the low byte, and above
//! it the item's rarity and enchantments, the way Realm of the Mad God's rarity update works:
//!
//! - **Rarity** (Common, Uncommon, Rare, Legendary) is how many enchantment slots it has, 0-3.
//!   It is rolled when the item drops; bosses roll better.
//! - **Enchantments** are modifiers, each with a grade I-IV: more damage, faster fire, longer
//!   range, critical hits, life steal, stuns, extra stats, cheaper abilities, and on Legendary
//!   items a rare *unique* one (a second projectile, piercing shots, a second wind). An item
//!   has at most one of each kind. The highest grade an item can hold rises with its tier.
//! - **The Smith** in town upgrades a worn weapon a tier, which keeps its enchantments and
//!   grows one of them a grade (sometimes adding a slot), and rerolls enchantments for gold.
//!
//! Gear layout: bits 0-7 base id, bits 8-9 rarity, then three enchantments of 7 bits each
//! (5 bits kind, 0 = empty; 2 bits grade - 1). An old save's plain byte is a Common item.

use crate::class::*;
use crate::rng::{below, mix};

/// What is in a slot: a base item id and its rarity and enchantments. 0 is empty.
///
/// Bits: 0-7 base id; 8-9 rarity (low bits); 10-30 enchantments 1-3, seven bits each (low
/// five bits of the kind, then grade - 1). Those are the old 32-bit layout, so old saves
/// read unchanged. Bit 31 is never set (the Market's `STACKABLE`). 32: rarity's third bit
/// (Divine); 33-44: the high three bits of each of the four kinds; 45-51: enchantment 4.
pub type Gear = u64;

pub const EQUIP_SLOTS: usize = 4;
pub const PACK_SLOTS: usize = 12;
pub const BAG_SLOTS: usize = 8;
pub const WEAPON: u8 = 0;
pub const ABILITY: u8 = 1;
pub const ARMOR: u8 = 2;
pub const RING: u8 = 3;
/// Not worn: a dungeon key, used up to open a portal.
pub const KEY: u8 = 4;
/// Not worn: a potion, drunk from a quick slot.
pub const POTION: u8 = 5;
/// Not worn: a token, used up from the pack for what it grants (a bank expansion).
pub const TOKEN: u8 = 6;
pub const SLOT_NAMES: [&str; 4] = ["Weapon", "Ability", "Armour", "Ring"];

/// Slot addresses in a move request: worn slots, then the pack, then the bag underfoot,
/// then the four quick slots (health, mana, Tincture of Fury, Tincture of Warding).
pub const AT_EQUIP: u8 = 0;
pub const AT_PACK: u8 = 4;
pub const AT_BAG: u8 = 16;
pub const AT_QUICK: u8 = 24;
pub const QUICK_SLOTS: usize = 4;
/// The most potions a quick slot takes from loot (bought ones may stack higher).
pub const QUICK_MAX: u32 = 6;

pub const MAX_TIER: u8 = 6;
const WEAPON_BASE: u8 = 1;
const ABILITY_BASE: u8 = 33;
const ARMOR_BASE: u8 = 65;
const RING_BASE: u8 = 89;
const KEY_BASE: u8 = 121;
const KEY_END: u8 = KEY_BASE + crate::dungeon::MAX_DUNGEONS as u8;
/// Consumables. A potion on the ground or in the pack is an item; in a quick slot it is a count.
pub const HEALTH_POTION: u8 = 140;
pub const MANA_POTION: u8 = 141;
const POTION_END: u8 = 142;
/// Weapons and abilities of classes 4-7: sixteen ids each (eight weapon tiers, then eight
/// ability tiers).
const CLASS2_BASE: u8 = 142;
const CLASS2_END: u8 = CLASS2_BASE + 4 * 16;
/// Used from the pack: eight more bank slots. Only the hardest bosses drop it, very rarely.
pub const BANK_EXPANSION: u8 = CLASS2_END;
/// One in this many kills of a boss of `BANK_EXPANSION_TIER` or above drops one (0.0001%).
pub const BANK_EXPANSION_ODDS: u32 = 1_000_000;
pub const BANK_EXPANSION_TIER: u8 = 9;
/// Tinctures, the third and fourth quick slots (potion kinds 2 and 3): for a few seconds,
/// more damage dealt (Fury) or less taken (Warding). Like RotMG's tinctures and effusions.
pub const FURY_TINCTURE: u8 = BANK_EXPANSION + 1;
pub const WARD_TINCTURE: u8 = BANK_EXPANSION + 2;
const TINCTURE_END: u8 = WARD_TINCTURE + 1;
/// Used from the pack: 1 to 100 gold. Any monster anywhere may drop one, one kill in
/// `GOLD_POUCH_ODDS`: the only gold that comes from fighting.
pub const GOLD_POUCH: u8 = TINCTURE_END;
pub const GOLD_POUCH_ODDS: u32 = 500_000;

/// The item id of quick slot `q`'s consumable.
pub const fn quick_item(q: usize) -> Gear {
    (if q < 2 { HEALTH_POTION + q as u8 } else { FURY_TINCTURE + ((q as u8 - 2) & 1) }) as Gear
}

/// The key to a dungeon.
pub const fn key(dungeon: u8) -> Gear {
    (KEY_BASE + dungeon) as Gear
}

/// A weapon's or ability's kind is its class. Slot 0's were the Priest's Wand and Tome.
const WEAPON_KINDS: [&str; 8] = ["Blade", "Sword", "Rifle", "Bow", "Revolver", "Greatsword", "Crossbow", "Baton"];
const ABILITY_KINDS: [&str; 8] = ["Relic", "Shield", "Grenade", "Quiver", "Speedloader", "Skull", "Bolt Case", "Riot Shield"];
const ARMOR_KINDS: [&str; 3] = ["Robe", "Plate", "Leather"];
/// Every weapon, ability and armour has a name of its own, by family and tier: the real thing
/// where history has one (a gladius, a Brown Bess, a brigandine), and a name from the lore
/// where it does not. Names only: icons go by `kind_name` and tier, saves by id.
const WEAPON_NAMES: [[&str; 8]; 8] = [
    // Paladin: short holy blades.
    ["Seax", "Gladius", "Spatha", "Falchion", "Messer", "Estoc", "Templar Blade", "Dawnblade"],
    ["Arming Sword", "Broadsword", "Longsword", "Bastard Sword", "Schiavona", "Crusader Sword", "Knightly Longsword", "Oathkeeper"],
    ["Matchlock Musket", "Flintlock Musket", "Rifled Musket", "Lever-Action Rifle", "Bolt-Action Rifle", "Battle Rifle", "Assault Rifle", "Rift Carbine"],
    ["Shortbow", "Hunting Bow", "Flatbow", "Recurve Bow", "Composite Bow", "Longbow", "Warbow", "Horizon Bow"],
    ["Pepperbox Pistol", "Cap-and-Ball Revolver", "Navy Revolver", "Peacemaker", "Schofield Revolver", "Double-Action Revolver", "Magnum Revolver", "Last Word"],
    ["Greatsword", "Claymore", "Montante", "Flamberge", "Zweihander", "Executioner's Sword", "Doomblade", "Gravecleaver"],
    ["Hand Crossbow", "Stirrup Crossbow", "Goat's-Foot Crossbow", "Repeating Crossbow", "Cranequin Crossbow", "Windlass Crossbow", "Siege Arbalest", "Starbolt Arbalest"],
    ["Truncheon", "Billy Club", "Nightstick", "Side-Handle Baton", "Telescopic Baton", "Stun Baton", "Shock Baton", "Peacebreaker"],
];
const ABILITY_NAMES: [[&str; 8]; 8] = [
    ["Rosary", "Pilgrim's Ampulla", "Phial of Holy Water", "Reliquary", "Saint's Bone", "Gilded Icon", "Monstrance", "Shard of the First Light"],
    ["Buckler", "Targe", "Round Shield", "Heater Shield", "Kite Shield", "Pavise", "Tower Shield", "Aegis"],
    ["Clay Grenade", "Black-Powder Bomb", "Stick Grenade", "Mills Bomb", "Pineapple Grenade", "Frag Grenade", "Thermite Grenade", "Rift Charge"],
    ["Hip Quiver", "Back Quiver", "Quiver of Bodkins", "Quiver of Broadheads", "Scythian Gorytos", "Mongol Quiver", "Quiver of Fire Arrows", "Quiver of Starlight"],
    ["Paper Cartridges", "Cartridge Box", "Bandolier", "Speed Strip", "Moon Clip", "Speedloader", "Gunfighter's Rig", "Dead Man's Hand"],
    ["Bleached Skull", "Memento Mori", "Ossuary Skull", "Kapala", "Crystal Skull", "Plague Skull", "Lich Skull", "Skull of the Fallen King"],
    ["Bolt Pouch", "Quarrel Case", "Case of Bodkin Quarrels", "Case of Broadhead Quarrels", "Case of Fire Quarrels", "Case of Barbed Quarrels", "Case of Siege Bolts", "Case of Starbolts"],
    ["Wicker Shield", "Plywood Shield", "Steel Riot Shield", "Polycarbonate Shield", "Ballistic Shield", "Shock Shield", "Bulwark Shield", "Last Line"],
];
const ARMOR_NAMES: [[&str; 8]; 3] = [
    ["Cassock", "Monk's Habit", "Vestments", "Chasuble", "Cope", "Magister's Robe", "Archon's Robe", "Robe of the Veil"],
    ["Mail Hauberk", "Brigandine", "Coat of Plates", "Lamellar", "Plate Harness", "Gothic Plate", "Milanese Plate", "Maximilian Plate"],
    ["Leather Jerkin", "Buff Coat", "Cuir Bouilli", "Studded Leather", "Duster", "Flak Jacket", "Kevlar Vest", "Plate Carrier"],
];
const RING_WORDS: [&str; 4] = ["Bronze", "Silver", "Gold", "Signet"];
pub const POTION_NAMES: [&str; 4] = ["Healing Draught", "Mana Draught", "Tincture of Fury", "Tincture of Warding"];

// ---- Rarity and enchantments -------------------------------------------------------------

/// Rarity is how many enchantment slots an item has: Uncommon 1, Rare 2, Legendary 3,
/// Divine 4 (as in RotMG's remaster).
pub const RARITY_NAMES: [&str; 5] = ["Common", "Uncommon", "Rare", "Legendary", "Divine"];
/// For names, borders and glows: grey-white, green, blue, orange, radiant white-gold.
pub const RARITY_COLORS: [u32; 5] = [0xC9D3DC, 0x5FD46A, 0x4FA3FF, 0xFFA43A, 0xFFF2B0];
/// Unique enchantments are shown in this purple.
pub const UNIQUE_COLOR: u32 = 0xC07CFF;
pub const MAX_RARITY: u8 = 4;
pub const MAX_ENCHANTS: usize = 4;
/// Where each enchantment's low seven bits sit in a `Gear`.
const ENCH_AT: [u32; MAX_ENCHANTS] = [10, 17, 24, 45];

/// What an enchantment does. Values are per grade, I to IV.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    /// Weapon damage, percent.
    Damage,
    /// Attacks a second, percent.
    FireRate,
    /// Shots fly longer, percent of their life.
    Range,
    /// Chance in percent that a hit does double damage.
    Crit,
    /// Heal this percent of the damage each hit does.
    LifeSteal,
    /// Mana back per hit.
    ManaLeech,
    /// Chance in percent that a hit stuns for a second.
    Stun,
    /// Extra damage, percent, to enemies under 30% health.
    Execute,
    /// Extra damage, percent, to bosses.
    Slayer,
    /// One more projectile (unique).
    Twin,
    /// Shots pass through enemies (unique).
    Pierce,
    /// A flat bonus to a stat.
    Stat(usize),
    /// Ability damage and healing, percent.
    Potency,
    /// Ability mana cost, percent less.
    Thrift,
    /// Ability cooldown, percent less.
    Haste,
    /// Hit below 30% health: heal this percent of maximum health, then rest 20 s (unique).
    SecondWind,
}

pub struct Enchant {
    pub name: &'static str,
    pub effect: Effect,
    pub values: [i16; 4],
    /// Which worn slots can roll it: bit 1 << WEAPON etc.
    pub slots: u8,
    /// Rarer and stronger: only on Legendary items, one at most.
    pub unique: bool,
}

const W: u8 = 1 << WEAPON;
const AB: u8 = 1 << ABILITY;
const AR: u8 = 1 << ARMOR;
const R: u8 = 1 << RING;

/// Every enchantment, by kind number. Kind 0 is "none". Never renumber: saves hold these.
pub const ENCHANTS: [Enchant; 24] = [
    Enchant { name: "", effect: Effect::Damage, values: [0; 4], slots: 0, unique: false },
    Enchant { name: "Sharp", effect: Effect::Damage, values: [5, 10, 15, 20], slots: W, unique: false },
    Enchant { name: "Swift", effect: Effect::FireRate, values: [5, 10, 15, 20], slots: W, unique: false },
    Enchant { name: "Farshot", effect: Effect::Range, values: [10, 20, 30, 40], slots: W, unique: false },
    Enchant { name: "Keen", effect: Effect::Crit, values: [5, 10, 15, 20], slots: W | R, unique: false },
    Enchant { name: "Vampiric", effect: Effect::LifeSteal, values: [2, 4, 6, 8], slots: W | R, unique: false },
    Enchant { name: "Siphoning", effect: Effect::ManaLeech, values: [1, 2, 3, 4], slots: W | AB, unique: false },
    Enchant { name: "Concussive", effect: Effect::Stun, values: [4, 7, 10, 13], slots: W, unique: false },
    Enchant { name: "Executioner's", effect: Effect::Execute, values: [20, 35, 50, 65], slots: W, unique: false },
    Enchant { name: "Slayer's", effect: Effect::Slayer, values: [10, 20, 30, 40], slots: W | R, unique: false },
    Enchant { name: "Twin", effect: Effect::Twin, values: [1, 1, 1, 1], slots: W, unique: true },
    Enchant { name: "Piercing", effect: Effect::Pierce, values: [1, 1, 1, 1], slots: W, unique: true },
    Enchant { name: "Mighty", effect: Effect::Stat(ATT), values: [1, 2, 3, 4], slots: W | R, unique: false },
    Enchant { name: "Nimble", effect: Effect::Stat(DEX), values: [1, 2, 3, 4], slots: W | R, unique: false },
    Enchant { name: "Wise", effect: Effect::Stat(WIS), values: [1, 2, 3, 4], slots: W | AB | R, unique: false },
    Enchant { name: "Guarded", effect: Effect::Stat(DEF), values: [2, 4, 6, 8], slots: AB | AR | R, unique: false },
    Enchant { name: "Hale", effect: Effect::Stat(HP), values: [10, 20, 30, 40], slots: AR | R, unique: false },
    Enchant { name: "Arcane", effect: Effect::Stat(MP), values: [10, 20, 30, 40], slots: AB | R, unique: false },
    Enchant { name: "Fleet", effect: Effect::Stat(SPD), values: [1, 2, 3, 4], slots: AR | R, unique: false },
    Enchant { name: "Vital", effect: Effect::Stat(VIT), values: [1, 2, 3, 4], slots: AR | R, unique: false },
    Enchant { name: "Potent", effect: Effect::Potency, values: [8, 16, 24, 32], slots: AB, unique: false },
    Enchant { name: "Thrifty", effect: Effect::Thrift, values: [5, 10, 15, 20], slots: AB, unique: false },
    Enchant { name: "Hasted", effect: Effect::Haste, values: [5, 10, 15, 20], slots: AB, unique: false },
    Enchant { name: "Undying", effect: Effect::SecondWind, values: [15, 20, 25, 30], slots: AR, unique: true },
];

/// The ticks Second Wind rests after it fires.
pub const SECOND_WIND_REST: u16 = 20 * crate::class::TICK_HZ as u16;

const GRADE_WORDS: [&str; 4] = ["I", "II", "III", "IV"];

/// One enchantment on an item: its kind (an index into `ENCHANTS`) and grade, 1 to 4.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Ench {
    pub kind: u8,
    pub grade: u8,
}

impl Ench {
    pub fn def(&self) -> &'static Enchant {
        &ENCHANTS[self.kind as usize % ENCHANTS.len()]
    }

    pub fn value(&self) -> i32 {
        self.def().values[(self.grade.clamp(1, 4) - 1) as usize] as i32
    }

    /// "Sharp II: +10% damage", for a tooltip.
    pub fn describe(&self) -> String {
        let v = self.value();
        let what = match self.def().effect {
            Effect::Damage => format!("+{v}% damage"),
            Effect::FireRate => format!("+{v}% rate of fire"),
            Effect::Range => format!("+{v}% range"),
            Effect::Crit => format!("{v}% chance of a double-damage hit"),
            Effect::LifeSteal => format!("Heals {v}% of damage dealt"),
            Effect::ManaLeech => format!("+{v} MP per hit"),
            Effect::Stun => format!("{v}% chance to stun for 1 s"),
            Effect::Execute => format!("+{v}% damage to enemies under 30% health"),
            Effect::Slayer => format!("+{v}% damage to bosses"),
            Effect::Twin => "Fires one more projectile".to_string(),
            Effect::Pierce => "Shots pass through enemies".to_string(),
            Effect::Stat(s) => format!("+{v} {}", STAT_NAMES[s]),
            Effect::Potency => format!("+{v}% ability power"),
            Effect::Thrift => format!("-{v}% ability mana cost"),
            Effect::Haste => format!("-{v}% ability cooldown"),
            Effect::SecondWind => format!("Under 30% health: heal {v}% (rests 20 s)"),
        };
        if self.def().unique {
            format!("{} (unique): {what}", self.def().name)
        } else {
            format!("{} {}: {what}", self.def().name, GRADE_WORDS[(self.grade.clamp(1, 4) - 1) as usize])
        }
    }
}

/// An item's rarity and enchantments.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mods {
    pub rarity: u8,
    pub ench: [Ench; MAX_ENCHANTS],
}

impl Mods {
    pub fn unpack(g: Gear) -> Mods {
        let mut m = Mods { rarity: ((g >> 8 & 3) | (g >> 32 & 1) << 2) as u8, ench: [Ench::default(); MAX_ENCHANTS] };
        for (i, e) in m.ench.iter_mut().enumerate() {
            let bits = g >> ENCH_AT[i] & 127;
            let kind = ((bits & 31) | (g >> (33 + 3 * i) & 7) << 5) as u8;
            if kind != 0 && (kind as usize) < ENCHANTS.len() {
                *e = Ench { kind, grade: (bits >> 5) as u8 + 1 };
            }
        }
        m.rarity = m.rarity.min(MAX_RARITY);
        m
    }

    /// The high bits of a `Gear`.
    pub fn pack(&self) -> Gear {
        let r = self.rarity.min(MAX_RARITY) as Gear;
        let mut g = (r & 3) << 8 | (r >> 2 & 1) << 32;
        for (i, e) in self.ench.iter().enumerate().filter(|(_, e)| e.kind != 0) {
            let k = e.kind as Gear;
            g |= ((k & 31) | ((e.grade.clamp(1, 4) - 1) as Gear) << 5) << ENCH_AT[i];
            g |= (k >> 5 & 7) << (33 + 3 * i);
        }
        g
    }

    pub fn iter(&self) -> impl Iterator<Item = &Ench> {
        self.ench.iter().filter(|e| e.kind != 0)
    }

    /// The summed value of every enchantment with this effect.
    pub fn sum(&self, effect: Effect) -> i32 {
        self.iter().filter(|e| e.def().effect == effect).map(|e| e.value()).sum()
    }

    pub fn has(&self, effect: Effect) -> bool {
        self.iter().any(|e| e.def().effect == effect)
    }
}

/// The base id of what is in a slot.
#[inline]
pub const fn base(g: Gear) -> u8 {
    g as u8
}

/// The same rarity and enchantments on another base: what the Smith does to a weapon.
pub const fn with_base(g: Gear, base: Gear) -> Gear {
    (g & !0xFF) | (base & 0xFF)
}

/// The best grade an item of this tier can hold: I at tier 0, IV from tier 5.
pub const fn max_grade(tier: u8) -> u8 {
    let g = 1 + (tier + 1) / 2;
    if g > 4 { 4 } else { g }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item {
    /// The base id.
    pub id: u8,
    pub slot: u8,
    pub kind: u8,
    pub tier: u8,
    pub mods: Mods,
}

// ---- Equipment families -------------------------------------------------------------------
//
// As in RotMG, a class wears a family of weapon, ability and armour, and some families are
// shared: every class in plate can wear any plate. Item kinds are families, not classes, so
// a new class (or a changed one) shares gear by naming an existing family here; one that
// needs its own gets new ids. Weapons and abilities are one family per class for now (each
// fires its own way), armour is shared already. Drops pick a class and then its families,
// so shared gear is wanted by everyone who can wear it.

/// Which weapon family each class wields (an index into `WEAPON_KINDS`).
pub const WEAPON_FAMILY: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
/// Which ability family each class uses (an index into `ABILITY_KINDS`).
pub const ABILITY_FAMILY: [u8; 8] = [0, 1, 2, 3, 4, 5, 6, 7];
/// Which armour each class wears (an index into `ARMOR_KINDS`): Paladins, Knights, Death
/// Knights and Riot Officers wear plate; the rest leather. (Robes were the Priest's; old ones
/// still exist and wait for a caster class.)
pub const ARMOR_FAMILY: [u8; 8] = [1, 1, 2, 2, 2, 1, 2, 1];

pub const fn weapon(class: u8, tier: u8) -> Gear {
    let k = WEAPON_FAMILY[(class & 7) as usize];
    if k < 4 { (WEAPON_BASE + k * 8 + tier) as Gear } else { (CLASS2_BASE + (k - 4) * 16 + tier) as Gear }
}

pub const fn ability(class: u8, tier: u8) -> Gear {
    let k = ABILITY_FAMILY[(class & 7) as usize];
    if k < 4 { (ABILITY_BASE + k * 8 + tier) as Gear } else { (CLASS2_BASE + (k - 4) * 16 + 8 + tier) as Gear }
}

pub const fn armor_kind(class: u8) -> u8 {
    ARMOR_FAMILY[(class & 7) as usize]
}

pub const fn armor(class: u8, tier: u8) -> Gear {
    (ARMOR_BASE + armor_kind(class) * 8 + tier) as Gear
}

pub const fn ring(stat: u8, tier: u8) -> Gear {
    (RING_BASE + (stat & 7) * 4 + (tier & 3)) as Gear
}

/// What is in a slot, if it is anything. Takes a plain base id or a whole `Gear`.
pub fn item(g: impl Into<Gear>) -> Option<Item> {
    let g: Gear = g.into();
    let id = base(g);
    let (slot, base, per) = match id {
        WEAPON_BASE..ABILITY_BASE => (WEAPON, WEAPON_BASE, 8),
        ABILITY_BASE..ARMOR_BASE => (ABILITY, ABILITY_BASE, 8),
        ARMOR_BASE..RING_BASE => (ARMOR, ARMOR_BASE, 8),
        RING_BASE..KEY_BASE => (RING, RING_BASE, 4),
        KEY_BASE..KEY_END => return Some(Item { id, slot: KEY, kind: id - KEY_BASE, tier: 0, mods: Mods::default() }),
        HEALTH_POTION..POTION_END => return Some(Item { id, slot: POTION, kind: id - HEALTH_POTION, tier: 0, mods: Mods::default() }),
        BANK_EXPANSION => return Some(Item { id, slot: TOKEN, kind: 0, tier: 0, mods: Mods::default() }),
        GOLD_POUCH => return Some(Item { id, slot: TOKEN, kind: 1, tier: 0, mods: Mods::default() }),
        FURY_TINCTURE..TINCTURE_END => return Some(Item { id, slot: POTION, kind: 2 + id - FURY_TINCTURE, tier: 0, mods: Mods::default() }),
        CLASS2_BASE..CLASS2_END => {
            let off = id - CLASS2_BASE;
            let (slot, tier) = (if off % 16 < 8 { WEAPON } else { ABILITY }, off % 8);
            return (tier <= MAX_TIER).then_some(Item { id, slot, kind: 4 + off / 16, tier, mods: Mods::unpack(g) });
        }
        _ => return None,
    };
    let (kind, tier) = ((id - base) / per, (id - base) % per);
    (slot == RING || tier <= MAX_TIER).then_some(Item { id, slot, kind, tier, mods: Mods::unpack(g) })
}

impl Item {
    /// The whole slot value: base and mods.
    pub fn gear(&self) -> Gear {
        self.id as Gear | self.mods.pack()
    }

    pub fn name(&self) -> String {
        let plain = match self.slot {
            WEAPON => WEAPON_NAMES[self.kind as usize & 7][self.tier as usize & 7].to_string(),
            ABILITY => ABILITY_NAMES[self.kind as usize & 7][self.tier as usize & 7].to_string(),
            ARMOR => ARMOR_NAMES[(self.kind as usize).min(2)][self.tier as usize & 7].to_string(),
            RING => format!("{} Ring of {}", RING_WORDS[self.tier as usize & 3], STAT_NAMES[self.kind as usize]),
            POTION => POTION_NAMES[self.kind as usize & 3].to_string(),
            TOKEN if self.kind == 1 => "Gold Pouch".to_string(),
            TOKEN => "Bank Expansion".to_string(),
            // Which dungeon a key opens is content: whoever shows it adds that name.
            _ => "Key".to_string(),
        };
        // A unique enchantment names the item, as a legendary's title.
        match self.mods.iter().find(|e| e.def().unique) {
            Some(u) => format!("{} {plain}", u.def().name),
            None => plain,
        }
    }

    /// What kind of thing it is, without tier or enchantments: "Sword", "Riot Shield", "Plate".
    pub fn kind_name(&self) -> &'static str {
        match self.slot {
            WEAPON => WEAPON_KINDS[self.kind as usize & 7],
            ABILITY => ABILITY_KINDS[self.kind as usize & 7],
            ARMOR => ARMOR_KINDS[(self.kind as usize).min(2)],
            RING => "Ring",
            POTION => "Potion",
            TOKEN => "Token",
            _ => "Key",
        }
    }

    pub fn rarity_color(&self) -> u32 {
        RARITY_COLORS[(self.mods.rarity as usize).min(4)]
    }

    /// What it adds to each stat while worn, enchantments included.
    pub fn bonus(&self) -> [i16; STAT_COUNT] {
        let t = self.tier as i16;
        let mut b = [0i16; STAT_COUNT];
        match (self.slot, self.kind) {
            (ARMOR, 0) => {
                b[DEF] = 1 + t;
                b[WIS] = t;
                b[MP] = 5 * t;
            }
            (ARMOR, 1) => {
                b[DEF] = 3 + 2 * t;
                b[HP] = 10 * t;
            }
            (ARMOR, _) => {
                b[DEF] = 2 + 3 * t / 2;
                b[DEX] = t;
            }
            (RING, k) => b[k as usize] = if k as usize <= MP { 20 << t } else { 2 * (t + 1) },
            _ => {}
        }
        for e in self.mods.iter() {
            if let Effect::Stat(s) = e.def().effect {
                b[s] += e.value() as i16;
            }
        }
        b
    }

    /// What its base does, for a tooltip's first line.
    pub fn describe(&self) -> String {
        match self.slot {
            WEAPON => format!("Tier {}. Damage +{}%", self.tier, 35 * self.tier as u32),
            ABILITY => format!("Tier {}. Power +{}%", self.tier, 20 * self.tier as u32),
            KEY => "Double-click to open a portal".to_string(),
            TOKEN if self.kind == 1 => "Double-click to open: 1 to 100 gold".to_string(),
            TOKEN => "Double-click: eight more bank slots".to_string(),
            POTION if self.kind == 0 => format!("Restores {}% health. Goes in a quick slot (F)", crate::class::POTION_HEAL_PCT),
            POTION if self.kind == 1 => format!("Restores {}% mana. Goes in a quick slot (V)", crate::class::POTION_MANA_PCT),
            POTION if self.kind == 2 => format!("+{}% damage for {} s. Goes in a quick slot (G)", crate::class::FURY_PCT, crate::class::TINCTURE_SECS),
            POTION => format!("-{}% damage taken for {} s. Goes in a quick slot (B)", crate::class::WARD_PCT, crate::class::TINCTURE_SECS),
            _ => {
                // The base's own bonuses only: enchantments get their own lines.
                let plain = Item { mods: Mods::default(), ..*self };
                plain.bonus().iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, v)| format!("+{} {}", v, STAT_NAMES[i])).collect::<Vec<_>>().join("  ")
            }
        }
    }

    /// Its rarity and each enchantment, one line each, for a tooltip.
    pub fn enchant_lines(&self) -> Vec<String> {
        if self.slot > RING {
            return Vec::new();
        }
        let mut lines = vec![format!("{} ({} enchant slot{})", RARITY_NAMES[self.mods.rarity as usize & 3], self.mods.rarity, if self.mods.rarity == 1 { "" } else { "s" })];
        lines.extend(self.mods.iter().map(|e| e.describe()));
        lines
    }

    /// May this class wear it in this worn slot?
    pub fn fits(&self, class: u8, slot: u8) -> bool {
        self.slot == slot
            && self.slot <= RING
            && match self.slot {
                WEAPON => self.kind == WEAPON_FAMILY[class as usize & 7],
                ABILITY => self.kind == ABILITY_FAMILY[class as usize & 7],
                ARMOR => self.kind == armor_kind(class),
                _ => true,
            }
    }
}

impl Item {
    /// Every playable class that can wear it, in class order.
    pub fn wearers(&self) -> Vec<u8> {
        let mut v: Vec<u8> = crate::class::PLAYABLE.iter().copied().filter(|&c| self.fits(c, self.slot)).collect();
        v.sort_unstable();
        v
    }
}

/// What a new character wears.
pub fn starter(class: u8) -> [Gear; EQUIP_SLOTS] {
    [weapon(class, 0), ability(class, 0), armor(class, 0), 0]
}

/// Roll rarity and enchantments for an item of `slot` and `tier`. Cumulative odds, as in
/// RotMG: a Common item rolls on to Uncommon 40% of the time, then Rare 35%, then Legendary
/// 25% (bosses: 70%, 50%, 35%).
pub fn roll_mods(slot: u8, tier: u8, boss: bool, r: u64) -> Mods {
    roll_mods_from(slot, tier, if boss { [70, 50, 35] } else { [40, 35, 25] }, 0, r)
}

/// `roll_mods` with its own odds, starting from rarity `least`.
fn roll_mods_from(slot: u8, tier: u8, odds: [u32; 3], least: u8, r: u64) -> Mods {
    let mut m = Mods::default();
    if slot > RING {
        return m;
    }
    m.rarity = least.min(3);
    let mut rr = r;
    for &o in &odds[m.rarity as usize..] {
        rr = mix(rr);
        if below(rr, 100) >= o {
            break;
        }
        m.rarity += 1;
    }
    for i in 0..m.rarity as usize {
        rr = mix(rr ^ i as u64);
        if let Some(e) = new_enchant(slot, tier, &m, m.rarity == 3, rr) {
            m.ench[i] = e;
        }
    }
    m
}

/// A fresh enchantment this item may take: one it does not have yet, of its slot; a unique
/// only on a Legendary and only if it has none.
fn new_enchant(slot: u8, tier: u8, m: &Mods, legendary: bool, r: u64) -> Option<Ench> {
    let has_unique = m.iter().any(|e| e.def().unique);
    let pool: Vec<u8> = (1..ENCHANTS.len() as u8)
        .filter(|&k| {
            let d = &ENCHANTS[k as usize];
            d.slots & (1 << slot) != 0 && !m.iter().any(|e| e.kind == k) && (!d.unique || legendary && !has_unique)
        })
        .collect();
    if pool.is_empty() {
        return None;
    }
    // Uniques are rare even on a Legendary: one draw in four may pick from them.
    let uniques: Vec<u8> = pool.iter().copied().filter(|&k| ENCHANTS[k as usize].unique).collect();
    let plain: Vec<u8> = pool.iter().copied().filter(|&k| !ENCHANTS[k as usize].unique).collect();
    let from = if !uniques.is_empty() && (below(mix(r ^ 0x0E), 4) == 0 || plain.is_empty()) { &uniques } else { &plain };
    let kind = from[below(r, from.len() as u32) as usize];
    // Grades lean low: the lesser of two rolls up to the tier's cap.
    let cap = max_grade(tier) as u32;
    let grade = 1 + below(mix(r ^ 0x6A), cap).min(below(mix(r ^ 0x6B), cap)) as u8;
    Some(Ench { kind, grade })
}

/// The Smith's upgrade: the weapon goes up a tier, keeps its enchantments, and grows. One
/// enchantment below the new tier's cap gains a grade; one time in four (or always when
/// there is nothing to grow) the item gains a rarity and a new enchantment.
pub fn smith_upgrade(g: Gear, new_base: Gear, r: u64) -> Gear {
    let Some(it) = item(with_base(g, new_base)) else { return g };
    let mut m = it.mods;
    let cap = max_grade(it.tier);
    let growable: Vec<usize> = (0..MAX_ENCHANTS).filter(|&i| m.ench[i].kind != 0 && !m.ench[i].def().unique && m.ench[i].grade < cap).collect();
    if m.rarity < 3 && (growable.is_empty() || below(mix(r ^ 0x5A), 4) == 0) {
        m.rarity += 1;
        if let (Some(free), Some(e)) = (m.ench.iter().position(|e| e.kind == 0), new_enchant(it.slot, it.tier, &m, m.rarity == 3, mix(r))) {
            m.ench[free] = e;
        }
    } else if !growable.is_empty() {
        m.ench[growable[below(r, growable.len() as u32) as usize]].grade += 1;
    }
    it.id as Gear | m.pack()
}

/// The Smith's reroll: the same rarity, new enchantments.
pub fn reroll(g: Gear, r: u64) -> Gear {
    let Some(it) = item(g) else { return g };
    let mut m = Mods { rarity: it.mods.rarity, ..Mods::default() };
    for i in 0..m.rarity as usize {
        if let Some(e) = new_enchant(it.slot, it.tier, &m, m.rarity == 3, mix(r ^ (i as u64 + 1) * 0x9E37)) {
            m.ench[i] = e;
        }
    }
    it.id as Gear | m.pack()
}

/// The Smith's price in gold: to upgrade a weapon from `tier`, or to reroll one of `tier`.
pub fn forge_cost(tier: u8, reroll: bool) -> i64 {
    if reroll { 80 * (tier as i64 + 1) } else { 150 * (tier as i64 + 1) * (tier as i64 + 1) }
}

/// The gear tier a monster of danger `tier` (ring 1 to 10) usually drops: T0 in the first
/// two rings, T6 only in the tenth. Spread out so every couple of rings brings a new tier.
pub const fn gear_tier_for(tier: u8) -> u8 {
    let t = if tier == 0 { 0 } else { tier - 1 };
    let g = t * MAX_TIER / 9;
    if g > MAX_TIER { MAX_TIER } else { g }
}

/// In percent: how often a monster drops gear at all, by ring (1-10). Low enough that a new
/// tier is an event; rises in the dangerous rings. Bosses always drop.
pub const GEAR_DROP_PCT: [u32; 10] = [5, 5, 6, 6, 7, 7, 8, 9, 10, 11];
/// In percent: how often a monster drops a potion (into the loot bag), by ring.
pub const POTION_DROP_PCT: [u32; 10] = [9, 9, 8, 8, 8, 7, 7, 7, 6, 6];

/// What a kind of monster carries. Each enemy in `enemies.json` has one (its `"loot"`, or
/// one guessed from its id by `loot_theme_for`): beasts leave hides and charms, renegades
/// guns and grenades, the dead what the dead were buried with.
pub const LOOT_THEMES: [&str; 7] = ["any", "beast", "greenskin", "renegade", "undead", "demon", "arcane"];
pub const LOOT_ANY: u8 = 0;

/// How a loot theme leans: slot weights (weapon, armour, ability, ring) and the classes whose
/// gear it carries most (empty: any).
pub struct LootBias {
    pub slots: [u32; 4],
    pub classes: &'static [u8],
}

use crate::class::{ARBALEST, ARCHER, DEATH_KNIGHT, GUNSLINGER, KNIGHT, PALADIN, RIOT, SOLDIER};
pub const LOOT_BIAS: [LootBias; 7] = [
    LootBias { slots: [35, 30, 20, 15], classes: &[] },
    // Hides and teeth: leather, bows and charms.
    LootBias { slots: [25, 40, 15, 20], classes: &[ARCHER, ARBALEST] },
    // Goblins, orcs and trolls: crude blades and plate.
    LootBias { slots: [45, 30, 15, 10], classes: &[KNIGHT, DEATH_KNIGHT, PALADIN] },
    // Renegades, bandits and soldiers: guns, grenades, riot gear.
    LootBias { slots: [45, 25, 20, 10], classes: &[SOLDIER, GUNSLINGER, RIOT] },
    // The dead: grave goods and what the city's police and army left behind.
    LootBias { slots: [30, 30, 25, 15], classes: &[DEATH_KNIGHT, PALADIN, RIOT, SOLDIER] },
    // Demons: cursed relics, skulls and rings.
    LootBias { slots: [30, 20, 25, 25], classes: &[DEATH_KNIGHT, PALADIN] },
    // Rift-born things: rings and abilities.
    LootBias { slots: [20, 15, 30, 35], classes: &[] },
];

/// A loot theme guessed from an enemy's id, for enemies whose content does not name one.
pub fn loot_theme_for(id: &str) -> u8 {
    const WORDS: [(&str, u8); 26] = [
        ("demon", 5), ("imp", 5), ("hell", 5),
        ("wolf", 1), ("hyena", 1), ("grizzly", 1), ("bear", 1), ("boar", 1), ("spider", 1), ("scorpion", 1), ("beast", 1), ("serpent", 1), ("crawler", 1),
        ("goblin", 2), ("orc", 2), ("troll", 2), ("ogre", 2),
        ("renegade", 3), ("bandit", 3), ("bruiser", 3), ("warden", 3), ("raider", 3),
        ("zombie", 4), ("skeleton", 4), ("ghoul", 4), ("lich", 4),
    ];
    // Whole words of the id (or their starts), so "sorcerer" is not an orc.
    let has = |w: &str| id.split(['-', '_', ' ']).any(|part| part.starts_with(w));
    if ["arcane", "elemental", "void", "rift"].iter().any(|w| has(w)) {
        return 6;
    }
    WORDS.iter().find(|(w, _)| has(w)).map_or(LOOT_ANY, |&(_, t)| t)
}

/// The loot table: what a monster of this ring drops when it drops gear.
///
/// - Tier: usually the ring's (`gear_tier_for`); one in four a tier lower, one in ten a
///   tier higher. Bosses add one, so a ring's boss is how you reach its next tier early.
/// - Slot: by the monster's loot theme (`LOOT_BIAS`; plain: weapons 35%, armour 30%,
///   abilities 20%, rings 15%).
/// - Class: 40% of the time the killer's own class (`for_class`); otherwise mostly the
///   theme's classes, else any, so trading on the Market still matters.
/// - Rarity and enchantments: `roll_mods` (bosses roll better).
pub fn drop_for(tier: u8, boss: bool, for_class: Option<u8>, theme: u8, r: u64) -> Gear {
    let base_t = gear_tier_for(tier);
    let roll = below(mix(r ^ 0x71E2), 100);
    let t = match roll {
        0..=24 => base_t.saturating_sub(1),
        25..=89 => base_t,
        _ => base_t + 1,
    };
    let t = (t + boss as u8).min(MAX_TIER);
    let bias = &LOOT_BIAS[(theme as usize).min(LOOT_BIAS.len() - 1)];
    let class = themed_class(for_class, bias, 40, r);
    let base = piece(class, t, bias.slots, r);
    let it = item(base).expect("dropped items exist");
    base | roll_mods(it.slot, it.tier, boss, mix(r ^ 0x00D5)).pack()
}

/// Whose gear: the killer's `own_pct` of the time, else the theme's classes two times in
/// three, else anyone's.
fn themed_class(for_class: Option<u8>, bias: &LootBias, own_pct: u32, r: u64) -> u8 {
    let any = crate::class::PLAYABLE[(r >> 8) as usize % crate::class::PLAYABLE.len()];
    match for_class {
        Some(c) if below(mix(r ^ 0xC1A5), 100) < own_pct => c,
        _ if !bias.classes.is_empty() && below(mix(r ^ 0x7EE3), 3) < 2 => bias.classes[(r >> 20) as usize % bias.classes.len()],
        _ => any,
    }
}

/// A piece of `class`'s gear of tier `t`, its slot by `slots` weights.
fn piece(class: u8, t: u8, slots: [u32; 4], r: u64) -> Gear {
    let total: u32 = slots.iter().sum();
    let mut pick = below(mix(r ^ 0x5107), total.max(1));
    let mut slot = 0;
    while slot < 3 && pick >= slots[slot] {
        pick -= slots[slot];
        slot += 1;
    }
    match slot {
        0 => weapon(class, t),
        1 => armor(class, t),
        2 => ability(class, t.min(5)),
        _ => ring((r >> 14 & 7) as u8, (t / 2).min(3)),
    }
}

/// The realm's last boss: what closing a realm is for. Three pieces, all of the top tier:
///
/// - one for the killer's class, at least Rare, Legendary half the time;
/// - one for any class (to wear or to sell on the Market), at least Uncommon;
/// - one more for the killer's class, at least Uncommon.
///
/// A Legendary here may carry a unique enchantment one draw in four, as anywhere. Ability
/// and ring tiers top out lower (`MAX_TIER - 1` and 3), as they do for every drop.
pub fn drop_final_boss(for_class: Option<u8>, r: u64) -> [Gear; 3] {
    let bias = &LOOT_BIAS[LOOT_ANY as usize];
    let mut out = [0; 3];
    for (i, (own_pct, least, odds)) in [(100, 2, [100, 100, 50]), (0, 1, [100, 50, 35]), (100, 1, [100, 50, 35])].into_iter().enumerate() {
        let rr = mix(r ^ (0xF1A1 + i as u64 * 0x9E37));
        let class = themed_class(for_class, bias, own_pct, rr);
        let base = piece(class, MAX_TIER, bias.slots, rr);
        let it = item(base).expect("dropped items exist");
        out[i] = base | roll_mods_from(it.slot, it.tier, odds, least, mix(rr ^ 0x00D5)).pack();
    }
    out
}

/// A consumable for the loot bag: of twenty, eleven healing draughts, six mana draughts, and
/// one or two tinctures (Fury and Warding; the second only from the fourth ring out).
pub fn potion_drop(tier: u8, r: u64) -> Gear {
    match below(r, 20) {
        0..=10 => HEALTH_POTION as Gear,
        11..=16 => MANA_POTION as Gear,
        17 => FURY_TINCTURE as Gear,
        18 if tier >= 4 => WARD_TINCTURE as Gear,
        _ => HEALTH_POTION as Gear,
    }
}

/// Everything a weapon does when fired, from its class and its enchantments. The server
/// fires with this and the client predicts with it, so both agree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FireSpec {
    pub shots: u8,
    pub spread: crate::fx::Angle,
    pub rate_pct: u32,
    /// Shot life, in percent of the shot type's own.
    pub life_pct: u32,
    pub pierce: bool,
}

pub fn fire_spec(class_id: u8, worn_weapon: Gear) -> FireSpec {
    let w = &crate::class::class(class_id).weapon;
    let m = item(worn_weapon).map_or(Mods::default(), |i| i.mods);
    let twin = m.has(Effect::Twin);
    FireSpec {
        shots: w.shots + twin as u8,
        spread: if twin && w.spread == 0 { (8 * 65536 / 360) as crate::fx::Angle } else { w.spread },
        rate_pct: w.rate_pct * (100 + m.sum(Effect::FireRate) as u32) / 100,
        life_pct: 100 + m.sum(Effect::Range) as u32,
        pierce: m.has(Effect::Pierce),
    }
}

/// An ability's mana cost and cooldown after the worn ability item's enchantments.
pub fn ability_cost(class_id: u8, worn_ability: Gear) -> (u16, u16) {
    let a = &crate::class::class(class_id).ability;
    let m = item(worn_ability).map_or(Mods::default(), |i| i.mods);
    let cost = a.cost as u32 * (100 - m.sum(Effect::Thrift).min(60) as u32) / 100;
    let cd = a.cooldown as u32 * (100 - m.sum(Effect::Haste).min(60) as u32) / 100;
    (cost as u16, cd.max(1) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_fit_their_class() {
        for class in 0..8 {
            for tier in 0..=MAX_TIER {
                for (id, slot) in [(weapon(class, tier), WEAPON), (ability(class, tier), ABILITY), (armor(class, tier), ARMOR)] {
                    let it = item(id).unwrap();
                    assert_eq!((it.slot, it.tier), (slot, tier));
                    assert!(it.fits(class, slot));
                    assert!(!it.fits(class, (slot + 1) % 4));
                    assert!(!it.name().is_empty());
                }
            }
            assert!(!item(weapon(class, 0)).unwrap().fits((class + 1) % 8, WEAPON));
        }
        // Saved characters hold these numbers. They are never renumbered: new items take new ids.
        // (Slot 0 is the Paladin now, in plate: robes, from 65, are no class's any more.)
        assert_eq!((weapon(0, 0), ability(0, 0), armor(0, 0), ring(0, 0), key(0)), (1, 33, 73, 89, 121));
        assert_eq!((weapon(4, 0), ability(4, 0), weapon(7, 6), ability(7, 6)), (142, 150, 196, 204));
        assert_eq!((weapon(3, 6), ability(3, 5), armor(3, 6), ring(7, 3), key(4)), (31, 62, 87, 120, 125));
        assert_eq!((HEALTH_POTION, MANA_POTION), (140, 141));
        assert_eq!(item(0u8), None);
        assert_eq!(item(220u8), None);
        assert_eq!(item(205u8), None);
        assert_eq!(item(ring(ATT as u8, 2)).unwrap().bonus()[ATT], 6);
        let pot = item(HEALTH_POTION).unwrap();
        assert!(pot.slot == POTION && !pot.fits(1, WEAPON));
        for r in 0..2000u64 {
            assert!(item(drop_for((r % 10) as u8 + 1, r % 7 == 0, Some((r % 8) as u8), (r % 7) as u8, crate::rng::mix(r))).is_some());
        }
    }

    #[test]
    fn loot_climbs_with_the_rings() {
        assert_eq!((1..=10).map(gear_tier_for).collect::<Vec<_>>(), vec![0, 0, 1, 2, 2, 3, 4, 4, 5, 6]);
        // Ordinary monsters only reach T6 at the very edge; a ring-10 boss always can.
        for ring in 1..=10u8 {
            let mut top = 0;
            for r in 0..3000u64 {
                let it = item(drop_for(ring, false, Some(1), LOOT_ANY, crate::rng::mix(r ^ ring as u64))).unwrap();
                if it.slot == RING {
                    continue;
                }
                assert!(it.tier <= gear_tier_for(ring) + 1 && it.tier + 1 >= gear_tier_for(ring));
                top = top.max(it.tier);
            }
            assert_eq!(top >= MAX_TIER, ring >= 9, "ring {ring}");
        }
        // About 40% + 60%/8 of drops are for the killer's class.
        let mine = (0..4000u64).filter(|&r| {
            let it = item(drop_for(5, false, Some(6), LOOT_ANY, crate::rng::mix(r))).unwrap();
            it.slot != RING && it.fits(6, it.slot)
        }).count();
        assert!(mine > 1500 && mine < 2300, "{mine}");
    }

    #[test]
    fn families_are_shared() {
        for c in 0..8u8 {
            for t in 0..=MAX_TIER {
                for g in [weapon(c, t), ability(c, t.min(5)), armor(c, t)] {
                    let it = item(g).unwrap();
                    assert!(it.fits(c, it.slot) && it.wearers().contains(&c), "class {c} {g}");
                }
            }
        }
        assert_eq!(item(armor(KNIGHT, 3)).unwrap().wearers(), vec![PALADIN, KNIGHT, DEATH_KNIGHT, RIOT]);
        assert_eq!(item(armor(ARCHER, 3)).unwrap().wearers(), vec![SOLDIER, ARCHER, GUNSLINGER, ARBALEST]);
        assert_eq!(item(weapon(ARCHER, 3)).unwrap().wearers(), vec![ARCHER]);
    }

    #[test]
    fn loot_fits_the_monster() {
        assert_eq!(loot_theme_for("grey-wolf"), 1);
        assert_eq!(loot_theme_for("orc-warlord"), 2);
        assert_eq!(loot_theme_for("renegade-sniper"), 3);
        assert_eq!(loot_theme_for("zombie-cop"), 4);
        assert_eq!(loot_theme_for("demon-lord"), 5);
        assert_eq!(loot_theme_for("arcane-elemental"), 6);
        assert_eq!(loot_theme_for("mystery"), LOOT_ANY);
        assert_eq!(loot_theme_for("hellbeast"), 5);
        assert_eq!(loot_theme_for("renegade-sorcerer"), 3);
        assert_eq!(loot_theme_for("skeleton-archer"), 4);
        // Renegades carry guns: most of their gear is Soldier, Gunslinger or Riot Officer.
        let guns = (0..4000u64).filter(|&r| {
            let it = item(drop_for(5, false, None, 3, crate::rng::mix(r))).unwrap();
            it.slot != RING && [SOLDIER, GUNSLINGER, RIOT].iter().any(|&c| it.fits(c, it.slot))
        }).count();
        assert!(guns > 2600, "{guns}");
        // Beasts leave more armour and rings than weapons.
        let (mut w, mut hide) = (0, 0);
        for r in 0..4000u64 {
            let it = item(drop_for(5, false, None, 1, crate::rng::mix(r))).unwrap();
            if it.slot == WEAPON { w += 1 } else if it.slot == ARMOR || it.slot == RING { hide += 1 }
        }
        assert!(hide > 2 * w, "{hide} {w}");
    }

    #[test]
    fn the_last_boss_pays_well() {
        for r in 0..500u64 {
            let d = drop_final_boss(Some(ARBALEST), crate::rng::mix(r));
            let its: Vec<Item> = d.iter().map(|&g| item(g).unwrap()).collect();
            assert!(its[0].fits(ARBALEST, its[0].slot) && its[2].fits(ARBALEST, its[2].slot));
            assert!(its[0].mods.rarity >= 2 && its[1].mods.rarity >= 1 && its[2].mods.rarity >= 1);
            for it in &its {
                let top = match it.slot { RING => 3, ABILITY => MAX_TIER - 1, _ => MAX_TIER };
                assert_eq!(it.tier, top);
            }
        }
        assert_eq!(item(HEALTH_POTION as Gear).unwrap().name(), "Healing Draught");
        assert_eq!(item(weapon(KNIGHT, 2)).unwrap().name(), "Longsword");
        assert_eq!(item(armor(RIOT, 1)).unwrap().name(), "Brigandine");
    }

    #[test]
    fn mods_pack_and_unpack() {
        let m = Mods { rarity: 3, ench: [Ench { kind: 1, grade: 4 }, Ench { kind: 10, grade: 1 }, Ench { kind: 23, grade: 2 }, Ench::default()] };
        let g = weapon(1, 6) | m.pack();
        assert_eq!(base(g), weapon(1, 6) as u8);
        assert_eq!(item(g).unwrap().mods, m);
        assert_eq!(item(g).unwrap().gear(), g);
        assert!(g < 1 << 31);
        // An old save's plain byte is a Common item with nothing on it.
        assert_eq!(item(weapon(1, 2)).unwrap().mods, Mods::default());
    }

    #[test]
    fn rolls_respect_slots_rarity_and_caps() {
        let mut seen_rarity = [0; 4];
        let mut seen_unique = false;
        for r in 0..20_000u64 {
            let g = drop_for((r % 10) as u8 + 1, r % 5 == 0, None, (r % 7) as u8, crate::rng::mix(r));
            let it = item(g).unwrap();
            if it.slot > RING {
                continue;
            }
            seen_rarity[it.mods.rarity as usize] += 1;
            assert_eq!(it.mods.iter().count(), it.mods.rarity as usize, "every slot rolls an enchantment");
            let mut kinds: Vec<u8> = it.mods.iter().map(|e| e.kind).collect();
            kinds.dedup();
            assert_eq!(kinds.len(), it.mods.rarity as usize);
            assert!(it.mods.iter().filter(|e| e.def().unique).count() <= 1);
            for e in it.mods.iter() {
                assert!(e.def().slots & (1 << it.slot) != 0);
                assert!(e.grade >= 1 && e.grade <= max_grade(it.tier));
                assert!(!e.def().unique || it.mods.rarity == 3);
                seen_unique |= e.def().unique;
            }
        }
        assert!(seen_rarity.iter().all(|&n| n > 0), "{seen_rarity:?}");
        assert!(seen_rarity[0] > seen_rarity[1] && seen_rarity[1] > seen_rarity[3]);
        assert!(seen_unique);
    }

    #[test]
    fn the_smith_keeps_and_grows_enchantments() {
        let m = Mods { rarity: 1, ench: [Ench { kind: 1, grade: 1 }, Ench::default(), Ench::default(), Ench::default()] };
        let mut g = weapon(1, 2) | m.pack();
        for t in 3..=MAX_TIER {
            let before = item(g).unwrap().mods;
            g = smith_upgrade(g, weapon(1, t), crate::rng::mix(t as u64));
            let after = item(g).unwrap();
            assert_eq!(after.tier, t);
            assert!(after.mods.rarity >= before.rarity);
            assert!(after.mods.iter().map(|e| e.grade as u32).sum::<u32>() > before.iter_grades());
            assert!(after.mods.iter().any(|e| e.kind == 1), "keeps what it had");
        }
        let rr = reroll(g, 99);
        assert_eq!(item(rr).unwrap().mods.rarity, item(g).unwrap().mods.rarity);
        assert_eq!(base(rr), base(g));
    }

    impl Mods {
        fn iter_grades(&self) -> u32 {
            self.iter().map(|e| e.grade as u32).sum()
        }
    }

    #[test]
    fn enchantments_change_how_a_weapon_fires() {
        let plain = fire_spec(1, weapon(1, 3));
        let m = Mods { rarity: 3, ench: [Ench { kind: 2, grade: 4 }, Ench { kind: 3, grade: 2 }, Ench { kind: 10, grade: 1 }, Ench::default()] };
        let fancy = fire_spec(1, weapon(1, 3) | m.pack());
        assert_eq!(fancy.shots, plain.shots + 1);
        assert!(fancy.spread > 0);
        assert_eq!(fancy.rate_pct, plain.rate_pct * 120 / 100);
        assert_eq!(fancy.life_pct, 120);
        let thrift = Mods { rarity: 1, ench: [Ench { kind: 21, grade: 4 }, Ench::default(), Ench::default(), Ench::default()] };
        let (cost, _) = ability_cost(1, ability(1, 0) | thrift.pack());
        assert_eq!(cost, crate::class::class(1).ability.cost * 80 / 100);
    }
}
