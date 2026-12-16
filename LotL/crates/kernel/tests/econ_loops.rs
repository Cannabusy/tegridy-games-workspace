//! UPG-006 (amendment A §6): no profitable loop, multiplication, rarity bypass or arbitrage in
//! making, forging, scrapping, rerolling or buying from the shop, under every combination of
//! the crafting candidates (`--upgrade-candidate`, `--recipe-candidate`, `--scrap-candidate`).
//! The printing test lists every finding by config:
//!
//!     cargo test --release -p lw-kernel --test econ_loops -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::item::{self, Gear, Mods};
use lw_kernel::progression::EconConfig;
use lw_kernel::workshop as ws;
use lw_kernel::town;

fn content() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

/// The eight combinations of the three crafting switches, live first.
fn configs() -> Vec<(String, EconConfig)> {
    let mut v = Vec::new();
    for bits in 0..8u8 {
        let cfg = EconConfig { upgrade_bars: bits & 1 != 0, recipes: bits & 2 != 0, scrap: bits & 4 != 0, ..EconConfig::LIVE };
        let name = ["upgrade", "recipe", "scrap"].iter().enumerate().filter(|(i, _)| bits >> i & 1 != 0).map(|(_, n)| *n).collect::<Vec<_>>().join("+");
        v.push((if name.is_empty() { "live".into() } else { name }, cfg));
    }
    v
}

/// The flags the reviewer switched on (REV-007): every crafting candidate.
const DEPLOYED: EconConfig = EconConfig::B_ALL;

fn with_rarity(g: Gear, r: u8) -> Gear {
    let it = item::item(g).unwrap();
    item::gear_of(it.id) | Mods { rarity: r, ..Mods::default() }.pack()
}

/// Kill materials and bars by metal, as one list of (thing, amount).
fn spend(m: ws::Cost, bars: &[Option<(u8, u32)>]) -> Vec<(u64, u32)> {
    let mut v: Vec<(u64, u32)> = (0..3).map(|k| (town::stackable(k), m[k])).collect();
    for &(metal, n) in bars.iter().flatten() {
        let code = item::base(item::ingot(metal, 1)) as u64;
        match v.iter_mut().find(|e| e.0 == code) {
            Some(e) => e.1 += n,
            None => v.push((code, n)),
        }
    }
    v
}

fn amount(v: &[(u64, u32)], code: u64) -> u32 {
    v.iter().filter(|e| e.0 == code).map(|e| e.1).sum()
}

fn nm(code: u64) -> String {
    if code & town::STACKABLE != 0 {
        return town::STACK_NAMES[(code & !town::STACKABLE) as usize].to_string();
    }
    item::item(code).map_or(format!("{code:x}"), |it| it.name())
}

fn worth(v: &[(u64, u32)]) -> i64 {
    v.iter().map(|&(c, n)| town::default_price(c) * n as i64).sum()
}

/// Every way a piece can be scrapped for more of some input than making it took: (config,
/// design, rarity, what). Empty means no loop.
fn scrap_findings(cfg: &EconConfig, blueprints: &[ws::Blueprint]) -> Vec<String> {
    let mut out = Vec::new();
    for g0 in item::all_gear() {
        for r in 0..=item::MAX_RARITY {
            let g = with_rarity(g0, r);
            let (Some((m, b1, b2)), Some((back, bb))) = (cfg.recipe_of(g, blueprints), cfg.scrap_back(g, blueprints)) else { continue };
            let made = spend(m, &[b1, b2]);
            let got = spend(back, &bb);
            for &(code, n) in &got {
                let cost = amount(&made, code);
                if n > 0 && n >= cost {
                    out.push(format!("{} r{r}: {} back {n} for {cost} in", nm(g), nm(code)));
                }
            }
            if worth(&got) >= worth(&made) && worth(&made) > 0 {
                out.push(format!("{} r{r}: worth {} back for {} in", nm(g), worth(&got), worth(&made)));
            }
        }
    }
    out
}

