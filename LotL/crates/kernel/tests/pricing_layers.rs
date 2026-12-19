//! Pricing layers (S48, Economy Architecture directive 2026-12-15): an `items.json` row's
//! `guide` moves only the Market's initial guide price, never the shop's price, the stock
//! worth or what players may pay. Alone in its file: the override table is process-wide.

use lw_kernel::config::*;
use lw_kernel::content::{Content, Files, FILE_NAMES};
use lw_kernel::world::World;
use lw_kernel::{item, pricing, town};
use std::sync::Arc;

#[test]
fn a_rows_guide_moves_only_the_guide() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    let files = |items: String| Files { items, shots: read(FILE_NAMES[0]), enemies: read(FILE_NAMES[1]), skins: read(FILE_NAMES[2]), world: read(FILE_NAMES[3]), layouts: Vec::new() };
    let shipped = read("items.json");
    let c = Content::parse(&files(shipped.clone())).unwrap();
    let sword = item::weapon_in(item::SWORD, 3);
    let (worth, shop) = (town::default_price(sword), town::shop_cost(sword, &c.dungeons));
    let table = pricing::baseline_price(sword).expect("the day-zero table prices it");
    assert_eq!(pricing::initial_guide(sword, &c.dungeons), table, "as shipped, the guide starts at the day-zero baseline");
    // A guide far over the old 2B ceiling: guides are references, not limits.
    let big = 7_000_000_000i64;
    let key = item::def_key(item::def_id(sword)).unwrap();
    let edited = shipped.replace(&format!("\"key\": \"{key}\", "), &format!("\"key\": \"{key}\", \"guide\": {big}, "));
    assert_ne!(edited, shipped);
    let c = Arc::new(Content::parse(&files(edited.clone())).expect("a pack with a guide"));
    assert_eq!(pricing::initial_guide(sword, &c.dungeons), big);
    assert_eq!(pricing::guide_override(sword), Some(big));
    assert_eq!((town::default_price(sword), town::shop_cost(sword, &c.dungeons)), (worth, shop), "stock worth and shop price unchanged");
    let v = pricing::static_valuation(sword, &c.dungeons);
    assert!(v.guide_overridden && v.base_value == worth && v.npc_sell.is_none());
    // A Legendary copy's guide is the override times its rarity, as its stock worth is.
    let legendary = sword | 3 << 8;
    assert_eq!(pricing::initial_guide(legendary, &c.dungeons), big * town::RARITY_PRICE_PCT[3] / 100);
    let next = item::weapon_in(item::SWORD, 4);
    assert_eq!(pricing::initial_guide(next, &c.dungeons), pricing::baseline_price(next).unwrap(), "other rows keep theirs");
    // The world's Market starts the guide there.
    let w = World::new(WorldConfig::for_seats(9, 8), c.clone());
    assert_eq!(w.guide(town::plain(sword)), big);
    assert_eq!(w.valuation(sword).market_guide, big);
    assert!(c.items.write().contains(&format!("\"guide\": {big}")), "written back as read");
    assert!(Content::parse(&files(edited.replace(&big.to_string(), "0"))).is_err(), "a guide of 0 is refused");
    assert!(Content::parse(&files(edited.replace(&big.to_string(), "999999999999999999"))).is_err(), "past the technical limit is refused");
    Content::parse(&files(shipped)).unwrap();
    assert_eq!(pricing::initial_guide(sword, &Content::shipped().dungeons), table);
}
