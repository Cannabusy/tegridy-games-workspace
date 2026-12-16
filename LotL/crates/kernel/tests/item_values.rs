//! An `items.json` row's `value` is the design's base worth (Austin's directive of 2026-12-14,
//! section 6: item values are configuration). Alone in its file: the table is process-wide.

use lw_kernel::content::{Content, Files, FILE_NAMES};
use lw_kernel::{item, town};

#[test]
fn a_rows_value_sets_what_the_item_is_worth() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    let files = |items: String| Files { items, shots: read(FILE_NAMES[0]), enemies: read(FILE_NAMES[1]), skins: read(FILE_NAMES[2]), world: read(FILE_NAMES[3]), layouts: Vec::new() };
    let shipped = read("items.json");
    Content::parse(&files(shipped.clone())).unwrap();
    let sword = item::weapon_in(item::SWORD, 3);
    let was = town::default_price(sword);
    assert_eq!(was, town::code_price(sword), "no shipped row sets a value yet");
    let key = item::def_key(item::def_id(sword)).unwrap();
    let edited = shipped.replace(&format!("\"key\": \"{key}\", "), &format!("\"key\": \"{key}\", \"value\": 777000, "));
    assert_ne!(edited, shipped, "the row was found");
    let c = Content::parse(&files(edited.clone())).expect("a pack with a value");
    assert_eq!(town::default_price(sword), 777_000);
    assert_eq!(town::shop_cost(sword, &c.dungeons), Some(1_554_000), "the shop asks twice the value");
    let next = item::weapon_in(item::SWORD, 4);
    assert_eq!(town::default_price(next), town::code_price(next), "other rows keep the code's price");
    // The value is written back as it was read.
    assert!(c.items.write().contains("\"value\": 777000"));
    assert!(Content::parse(&files(edited.replace("777000", "-5"))).is_err(), "a negative value is refused");
    Content::parse(&files(shipped)).unwrap();
    assert_eq!(town::default_price(sword), was);
}