/// Shop gear (T0-T3, plain) scrapped, or forged and then scrapped: what comes back is worth
/// less than the gold and materials that went in.
fn shop_findings(cfg: &EconConfig, c: &lw_kernel::content::Content) -> Vec<String> {
    let mut out = Vec::new();
    for code in town::shop_catalogue(&c.dungeons) {
        let Some(it) = item::item(code).filter(|it| it.slot <= item::RING) else { continue };
        let price = town::shop_cost(code, &c.dungeons).unwrap();
        for r in 0..=item::MAX_RARITY {
            let g = with_rarity(code, r);
            let (back, bb) = cfg.scrap_back(g, &c.blueprints).unwrap();
            let got = worth(&spend(back, &bb));
            // The forge path on top of the shop price.
            let (m, _, fb) = cfg.recipe_of(g, &c.blueprints).unwrap();
            let bench = spend(cfg.bench(it.tier).0, &[cfg.bench(it.tier).1]);
            let forged = worth(&spend(m, &[fb])) - worth(&bench);
            if got >= price + forged.max(0) {
                out.push(format!("{} r{r}: scrap worth {got} for shop {price} + forge {forged}", nm(g)));
            }
        }
    }
    out
}

/// No config with the candidate recipes (the deployed flags among them) gives back as much of
/// any input, or as much worth, as went in. The rest are the live recipes, listed by
/// `list_loop_findings` and kept as they are (candidates off is the live game, byte for byte).
#[test]
fn scrap_never_pays_back_what_making_took() {
    let c = content();
    for (name, cfg) in configs().into_iter().filter(|c| c.1.recipes) {
        let f = scrap_findings(&cfg, &c.blueprints);
        assert!(f.is_empty(), "{name}: {} loops, first {:?}", f.len(), &f[..f.len().min(5)]);
    }
}

/// Buying from the shop and scrapping (forged or not) never earns more than it costs, under
/// the candidate recipes.
#[test]
fn shop_then_scrap_is_no_arbitrage() {
    let c = content();
    for (name, cfg) in configs().into_iter().filter(|c| c.1.recipes) {
        let f = shop_findings(&cfg, &c);
        assert!(f.is_empty(), "{name}: {:?}", &f[..f.len().min(5)]);
    }
}

/// Rarity is only raised one step at a time by the forge, never past the forge's cap, never past
/// Divine; rerolling at the enchanting table keeps rarity, tier and the number of enchantments.
#[test]
fn no_rarity_bypass() {
    for g0 in item::all_gear() {
        for r in 0..=item::MAX_RARITY {
            let g = with_rarity(g0, r);
            for tier in 1..=ws::MAX_TIER {
                match ws::forge_plan(g, tier) {
                    Ok((to, _)) => {
                        assert_eq!(to, r + 1);
                        assert!(to <= ws::forge_cap(tier));
                        let up = item::forge_rarity(g, 7);
                        assert_eq!(item::item(up).unwrap().mods.rarity, to);
                    }
                    Err(_) => assert!(r == item::MAX_RARITY || r + 1 > ws::forge_cap(tier)),
                }
            }
            let it = item::item(g).unwrap();
            for seed in 0..8u64 {
                let rolled = item::reroll_luck(g, 3, seed * 0x9E37_79B9);
                let after = item::item(rolled).unwrap();
                assert_eq!((after.mods.rarity, after.tier, after.id), (r, it.tier, it.id));
                let n = after.mods.ench.iter().filter(|e| e.kind != 0).count();
                assert!(n <= r as usize, "{}: {n} enchantments at rarity {r}", nm(g));
            }
        }
        // Divine is the end: the forge does nothing more.
        let d = with_rarity(g0, item::MAX_RARITY);
        assert_eq!(item::forge_rarity(d, 1), d);
    }
}

