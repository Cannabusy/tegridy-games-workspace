//! The safe places and what they offer: the lobby's stations, each player's hideout with its
//! bank chests, the shop's catalogue, and the Market's rules.
//!
//! Both sides read this: the server to check that a player stands where a station is, the
//! client to draw the stations and to know what the shop sells and what the tax will be.
//!
//! Gold is the one currency. It is stackable, counted in whole coins, and lives in two
//! places: carried (dropped in part on death) and banked (safe). Carried gold goes to the
//! bank by itself as soon as its owner is back in a safe place.

use crate::fx::*;
use crate::item;

// ---- The lobby ------------------------------------------------------------------------------

/// Where each station stands, in tiles from the lobby's centre (north is minus y).
/// The realm portal is `terrain::Terrain::portal`, due north.
pub const HIDEOUT_PORTAL: (i32, i32) = (-9, 1);
pub const EXCHANGE: (i32, i32) = (9, 1);
pub const SHOP: (i32, i32) = (-6, 8);
/// The Ascendant: Space there to prestige a character at the highest level (`class::PRESTIGE_MAX`).
pub const PRESTIGE: (i32, i32) = (6, 8);
/// The Wayfinder: Space there for the day's missions (`journey`). South, between the Shop and
/// the Ascendant: the north is the five realm portals' arc.
pub const WAYFINDER: (i32, i32) = (0, 11);
/// The Fatekeeper (Austin 2026-12-13): off to the west side of the realm portals' arc,
/// Space there to insure items against the next death (`insurance_cost`).
pub const INSURANCE: (i32, i32) = (-6, -4);
/// What insuring costs: this per cent of each item's stock value (`price_in`).
pub const INSURANCE_PCT: i64 = 15;
/// How close a player must stand to use a station.
/// Pocket Dim's player count is shown against this (Austin, 2026-12-12: 1000, counted, never
/// enforced: nobody is ever kept out of Pocket Dim).
pub const POCKET_DIM_CAP: usize = 1000;
pub const STATION_REACH: Fx = ONE * 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Station {
    /// Step through to your hideout.
    HideoutPortal,
    /// The Market stall.
    Exchange,
    /// The shopkeeper.
    Shop,
    /// One of the six bank chests in your hideout.
    Chest(u8),
}

/// A station's spot on the map, from the lobby's centre.
pub fn station_at(lobby: V2, at: (i32, i32)) -> V2 {
    V2::new(lobby.x + tiles(at.0), lobby.y + tiles(at.1))
}

/// The lobby's ground, at (x, y) tiles from its centre, inside its radius `r`: a marble plaza
/// with a garden ring, paths out to each station, a paved square in the middle and paved
/// pads where the stations stand.
pub fn lobby_tile(x: i32, y: i32, r: i32) -> u8 {
    use crate::terrain::{GLADE, MARBLE, ROCK};
    let d2 = x * x + y * y;
    let pad = |(sx, sy): (i32, i32), k: i32| (x - sx) * (x - sx) + (y - sy) * (y - sy) <= k * k;
    let stations = [HIDEOUT_PORTAL, EXCHANGE, SHOP, PRESTIGE, WAYFINDER, INSURANCE, (0, -9)];
    if stations.iter().any(|&s| pad(s, 2)) || d2 <= 9 && d2 >= 4 {
        ROCK
    } else if d2 >= (r - 2) * (r - 2) && x.abs() > 1 && y.abs() > 1 {
        GLADE
    } else {
        MARBLE
    }
}

// ---- The hideout ----------------------------------------------------------------------------

/// The bank: one chest in the hideout. It starts with `VAULT_START` slots and grows by
/// `VAULT_STEP` for `VAULT_UPGRADE_PRICE` gold (or a bank expansion token), up to `VAULT_MAX`
/// (Austin 2026-12-19: 420, was 160; the last step is the four slots that reach it).
pub const VAULT_CHESTS: usize = 1;
pub const VAULT_STEP: usize = 8;
pub const VAULT_START: usize = 8;
pub const VAULT_MAX: usize = 420;
/// A bank slot meaning "the first free one" in a bank request (banks pass 255 slots).
pub const BANK_FREE: u16 = u16::MAX;
pub const VAULT_UPGRADE_PRICE: i64 = 500 * GOLD_SCALE;

