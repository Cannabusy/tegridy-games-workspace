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
/// The Smith's anvil: Space there to upgrade or reroll the worn weapon.
pub const ANVIL: (i32, i32) = (-6, -6);
/// How close a player must stand to use a station.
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
    let stations = [HIDEOUT_PORTAL, EXCHANGE, SHOP, PRESTIGE, ANVIL, (0, -9)];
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
/// `VAULT_STEP` for `VAULT_UPGRADE_PRICE` gold (or a bank expansion token), up to `VAULT_MAX`.
pub const VAULT_CHESTS: usize = 1;
pub const VAULT_STEP: usize = 8;
pub const VAULT_START: usize = 8;
pub const VAULT_MAX: usize = 160;
pub const VAULT_UPGRADE_PRICE: i64 = 500;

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

// ---- The shop -------------------------------------------------------------------------------

/// What a shop line sells. Gear is made for the buyer's class.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Goods {
    /// A health potion (the stackable `POTION` count every character has).
    Potion,
    /// The buyer's class weapon, ability or armour, of this tier.
    Gear { slot: u8, tier: u8 },
    /// The key to a dungeon (by its place in the content pack).
    Key(u8),
}

pub struct ShopLine {
    pub goods: Goods,
    pub price: i64,
}

/// A gold package bought with real money, from the Esc menu's Shop.
pub struct GoldPack {
    pub name: &'static str,
    /// The price in US cents.
    pub cents: u32,
    pub gold: i64,
    /// A ribbon over the card: "Most popular", "Best value", or nothing.
    pub badge: &'static str,
}

/// There is no payment backend yet: buying one just grants the gold (a placeholder for
/// private tests). Bigger packages give a little more gold per dollar.
pub const GOLD_PACKS: [GoldPack; 6] = [
    GoldPack { name: "Coin Pouch", cents: 500, gold: 500, badge: "" },
    GoldPack { name: "Coin Purse", cents: 1000, gold: 1_050, badge: "" },
    GoldPack { name: "Gold Chest", cents: 2000, gold: 2_200, badge: "Most popular" },
    GoldPack { name: "Treasure Hoard", cents: 4000, gold: 4_600, badge: "" },
    GoldPack { name: "Royal Vault", cents: 6000, gold: 7_200, badge: "" },
    GoldPack { name: "Dragon's Hoard", cents: 10000, gold: 13_000, badge: "Best value" },
];

pub const SHOP_LINES: [ShopLine; 9] = [
    ShopLine { goods: Goods::Potion, price: 25 },
    ShopLine { goods: Goods::Gear { slot: item::WEAPON, tier: 1 }, price: 250 },
    ShopLine { goods: Goods::Gear { slot: item::ABILITY, tier: 1 }, price: 200 },
    ShopLine { goods: Goods::Gear { slot: item::ARMOR, tier: 1 }, price: 200 },
    ShopLine { goods: Goods::Gear { slot: item::WEAPON, tier: 2 }, price: 900 },
    ShopLine { goods: Goods::Gear { slot: item::ABILITY, tier: 2 }, price: 750 },
    ShopLine { goods: Goods::Gear { slot: item::ARMOR, tier: 2 }, price: 750 },
    // Key prices come from the dungeon (`shop_price`); these are only what they work out to.
    ShopLine { goods: Goods::Key(0), price: 600 },
    ShopLine { goods: Goods::Key(3), price: 3600 },
];

/// The item id a shop line gives a character of this class (0 for a potion).
pub fn shop_item(goods: Goods, class: u8) -> item::Gear {
    match goods {
        Goods::Potion => 0,
        Goods::Gear { slot: item::WEAPON, tier } => item::weapon(class, tier),
        Goods::Gear { slot: item::ABILITY, tier } => item::ability(class, tier),
        Goods::Gear { tier, .. } => item::armor(class, tier),
        Goods::Key(d) => item::key(d),
    }
}

/// What the stackables are worth by default: herb, ore, essence, health potion. A potion is
/// worth a bit less than the shop asks, and three herbs (one brewed potion) less than that.
pub const STACK_PRICES: [i64; 4] = [5, 10, 50, 20];
/// A weapon by tier; abilities and armour go for four fifths of it. Tiers 1 and 2 stay under
/// what the shop asks for them.
pub const WEAPON_PRICES: [i64; 7] = [40, 200, 700, 1_800, 4_000, 8_000, 15_000];
pub const RING_PRICES: [i64; 4] = [300, 1_200, 3_500, 9_000];
/// Per cent of the plain price, by rarity (common, rare, epic, legendary).
pub const RARITY_PRICE_PCT: [i64; 4] = [100, 150, 250, 400];

/// What a dungeon's key is worth: by the dungeon's difficulty (its tier, which sets what its
/// monsters and boss drop), and half as much again for a dungeon whose portal no monster
/// leaves in the realm (its key is the only way in).
pub fn key_price(d: &crate::dungeon::DungeonDef) -> i64 {
    let t = d.tier.max(1) as i64;
    let base = 100 * t * t;
    if d.drop_per_1000 == 0 { base * 3 / 2 } else { base }
}

