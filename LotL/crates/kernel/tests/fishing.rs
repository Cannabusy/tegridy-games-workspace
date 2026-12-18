//! Fishing rolls (S47, 2026-12-15; FINDINGS 26, approved correction).
//!
//! `gather::roll` drew a fishing spot's count with `below(r >> 40, 3)` and the fish with
//! `below(r >> 8, n).min(below(r >> 24, n))`. `below` reads bits 32-63 of what it is given,
//! and after those shifts they are all or mostly zero, so every working gave one fish
//! (`FISH_YIELD` is 1 to 3) and every fish was a Perch whatever the rod. The count now comes
//! from bits 0-31 of the roll (`r << 32`), and the two fish draws from the high and low
//! halves of a re-mixed roll, so no two rolls share bits.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::gather::{self as ga, Node, FISHING_SPOT, FISH_YIELD};
use lw_kernel::item;
use lw_kernel::rng::{below, mix, roll};
use lw_kernel::terrain::realm_origin;
use lw_kernel::town;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

/// The count of a fishing spot: 1, 2 or 3, a third each. Exactly: `below(x, 3)` turns the
/// 2^32 windows of bits 32-63 into 0, 1, 2 in runs of 1,431,655,766, 1,431,655,765 and
/// 1,431,655,765 (a third each to one window in 4.3 billion; no whole number of windows can do
/// better). And on a seeded sample of 300,000 rolls through `gather::roll` itself, made as the
/// world makes them, whose counts are pinned so a change to the roll is seen.
#[test]
fn a_fishing_spot_gives_one_to_three_fish_a_third_each() {
    let first = |k: u64| (k << 32).div_ceil(3);
    let runs: Vec<u64> = (0..3).map(|k| first(k + 1) - first(k)).collect();
    assert_eq!(runs, [1_431_655_766, 1_431_655_765, 1_431_655_765]);
    for k in 0..3u64 {
        assert_eq!(below(first(k) << 32, 3), k as u32, "run {k} starts where it should");
        assert_eq!(below(((first(k + 1) - 1) << 32) | 0xFFFF_FFFF, 3), k as u32, "and ends there");
    }
    assert_eq!(FISH_YIELD, (1, 3));
    const N: u64 = 300_000;
    let mut by = [0u64; 4];
    for i in 0..N {
        // Rolls made the way the world makes a gathering roll: one a tick.
        let (_, n) = ga::roll(FISHING_SPOT, 3, roll(0x5EED, i as u32, 1950));
        by[n as usize] += 1;
    }
    println!("1, 2, 3 fish: {:?} of {N}", &by[1..]);
    assert_eq!(by[0], 0, "never none");
    for n in 1..=3 {
        let p = by[n] as f64 / N as f64;
        assert!((p - 1.0 / 3.0).abs() < 0.004, "{n} fish {p:.4}");
    }
    // Chi-square with 2 degrees of freedom: 13.8 is the 0.1% line.
    let e = N as f64 / 3.0;
    let chi: f64 = by[1..].iter().map(|&o| (o as f64 - e).powi(2) / e).sum();
    assert!(chi < 13.8, "chi-square {chi:.2}");
    assert_eq!(by[1..], [100_001, 99_830, 100_169], "the seeded sample is pinned");
    // Ore is as it was: 5 to 25 from the same bits.
    for i in 0..1000u64 {
        let r = mix(i);
        assert_eq!(ga::roll(0, 0, r).1, 5 + below(r, 21));
    }
}