/// Why the bank, the shop or the Market refused a request (the server sends it with the trade
/// state, so every click gets an answer; REV-016). 0: nothing refused.
pub const REFUSE_NOT_HERE: u8 = 1;
pub const REFUSE_NO_GOLD: u8 = 2;
pub const REFUSE_PACK_FULL: u8 = 3;
pub const REFUSE_BANK_MAX: u8 = 4;
pub const REFUSE_NOT_SOLD: u8 = 5;
pub const REFUSE_NO_SLOT: u8 = 6;
pub const REFUSE_BAD_OFFER: u8 = 7;
pub const REFUSE_BUY_LIMIT: u8 = 8;
pub const REFUSE_TOO_FEW: u8 = 9;
pub const REFUSE_NOTHING: u8 = 10;
pub const REFUSE_NO_FIT: u8 = 11;
pub const REFUSE_BANK_FULL: u8 = 12;
pub const REFUSE_CHEST_FULL: u8 = 13;
// Stations and services (QA-02): every failed request at a hideout station, the Ascendant or
// the Wayfinder says why. The byte and its place on the wire are unchanged; a client that does
// not know a code shows the plain "That did not go through".
pub const REFUSE_BUSY: u8 = 14;
pub const REFUSE_TIER: u8 = 15;
pub const REFUSE_MAXED: u8 = 16;
pub const REFUSE_UNKNOWN: u8 = 17;
pub const REFUSE_NO_PART: u8 = 18;
pub const REFUSE_NOT_FOR: u8 = 19;
pub const REFUSE_LEVEL: u8 = 20;
pub const REFUSE_NO_REROLL: u8 = 21;
/// "Not enough X": a kill material (`REFUSE_SHORT_MAT + k`, k < 3, `item::MATERIAL_NAMES`)
/// or a resource (`REFUSE_SHORT_RES + kind`, `item::RESOURCE_NAMES`).
pub const REFUSE_SHORT_MAT: u8 = 64;
pub const REFUSE_SHORT_RES: u8 = 96;
const _: () = assert!(REFUSE_SHORT_RES as usize + crate::item::RESOURCES <= 255);

/// The refusal for being short of kill material `k`.
pub const fn short_material(k: usize) -> u8 {
    REFUSE_SHORT_MAT + k as u8
}

/// The refusal for being short of resource `kind` (ore, coal, ingots, fish, catalyst).
pub const fn short_resource(kind: u8) -> u8 {
    REFUSE_SHORT_RES + kind
}

/// The words a refusal shows in the window: a few words, no instructions.
pub fn refusal_text(why: u8) -> String {
    use crate::item::{MATERIAL_NAMES, RESOURCES, RESOURCE_NAMES, RES_COAL, RES_FISH, RES_CATALYST};
    if (REFUSE_SHORT_MAT..REFUSE_SHORT_MAT + 3).contains(&why) {
        return format!("Not enough {}", MATERIAL_NAMES[(why - REFUSE_SHORT_MAT) as usize]);
    }
    if (REFUSE_SHORT_RES..REFUSE_SHORT_RES + RESOURCES as u8).contains(&why) {
        let kind = why - REFUSE_SHORT_RES;
        let name = RESOURCE_NAMES[kind as usize];
        // Ores, ingots and the catalyst count in pieces; coal and fish do not take an "s".
        let plural = kind != RES_COAL && (kind < RES_FISH || kind == RES_CATALYST);
        return format!("Not enough {name}{}", if plural { "s" } else { "" });
    }
    refusal_words(why).to_string()
}

fn refusal_words(why: u8) -> &'static str {
    match why {
        REFUSE_NOT_HERE => "Not at the station",
        REFUSE_NO_GOLD => "Not enough gold",
        REFUSE_PACK_FULL => "Your pack is full",
        REFUSE_BANK_MAX => "Bank at its largest",
        REFUSE_NOT_SOLD => "Not sold here",
        REFUSE_NO_SLOT => "No free offer slots",
        REFUSE_BAD_OFFER => "Quantity or price not allowed",
        REFUSE_BUY_LIMIT => "Buy limit reached for now",
        REFUSE_TOO_FEW => "You don't have that many",
        REFUSE_NOTHING => "Nothing to collect",
        REFUSE_NO_FIT => "Your class can't wear that there",
        REFUSE_BANK_FULL => "The bank is full",
        REFUSE_CHEST_FULL => "Your reward chest is full",
        REFUSE_BUSY => "Station busy",
        REFUSE_TIER => "Station tier too low",
        REFUSE_MAXED => "Already at the limit",
        REFUSE_UNKNOWN => "Recipe not known",
        REFUSE_NO_PART => "Missing a part",
        REFUSE_NOT_FOR => "Not for this item",
        REFUSE_LEVEL => "Needs max level",
        REFUSE_NO_REROLL => "No rerolls left",
        _ => "That did not go through",
    }
}

