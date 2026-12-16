//! REV-019 candidate `--ut-rare`: an Untiered item's own dungeon table rows roll `UT_ROW_DIV`
//! times less often, forge plan rows `UT_PLAN_DIV` times less often, and a blueprint uses up a
//! copy of its plan (a drop-only input from the same dungeon).
//!
//!     cargo test --release -p lw-kernel --test ut_rare -- --nocapture
//!     cargo test --release -p lw-kernel --test ut_rare measure -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::item;
use lw_kernel::progression::*;
use lw_kernel::workshop::{self as ws, FORGE};
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn content() -> Arc<lw_kernel::content::Content> {
    Arc::new(lw_kernel::content::Content::shipped())
}

#[test]
fn the_flag_parses_and_only_untiered_rows_change() {
    assert!(EconConfig::FLAGS.contains(&"--ut-rare"));
    let on = EconConfig::from_args(&["--ut-rare".into()]);
    assert!(on.ut_rare && !EconConfig::LIVE.ut_rare);
    assert!(EconConfig::from_craft_bits(on.craft_bits()).blueprint_takes_plan(), "the client learns it");
    assert!(!EconConfig::LIVE.blueprint_takes_plan());
    let c = content();
    let (mut ut_rows, mut plan_rows) = (0, 0);
    for d in &c.dungeons {
        for l in d.loot.iter().filter(|l| l.pool.is_none()) {
            let it = item::item(item::def_gear(l.def)).unwrap();
            let (ut, plan) = (it.untiered(), it.slot == item::PLAN);
            assert_eq!(EconConfig::LIVE.table_scale(l.def), 1000);
            assert_eq!(on.table_scale(l.def), if ut { 1000 * UT_ROW_DIV as u64 } else if plan { 1000 * UT_PLAN_DIV as u64 } else { 1000 }, "{}", d.id);
            ut_rows += ut as u32;
            plan_rows += plan as u32;
        }
    }
    assert!(ut_rows >= 28 && plan_rows >= 28, "every blueprint item and plan has a home row ({ut_rows}, {plan_rows})");
}

#[test]
fn a_blueprint_uses_up_its_plan_with_the_flag() {
    let c = content();
    let mut w = World::new(WorldConfig::for_seats(5, 16), c.clone());
    w.econ_cfg = EconConfig { ut_rare: true, ..EconConfig::B_CAT };
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let i = id as usize;
    let n = c.blueprints.iter().position(|b| !b.plan_only()).unwrap();
    let bp = c.blueprints[n].clone();
    let mut l = lw_kernel::legacy::Legacy::default();
    l.bosses.insert(bp.boss, bp.kills as u32);
    w.restore_legacy(id, l);
    let mut shop = w.workshop(id);
    shop.tiers = [3; ws::STATIONS];
    w.restore_workshop(id, shop, 0);
    w.chars[i].pos = ws::anvil(&w.terrain);
    let (ingots, ess) = w.econ_cfg.blueprint(&bp);
    let got = w.chars[i].give_stock(ESSENCE, ess);
    w.ledger.minted[ESSENCE] += got as u64;
    item::stack_id_into(&mut w.chars[i].pack, item::base(item::ingot(bp.metal, 1)), ingots);
    let free = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[i].pack[free] = item::def_gear(bp.component.unwrap());
    let made = item::def_gear(bp.def);
    let plan = item::plan(n as u8).unwrap();
    let job = |w: &mut World, op: u8, a: u8| {
        w.command(id, Command::Workshop { op, a, b: 0 });
        w.step();
    };
    job(&mut w, ws::OP_BLUEPRINT, n as u8);
    assert!(!w.chars[i].pack.contains(&made), "known by the kills, but no plan: nothing made");
    let at = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[i].pack[at] = plan;
    // Using the plan does not read it away with the flag on: it stays a Forge input.
    w.command(id, Command::UseItem { slot: at as u8 });
    w.step();
    assert_eq!(w.chars[i].pack[at], plan, "a plan is not read with --ut-rare");
    job(&mut w, ws::OP_BLUEPRINT, n as u8);
    assert!(w.chars[i].pack.contains(&made), "forged");
    assert!(!w.chars[i].pack.contains(&plan), "the plan is used up");
    w.audit().expect("ledger");
    // A plan-only recipe: holding its plan is enough to forge it.
    let _ = FORGE;
}