/// A rod of tier `t` lands the first `n = t + 2` fish (at most eight), the rarer the less
/// often: the lower of two even draws, so fish `k` comes `(2(n - k) - 1) / n^2` of the time.
/// The count does not depend on the fish.
#[test]
fn the_rod_picks_the_fish_and_the_count_is_its_own_roll() {
    const N: u64 = 200_000;
    for tool in 0..=6u8 {
        let n = (tool as usize + 2).min(item::FISH);
        let mut by = vec![[0u64; 4]; item::FISH];
        for i in 0..N {
            let (g, c) = ga::roll(FISHING_SPOT, tool, roll(0x0F15 + tool as u64, i as u32, 1950));
            let k = (item::resource_of(g).unwrap() - item::RES_FISH) as usize;
            by[k][c as usize] += 1;
        }
        let total = |k: usize| by[k].iter().sum::<u64>();
        assert!((n..item::FISH).all(|k| total(k) == 0), "rod {tool} lands only the first {n}");
        for k in 0..n {
            let want = (2 * (n - k) - 1) as f64 / (n * n) as f64;
            let got = total(k) as f64 / N as f64;
            assert!((got - want).abs() < 0.006 + want * 0.05, "rod {tool} fish {k}: {got:.4} against {want:.4}");
            // A third each of 1, 2 and 3 whichever fish it is (the common ones, where a sample
            // is big enough to say).
            if total(k) >= 20_000 {
                for c in 1..=3 {
                    let p = by[k][c] as f64 / total(k) as f64;
                    assert!((p - 1.0 / 3.0).abs() < 0.015, "rod {tool} fish {k}: {c} fish {p:.4}");
                }
            }
        }
    }
}

/// Through the world itself: 60 fishing spots each give 1, 2 or 3 fish in all (a spot holds a
/// fixed amount, GATH-011), all three counts turn up, and more than one kind of fish on a tier 3
/// rod.
#[test]
fn working_a_fishing_spot_gives_one_to_three_of_several_fish() {
    let (mut w, id) = angler();
    let all = spots(&w);
    assert!(all.len() >= 60, "{} spots", all.len());
    let mut seen_counts = [false; 4];
    let mut kinds = std::collections::BTreeSet::new();
    for &spot in all.iter().take(60) {
        let (g, n, _) = work(&mut w, id, spot, item::tool(item::ROD, 3));
        seen_counts[n as usize] = true;
        kinds.insert(g);
    }
    assert_eq!(seen_counts, [false, true, true, true], "1, 2 and 3 fish all come");
    assert!(kinds.len() >= 3, "several kinds of fish on a tier 3 rod: {kinds:?}");
    w.audit().expect("the books balance");
}

fn angler() -> (World, u32) {
    let content = Content::shipped();
    lw_kernel::set::install(&content.sets);
    let mut w = World::new(WorldConfig::for_seats(5, 16), Arc::new(content));
    w.sites.clear();
    for m in w.monsters.iter_mut() {
        (m.hp, m.respawn_at) = (0, u32::MAX);
    }
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    (w, id)
}

use lw_kernel::content::Content;

fn all_nodes(w: &World) -> Vec<Node> {
    let (ox, oy) = realm_origin(w.terrain.island, 0);
    let n = w.terrain.island;
    (oy..oy + n).flat_map(|y| (ox..ox + n).map(move |x| (x, y))).filter_map(|(x, y)| ga::node_at(&w.terrain, x, y)).collect()
}

fn spots(w: &World) -> Vec<Node> {
    all_nodes(w).into_iter().filter(|n| n.kind == FISHING_SPOT).collect()
}

/// One working of `node` with `tool` in an otherwise empty pack: (what, how many, ticks).
fn work(w: &mut World, id: u32, node: Node, tool: item::Gear) -> (item::Id, u32, u32) {
    w.nodes_taken.clear();
    let p = node.pos();
    let at = V2::new(p.x + ONE, p.y);
    let c = &mut w.chars[id as usize];
    c.pack = [0; item::PACK_SLOTS];
    c.pack[0] = tool;
    c.pos = at;
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(w.gather_view(id).1.state, ga::WORKING);
    let t0 = w.tick;
    while w.gather_view(id).1.state == ga::WORKING {
        let c = &mut w.chars[id as usize];
        (c.pos, c.hp) = (at, c.max_hp());
        w.step();
    }
    let v = w.gather_view(id).1;
    assert_eq!(v.state, ga::DONE);
    (v.item, v.count as u32, w.tick - t0)
}