/// The hideout room inside its pocket, in tiles from the pocket's corner: x0, y0, x1, y1
/// (inclusive floor).
pub const ROOM: (i32, i32, i32, i32) = (9, 11, 31, 33);
/// Where you arrive, and the way back out.
pub const HIDEOUT_DOOR: (i32, i32) = (20, 31);
/// The bank chest, against the north wall at the top of the runner.
pub const CHESTS: [(i32, i32); VAULT_CHESTS] = [(20, 13)];

/// The hideout's ground, at (x, y) tiles from its pocket's corner: a walled room with a
/// marble runner from the door up to the chests, and four pillars.
pub fn hideout_tile(x: i32, y: i32) -> u8 {
    use crate::terrain::{CONCRETE, FLOOR, MARBLE, WALL};
    let (x0, y0, x1, y1) = ROOM;
    if x < x0 || y < y0 || x > x1 || y > y1 {
        return WALL;
    }
    let pillar = [(13, 19), (27, 19), (13, 27), (27, 27)].iter().any(|&(px, py)| x == px && y == py);
    if pillar {
        WALL
    } else if (19..=21).contains(&x) && y >= 15 || y <= 14 {
        MARBLE
    } else if (x - 20).abs() + (y - 23).abs() <= 3 {
        CONCRETE
    } else {
        FLOOR
    }
}

// ---- Prices ---------------------------------------------------------------------------------
//
// The price scale (Austin, 2026-12-12): gold is worth about what Old School RuneScape gold is
// (1M gold is about one US dollar: the $5 package buys 5M), so plain gear costs real-money
// cents to a few dollars, and only the rarest enchanted pieces reach hundreds. Gold amounts
// that are gifts or sinks rather than item worths (the daily reward, the starting purse, the
// Gold Pouch, bank slots, pet and enchanting fees) are the old numbers times `GOLD_SCALE`.
// Saves from before the change are scaled the same way as they load (`persist`).

/// What the gifts and sinks were multiplied by when gold became coins, and what old saves'
/// gold is multiplied by.
pub const GOLD_SCALE: i64 = 1_000;

// ---- The shop -------------------------------------------------------------------------------

/// A gold package bought with real money, from the Esc menu's Shop.
pub struct GoldPack {
    pub name: &'static str,
    /// The price in US cents.
    pub cents: u32,
    pub gold: i64,
    /// A ribbon over the card, or nothing. Empty on every pack: Austin removed the unbacked
    /// "Most popular" / "Best value" claims (2026-12-16, UI ledger UX-009).
    pub badge: &'static str,
}

/// There is no payment backend yet: buying one just grants the gold (a placeholder for
/// private tests). Bigger packages give a little more gold per dollar.
pub const GOLD_PACKS: [GoldPack; 6] = [
    GoldPack { name: "Coin Pouch", cents: 500, gold: 5_000_000, badge: "" },
    GoldPack { name: "Coin Purse", cents: 1000, gold: 10_500_000, badge: "" },
    GoldPack { name: "Gold Chest", cents: 2000, gold: 22_000_000, badge: "" },
    GoldPack { name: "Treasure Hoard", cents: 4000, gold: 46_000_000, badge: "" },
    GoldPack { name: "Royal Vault", cents: 6000, gold: 72_000_000, badge: "" },
    GoldPack { name: "Dragon's Hoard", cents: 10000, gold: 130_000_000, badge: "" },
];

/// What the shop asks for a health potion (residents never pay more on the Market).
pub const SHOP_POTION_PRICE: i64 = 1_000;
/// What the shop asks for a Potion of Recall. Provisional.
pub const SHOP_RECALL_PRICE: i64 = 25_000;
/// What the shop asks for a tincture.
pub const SHOP_TINCTURE_PRICE: i64 = 5_000;

/// The highest tier of ordinary equipment the shop sells (Austin, 2026-12-14 22:03 UTC).
pub const SHOP_GEAR_MAX_TIER: u8 = 3;