/// Through the world, with the deployed flags: make a piece at the bench and scrap it, again
/// and again. Every input only goes down, and the ledger balances.
#[test]
fn craft_and_scrap_loop_only_loses() {
    use lw_kernel::world::{Command, Kind, World};
    let mut w = World::new(WorldConfig::for_seats(5, 16), content());
    w.econ_cfg = DEPLOYED;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    let i = id as usize;
    w.set_online(id, true);
    for (k, n) in [(0, 900), (1, 900), (2, 999)] {
        let g = w.chars[i].give_stock(k, n);
        w.ledger.minted[k] += g as u64;
    }
    let (_, Some((metal, bars))) = DEPLOYED.bench(1) else { panic!("bench takes bars") };
    let free = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[i].pack[free] = item::ingot(metal, (bars * 4).min(999));
    let ingots = |w: &World| item::id_total(&w.chars[i].pack, item::base(item::ingot(metal, 1)));
    let mut last = (w.chars[i].inv, ingots(&w));
    let mut cycles = 0;
    loop {
        w.chars[i].pos = ws::spot(&w.terrain, ws::BENCH);
        w.command(id, Command::Workshop { op: ws::OP_CRAFT, a: item::WEAPON, b: 1 });
        w.step();
        let Some(slot) = w.chars[i].pack.iter().position(|&g| item::item(g).is_some_and(|it| it.slot == item::WEAPON)) else { break };
        w.chars[i].pos = ws::spot(&w.terrain, ws::FORGE);
        w.command(id, Command::Workshop { op: ws::OP_SCRAP, a: slot as u8, b: 0 });
        w.step();
        assert_eq!(w.chars[i].pack[slot], 0, "scrapped");
        let now = (w.chars[i].inv, ingots(&w));
        assert!(now.1 < last.1, "bars only go down: {} then {}", last.1, now.1);
        assert!((0..3).all(|k| now.0[k] <= last.0[k]), "materials only go down: {:?} then {:?}", last.0, now.0);
        last = now;
        cycles += 1;
    }
    assert!(cycles >= 3, "made and scrapped {cycles} times before running out");
    w.audit().expect("ledger");
}

/// The findings by config, for the report (live has some; the deployed flags must have none).
#[test]
#[ignore]
fn list_loop_findings() {
    let c = content();
    for (name, cfg) in configs() {
        let s = scrap_findings(&cfg, &c.blueprints);
        let sh = shop_findings(&cfg, &c);
        println!("| {name} | {} | {} | {} |", s.len(), sh.len(), s.iter().chain(&sh).take(3).cloned().collect::<Vec<_>>().join("; "));
    }
}

/// GATH-005: kill-material income by ring (herb is not gathered; it drops like essence).
#[test]
#[ignore]
fn print_kill_materials_per_hour() {
    for (i, &(h, o, e)) in lw_kernel::loot::MATERIALS.iter().enumerate() {
        let ko = o * lw_kernel::progression::KILL_ORE_PCT;
        println!("| {} | {h}% / {o}% / {e}% | {} / {} / {} | {} / {} / {} | {} / {} |", i + 1, h * 7, o * 7, e * 7, h * 26, o * 26, e * 26, ko * 7 / 100, ko * 26 / 100);
    }
}

/// UPG-005: hours to a Legendary or Divine piece by dropping it (rarity B, any piece at the
/// danger) against making it (bench + forge path, deployed recipes), fresh and endgame.
#[test]
#[ignore]
fn measure_drop_vs_craft() {
    use lw_kernel::progression::*;
    println!("| Tier (danger) | Craft to Legendary, fresh / endgame | Craft to Divine, fresh / endgame | Drop a Legendary (any piece), fresh / endgame | Drop a Divine (any piece), fresh / endgame | Boss kills per Legendary / Divine |");
    println!("|---|---|---|---|---|---|");
    for (t, d) in [(1u8, 3u8), (3, 5), (6, 10), (8, 15), (10, 20)] {
        let metal = upgrade_metal(t);
        let (bm, (bmetal, bbars)) = bench_cost(t);
        let craft = |to: u8, kph: u32| {
            let bars: u32 = (1..=to).map(|r| upgrade_bars(t, r)).sum();
            let ess: u32 = (1..=to).map(|r| upgrade_essence(t, r)).sum::<u32>() + bm[2];
            bars as f64 * bar_hours(metal) + bbars as f64 * bar_hours(bmetal) + ess as f64 / essence_h(PAYER_RING[t as usize], kph)
        };
        let row = RARITY_B.row(d);
        let boss = RARITY_B_BOSS.row(d);
        let gear = lw_kernel::loot::LIVE.ring_bp(d).0 as f64 / 10_000.0;
        let drop = |r: usize, kph: f64| 1.0 / (kph * gear * row[r] as f64 / 1e6);
        println!(
            "| T{t} (D{d}) | {:.1} h / {:.1} h | {:.1} h / {:.1} h | {:.0} h / {:.0} h | {:.0} h / {:.0} h | {:.0} / {:.0} |",
            craft(3, PAYER_KILLS_H),
            craft(3, ENDGAME_KILLS_H),
            craft(4, PAYER_KILLS_H),
            craft(4, ENDGAME_KILLS_H),
            drop(3, 700.0),
            drop(3, 2600.0),
            drop(4, 700.0),
            drop(4, 2600.0),
            1e6 / (1.5 * boss[3] as f64),
            1e6 / (1.5 * boss[4] as f64)
        );
    }
}

