//! Item statistics are content (protocol 80): a design's `items.json` row decides what the
//! item adds while worn and how strong a weapon counts, in a running world.
//!
//! Alone in its file on purpose: a loaded pack's rows apply to the whole process.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::{Content, Files, FILE_NAMES};
use lw_kernel::item;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

#[test]
fn an_edited_row_changes_the_worn_item_in_the_world() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    let read = |n: &str| std::fs::read_to_string(dir.join(n)).unwrap();
    let files = |items: String| Files { items, shots: read(FILE_NAMES[0]), enemies: read(FILE_NAMES[1]), skins: read(FILE_NAMES[2]), world: read(FILE_NAMES[3]), layouts: Vec::new() };
    let shipped = Content::parse(&files(read("items.json"))).unwrap();
    // As shipped, every tiered row agrees with the code. Only Untiered rows differ: each
    // has its own strength since protocol 86 (`tools/ut_budgets.py`).
    let changed = lw_shared::itemdef::changed_stats(&shipped.items);
    assert!(!changed.is_empty() && changed.keys().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.untiered())));

    // A Knight in tier-4 plate with a tier-9 sword, before any edit.
    let class = 1;
    let armor = item::item(item::armor(class, 4)).unwrap();
    let sword = item::item(item::weapon_in(item::SWORD, 9)).unwrap();
    let worn = |content: Content| {
        let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(content));
        let id = w.add_character(Kind::Visitor, 22, class);
        let c = &mut w.chars[id as usize];
        c.equip[item::ARMOR as usize] = armor.gear();
        c.equip[0] = sword.gear();
        c.recompute();
        (c.stats[DEF], c.stats[SPD], c.stats[HP], c.weapon)
    };
    let before = worn(shipped.clone());
    assert_eq!(before.3, 9);

    // The designer edits two rows: the plate gives 2 more Defence and costs 3 Speed (and no
    // health), the sword counts as tier 7.
    let (a, s) = (shipped.items.get(armor.design()).unwrap(), shipped.items.get(sword.design()).unwrap());
    let mut text = read("items.json");
    let was = armor.code_stats();
    for (row, field, new) in [(a, "stats", format!("\"stats\": {{\"DEF\": {}, \"SPD\": -3}}", was[DEF] + 2)), (s, "power", "\"power\": 7".to_string())] {
        let start = text.find(&format!("\"key\": \"{}\"", row.key)).unwrap();
        let end = start + text[start..].find('\n').unwrap();
        let line = &text[start..end];
        let at = line.find(&format!("\"{field}\"")).unwrap();
        let stop = if field == "stats" { at + line[at..].find('}').unwrap() + 1 } else { at + line[at..].find(|c: char| c == ',' || c == '}').unwrap() };
        text.replace_range(start + at..start + stop, &new);
    }
    let edited = Content::parse(&files(text)).unwrap();
    assert_eq!(lw_shared::itemdef::changed_stats(&edited.items).len(), changed.len() + 2);
    let after = worn(edited);
    assert_eq!(after.0 as i32, before.0 as i32 + 2);
    assert_eq!(after.1 as i32, before.1 as i32 - 3);
    assert_eq!(after.2 as i32, before.2 as i32 - was[HP] as i32);
    assert_eq!(after.3, 7);
    // The tooltip follows the row too.
    assert_eq!(item::item(sword.gear()).unwrap().describe(), "Tier 9. Damage +245%");

    // Loading the shipped pack again puts its numbers back (the rows of the pack loaded last
    // are the ones in force: a process runs one pack).
    assert_eq!(worn(Content::parse(&files(read("items.json"))).unwrap()), before);
}