/// Everything the Pocket Dim shop sells: consumables (the health potion as its stackable
/// code), every weapon, ability, armour and ring of tiers T0 to T3 (plain;
/// `SHOP_GEAR_MAX_TIER`, Austin 2026-12-14), the key of every dungeon that has one, and the bank expansion. Not the Gold
/// Pouch, pet eggs (the Pet Sitter sells those) or crafting materials (those are earned).
/// Untiered items are never sold: they only drop.
pub fn shop_catalogue(dungeons: &[crate::dungeon::DungeonDef]) -> Vec<u64> {
    let mut all = vec![stackable(3)];
    for g in item::other_items() {
        let Some(it) = item::item(g) else { continue };
        let ok = match it.slot {
            item::POTION => it.kind > 0,
            item::KEY => dungeons.get(it.kind as usize).is_some_and(|d| d.keyed()),
            item::TOKEN => it.id == item::BANK_EXPANSION as item::Id,
            item::RECALL => true,
            _ => false,
        };
        if ok {
            all.push(g);
        }
    }
    // Ordinary tiered equipment up to `SHOP_GEAR_MAX_TIER` only (Austin, 2026-12-14 22:03 UTC):
    // higher tiers come from play, crafting and other players.
    all.extend(item::all_gear().into_iter().filter(|&g| item::item(g).is_some_and(|it| !it.untiered() && it.tier <= SHOP_GEAR_MAX_TIER)));
    all.sort_unstable_by_key(|&g| item::list_order(g));
    all
}

