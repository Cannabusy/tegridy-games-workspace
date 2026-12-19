//! Items. Four worn slots (weapon, ability, armour, ring), a twenty-slot pack, three quick
//! slots for consumables, and eight-slot loot bags.
//!
//! An item's *base* is one byte. Its slot, kind, tier and name are all computed from that
//! byte, so there is no item table to keep in step between server and client, and saved ids
//! never change (never renumber or reuse one). What sits in a slot is a `Gear` (a u64): the
//! base in the low byte, and above it the item's rarity and enchantments, a weapon variant,
//! or for stackables (materials, consumables, coins) the stack size:
//!
//! - **Rarity** (Common, Uncommon, Rare, Legendary, Divine) is how many enchantment slots it
//!   has, 0-4. It is rolled when the item drops; bosses roll better. A Divine weapon's fourth
//!   slot is its family's awakened signature.
//! - **Enchantments** are modifiers, each with a grade I-IV, in categories (at most one per
//!   category but Other). The highest grade an item can hold rises with its tier.
//! - The hideout's Forge raises an item's rarity in place and the Enchanting Table rerolls its
//!   enchantments (`lw_shared::workshop`).
//!
//! The full bit layout is on `Gear` below and in `LotL/docs/protocol.md`; the id map and the
//! free ids are in `LotL/docs/protocol.md` and `LotL/docs/roadmap.md`.

use crate::class::*;
use crate::rng::{below, mix};

/// What is in a slot: a base item id and its rarity and enchantments. 0 is empty.
///
/// Bits: 0-7 base id; 8-9 rarity (low bits); 10-30 enchantments 1-3, seven bits each (low
/// five bits of the kind, then grade - 1). Those are the old 32-bit layout, so old saves
/// read unchanged. Bit 31 is never set (the Market's `STACKABLE`). 32: rarity's third bit
/// (Divine); 33-44: the high three bits of each of the four kinds; 45-51: enchantment 4;
/// 52-55 weapon variant or ability style; 56-63 the tier byte (`EXT_AT`): tiers above T6
/// (rings above Signet) ride on the T6 id, and an Untiered item's number in its family.
use std::cmp::Reverse;

pub type Gear = u64;

pub const EQUIP_SLOTS: usize = 4;
pub const PACK_SLOTS: usize = 20;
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
/// Not worn: a crafting material (herb, ore, essence), carried in stacks (`stack_count`).
pub const MATERIAL: u8 = 7;
/// Not worn: an elixir, drunk from the pack for +1 to a stat for good (`class::ELIXIR_CAP`).
pub const ELIXIR: u8 = 8;
/// Not worn: gold coins, one stack holding any amount (`coins_of`), as in Old School RuneScape.
pub const COIN: u8 = 9;
/// Not worn: something gathered or made of it (ore, coal, an ingot, a fish), carried in stacks.
/// `kind` indexes `RESOURCE_NAMES`.
pub const RESOURCE: u8 = 10;
/// Not worn: a gathering tool, carried in the pack. `kind` 0 a pickaxe, 1 a fishing rod; its
/// tier says which veins or waters it works.
pub const TOOL: u8 = 11;
/// Not worn: food, cooked at the alchemy table and eaten from the pack for a long, mild
/// bonus (`FOODS`). Carried in stacks like a resource (its ids follow the fish), but a
/// category of its own: `kind` indexes `FOODS`.
pub const FOOD: u8 = 12;
/// Not worn: a forge plan, the paper form of a blueprint (`workshop::Blueprint`, world.json
/// "blueprints"). `kind` is the blueprint's row. Double-clicked, the account learns the
/// blueprint without the boss kills it otherwise asks for, and the paper is used up. One to a
/// slot; it drops, trades and sells like any other item.
pub const PLAN: u8 = 13;
/// Not worn: the Potion of Recall. Drunk in Pocket Dim, it takes the character back to where
/// it last left the world from: the spot it died at, or the spot it went home from, if that
/// realm or dungeon still stands. One to a slot.
pub const RECALL: u8 = 14;
pub const SLOT_NAMES: [&str; 4] = ["Weapon", "Ability", "Armour", "Ring"];

/// Slot addresses in a move request: worn slots, then the pack, then the bag underfoot,
/// then the four quick slots (any consumable in any of them).
/// The pack slots a key can be bound to (the first twelve: 1 to 0, - and =). A softcore
/// character keeps what is in them when it dies; the rest of the pack is dropped.
pub const KEYED_PACK_SLOTS: usize = 12;
pub const AT_EQUIP: u8 = 0;
pub const AT_PACK: u8 = 4;
pub const AT_BAG: u8 = 24;
pub const AT_QUICK: u8 = 32;
pub const QUICK_SLOTS: usize = 3;
/// The most consumables a quick slot holds.
pub const QUICK_MAX: u32 = 6;

/// Gear tiers run T0 to T10 (Austin, 2026-12-13: six was too few), plus Untiered (UT): the
/// rarest, strangest pieces, from event bosses and the hardest places only.
///
/// Ids: each family has eight ids, tiers 0-6 and a free eighth. T7-T10 are the T6 id with
/// the tier byte (bits 56-63) set to 1-4, so no new ids are spent; the family's eighth id is
/// its Untiered items, the tier byte saying which one (`UT_ITEMS`). Rings have four ids per
/// stat: Platinum and Mythril are the Signet id with the tier byte 1-2.
pub const MAX_TIER: u8 = 10;
/// Abilities stop at T8 and rings at T5: they climb more slowly than weapons and armour.
pub const ABILITY_MAX_TIER: u8 = 8;
pub const RING_MAX_TIER: u8 = 5;
/// What an Untiered item counts as wherever a tier is used (damage, power, stats, grades).
pub const UT_TIER: u8 = 11;
/// The highest tier with an id of its own (rings: `RING_ID_TOP`).
pub const ID_TOP: u8 = 6;
const RING_ID_TOP: u8 = 3;
/// The highest tier the ten danger rings drop (T6); bosses and the hardest dungeons reach a
/// tier or two past it. T9-T10 wait for danger past 10 (Austin: levels 10-20 = T6-T10).
pub const WILD_TOP_TIER: u8 = 6;
/// The tier the Abyss's last boss drops.
pub const FINAL_TIER: u8 = 8;
/// Where the tier byte sits in a `Gear`.
pub const EXT_AT: u32 = 56;
/// The tier byte is five bits (it never held more than a handful); the three above it are
/// the id's page (`PAGE_AT`).
const EXT_MASK: Gear = 0x1F << EXT_AT;
/// An item id (`Id`) is eleven bits: the low byte of a `Gear`, as it always was, and a
/// three-bit page in bits 61-63 (2026-12-13: one byte had 32 ids left). Page 0 is every id
/// that existed before, so old saves read unchanged. Never renumber or reuse an id.
pub type Id = u16;
/// The last id there can be.
pub const MAX_ID: Id = 0x7FF;
pub const PAGE_AT: u32 = 61;
const PAGE_MASK: Gear = 7 << PAGE_AT;
/// The bits of a `Gear` that say which item it is.
const ID_MASK: Gear = 0xFF | PAGE_MASK;

/// The `Gear` of a plain item with this id.
pub const fn gear_of(id: Id) -> Gear {
    (id & 0xFF) as Gear | ((id >> 8) as Gear & 7) << PAGE_AT
}

/// Ids whose `Gear` uses every bit above the low byte for something else (coins: the amount;
/// the first stackables: an old save's stack size in the top byte). They are page 0 whatever
/// those bits say, and no later page uses their low bytes.
const fn page0_only(lo: u8) -> bool {
    lo == COINS || lo >= MATERIAL_ITEM && lo < MATERIAL_END || lo >= HEALTH_POTION && lo < POTION_END || lo >= FURY_TINCTURE && lo < TINCTURE_END
}

// ---- Gathering: ores, ingots, fish and the tools that get them (id page 2) -------------------

/// Metals, worst to best. A vein of tier `t` gives the ore of metal `t` and needs a pickaxe of
/// that tier or better; two ore smelt into an ingot at the forge.
pub const METALS: usize = 7;
pub const METAL_NAMES: [&str; METALS] = ["Copper", "Iron", "Silver", "Gold", "Cobalt", "Crimsonite", "Riftstone"];
pub const TOOL_TIERS: u8 = METALS as u8;
/// Resource kinds: six ores (iron ore is the old material, `material(1, n)`), coal, seven
/// ingots, eight fish.
pub const RES_COAL: u8 = 6;
pub const RES_INGOT: u8 = 7;
pub const RES_FISH: u8 = 14;
pub const FISH: usize = 8;
pub const RES_FOOD: u8 = RES_FISH + FISH as u8;
pub const FOOD_KINDS: usize = 6;
/// The Divine catalyst (REV-010, `--divine-catalyst`): a rare drop the forge's Legendary to
/// Divine step takes one of. Appended after the foods.
pub const RES_CATALYST: u8 = RES_FOOD + FOOD_KINDS as u8;
pub const RESOURCES: usize = RES_CATALYST as usize + 1;

/// A food: its name, the two stats it raises while it lasts (an amount of 0: nothing) and
/// for how many minutes. One food at a time: eating another replaces it. Milder and far
/// longer than a tincture (Austin, 2026-12-14; his illustrative numbers).
pub struct Food {
    pub name: &'static str,
    pub stats: [(usize, i16); 2],
    pub mins: u16,
}
pub const FOODS: [Food; FOOD_KINDS] = [
    Food { name: "Grilled Perch", stats: [(crate::class::HP, 20), (crate::class::HP, 0)], mins: 15 },
    Food { name: "Smoked Trout", stats: [(crate::class::VIT, 3), (crate::class::HP, 0)], mins: 20 },
    Food { name: "Fisherman's Stew", stats: [(crate::class::DEF, 3), (crate::class::HP, 0)], mins: 15 },
    Food { name: "Spiced Salmon", stats: [(crate::class::ATT, 3), (crate::class::HP, 0)], mins: 15 },
    Food { name: "Abyssal Fish Fillet", stats: [(crate::class::WIS, 5), (crate::class::HP, 0)], mins: 20 },
    Food { name: "Hunter's Feast", stats: [(crate::class::HP, 40), (crate::class::DEF, 2)], mins: 30 },
];

impl Food {
    /// "+40 HP +2 DEF, 30 min".
    pub fn label(&self) -> String {
        let parts: Vec<String> = self.stats.iter().filter(|s| s.1 != 0).map(|&(st, v)| format!("+{v} {}", crate::class::STAT_NAMES[st])).collect();
        format!("{}, {} min", parts.join(" "), self.mins)
    }
}

/// A stack of `n` of food `kind`.
pub const fn food(kind: u8, n: u32) -> Gear {
    resource(RES_FOOD + kind, n)
}
pub const RESOURCE_NAMES: [&str; RESOURCES] = [
    "Copper Ore", "Silver Ore", "Gold Ore", "Cobalt Ore", "Crimsonite Ore", "Riftstone Ore", "Coal",
    "Copper Ingot", "Iron Ingot", "Silver Ingot", "Gold Ingot", "Cobalt Ingot", "Crimsonite Ingot", "Riftsteel Ingot",
    "Perch", "Catfish", "Trout", "Eel", "Salmon", "Pufferfish", "Swordfish", "Rift Koi",
    "Grilled Perch", "Smoked Trout", "Fisherman's Stew", "Spiced Salmon", "Abyssal Fish Fillet", "Hunter's Feast",
    "Divine Catalyst",
];
const RESOURCE_BASE: Id = 0x201;
const RESOURCE_END: Id = RESOURCE_BASE + RESOURCES as Id;
const PICKAXE_BASE: Id = 0x220;
const ROD_BASE: Id = 0x228;
pub const PICKAXE: u8 = 0;
pub const ROD: u8 = 1;
pub const PICKAXE_NAMES: [&str; METALS] = ["Copper Pickaxe", "Iron Pickaxe", "Silver Pickaxe", "Gold Pickaxe", "Cobalt Pickaxe", "Crimsonite Pickaxe", "Rift Pickaxe"];
pub const ROD_NAMES: [&str; METALS] = ["Driftwood Rod", "Willow Rod", "Bamboo Rod", "Oak Rod", "Steel Rod", "Mystic Rod", "Rift Rod"];

/// A stack of `n` of resource `kind`.
pub const fn resource(kind: u8, n: u32) -> Gear {
    gear_of(RESOURCE_BASE + kind as Id) | ((n as Gear) << STACK_SHIFT)
}

/// The resource kind of an item, if it is one.
pub const fn resource_of(g: Gear) -> Option<u8> {
    let id = base(g);
    if id >= RESOURCE_BASE && id < RESOURCE_END { Some((id - RESOURCE_BASE) as u8) } else { None }
}

/// A stack of `n` of the ore of metal `metal` (iron is the old material).
pub const fn ore(metal: u8, n: u32) -> Gear {
    match metal {
        0 => resource(0, n),
        1 => material(1, n),
        m => resource(m - 1, n),
    }
}

/// A stack of `n` ingots of metal `metal`.
pub const fn ingot(metal: u8, n: u32) -> Gear {
    resource(RES_INGOT + metal, n)
}

/// A pickaxe (`PICKAXE`) or rod (`ROD`) of this tier.
pub const fn tool(kind: u8, tier: u8) -> Gear {
    gear_of(if kind == ROD { ROD_BASE } else { PICKAXE_BASE } + tier as Id)
}

/// The best tier of tool `kind` in these slots, if there is one.
pub fn best_tool(slots: &[Gear], kind: u8) -> Option<u8> {
    slots.iter().filter_map(|&g| item(g)).filter(|it| it.slot == TOOL && it.kind == kind).map(|it| it.tier).max()
}

/// What stacks in the pack: the old materials and every resource, by id.
pub const fn pack_stack(g: Gear) -> Option<Id> {
    if g != 0 && (material_of(g).is_some() || resource_of(g).is_some()) { Some(base(g)) } else { None }
}

/// How many of the stacking item `id` these slots hold.
pub fn id_total(slots: &[Gear], id: Id) -> u32 {
    slots.iter().filter(|&&g| bank_stack(g) == Some(id)).map(|&g| stack_count(g)).sum()
}

/// How many more of the stacking item `id` these slots could hold.
pub fn id_room(slots: &[Gear], id: Id) -> u32 {
    slots.iter().map(|&g| if g == 0 { STACK_MAX } else if bank_stack(g) == Some(id) { STACK_MAX.saturating_sub(stack_count(g)) } else { 0 }).sum()
}

/// Take up to `n` of the stacking item `id` out of these slots, last slot first. Returns how many.
pub fn id_out(slots: &mut [Gear], id: Id, n: u32) -> u32 {
    let mut left = n;
    for g in slots.iter_mut().rev() {
        if left > 0 && bank_stack(*g) == Some(id) {
            let k = left.min(stack_count(*g));
            *g = with_stack(*g, stack_count(*g) - k);
            left -= k;
        }
    }
    n - left
}

const WEAPON_BASE: u8 = 1;
const ABILITY_BASE: u8 = 33;
const ARMOR_BASE: u8 = 65;
const RING_BASE: u8 = 89;
const KEY_BASE: u8 = 121;
/// The first sixteen dungeons' keys: these ids are in saves, so the block never grows.
const KEY_FIRST: u8 = 16;
const KEY_END: u8 = KEY_BASE + KEY_FIRST;
/// Keys of dungeons 16 and up (protocol 72): one id each, up to `MAX_DUNGEONS`.
/// Forge plans: one id per blueprint row, in row order. Rows are only ever appended, so a
/// plan's id never changes. `PLANS` says how many rows have a plan (tested against the pack).
/// Ids whose low byte is page 0 only (`page0_only`: the potions at 140-141, the materials,
/// tinctures, coins) are skipped (2026-12-14: rows 12 and 13 would have read as potions);
/// rows 0-11 keep `PLAN_BASE` + row. The block has room for well over 200 rows.
/// The Potion of Recall's one id.
pub const RECALL_POTION: Id = 0x230;
const PLAN_BASE: Id = 0x280;
pub const PLANS: Id = 35;
const PLAN_END: Id = plan_id(PLANS - 1) + 1;

/// The id of blueprint row `row`'s plan.
const fn plan_id(row: Id) -> Id {
    let (mut id, mut n) = (PLAN_BASE, 0);
    loop {
        if !page0_only(id as u8) {
            if n == row {
                return id;
            }
            n += 1;
        }
        id += 1;
    }
}

/// The blueprint row a plan id is for.
const fn plan_row(id: Id) -> Option<u8> {
    if id < PLAN_BASE || id >= PLAN_END || page0_only(id as u8) {
        return None;
    }
    let (mut at, mut n) = (PLAN_BASE, 0u8);
    while at < id {
        if !page0_only(at as u8) {
            n += 1;
        }
        at += 1;
    }
    Some(n)
}

/// The plan for blueprint row `row`, if that row has one.
pub fn plan(row: u8) -> Option<Gear> {
    ((row as Id) < PLANS).then(|| gear_of(plan_id(row as Id)))
}

const KEY2_BASE: Id = 0x240;
const KEY2_END: Id = KEY2_BASE + (crate::dungeon::MAX_DUNGEONS as Id - KEY_FIRST as Id);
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
/// What a Gold Pouch holds, in gold (Austin's 1-100, on the 2026-12-12 price scale).
pub const GOLD_POUCH_MIN: i64 = 1_000;
pub const GOLD_POUCH_MAX: i64 = 100_000;

/// A number with thousands separators: 1234567 -> "1,234,567".
pub fn group(n: i64) -> String {
    let s = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    if n < 0 { format!("-{out}") } else { out }
}

/// A gold amount in a few letters, up to three significant digits (Austin: never a long
/// number): 950, 2.5K, 16K, 160K, 1.25M, 10M, 418M, 1.2B, 3.5T, 9.22Qi. Every amount an `i64`
/// or `u64` can hold stays at most six characters (PRR-005, UIA-04: 9223372036B before).
pub fn short_gold(n: i64) -> String {
    let sign = if n < 0 { "-" } else { "" };
    format!("{sign}{}", short_gold_u(n.unsigned_abs()))
}

/// `short_gold` for an unsigned amount (the account's gold is a `u64` on the wire).
pub fn short_gold_u(a: u64) -> String {
    const UNITS: [(u64, &str); 6] = [(1_000, "K"), (1_000_000, "M"), (1_000_000_000, "B"), (1_000_000_000_000, "T"), (1_000_000_000_000_000, "Q"), (1_000_000_000_000_000_000, "Qi")];
    let Some(&(d, u)) = UNITS.iter().rev().find(|(d, _)| a >= *d) else { return a.to_string() };
    let whole = a / d;
    let decimals = match whole {
        0..=9 => 2,
        10..=99 => 1,
        _ => 0,
    };
    let mut frac = String::new();
    let mut rest = a % d;
    for _ in 0..decimals {
        // `rest < d <= 1e18`, so `rest * 10` fits a u64 only through u128.
        let r = rest as u128 * 10;
        frac.push(char::from(b'0' + (r / d as u128) as u8));
        rest = (r % d as u128) as u64;
    }
    let frac = frac.trim_end_matches('0');
    if frac.is_empty() { format!("{whole}{u}") } else { format!("{whole}.{frac}{u}") }
}

/// A coin amount as Old School RuneScape writes it on a stack (Austin): under 100,000 as it
/// is, in yellow; up to 9,999,999 in thousands ("250K"), white; from 10 million in millions
/// ("12M"), green; from a billion in billions ("2.1B"). Returns the text and its colour (0xRRGGBB).
pub fn coin_label(n: i64) -> (String, u32) {
    if n < 100_000 {
        (n.to_string(), 0xFFFF00)
    } else if n < 10_000_000 {
        (format!("{}K", n / 1_000), 0xFFFFFF)
    } else if n < 1_000_000_000 {
        (format!("{}M", n / 1_000_000), 0x00FF80)
    } else {
        // PRR-005 UIA-10: "2147M" ran past a compact slot; from a billion it is "2.1B".
        (format!("{}.{}B", n / 1_000_000_000, n / 100_000_000 % 10).replace(".0B", "B"), 0x00FF80)
    }
}

/// Which coin picture a stack of `n` shows: 0 one coin, up to 4 the big pile (over a million).
pub const fn coin_look(n: i64) -> u8 {
    if n < 100 {
        0
    } else if n < 10_000 {
        1
    } else if n < 100_000 {
        2
    } else if n < 1_000_000 {
        3
    } else {
        4
    }
}
/// Pet eggs, one id per pet rarity: they drop in loot bags like everything else, and using
/// one from the pack puts it in your egg basket for the incubator (`lw_shared::pet`).
pub const EGG_ITEM: u8 = GOLD_POUCH + 1;
const EGG_END: u8 = EGG_ITEM + crate::pet::RARITIES as u8;

/// Gold coins (Austin, 2026-12-12): gold is a stackable item, carried in the pack and kept in
/// the bank. Unlike every other stack, the amount sits in all the bits above the base id
/// (`COIN_SHIFT`), so one stack holds up to `COIN_MAX`. A high id, clear of the ids the other
/// item kinds grow into.
pub const COINS: u8 = 250;
pub const COIN_SHIFT: u32 = 8;
/// The most coins one stack holds (Old School RuneScape's cap).
pub const COIN_MAX: i64 = 2_147_483_647;

/// A stack of `n` coins (1 to `COIN_MAX`; 0 is an empty slot).
pub const fn coins(n: i64) -> Gear {
    if n <= 0 { 0 } else { COINS as Gear | ((if n > COIN_MAX { COIN_MAX } else { n }) as Gear) << COIN_SHIFT }
}

/// How many coins a slot holds, if it holds coins.
pub const fn coins_of(g: Gear) -> Option<i64> {
    if g != 0 && base(g) == COINS as Id { Some((g >> COIN_SHIFT) as i64) } else { None }
}

/// Crafting materials, kinds 0 herb, 1 ore, 2 essence (the kernel's `inv` indices). They drop
/// in loot bags and stack in the pack: a stack's size is in the bits from `STACK_SHIFT` up.
pub const MATERIAL_ITEM: u8 = EGG_END;
const MATERIAL_END: u8 = MATERIAL_ITEM + 3;
pub const MATERIAL_NAMES: [&str; 3] = ["Ditch Weed", "Iron Ore", "Essence"];

/// Elixirs, one id per stat (`class::HP` .. `class::WIS`): drunk from the pack, each raises
/// that stat for good, up to the class's cap. Placed well past the materials, leaving room
/// for other new items in between.
pub const ELIXIR_ITEM: u8 = 232;
const ELIXIR_END: u8 = ELIXIR_ITEM + STAT_COUNT as u8;
pub const ELIXIR_NAMES: [&str; STAT_COUNT] = ["Elixir of Health", "Elixir of Magic", "Elixir of Attack", "Elixir of Defense", "Elixir of Speed", "Elixir of Dexterity", "Elixir of Vitality", "Elixir of Wisdom"];

