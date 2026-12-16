//! CRAFT-004 (specialisation): every input the deployed recipes ask for can be bought and sold
//! on the Market, so a player can gather, refine or fight and trade the rest.
//!
//!     cargo test --release -p lw-kernel --test crafting_trade -- --nocapture

use lw_kernel::content::Content;
use lw_kernel::item;
use lw_kernel::progression::EconConfig;
use lw_kernel::town;
use lw_kernel::workshop as ws;
use std::collections::BTreeSet;

#[test]
fn every_recipe_input_trades_on_the_market() {
    let content = Content::shipped();
    let cfg = EconConfig::B_CAT; // what the private server runs, catalyst included
    let mut inputs: BTreeSet<u64> = BTreeSet::new();
    fn add(inputs: &mut BTreeSet<u64>, m: ws::Cost, bars: Option<(u8, u32)>) {
        for k in 0..3 {
            if m[k] > 0 {
                inputs.insert(town::stackable(k));
            }
        }
        if let Some((metal, n)) = bars.filter(|b| b.1 > 0) {
            inputs.insert(town::plain(item::ingot(metal, 1)));
            let _ = n;
        }
    }
    for t in 0..=10u8 {
        let (m, b) = cfg.bench(t);
        add(&mut inputs, m, b);
        for r in 0..item::MAX_RARITY {
            let g = item::weapon(lw_kernel::class::KNIGHT, t) | item::Mods { rarity: r, ..item::Mods::default() }.pack();
            if let Ok((_, m, b)) = cfg.forge_cost(g, 3) {
                add(&mut inputs, m, b);
            }
            if cfg.forge_catalysts(g) > 0 {
                inputs.insert(town::plain(item::resource(item::RES_CATALYST, 1)));
            }
        }
    }
    for to in 2..=3u8 {
        let (m, b) = cfg.station(ws::FORGE, to);
        add(&mut inputs, m, b);
    }
    for bp in &content.blueprints {
        let (ingots, ess) = cfg.blueprint(bp);
        add(&mut inputs, [0, 0, ess], Some((bp.metal, ingots)));
    }
    for t in 0..item::TOOL_TIERS {
        let (m, b) = cfg.tool(item::PICKAXE, t);
        add(&mut inputs, m, b);
    }
    // Smelting's inputs: ore of every metal and coal.
    for metal in 0..item::METALS as u8 {
        inputs.insert(town::plain(item::ore(metal, 1)));
    }
    inputs.insert(town::plain(item::resource(item::RES_COAL, 1)));
    let catalogue: BTreeSet<u64> = town::catalogue().into_iter().collect();
    let mut names = Vec::new();
    for &code in &inputs {
        let name = if code & town::STACKABLE != 0 { town::STACK_NAMES[(code & !town::STACKABLE) as usize].to_string() } else { item::item(code).map_or("?".into(), |it| it.name()) };
        assert!(town::tradeable(code), "{name} cannot be listed");
        assert!(catalogue.contains(&code), "{name} is not in the Market's search");
        names.push(name);
    }
    println!("{} recipe inputs, all tradeable: {}", names.len(), names.join(", "));
    assert!(names.len() >= 12, "bars of every metal, essence, herb, ores, coal, the catalyst");
}
