//! REV-010 candidate `--divine-catalyst` (off by default): a Divine Catalyst drops at
//! `CATALYST_X` times rarity B's Divine gear chance, and the forge's Legendary to Divine step
//! takes one. The measurement prints crafted against dropped Divine hours by danger:
//!
//!     cargo test --release -p lw-kernel --test divine_catalyst -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::harness::Harness;
use lw_kernel::item::{self, Mods};
use lw_kernel::progression::*;
use lw_kernel::workshop::{self as ws, FORGE};
use lw_kernel::world::{Command, Kind, World};

fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

fn catalyst() -> item::Gear {
    item::resource(item::RES_CATALYST, 1)
}

#[test]
fn the_catalyst_is_a_new_stackable_resource() {
    let it = item::item(catalyst()).unwrap();
    assert_eq!((it.slot, it.name()), (item::RESOURCE, "Divine Catalyst".to_string()));
    assert_eq!(item::base(catalyst()), 0x21D, "appended after the foods");
    assert!(item::pack_stack(catalyst()).is_some() && item::bank_stack(catalyst()).is_some());
    // The foods are still foods.
    assert_eq!(item::item(item::food(5, 1)).unwrap().slot, item::FOOD);
    assert!(lw_kernel::town::tradeable(catalyst()));
    assert_eq!(lw_kernel::town::default_price(catalyst()), lw_kernel::town::CATALYST_PRICE);
}

#[test]
fn only_the_divine_step_takes_one_and_only_with_the_flag() {
    let g = |r: u8| item::weapon(0, 6) | Mods { rarity: r, ..Mods::default() }.pack();
    for r in 0..4u8 {
        assert_eq!(EconConfig::B_ALL.forge_catalysts(g(r)), 0, "flag off");
        assert_eq!(EconConfig::B_CAT.forge_catalysts(g(r)), if r == 3 { 1 } else { 0 });
    }
    assert_eq!(EconConfig::B_CAT.forge_catalysts(g(4)), 0, "Divine goes no further");
    // The client learns it from the craft byte.
    assert_eq!(EconConfig::from_craft_bits(EconConfig::B_CAT.craft_bits()).forge_catalysts(g(3)), 1);
    assert_eq!(EconConfig::from_args(&["--divine-catalyst".into()]).catalyst_x, CATALYST_X);
    assert!(EconConfig::FLAGS.contains(&"--divine-catalyst"));
}

/// Through the world: a Legendary piece at a tier 3 forge with the bars and essence does not
/// go Divine without a catalyst; with one it does, and the catalyst is gone.
#[test]
fn the_forge_takes_a_catalyst_for_divine() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    w.econ_cfg = EconConfig::B_CAT;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let i = id as usize;
    let mut shop = ws::Workshop::default();
    shop.tiers = [3; ws::STATIONS];
    w.restore_workshop(id, shop, 0);
    let start = item::weapon(lw_kernel::class::KNIGHT, 6) | Mods { rarity: 3, ..Mods::default() }.pack();
    w.chars[i].equip[0] = start;
    w.chars[i].pos = ws::spot(&w.terrain, FORGE);
    let (_, cost, bars) = w.econ_cfg.forge_cost(start, 3).unwrap();
    let got = w.chars[i].give_stock(ESSENCE, cost[2]);
    w.ledger.minted[ESSENCE] += got as u64;
    let (metal, n) = bars.unwrap();
    w.chars[i].pack[0] = item::ingot(metal, n.min(999));
    if n > 999 {
        w.chars[i].pack[1] = item::ingot(metal, n - 999);
    }
    let job = |w: &mut World| {
        w.command(id, Command::Workshop { op: ws::OP_FORGE, a: 0, b: 0 });
        w.step();
    };
    job(&mut w);
    assert_eq!(w.chars[i].equip[0], start, "no catalyst, no Divine");
    let free = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[i].pack[free] = item::resource(item::RES_CATALYST, 2);
    job(&mut w);
    assert_eq!(item::item(w.chars[i].equip[0]).unwrap().mods.rarity, 4, "Divine");
    assert_eq!(item::id_total(&w.chars[i].pack, item::base(catalyst())), 1, "one catalyst taken");
    w.audit().expect("ledger");
}

/// Kills drop it through the real loot code, at a rate proportional to the multiplier (a huge
/// one here so a short world run shows it), and never with the flag off.
#[test]
fn kills_drop_catalysts_only_with_the_flag() {
    let count = |x: u32| {
        let mut h = Harness::new(WorldConfig::for_seats(48, 60), pack(), 0);
        h.world.econ_cfg = EconConfig { catalyst_x: x, ..EconConfig::B_ALL };
        h.mature();
        h.world.loot_log = Some(Vec::new());
        for _ in 0..secs(120) {
            h.step();
        }
        h.world.audit().expect("ledger");
        h.world.loot_log.unwrap().iter().filter(|e| e.4 == catalyst()).count()
    };
    assert_eq!(count(0), 0);
    assert!(count(20_000) > 0, "a catalyst drops when the chance is raised");
}

/// Hours to a Divine piece: crafted (bench + bars and essence + farming one catalyst at that
/// danger) against an ordinary Divine drop of any piece, fresh (700 kills/h) and endgame (2,600).
#[test]
#[ignore]
fn measure_crafted_vs_dropped_divine() {
    println!("| Tier (danger) | Craft without catalyst, fresh / endgame | Catalyst wait, fresh / endgame | Crafted Divine, fresh / endgame | Dropped Divine (any piece), fresh / endgame | Dropped / crafted | Crafted at 3 active h a day, fresh |");
    println!("|---|---|---|---|---|---:|---:|");
    for (t, d) in [(1u8, 2u8), (3, 5), (5, 8), (6, 10), (7, 12), (8, 15), (9, 18), (10, 20)] {
        let metal = upgrade_metal(t);
        let (bm, (bmetal, bbars)) = bench_cost(t);
        let craft = |kph: u32| {
            let bars: u32 = (1..=4).map(|r| upgrade_bars(t, r)).sum();
            let ess: u32 = (1..=4).map(|r| upgrade_essence(t, r)).sum::<u32>() + bm[2];
            bars as f64 * bar_hours(metal) + bbars as f64 * bar_hours(bmetal) + ess as f64 / essence_h(PAYER_RING[t as usize], kph)
        };
        let gear = lw_kernel::loot::LIVE.ring_bp(d).0 as f64 / 10_000.0;
        let d_ppm = RARITY_B.row(d)[4] as f64 / 1e6;
        let drop_h = |kph: f64| 1.0 / (kph * gear * d_ppm);
        let cat_h = |kph: f64| 1.0 / (kph * gear * d_ppm * CATALYST_X as f64);
        let (cf, ce) = (craft(PAYER_KILLS_H) + cat_h(700.0), craft(ENDGAME_KILLS_H) + cat_h(2600.0));
        println!(
            "| T{t} (D{d}) | {:.1} h / {:.1} h | {:.0} h / {:.0} h | **{:.0} h** / {:.0} h | {:.0} h / {:.0} h | {:.1}x | {:.0} days |",
            craft(PAYER_KILLS_H),
            craft(ENDGAME_KILLS_H),
            cat_h(700.0),
            cat_h(2600.0),
            cf,
            ce,
            drop_h(700.0),
            drop_h(2600.0),
            drop_h(700.0) / cf,
            cf / 3.0
        );
    }
}