/// The elixir of this stat.
pub const fn elixir(stat: usize) -> Gear {
    (ELIXIR_ITEM + stat as u8) as Gear
}

/// The Elixir of Fortune (Austin 2026-12-13): drunk from the pack, `LOOT_BOOST_PCT` more loot
/// for `LOOT_BOOST_SECS` of play. An elixir by slot (kind `FORTUNE_KIND`), not a stat one.
pub const FORTUNE_ELIXIR: u8 = ELIXIR_END;
pub const FORTUNE_KIND: u8 = STAT_COUNT as u8;
pub const LOOT_BOOST_PCT: u32 = 15;
pub const LOOT_BOOST_SECS: u32 = 30 * 60;
/// The most loot a single Fortunate enchantment gives (Austin: 10% a piece).
pub const LOOT_ENCHANT_MAX: i16 = 10;
/// One looter's roll in this many drops an Elixir of Fortune from a boss; a world event's boss
/// `FORTUNE_EVENT_ODDS`. Claude's first pass.
pub const FORTUNE_BOSS_ODDS: u32 = 25;
pub const FORTUNE_EVENT_ODDS: u32 = 4;

/// One in this many kills drops an elixir: monsters of tier 6 and up only, a boss ten times
/// as often, and a dungeon's half again as often (as other loot).
pub const ELIXIR_ODDS: u32 = 400;
pub const ELIXIR_TIER: u8 = 6;
/// Where a stack's size sits in its `Gear` (bit 40 up; Austin wanted stacks of 999, more than
/// the old top byte at bit 56 held). A size found at bit 56 is an old save's and still reads.
pub const STACK_SHIFT: u32 = 40;
const OLD_STACK_SHIFT: u32 = 56;
/// The most of a material one slot holds (Austin, 2026-12-12: 999).
pub const STACK_MAX: u32 = 999;

/// A stack of `n` (1 to `STACK_MAX`) of material `kind`.
pub const fn material(kind: u8, n: u32) -> Gear {
    (MATERIAL_ITEM + kind) as Gear | ((n as Gear) << STACK_SHIFT)
}

/// The material kind of an item, if it is one.
pub const fn material_of(g: Gear) -> Option<u8> {
    let id = base0(g);
    if id >= MATERIAL_ITEM && id < MATERIAL_END { Some(id - MATERIAL_ITEM) } else { None }
}

/// What stacks in the bank (up to `STACK_MAX` a slot): materials and consumables (potions and
/// tinctures), by base id. Materials stack in the pack too; a consumable's stack is taken
/// apart as it leaves the bank (into the quick slots, then one per pack slot).
pub const fn bank_stack(g: Gear) -> Option<Id> {
    let id = base0(g);
    if g == 0 {
        None
    } else if resource_of(g).is_some() {
        Some(base(g))
    } else if base(g) < 256 && (material_of(g).is_some() || id >= HEALTH_POTION && id < POTION_END || id >= FURY_TINCTURE && id < TINCTURE_END) {
        Some(id as Id)
    } else {
        None
    }
}

/// The consumable kind of a potion or tincture item (as quick slots count them), if it is one.
pub const fn consumable_of(g: Gear) -> Option<u8> {
    let id = base0(g);
    if g == 0 {
        None
    } else if id >= HEALTH_POTION && id < POTION_END {
        Some(id - HEALTH_POTION)
    } else if id >= FURY_TINCTURE && id < TINCTURE_END {
        Some(2 + id - FURY_TINCTURE)
    } else {
        None
    }
}

/// Put up to `n` of the stacking item `id` (see `bank_stack`) into these slots: onto its
/// stacks first, then empty slots. Returns how many went in.
pub fn stack_id_into(slots: &mut [Gear], id: Id, n: u32) -> u32 {
    let mut left = n;
    for pass in 0..2 {
        for g in slots.iter_mut() {
            if left == 0 {
                break;
            }
            if pass == 0 && *g != 0 && bank_stack(*g) == Some(id) {
                let k = left.min(STACK_MAX.saturating_sub(stack_count(*g)));
                *g = with_stack(*g, stack_count(*g) + k);
                left -= k;
            } else if pass == 1 && *g == 0 {
                let k = left.min(STACK_MAX);
                *g = with_stack(gear_of(id), k);
                left -= k;
            }
        }
    }
    n - left
}

/// How many a slot holds: a material or consumable stack's size, else 1 (0 for an empty slot).
pub const fn stack_count(g: Gear) -> u32 {
    if g == 0 {
        0
    } else if bank_stack(g).is_some() {
        // Only the first page's stackables were ever saved with the size in the top byte.
        let n = if base(g) < 256 && g >> OLD_STACK_SHIFT != 0 { (g >> OLD_STACK_SHIFT) as u32 } else { (g >> STACK_SHIFT) as u32 & 0xFFFF };
        if n == 0 { 1 } else { n }
    } else {
        1
    }
}

/// The same material with a different stack size (0 empties the slot).
pub const fn with_stack(g: Gear, n: u32) -> Gear {
    if n == 0 { 0 } else { gear_of(base(g)) | (g & ((1 << STACK_SHIFT) - 1) & !0xFF) | ((n as Gear) << STACK_SHIFT) }
}

/// Where an item goes when the bank is sorted (smaller first): gear by slot, then keys,
/// potions, tokens and the rest; within a slot by kind, best tier first.
pub fn bank_order(g: Gear) -> (u8, u8, u8, Reverse<u8>, Gear) {
    match item(g) {
        Some(it) => (1, it.slot, it.kind, Reverse(it.tier), g),
        None => (2, 0, 0, Reverse(0), g),
    }
}

/// How many more of material `kind` these slots could hold.
pub fn stack_room(slots: &[Gear], kind: u8) -> u32 {
    slots.iter().map(|&g| if g == 0 { STACK_MAX } else if material_of(g) == Some(kind) { STACK_MAX.saturating_sub(stack_count(g)) } else { 0 }).sum()
}

/// How many of material `kind` these slots hold.
pub fn stack_total(slots: &[Gear], kind: u8) -> u32 {
    slots.iter().filter(|&&g| material_of(g) == Some(kind)).map(|&g| stack_count(g)).sum()
}

/// Put up to `n` of material `kind` into these slots: onto its stacks first, then empty slots.
/// Returns how many went in.
pub fn stack_into(slots: &mut [Gear], kind: u8, n: u32) -> u32 {
    let mut left = n;
    for pass in 0..2 {
        for g in slots.iter_mut() {
            if left == 0 {
                break;
            }
            if pass == 0 && material_of(*g) == Some(kind) {
                let k = left.min(STACK_MAX.saturating_sub(stack_count(*g)));
                *g = with_stack(*g, stack_count(*g) + k);
                left -= k;
            } else if pass == 1 && *g == 0 {
                let k = left.min(STACK_MAX);
                *g = material(kind, k);
                left -= k;
            }
        }
    }
    n - left
}

/// Take up to `n` of material `kind` out of these slots, last slot first. Returns how many.
pub fn stack_out(slots: &mut [Gear], kind: u8, n: u32) -> u32 {
    let mut left = n;
    for g in slots.iter_mut().rev() {
        if left > 0 && material_of(*g) == Some(kind) {
            let k = left.min(stack_count(*g));
            *g = with_stack(*g, stack_count(*g) - k);
            left -= k;
        }
    }
    n - left
}

/// The egg item of a pet rarity (a mystery egg: it hatches any family).
pub const fn egg_item(rarity: u8) -> Gear {
    (EGG_ITEM + rarity) as Gear
}

/// The egg item of a pet rarity and family (`pet::FAMILY_*`), kept in the variant bits as
/// family + 1 (0, every egg from before families: any).
pub const fn egg_item_of(rarity: u8, family: u8) -> Gear {
    egg_item(rarity) | ((family as Gear + 1) & 15) << VARIANT_AT
}

/// An egg item's family (`pet::FAMILY_*`).
pub const fn egg_family(g: Gear) -> u8 {
    let v = (g >> VARIANT_AT & 15) as u8;
    if v == 0 || v as usize > crate::pet::EGG_FAMILIES { crate::pet::FAMILY_ANY } else { v - 1 }
}

impl Item {
    /// The pet rarity of an egg item.
    pub fn egg_rarity(&self) -> Option<u8> {
        (self.slot == TOKEN && self.kind >= 2).then(|| self.kind - 2)
    }
}

/// The item id of a consumable kind (`POTION_NAMES`): 0 health, 1 mana, 2 Fury, 3 Warding;
/// and `RECALL_KIND`, the Potion of Recall.
pub const fn consumable(kind: u8) -> Gear {
    if kind == RECALL_KIND {
        return gear_of(RECALL_POTION);
    }
    (if kind < 2 { HEALTH_POTION + kind } else { FURY_TINCTURE + ((kind - 2) & 1) }) as Gear
}

/// The quick-slot kind of the Potion of Recall, after the four of `POTION_NAMES` (live fix
/// 2026-12-15: it could not be put in a quick slot). It is not a potion by `consumable_of`
/// (the bank and the market do not stack it), only something a quick slot holds.
pub const RECALL_KIND: u8 = 4;
/// How many kinds of consumable a quick slot can hold (`consumable` of each).
pub const QUICK_KINDS: u8 = 5;

/// The kind a quick slot counts this item as, if a quick slot can hold it: a potion or a
/// tincture (`POTION_NAMES`), or the Potion of Recall.
pub fn quick_kind_of(g: Gear) -> Option<u8> {
    match item(g)? {
        Item { slot: POTION, kind, .. } => Some(kind),
        Item { slot: RECALL, .. } => Some(RECALL_KIND),
        _ => None,
    }
}

/// The item id of quick slot `q`'s default consumable.
pub const fn quick_item(q: usize) -> Gear {
    consumable(q as u8)
}

/// The key to a dungeon.
pub const fn key(dungeon: u8) -> Gear {
    if dungeon < KEY_FIRST { (KEY_BASE + dungeon) as Gear } else { gear_of(KEY2_BASE + (dungeon - KEY_FIRST) as Id) }
}

/// A weapon's or ability's kind is its class. Slot 0's were the Priest's Wand and Tome.
pub const WEAPON_KINDS: [&str; 16] = ["Blade", "Sword", "Rifle", "Bow", "Pistol", "Greatsword", "Crossbow", "Baton", "Staff", "Katana", "Dagger", "Wand", "Axe", "Hammer", "Scythe", "Shotgun"];
pub const SWORD: u8 = 1;
pub const RIFLE: u8 = 2;
pub const BOW: u8 = 3;
pub const PISTOL: u8 = 4;
pub const GREATSWORD: u8 = 5;
pub const CROSSBOW: u8 = 6;
pub const STAFF: u8 = 8;
pub const KATANA: u8 = 9;
pub const DAGGER: u8 = 10;
pub const WAND: u8 = 11;
pub const AXE: u8 = 12;
pub const HAMMER: u8 = 13;
pub const SCYTHE: u8 = 14;
pub const SHOTGUN: u8 = 15;
const ABILITY_KINDS: [&str; 21] = ["Relic", "Shield", "Grenade", "Quiver", "Speedloader", "Skull", "Bolt Case", "Riot Shield", "Spellbook", "Shuriken", "Lute", "Cloak", "Tome", "Helm", "Poison", "Orb", "Prism", "Scepter", "Mace", "Sheath", "Charm"];
const ARMOR_KINDS: [&str; 3] = ["Robe", "Plate", "Leather"];
/// Every weapon, ability and armour has a name of its own, by family and tier: the real thing
/// where history has one (a gladius, a Brown Bess, a brigandine), and a name from the lore
/// where it does not. Names only: icons go by `kind_name` and tier, saves by id.
const WEAPON_NAMES: [[&str; 11]; 16] = [
    // Paladin: short holy blades.
    ["Seax", "Gladius", "Spatha", "Falchion", "Messer", "Estoc", "Templar Blade", "Dawnblade", "Sunforged Blade", "Seraph Edge", "Last Dawn"],
    ["Arming Sword", "Broadsword", "Longsword", "Bastard Sword", "Schiavona", "Crusader Sword", "Knightly Longsword", "Vowkeeper", "Runic Longsword", "Starsteel Sword", "Sword of Ages"],
    // Soldier: rifles, each named for exactly the gun its icon shows (tools/make_props.py).
    // T7-T10 names past the real guns are placeholders until Austin names them.
    ["Martini-Henry", "Frontier Repeater", "Steppe Rifle", "Desert Rifle", "Service Carbine", "Bullpup Rifle", "Anti-Materiel Rifle", "Gauss Rifle", "Coilgun", "Pulse Rifle", "Rift Lance"],
    ["Shortbow", "Hunting Bow", "Flatbow", "Recurve Bow", "Composite Bow", "Longbow", "Warbow", "Horizon Bow", "Stormbow", "Moonbow", "Bow of the First Hunt"],
    // Gunslinger: handguns, oldest to newest, each named for the gun its icon shows.
    ["Flintlock Pistol", "Top-Break Revolver", "Broomhandle Pistol", "Toggle Pistol", "Service Pistol", "Magnum Revolver", "Hand Cannon", "Polymer Pistol", "Needle Pistol", "Plasma Pistol", "Rift Revolver"],
    ["Greatsword", "Claymore", "Montante", "Flamberge", "Zweihander", "Executioner's Sword", "Doomblade", "Gravecleaver", "Soulreaver", "Abyssal Greatsword", "Endbringer"],
    ["Hand Crossbow", "Stirrup Crossbow", "Goat's-Foot Crossbow", "Repeating Crossbow", "Cranequin Crossbow", "Windlass Crossbow", "Siege Arbalest", "Starbolt Arbalest", "Stormbolt Arbalest", "Voidbolt Arbalest", "Arbalest of Ruin"],
    ["Truncheon", "Billy Club", "Nightstick", "Side-Handle Baton", "Telescopic Baton", "Stun Baton", "Shock Baton", "Peacebreaker", "Arc Baton", "Ion Baton", "Warden's Rod"],
    // Staff, Katana, Dagger: the names staged in Austin's item viewer (placeholders until his).
    ["Apprentice Staff", "Oak Staff", "Ashwood Staff", "Emberwood Staff", "Frostwood Staff", "Stormcaller Staff", "Archmage Staff", "Voidstaff", "Starfire Staff", "Riftstaff", "Staff of Eternity"],
    ["Wakizashi", "Tachi", "Uchigatana", "Nodachi", "Steel Katana", "Moonlit Katana", "Shadow Katana", "Ember Katana", "Storm Katana", "Void Katana", "Last Breath"],
    ["Shiv", "Stiletto", "Dirk", "Rondel", "Kris", "Assassin's Blade", "Nightfang", "Venom Fang", "Shadow Fang", "Emerald Fang", "Crimson Fang"],
    // Wand and the abilities below it: Claude's placeholder names until Austin's.
    ["Twig Wand", "Willow Wand", "Bone Wand", "Ember Wand", "Frost Wand", "Storm Wand", "Wand of Dusk", "Wand of the Deep", "Starcaller Wand", "Riftwand", "Wand of First Light"],
    // Axe, Hammer, Scythe, Shotgun (2026-12-14): Claude's placeholder names until Austin's.
    ["Hatchet", "Bearded Axe", "Francisca", "Battle Axe", "Dane Axe", "Bardiche", "Headsman's Axe", "Stormcleaver", "Emberfall Axe", "Riftcleaver", "Sundering Edge"],
    ["Mallet", "Flanged Mace", "Morning Star", "War Hammer", "Lucerne Hammer", "Maul", "Templar's Maul", "Thunderhead", "Starfall Hammer", "Rift Maul", "Hammer of the Last Oath"],
    ["Sickle", "Grain Scythe", "War Scythe", "Reaping Hook", "Gravedigger's Scythe", "Mourner's Scythe", "Soulreaper", "Pale Harvest", "Scythe of Dusk", "Rift Scythe", "The Final Harvest"],
    ["Blunderbuss", "Coach Gun", "Trench Gun", "Pump Shotgun", "Riot Shotgun", "Combat Shotgun", "Auto Shotgun", "Slug Cannon", "Scattercoil", "Pulse Scattergun", "Rift Breaker"],
];
const ABILITY_NAMES: [[&str; 9]; 21] = [
    ["Rosary", "Pilgrim's Ampulla", "Phial of Holy Water", "Reliquary", "Saint's Bone", "Gilded Icon", "Monstrance", "Shard of the First Light", "Heart of Dawn"],
    ["Buckler", "Targe", "Steel Buckler", "Heater Shield", "Kite Shield", "Round Shield", "Templars Shield", "Dragonscale Shield", "Shield of Aegis"],
    ["Clay Grenade", "Black-Powder Bomb", "Stick Grenade", "Mills Bomb", "Pineapple Grenade", "Frag Grenade", "Thermite Grenade", "Rift Charge", "Plasma Charge"],
    ["Hip Quiver", "Back Quiver", "Quiver of Bodkins", "Quiver of Broadheads", "Scythian Gorytos", "Mongol Quiver", "Quiver of Fire Arrows", "Quiver of Starlight", "Quiver of the Comet"],
    ["Paper Cartridges", "Cartridge Box", "Bandolier", "Speed Strip", "Moon Clip", "Speedloader", "Gunfighter's Rig", "Dead Man's Hand", "Gambler's Fortune"],
    ["Unholy Blessing", "Toxic Blessing", "Kapala Blessing", "Fortunate Blessing", "Crystal Blessing", "Plague Curse", "Curse of the Lich King", "Curse of the Fallen King", "Eternal Compass"],
    ["Bolt Pouch", "Quarrel Case", "Case of Bodkin Quarrels", "Case of Broadhead Quarrels", "Case of Fire Quarrels", "Case of Barbed Quarrels", "Case of Siege Bolts", "Case of Starbolts", "Case of Voidbolts"],
    ["Wicker Shield", "Plywood Shield", "Steel Riot Shield", "Polycarbonate Shield", "Ballistic Shield", "Shock Shield", "Bulwark Shield", "Last Line", "Aegis Barricade"],
    ["Primer", "Book of Sparks", "Tome of Frost", "Grimoire of Stars", "Codex of Thorns", "Tome of Flames", "Arcane Codex", "Book of the Inferno", "Grimoire of the Void"],
    ["Iron Star", "Steel Star", "Throwing Star", "Razor Star", "Ember Star", "Flame Star", "Phoenix Star", "Jade Star", "Ruin Star"],
    ["Old Lute", "Travel Lute", "Minstrel's Lute", "Court Lute", "Troubadour's Lute", "Fiddle", "War Fiddle", "Golden Lyre", "Lyre of the Tides"],
    ["Tattered Cloak", "Wool Cloak", "Thief's Cloak", "Dusk Cloak", "Shadow Cloak", "Nightweave Cloak", "Phantom Cloak", "Cloak of the Veil", "Cloak of the Void"],
    ["Prayer Book", "Hymnal", "Tome of Mending", "Tome of Mercy", "Tome of Light", "Tome of Renewal", "Tome of Grace", "Tome of Miracles", "Tome of the Dawn"],
    ["Leather Cap", "Iron Helm", "Horned Helm", "Steel Helm", "Crested Helm", "Chieftain's Helm", "Helm of Fury", "Helm of the Juggernaut", "Helm of the Conqueror"],
    ["Nettle Extract", "Spider Venom", "Nightshade", "Viper Venom", "Black Lotus", "Wyvern Bile", "Basilisk Venom", "Plaguebrew", "Baneblood"],
    ["Glass Orb", "Quartz Orb", "Moonstone Orb", "Seer's Orb", "Orb of Mists", "Orb of Echoes", "Orb of Binding", "Orb of the Far Plane", "Orb of Conflict"],
    ["Cracked Prism", "Clear Prism", "Trick Prism", "Mirror Prism", "Prism of Lies", "Prism of Shadows", "Prism of Phantoms", "Prism of Figments", "Prism of Apparitions"],
    ["Copper Scepter", "Bronze Scepter", "Storm Scepter", "Scepter of Sparks", "Scepter of Thunder", "Scepter of Skies", "Scepter of Tempests", "Scepter of Fulmination", "Scepter of Storms"],
    ["Bone Mace", "Iron Mace", "Caller's Mace", "Mace of Spirits", "Mace of the Pack", "Mace of the Horde", "Mace of Binding", "Mace of the Legion", "Mace of the Depths"],
    ["Worn Sheath", "Lacquered Sheath", "Iron Sheath", "Dueling Sheath", "Sheath of Wind", "Sheath of the Moon", "Sheath of Storms", "Sheath of the Dragon", "Sheath of the Last Cut"],
    ["Feather Charm", "Fang Charm", "Antler Charm", "Bark Charm", "Charm of Moss", "Charm of the Pack", "Charm of the Grove", "Charm of the Wilds", "Charm of the Old Forest"],
];
const ARMOR_NAMES: [[&str; 11]; 3] = [
    ["Cassock", "Monk's Habit", "Vestments", "Chasuble", "Cope", "Magister's Robe", "Archon's Robe", "Robe of the Veil", "Starwoven Robe", "Robe of the Rift", "Robe of Eternity"],
    ["Mail Hauberk", "Brigandine", "Coat of Plates", "Lamellar", "Plate Harness", "Gothic Plate", "Milanese Plate", "Maximilian Plate", "Runic Plate", "Starsteel Plate", "Plate of the Ages"],
    ["Leather Jerkin", "Buff Coat", "Cuir Bouilli", "Studded Leather", "Duster", "Flak Jacket", "Kevlar Vest", "Plate Carrier", "Exo Rig", "Nano Weave", "Phase Suit"],
];
const RING_WORDS: [&str; 6] = ["Bronze", "Silver", "Gold", "Signet", "Platinum", "Mythril"];
pub const POTION_NAMES: [&str; 4] = ["Health Potion", "Mana Potion", "Tincture of Fury", "Tincture of Warding"];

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
    /// A smaller flat bonus to two stats (the value is in the first stat's units).
    Dual(usize, usize),
    /// A larger bonus to the second stat for a smaller loss to the first.
    Tradeoff(usize, usize),
    /// This percent more of a stat's bonus from worn gear.
    Relative(usize),
    /// This percent of the first stat's gear bonus becomes the second stat.
    Convert(usize, usize),
    /// Abilities scale as if their stat (Wisdom) were this percent higher.
    StatMod,
    /// Health a second, flat.
    RegenHp,
    /// Mana a second, flat.
    RegenMp,
    /// Experience, percent more.
    Xp,
    /// Loot drop rate (gear and potions from kills), percent more.
    Loot,
    /// Chance in percent that a weapon hit gives the enemy this status (`status::*`).
    Inflict(u8),
    /// Using the ability gives you this status for this many seconds.
    OnAbility(u8),
    /// A kill gives you this status for this many seconds.
    OnKill(u8),
    /// A hit that hurts gives you this status for this many seconds, at most once every
    /// `WHEN_HIT_REST_SECS`.
    WhenHit(u8),
    /// A kill heals this percent of maximum health.
    KillHeal,
    /// Several effects at fixed strength: a unique's big swing or an awakened item's
    /// signature (see `COMPOSITES`).
    Composite(u8),
}

