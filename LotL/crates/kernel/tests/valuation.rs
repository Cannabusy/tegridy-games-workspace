//! DR-03 / DR-08 (Austin's decision response 2026-12-16): the share of each equipment design
//! among dropped pieces, by danger, drawn by the game's own drop function. With the gear chance
//! and rarity B it gives the specific-item drop rate per hour that the valuation candidate
//! (tools/valuation) and the specific-item acquisition tables use.
//!
//! ```text
//! cargo test --release -p lw-kernel --test valuation design_shares -- --ignored --nocapture > shares.csv
//! ```

use lw_kernel::item;
use lw_kernel::loot::Enchants;
use lw_kernel::progression::{RARITY_B, RARITY_B_BOSS};
use lw_kernel::rng::mix;
use std::collections::BTreeMap;

/// The share of every design (`item::def_id`, rarity and enchantments aside) among pieces that
/// drop at each danger, ordinary and boss, over every loot theme and no looter class (the
/// generic rate; a looter's own class is favoured 40% of the time). Printed as CSV.
#[test]
#[ignore]
fn design_shares() {
    let n: u64 = std::env::var("LOTL_SHARE_N").ok().and_then(|v| v.parse().ok()).unwrap_or(140_000);
    println!("kind,danger,def_id,key,share");
    for boss in [false, true] {
        for d in 1..=20u8 {
            let row = if boss { RARITY_B_BOSS.row(d) } else { RARITY_B.row(d) };
            let mut count: BTreeMap<u32, u64> = BTreeMap::new();
            for i in 0..n {
                let theme = (i % item::LOOT_BIAS.len() as u64) as u8;
                let g = item::drop_for_ppm(d, boss, None, theme, row, Enchants::Full, mix(i ^ (d as u64) << 40 ^ (boss as u64) << 48 ^ 0xDA7A));
                *count.entry(item::def_id(g)).or_default() += 1;
            }
            for (id, c) in count {
                println!("{},{d},{id},{},{:.7}", if boss { "boss" } else { "ordinary" }, item::def_key(id).unwrap_or_default(), c as f64 / n as f64);
            }
        }
    }
}

/// Hours of the workbench (a Common piece of a chosen design) and of each forge step, by item
/// tier, for the tier's paying player (essence at `PAYER_RING`, fresh 700 or endgame 2,600 kills
/// an hour; bars from their own mining at the candidate rates). The catalyst wait is added by
/// the valuation tool. Printed as CSV.
#[test]
#[ignore]
fn craft_hours() {
    use lw_kernel::progression::*;
    println!("craft,tier,step,bars,essence,catalysts,hours_fresh,hours_endgame");
    for t in 0..=10u8 {
        let ring = PAYER_RING[t as usize];
        let metal = upgrade_metal(t);
        let h = |bars: u32, ess: u32, kph: u32| bars as f64 * bar_hours(metal) + ess as f64 / essence_h(ring, kph);
        let (cost, (_, bars)) = bench_cost(t);
        println!("craft,{t},bench,{bars},{},0,{:.3},{:.3}", cost[2], h(bars, cost[2], PAYER_KILLS_H), h(bars, cost[2], ENDGAME_KILLS_H));
        for to in 1..=4u8 {
            let (b, e) = (upgrade_bars(t, to), upgrade_essence(t, to));
            println!("craft,{t},{to},{b},{e},{},{:.3},{:.3}", catalysts_for(to), h(b, e, PAYER_KILLS_H), h(b, e, ENDGAME_KILLS_H));
        }
    }
}
