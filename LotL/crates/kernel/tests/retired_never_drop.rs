//! REV follow-up to DR-08 (2026-12-16): the retired families' designs (a retired class's weapon
//! and ability, `item::retired_defs`, `"retired": true` in items.json: Order's End, Riftbolt
//! Case, The Last Barricade and the rest) still load from old saves, but nothing may make them.
//! No drop pool, dungeon table row or blueprint can produce one.

use lw_kernel::class;
use lw_kernel::content::Content;
use lw_kernel::item;
use lw_kernel::loot::Enchants;
use lw_kernel::progression::{RARITY_B, RARITY_B_BOSS};
use lw_kernel::rng::mix;
use std::collections::BTreeSet;

#[test]
fn no_pool_table_or_blueprint_makes_a_retired_design() {
    let retired: BTreeSet<item::DefId> = item::retired_defs().into_iter().collect();
    assert!(retired.len() >= 24, "the retired families are listed ({})", retired.len());
    let content = Content::shipped();
    for d in content.items.defs.iter().filter(|d| d.retired) {
        assert!(retired.contains(&d.def), "{} is marked retired", d.key);
    }
    // The general Untiered pool (world event bosses, holidays, the Abyss) of every class.
    for &k in class::PLAYABLE.iter() {
        for (g, _) in item::ut_pool(k) {
            assert!(!retired.contains(&item::def_id(g)), "class {k}'s Untiered pool holds a retired design");
        }
    }
    for i in 0..200_000u64 {
        let who = (i % (class::PLAYABLE.len() as u64 + 1)) as usize;
        let g = item::drop_untiered(class::PLAYABLE.get(who).copied(), mix(i ^ 0x5E71));
        assert!(!retired.contains(&item::def_id(g)), "an Untiered drop made a retired design");
    }
    // Ordinary and boss drops at every danger, with and without a looter class.
    for d in 1..=20u8 {
        for boss in [false, true] {
            let row = if boss { RARITY_B_BOSS.row(d) } else { RARITY_B.row(d) };
            for i in 0..8_000u64 {
                let who = (i % (class::PLAYABLE.len() as u64 + 1)) as usize;
                let theme = (i % item::LOOT_BIAS.len() as u64) as u8;
                let g = item::drop_for_ppm(d, boss, class::PLAYABLE.get(who).copied(), theme, row, Enchants::Full, mix(i ^ (d as u64) << 32 ^ (boss as u64) << 40));
                assert!(g == 0 || !retired.contains(&item::def_id(g)), "danger {d} boss {boss}: a retired design dropped");
            }
        }
    }
    // Dungeon table rows and blueprints.
    for dn in content.dungeons.iter() {
        for l in dn.loot.iter() {
            assert!(!retired.contains(&l.def), "{} names a retired design in its loot", dn.name);
        }
    }
    for b in content.blueprints.iter() {
        assert!(!retired.contains(&b.def), "a blueprint makes a retired design");
    }
}