/// Which enchantments may share an item (RotMG's labels): at most one of each of these
/// categories; any number of `Other`, though never the same enchantment twice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cat {
    None,
    /// A flat bonus to one stat.
    Single,
    /// Two stats, or a tradeoff between two.
    Pair,
    /// Weapon damage or rate of fire.
    Weapon,
    /// Purple: strong, with a cost. Legendary and Divine only.
    Unique,
    /// A Divine weapon's signature, in its fourth slot.
    Awakened,
    Other,
}

pub struct Enchant {
    pub name: &'static str,
    pub effect: Effect,
    pub values: [i16; 4],
    /// Which worn slots can roll it: bit 1 << WEAPON etc.
    pub slots: u8,
    pub cat: Cat,
}

impl Enchant {
    /// Unique or awakened: one per item, named on the item, shown in purple.
    pub const fn unique(&self) -> bool {
        matches!(self.cat, Cat::Unique | Cat::Awakened)
    }
}

const W: u8 = 1 << WEAPON;
const AB: u8 = 1 << ABILITY;
const AR: u8 = 1 << ARMOR;
const R: u8 = 1 << RING;

/// How many points of a stat one "unit" of an enchantment is: health and mana come in tens,
/// Defence in twos, the rest in ones.
pub const fn stat_unit(s: usize) -> i32 {
    match s {
        HP | MP => 10,
        DEF => 2,
        _ => 1,
    }
}

use crate::status::{ARMORED, ARMOR_BROKEN, BERSERK, CURSED, DAMAGING, ENERGIZED, EXPOSED, HEALING, INSPIRED, SLOWED, SPEEDY, WEAK};

const fn e(name: &'static str, effect: Effect, values: [i16; 4], slots: u8, cat: Cat) -> Enchant {
    Enchant { name, effect, values, slots, cat }
}
use Effect::*;
const UNITS: [i16; 4] = [1, 2, 3, 4];
const SMALL: [i16; 4] = [1, 1, 2, 3];
const PCT: [i16; 4] = [10, 15, 20, 25];

/// Every enchantment, by kind number. Kind 0 is "none". Never renumber: saves hold these.
/// Seconds between two `Effect::WhenHit` triggers on one character.
pub const WHEN_HIT_REST_SECS: u32 = 10;

pub const ENCHANTS: [Enchant; 85] = [
    e("", Damage, [0; 4], 0, Cat::None),
    // 1-23: the first set.
    e("Sharp", Damage, [5, 10, 15, 20], W, Cat::Weapon),
    e("Swift", FireRate, [5, 10, 15, 20], W, Cat::Weapon),
    e("Farshot", Range, [10, 20, 30, 40], W, Cat::Other),
    e("Keen", Crit, [5, 10, 15, 20], W | R, Cat::Other),
    e("Vampiric", LifeSteal, [2, 4, 6, 8], W | R, Cat::Other),
    e("Siphoning", ManaLeech, [1, 2, 3, 4], W | AB, Cat::Other),
    e("Concussive", Stun, [4, 7, 10, 13], W, Cat::Other),
    e("Executioner's", Execute, [20, 35, 50, 65], W, Cat::Other),
    e("Slayer's", Slayer, [10, 20, 30, 40], W | R, Cat::Other),
    e("Twin", Twin, [1; 4], W, Cat::Unique),
    e("Piercing", Pierce, [1; 4], W, Cat::Unique),
    e("Mighty", Stat(ATT), UNITS, W | R, Cat::Single),
    e("Nimble", Stat(DEX), UNITS, W | R, Cat::Single),
    e("Wise", Stat(WIS), UNITS, W | AB | R, Cat::Single),
    e("Guarded", Stat(DEF), [2, 4, 6, 8], AB | AR | R, Cat::Single),
    e("Hale", Stat(HP), [10, 20, 30, 40], AR | R, Cat::Single),
    e("Arcane", Stat(MP), [10, 20, 30, 40], AB | R, Cat::Single),
    e("Fleet", Stat(SPD), UNITS, AR | R, Cat::Single),
    e("Vital", Stat(VIT), UNITS, AR | R, Cat::Single),
    e("Potent", Potency, [8, 16, 24, 32], AB, Cat::Other),
    e("Thrifty", Thrift, [5, 10, 15, 20], AB, Cat::Other),
    e("Hasted", Haste, [5, 10, 15, 20], AB, Cat::Other),
    e("Undying", SecondWind, [15, 20, 25, 30], AR, Cat::Unique),
    // 24-31: two stats at once, smaller.
    e("Duelist's", Dual(ATT, DEX), SMALL, W | R, Cat::Pair),
    e("Bulwark", Dual(HP, DEF), SMALL, AR | R, Cat::Pair),
    e("Sage's", Dual(MP, WIS), SMALL, AB | R, Cat::Pair),
    e("Skirmisher's", Dual(SPD, DEX), SMALL, AR | R, Cat::Pair),
    e("Hardy", Dual(HP, VIT), SMALL, AR | R, Cat::Pair),
    e("Raider's", Dual(ATT, SPD), SMALL, W | R, Cat::Pair),
    e("Warden's", Dual(DEF, VIT), SMALL, AB | AR, Cat::Pair),
    e("Zealot's", Dual(ATT, WIS), SMALL, AB | R, Cat::Pair),
    // 32-37: tradeoffs (count as two-stat).
    e("Reckless", Tradeoff(DEF, ATT), [2, 3, 4, 6], W | R, Cat::Pair),
    e("Frenzied", Tradeoff(VIT, DEX), [2, 3, 4, 6], W | R, Cat::Pair),
    e("Stalwart", Tradeoff(SPD, DEF), [2, 3, 4, 6], AR, Cat::Pair),
    e("Unburdened", Tradeoff(DEF, SPD), [2, 3, 4, 6], AR | R, Cat::Pair),
    e("Ascetic", Tradeoff(HP, WIS), [2, 3, 4, 6], AB | R, Cat::Pair),
    e("Bloodthirsty", Tradeoff(WIS, VIT), [2, 3, 4, 6], AR | R, Cat::Pair),
    // 38-45: more of what your gear already gives.
    e("Honed", Relative(ATT), PCT, W | R, Cat::Other),
    e("Fortified", Relative(DEF), PCT, AR | R, Cat::Other),
    e("Quickened", Relative(DEX), PCT, W | R, Cat::Other),
    e("Enduring", Relative(VIT), PCT, AR | R, Cat::Other),
    e("Enlightened", Relative(WIS), PCT, AB | R, Cat::Other),
    e("Windswept", Relative(SPD), PCT, AR | R, Cat::Other),
    e("Robust", Relative(HP), PCT, AR | R, Cat::Other),
    e("Deep", Relative(MP), PCT, AB | R, Cat::Other),
    // 46-49: one stat's gear bonus turned into another.
    e("Ironblood", Convert(DEF, ATT), PCT, AR | R, Cat::Other),
    e("Lifeweave", Convert(HP, MP), PCT, AR | R, Cat::Other),
    e("Restless", Convert(VIT, WIS), PCT, AR | R, Cat::Other),
    e("Windborne", Convert(SPD, DEX), PCT, AR | R, Cat::Other),
    // 50-54: ability scaling, regeneration, rewards.
    e("Attuned", StatMod, [5, 10, 15, 20], AB | R, Cat::Other),
    e("Regenerating", RegenHp, [2, 4, 6, 8], AR | R, Cat::Other),
    e("Channeling", RegenMp, [1, 2, 3, 4], AB | R, Cat::Other),
    e("Scholar's", Xp, [5, 10, 15, 20], AR | R, Cat::Other),
    // Austin (2026-12-13): at most 10% loot a piece, on any slot.
    e("Fortunate", Loot, [3, 5, 8, LOOT_ENCHANT_MAX], W | AB | AR | R, Cat::Other),
    // 55-59: procs.
    e("Rending", Inflict(ARMOR_BROKEN), [4, 6, 8, 10], W, Cat::Other),
    e("Crippling", Inflict(SLOWED), [4, 6, 8, 10], W, Cat::Other),
    e("Hexing", Inflict(CURSED), [4, 6, 8, 10], W, Cat::Other),
    e("Rallying", OnAbility(BERSERK), [2, 3, 4, 5], AB, Cat::Other),
    e("Bracing", OnAbility(ARMORED), [2, 3, 4, 5], AB, Cat::Other),
    // 60-63: more uniques, big swings.
    e("Juggernaut", Composite(0), [1; 4], AR, Cat::Unique),
    e("Glass Cannon", Composite(1), [1; 4], W, Cat::Unique),
    e("Bloodpact", Composite(2), [1; 4], R, Cat::Unique),
    e("Overcharged", Composite(3), [1; 4], AB, Cat::Unique),
    // 64-71: awakened signatures, one per weapon family (Divine weapons only).
    e("Dawnbreak", Composite(4), [1; 4], 0, Cat::Awakened),
    e("Oathbound", Composite(5), [1; 4], 0, Cat::Awakened),
    e("Full Auto", Composite(6), [1; 4], 0, Cat::Awakened),
    e("Hail of Arrows", Composite(7), [1; 4], 0, Cat::Awakened),
    e("Dead Eye", Composite(8), [1; 4], 0, Cat::Awakened),
    e("Soul Harvest", Composite(9), [1; 4], 0, Cat::Awakened),
    e("Skewer", Composite(10), [1; 4], 0, Cat::Awakened),
    e("Crowd Control", Composite(11), [1; 4], 0, Cat::Awakened),
    // 72-79: kept for the awakened signatures of weapon families 8-15 (`AWAKENED_BASE` +
    // family), which have none yet: blank, as they read before the table grew.
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    e("", Damage, [0; 4], 0, Cat::None),
    // 80-84: triggers on a kill and on a hit taken (protocol 82).
    e("Bloodlust", OnKill(BERSERK), [2, 3, 4, 5], W, Cat::Other),
    e("Fleetfoot", OnKill(SPEEDY), [2, 3, 4, 5], AR | R, Cat::Other),
    e("Ironhide", WhenHit(ARMORED), [1, 2, 2, 3], AR, Cat::Other),
    e("Vengeful", WhenHit(DAMAGING), [2, 3, 4, 5], R, Cat::Other),
    e("Reaping", KillHeal, [1, 2, 3, 4], W | R, Cat::Other),
];

/// The awakened enchantment of each weapon family: kind 64 + family.
pub const AWAKENED_BASE: u8 = 64;

/// What each composite enchantment adds up to: (effect, value).
pub const COMPOSITES: [&[(Effect, i16)]; 12] = [
    &[(Stat(DEF), 14), (Stat(SPD), -4)],
    &[(Damage, 30), (Stat(DEF), -10)],
    &[(LifeSteal, 8), (Stat(HP), -40)],
    &[(Potency, 40), (Thrift, -25)],
    // Paladin's blade: holy light that passes through and mends.
    &[(Pierce, 1), (LifeSteal, 5), (Inflict(WEAK), 10)],
    // Knight's sword: a sworn blow that staggers.
    &[(Stun, 15), (Damage, 10)],
    // Soldier's rifle.
    &[(FireRate, 25), (Inflict(EXPOSED), 10)],
    // Archer's bow.
    &[(Twin, 1), (Range, 20)],
    // Gunslinger's revolver.
    &[(Crit, 20), (Execute, 40)],
    // Death Knight's greatsword.
    &[(ManaLeech, 6), (LifeSteal, 6), (Inflict(CURSED), 10)],
    // Hunter's crossbow.
    &[(Pierce, 1), (Slayer, 25), (Inflict(ARMOR_BROKEN), 10)],
    // Riot Officer's baton.
    &[(Stun, 25), (Inflict(SLOWED), 15)],
];

/// Statuses the ability enchantments and tinctures may give are all positive; these are the
/// ones `Inflict` may put on an enemy, and for how long (tenths of a second).
pub const fn inflict_secs_x10(status: u8) -> u32 {
    match status {
        SLOWED => 20,
        _ => 30,
    }
}

// Keep the imports of statuses used only by data honest.
const _: [u8; 4] = [DAMAGING, ENERGIZED, HEALING, SPEEDY + INSPIRED];

/// The ticks Second Wind rests after it fires.
pub const SECOND_WIND_REST: u16 = 20 * crate::class::TICK_HZ as u16;

const GRADE_WORDS: [&str; 4] = ["I", "II", "III", "IV"];

/// One enchantment on an item: its kind (an index into `ENCHANTS`) and grade, 1 to 4.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Ench {
    pub kind: u8,
    pub grade: u8,
}

/// One effect in words, for a tooltip.
fn effect_words(effect: Effect, v: i32) -> String {
    let sign = |v: i32| if v < 0 { format!("{v}") } else { format!("+{v}") };
    let st = |s: usize| STAT_NAMES[s];
    match effect {
        Damage => format!("{}% damage", sign(v)),
        FireRate => format!("{}% rate of fire", sign(v)),
        Range => format!("{}% range", sign(v)),
        Crit => format!("{v}% chance of a double-damage hit"),
        LifeSteal => format!("Heals {v}% of damage dealt"),
        ManaLeech => format!("+{v} MP per hit"),
        Stun => format!("{v}% chance to stun for 1 s"),
        Execute => format!("+{v}% damage to enemies under 30% health"),
        Slayer => format!("+{v}% damage to bosses"),
        Twin => "Fires one more projectile".to_string(),
        Pierce => "Shots pass through enemies".to_string(),
        Stat(s) => format!("{} {}", sign(v), st(s)),
        Potency => format!("{}% ability power", sign(v)),
        Thrift if v < 0 => format!("+{}% ability mana cost", -v),
        Thrift => format!("-{v}% ability mana cost"),
        Haste => format!("-{v}% ability cooldown"),
        SecondWind => format!("Under 30% health: heal {v}% (rests 20 s)"),
        Dual(a, b) => format!("+{} {}, +{} {}", v * stat_unit(a), st(a), v * stat_unit(b), st(b)),
        Tradeoff(a, b) => format!("+{} {}, -{} {}", v * stat_unit(b), st(b), (v + 1) / 2 * stat_unit(a), st(a)),
        Relative(s) => format!("+{v}% of your gear's {}", st(s)),
        Convert(a, b) => format!("{v}% of your gear's {} becomes {}", st(a), st(b)),
        StatMod => format!("Abilities scale as if WIS were {v}% higher"),
        RegenHp => format!("+{v} HP a second"),
        RegenMp => format!("+{v} MP a second"),
        Xp => format!("+{v}% experience"),
        Loot => format!("+{v}% loot drop rate"),
        Inflict(s) => format!("{v}% chance a hit makes an enemy {} ({} s)", crate::status::NAMES[s as usize], inflict_secs_x10(s) / 10),
        OnAbility(s) => format!("Your ability makes you {} for {v} s", crate::status::NAMES[s as usize]),
        OnKill(s) => format!("A kill makes you {} for {v} s", crate::status::NAMES[s as usize]),
        WhenHit(s) => format!("A hit taken makes you {} for {v} s (every {WHEN_HIT_REST_SECS} s)", crate::status::NAMES[s as usize]),
        KillHeal => format!("A kill heals {v}% of your health"),
        Composite(i) => COMPOSITES[i as usize % COMPOSITES.len()].iter().map(|&(e, v)| effect_words(e, v as i32)).collect::<Vec<_>>().join("; "),
    }
}

impl Ench {
    pub fn def(&self) -> &'static Enchant {
        &ENCHANTS[self.kind as usize % ENCHANTS.len()]
    }

    pub fn value(&self) -> i32 {
        self.def().values[(self.grade.clamp(1, 4) - 1) as usize] as i32
    }

    /// Each effect it has and its strength: one, or a composite's several.
    pub fn effects(&self) -> impl Iterator<Item = (Effect, i32)> {
        let (one, many): (Option<(Effect, i32)>, &'static [(Effect, i16)]) = match self.def().effect {
            Composite(i) => (None, COMPOSITES[i as usize % COMPOSITES.len()]),
            e => (Some((e, self.value())), &[]),
        };
        one.into_iter().chain(many.iter().map(|&(e, v)| (e, v as i32)))
    }

    /// "Sharp II: +10% damage", for a tooltip.
    pub fn describe(&self) -> String {
        let what = effect_words(self.def().effect, self.value());
        match self.def().cat {
            Cat::Unique => format!("{} (unique): {what}", self.def().name),
            Cat::Awakened => format!("{} (awakened): {what}", self.def().name),
            _ => format!("{} {}: {what}", self.def().name, GRADE_WORDS[(self.grade.clamp(1, 4) - 1) as usize]),
        }
    }
}

/// An item's rarity and enchantments.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Mods {
    pub rarity: u8,
    pub ench: [Ench; MAX_ENCHANTS],
    /// A weapon's variant (`WEAPON_VARIANTS`): 0 the standard gun, 1 and up another gun of
    /// the same kind and tier, with its own name, picture and projectile. Stats are the same.
    /// On an ability item, its style (`class::ABILITY_STYLES`): 0 standard, 1-3 another effect.
    pub variant: u8,
    /// The tier byte (`EXT_AT`): tiers past the id's own, or an Untiered item's number.
    pub ext: u8,
}

/// Where a weapon's variant sits in a `Gear` (four bits).
const VARIANT_AT: u32 = 52;

/// The item with its rarity and enchantments wiped: its base id and weapon variant only.
pub const fn plain_gear(g: Gear) -> Gear {
    gear_of(base(g)) | (g & (0xF << VARIANT_AT)) | (g & EXT_MASK)
}

/// Other guns of the same kind and tier, RotMG-style reskins: (family, tier, name, icon key).
/// A variant is its index here within its family, plus one. Never reorder a family's entries.
pub const WEAPON_VARIANTS: [(u8, u8, &str, &str); 8] = [
    (2, 1, "Infantry Rifle", "Rifle/v1"),
    (2, 3, "Clarion Rifle", "Rifle/v2"),
    (2, 4, "Strike Rifle", "Rifle/v3"),
    (2, 5, "Marksman Rifle", "Rifle/v4"),
    (2, 6, "Longshot", "Rifle/v5"),
    (4, 0, "Flare Gun", "Pistol/v1"),
    (4, 4, "Machine Pistol", "Pistol/v2"),
    (4, 6, "Hand Cannon Mk II", "Pistol/v3"),
];
/// One weapon drop in this many is a variant, where its family has one at that tier.
pub const VARIANT_ODDS: u32 = 8;

/// A family's variant number `v` (1 and up): its entry in `WEAPON_VARIANTS`.
pub fn variant_def(family: u8, v: u8) -> Option<&'static (u8, u8, &'static str, &'static str)> {
    if v == 0 {
        return None;
    }
    WEAPON_VARIANTS.iter().filter(|e| e.0 == family).nth(v as usize - 1)
}

/// The variants a family has at a tier, as variant numbers.
pub fn variants_at(family: u8, tier: u8) -> impl Iterator<Item = u8> {
    WEAPON_VARIANTS.iter().filter(move |e| e.0 == family).enumerate().filter(move |(_, e)| e.1 == tier).map(|(i, _)| i as u8 + 1)
}

impl Mods {
    pub fn unpack(g: Gear) -> Mods {
        let mut m = Mods { rarity: ((g >> 8 & 3) | (g >> 32 & 1) << 2) as u8, ench: [Ench::default(); MAX_ENCHANTS], variant: (g >> VARIANT_AT & 15) as u8, ext: (g >> EXT_AT & 0x1F) as u8 };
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
        g | ((self.variant & 15) as Gear) << VARIANT_AT | (self.ext as Gear & 0x1F) << EXT_AT
    }

    pub fn iter(&self) -> impl Iterator<Item = &Ench> {
        self.ench.iter().filter(|e| e.kind != 0)
    }

    /// Every effect of every enchantment, composites spread out.
    pub fn effects(&self) -> impl Iterator<Item = (Effect, i32)> + '_ {
        self.iter().flat_map(|e| e.effects())
    }

    /// The summed value of every enchantment with this effect.
    pub fn sum(&self, effect: Effect) -> i32 {
        self.effects().filter(|&(e, _)| e == effect).map(|(_, v)| v).sum()
    }

    pub fn has(&self, effect: Effect) -> bool {
        self.effects().any(|(e, _)| e == effect)
    }
}

/// The base id of what is in a slot.
#[inline]
pub const fn base(g: Gear) -> Id {
    let lo = g as u8;
    if page0_only(lo) { lo as Id } else { lo as Id | ((g >> PAGE_AT) as Id & 7) << 8 }
}

/// The low byte of a page-0 id, or 0 for an id on a later page: for the old id ranges.
const fn base0(g: Gear) -> u8 {
    let id = base(g);
    if id < 256 { id as u8 } else { 0 }
}

/// The same rarity and enchantments on another base: what the Smith does to a weapon.
pub const fn with_base(g: Gear, base: Gear) -> Gear {
    (g & !(ID_MASK | EXT_MASK)) | (base & (ID_MASK | EXT_MASK))
}