/// What fishing comes to, per working and per hour, by rod tier, with and without the two
/// shipped Prospector pieces a Knight can wear (Prospector Plate + Ring of the Wanderer, +15%
/// yield). Value is `town::resource_price` (the Market's reference price for each fish), not
/// gold made: fishing mints no gold, the Shop buys nothing and residents never buy, so fish
/// turn into gold only by selling to other players (2% tax). A copper vein's ore is the control.
/// Run on the old and the new roll: `cargo test --release -p lw-kernel --test fishing --
/// --ignored --nocapture measure_fishing`.
#[test]
#[ignore]
fn measure_fishing() {
    const TIMES: u32 = 6000;
    let (mut w, id) = angler();
    let spot = spots(&w)[0];
    let vein = *all_nodes(&w).iter().find(|n| n.kind == 0).unwrap();
    let realm_spots = spots(&w).len();
    let content = w.content.clone();
    let gear = |k: &str| item::def_gear(content.items.by_key(k).unwrap().def);
    let plain = w.chars[id as usize].equip;
    let mut worn = plain;
    worn[2] = gear("plate-prospector-plate");
    worn[3] = gear("ring-ring-of-the-wanderer");
    println!("\nFishing, {TIMES} workings of one spot per row (a realm has {realm_spots} spots, each spent 600 s for whoever worked it)");
    println!("| Rod | Prospector | Fish a working | Fish kinds landed (share, first to last) | Value a working (gold, reference) | Ticks a working | Fish an hour, continuous | Value an hour, continuous | Fish an hour, one realm's spots | Value an hour, one realm's spots |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for tier in 0..=6u8 {
        for pros in [false, true] {
            let c = &mut w.chars[id as usize];
            c.equip = if pros { worn } else { plain };
            c.recompute();
            let (mut fish, mut value, mut ticks) = (0u64, 0i64, 0u64);
            let mut kinds = [0u64; item::FISH];
            for _ in 0..TIMES {
                let (g, n, t) = work(&mut w, id, spot, item::tool(item::ROD, tier));
                let k = (0..item::FISH).find(|&k| item::base(item::resource(item::RES_FISH + k as u8, 1)) == g).expect("a fish");
                fish += n as u64;
                kinds[k] += 1;
                value += n as i64 * town::resource_price(item::RES_FISH + k as u8);
                ticks += t as u64;
            }
            let per = |x: f64| x / TIMES as f64;
            let workings_h = (3600 * TICK_HZ) as f64 / per(ticks as f64);
            // Each spot gives one working per 600 s to a player: an hour of going round one
            // realm's spots is at most 6 workings a spot (walking not counted).
            let spot_h = workings_h.min(6.0 * realm_spots as f64);
            let shares: Vec<String> = kinds.iter().filter(|&&k| k > 0).map(|&k| format!("{:.0}%", 100.0 * k as f64 / TIMES as f64)).collect();
            println!(
                "| T{tier} | {} | {:.3} | {} | {:.0} | {:.1} | {:.0} | {:.0} | {:.0} | {:.0} |",
                if pros { "2 pieces (+15%)" } else { "none" },
                per(fish as f64),
                shares.join(" / "),
                per(value as f64),
                per(ticks as f64),
                workings_h * per(fish as f64),
                workings_h * per(value as f64),
                spot_h * per(fish as f64),
                spot_h * per(value as f64)
            );
        }
    }
    for pros in [false, true] {
        let c = &mut w.chars[id as usize];
        c.equip = if pros { worn } else { plain };
        c.recompute();
        let ore: u64 = (0..TIMES).map(|_| work(&mut w, id, vein, item::tool(item::PICKAXE, 3)).1 as u64).sum();
        println!("| control: copper vein, T3 pickaxe | {} | ore {:.3} a working | | | | | | | |", if pros { "2 pieces (+15%)" } else { "none" }, ore as f64 / TIMES as f64);
    }
    w.audit().expect("the books balance");
}