/// What the shop asks for one of a catalogue thing (`shop_catalogue`), if it sells it:
/// always above what it goes for on the Market by default, so trading stays worth it.
/// Gear twice its plain worth, keys half again their worth, consumables a set price, and
/// the bank expansion a little over what eight more slots cost at the chest.
pub fn shop_cost(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> Option<i64> {
    if code == stackable(3) {
        return Some(SHOP_POTION_PRICE);
    }
    if code & STACKABLE != 0 {
        return None;
    }
    let it = item::item(code)?;
    let round = |v: i64, to: i64| (v + to - 1) / to * to;
    Some(match it.slot {
        item::POTION if it.kind == 1 => SHOP_POTION_PRICE,
        item::POTION if it.kind > 1 => SHOP_TINCTURE_PRICE,
        item::KEY => round(key_price(dungeons.get(it.kind as usize).filter(|d| d.keyed())?) * 3 / 2, 50),
        item::TOKEN if code as u8 == item::BANK_EXPANSION => VAULT_UPGRADE_PRICE * 3 / 2,
        item::RECALL => SHOP_RECALL_PRICE,
        item::WEAPON | item::ABILITY | item::ARMOR | item::RING if !it.untiered() => round(default_price(item::plain_gear(code)) * 2, 100).min(value_cap()),
        _ => return None,
    })
}

/// What the stackables are worth by default: herb, ore, essence, health potion. A potion is
/// worth a bit less than the shop asks, and three herbs (one brewed potion) less than that.
pub const STACK_PRICES: [i64; 4] = [169, 196, 420, 800];
/// A plain weapon by tier, T0 to T10 (about $0.001 to $90), then Untiered; abilities and
/// armour go for four fifths of it. Each tier to T6 is three to five times the last, then
/// a little over twice, so the spread is wide. T7-T10 and UT are Claude's first pass.
pub const WEAPON_PRICES: [i64; 12] = [1_000, 6_000, 30_000, 120_000, 400_000, 1_200_000, 3_500_000, 8_000_000, 18_000_000, 40_000_000, 90_000_000, 250_000_000];
pub const RING_PRICES: [i64; 6] = [8_000, 50_000, 300_000, 1_500_000, 5_000_000, 15_000_000];
/// Per cent of the plain price, by rarity (Common, Uncommon, Rare, Legendary, Divine): the
/// rarest pieces are where the big money is. A unique enchantment triples it again.
pub const RARITY_PRICE_PCT: [i64; 5] = [100, 200, 500, 2_000, 10_000];
/// What a unique enchantment multiplies a piece's worth by.
pub const UNIQUE_PRICE_MULT: i64 = 3;
/// An Elixir of Fortune's worth (30 minutes of +15% loot). Claude's first pass.
pub const FORTUNE_PRICE: i64 = 150_000;
/// A dungeon key's worth per tier squared.
pub const KEY_PRICE_UNIT: i64 = 5_000;

/// What a dungeon's key is worth: by the dungeon's difficulty (its tier, which sets what its
/// monsters and boss drop), and half as much again for a dungeon whose portal no monster
/// leaves in the realm (its key is the only way in).
pub fn key_price(d: &crate::dungeon::DungeonDef) -> i64 {
    let t = d.tier.max(1) as i64;
    let base = KEY_PRICE_UNIT * t * t;
    if d.drop_per_1000 == 0 { base * 3 / 2 } else { base }
}

/// What something is worth by default, with keys priced by their dungeon.
pub fn price_in(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> i64 {
    match item::item(code).filter(|it| code & STACKABLE == 0 && it.slot == item::KEY) {
        Some(it) => dungeons.get(it.kind as usize).map_or(default_price(code), key_price),
        None => default_price(code),
    }
}

/// What something is worth by default, in gold: the Market's guide before anything has sold,
/// and the price residents start from when they buy and sell. The shop never buys anything
/// back; gold only changes hands between players (and residents, who play like them).
pub fn default_price(code: u64) -> i64 {
    // A design whose `items.json` row sets a `value` is worth that (gear: times its rarity,
    // as below), whatever the tables here say.
    if code & STACKABLE == 0 && egg_of(code).is_none() {
        if let Some((it, v)) = item::item(code).and_then(|it| crate::itemdef::value_of(it.design()).map(|v| (it, v))) {
            if it.slot > item::RING {
                return v.min(value_cap());
            }
            return rarity_worth(v, &it).min(value_cap());
        }
    }
    code_price(code)
}

/// A thing's worth by the code's own price tables: the default until a row sets a `value`.
pub fn code_price(code: u64) -> i64 {
    if let Some(r) = egg_of(code) {
        // A little under what the Pet Sitter asks for one.
        return crate::pet::EGG_PRICE[r as usize] * 4 / 5;
    }
    if code & STACKABLE != 0 {
        return STACK_PRICES.get((code & !STACKABLE) as usize).copied().unwrap_or(0);
    }
    let Some(it) = item::item(code) else { return 0 };
    let plain = match it.slot {
        item::COIN => return 0,
        item::RESOURCE => return resource_price(it.kind),
        item::FOOD => return FOOD_PRICES[it.kind as usize % item::FOOD_KINDS],
        item::TOOL => return 6 * resource_price(item::RES_INGOT + it.tier),
        item::PLAN => return PLAN_PRICE,
        item::RECALL => return SHOP_RECALL_PRICE * 4 / 5,
        item::KEY => 4 * KEY_PRICE_UNIT,
        // A Gold Pouch is worth what it holds, on average.
        item::TOKEN if it.kind == 1 => (item::GOLD_POUCH_MIN + item::GOLD_POUCH_MAX) / 2,
        item::TOKEN => VAULT_UPGRADE_PRICE,
        item::POTION if it.kind == 0 => STACK_PRICES[3],
        item::POTION if it.kind == 1 => STACK_PRICES[3],
        item::POTION => SHOP_TINCTURE_PRICE * 4 / 5,
        // Rare drops from tier 6 up that raise a stat for good: priced like good T4 gear.
        item::ELIXIR if it.kind == item::FORTUNE_KIND => FORTUNE_PRICE,
        item::ELIXIR => 250_000,
        // D2 (DR-03): a herb, ore or essence item row is worth one unit of its stack, the
        // same as the stackable code the Market lists it as (it read 800, a T0 piece's worth).
        item::MATERIAL => return item::material_of(code).and_then(|k| STACK_PRICES.get(k as usize).copied()).unwrap_or(0),
        item::RING => RING_PRICES[(it.tier as usize).min(RING_PRICES.len() - 1)],
        item::WEAPON => WEAPON_PRICES[(it.tier as usize).min(WEAPON_PRICES.len() - 1)],
        _ => WEAPON_PRICES[(it.tier as usize).min(WEAPON_PRICES.len() - 1)] * 4 / 5,
    };
    rarity_worth(plain, &it).min(value_cap())
}

/// Per cent of the plain worth a piece's rarity adds (`RARITY_PRICE_PCT`: 100 for Common; a
/// thing that is not gear has no rarity, so 100).
pub fn rarity_pct(it: &item::Item) -> i64 {
    RARITY_PRICE_PCT[(it.mods.rarity as usize).min(RARITY_PRICE_PCT.len() - 1)]
}

/// What a unique enchantment multiplies a piece's worth by (`UNIQUE_PRICE_MULT`, else 1).
pub fn enchant_mult(it: &item::Item) -> i64 {
    if it.mods.iter().any(|e| e.def().unique()) { UNIQUE_PRICE_MULT } else { 1 }
}

/// A plain worth with a piece's rarity and enchantments on it (saturating, before `VALUE_CAP`).
pub fn rarity_worth(plain: i64, it: &item::Item) -> i64 {
    plain.saturating_mul(rarity_pct(it)) / 100 * enchant_mult(it)
}

/// What one of a gathered resource is worth (Claude's first pass, beside iron ore's 196): ore by
/// its metal, an ingot two and a half ores, fish by how rare the catch is.
/// What a food is worth: a little over the fish and herbs in it (Claude's first pass).
/// A forge plan: a quarter of an Untiered piece, since the forging still costs ingots, essence
/// and a component. Provisional.
pub const PLAN_PRICE: i64 = 60_000_000;
pub const FOOD_PRICES: [i64; item::FOOD_KINDS] = [300, 1_000, 1_600, 4_500, 45_000, 16_000];

/// The Divine catalyst's guide (Claude's first pass, provisional): a tenth of what the Divine
/// step adds to a T6 weapon's guide.
pub const CATALYST_PRICE: i64 = 25_000_000;

pub fn resource_price(kind: u8) -> i64 {
    const ORE: [i64; item::METALS] = [120, 196, 400, 900, 2_000, 5_000, 12_000];
    const FISH: [i64; item::FISH] = [100, 180, 350, 800, 1_800, 4_000, 9_000, 20_000];
    match kind {
        k if k < item::RES_COAL => ORE[if k == 0 { 0 } else { k as usize + 1 }],
        item::RES_COAL => 150,
        // REV-010 candidate: provisional, Austin sets values (ECON-006).
        item::RES_CATALYST => CATALYST_PRICE,
        k if k < item::RES_FISH => ORE[(k - item::RES_INGOT) as usize] * 5 / 2,
        k => FISH[(k - item::RES_FISH) as usize % item::FISH],
    }
}

// ---- Insurance ------------------------------------------------------------------------

/// Whether the Fatekeeper will cover this: single items worth something (gear, keys,
/// eggs, elixirs, tokens), not coins, stacks or consumables.
pub fn insurable(g: item::Gear) -> bool {
    item::item(g).is_some_and(|it| !matches!(it.slot, item::COIN | item::MATERIAL | item::POTION)) && default_price(g) > 0
}

/// What insuring one item costs: `INSURANCE_PCT` of its stock value, at least 1 coin.
pub fn insurance_cost(g: item::Gear, dungeons: &[crate::dungeon::DungeonDef]) -> Option<i64> {
    insurable(g).then(|| (price_in(g, dungeons) * INSURANCE_PCT / 100).max(1))
}

// ---- The Market ---------------------------------------------------------------------

/// Offer slots per player, as in Old School RuneScape's Grand Exchange.
pub const OFFER_SLOTS: usize = 12;
/// The tax on every sale, paid by the seller and destroyed: the economy's gold sink.
/// Taken per item and rounded down, so things that sell for under 50 coins pay none.
pub const EXCHANGE_TAX_PCT: i64 = 2;
/// No single item pays more tax than this.
pub const EXCHANGE_TAX_CAP: i64 = 5_000_000;
/// The most of one thing in one offer.
pub const MAX_QTY: u32 = 10_000;
/// The highest price per item a Market offer may name: a **technical** limit only, the most
/// that `price x MAX_QTY` can be without overflowing 64-bit gold (922,337,203,685,477 each,
/// about $922 million at the baseline valuation). Until protocol 120 this was 2,000,000,000,
/// a ceiling left from the 32-bit wire, which held no economic purpose (Economy Architecture
/// directive, 2026-12-15: "remove artificial economic price ceilings while retaining safe
/// checked arithmetic and technical transaction limits"; docs/economy.md "Price limits").
/// Guide prices never limit what players ask or pay (`pricing`).
pub const MAX_PRICE: i64 = i64::MAX / MAX_QTY as i64;
/// The old per-item ceiling (protocol 119 and before), kept for what it still does: it caps
/// the **default worths** the code's tables give (`default_price`, `code_price`, the shop's
/// prices and an `items.json` `value`), so a Divine unique T10 weapon is still reckoned at
/// 2B, as it was. It no longer limits any player's price. Lifting it changes stock values
/// (insurance refunds, the shop) and is Austin's decision (docs/economy.md "Price limits").
pub const VALUE_CAP: i64 = 2_000_000_000;

/// DR-03 candidate (`--uncapped-values`, off): `VALUE_CAP` stops capping default worths, so a
/// piece is reckoned at its full table worth. Process-wide (like the `items.json` value table):
/// the server sets it once at start. Lifting it raises stock values that mint or charge gold
/// (insurance refunds, the shop), so it is an economic activation and waits for Austin.
static UNCAPPED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_uncapped_values(on: bool) {
    UNCAPPED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The ceiling on default worths now: `VALUE_CAP`, or none under `--uncapped-values`.
pub fn value_cap() -> i64 {
    if UNCAPPED.load(std::sync::atomic::Ordering::Relaxed) { i64::MAX } else { VALUE_CAP }
}

/// Things traded on the exchange are named by a code. Gear is its gear number (the low
/// byte is the item id). Stackable goods (herbs, ore, essence, potions) set the top bit.
pub const STACKABLE: u64 = 1 << 31;
pub const STACK_NAMES: [&str; 4] = ["Ditch Weed", "Iron Ore", "Essence", "Health Potion"];

pub const fn stackable(k: usize) -> u64 {
    STACKABLE | k as u64
}

/// Pet eggs trade on the Market by rarity: `STACKABLE | EGG_BASE + rarity`. An egg sold
/// leaves its owner's egg basket; one bought arrives there (with a fresh look).
pub const EGG_BASE: u64 = 16;

pub const fn egg_code(rarity: u8) -> u64 {
    STACKABLE | (EGG_BASE + rarity as u64)
}

/// The rarity of the egg this code names, if it names one.
pub fn egg_of(code: u64) -> Option<u8> {
    let k = code & !STACKABLE;
    (code & STACKABLE != 0 && k >= EGG_BASE && k < EGG_BASE + crate::pet::RARITIES as u64).then(|| (k - EGG_BASE) as u8)
}

/// The tax on selling `qty` at `price` each.
pub fn tax(price: i64, qty: u32) -> i64 {
    tax_at(price, qty, EXCHANGE_TAX_PCT)
}

/// The tax at `pct` percent (the live "Market tax" knob).
pub fn tax_at(price: i64, qty: u32, pct: i64) -> i64 {
    (price.saturating_mul(pct) / 100).min(EXCHANGE_TAX_CAP) * qty as i64
}

/// Where an item's rarity sits in a `Gear` (`item::Mods::pack`: bits 8-9 and 32).
pub const RARITY_BITS: u64 = 3 << 8 | 1 << 32;

/// DR-02 (Austin 2026-12-16): what the Market lists for an item when rarity is kept on
/// listings: `plain` with the rarity of equipment put back, so each rarity of a design has its
/// own book; enchantments are still wiped. Everything that is not worn gear lists as `plain`.
/// Restoring offers, paying them out and collecting read codes through this whatever the
/// `--market-rarity` switch says, so an offer listed with its rarity reads back with it.
pub fn listing(code: u64) -> u64 {
    let p = plain(code);
    if p != 0 && p & STACKABLE == 0 && item::resource_of(code).is_none() && item::item(code).is_some_and(|it| it.slot <= item::RING) {
        p | code & RARITY_BITS
    } else {
        p
    }
}

/// The rarity (0 Common .. 4 Divine) a listing code carries.
pub fn listing_rarity(code: u64) -> u8 {
    ((code >> 8 & 3) | (code >> 32 & 1) << 2) as u8
}

/// Can this code be traded at all?
/// What the Market lists for an item: gear without its rarity and enchantments (Austin: they
/// are wiped when listed, so every listing of a thing is the same), a material stack as its
/// stackable code; anything else as it is.
pub fn plain(code: u64) -> u64 {
    if code == 0 || code & STACKABLE != 0 {
        return code;
    }
    if let Some(k) = item::material_of(code) {
        return stackable(k as usize);
    }
    // An ore, ingot, coal or fish: the thing itself, whatever the stack held.
    if item::resource_of(code).is_some() {
        return item::gear_of(item::base(code));
    }
    item::plain_gear(code)
}

/// How many of a thing one character may buy in four hours: no limit on anything. Austin,
/// 2026-12-14: unrestricted player trading for equipment; 2026-12-15 ("Protocol 107 Completion
/// Review", section 9): the remaining category limits (eggs, stacks, tokens and the rest) are
/// removed too. Abuse is held off by the request rate limits, escrow checks and checked
/// arithmetic, not by purchase caps. The window machinery (`Exchange::buy_room`) stays, so a
/// limit could be brought back as data, but none is set.
pub fn buy_limit(_code: u64) -> u32 {
    u32::MAX
}

pub fn tradeable(code: u64) -> bool {
    if code & STACKABLE != 0 {
        (code & !STACKABLE) < STACK_NAMES.len() as u64 || egg_of(code).is_some()
    } else {
        // Coins are the money itself, never a listing.
        // Ores, ingots, coal and fish trade as what they are, by the stack (phase 7).
        item::item(code).is_some_and(|it| it.slot != item::COIN)
    }
}

/// Every plain thing the exchange can list, for a client's search: the stackables, then
/// every item id there is.
pub fn catalogue() -> Vec<u64> {
    let other = item::other_items().into_iter().filter(|&id| item::item(id).is_some_and(|it| it.slot > item::RING && it.slot != item::POTION && it.slot != item::MATERIAL && it.slot != item::COIN));
    // Weapon variants (another gun of the family and tier, same stats) drop and sell under
    // their own code, so they need a book a buyer can find too: each right after its gun.
    let variants = item::WEAPON_VARIANTS.iter().flat_map(|&(f, t, _, _)| {
        item::variants_at(f, t).map(move |v| {
            let g = item::weapon_in(f, t);
            g | item::Mods { variant: v, ..item::Mods::unpack(g) }.pack()
        })
    });
    let mut gear: Vec<u64> = item::all_gear().into_iter().chain(variants).chain(other).collect();
    gear.sort_unstable_by_key(|&g| (item::list_order(g), g));
    gear.dedup();
    (0..STACK_NAMES.len()).map(stackable).chain((0..crate::pet::RARITIES as u8).map(egg_code)).chain(gear).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tax_is_two_percent_rounded_down_per_item() {
        assert_eq!(tax(49, 10), 0);
        assert_eq!(tax(50, 10), 10);
        assert_eq!(tax(1000, 3), 60);
        assert_eq!(tax(1_000_000_000, 1), EXCHANGE_TAX_CAP);
    }

    #[test]
    fn the_catalogue_is_all_tradeable_and_the_shop_sells_real_things() {
        let all = catalogue();
        assert!(all.iter().all(|&c| tradeable(c)));
        // Every weapon variant has a book, right after its standard gun (REV-103).
        for &(f, t, _, _) in item::WEAPON_VARIANTS.iter() {
            let base = item::weapon_in(f, t);
            let at = all.iter().position(|&c| c == base).expect("the standard gun is listed");
            for (k, v) in item::variants_at(f, t).enumerate() {
                assert_eq!(item::Mods::unpack(all[at + 1 + k]).variant, v, "variant {v} of family {f} T{t}");
                assert_eq!(item::base(all[at + 1 + k]), item::base(base));
            }
        }
        assert!(all.contains(&stackable(3)));
        assert!(!tradeable(0) && !tradeable(STACKABLE | 9));
        let dungeons = crate::content::Content::shipped().dungeons;
        let shop = shop_catalogue(&dungeons);
        assert!(shop.contains(&(item::BANK_EXPANSION as u64)) && !shop.contains(&(item::GOLD_POUCH as u64)));
        for class in crate::class::PLAYABLE {
            assert!(shop.contains(&item::weapon(class, 3)) && shop.contains(&item::armor(class, 1)));
            assert!(!shop.contains(&item::weapon(class, 4)), "T0-T3 only (Austin 2026-12-14)");
        }
        for &code in &shop {
            let cost = shop_cost(code, &dungeons).expect("priced");
            // What it goes for on the Market is always under the shop's price.
            assert!(cost > price_in(code, &dungeons), "{code}");
        }
        // The chests sit inside the room, apart from each other and from the door.
        for &(x, y) in &CHESTS {
            assert!(x > ROOM.0 && x < ROOM.2 && y > ROOM.1 && y < ROOM.3);
        }
    }
}