/// The best grade an item of this tier can hold: I at tier 0, IV from tier 5.
pub const fn max_grade(tier: u8) -> u8 {
    let g = 1 + (tier + 1) / 2;
    if g > 4 { 4 } else { g }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item {
    /// The base id.
    pub id: Id,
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

/// The weapon family each class was built around (an index into `WEAPON_KINDS`): what it
/// starts with, and the family whose fire pattern is the class's own (`class::wielded`).
/// The old Blade family drops no more; saved blades load as the sword of their tier (`item`).
pub const WEAPON_FAMILY: [u8; CLASS_COUNT] = [5, 1, 2, 3, 4, 5, 6, 7, 8, 9, 3, 10, 11, 1, 10, 8, 8, 10, 11, 11, 9, 11];
/// The other weapon families a class may wield (Austin's approved table, 2026-12-14). In a
/// class's hands they fire the family's own way (`class::FAMILY_WEAPONS`), so the weapon
/// changes how the class plays. Rogue + Crossbow and Assassin + Katana are his "test, don't
/// force" pairs: in, and marked in docs/gameplay.md as on trial.
pub const WEAPON_ALSO: [&[u8]; CLASS_COUNT] = [
    &[SWORD, HAMMER],       // Paladin
    &[HAMMER],              // Knight
    &[SHOTGUN],             // Soldier
    &[CROSSBOW],            // Archer
    &[RIFLE, SHOTGUN],      // Sheriff
    &[SCYTHE, SWORD],       // Death Knight
    &[],                    // Hunter (retired)
    &[],                    // Riot Officer (retired)
    &[WAND],                // Wizard
    &[DAGGER],              // Ninja
    &[CROSSBOW],            // Bard
    &[CROSSBOW],            // Rogue
    &[STAFF],               // Priest
    &[AXE, GREATSWORD],     // Warrior
    &[KATANA],              // Assassin
    &[SCYTHE],              // Necromancer
    &[WAND],                // Mage
    &[WAND],                // Witch
    &[STAFF],               // Sorcerer
    &[STAFF],               // Summoner
    &[GREATSWORD],          // Samurai
    &[STAFF],               // Druid
];
/// Alternative families drop from this tier on (Austin: from T2-T3, not mid game).
pub const ALSO_FROM_TIER: u8 = 2;
/// One weapon drop in this many, for a class with alternatives, is one of them.
pub const ALSO_ODDS: u32 = 3;

/// May this class wield this weapon family?
pub fn wields(class: u8, family: u8) -> bool {
    let c = class as usize % CLASS_COUNT;
    WEAPON_FAMILY[c] == family || WEAPON_ALSO[c].contains(&family)
}

/// Every weapon family a class may wield, its own first.
pub fn weapon_families(class: u8) -> Vec<u8> {
    let c = class as usize % CLASS_COUNT;
    std::iter::once(WEAPON_FAMILY[c]).chain(WEAPON_ALSO[c].iter().copied()).collect()
}

/// The weapon of a family at a tier.
pub const fn weapon_in(family: u8, tier: u8) -> Gear {
    let (t, ext) = tier_parts(if tier > MAX_TIER { MAX_TIER } else { tier }, ID_TOP);
    gear_of(weapon_id(family, t)) | ext
}

/// A weapon drop for a class: its own family, or from `ALSO_FROM_TIER` up now and then one
/// of its alternatives.
pub fn weapon_drop(class: u8, tier: u8, r: u64) -> Gear {
    let also = WEAPON_ALSO[class as usize % CLASS_COUNT];
    if tier >= ALSO_FROM_TIER && !also.is_empty() && below(mix(r ^ 0xA150), ALSO_ODDS) == 0 {
        return weapon_in(also[below(mix(r ^ 0xA151), also.len() as u32) as usize], tier);
    }
    weapon(class, tier)
}

/// Which ability family each class uses (an index into `ABILITY_KINDS`).
pub const ABILITY_FAMILY: [u8; CLASS_COUNT] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 5, 15, 16, 17, 18, 19, 20];
/// Which armour each class wears (an index into `ARMOR_KINDS`): Paladins, Knights, Death
/// Knights and Riot Officers wear plate; the rest leather. (Robes were the Priest's; old ones
/// still exist and wait for a caster class.)
pub const ARMOR_FAMILY: [u8; CLASS_COUNT] = [1, 1, 2, 2, 2, 1, 2, 1, 0, 2, 0, 2, 0, 1, 2, 0, 0, 2, 0, 0, 1, 2];

/// Split a tier into the id's tier and the tier byte: T7-T10 are the T6 id plus 1-4.
const fn tier_parts(tier: u8, top: u8) -> (u8, Gear) {
    if tier > top { (top, ((tier - top) as Gear) << EXT_AT) } else { (tier, 0) }
}

/// The id of weapon family `k` at id tier `t` (0-7).
const fn weapon_id(k: u8, t: u8) -> Id {
    if k < 4 {
        (WEAPON_BASE + k * 8 + t) as Id
    } else if k < 8 {
        (CLASS2_BASE + (k - 4) * 16 + t) as Id
    } else if k < 12 {
        FAMILY3_BASE + (k as Id - 8) * 16 + t as Id
    } else {
        WEAPON5_BASE + (k as Id - 12) * 8 + t as Id
    }
}

/// Weapon families 12 and up (2026-12-14: Axe, Hammer, Scythe, Shotgun) have no ability
/// half: eight ids each from here (0x1A0-0x1BF).
const WEAPON5_BASE: Id = 0x1A0;
const WEAPON5_END: Id = WEAPON5_BASE + 4 * 8;

const fn ability_id(k: u8, t: u8) -> Id {
    if k < 4 {
        (ABILITY_BASE + k * 8 + t) as Id
    } else if k < 8 {
        (CLASS2_BASE + (k - 4) * 16 + 8 + t) as Id
    } else if k < 12 {
        FAMILY3_BASE + (k as Id - 8) * 16 + 8 + t as Id
    } else {
        ABILITY4[(k as usize - 12) % ABILITY4.len()] + t as Id
    }
}

/// Ability families 12 and up (2026-12-13: Tome to Charm) have no weapon half: eight ids
/// each, at these starts, which step round the low bytes the first stackables own
/// (`page0_only`: 0x8C, 0x8D, 0xCF, 0xD0, 0xD7-0xD9, 0xFA).
const ABILITY4: [Id; 9] = [0x150, 0x158, 0x160, 0x168, 0x170, 0x178, 0x180, 0x190, 0x198];

/// Weapon and ability families 8 and up (2026-12-13: Staff, Katana, Dagger; Spellbook,
/// Shuriken, Lute, Cloak), on the second page of ids: sixteen ids a family number, eight
/// weapon tiers then eight ability tiers, as `CLASS2_BASE` is laid out.
const FAMILY3_BASE: Id = 0x110;
const FAMILY3_END: Id = FAMILY3_BASE + 4 * 16;
const ABILITY4_END: Id = 0x1A0;

pub const fn weapon(class: u8, tier: u8) -> Gear {
    let (t, ext) = tier_parts(if tier > MAX_TIER { MAX_TIER } else { tier }, ID_TOP);
    gear_of(weapon_id(WEAPON_FAMILY[class as usize % CLASS_COUNT], t)) | ext
}

pub const fn ability(class: u8, tier: u8) -> Gear {
    let (t, ext) = tier_parts(if tier > ABILITY_MAX_TIER { ABILITY_MAX_TIER } else { tier }, ID_TOP);
    gear_of(ability_id(ABILITY_FAMILY[class as usize % CLASS_COUNT], t)) | ext
}

pub const fn armor_kind(class: u8) -> u8 {
    ARMOR_FAMILY[class as usize % CLASS_COUNT]
}

pub const fn armor(class: u8, tier: u8) -> Gear {
    let (t, ext) = tier_parts(if tier > MAX_TIER { MAX_TIER } else { tier }, ID_TOP);
    (ARMOR_BASE + armor_kind(class) * 8 + t) as Gear | ext
}

pub const fn ring(stat: u8, tier: u8) -> Gear {
    let (t, ext) = tier_parts(if tier > RING_MAX_TIER { RING_MAX_TIER } else { tier }, RING_ID_TOP);
    (RING_BASE + (stat & 7) * 4 + t) as Gear | ext
}

/// Untiered items (Austin, 2026-12-13): overpowered or strange one-offs, the rarest drops
/// in the game, from world event bosses and (later) the hardest dungeons. Each is (slot,
/// family, name); its number is its place among its family's entries. Names are
/// placeholders until Austin names and draws them. Never reorder a family's entries.
pub const UT_ITEMS: [(u8, u8, &str); 177] = [
    (WEAPON, 1, "Crownbreaker"),
    (WEAPON, 2, "Worldsplitter"),
    (WEAPON, 3, "Shattered Sky"),
    (WEAPON, 4, "Paradox"),
    (WEAPON, 5, "Riftreaver"),
    (WEAPON, 6, "Voidstring"),
    (WEAPON, 7, "Order's End"),
    (ABILITY, 0, "Heart of the Incursion"),
    (ABILITY, 1, "Disc of Ra"),
    (ABILITY, 2, "Singularity"),
    (ABILITY, 3, "Quiver of Falling Stars"),
    (ABILITY, 4, "Hand of Fate"),
    (ABILITY, 5, "Buda's Blessing"),
    (ABILITY, 6, "Riftbolt Case"),
    (ABILITY, 7, "The Last Barricade"),
    (ARMOR, 1, "Riftforged Plate"),
    (ARMOR, 2, "Wanderer's Shroud"),
    (WEAPON, 8, "Staff of the Shattered Veil"),
    (WEAPON, 9, "Thousand Cuts"),
    (WEAPON, 10, "Riftfang"),
    (ABILITY, 8, "The Living Tome"),
    (ABILITY, 9, "Star of the Rift"),
    (ABILITY, 10, "Lyre of Legends"),
    (ABILITY, 11, "Mantle of Nobody"),
    (WEAPON, 11, "Wand of the Last Word"),
    (ABILITY, 12, "Book of Unwritten Names"),
    (ABILITY, 13, "Crown of the Unbowed"),
    (ABILITY, 14, "Widow's Tear"),
    (ABILITY, 15, "Eye of Nowhere"),
    (ABILITY, 16, "The Liar's Facet"),
    (ABILITY, 17, "Skybreaker"),
    (ABILITY, 18, "The Shepherd's Bell"),
    (ABILITY, 19, "Sheath of the Empty Hand"),
    (ABILITY, 20, "Heart of the Elder Oak"),
    (ARMOR, 0, "Mantle of the First Mage"),
    // The twenty class sets (Austin's master content design, 2026-12-14): weapon, ability,
    // armour and ring of each, in his order. Appended: never reorder a family's entries.
    (WEAPON, 10, "Silence"), (ABILITY, 11, "Veil of Nothing"), (ARMOR, 2, "Shadowstitched Vest"), (RING, UT_RING_KIND, "The Missing Finger"), // Rogue
    (WEAPON, 8, "Dead Star"), (ABILITY, 8, "Celestial Collapse"), (ARMOR, 0, "Robes of the Observatory"), (RING, UT_RING_KIND, "Orbit of Eternity"), // Wizard
    (WEAPON, 11, "Benediction"), (ABILITY, 12, "Testament of Grace"), (ARMOR, 0, "Saint's Vestments"), (RING, UT_RING_KIND, "Halo of Mercy"), // Priest
    (WEAPON, 1, "Legionbreaker"), (ABILITY, 13, "Warlord's Helm"), (ARMOR, 1, "Legionnaire Plate"), (RING, UT_RING_KIND, "Signet of Conquest"), // Warrior
    (WEAPON, 10, "Patient Zero"), (ABILITY, 14, "Final Infection"), (ARMOR, 2, "Containment Suit"), (RING, UT_RING_KIND, "Carrier's Seal"), // Assassin
    (WEAPON, 8, "Shepherd's Crook"), (ABILITY, 5, "Skull of the Nameless"), (ARMOR, 0, "Shroud of Mourning"), (RING, UT_RING_KIND, "Soulkeeper's Band"), // Necromancer
    (WEAPON, 8, "Yesterday"), (ABILITY, 15, "The Final Second"), (ARMOR, 0, "Chronomancer's Mantle"), (RING, UT_RING_KIND, "Tomorrow"), // Mage
    (WEAPON, 10, "Witching Hour"), (ABILITY, 16, "False Idol"), (ARMOR, 2, "Coven Mother's Robe"), (RING, UT_RING_KIND, "Binding Circle"), // Witch
    (WEAPON, 11, "Thunderstrike"), (ABILITY, 17, "Eye of the Tempest"), (ARMOR, 0, "Stormcaller's Mantle"), (RING, UT_RING_KIND, "Charged Halo"), // Sorcerer
    (WEAPON, 9, "Moonless Blade"), (ABILITY, 9, "Falling Star"), (ARMOR, 2, "Nightwalker Garb"), (RING, UT_RING_KIND, "Eclipse Band"), // Ninja
    (WEAPON, 3, "Final Verse"), (ABILITY, 10, "Instrument of Echoes"), (ARMOR, 0, "Wandering Maestro's Coat"), (RING, UT_RING_KIND, "Ring of Harmony"), // Bard
    (WEAPON, 11, "Covenant"), (ABILITY, 18, "Mace of the Gatekeeper"), (ARMOR, 0, "Pactbound Robes"), (RING, UT_RING_KIND, "Otherworld Seal"), // Summoner
    (WEAPON, 9, "Dishonor"), (ABILITY, 19, "Empty Sheath"), (ARMOR, 1, "Exile's Armor"), (RING, UT_RING_KIND, "Broken Crest"), // Samurai
    (WEAPON, 11, "Ancient Root"), (ABILITY, 20, "Heart of the Wild"), (ARMOR, 2, "Primordial Hide"), (RING, UT_RING_KIND, "Circle of Life"), // Druid
    (WEAPON, 3, "Huntsman's Oath"), (ABILITY, 3, "Endless Quiver"), (ARMOR, 2, "Stalker's Hide"), (RING, UT_RING_KIND, "Hunter's Mark"), // Archer
    (WEAPON, 1, "Oathkeeper"), (ABILITY, 1, "Unbroken Wall"), (ARMOR, 1, "Eternal Plate"), (RING, UT_RING_KIND, "Guardian's Signet"), // Knight
    (WEAPON, 1, "Sacred Flame"), (ABILITY, 0, "Seal of Redemption"), (ARMOR, 1, "Ashen Plate"), (RING, UT_RING_KIND, "Ring of Faith"), // Paladin
    (WEAPON, 5, "Kingsbane"), (ABILITY, 5, "Heart of the Fallen"), (ARMOR, 1, "Usurper's Plate"), (RING, UT_RING_KIND, "Crownless Signet"), // Death Knight
    (WEAPON, 4, "Frontier Justice"), (ABILITY, 4, "Badge of the Marshal"), (ARMOR, 2, "Dustwalker Coat"), (RING, UT_RING_KIND, "Outlaw's End"), // Sheriff
    (WEAPON, 2, "Final Directive"), (ABILITY, 2, "Project Overkill"), (ARMOR, 2, "Black Division Carrier"), (RING, UT_RING_KIND, "Command Insignia"), // Soldier
    // The twenty shared rings (Austin's content design, 2026-12-14): any class wears them.
    (RING, UT_RING_KIND, "Heart of the Mountain"), (RING, UT_RING_KIND, "Band of the Berserker"), (RING, UT_RING_KIND, "Glass Halo"), (RING, UT_RING_KIND, "Endless Circuit"),
    (RING, UT_RING_KIND, "Ring of the Wanderer"), (RING, UT_RING_KIND, "Bloodstone"), (RING, UT_RING_KIND, "Soulstone"), (RING, UT_RING_KIND, "Last Breath"),
    (RING, UT_RING_KIND, "Broken Compass"), (RING, UT_RING_KIND, "Crown of Thorns"), (RING, UT_RING_KIND, "Riftwalker"), (RING, UT_RING_KIND, "Ring of the Colossus"),
    (RING, UT_RING_KIND, "Ring of the Familiar"), (RING, UT_RING_KIND, "Twin Soul"), (RING, UT_RING_KIND, "Ring of the Hunt"), (RING, UT_RING_KIND, "Nullstone"),
    (RING, UT_RING_KIND, "Black Sun"), (RING, UT_RING_KIND, "Echo Chamber"), (RING, UT_RING_KIND, "Unbroken Promise"), (RING, UT_RING_KIND, "Ring of Equilibrium"),
    // The twelve shared sets: a ring above and one armour of each kind (robe, heavy, leather).
    (ARMOR, 0, "Riftwalker Vestment"), (ARMOR, 1, "Riftwalker Plate"), (ARMOR, 2, "Riftwalker Garb"),
    (ARMOR, 0, "Bloodbound Vestment"), (ARMOR, 1, "Bloodbound Plate"), (ARMOR, 2, "Bloodbound Garb"),
    (ARMOR, 0, "Prospector Vestment"), (ARMOR, 1, "Prospector Plate"), (ARMOR, 2, "Prospector Garb"),
    (ARMOR, 0, "Survivor Vestment"), (ARMOR, 1, "Survivor Plate"), (ARMOR, 2, "Survivor Garb"),
    (ARMOR, 0, "Nullguard Vestment"), (ARMOR, 1, "Nullguard Plate"), (ARMOR, 2, "Nullguard Garb"),
    (ARMOR, 0, "Astral Conductor Vestment"), (ARMOR, 1, "Astral Conductor Plate"), (ARMOR, 2, "Astral Conductor Garb"),
    (ARMOR, 0, "Iron Vanguard Vestment"), (ARMOR, 1, "Iron Vanguard Plate"), (ARMOR, 2, "Iron Vanguard Garb"),
    (ARMOR, 0, "Wild Hunt Vestment"), (ARMOR, 1, "Wild Hunt Plate"), (ARMOR, 2, "Wild Hunt Garb"),
    (ARMOR, 0, "Soulbound Vestment"), (ARMOR, 1, "Soulbound Plate"), (ARMOR, 2, "Soulbound Garb"),
    (ARMOR, 0, "Revenant Vestment"), (ARMOR, 1, "Revenant Plate"), (ARMOR, 2, "Revenant Garb"),
    (ARMOR, 0, "Mechanist Vestment"), (ARMOR, 1, "Mechanist Plate"), (ARMOR, 2, "Mechanist Garb"),
    (ARMOR, 0, "Alchemist Vestment"), (ARMOR, 1, "Alchemist Plate"), (ARMOR, 2, "Alchemist Garb"),
    // The slice dungeons' own rewards the design names (integration review 2, item 6). Slot,
    // family and mechanic are Claude's provisional picks where the design gives only a name.
    (ABILITY, 14, "Vial of Black Rot"),
    (WEAPON, 8, "Event Horizon"),
    (WEAPON, 5, "Realitybreaker"),
    (ABILITY, 15, "The Origin"),
    (ARMOR, 0, "Mantle of Creation"),
    (RING, UT_RING_KIND, "Architect's Seal"),
];

/// Untiered rings are one "family" of their own: every one of them is this id, the tier byte
/// saying which (`UT_ITEMS` rows of slot `RING`). Their `kind` is `UT_RING_KIND`, not a stat.
pub const UT_RING_ID: Id = 0x1C0;
pub const UT_RING_KIND: u8 = 31;
/// A tier byte holds 32: untiered rings past the first `UT_RINGS_PER_ID` (the shared rings)
/// are the next id, counted on from there. Same kind, same rules.
pub const UT_RING_ID_2: Id = 0x1C1;
pub const UT_RINGS_PER_ID: u8 = 20;
/// What each untiered ring adds, in the order of their `UT_ITEMS` rows: two stats each
/// (plain amounts). Claude's first picks, after each set's theme.
pub const UT_RING_BONUS: [[(usize, i16); 2]; 41] = [
    [(SPD, 8), (DEX, 6)],    // The Missing Finger
    [(MP, 120), (ATT, 6)],   // Orbit of Eternity
    [(WIS, 8), (HP, 120)],   // Halo of Mercy
    [(ATT, 7), (HP, 140)],   // Signet of Conquest
    [(DEX, 8), (MP, 80)],    // Carrier's Seal
    [(WIS, 7), (MP, 120)],   // Soulkeeper's Band
    [(WIS, 8), (SPD, 5)],    // Tomorrow
    [(MP, 140), (WIS, 6)],   // Binding Circle
    [(ATT, 6), (DEX, 7)],    // Charged Halo
    [(SPD, 7), (ATT, 7)],    // Eclipse Band
    [(WIS, 7), (VIT, 7)],    // Ring of Harmony
    [(MP, 160), (WIS, 5)],   // Otherworld Seal
    [(ATT, 8), (SPD, 5)],    // Broken Crest
    [(VIT, 8), (HP, 140)],   // Circle of Life
    [(DEX, 8), (ATT, 5)],    // Hunter's Mark
    [(DEF, 8), (HP, 160)],   // Guardian's Signet
    [(WIS, 6), (DEF, 7)],    // Ring of Faith
    [(ATT, 7), (VIT, 7)],    // Crownless Signet
    [(DEX, 9), (SPD, 4)],    // Outlaw's End
    [(ATT, 6), (HP, 150)],   // Command Insignia
    [(HP, 180), (DEF, 8)], // Heart of the Mountain
    [(ATT, 8), (DEX, 8)], // Band of the Berserker
    [(ATT, 12), (DEF, -10)], // Glass Halo
    [(MP, 140), (WIS, 8)], // Endless Circuit
    [(SPD, 10), (VIT, 4)], // Ring of the Wanderer
    [(ATT, 6), (VIT, 8)], // Bloodstone
    [(MP, 220), (WIS, 4)], // Soulstone
    [(DEF, 10), (VIT, 6)], // Last Breath
    [(SPD, 8), (DEX, 5)], // Broken Compass
    [(DEF, 8), (ATT, 6)], // Crown of Thorns
    [(SPD, 9), (MP, 80)], // Riftwalker
    [(HP, 260), (SPD, -6)], // Ring of the Colossus
    [(WIS, 8), (MP, 100)], // Ring of the Familiar
    [(WIS, 9), (VIT, 6)], // Twin Soul
    [(DEX, 9), (ATT, 5)], // Ring of the Hunt
    [(DEF, 7), (HP, 140)], // Nullstone
    [(ATT, 9), (WIS, 4)], // Black Sun
    [(DEX, 10), (MP, 60)], // Echo Chamber
    [(VIT, 8), (WIS, 7)], // Unbroken Promise
    [(ATT, 5), (DEF, 5)], // Ring of Equilibrium
    [(HP, 120), (ATT, 7)], // Architect's Seal
];
/// How strong an untiered item is where a tier counts (damage, power, armour): untiered
/// gear is a sidegrade with its own identity, not a stronger copy of the top tier (Austin's
/// directive, question 7). By slot: weapon, ability, armour.
pub const UT_POWER: [u8; 3] = [8, 6, 8];

/// Untiered item `n` of a family, if there is one.
pub fn ut_def(slot: u8, family: u8, n: u8) -> Option<&'static (u8, u8, &'static str)> {
    UT_ITEMS.iter().filter(|e| e.0 == slot && e.1 == family).nth(n as usize)
}

/// The Untiered item `n` of a family as a `Gear` (plain), if there is one.
pub fn ut(slot: u8, family: u8, n: u8) -> Option<Gear> {
    ut_def(slot, family, n)?;
    let id = match slot {
        WEAPON => weapon_id(family, 7),
        ABILITY => ability_id(family, 7),
        ARMOR => (ARMOR_BASE + family * 8 + 7) as Id,
        RING if family == UT_RING_KIND => return Some(if n < UT_RINGS_PER_ID { gear_of(UT_RING_ID) | (n as Gear) << EXT_AT } else { gear_of(UT_RING_ID_2) | ((n - UT_RINGS_PER_ID) as Gear) << EXT_AT }),
        _ => return None,
    };
    Some(gear_of(id) | (n as Gear) << EXT_AT)
}