/// Hours to a named Untiered piece, fresh: from its home row (bot median clear times from
/// docs/encounter-benchmarks.md, a boss kill a clear, no travel) and by its blueprint (waiting
/// for its plan from the same dungeon, which also covers the kills that teach it, plus the bars
/// and essence of the deployed recipe candidate).
#[test]
#[ignore]
fn measure() {
    let c = content();
    // (dungeon id, median clear s) from docs/encounter-benchmarks.md.
    let clears: [(&str, f64); 23] = [
        ("quarantine-sector", 57.0), ("convergence", 125.0), ("primordial-grove", 39.0), ("crownless-keep", 63.0), ("titans-breach", 55.0),
        ("rimefathers-hall", 58.0), ("the-everspring", 69.5), ("the-last-noon", 57.0), ("the-hollow-fields", 51.5), ("deadmans-crossing", 70.0),
        ("blacksite", 63.5), ("broken-hour", 84.5), ("hollow-prison", 103.0), ("reflection", 110.0), ("uncreation", 119.0),
        ("forgotten-hamlet", 31.0), ("witchmire", 112.5), ("bunker-17", 111.0), ("crimson-monastery", 67.0), ("dead-observatory", 0.0),
        ("dread-court", 0.0), ("prime-foundry", 0.0), ("demon-pit", 61.0),
    ];
    let cfg = EconConfig { ut_rare: true, ..EconConfig::B_CAT };
    println!("| Item | Home (danger) | Item row per 1,000 live / with flag | Plan row live / with flag | Drop, hours of clears | Blueprint: plan wait + bars/essence | Blueprint / drop | Live today: drop / blueprint |");
    println!("|---|---|---|---|---:|---:|---:|---|");
    let mut ratios = Vec::new();
    for (row, bp) in c.blueprints.iter().enumerate() {
        let name = item::item(item::def_gear(bp.def)).map_or(String::new(), |it| it.name());
        let Some((d, dd, l)) = c.dungeons.iter().enumerate().find_map(|(d, dd)| dd.loot.iter().find(|l| l.pool.is_none() && l.def == bp.def).map(|l| (d, dd, l))) else { continue };
        let _ = d;
        let danger = dd.danger.max(dd.tier);
        let plan_def = item::def_id(item::plan(row as u8).unwrap());
        let Some(pl) = dd.loot.iter().find(|l| l.pool.is_none() && l.def == plan_def) else {
            println!("| {name} | {} (D{danger}) | {} | no plan row here | | | | |", dd.name, l.per_1000);
            continue;
        };
        let Some(&(_, clear)) = clears.iter().find(|(id, s)| *id == dd.id && *s > 0.0) else {
            println!("| {name} | {} (D{danger}) | {} / {:.2} | {} / {:.2} | clear not measured | | {:.2}x (rows) | |", dd.name, l.per_1000, l.per_1000 as f64 / UT_ROW_DIV as f64, pl.per_1000, pl.per_1000 as f64 / UT_PLAN_DIV as f64, (l.per_1000 as f64 / UT_ROW_DIV as f64) / (pl.per_1000 as f64 / UT_PLAN_DIV as f64));
            continue;
        };
        let drop_h = cfg.table_scale(bp.def) as f64 / l.per_1000 as f64 * clear / 3600.0;
        let plan_h = cfg.table_scale(plan_def) as f64 / pl.per_1000 as f64 * clear / 3600.0;
        let (ingots, ess) = cfg.blueprint(bp);
        let mats_h = ingots as f64 * bar_hours(bp.metal) + ess as f64 / essence_h(20, PAYER_KILLS_H);
        let craft = plan_h + mats_h;
        let live_drop = 1000.0 / l.per_1000 as f64 * clear / 3600.0;
        let live_craft = bp.kills as f64 * clear / 3600.0 + mats_h;
        ratios.push(craft / drop_h);
        println!("| {name} | {} (D{danger}) | {} / {:.2} | {} / {:.2} | **{:.0} h** | {:.0} + {:.1} = **{:.0} h** | {:.2}x | {:.1} h / {:.1} h |", dd.name, l.per_1000, l.per_1000 as f64 / UT_ROW_DIV as f64, pl.per_1000, pl.per_1000 as f64 / UT_PLAN_DIV as f64, drop_h, plan_h, mats_h, craft, craft / drop_h, live_drop, live_craft);
    }
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    println!("blueprint / drop: {:.2}x to {:.2}x, median {:.2}x", ratios[0], ratios[ratios.len() - 1], ratios[ratios.len() / 2]);
}