/// CRAFT-006: every recipe's inputs against its output at default guide prices (deployed
/// recipes). A margin above 0 means making it and selling it at guide earns.
#[test]
#[ignore]
fn measure_recipe_margins() {
    use lw_kernel::progression::*;
    let c = content();
    let p = |code: u64| town::default_price(code) as f64;
    let ing = |m: u8| p(item::ingot(m, 1));
    let ess = p(town::stackable(2));
    let herb = p(town::stackable(0));
    let pr = |name: String, cost: f64, out: f64| println!("| {name} | {:.0} | {:.0} | {:+.0}% |", cost, out, (out - cost) * 100.0 / cost.max(1.0));
    println!("| Recipe | Inputs at guide | Output at guide | Margin |\n|---|---:|---:|---:|");
    for m in 0..item::METALS as u8 {
        let coal = ws::smelt_coal(m) as f64 * p(item::resource(item::RES_COAL, 1));
        pr(format!("Smelt {} ingot", item::item(item::ingot(m, 1)).unwrap().name()), ws::SMELT_ORE as f64 * p(item::ore(m, 1)) + coal, ing(m));
    }
    for t in 0..=10u8 {
        let (m, (metal, bars)) = bench_cost(t);
        let g = item::weapon(lw_kernel::class::KNIGHT, t);
        pr(format!("Bench T{t} weapon"), bars as f64 * ing(metal) + m[2] as f64 * ess, p(g));
        for to in 1..=4u8 {
            let cost = upgrade_bars(t, to) as f64 * ing(upgrade_metal(t)) + upgrade_essence(t, to) as f64 * ess;
            let up = p(with_rarity(g, to)) - p(with_rarity(g, to - 1));
            if t % 3 == 0 || t == 10 {
                pr(format!("Forge T{t} weapon to rarity {to} (guide gain)"), cost, up);
            }
        }
    }
    for b in ws::BREWS.iter() {
        pr(format!("Brew {}", item::item(item::consumable(b.kind)).unwrap().name()), b.herbs as f64 * herb + b.essence as f64 * ess, p(item::consumable(b.kind)));
    }
    for k in ws::COOKS.iter() {
        let cost: f64 = k.takes().map(|(kind, n)| n as f64 * p(item::resource(kind, 1))).sum::<f64>() + k.herbs as f64 * herb + k.essence as f64 * ess;
        let f = item::food(k.food, 1);
        pr(format!("Cook {}", item::item(f).unwrap().name()), cost, p(f));
    }
    for kind in 0..=item::ROD {
        for t in 0..item::TOOL_TIERS {
            let (m, b) = EconConfig::B_ALL.tool(kind, t);
            let cost = m[0] as f64 * herb + m[2] as f64 * ess + b.map_or(0.0, |(metal, n)| n as f64 * ing(metal));
            pr(format!("Tool {}", item::item(item::tool(kind, t)).unwrap().name()), cost, p(item::tool(kind, t)));
        }
    }
    for bp in &c.blueprints {
        let (i, e) = EconConfig::B_ALL.blueprint(bp);
        let g = item::def_gear(bp.def);
        pr(format!("Blueprint {}", item::item(g).unwrap().name()), i as f64 * ing(bp.metal) + e as f64 * ess, p(g));
    }
}