/// Every Untiered item one class could wear, plain.
pub fn ut_for(class: u8) -> Vec<Gear> {
    let c = class as usize % CLASS_COUNT;
    let mut out = Vec::new();
    let weapons = weapon_families(class).into_iter().map(|f| (WEAPON, f));
    for (slot, fam) in weapons.chain([(ABILITY, ABILITY_FAMILY[c]), (ARMOR, ARMOR_FAMILY[c])]) {
        let mut n = 0;
        while let Some(g) = ut(slot, fam, n) {
            out.push(g);
            n += 1;
        }
    }
    // Untiered rings fit every class: the ring of a set the class can wear whole is listed
    // with its other pieces, the rest stay with their own classes.
    let sets = crate::set::all();
    let is_ring = |g: Gear| item(g).is_some_and(|it| it.slot == RING);
    let rings: Vec<Gear> = sets.iter().filter(|s| s.pieces.iter().all(|&d| is_ring(def_gear(d)) || out.contains(&def_gear(d)))).flat_map(|s| s.pieces.iter().map(|&d| def_gear(d))).filter(|&g| is_ring(g)).collect();
    out.extend(rings);
    // The shared rings are everybody's.
    out.extend((UT_RINGS_PER_ID..).map_while(|n| ut(RING, UT_RING_KIND, n)));
    // Each item once. An item's own effect is a set of one, so the 15 shared rings with an
    // effect were listed a second time above as "a set the class can wear whole", and drew
    // twice as often as every other Untiered item (Register 3 S19; corrected for Austin's
    // Protocol 107 directive §2). A weight other than 1 is written in `ut_pool`, never by
    // listing an item twice.
    let mut seen = std::collections::HashSet::new();
    out.retain(|&g| seen.insert(g));
    out
}

/// The general Untiered pool of `class` with each item's weight (`loot::pick`). Every weight
/// is 1 today: each Untiered item a class can draw is as likely as any other. A deliberate
/// difference goes here, as a number, with the reason beside it.
///
/// An item assigned an acquisition class other than general (`acquisition::ASSIGNED`: the six
/// signature unique rewards, boss-exclusive) is not in it (Austin, completion review §4,
/// 2026-12-15). The pool draws uniformly, so every other item's share rose a little; the old
/// and new shares are in docs/loot-config.md and the source register.
pub fn ut_pool(class: u8) -> Vec<(Gear, u32)> {
    ut_for(class).into_iter().filter(|&g| crate::acquisition::in_general_pool(def_id(g))).map(|g| (g, 1)).collect()
}

/// Every item that is not gear (not worn), plain, in id order: keys, potions, tokens,
/// materials, elixirs, coins.
pub fn other_items() -> Vec<Gear> {
    // A stackable's low byte is its whole id, so the same byte on a later page is the same item.
    (1..=MAX_ID).filter(|&id| base(gear_of(id)) == id).map(gear_of).filter(|&g| item(g).is_some_and(|it| it.slot > RING && base(g) == it.id)).collect()
}

/// How lists of things sort: by id, then tier byte.
pub fn list_order(g: Gear) -> (Id, u64) {
    (base(g), g >> EXT_AT & 0x1F)
}

/// An item's id and tier byte in sixteen bits (the admin panel's "give an item"), and back.
pub fn short_code(g: Gear) -> u32 {
    base(g) as u32 | ((g >> EXT_AT) as u32 & 0x1F) << 11
}

pub fn from_short_code(c: u32) -> Gear {
    gear_of(c as Id & MAX_ID) | ((c >> 11) as Gear & 0x1F) << EXT_AT
}

// ---- Item definitions --------------------------------------------------------------------
//
// docs/ARCHITECTURE-SPEC.md, "Item identity". A *definition* is one item design ("Steel
// Sword", "Clarion Rifle", an Untiered item); an *instance* is one owned copy, which adds its rolled
// rarity, enchantments, ability style and stack count. A `Gear` holds both today; these
// functions name the definition part, so saves, tools, the ledger and (later) content files
// can refer to a design without knowing the bit layout.

/// A definition's number: the 11-bit id, the 5-bit tier byte and, for weapons, the 4-bit
/// variant. Twenty bits today. Stable for ever: never renumbered, never reused.
pub type DefId = u32;

/// Which design a slot's item is: everything about it that is not rolled or chosen.
pub fn def_id(g: Gear) -> DefId {
    // Coins and the first stackables keep an amount in the high bits: the id is all they are.
    if page0_only(g as u8) {
        return g as u8 as DefId;
    }
    let variant = match item(g) {
        Some(it) if it.slot == WEAPON => (g >> VARIANT_AT & 15) as u32,
        _ => 0,
    };
    short_code(g) | variant << 16
}

/// A plain copy of a design: Common, unenchanted, one of it.
pub fn def_gear(d: DefId) -> Gear {
    from_short_code(d & 0xFFFF) | ((d >> 16) as Gear & 15) << VARIANT_AT
}

/// A definition's text id, for content files, tools and logs: its family and its name, in
/// lower case with dashes ("sword-steel-sword", "rifle-famas"). Unique (tested); a renamed
/// item keeps its number, so the number is what is stored and this is what people read.
/// Names changed after their text keys were fixed: the key keeps the old name, so saves and
/// content rows that name the key still find the item (`def_key`).
pub const KEPT_KEY_NAMES: [(&str, &str); 22] = [
    ("Buda's Blessing", "Budas Blessing"),
    ("Longshot", "AWP"),
    ("Anti-Materiel Rifle", "Barrett M82"),
    ("Frontier Repeater", "Winchester 1873"),
    ("Infantry Rifle", "Karabiner 98k"),
    ("Steppe Rifle", "AK-47"),
    ("Desert Rifle", "IMI Galil"),
    ("Clarion Rifle", "FAMAS"),
    ("Service Carbine", "M4A1 Carbine"),
    ("Strike Rifle", "SCAR-L"),
    ("Bullpup Rifle", "FN F2000"),
    ("Marksman Rifle", "HK417"),
    ("Hand Cannon", "Desert Eagle"),
    ("Hand Cannon Mk II", "Desert Eagle Mark XIX"),
    ("Top-Break Revolver", "Smith & Wesson Model 3"),
    ("Broomhandle Pistol", "Mauser C96"),
    ("Toggle Pistol", "Luger P08"),
    ("Service Pistol", "Colt M1911"),
    ("Machine Pistol", "AP-9"),
    ("Polymer Pistol", "Glock 17"),
    ("Needle Pistol", "FN Five-seveN"),
    ("Magnum Revolver", ".357 Magnum"),
];

pub fn def_key(d: DefId) -> Option<String> {
    let it = item(def_gear(d))?;
    let slug = |s: &str| {
        let mut out = String::new();
        for ch in s.chars() {
            if ch.is_ascii_alphanumeric() {
                out.push(ch.to_ascii_lowercase());
            } else if !out.ends_with('-') && !out.is_empty() {
                out.push('-');
            }
        }
        out.trim_end_matches('-').to_string()
    };
    let family = it.kind_name();
    let name = Item { mods: Mods { variant: if it.slot == WEAPON { it.mods.variant } else { 0 }, ..it.mods }, ..it }.code_name();
    let name = KEPT_KEY_NAMES.iter().find(|k| k.0 == name).map_or(name, |k| k.1.to_string());
    Some(match it.slot {
        // A key's name is its dungeon's, which is content: here it is its number.
        KEY => format!("key-{}", it.kind),
        _ => format!("{}-{}", slug(family), slug(&name)),
    })
}

/// Every definition there is: all gear (with weapon variants) and everything else.
pub fn all_defs() -> Vec<DefId> {
    let mut out: Vec<DefId> = Vec::new();
    for g in all_gear() {
        out.push(def_id(g));
        if let Some(it) = item(g).filter(|it| it.slot == WEAPON && it.tier <= ID_TOP && it.mods.ext == 0) {
            out.extend(variants_at(it.kind, it.tier).map(|v| def_id(g | (v as Gear) << VARIANT_AT)));
        }
    }
    out.extend(other_items().into_iter().map(def_id));
    out
}

/// Gear of the retired families (a retired class's weapon and ability): nothing makes it any
/// more, but a piece in an old save, bank or Market offer still loads, so each keeps its
/// number and a `retired` row in the registry.
pub fn retired_defs() -> Vec<DefId> {
    (1..=MAX_ID).filter(|&id| item(gear_of(id)).is_some_and(|it| it.slot < RING && it.id == id && it.wearers().is_empty())).map(|id| def_id(gear_of(id))).collect()
}

/// Every plain piece of gear there is: each id, the T7-T10 (rings T4-T5) on the top ids, and
/// every Untiered item. For catalogues.
pub fn all_gear() -> Vec<Gear> {
    let mut out = Vec::new();
    for id in 1..=MAX_ID {
        let Some(it) = item(gear_of(id)) else { continue };
        // Gear of a family no class wears (a retired class's weapon and ability) is not listed:
        // old pieces still load, but nothing sells, drops or crafts them.
        if it.slot > RING || it.id != id || (it.slot != RING && it.wearers().is_empty()) {
            continue;
        }
        if it.id == UT_RING_ID_2 {
            // Listed with the first ring id, just below.
            continue;
        }
        if it.tier == UT_TIER {
            let mut n = 0;
            while let Some(g) = ut(it.slot, it.kind, n) {
                out.push(g);
                n += 1;
            }
            continue;
        }
        out.push(gear_of(id));
        let (top, max) = match it.slot {
            RING => (RING_ID_TOP, RING_MAX_TIER),
            ABILITY => (ID_TOP, ABILITY_MAX_TIER),
            _ => (ID_TOP, MAX_TIER),
        };
        if it.tier == top {
            out.extend((1..=max - top).map(|e| gear_of(id) | (e as Gear) << EXT_AT));
        }
    }
    out
}

/// What is in a slot, if it is anything. Takes a plain base id or a whole `Gear`.
pub fn item(g: impl Into<Gear>) -> Option<Item> {
    let g: Gear = g.into();
    if base(g) >= 256 {
        return paged_item(g);
    }
    let id = base0(g);
    // An old blade (family 0) is a short sword now: the Sword of its tier, worth the same
    // (Austin 2026-12-14; until then it loaded as a greatsword).
    if id >= WEAPON_BASE && id < WEAPON_BASE + 8 && id - WEAPON_BASE <= ID_TOP {
        return item((g & !ID_MASK) | (WEAPON_BASE + 8 + (id - WEAPON_BASE)) as Gear);
    }
    let (slot, base, per) = match id {
        WEAPON_BASE..ABILITY_BASE => (WEAPON, WEAPON_BASE, 8),
        ABILITY_BASE..ARMOR_BASE => (ABILITY, ABILITY_BASE, 8),
        ARMOR_BASE..RING_BASE => (ARMOR, ARMOR_BASE, 8),
        RING_BASE..KEY_BASE => (RING, RING_BASE, 4),
        KEY_BASE..KEY_END => return Some(Item { id: id as Id, slot: KEY, kind: id - KEY_BASE, tier: 0, mods: Mods::default() }),
        HEALTH_POTION..POTION_END => return Some(Item { id: id as Id, slot: POTION, kind: id - HEALTH_POTION, tier: 0, mods: Mods::default() }),
        BANK_EXPANSION => return Some(Item { id: id as Id, slot: TOKEN, kind: 0, tier: 0, mods: Mods::default() }),
        GOLD_POUCH => return Some(Item { id: id as Id, slot: TOKEN, kind: 1, tier: 0, mods: Mods::default() }),
        EGG_ITEM..EGG_END => return Some(Item { id: id as Id, slot: TOKEN, kind: 2 + id - EGG_ITEM, tier: 0, mods: Mods::default() }),
        FURY_TINCTURE..TINCTURE_END => return Some(Item { id: id as Id, slot: POTION, kind: 2 + id - FURY_TINCTURE, tier: 0, mods: Mods::default() }),
        MATERIAL_ITEM..MATERIAL_END => return Some(Item { id: id as Id, slot: MATERIAL, kind: id - MATERIAL_ITEM, tier: 0, mods: Mods::default() }),
        ELIXIR_ITEM..=FORTUNE_ELIXIR => return Some(Item { id: id as Id, slot: ELIXIR, kind: id - ELIXIR_ITEM, tier: 0, mods: Mods::default() }),
        COINS => return Some(Item { id: id as Id, slot: COIN, kind: 0, tier: 0, mods: Mods::default() }),
        CLASS2_BASE..CLASS2_END => {
            let off = id - CLASS2_BASE;
            return gear_item(id as Id, if off % 16 < 8 { WEAPON } else { ABILITY }, 4 + off / 16, off % 8, g);
        }
        _ => return None,
    };
    gear_item(id as Id, slot, (id - base) / per, (id - base) % per, g)
}

/// An item whose id is past the first page.
fn paged_item(g: Gear) -> Option<Item> {
    let id = base(g);
    match id {
        FAMILY3_BASE..FAMILY3_END => {
            let off = (id - FAMILY3_BASE) as u8;
            let (slot, family) = (if off % 16 < 8 { WEAPON } else { ABILITY }, 8 + off / 16);
            let kinds = if slot == WEAPON { WEAPON_KINDS.len() } else { ABILITY_KINDS.len() };
            if family as usize >= kinds {
                return None;
            }
            gear_item(id, slot, family, off % 8, g)
        }
        FAMILY3_END..ABILITY4_END => {
            let k = ABILITY4.iter().position(|&b| id >= b && id < b + 8)?;
            gear_item(id, ABILITY, 12 + k as u8, (id - ABILITY4[k]) as u8, g)
        }
        WEAPON5_BASE..WEAPON5_END => {
            let off = (id - WEAPON5_BASE) as u8;
            gear_item(id, WEAPON, 12 + off / 8, off % 8, g)
        }
        UT_RING_ID | UT_RING_ID_2 => {
            let mods = Mods::unpack(g);
            if id == UT_RING_ID && mods.ext >= UT_RINGS_PER_ID {
                return None;
            }
            ut_def(RING, UT_RING_KIND, mods.ext + if id == UT_RING_ID_2 { UT_RINGS_PER_ID } else { 0 })?;
            Some(Item { id, slot: RING, kind: UT_RING_KIND, tier: UT_TIER, mods })
        }
        RESOURCE_BASE..RESOURCE_END if id - RESOURCE_BASE >= RES_FOOD as Id && id - RESOURCE_BASE < RES_CATALYST as Id => Some(Item { id, slot: FOOD, kind: (id - RESOURCE_BASE) as u8 - RES_FOOD, tier: 0, mods: Mods::default() }),
        RESOURCE_BASE..RESOURCE_END => Some(Item { id, slot: RESOURCE, kind: (id - RESOURCE_BASE) as u8, tier: 0, mods: Mods::default() }),
        PICKAXE_BASE..ROD_BASE if id - PICKAXE_BASE < TOOL_TIERS as Id => Some(Item { id, slot: TOOL, kind: PICKAXE, tier: (id - PICKAXE_BASE) as u8, mods: Mods::default() }),
        ROD_BASE.. if id - ROD_BASE < TOOL_TIERS as Id => Some(Item { id, slot: TOOL, kind: ROD, tier: (id - ROD_BASE) as u8, mods: Mods::default() }),
        KEY2_BASE..KEY2_END => Some(Item { id, slot: KEY, kind: KEY_FIRST + (id - KEY2_BASE) as u8, tier: 0, mods: Mods::default() }),
        RECALL_POTION => Some(Item { id, slot: RECALL, kind: 0, tier: 0, mods: Mods::default() }),
        PLAN_BASE..PLAN_END => plan_row(id).map(|kind| Item { id, slot: PLAN, kind, tier: 0, mods: Mods::default() }),
        _ => None,
    }
}

/// A worn-slot item from its id's slot, family and id tier, reading the tier byte: past the
/// top id it adds tiers, on a family's eighth id it names an Untiered item.
fn gear_item(id: Id, slot: u8, kind: u8, id_tier: u8, g: Gear) -> Option<Item> {
    let mods = Mods::unpack(g);
    let (top, max) = match slot {
        RING => (RING_ID_TOP, RING_MAX_TIER),
        ABILITY => (ID_TOP, ABILITY_MAX_TIER),
        _ => (ID_TOP, MAX_TIER),
    };
    let tier = if slot != RING && id_tier == 7 {
        ut_def(slot, kind, mods.ext)?;
        UT_TIER
    } else if id_tier == top {
        let t = top + mods.ext;
        if t > max {
            return None;
        }
        t
    } else if mods.ext == 0 && id_tier <= top {
        id_tier
    } else {
        return None;
    };
    Some(Item { id, slot, kind, tier, mods })
}

impl Item {
    /// The whole slot value: base and mods.
    pub fn gear(&self) -> Gear {
        gear_of(self.id) | self.mods.pack()
    }

    /// Its name as shown: the loaded pack's own name for the design where it gives one
    /// (`itemdef`, items.json), else the code's.
    pub fn name(&self) -> String {
        self.name_from(crate::itemdef::renamed)
    }

    /// The same, asking `own` for a design's own name.
    pub fn name_from(&self, own: impl Fn(DefId) -> Option<String>) -> String {
        if self.slot == PLAN {
            return crate::workshop::plan_name(self.kind).unwrap_or_else(|| self.code_name());
        }
        if self.slot > RING {
            return self.code_name();
        }
        let plain = Item { mods: Mods { variant: if self.slot == WEAPON { self.mods.variant } else { 0 }, ext: self.mods.ext, ..Mods::default() }, ..*self };
        let Some(own) = own(def_id(plain.gear())) else { return self.code_name() };
        let named = match self.style_name() {
            Some(st) if self.slot == ABILITY => format!("{own} of {st}"),
            _ => own,
        };
        match self.mods.iter().find(|e| e.def().unique()) {
            Some(u) => format!("{} {named}", u.def().name),
            None => named,
        }
    }

    /// The name the code gives it, whatever the pack says.
    pub fn code_name(&self) -> String {
        let ut = (self.tier == UT_TIER).then(|| ut_def(self.slot, self.kind, self.ut_n()).map_or("Untiered", |d| d.2));
        let plain = match self.slot {
            _ if ut.is_some() => match self.style_name() {
                Some(st) if self.slot == ABILITY => format!("{} of {st}", ut.unwrap_or_default()),
                _ => ut.unwrap_or_default().to_string(),
            },
            WEAPON => match variant_def(self.kind, self.mods.variant) {
                Some(v) => v.2.to_string(),
                None => WEAPON_NAMES[self.kind as usize % WEAPON_NAMES.len()][(self.tier as usize).min(MAX_TIER as usize)].to_string(),
            },
            ABILITY => match self.style_name() {
                Some(st) => format!("{} of {st}", ABILITY_NAMES[self.kind as usize % ABILITY_NAMES.len()][(self.tier as usize).min(ABILITY_MAX_TIER as usize)]),
                None => ABILITY_NAMES[self.kind as usize % ABILITY_NAMES.len()][(self.tier as usize).min(ABILITY_MAX_TIER as usize)].to_string(),
            },
            ARMOR => ARMOR_NAMES[(self.kind as usize).min(2)][(self.tier as usize).min(MAX_TIER as usize)].to_string(),
            RING => format!("{} Ring of {}", RING_WORDS[(self.tier as usize).min(RING_MAX_TIER as usize)], STAT_NAMES[self.kind as usize]),
            POTION => POTION_NAMES[self.kind as usize & 3].to_string(),
            MATERIAL => MATERIAL_NAMES[(self.kind as usize).min(2)].to_string(),
            RESOURCE => RESOURCE_NAMES[self.kind as usize % RESOURCES].to_string(),
            FOOD => FOODS[self.kind as usize % FOOD_KINDS].name.to_string(),
            PLAN => format!("Forge Plan {}", self.kind as u32 + 1),
            RECALL => "Potion of Recall".to_string(),
            TOOL if self.kind == ROD => ROD_NAMES[self.tier as usize % METALS].to_string(),
            TOOL => PICKAXE_NAMES[self.tier as usize % METALS].to_string(),
            ELIXIR if self.kind == FORTUNE_KIND => "Elixir of Fortune".to_string(),
            ELIXIR => ELIXIR_NAMES[self.kind as usize % STAT_COUNT].to_string(),
            COIN => "Coins".to_string(),
            TOKEN if self.kind == 1 => "Gold Pouch".to_string(),
            TOKEN if self.kind >= 2 => format!("{} Egg", crate::pet::RARITY_NAMES[(self.kind as usize - 2).min(crate::pet::RARITIES - 1)]),
            TOKEN => "Bank Expansion".to_string(),
            // Which dungeon a key opens is content: whoever shows it adds that name.
            _ => "Key".to_string(),
        };
        // A unique enchantment names the item, as a legendary's title.
        match self.mods.iter().find(|e| e.def().unique()) {
            Some(u) => format!("{} {plain}", u.def().name),
            None => plain,
        }
    }