/// What something is worth by default, with keys priced by their dungeon.
pub fn price_in(code: u64, dungeons: &[crate::dungeon::DungeonDef]) -> i64 {
    match item::item(code).filter(|it| code & STACKABLE == 0 && it.slot == item::KEY) {
        Some(it) => dungeons.get(it.kind as usize).map_or(default_price(code), key_price),
        None => default_price(code),
    }
}

/// What the shop asks for a line: keys at half again their worth (rounded to 50), so the
/// Market is always the cheaper way to buy one; the rest as listed.
pub fn shop_price(line: &ShopLine, dungeons: &[crate::dungeon::DungeonDef]) -> i64 {
    match line.goods {
        Goods::Key(d) => dungeons.get(d as usize).map_or(line.price, |d| (key_price(d) * 3 / 2 + 49) / 50 * 50),
        _ => line.price,
    }
}

/// What something is worth by default, in gold: the Market's guide before anything has sold,
/// and the price residents start from when they buy and sell. The shop never buys anything
/// back; gold only changes hands between players (and residents, who play like them).
pub fn default_price(code: u64) -> i64 {
    if let Some(r) = egg_of(code) {
        // A little under what the Pet Sitter asks for one.
        return crate::pet::EGG_PRICE[r as usize] * 4 / 5;
    }
    if code & STACKABLE != 0 {
        return STACK_PRICES.get((code & !STACKABLE) as usize).copied().unwrap_or(0);
    }
    let Some(it) = item::item(code) else { return 0 };
    let plain = match it.slot {
        item::KEY => 450,
        item::TOKEN if it.kind == 1 => 60,
        item::TOKEN => 50_000,
        item::POTION => 20,
        item::RING => RING_PRICES[it.tier as usize & 3],
        item::WEAPON => WEAPON_PRICES[(it.tier as usize).min(6)],
        _ => WEAPON_PRICES[(it.tier as usize).min(6)] * 4 / 5,
    };
    let unique = it.mods.iter().any(|e| e.def().unique());
    plain * RARITY_PRICE_PCT[it.mods.rarity as usize & 3] / 100 * if unique { 2 } else { 1 }
}

// ---- The Market ---------------------------------------------------------------------

/// Offer slots per player, as in Old School RuneScape's Grand Exchange.
pub const OFFER_SLOTS: usize = 8;
/// The tax on every sale, paid by the seller and destroyed: the economy's gold sink.
/// Taken per item and rounded down, so things that sell for under 50 coins pay none.
pub const EXCHANGE_TAX_PCT: i64 = 2;
/// No single item pays more tax than this.
pub const EXCHANGE_TAX_CAP: i64 = 5_000_000;
/// The highest price per item, and the most of one thing in one offer.
pub const MAX_PRICE: i64 = 2_000_000_000;
pub const MAX_QTY: u32 = 10_000;

/// Things traded on the exchange are named by a code. Gear is its gear number (the low
/// byte is the item id). Stackable goods (herbs, ore, essence, potions) set the top bit.
pub const STACKABLE: u64 = 1 << 31;
pub const STACK_NAMES: [&str; 4] = ["Herb", "Ore", "Essence", "Healing Draught"];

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
    (price * EXCHANGE_TAX_PCT / 100).min(EXCHANGE_TAX_CAP) * qty as i64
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
    item::plain_gear(code)
}

/// How many of a thing one character may buy in four hours (as in Old School RuneScape's
/// Grand Exchange, so nobody corners a market).
pub fn buy_limit(code: u64) -> u32 {
    if egg_of(code).is_some() {
        return 10;
    }
    if code & STACKABLE != 0 {
        return if code & !STACKABLE == 3 { 500 } else { 2_000 };
    }
    match item::item(code).map(|it| it.slot) {
        Some(item::KEY) => 25,
        Some(item::POTION) => 100,
        Some(item::TOKEN) => 2,
        _ => 8,
    }
}

pub fn tradeable(code: u64) -> bool {
    if code & STACKABLE != 0 {
        (code & !STACKABLE) < STACK_NAMES.len() as u64 || egg_of(code).is_some()
    } else {
        item::item(code).is_some()
    }
}

/// Every plain thing the exchange can list, for a client's search: the stackables, then
/// every item id there is.
pub fn catalogue() -> Vec<u64> {
    (0..STACK_NAMES.len()).map(stackable).chain((0..crate::pet::RARITIES as u8).map(egg_code)).chain((1..=255u64).filter(|&id| item::item(id).is_some_and(|it| it.slot != item::POTION && it.slot != item::MATERIAL))).collect()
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
        assert!(all.contains(&stackable(3)));
        assert!(!tradeable(0) && !tradeable(STACKABLE | 9));
        for line in &SHOP_LINES {
            for class in crate::class::PLAYABLE {
                let id = shop_item(line.goods, class);
                assert!(line.goods == Goods::Potion || item::item(id).is_some());
                // What it goes for on the Market is always under the shop's price.
                assert!(matches!(line.goods, Goods::Potion | Goods::Key(_)) || default_price(id) < line.price);
            }
        }
        // The chests sit inside the room, apart from each other and from the door.
        for &(x, y) in &CHESTS {
            assert!(x > ROOM.0 && x < ROOM.2 && y > ROOM.1 && y < ROOM.3);
        }
    }
}