    /// An ability item's style name ("Valor"), if it is not the standard style.
    pub fn style_name(&self) -> Option<&'static str> {
        let v = self.mods.variant as usize;
        if self.slot != ABILITY || v == 0 || v > crate::class::STYLES {
            return None;
        }
        // Ability kinds are the classes' families, one class each.
        let class = ABILITY_FAMILY.iter().position(|&k| k == self.kind)?;
        Some(crate::class::STYLE_NAMES[class][v - 1])
    }

    /// What kind of thing it is, without tier or enchantments: "Sword", "Riot Shield", "Plate".
    pub fn kind_name(&self) -> &'static str {
        match self.slot {
            WEAPON => WEAPON_KINDS[self.kind as usize % WEAPON_KINDS.len()],
            ABILITY => ABILITY_KINDS[self.kind as usize % ABILITY_KINDS.len()],
            ARMOR => ARMOR_KINDS[(self.kind as usize).min(2)],
            RING => "Ring",
            POTION => "Potion",
            ELIXIR => "Elixir",
            RESOURCE => "Resource",
            FOOD => "Food",
            PLAN => "Plan",
            RECALL => "Potion",
            TOOL => "Tool",
            TOKEN => "Token",
            COIN => "Coins",
            _ => "Key",
        }
    }

    /// "T7", or "UT" for an Untiered item.
    pub fn tier_label(&self) -> String {
        if self.tier == UT_TIER { "UT".to_string() } else { format!("T{}", self.tier) }
    }

    /// Is it an Untiered item?
    /// Which of its family's untiered items it is (`UT_ITEMS`, counted within the family).
    pub fn ut_n(&self) -> u8 {
        self.mods.ext + if self.id == UT_RING_ID_2 { UT_RINGS_PER_ID } else { 0 }
    }

    pub fn untiered(&self) -> bool {
        self.tier == UT_TIER && self.slot <= RING
    }

    pub fn rarity_color(&self) -> u32 {
        RARITY_COLORS[(self.mods.rarity as usize).min(4)]
    }

    /// The tier it counts as where a tier means strength: its own, or `UT_POWER` when untiered.
    /// The loaded pack's row may say otherwise (`items.json` `power`): it wins.
    pub fn power(&self) -> u8 {
        crate::itemdef::stats_of(self).and_then(|s| s.0).unwrap_or_else(|| self.code_power())
    }

    /// The design this copy is of: rarity, enchantments and an ability's style left out.
    pub fn design(&self) -> DefId {
        let plain = Item { mods: Mods { variant: if self.slot == WEAPON { self.mods.variant } else { 0 }, ext: self.mods.ext, ..Mods::default() }, ..*self };
        def_id(plain.gear())
    }

    /// `power` as the code alone has it.
    pub fn code_power(&self) -> u8 {
        if self.tier == UT_TIER && (self.slot as usize) < UT_POWER.len() { UT_POWER[self.slot as usize] } else { self.tier }
    }

    /// What the base adds to each stat while worn, as the code alone has it: the default a
    /// design's `items.json` row starts from.
    pub fn code_stats(&self) -> [i16; STAT_COUNT] {
        let t = self.code_power() as i16;
        let mut b = [0i16; STAT_COUNT];
        match (self.slot, self.kind) {
            (RING, UT_RING_KIND) => {
                for (st, v) in UT_RING_BONUS[self.ut_n() as usize % UT_RING_BONUS.len()] {
                    b[st] += v;
                }
            }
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
            (RING, k) => b[k as usize] = if k as usize <= MP { [20, 40, 80, 160, 240, 320][(t as usize).min(5)] } else { 2 * (t + 1) },
            _ => {}
        }
        b
    }

    /// What it adds to each stat while worn, enchantments included. The base block is the
    /// loaded pack's row where it differs from the code's (`items.json` `stats`).
    pub fn bonus(&self) -> [i16; STAT_COUNT] {
        self.bonus_over(crate::itemdef::stats_of(self).map(|s| s.1))
    }

    /// The same, with the base block given (`None`: the code's).
    pub fn bonus_over(&self, base: Option<[i16; STAT_COUNT]>) -> [i16; STAT_COUNT] {
        let mut b = base.unwrap_or_else(|| self.code_stats());
        for (e, v) in self.mods.effects() {
            match e {
                Stat(s) => b[s] += v as i16,
                Dual(x, y) => {
                    b[x] += (v * stat_unit(x)) as i16;
                    b[y] += (v * stat_unit(y)) as i16;
                }
                Tradeoff(minus, plus) => {
                    b[plus] += (v * stat_unit(plus)) as i16;
                    b[minus] -= ((v + 1) / 2 * stat_unit(minus)) as i16;
                }
                _ => {}
            }
        }
        b
    }

    /// What its base does, for a tooltip's first line: what it is or does, never which button
    /// to press (Austin's no-hint rule; the Controls page lists the mouse actions, PRR-005 UIA-13).
    pub fn describe(&self) -> String {
        match self.slot {
            // A zero bonus is left out ("Damage +0%" reads as a defect).
            WEAPON | ABILITY => {
                let head = if self.untiered() { "Untiered".to_string() } else { format!("Tier {}", self.tier) };
                let (what, pct) = if self.slot == WEAPON { ("Damage", 35 * self.power() as u32) } else { ("Power", 20 * self.power() as u32) };
                if pct == 0 { head } else { format!("{head}. {what} +{pct}%") }
            }
            KEY => "Opens its dungeon's portal".to_string(),
            TOKEN if self.kind == 1 => format!("Holds {} to {} gold", short_gold(GOLD_POUCH_MIN), short_gold(GOLD_POUCH_MAX)),
            COIN => "Gold".to_string(),
            TOKEN if self.kind >= 2 => "Pet egg for your egg basket".to_string(),
            TOKEN => "Eight more bank slots".to_string(),
            POTION if self.kind == 0 => format!("Restores {}% health", crate::class::POTION_HEAL_PCT),
            POTION if self.kind == 1 => format!("Restores {}% mana", crate::class::POTION_MANA_PCT),
            POTION if self.kind == 2 => format!("Damaging for {} s: weapon hits +25%", crate::class::TINCTURE_SECS),
            POTION => format!("Armored for {} s: Defence counts half again", crate::class::TINCTURE_SECS),
            ELIXIR if self.kind == FORTUNE_KIND => format!("+{LOOT_BOOST_PCT}% loot for {} min", LOOT_BOOST_SECS / 60),
            ELIXIR => format!("+{} {} for good, up to your class's cap", ELIXIR_GAIN[self.kind as usize % STAT_COUNT], STAT_NAMES[self.kind as usize % STAT_COUNT]),
            // NPE-10: Iron Ore is the one iron ore there is (`ore(1)`); it reads like the others.
            MATERIAL if self.kind == 1 => "Smelt two into an ingot at the forge".to_string(),
            MATERIAL => "Crafting material".to_string(),
            RESOURCE if self.kind == RES_COAL => "Fuel for smelting the three best metals".to_string(),
            RESOURCE if self.kind < RES_INGOT => "Smelt two into an ingot at the forge".to_string(),
            RESOURCE if self.kind < RES_FISH => "Metal for the workbench".to_string(),
            RESOURCE => "A catch".to_string(),
            FOOD => FOODS[self.kind as usize % FOOD_KINDS].label(),
            PLAN => "Teaches its blueprint at the forge".to_string(),
            RECALL => "Returns you to where you last were".to_string(),
            TOOL if self.kind == ROD => "Fishing rod".to_string(),
            TOOL => format!("Mines up to {}", METAL_NAMES[(self.tier as usize + 1).min(METALS - 1)]),
            _ => {
                // The base's own bonuses only: enchantments get their own lines.
                // Keep the tier byte: it says which Untiered item this is (stability pass).
                let plain = Item { mods: Mods { ext: self.mods.ext, variant: self.mods.variant, ..Mods::default() }, ..*self };
                plain.bonus().iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, v)| format!("+{} {}", v, STAT_NAMES[i])).collect::<Vec<_>>().join("  ")
            }
        }
    }

    /// Its rarity and each enchantment, one line each, for a tooltip.
    pub fn enchant_lines(&self) -> Vec<String> {
        if self.slot > RING {
            return Vec::new();
        }
        let r = (self.mods.rarity as usize).min(MAX_RARITY as usize);
        let mut lines = vec![format!("{} ({} enchant slot{})", RARITY_NAMES[r], r, if r == 1 { "" } else { "s" })];
        lines.extend(self.mods.iter().map(|e| e.describe()));
        lines
    }

    /// May this class wear it in this worn slot?
    pub fn fits(&self, class: u8, slot: u8) -> bool {
        self.slot == slot
            && self.slot <= RING
            && match self.slot {
                WEAPON => wields(class, self.kind),
                ABILITY => self.kind == ABILITY_FAMILY[class as usize % CLASS_COUNT],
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
    roll_mods_from(slot, tier, if boss { [70, 50, 35, 6] } else { [40, 35, 25, 2] }, 0, r)
}

/// `roll_mods` with its own odds (Uncommon, Rare, Legendary, Divine), starting from rarity
/// `least`. A Divine weapon's fourth enchantment is its family's awakened signature.
fn roll_mods_from(slot: u8, tier: u8, odds: [u32; 4], least: u8, r: u64) -> Mods {
    roll_mods_for(None, slot, tier, odds, least, r)
}

fn roll_mods_for(family: Option<u8>, slot: u8, tier: u8, odds: [u32; 4], least: u8, r: u64) -> Mods {
    roll_mods_q(family, slot, tier, crate::loot::Quality { odds, least }, crate::loot::Enchants::Full, r)
}

/// Rarity by `q`, then enchantments for the rarity's slots as `e` allows (`loot::Enchants`).
/// With `Enchants::Full` this is the game's one roll for every dropped piece.
fn roll_mods_q(family: Option<u8>, slot: u8, tier: u8, q: crate::loot::Quality, e: crate::loot::Enchants, r: u64) -> Mods {
    roll_mods_with(family, slot, tier, Rarity::Chain(q), e, r)
}

/// How a piece's rarity is drawn: the game's chained odds (`loot::Quality`), or an absolute
/// table in parts per million, Common to Divine (`progression::RarityTable`, S59 candidate,
/// off by default). Enchantments are rolled the same way after either.
#[derive(Clone, Copy, Debug)]
enum Rarity {
    Chain(crate::loot::Quality),
    Ppm([u32; 5]),
}

fn roll_mods_with(family: Option<u8>, slot: u8, tier: u8, pick: Rarity, e: crate::loot::Enchants, r: u64) -> Mods {
    use crate::loot::Enchants;
    let mut m = Mods::default();
    if slot > RING {
        return m;
    }
    let mut rr = r;
    match pick {
        Rarity::Chain(q) => {
            m.rarity = q.least.min(MAX_RARITY);
            for &o in &q.odds[m.rarity as usize..] {
                rr = mix(rr);
                if below(rr, 100) >= o {
                    break;
                }
                m.rarity += 1;
            }
        }
        Rarity::Ppm(p) => {
            rr = mix(rr);
            m.rarity = crate::progression::pick_ppm(&p, rr).min(MAX_RARITY);
        }
    }
    if e == Enchants::None {
        return m;
    }
    // An awakened weapon's signature is its one unique: the other three are plain.
    let awaken = m.rarity == MAX_RARITY && slot == WEAPON && family.is_some_and(|f| f < 8);
    let plain = if awaken { 3 } else { m.rarity as usize };
    for i in 0..plain {
        rr = mix(rr ^ i as u64);
        if let Some(en) = new_enchant(slot, tier, &m, m.rarity >= 3 && !awaken && e == Enchants::Full, rr) {
            m.ench[i] = en;
        }
    }
    if awaken {
        m.ench[3] = Ench { kind: AWAKENED_BASE + family.unwrap_or(0) % 8, grade: 4 };
    }
    m
}

/// A plain item (`def_gear`) given a rarity by `q` and enchantments by `e`, from roll `r`:
/// how a dungeon table row or a pool finishes what it gives (`loot::Finish`). Not gear: as is.
pub fn finish(base: Gear, q: crate::loot::Quality, e: crate::loot::Enchants, r: u64) -> Gear {
    let Some(it) = item(base) else { return base };
    if it.slot > RING {
        return base;
    }
    let mut m = roll_mods_q((it.slot == WEAPON).then_some(it.kind), it.slot, it.tier, q, e, r);
    m.variant = it.mods.variant;
    m.ext = it.mods.ext;
    plain_gear(base) | m.pack()
}

/// May an item with these enchantments take one more of kind `k`? Not twice the same, and
/// at most one of each category but `Other`.
fn allowed(m: &Mods, k: u8) -> bool {
    let d = &ENCHANTS[k as usize];
    !m.iter().any(|e| e.kind == k || (d.cat != Cat::Other && (e.def().cat == d.cat || d.unique() && e.def().unique())))
}

/// A fresh enchantment this item may take: one of its slot that `allowed` lets it have; a
/// unique only on a Legendary or Divine.
fn new_enchant(slot: u8, tier: u8, m: &Mods, legendary: bool, r: u64) -> Option<Ench> {
    new_enchant_luck(slot, tier, m, legendary, 0, r)
}

/// `new_enchant` with luck for the grade: 0 the lesser of two rolls, 1 one roll, 2 the
/// greater of two (a better enchanting table).
fn new_enchant_luck(slot: u8, tier: u8, m: &Mods, legendary: bool, luck: u8, r: u64) -> Option<Ench> {
    let pool: Vec<u8> = (1..ENCHANTS.len() as u8)
        .filter(|&k| {
            let d = &ENCHANTS[k as usize];
            d.slots & (1 << slot) != 0 && d.cat != Cat::Awakened && (d.cat != Cat::Unique || legendary) && allowed(m, k)
        })
        .collect();
    if pool.is_empty() {
        return None;
    }
    // Uniques are rare even on a Legendary: one draw in four may pick from them.
    let uniques: Vec<u8> = pool.iter().copied().filter(|&k| ENCHANTS[k as usize].unique()).collect();
    let plain: Vec<u8> = pool.iter().copied().filter(|&k| !ENCHANTS[k as usize].unique()).collect();
    let from = if !uniques.is_empty() && (below(mix(r ^ 0x0E), 4) == 0 || plain.is_empty()) { &uniques } else { &plain };
    let kind = from[below(r, from.len() as u32) as usize];
    // Grades lean low: the lesser of two rolls up to the tier's cap.
    let cap = max_grade(tier) as u32;
    let (a, b) = (below(mix(r ^ 0x6A), cap), below(mix(r ^ 0x6B), cap));
    let grade = 1 + match luck {
        0 => a.min(b),
        1 => a,
        _ => a.max(b),
    } as u8;
    Some(Ench { kind, grade })
}

/// The Smith's upgrade: the weapon goes up a tier, keeps its enchantments, and grows. One
/// enchantment below the new tier's cap gains a grade; one time in four (or always when
/// there is nothing to grow) the item gains a rarity and a new enchantment.
pub fn smith_upgrade(g: Gear, new_base: Gear, r: u64) -> Gear {
    let Some(it) = item(with_base(g, new_base)) else { return g };
    let mut m = it.mods;
    let cap = max_grade(it.tier);
    let growable: Vec<usize> = (0..MAX_ENCHANTS).filter(|&i| m.ench[i].kind != 0 && !m.ench[i].def().unique() && m.ench[i].grade < cap).collect();
    if m.rarity < 3 && (growable.is_empty() || below(mix(r ^ 0x5A), 4) == 0) {
        m.rarity += 1;
        if let (Some(free), Some(e)) = (m.ench.iter().position(|e| e.kind == 0), new_enchant(it.slot, it.tier, &m, m.rarity >= 3, mix(r))) {
            m.ench[free] = e;
        }
    } else if !growable.is_empty() {
        m.ench[growable[below(r, growable.len() as u32) as usize]].grade += 1;
    }
    // A weapon's variant belongs to its tier: the reworked weapon is the new tier's standard
    // gun. An ability's style is no tier's and stays.
    if it.slot == WEAPON {
        m.variant = 0;
    }
    gear_of(it.id) | m.pack()
}

/// The forge in the hideout: the item goes up one rarity and stays itself. The new slot gets
/// a new enchantment (on a weapon made Divine, its family's awakened signature), and one
/// enchantment it already has grows a grade where it can.
pub fn forge_rarity(g: Gear, r: u64) -> Gear {
    let Some(it) = item(g) else { return g };
    if it.slot > RING || it.mods.rarity >= MAX_RARITY {
        return g;
    }
    let mut m = it.mods;
    let cap = max_grade(it.tier);
    let growable: Vec<usize> = (0..MAX_ENCHANTS).filter(|&i| m.ench[i].kind != 0 && m.ench[i].def().cat != Cat::Awakened && !m.ench[i].def().unique() && m.ench[i].grade < cap).collect();
    if !growable.is_empty() {
        m.ench[growable[below(mix(r ^ 0x61), growable.len() as u32) as usize]].grade += 1;
    }
    m.rarity += 1;
    if let Some(free) = m.ench.iter().position(|e| e.kind == 0) {
        let awaken = m.rarity == MAX_RARITY && it.slot == WEAPON && it.kind < 8 && !m.iter().any(|e| e.def().cat == Cat::Awakened);
        let e = if awaken { Some(Ench { kind: AWAKENED_BASE + it.kind % 8, grade: 4 }) } else { new_enchant(it.slot, it.tier, &m, m.rarity >= 3, mix(r)) };
        if let Some(e) = e {
            m.ench[free] = e;
        }
    }
    gear_of(it.id) | m.pack()
}

/// The Smith's reroll: the same rarity, new enchantments.
pub fn reroll(g: Gear, r: u64) -> Gear {
    reroll_luck(g, 0, r)
}

/// The enchanting table's reroll: the same rarity, new enchantments, grades leaning by `luck`
/// (see `new_enchant_luck`).
pub fn reroll_luck(g: Gear, luck: u8, r: u64) -> Gear {
    let Some(it) = item(g) else { return g };
    let mut m = Mods { rarity: it.mods.rarity, variant: it.mods.variant, ext: it.mods.ext, ..Mods::default() };
    // An awakened signature stays where it is; the rest roll again.
    let keep: Vec<usize> = (0..MAX_ENCHANTS).filter(|&i| it.mods.ench[i].kind != 0 && it.mods.ench[i].def().cat == Cat::Awakened).collect();
    for &i in &keep {
        m.ench[i] = it.mods.ench[i];
    }
    for i in (0..m.rarity as usize).filter(|i| !keep.contains(i)) {
        if let Some(e) = new_enchant_luck(it.slot, it.tier, &m, m.rarity >= 3, luck, mix(r ^ (i as u64 + 1) * 0x9E37)) {
            m.ench[i] = e;
        }
    }
    gear_of(it.id) | m.pack()
}

/// The Smith's price in gold: to upgrade a weapon from `tier`, or to reroll one of `tier`.
pub fn forge_cost(tier: u8, reroll: bool) -> i64 {
    let k = crate::town::GOLD_SCALE;
    if reroll { 80 * k * (tier as i64 + 1) } else { 150 * k * (tier as i64 + 1) * (tier as i64 + 1) }
}

/// The gear tier a monster of danger `tier` usually drops: T0 in the first two rings, T6
/// only in the tenth. Spread out so every couple of rings brings a new tier. Danger past 10
/// (dungeons with a `danger`) climbs on to T10.
pub const fn gear_tier_for(tier: u8) -> u8 {
    // Austin, integration review 2: T7 Elite at danger 11-13, T8 Ascendant 14-16, T9 Relic
    // 17-19, T10 Transcendent at 20. The roll in `drop_for` makes neighbouring bands overlap.
    if tier > 10 {
        return match tier {
            11..=13 => 7,
            14..=16 => 8,
            17..=19 => 9,
            _ => MAX_TIER,
        };
    }
    let t = if tier == 0 { 0 } else { tier - 1 };
    t * WILD_TOP_TIER / 9
}

/// An ability's tier for gear of tier `t`: the same up to T5, then slower (T10 gear, T8).
pub const fn ability_tier_for(t: u8) -> u8 {
    let a = if t <= 5 { t } else { 5 + (t - 5) * 3 / 5 };
    if a > ABILITY_MAX_TIER { ABILITY_MAX_TIER } else { a }
}

/// A ring's tier for gear of tier `t`: half, up to Mythril.
pub const fn ring_tier_for(t: u8) -> u8 {
    if t / 2 > RING_MAX_TIER { RING_MAX_TIER } else { t / 2 }
}

/// In percent: how often a monster drops gear at all, by ring (1-10). Low enough that a new
/// tier is an event; rises in the dangerous rings. Bosses always drop.
pub const GEAR_DROP_PCT: [u32; crate::loot::RING_COUNT] = crate::loot::GEAR_PCT;
/// In percent: how often a monster drops a potion (into the loot bag), by ring.
pub const POTION_DROP_PCT: [u32; crate::loot::RING_COUNT] = crate::loot::POTION_PCT;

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

use crate::class::{ARCHER, BARD, DEATH_KNIGHT, GUNSLINGER, KNIGHT, NINJA, PALADIN, ROGUE, SOLDIER, WIZARD};
pub const LOOT_BIAS: [LootBias; 7] = [
    LootBias { slots: [35, 30, 20, 15], classes: &[] },
    // Hides and teeth: leather, bows and charms.
    LootBias { slots: [25, 40, 15, 20], classes: &[ARCHER, BARD, ROGUE] },
    // Goblins, orcs and trolls: crude blades and plate.
    LootBias { slots: [45, 30, 15, 10], classes: &[KNIGHT, DEATH_KNIGHT, PALADIN, NINJA] },
    // Renegades, bandits and soldiers: guns, grenades, riot gear.
    LootBias { slots: [45, 25, 20, 10], classes: &[SOLDIER, GUNSLINGER, ROGUE, NINJA] },
    // The dead: grave goods and what the city's police and army left behind.
    LootBias { slots: [30, 30, 25, 15], classes: &[DEATH_KNIGHT, PALADIN, SOLDIER] },
    // Demons: cursed relics, skulls and rings.
    LootBias { slots: [30, 20, 25, 25], classes: &[DEATH_KNIGHT, PALADIN, WIZARD] },
    // Rift-born things: rings and abilities.
    LootBias { slots: [20, 15, 30, 35], classes: &[WIZARD, BARD] },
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
    let q = if boss { crate::loot::Q_BOSS } else { crate::loot::Q_ORDINARY };
    drop_for_q(tier, boss, for_class, theme, crate::loot::GearFinish { q, e: crate::loot::Enchants::Full }, r)
}

/// `drop_for` with the rarity distribution and enchantment eligibility given (`gear`), as a
/// loot configuration or a dungeon's rule says (`loot::LootConfig::kill_rules`). With the
/// ordinary profile (the boss profile for a boss) and full enchantments it is `drop_for`, bit
/// for bit.
pub fn drop_for_q(tier: u8, boss: bool, for_class: Option<u8>, theme: u8, gear: crate::loot::GearFinish, r: u64) -> Gear {
    drop_for_with(tier, boss, for_class, theme, Rarity::Chain(gear.q), gear.e, r)
}

/// `drop_for_q` with the rarity from an absolute table row (parts per million, Common to
/// Divine: `progression::RarityTable::row`) instead of chained odds: the S59 candidate for
/// ordinary equipment, off by default. Tier, slot, class, variant and enchantments are drawn
/// exactly as `drop_for_q` draws them from the same `r`.
pub fn drop_for_ppm(tier: u8, boss: bool, for_class: Option<u8>, theme: u8, ppm: [u32; 5], e: crate::loot::Enchants, r: u64) -> Gear {
    drop_for_with(tier, boss, for_class, theme, Rarity::Ppm(ppm), e, r)
}

fn drop_for_with(tier: u8, boss: bool, for_class: Option<u8>, theme: u8, pick: Rarity, e: crate::loot::Enchants, r: u64) -> Gear {
    let base_t = gear_tier_for(tier);
    let roll = below(mix(r ^ 0x71E2), 100);
    let t = match roll {
        // Past danger 10 a boss does not drop a whole tier higher: it never drops the tier
        // below, and drops the tier above four times as often.
        0..=59 if tier > 10 && boss => base_t,
        _ if tier > 10 && boss => base_t + 1,
        0..=24 => base_t.saturating_sub(1),
        25..=89 => base_t,
        _ => base_t + 1,
    };
    // Up to danger 10 ordinary monsters stop at T6; bosses reach T7, now and then T8.
    let cap = if tier <= 10 { WILD_TOP_TIER + 2 * boss as u8 } else { MAX_TIER };
    let t = (t + (boss && tier <= 10) as u8).min(cap);
    let bias = &LOOT_BIAS[(theme as usize).min(LOOT_BIAS.len() - 1)];
    let class = themed_class(for_class, bias, 40, r);
    let base = piece(class, t, bias.slots, r);
    let it = item(base).expect("dropped items exist");
    let family = (it.slot == WEAPON).then_some(it.kind);
    let mut m = roll_mods_with(family, it.slot, it.tier, pick, e, mix(r ^ 0x00D5));
    // Now and then a weapon drops as another gun of its kind and tier.
    if let Some(f) = family {
        let vs: Vec<u8> = variants_at(f, it.tier).collect();
        if !vs.is_empty() && below(mix(r ^ 0x7A21), VARIANT_ODDS) == 0 {
            m.variant = vs[(r >> 40) as usize % vs.len()];
        }
    }
    // Now and then an ability item drops in another style.
    if it.slot == ABILITY && below(mix(r ^ 0x57E1), STYLE_ODDS) == 0 {
        m.variant = 1 + below(mix(r ^ 0x57E2), crate::class::STYLES as u32) as u8;
    }
    base | m.pack()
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
        0 => weapon_drop(class, t, r),
        1 => armor(class, t),
        2 => ability(class, ability_tier_for(t)),
        _ => ring((r >> 14 & 7) as u8, ring_tier_for(t)),
    }
}

/// The realm's last boss: what closing a realm is for. Three pieces, all of the top tier:
///
/// - one for the killer's class, at least Rare, Legendary half the time;
/// - one for any class (to wear or to sell on the Market), at least Uncommon;
/// - one more for the killer's class, at least Uncommon.
///
/// A Legendary here may carry a unique enchantment one draw in four, as anywhere. All three
/// are `FINAL_TIER` (abilities and rings lower, as for every drop).
pub fn drop_final_boss(for_class: Option<u8>, r: u64) -> [Gear; 3] {
    drop_final_boss_with(for_class, false, r)
}

/// `drop_final_boss`, or with `finale` (REV-012 candidate `--abyss-finale`) the rarities from
/// `progression::FINALE_OWN` / `FINALE_OTHER`. Class, slot and enchantments are drawn exactly
/// as without it from the same `r`.
pub fn drop_final_boss_with(for_class: Option<u8>, finale: bool, r: u64) -> [Gear; 3] {
    let bias = &LOOT_BIAS[LOOT_ANY as usize];
    let mut out = [0; 3];
    use crate::loot::{Q_FINAL_OTHER, Q_FINAL_OWN_BEST};
    use crate::progression::{FINALE_OTHER, FINALE_OWN};
    for (i, (own_pct, q, row)) in [(100, Q_FINAL_OWN_BEST, FINALE_OWN), (0, Q_FINAL_OTHER, FINALE_OTHER), (100, Q_FINAL_OTHER, FINALE_OTHER)].into_iter().enumerate() {
        let rr = mix(r ^ (0xF1A1 + i as u64 * 0x9E37));
        let class = themed_class(for_class, bias, own_pct, rr);
        let base = piece(class, FINAL_TIER, bias.slots, rr);
        let it = item(base).expect("dropped items exist");
        let pick = if finale { Rarity::Ppm(row) } else { Rarity::Chain(q) };
        out[i] = base | roll_mods_with((it.slot == WEAPON).then_some(it.kind), it.slot, it.tier, pick, crate::loot::Enchants::Full, mix(rr ^ 0x00D5)).pack();
    }
    out
}

/// PC-04 (`--older-dungeon-loot`): the one piece a looter gets from a stage boss of the Abyss:
/// for their own class, `FINAL_TIER` like the throne's (abilities and rings lower, as for every
/// drop), its rarity from `row` (`progression::ABYSS_STAGE_PIECE`: no Legendary, no Divine).
pub fn drop_stage_piece(for_class: Option<u8>, row: crate::progression::Ppm, r: u64) -> Gear {
    let bias = &LOOT_BIAS[LOOT_ANY as usize];
    let rr = mix(r ^ 0x57A6E);
    let base = piece(themed_class(for_class, bias, 100, rr), FINAL_TIER, bias.slots, rr);
    let it = item(base).expect("dropped items exist");
    base | roll_mods_with((it.slot == WEAPON).then_some(it.kind), it.slot, it.tier, Rarity::Ppm(row), crate::loot::Enchants::Full, mix(rr ^ 0x00D5)).pack()
}

/// One kill of a world event's boss in this many drops an Untiered item (per player who
/// shares the loot; a holiday season's boss twice as often). The Abyss's last boss: one in
/// `UT_FINAL_ODDS` for each player rewarded. Claude's first pass, open to Austin's tuning.
pub const UT_EVENT_ODDS: u32 = 400;
pub const UT_FINAL_ODDS: u32 = 1_000;

/// An Untiered item: the killer's class's three times in five, else anyone's. At least Rare.
pub fn drop_untiered(for_class: Option<u8>, r: u64) -> Gear {
    let class = match for_class {
        Some(c) if below(mix(r ^ 0x07A1), 5) < 3 => c,
        _ => crate::class::PLAYABLE[(r >> 9) as usize % crate::class::PLAYABLE.len()],
    };
    let pool = ut_pool(class);
    let weights: Vec<u32> = pool.iter().map(|e| e.1).collect();
    let base = pool[crate::loot::pick(&weights, mix(r ^ 0x07A2)).unwrap_or(0)].0;
    let it = item(base).expect("untiered items exist");
    let q = crate::loot::Q_UNTIERED;
    base | roll_mods_for((it.slot == WEAPON).then_some(it.kind), it.slot, it.tier, q.odds, q.least, mix(r ^ 0x07A3)).pack()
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

// ---- Loot bags ---------------------------------------------------------------------------
//
// Austin (2026-12-12): a bag's colour says how good the best thing in it is. From least to
// most: brown, pink, purple, the egg basket, cyan, blue, gold (keys), orange, red, white.
// Every bag is personal (only its owner sees it). The best three last twice as long.

pub const BAG_BROWN: u8 = 0;
pub const BAG_PINK: u8 = 1;
pub const BAG_PURPLE: u8 = 2;
pub const BAG_EGG: u8 = 3;
pub const BAG_CYAN: u8 = 4;
pub const BAG_BLUE: u8 = 5;
pub const BAG_GOLD: u8 = 6;
pub const BAG_ORANGE: u8 = 7;
pub const BAG_RED: u8 = 8;
pub const BAG_WHITE: u8 = 9;
/// The prop sheet's frame names, in the order above (`content/sprites/props/bags.png`).
pub const BAG_NAMES: [&str; 10] = ["brown", "pink", "purple", "egg", "cyan", "blue", "gold", "orange", "red", "white"];

/// Which bag one item asks for: the higher of what its tier (or kind) and its rarity ask.
///
/// - brown: materials, healing and mana draughts, T0-T1 gear;
/// - pink: tinctures, T2 gear, T0 rings;
/// - purple: T3 gear, T1 rings, anything Uncommon;
/// - egg basket: pet eggs;
/// - cyan: T4 gear, T2 rings, anything Rare;
/// - blue: T5 gear, T3 rings, elixirs;
/// - gold: dungeon keys;
/// - orange: T6 gear, the top tier;
/// - red: anything Legendary;
/// - white: anything Divine, the Gold Pouch and the Bank Expansion.
pub fn bag_color_of(it: &Item) -> u8 {
    let by_kind = match it.slot {
        KEY => BAG_GOLD,
        POTION if it.kind >= 2 => BAG_PINK,
        POTION | MATERIAL | RESOURCE | TOOL | FOOD => BAG_BROWN,
        PLAN => BAG_CYAN,
        RECALL => BAG_PINK,
        COIN => BAG_GOLD,
        TOKEN if it.kind >= 2 => BAG_EGG,
        TOKEN => BAG_WHITE,
        ELIXIR => BAG_BLUE,
        // T7 and up (rings T4 and up) are orange, T9 and up red, Untiered white.
        _ if it.untiered() => BAG_WHITE,
        RING => [BAG_PINK, BAG_PURPLE, BAG_CYAN, BAG_BLUE, BAG_ORANGE, BAG_RED][(it.tier as usize).min(5)],
        _ => [BAG_BROWN, BAG_BROWN, BAG_PINK, BAG_PURPLE, BAG_CYAN, BAG_BLUE, BAG_ORANGE, BAG_ORANGE, BAG_ORANGE, BAG_RED, BAG_RED][(it.tier as usize).min(10)],
    };
    let by_rarity = [BAG_BROWN, BAG_PURPLE, BAG_CYAN, BAG_RED, BAG_WHITE][(it.mods.rarity as usize).min(4)];
    by_kind.max(by_rarity)
}

/// A bag's colour: that of the best item in it.
pub fn bag_color(items: &[Gear]) -> u8 {
    items.iter().filter_map(|&g| item(g)).map(|it| bag_color_of(&it)).max().unwrap_or(BAG_BROWN)
}

/// Every bag but a plain brown one stays longer: 5 minutes against 2 (Austin, 2026-12-13).
pub fn bag_lasts_long(color: u8) -> bool {
    color != BAG_BROWN
}

/// Everything a weapon does when fired, from its class and its enchantments. The server
/// fires with this and the client predicts with it, so both agree.
// ---- Caps ---------------------------------------------------------------------------------

/// How much of an effect all worn items together can give before the rest counts for half,
/// up to half again as much (`class::soft_cap`): one top roll reaches the cap, stacking the
/// same effect on every slot gives little more. Balance pass 2026-12-13 (Austin: a Paladin
/// with an enchanted ring and sword outhealed the last boss standing still). Stat bonuses
/// are not capped (Austin 2026-12-13); a class's own stats are (`class::base_cap`). Effects not listed are not capped
/// (most can only roll on one slot).
pub const fn effect_cap(e: Effect) -> Option<i32> {
    match e {
        Damage => Some(40),
        FireRate => Some(30),
        Range => Some(40),
        Crit => Some(25),
        LifeSteal => Some(6),
        ManaLeech => Some(3),
        Stun => Some(20),
        Execute => Some(60),
        Slayer => Some(40),
        Potency => Some(35),
        Thrift => Some(30),
        Haste => Some(30),
        StatMod => Some(15),
        RegenHp => Some(6),
        RegenMp => Some(4),
        Xp => Some(25),
        // Each piece rolls at most `LOOT_ENCHANT_MAX`; four pieces add up in full.
        Loot => Some(4 * LOOT_ENCHANT_MAX as i32),
        Inflict(_) => Some(15),
        KillHeal => Some(5),
        Relative(_) => Some(30),
        Convert(_, _) => Some(30),
        _ => None,
    }
}

/// `v` of effect `e` after its cap.
pub fn capped(e: Effect, v: i32) -> i32 {
    match effect_cap(e) {
        Some(c) => crate::class::soft_cap(v, c),
        None => v,
    }
}

/// The ability an ability item gives this class: its style (`class::ABILITY_STYLES`), or
/// the standard one with no item or the standard style.
pub fn worn_ability(class_id: u8, worn: Gear) -> &'static crate::class::Ability {
    let style = item(worn).filter(|i| i.slot == ABILITY).map_or(0, |i| i.mods.variant);
    crate::class::ability_style(class_id, style)
}

/// One ability drop in this many comes in another style (one of `class::STYLES`, evenly).
pub const STYLE_ODDS: u32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FireSpec {
    pub shots: u8,
    pub spread: crate::fx::Angle,
    pub rate_pct: u32,
    /// Shot life, in percent of the shot type's own.
    pub life_pct: u32,
    pub pierce: bool,
    /// The weapon's own projectile (its row's `pattern.shot`), if it has one.
    pub shot: Option<u16>,
    /// Damage of each shot, in percent of the usual (a row's `pattern.damage_pct`).
    pub dmg_pct: u32,
}

/// Does this weapon, in this class's hands, fire in a way other clients cannot tell from the
/// attack counter? Another family than the class's own, or a weapon with its own pattern:
/// its volleys are sent as events.
pub fn fires_as_event(class_id: u8, worn_weapon: Gear) -> bool {
    crate::class::other_family(class_id, worn_weapon).is_some() || crate::itemdef::pattern_of(worn_weapon).is_some()
}

/// How far this weapon's shots fly in this class's hands, before enchantments: its own
/// projectile's reach where its row has a pattern, else the wielder's.
pub fn weapon_reach(content: &crate::content::Content, class_id: u8, worn_weapon: Gear) -> crate::fx::Fx {
    match crate::itemdef::pattern_of(worn_weapon).and_then(|p| p.shot) {
        Some(shot) => content.shot(shot).range(),
        None => crate::class::wielded(class_id, worn_weapon).range(content),
    }
}

pub fn fire_spec(class_id: u8, worn_weapon: Gear) -> FireSpec {
    let w = crate::class::wielded(class_id, worn_weapon);
    let m = item(worn_weapon).map_or(Mods::default(), |i| i.mods);
    let twin = m.has(Effect::Twin);
    // The weapon's own pattern (`items.json`), where its row has one: it replaces the
    // wielder's shot count and spread and scales rate, damage and reach.
    let p = crate::itemdef::pattern_of(worn_weapon);
    let (shots, spread) = (p.and_then(|p| p.shots).unwrap_or(w.shots), p.and_then(|p| p.spread).unwrap_or(w.spread));
    let (rate, mut dmg, range) = p.map_or((100, 100, 100), |p| (p.rate_pct as u32, p.damage_pct as u32, p.range_pct as u32));
    // A pattern that fires fewer shots than the wielder's own weapon (bug B2): its damage was
    // set against the family's lightest wielder, so a wielder whose own volley has more shots
    // keeps its volley's worth (Riftreaver: the Paladin's one slash is the measure, the Death
    // Knight's, Warrior's and Samurai's three blades become one blade three times as heavy).
    if let Some(ps) = p.and_then(|p| p.shots).filter(|&ps| ps < w.shots) {
        dmg = dmg * w.shots as u32 / fewest_shots(worn_weapon).max(ps).max(1) as u32;
    }
    FireSpec {
        shots: shots + twin as u8,
        spread: if twin && spread == 0 { (8 * 65536 / 360) as crate::fx::Angle } else { spread },
        rate_pct: (w.rate_pct * rate / 100 * (100 + capped(Effect::FireRate, m.sum(Effect::FireRate)).max(-50) as u32) / 100).max(1),
        life_pct: (100 + capped(Effect::Range, m.sum(Effect::Range)).max(0) as u32) * range / 100,
        pierce: m.has(Effect::Pierce) || p.is_some_and(|p| p.pierce),
        shot: p.and_then(|p| p.shot),
        dmg_pct: dmg,
    }
}

/// The fewest shots any playable class fires with this weapon's family in its own hands (its
/// lightest wielder): what an item pattern's damage is measured against.
pub fn fewest_shots(worn_weapon: Gear) -> u8 {
    item(worn_weapon).map_or(1, |it| crate::class::PLAYABLE.iter().filter(|&&c| it.fits(c, WEAPON)).map(|&c| crate::class::wielded(c, worn_weapon).shots).min().unwrap_or(1))
}

/// An ability's mana cost and cooldown after the worn ability item's enchantments.
pub fn ability_cost(class_id: u8, worn: Gear) -> (u16, u16) {
    let a = worn_ability(class_id, worn);
    let m = item(worn).map_or(Mods::default(), |i| i.mods);
    let cost = a.cost as u32 * (100 - capped(Effect::Thrift, m.sum(Effect::Thrift)).clamp(-100, 60)) as u32 / 100;
    let cd = a.cooldown as u32 * (100 - capped(Effect::Haste, m.sum(Effect::Haste)).min(60).max(0)) as u32 / 100;
    (cost as u16, cd.max(1) as u16)
}

#[cfg(test)]
mod tests {

    /// NPE-10: "Iron Ore" is one item, whether it dropped from a kill or came out of an iron
    /// vein, and no other stackable shares a material's or resource's name.
    #[test]
    fn iron_ore_is_one_item_with_one_name() {
        assert_eq!(ore(1, 1), material(1, 1));
        assert_eq!(item(ore(1, 1)).unwrap().name(), "Iron Ore");
        let mut names: Vec<String> = (0..3u8).map(|k| item(material(k, 1)).unwrap().name()).chain((0..RESOURCES as u8).map(|k| item(resource(k, 1)).unwrap().name())).collect();
        let n = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), n, "two stackables share a name");
        assert_eq!(item(ore(1, 1)).unwrap().describe(), item(ore(0, 1)).unwrap().describe(), "iron ore reads like copper ore");
    }
    use super::*;

    /// Every Untiered item's tooltip stat line is its own (stability pass: it showed the first
    /// item sharing its id, so the Architect's Seal read "+180 HP  +8 DEF").
    #[test]
    fn every_untiered_tooltip_shows_its_own_stats() {
        let mut wrong = Vec::new();
        for slot in [WEAPON, ABILITY, ARMOR, RING] {
            for family in 0..=UT_RING_KIND.max(16) {
                for n in 0..64u8 {
                    let Some(g) = ut(slot, family, n) else { continue };
                    let Some(it) = item(g) else { continue };
                    let want = it.bonus().iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, v)| format!("+{} {}", v, crate::class::STAT_NAMES[i])).collect::<Vec<_>>().join("  ");
                    if slot != WEAPON && slot != ABILITY && it.describe() != want {
                        wrong.push(format!("{}: {} vs {}", it.name(), it.describe(), want));
                    }
                }
            }
        }
        assert!(wrong.is_empty(), "{} wrong: {:?}", wrong.len(), &wrong[..wrong.len().min(5)]);
    }

    /// Gold coins (Austin, 2026-12-12): any amount in one stack, labelled as OSRS does.
    #[test]
    fn coins_stack_and_label() {
        assert_eq!(coins_of(coins(1)), Some(1));
        assert_eq!(coins_of(coins(COIN_MAX)), Some(COIN_MAX));
        assert_eq!(coins_of(coins(COIN_MAX + 5)), Some(COIN_MAX), "capped");
        assert_eq!(coins(0), 0);
        assert_eq!(coins_of(material(0, 5)), None);
        let it = item(coins(1234)).unwrap();
        assert_eq!((it.slot, it.name()), (COIN, "Coins".to_string()));
        assert_eq!(bank_stack(coins(50)), None, "coins never take a bank slot");
        assert_eq!(coin_label(99_999), ("99999".to_string(), 0xFFFF00));
        assert_eq!(coin_label(100_000), ("100K".to_string(), 0xFFFFFF));
        assert_eq!(coin_label(9_999_999), ("9999K".to_string(), 0xFFFFFF));
        assert_eq!(coin_label(12_345_678), ("12M".to_string(), 0x00FF80));
        assert_eq!(coin_label(999_999_999), ("999M".to_string(), 0x00FF80));
        assert_eq!(coin_label(COIN_MAX), ("2.1B".to_string(), 0x00FF80));
        assert_eq!(coin_label(1_000_000_000), ("1B".to_string(), 0x00FF80));
        assert_eq!([1, 100, 10_000, 100_000, 1_000_001].map(coin_look), [0, 1, 2, 3, 4]);
        assert_eq!(group(1_234_567), "1,234,567");
        // PRR-005 UIA-04: short labels up to the largest gold the UI can see.
        assert_eq!(short_gold(950), "950");
        assert_eq!(short_gold(1_250_000), "1.25M");
        assert_eq!(short_gold(999_000_000_000), "999B");
        assert_eq!(short_gold(3_500_000_000_000), "3.5T");
        assert_eq!(short_gold(-2_500), "-2.5K");
        assert_eq!(short_gold(i64::MAX), "9.22Qi");
        assert_eq!(short_gold(i64::MIN), "-9.22Qi");
        assert_eq!(short_gold_u(u64::MAX), "18.4Qi");
        assert!([1u64, 999, 1_000, 999_999, 1 << 40, 1 << 50, 1 << 60, u64::MAX].iter().all(|&n| short_gold_u(n).len() <= 6));
        assert!(!crate::town::tradeable(coins(10)), "gold is never a Market listing");
        assert_eq!(crate::town::default_price(coins(10)), 0);
    }

    /// Stacks hold up to 999 at bit 40; an old save's stack size at bit 56 still reads, and
    /// rewriting it moves it to the new place.
    #[test]
    fn stacks_of_999_and_old_saves() {
        let full = material(1, STACK_MAX);
        assert_eq!((stack_count(full), material_of(full)), (999, Some(1)));
        let old = (MATERIAL_ITEM + 2) as Gear | (50 << 56);
        assert_eq!((stack_count(old), material_of(old)), (50, Some(2)));
        assert_eq!(with_stack(old, 51), material(2, 51));
    }

    /// A reskinned gun keeps its stats, packs and unpacks, has its own name, turns up in
    /// drops now and then, survives a reroll, and the Smith's upgrade makes it standard.
    #[test]
    fn weapon_variants() {
        for (f, t, name, _) in WEAPON_VARIANTS {
            let v = variants_at(f, t).find(|&v| variant_def(f, v).unwrap().2 == name).unwrap();
            let class = WEAPON_FAMILY.iter().position(|&k| k == f).unwrap() as u8;
            let base = weapon(class, t);
            let m = Mods { variant: v, rarity: 2, ench: [Ench { kind: 1, grade: 1 }, Ench::default(), Ench::default(), Ench::default()], ext: 0 };
            let g = base | m.pack();
            let it = item(g).unwrap();
            assert_eq!(it.mods, m);
            assert_eq!(it.name(), item(base | Mods { variant: 0, ..m }.pack()).unwrap().name().replace(&item(base).unwrap().name(), name));
            assert_eq!(item(reroll(g, 7)).unwrap().mods.variant, v);
            if t < MAX_TIER {
                assert_eq!(item(smith_upgrade(g, weapon(class, t + 1), 7)).unwrap().mods.variant, 0);
            }
        }
        let (mut plain, mut reskin) = (0, 0);
        for r in 0..40_000u64 {
            let it = item(drop_for((r % 10) as u8, true, Some(4), 0, mix(r))).unwrap();
            if it.slot == WEAPON && variants_at(it.kind, it.tier).next().is_some() {
                if it.mods.variant == 0 { plain += 1 } else { reskin += 1 }
            }
        }
        assert!(reskin > 0 && reskin * 3 < plain, "{reskin} reskins, {plain} plain");
    }

    #[test]
    fn ids_round_trip_and_fit_their_class() {
        for class in 0..8 {
            for tier in 0..=MAX_TIER {
                let at = tier.min(ABILITY_MAX_TIER);
                for (id, slot, t) in [(weapon(class, tier), WEAPON, tier), (ability(class, at), ABILITY, at), (armor(class, tier), ARMOR, tier)] {
                    let it = item(id).unwrap();
                    assert_eq!((it.slot, it.tier), (slot, t));
                    assert_eq!(it.gear(), id, "round trip");
                    assert!(it.fits(class, slot));
                    assert!(!it.fits(class, (slot + 1) % 4));
                    assert!(!it.name().is_empty());
                }
            }
            assert!(!item(weapon(class, 0)).unwrap().fits((class + 1) % 8, WEAPON));
        }
        // Saved characters hold these numbers. They are never renumbered: new items take new ids.
        // (Slot 0 is the Paladin now, in plate: robes, from 65, are no class's any more.)
        assert_eq!((weapon(5, 0), ability(0, 0), armor(0, 0), ring(0, 0), key(0)), (158, 33, 73, 89, 121));
        // Paladins and Death Knights share greatswords; an old blade (id 1..) loads as the
        // Sword of its tier (2026-12-14; a greatsword before that).
        assert_eq!(weapon(0, 3), weapon(5, 3));
        let old = item(4u8 as Gear | Mods { variant: 0, rarity: 1, ench: [Ench { kind: 1, grade: 1 }, Ench::default(), Ench::default(), Ench::default()], ext: 0 }.pack()).unwrap();
        assert_eq!((old.id as Gear, old.mods.rarity), (weapon(1, 3), 1));
        assert!(old.fits(0, WEAPON) && old.fits(1, WEAPON) && old.fits(5, WEAPON));
        assert_eq!((weapon(4, 0), ability(4, 0), weapon(7, 6), ability(7, 6)), (142, 150, 196, 204));
        assert_eq!((weapon(3, 6), ability(3, 5), armor(3, 6), ring(7, 3), key(4)), (31, 62, 87, 120, 125));
        assert_eq!((HEALTH_POTION, MANA_POTION), (140, 141));
        assert_eq!(item(0u8), None);
        assert_eq!(item(220u8), None);
        assert!(item(205u8).unwrap().untiered(), "a family's eighth id is its Untiered item");
        assert_eq!(item(ring(ATT as u8, 2)).unwrap().bonus()[ATT], 6);
        let pot = item(HEALTH_POTION).unwrap();
        assert!(pot.slot == POTION && !pot.fits(1, WEAPON));
        for r in 0..2000u64 {
            assert!(item(drop_for((r % 10) as u8 + 1, r % 7 == 0, Some((r % 8) as u8), (r % 7) as u8, crate::rng::mix(r))).is_some());
        }
    }

    /// T7-T10 ride on the T6 ids and Untiered items on each family's eighth id: old ids read
    /// the same, every new piece round-trips, and nothing past a slot's top tier exists.
    #[test]
    fn high_tiers_and_untiered() {
        assert_eq!(weapon(KNIGHT, 6), 15);
        assert_eq!(base(weapon(KNIGHT, 9)), 15);
        assert_eq!(weapon(KNIGHT, 9) >> EXT_AT, 3);
        assert_eq!(item(weapon(KNIGHT, 10)).unwrap().name(), "Sword of Ages");
        assert_eq!(item(ring(ATT as u8, 5)).unwrap().name(), "Mythril Ring of ATT");
        assert_eq!(item(ring(HP as u8, 5)).unwrap().bonus()[HP], 320);
        // Past the top: none.
        assert_eq!(item(15u64 | 5 << EXT_AT), None);
        assert_eq!(item(ability(KNIGHT, 6) | 3 << EXT_AT), None);
        assert_eq!(item(weapon(KNIGHT, 3) | 1 << EXT_AT), None, "only the top id carries more tiers");
        // A rerolled, forged, upgraded or listed T9 stays T9.
        let g = weapon(ARCHER, 9) | roll_mods(WEAPON, 9, true, 7).pack();
        for h in [reroll(g, 3), forge_rarity(g, 4), plain_gear(g)] {
            assert_eq!(item(h).unwrap().tier, 9);
        }
        assert_eq!(item(smith_upgrade(weapon(ARCHER, 6), weapon(ARCHER, 7), 5)).unwrap().tier, 7);
        // Untiered: every class has some, they round-trip, show "UT" and are worth more.
        for c in crate::class::PLAYABLE {
            let all = ut_for(c);
            assert!(all.len() >= 2, "class {c}");
            for g in all {
                let it = item(g).unwrap();
                assert!(it.untiered() && it.fits(c, it.slot) && it.tier_label() == "UT");
                assert_eq!(it.gear(), g);
                assert!(UT_ITEMS.iter().any(|e| e.2 == it.name()));
            }
        }
        assert_eq!(item(weapon_id(1, 7) as Gear | 9u64 << EXT_AT), None, "no tenth Untiered sword");
        for r in 0..300u64 {
            let it = item(drop_untiered(Some(HUNTER), mix(r))).unwrap();
            assert!(it.untiered() && it.mods.rarity >= 2);
        }
        // Every piece in the catalogue is distinct and real.
        let all = all_gear();
        let mut seen = all.clone();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), all.len());
        assert!(all.iter().all(|&g| item(g).is_some()));
        assert!(all.iter().any(|&g| item(g).unwrap().tier == MAX_TIER));
        // Ring-10 bosses reach T8 now and then; nothing ordinary goes past T6.
        let tops: Vec<u8> = (0..4000u64).map(|r| item(drop_for(10, true, Some(1), LOOT_ANY, mix(r))).unwrap()).filter(|it| it.slot == WEAPON).map(|it| it.tier).collect();
        assert!(tops.contains(&8) && tops.iter().all(|&t| t <= 8));
    }

    /// Austin's acquisition ranges (integration review 2): each band's own tier is what it
    /// mostly drops, with the tier below and above now and then, and nothing further off.
    #[test]
    fn tiers_seven_to_ten_drop_by_danger() {
        assert_eq!((11..=20).map(gear_tier_for).collect::<Vec<_>>(), vec![7, 7, 7, 8, 8, 8, 9, 9, 9, 10]);
        for (danger, own) in [(11u8, 7u8), (13, 7), (14, 8), (16, 8), (17, 9), (19, 9), (20, 10)] {
            for boss in [false, true] {
                let mut seen = [0u32; MAX_TIER as usize + 1];
                for r in 0..4000u64 {
                    let it = item(drop_for(danger, boss, Some(1), LOOT_ANY, crate::rng::mix(r ^ (danger as u64) << 20))).unwrap();
                    if it.slot == WEAPON || it.slot == ARMOR {
                        seen[it.tier as usize] += 1;
                    }
                }
                let total: u32 = seen.iter().sum();
                let lo = if boss { own } else { own - 1 };
                let hi = (own + 1).min(MAX_TIER);
                assert!(seen.iter().enumerate().all(|(t, &n)| n == 0 || (lo as usize..=hi as usize).contains(&t)), "danger {danger} boss {boss}: {seen:?}");
                assert!(seen[own as usize] * 2 > total, "danger {danger}: its own tier is the usual drop");
                assert!(own == MAX_TIER || seen[own as usize + 1] > 0, "danger {danger}: the next tier now and then");
            }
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
            assert_eq!(top >= WILD_TOP_TIER, ring >= 9, "ring {ring}");
            assert!(top <= WILD_TOP_TIER, "ordinary monsters stop at T6");
        }
        // About 40% + 60%/8 of drops are for the killer's class.
        let mine = (0..4000u64).filter(|&r| {
            let it = item(drop_for(5, false, Some(6), LOOT_ANY, crate::rng::mix(r))).unwrap();
            it.slot != RING && it.fits(6, it.slot)
        }).count();
        assert!(mine > 1500 && mine < 2300, "{mine}");
    }

    #[test]
    fn ids_have_pages_and_old_gear_reads_the_same() {
        // Page 0 is the low byte, as before; a page sits in the top three bits.
        assert_eq!((gear_of(200), base(gear_of(200)), base(gear_of(0x3C8))), (200, 200, 0x3C8));
        assert_eq!(gear_of(0x3C8), 200 | 3 << PAGE_AT);
        // The tier byte keeps its five bits beside a page, and mods ride along.
        let g = Mods { rarity: 3, ext: 4, variant: 2, ..Mods::default() }.pack() | gear_of(0x1C8);
        assert_eq!((base(g), Mods::unpack(g).ext, Mods::unpack(g).rarity, Mods::unpack(g).variant), (0x1C8, 4, 3, 2));
        assert_eq!(plain_gear(g), gear_of(0x1C8) | 4 << EXT_AT | 2 << VARIANT_AT);
        assert_eq!(from_short_code(short_code(g)), gear_of(0x1C8) | 4 << EXT_AT);
        // Coins and the first stackables use every high bit for their own counts: page 0 always.
        assert_eq!(coins_of(coins(COIN_MAX)), Some(COIN_MAX));
        let old = MATERIAL_ITEM as Gear | 250 << 56;
        assert_eq!((base(old), stack_count(old)), (MATERIAL_ITEM as Id, 250));
        // A later page's stack keeps its page when its size changes.
        assert_eq!(base(with_stack(gear_of(0x210), 77)), 0x210);
        // Nothing on a later page reads as an old item by accident.
        for id in (256..=MAX_ID).filter(|&id| !page0_only(id as u8)) {
            if let Some(it) = item(gear_of(id)) {
                assert_eq!(it.id, id);
            }
        }
    }

    #[test]
    fn families_are_shared() {
        for c in crate::class::PLAYABLE {
            for t in 0..=MAX_TIER {
                for g in [weapon(c, t), ability(c, t.min(5)), armor(c, t)] {
                    let it = item(g).unwrap();
                    assert!(it.fits(c, it.slot) && it.wearers().contains(&c), "class {c} {g}");
                }
            }
        }
        assert_eq!(item(armor(KNIGHT, 3)).unwrap().wearers(), vec![PALADIN, KNIGHT, DEATH_KNIGHT, WARRIOR, SAMURAI]);
        assert_eq!(item(armor(ARCHER, 3)).unwrap().wearers(), vec![SOLDIER, ARCHER, GUNSLINGER, NINJA, ROGUE, ASSASSIN, WITCH, DRUID]);
        assert_eq!(item(armor(WIZARD, 3)).unwrap().wearers(), vec![WIZARD, BARD, PRIEST_CLASS, NECROMANCER, MAGE, SORCERER, SUMMONER]);
        assert_eq!(item(weapon(BARD, 3)).unwrap().wearers(), vec![ARCHER, BARD], "the Bard shares the Archer's bows");
        assert_eq!((item(weapon(WIZARD, 9)).unwrap().name(), item(ability(ROGUE, 0)).unwrap().name()), ("Riftstaff".to_string(), "Tattered Cloak".to_string()));
        assert!(base(weapon(NINJA, 2)) >= 256 && item(weapon(NINJA, 2)).unwrap().kind_name() == "Katana");
        // A retired class's gear still reads, but nobody wears it and no catalogue lists it.
        let baton = item(weapon(RIOT, 3)).unwrap();
        assert!(baton.wearers().is_empty() && !all_gear().contains(&weapon(RIOT, 3)) && all_gear().contains(&weapon(KNIGHT, 3)));
        // The Hunter is gone, the crossbow is not: three classes took it up (2026-12-14).
        assert_eq!(item(weapon(HUNTER, 3)).unwrap().wearers(), vec![ARCHER, BARD, ROGUE]);
        assert_eq!(item(weapon_in(AXE, 3)).unwrap().wearers(), vec![WARRIOR]);
        assert_eq!(item(weapon_in(SHOTGUN, 3)).unwrap().wearers(), vec![SOLDIER, GUNSLINGER]);
        assert_eq!(item(weapon_in(SWORD, 3)).unwrap().wearers(), vec![PALADIN, KNIGHT, DEATH_KNIGHT, WARRIOR]);
        assert_eq!(item(weapon(ARCHER, 3)).unwrap().wearers(), vec![ARCHER, BARD]);
    }

    #[test]
    fn enchantment_kinds_add_up() {
        let mk = |kinds: &[(u8, u8)]| {
            let mut m = Mods { rarity: kinds.len() as u8, ..Mods::default() };
            for (i, &(kind, grade)) in kinds.iter().enumerate() {
                m.ench[i] = Ench { kind, grade };
            }
            m
        };
        // Bulwark II (+1 unit HP and DEF) and Reckless IV (+6 ATT, -3 units of DEF) on a ring.
        let it = item(ring(ATT as u8, 0) | mk(&[(25, 2), (32, 4)]).pack()).unwrap();
        let plain = item(ring(ATT as u8, 0)).unwrap().bonus();
        let b = it.bonus();
        assert_eq!((b[HP] - plain[HP], b[DEF] - plain[DEF], b[ATT] - plain[ATT]), (10, 2 - 6, 6));
        // A composite spreads out: Glass Cannon is +30% damage and -10 DEF.
        let gc = mk(&[(61, 1)]);
        assert_eq!((gc.sum(Effect::Damage), gc.sum(Effect::Stat(DEF))), (30, -10));
        assert!(item(weapon(KNIGHT, 3) | gc.pack()).unwrap().name().starts_with("Glass Cannon"));
        // Divine: four slots, and a fourth enchantment survives the trip through a Gear.
        let d = Mods { variant: 0, rarity: 4, ench: [Ench { kind: 1, grade: 2 }, Ench { kind: 38, grade: 3 }, Ench { kind: 55, grade: 1 }, Ench { kind: AWAKENED_BASE + 1, grade: 4 }], ext: 0 };
        let g = weapon(KNIGHT, 6) | d.pack();
        assert_eq!(item(g).unwrap().mods, d);
        assert_eq!(g & 1 << 31, 0, "bit 31 stays free for the Market");
        assert!(item(g).unwrap().enchant_lines()[0].starts_with("Divine (4"));
        // Every enchantment can describe itself.
        for k in 1..ENCHANTS.len() as u8 {
            assert!(!Ench { kind: k, grade: 2 }.describe().is_empty());
        }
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
            it.slot != RING && [SOLDIER, GUNSLINGER, ROGUE, NINJA].iter().any(|&c| it.fits(c, it.slot))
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
            let d = drop_final_boss(Some(HUNTER), crate::rng::mix(r));
            let its: Vec<Item> = d.iter().map(|&g| item(g).unwrap()).collect();
            assert!(its[0].fits(HUNTER, its[0].slot) && its[2].fits(HUNTER, its[2].slot));
            assert!(its[0].mods.rarity >= 2 && its[1].mods.rarity >= 1 && its[2].mods.rarity >= 1);
            for it in &its {
                let top = match it.slot { RING => ring_tier_for(FINAL_TIER), ABILITY => ability_tier_for(FINAL_TIER), _ => FINAL_TIER };
                assert_eq!(it.tier, top);
            }
        }
        assert_eq!(item(HEALTH_POTION as Gear).unwrap().name(), "Health Potion");
        assert_eq!(item(weapon(KNIGHT, 2)).unwrap().name(), "Longsword");
        assert_eq!(item(armor(RIOT, 1)).unwrap().name(), "Brigandine");
    }

    #[test]
    fn mods_pack_and_unpack() {
        let m = Mods { variant: 0, rarity: 3, ench: [Ench { kind: 1, grade: 4 }, Ench { kind: 10, grade: 1 }, Ench { kind: 23, grade: 2 }, Ench::default()], ext: 0 };
        let g = weapon(1, 6) | m.pack();
        assert_eq!(base(g), weapon(1, 6) as Id);
        assert_eq!(item(g).unwrap().mods, m);
        assert_eq!(item(g).unwrap().gear(), g);
        assert!(g < 1 << 31);
        // An old save's plain byte is a Common item with nothing on it.
        assert_eq!(item(weapon(1, 2)).unwrap().mods, Mods::default());
    }

    #[test]
    fn rolls_respect_slots_rarity_and_caps() {
        let mut seen_rarity = [0; 5];
        let mut awakened = 0;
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
            assert!(it.mods.iter().filter(|e| e.def().unique()).count() <= 1);
            // At most one of each category but Other.
            for c in [Cat::Single, Cat::Pair, Cat::Weapon] {
                assert!(it.mods.iter().filter(|e| e.def().cat == c).count() <= 1, "{:?}", it.enchant_lines());
            }
            for e in it.mods.iter() {
                if e.def().cat == Cat::Awakened {
                    // A Divine weapon's fourth slot: its own family's signature.
                    assert!(it.slot == WEAPON && it.mods.rarity == 4 && e.kind == AWAKENED_BASE + it.kind);
                    awakened += 1;
                    continue;
                }
                assert!(e.def().slots & (1 << it.slot) != 0);
                assert!(e.grade >= 1 && e.grade <= max_grade(it.tier));
                assert!(!e.def().unique() || it.mods.rarity >= 3);
                seen_unique |= e.def().unique();
            }
        }
        assert!(awakened > 0);
        assert!(seen_rarity.iter().all(|&n| n > 0), "{seen_rarity:?}");
        assert!(seen_rarity[0] > seen_rarity[1] && seen_rarity[1] > seen_rarity[3]);
        assert!(seen_unique);
    }

    #[test]
    fn the_smith_keeps_and_grows_enchantments() {
        let m = Mods { variant: 0, rarity: 1, ench: [Ench { kind: 1, grade: 1 }, Ench::default(), Ench::default(), Ench::default()], ext: 0 };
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
        let m = Mods { variant: 0, rarity: 3, ench: [Ench { kind: 2, grade: 4 }, Ench { kind: 3, grade: 2 }, Ench { kind: 10, grade: 1 }, Ench::default()], ext: 0 };
        let fancy = fire_spec(1, weapon(1, 3) | m.pack());
        assert_eq!(fancy.shots, plain.shots + 1);
        assert!(fancy.spread > 0);
        assert_eq!(fancy.rate_pct, plain.rate_pct * 120 / 100);
        assert_eq!(fancy.life_pct, 120);
        let thrift = Mods { variant: 0, rarity: 1, ench: [Ench { kind: 21, grade: 4 }, Ench::default(), Ench::default(), Ench::default()], ext: 0 };
        let (cost, _) = ability_cost(1, ability(1, 0) | thrift.pack());
        assert_eq!(cost, crate::class::class(1).ability.cost * 80 / 100);
    }

    /// Item identity (docs/ARCHITECTURE-SPEC.md): a definition number names one design, a
    /// plain copy of it leads back to the same number, rolls and style do not change it, and
    /// every design has its own text id.
    #[test]
    fn every_item_design_has_one_number_and_one_text_id() {
        let defs = all_defs();
        assert!(defs.len() > 400, "{} designs", defs.len());
        let mut numbers = std::collections::BTreeSet::new();
        let mut keys = std::collections::BTreeMap::new();
        for &d in &defs {
            assert!(numbers.insert(d), "definition {d:#x} listed twice");
            assert!(d < 1 << 20);
            let g = def_gear(d);
            let it = item(g).unwrap_or_else(|| panic!("definition {d:#x} is no item"));
            assert_eq!(def_id(g), d, "{}", it.name());
            let key = def_key(d).unwrap();
            assert!(!key.is_empty() && key.is_ascii() && !key.contains(' '));
            if let Some(other) = keys.insert(key.clone(), d) {
                panic!("{key} names both {other:#x} and {d:#x}");
            }
        }
        // What an owner rolls or chooses is the instance, not the design.
        let gear = all_gear();
        let find = |slot: u8, kind: &str, tier: u8| gear.iter().copied().find(|&g| item(g).is_some_and(|it| it.slot == slot && it.kind_name() == kind && it.tier == tier && it.mods.ext == 0)).unwrap();
        let sword = find(WEAPON, "Sword", 3);
        let rolled = sword | 3 << 8 | Mods { ench: { let mut e = [Ench::default(); MAX_ENCHANTS]; e[0] = Ench { kind: 1, grade: 2 }; e }, ..Mods::unpack(0) }.pack();
        assert_ne!(rolled, sword);
        assert_eq!(def_id(rolled), def_id(sword));
        let orb = gear.iter().copied().find(|&g| item(g).is_some_and(|it| it.slot == ABILITY)).unwrap();
        assert_eq!(def_id(orb | 2 << VARIANT_AT), def_id(orb), "an ability's style is the owner's choice");
        // A weapon variant is another design; so is each tier.
        let rifle = find(WEAPON, "Rifle", WEAPON_VARIANTS.iter().find(|e| WEAPON_KINDS[e.0 as usize] == "Rifle").unwrap().1);
        let reskin = rifle | (variants_at(item(rifle).unwrap().kind, item(rifle).unwrap().tier).next().unwrap() as Gear) << VARIANT_AT;
        assert_ne!(def_id(reskin), def_id(rifle));
        assert_ne!(def_key(def_id(reskin)), def_key(def_id(rifle)));
        let high = find(WEAPON, "Sword", 6) | 2 << EXT_AT;
        assert_ne!(def_id(high), def_id(find(WEAPON, "Sword", 6)));
        assert!(def_key(def_id(sword)).unwrap().starts_with("sword-"));
        // A pile of coins is one design whatever it holds.
        let coins = gear_of(COINS as Id);
        assert_eq!(def_id(coins | 0xFFFF_FFFF << 8), def_id(coins));
        println!("{} designs, e.g. {:?}", defs.len(), [sword, reskin, orb, high].map(|g| def_key(def_id(g)).unwrap()));
    }

    /// Keys are saved by id. The first sixteen dungeons keep the ids they always had, and
    /// every later dungeon has a key of its own that reads back as that dungeon.
    #[test]
    fn dungeon_keys_keep_their_ids_past_sixteen() {
        for d in 0..16u8 {
            assert_eq!(key(d), 121 + d as Gear, "dungeon {d}'s key id is in old saves");
        }
        assert!(item(137 as Gear).is_none(), "the id after the old key block stays free");
        let mut seen = std::collections::BTreeSet::new();
        for d in 0..crate::dungeon::MAX_DUNGEONS as u8 {
            let k = key(d);
            let it = item(k).unwrap_or_else(|| panic!("dungeon {d} has no key"));
            assert_eq!((it.slot, it.kind), (KEY, d));
            assert!(base(k) <= MAX_ID && seen.insert(base(k)), "key ids are distinct and fit the wire");
            assert_eq!(def_key(def_id(k)).unwrap(), format!("key-{d}"));
        }
        assert!(item(gear_of(KEY2_END)).is_none());
    }

}
