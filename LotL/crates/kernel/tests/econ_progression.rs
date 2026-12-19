//! S59 (amendment P121-A §2-7, 2026-12-16): loot, gathering and upgrade measurements, and the
//! candidate switches (rarity by danger, gathering scale, bar upgrade recipes), all off by
//! default. The fast tests prove the switches off are today's game, byte for byte; the
//! `#[ignore]` ones print the tables of `docs/economy-progression-2026-12-16.md`:
//!
//!     cargo test --release -p lw-kernel --test econ_progression -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::harness::Harness;

fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

/// A matured world of residents fighting for two minutes: every kill's loot (gear rarity,
/// enchantments, materials) and every gathering is in the hash.
fn world_hash() -> u64 {
    let mut h = Harness::new(WorldConfig::for_seats(48, 60), pack(), 0);
    h.mature();
    for _ in 0..secs(120) {
        h.step();
    }
    h.state_hash()
}

/// The world's state with every S59 switch off, pinned on main 6a56d85 before S59 changed a
/// line: live loot, gathering and forging are byte for byte what they were. Re-pinned once for
/// the approved resident correction (P121 §14: residents start with no gold, get no daily gold
/// and never buy), which changes the live world on purpose; before it the hash was
/// 0x3f25_2798_7b8d_ebae, checked again on the merge. Re-pinned for protocol 132 (DUNG-001,
/// 2026-12-17): dungeon slots grew to 64 tiles and moved, so every dungeon monster's map
/// position moved with them (the hash holds positions); the same run hashed without positions
/// (every character's level, XP, health, bank, inventory and gear; every monster's health and
/// respawn; every instance's dungeon and seed) was 0x2374_42e8_6b97_5278 on main 8fccfc9 and
/// on this change alike. Before it the hash was 0x62cb_308d_ee09_9e3b. Re-pinned for protocol
/// 136 (DUNG-007, 2026-12-17): five older dungeons gained enemy kinds, a miniboss (a boss, so
/// its own loot roll), objectives and boss mechanics, and Demon Pit's map varies, which
/// changes what residents fight and find on purpose. With those five dungeons' content and
/// `dens.rs` put back and everything else of this change kept, the hash is still
/// 0x4233_f993_4f4f_c617 (checked), so nothing else moved. Re-pinned for protocol 138
/// (2026-12-18, Austin's playtest list): kills drop no ore (GATH-010) and the Mage builds and
/// detonates Hex (CLASS-008), which changes what residents find and how Mage residents fight on
/// purpose. With the old ore column and the old Mage orb put back (and Hex building off), the
/// hash is 0xb082_eb1f_1aae_1481 again (checked), so nothing else moved. Re-pinned for protocol
/// 140 (DUNG-015, 2026-12-18): every dungeon map is bigger, its hall gated until its objectives
/// are done and objectives kept out of the hall, which changes where and when residents fight
/// on purpose (realm and Pocket Dim ground print the same before and after; on its own over
/// 0xb082_eb1f_1aae_1481 this change hashed 0xbddf_fb25_92b9_ac34; merged with the Hex and ore
/// change it hashes 0x2663_6350_c7e6_b81e). Before: 0x01b6_db46_529d_2b21. Re-pinned for the
/// readiness audit's GPL-08 (2026-12-19, content only): region, lair, event and season bosses
/// and the Abyss elites show marks before their heavy attacks, and a marked attack keeps its
/// aim and its boss stands still while winding up (protocol 73 rule), which changes how
/// residents' lair fights go on purpose. The GPL-02/03/04 content of the same day alone (with
/// the new `scorch-mark` row) still hashes 0x2663_6350_c7e6_b81e (checked), so nothing else moved.
const LIVE_HASH: u64 = 0xf901_b1a4_1162_ecfa;

#[test]
fn switches_off_are_the_live_game() {
    let got = world_hash();
    println!("world hash {got:#x}");
    assert_eq!(got, LIVE_HASH, "with every S59 switch off the world must be today's");
}

/// Every live roll S59 sits beside, folded: ordinary and boss gear at every danger, ore and
/// fish workings, forging and its ore. Pinned before S59 changed a line.
fn rolls_hash() -> u64 {
    use lw_kernel::loot::{Enchants, GearFinish, Q_BOSS, Q_ORDINARY};
    use lw_kernel::rng::mix;
    use lw_kernel::{gather as ga, item, workshop as ws};
    let mut h = 0u64;
    let mut put = |x: u64| h = mix(h ^ x);
    for i in 0..60_000u64 {
        let r = mix(i ^ 0x5959);
        let danger = (i % 20) as u8 + 1;
        for (boss, q) in [(false, Q_ORDINARY), (true, Q_BOSS)] {
            let g = item::drop_for_q(danger, boss, Some((i % 8) as u8), (i % 7) as u8, GearFinish { q, e: Enchants::Full }, r);
            put(g as u64);
            put(item::forge_rarity(g, mix(r ^ 1)) as u64);
        }
        let (thing, n) = ga::roll((i % ga::KINDS as u64) as u8, (i % 7) as u8, r);
        put(thing as u64 ^ (n as u64) << 48);
    }
    for t in 0..=11u8 {
        for to in 1..=4u8 {
            put(ws::forge_ore(t, to) as u64);
        }
    }
    h
}

const LIVE_ROLLS: u64 = 0x026a_6b7c_df89_2ded;

#[test]
fn live_rolls_are_unchanged() {
    let got = rolls_hash();
    println!("rolls hash {got:#x}");
    assert_eq!(got, LIVE_ROLLS);
}

// ---- Switches on: each does what it says ------------------------------------------------------

/// With the rarity candidate, ordinary pieces come out in the table's shares at each danger,
/// and everything but the rarity (tier, slot, design) is drawn as live from the same roll.
#[test]
fn rarity_candidate_follows_its_table() {
    use lw_kernel::progression::{RARITY_P121A, chain_ppm};
    use lw_kernel::loot::{Enchants, GearFinish, Q_ORDINARY};
    use lw_kernel::{item, rng::mix};
    let n = 200_000u64;
    for d in [1u8, 10, 20] {
        let mut got = [0u64; 5];
        for i in 0..n {
            let r = mix(i ^ 0xC0FE ^ (d as u64) << 40);
            let live = item::drop_for_q(d, false, Some((i % 8) as u8), (i % 7) as u8, GearFinish { q: Q_ORDINARY, e: Enchants::Full }, r);
            let cand = item::drop_for_ppm(d, false, Some((i % 8) as u8), (i % 7) as u8, RARITY_P121A.row(d), Enchants::Full, r);
            let (a, b) = (item::item(live).unwrap(), item::item(cand).unwrap());
            assert_eq!((a.id, a.tier, a.slot), (b.id, b.tier, b.slot), "same piece, danger {d}");
            got[b.mods.rarity as usize] += 1;
        }
        let row = RARITY_P121A.row(d);
        for k in 0..5 {
            let want = row[k] as f64 / 1e6 * n as f64;
            let sd = (want.max(1.0)).sqrt();
            assert!((got[k] as f64 - want).abs() < 5.0 * sd + 3.0, "danger {d} rarity {k}: {} vs {want:.1}", got[k]);
        }
        let _ = chain_ppm(Q_ORDINARY);
    }
}

/// With the upgrade candidate, the forge takes bars of the tier's metal and essence and no
/// iron ore; without the bars it does nothing.
#[test]
fn upgrade_candidate_takes_bars() {
    use lw_kernel::progression::{upgrade_bars, upgrade_essence, upgrade_metal};
    for t in 0..=11u8 {
        let total: u32 = (1..=4).map(|to| upgrade_bars(t, to)).sum();
        assert!(total > 0 && upgrade_metal(t) < lw_kernel::item::METALS as u8);
        assert!((1..=4).all(|to| upgrade_essence(t, to) >= 1));
        // Strictly more each step: Divine costs the most.
        assert!((2..=4).all(|to| upgrade_bars(t, to) > upgrade_bars(t, to - 1)), "tier {t}");
    }
}

// ---- Measurements (#[ignore]) -------------------------------------------------------------------

fn pct_of(n: u64, of: u64) -> f64 {
    n as f64 * 100.0 / of.max(1) as f64
}

/// Hours to the first one at `per_h` an hour (Poisson): mean, median, 90th and 99th percentile.
fn waits(per_h: f64) -> String {
    if per_h <= 0.0 {
        return "never | never | never".to_string();
    }
    let f = |h: f64| if h < 1.0 { format!("{:.0} min", h * 60.0) } else { format!("{h:.1} h") };
    format!("{} | {} | {} / {}", f(1.0 / per_h), f(std::f64::consts::LN_2 / per_h), f(10f64.ln() / per_h), f(100f64.ln() / per_h))
}

/// Part 1-2: ordinary equipment by danger, live and with the rarity candidate: the rarity
/// shares as the code rolls them, guide value (`pricing::initial_guide`) per piece, and per
/// active hour at two kill rates.
#[test]
#[ignore]
fn measure_loot_by_danger() {
    use lw_kernel::loot::{self, Enchants, GearFinish, Q_BOSS, Q_ORDINARY};
    use lw_kernel::progression::{RARITY_P121A, chain_ppm};
    use lw_kernel::{item, pricing, rng::mix};
    let content = pack();
    let dun = &content.dungeons;
    let n: u64 = std::env::var("LOTL_ECON_N").ok().and_then(|s| s.parse().ok()).unwrap_or(200_000);
    // Kill rates: 700 an hour (residents' measured 611-814 at rings 1-11, gold-generation-model.md)
    // for a fresh character; 2,600 for an endgame character at low danger (S42 back-to-back
    // Archer at danger 10; 13,500 at danger 1 is the upper bound).
    let rates = [("fresh 700 kills/h", 700.0), ("endgame 2,600 kills/h", 2600.0)];
    println!("live ordinary chain ppm {:?}, boss {:?}", chain_ppm(Q_ORDINARY), chain_ppm(Q_BOSS));
    println!("\n| Danger | Gear/kill | Tier range | Live C/U/R/L/D % | Cand C/U/R/L/D % | Guide/piece live (mean / median) | Guide/piece cand (mean) | Legendary guide (mean) | Divine guide (mean) |");
    println!("|---:|---:|---|---|---|---|---|---:|---:|");
    let mut rows = Vec::new();
    for d in 1..=20u8 {
        let (gear_bp, _) = loot::LIVE.ring_bp(d);
        let mut cnt = [[0u64; 5]; 3];
        let mut val = [0f64; 3];
        let mut vals_live = Vec::with_capacity(n as usize);
        let mut by_r = [[0f64; 5]; 1];
        let (mut tlo, mut thi) = (99u8, 0u8);
        for i in 0..n {
            let r = mix(i ^ 0xD4A6 ^ (d as u64) << 44);
            let class = Some((i % 8) as u8);
            let theme = (i % 7) as u8;
            let live = item::drop_for_q(d, false, class, theme, GearFinish { q: Q_ORDINARY, e: Enchants::Full }, r);
            let cand = item::drop_for_ppm(d, false, class, theme, RARITY_P121A.row(d), Enchants::Full, r);
            let boss = item::drop_for_q(d, true, class, theme, GearFinish { q: Q_BOSS, e: Enchants::Full }, r);
            for (k, g) in [live, cand, boss].into_iter().enumerate() {
                let it = item::item(g).unwrap();
                cnt[k][it.mods.rarity as usize] += 1;
                let v = pricing::initial_guide(g, dun) as f64;
                val[k] += v;
                if k == 0 {
                    vals_live.push(v);
                    by_r[0][it.mods.rarity as usize] += v;
                    tlo = tlo.min(it.tier);
                    thi = thi.max(it.tier);
                }
            }
        }
        vals_live.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let sh = |c: &[u64; 5]| c.iter().map(|&x| format!("{:.3}", pct_of(x, n))).collect::<Vec<_>>().join(" / ");
        let mean = |k: usize| val[k] / n as f64;
        println!(
            "| {d} | {:.1}% | T{tlo}-T{thi} | {} | {} | {:.0} / {:.0} | {:.0} | {:.0} | {:.0} |",
            gear_bp as f64 / 100.0,
            sh(&cnt[0]),
            sh(&cnt[1]),
            mean(0),
            vals_live[vals_live.len() / 2],
            mean(1),
            by_r[0][3] / cnt[0][3].max(1) as f64,
            by_r[0][4] / cnt[0][4].max(1) as f64
        );
        rows.push((d, gear_bp as f64 / 10_000.0, cnt, [mean(0), mean(1), mean(2)]));
    }
    for (name, kph) in rates {
        println!("\n### Per active hour, {name}, plain build, permadeath (live / candidate)\n");
        println!("| Danger | Pieces/h | Legendary/h | Divine/h | Guide value/h | Legendary wait, live: mean | median | p90 / p99 | Divine wait, live: mean | median | p90 / p99 | Divine wait, cand: mean | median | p90 / p99 |");
        println!("|---:|---:|---|---|---|---|---|---|---|---|---|---|---|---|");
        for (d, p, cnt, m) in &rows {
            let pieces = kph * p;
            let rate = |k: usize, r: usize| pieces * cnt[k][r] as f64 / n as f64;
            println!(
                "| {d} | {:.0} | {:.1} / {:.2} | {:.2} / {:.4} | {:.1}M / {:.1}M | {} | {} | {} |",
                pieces,
                rate(0, 3),
                rate(1, 3),
                rate(0, 4),
                rate(1, 4),
                pieces * m[0] / 1e6,
                pieces * m[1] / 1e6,
                waits(rate(0, 3)),
                waits(rate(0, 4)),
                waits(rate(1, 4))
            );
        }
    }
    println!("\n### Bosses (one piece a kill, a second half the time with luck; live Q_BOSS, report only)\n");
    println!("| Danger | Boss C/U/R/L/D % | Guide/piece | Ordinary candidate L+D % at this danger |");
    println!("|---:|---|---:|---:|");
    for (d, _, cnt, m) in &rows {
        let sh = cnt[2].iter().map(|&x| format!("{:.2}", pct_of(x, n))).collect::<Vec<_>>().join(" / ");
        println!("| {d} | {sh} | {:.0} | {:.3} |", m[2], pct_of(cnt[1][3] + cnt[1][4], n));
    }
}

// ---- Part 3: gathering ---------------------------------------------------------------------------

/// One miner's hour on the veins of one kind in one realm, greedy: always the next vein it
/// can finish soonest (walk at `tps` tiles a second along a straight line times `detour`, work
/// `work_s`, the time the whole vein takes on average). Veins are finite (GATH-011): one worked
/// empty is gone for the realm's life, and nobody else mines here. Ore per working is the game's own roll
/// (`gather::roll`, 5-25) times `mult` percent and, with `cand`, the candidate percent, each
/// with its fraction rolled for. Returns (ore, workings).
fn route(nodes: &[(f64, f64)], kind: u8, tps: f64, detour: f64, work_s: f64, mult: u32, cand: Option<u32>, seed: u64) -> (u64, u32) {
    use lw_kernel::{gather as ga, rng::{below, mix}};
    if nodes.is_empty() {
        return (0, 0);
    }
    let mut ready = vec![0f64; nodes.len()];
    let (mut t, mut at, mut ore, mut n) = (0f64, nodes[0], 0u64, 0u32);
    let mut r = mix(seed);
    while t < 3600.0 {
        let (best, done) = (0..nodes.len())
            .map(|i| {
                let d = ((nodes[i].0 - at.0).powi(2) + (nodes[i].1 - at.1).powi(2)).sqrt() * detour / tps;
                (i, (t + d).max(ready[i]) + work_s)
            })
            .min_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .unwrap();
        if done > 3600.0 || !done.is_finite() {
            break;
        }
        t = done;
        at = nodes[best];
        ready[best] = f64::INFINITY;
        r = mix(r ^ n as u64);
        let (_, mut k) = ga::roll(kind, 6, r);
        if let Some(p) = cand {
            let s = k * p;
            k = (s / 100 + (below(mix(r ^ 0x5959_6A7E), 100) < s % 100) as u32).max(1);
        }
        let s = k * mult;
        ore += (s / 100 + (below(mix(r ^ 0x6A7E), 100) < s % 100) as u32).max(1) as u64;
        n += 1;
    }
    (ore, n)
}

/// The three miners of `measure_gathering`: (name, tiles a second, detour, yield percent,
/// speed percent). Ordinary: SPD 25, no Prospector, a winding path. Advanced: SPD 50,
/// Prospector 2 pieces (+15% yield, measured S36). Optimized: SPD 75, a tight route, and the
/// most gathering gear can give: Prospector 2 pieces, +15% (GATH-004: the set's pieces are three
/// armours and a ring, so two is all anyone can wear, and no other row gives gathering; the
/// S36 projection of a 4-piece +41.5% yield / +15% speed can never be worn).
pub const MINERS: [(&str, f64, f64, u32, u32); 3] = [("ordinary", 5.87, 1.6, 100, 0), ("advanced", 7.73, 1.4, 115, 0), ("optimized", 9.6, 1.25, 115, 0)];

fn vein_coords(w: &lw_kernel::world::World, realm: usize, kind: u8) -> Vec<(f64, f64)> {
    let (ox, oy) = lw_kernel::terrain::realm_origin(w.terrain.island, realm);
    let n = w.terrain.island;
    (oy..oy + n)
        .flat_map(|y| (ox..ox + n).map(move |x| (x, y)))
        .filter_map(|(x, y)| lw_kernel::gather::node_at(&w.terrain, x, y))
        .filter(|nd| nd.kind == kind)
        .map(|nd| (nd.x as f64, nd.y as f64))
        .collect()
}

/// Part 3: veins of every kind, live and with the gathering candidate, per active hour by the
/// three miners, averaged over the five realms of a 210-seat world (the live default).
#[test]
#[ignore]
fn measure_gathering() {
    use lw_kernel::progression::{GATHER_P121A, GATHER_SECS_P121A, ORE_TARGETS};
    use lw_kernel::{gather as ga, item, world::World};
    let w = World::new(WorldConfig::for_seats(48, 210), pack());
    println!("island {} tiles; vein 1 open tile in {}, fishing 1 shore tile in {}; work {} s a whole vein; finite veins, never back; ore {:?} a vein, fish {:?} a spot", w.terrain.island, ga::VEIN_EVERY, ga::FISH_EVERY, ga::GATHER_SECS, ga::ORE_YIELD, ga::FISH_YIELD);
    println!("mode gathering percent: permadeath {}, softcore {}", w.tune.mode_pct(false, lw_kernel::tune::M_GATHER), w.tune.mode_pct(true, lw_kernel::tune::M_GATHER));
    let names: Vec<String> = (0..ga::KINDS as u8).map(|k| ga::Node { kind: k, x: 0, y: 0 }.name()).collect();
    println!("\n| Node | Per realm (mean of 5) | Pickaxe/rod tier | Rings | Live ore/h ordinary / advanced / optimized | Hours to 999, advanced | Candidate s / % | Candidate ore/h ordinary / advanced / optimized | Hours to 999, advanced | Target (advanced) |");
    println!("|---|---:|---|---|---|---:|---:|---|---:|---|");
    for kind in 0..ga::KINDS as u8 {
        let mut count = 0usize;
        let mut live = [0f64; 3];
        let mut cand = [0f64; 3];
        for realm in 0..lw_kernel::terrain::REALMS {
            let v = vein_coords(&w, realm, kind);
            count += v.len();
            for (m, &(_, tps, detour, y, sp)) in MINERS.iter().enumerate() {
                let work = ga::GATHER_SECS as f64 * 100.0 / (100.0 + sp as f64);
                live[m] += route(&v, kind, tps, detour, work, y, None, realm as u64).0 as f64 / 5.0;
                let cwork = GATHER_SECS_P121A[kind as usize] as f64 * 100.0 / (100.0 + sp as f64);
                let (o, n) = route(&v, kind, tps, detour, cwork, y, Some(GATHER_P121A[kind as usize]), realm as u64);
                cand[m] += o as f64 / 5.0;
                if m == 1 && realm == 0 {
                    print!("[{} cand workings/h {n}] ", names[kind as usize]);
                }
            }
        }
        let node = ga::Node { kind, x: 0, y: 0 };
        let (tool, tier) = node.tool();
        let rings = if kind < ga::COAL_SEAM { format!("{}-{}", 3 * kind as u32 + 1, (3 * kind as u32 + 9).min(20)) } else if kind == ga::COAL_SEAM { "9-20".into() } else { "shore".into() };
        let target = if (kind as usize) < item::METALS { format!("{}-{}", ORE_TARGETS[kind as usize].0, ORE_TARGETS[kind as usize].1) } else { "-".into() };
        let f = |a: [f64; 3]| format!("{:.0} / {:.0} / {:.0}", a[0], a[1], a[2]);
        println!(
            "| {} | {:.0} | {} T{} | {} | {} | {:.1} | {} | {} | {:.1} | {} |",
            names[kind as usize],
            count as f64 / 5.0,
            if tool == item::ROD { "rod" } else { "pickaxe" },
            tier,
            rings,
            f(live),
            999.0 / live[1].max(1.0),
            format!("{} s / {}%", GATHER_SECS_P121A[kind as usize], GATHER_P121A[kind as usize]),
            f(cand),
            999.0 / cand[1].max(1.0),
            target
        );
    }
}

/// With the gathering candidate on, a real vein through the world holds the candidate's share
/// (several copper veins, every count within 1 to ceil(25 x 19%) and the mean near 15 x 19%)
/// and each piece takes the candidate's working time over that average; off, 5-25 at the
/// shortest piece (GATH-011).
#[test]
fn gather_candidate_through_the_world() {
    use lw_kernel::fx::*;
    use lw_kernel::gather::{self as ga, Node};
    use lw_kernel::item;
    use lw_kernel::progression::{EconConfig, GATHER_P121A, GATHER_SECS_P121A};
    use lw_kernel::world::{Command, Kind, World};
    for on in [false, true] {
        let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
        if on {
            w.econ_cfg = EconConfig { gather_pct: Some(GATHER_P121A), ..EconConfig::LIVE };
        }
        let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::KNIGHT);
        w.set_online(id, true);
        let i = id as usize;
        w.monsters.iter_mut().for_each(|m| m.stun_until = u32::MAX);
        w.chars[i].pack = [0; item::PACK_SLOTS];
        w.chars[i].pack[0] = item::tool(item::PICKAXE, item::METALS as u8 - 1);
        let veins: Vec<Node> = vein_coords(&w, 0, 0).into_iter().take(12).map(|(x, y)| Node { kind: 0, x: x as i32, y: y as i32 }).collect();
        let pct = if on { Some(GATHER_P121A) } else { None };
        let want = ga::piece_ticks(0, if on { GATHER_SECS_P121A[0] } else { ga::GATHER_SECS }, pct.as_ref(), TICK_HZ).div_ceil(TICK_HZ);
        let (mut sum, mut n) = (0u32, 0u32);
        for v in veins {
            let p = v.pos();
            let Some(at) = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().map(|&(dx, dy)| V2::new(p.x + dx * ONE, p.y + dy * ONE)).find(|&q| !lw_kernel::terrain::blocked(w.terrain.at(q)) && ga::node_at(&w.terrain, q.x.div_euclid(ONE), q.y.div_euclid(ONE)).is_none()) else { continue };
            w.chars[i].pos = at;
            w.command(id, Command::Gather);
            w.chars[i].pos = at;
            w.step();
            let started = w.gather_view(id).1;
            if started.state != ga::WORKING || started.kind != 0 {
                continue;
            }
            assert_eq!(started.secs as u32, want, "working time, candidate {on}");
            for _ in 0..secs(want) * 30 {
                w.chars[i].pos = at;
                w.chars[i].hp = w.chars[i].stats[0] as i32;
                w.step();
                if w.gather_view(id).1.state != ga::WORKING {
                    break;
                }
            }
            let v = w.gather_view(id).1;
            assert_eq!(v.state, ga::DONE);
            let hi = if on { (25 * GATHER_P121A[0]).div_ceil(100) } else { 25 };
            assert!((1..=hi as u16).contains(&v.count), "count {} candidate {on}", v.count);
            sum += v.count as u32;
            n += 1;
        }
        assert!(n >= 6, "worked {n} veins");
        let mean = sum as f64 / n as f64;
        println!("candidate {on}: {n} workings, mean {mean:.2}");
        if on {
            assert!(mean < 5.0, "mean {mean}");
        } else {
            assert!(mean >= 5.0);
        }
    }
}

/// With the upgrade candidate on, the forge takes the tier's bars and essence and no iron ore;
/// short of bars it does nothing; the ledger audit still balances.
#[test]
fn forge_candidate_through_the_world() {
    use lw_kernel::item::{self, Ench, Mods};
    use lw_kernel::progression::{upgrade_bars, upgrade_essence, upgrade_metal, EconConfig};
    use lw_kernel::workshop::{self as ws, FORGE};
    use lw_kernel::world::{Command, Kind, World};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    w.econ_cfg = EconConfig { upgrade_bars: true, ..EconConfig::LIVE };
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let i = id as usize;
    let m = Mods { variant: 0, rarity: 1, ench: [Ench { kind: 1, grade: 1 }, Ench::default(), Ench::default(), Ench::default()], ext: 0 };
    let start = item::weapon(lw_kernel::class::KNIGHT, 3) | m.pack();
    w.chars[i].equip[0] = start;
    w.chars[i].pos = ws::spot(&w.terrain, FORGE);
    let give = |w: &mut World, k: usize, n: u32| {
        let g = w.chars[i].give_stock(k, n);
        w.ledger.minted[k] += g as u64;
    };
    give(&mut w, ORE, 5_000);
    give(&mut w, ESSENCE, 500);
    let job = |w: &mut World| {
        w.command(id, Command::Workshop { op: ws::OP_FORGE, a: 0, b: 0 });
        w.step();
    };
    let (metal, bars, ess) = (upgrade_metal(3), upgrade_bars(3, 2), upgrade_essence(3, 2));
    // Iron ore alone no longer forges.
    job(&mut w);
    assert_eq!(w.chars[i].equip[0], start, "no bars, no upgrade");
    let ingot = item::base(item::ingot(metal, 1));
    let free = w.chars[i].pack.iter().position(|&g| g == 0).expect("a free slot");
    w.chars[i].pack[free] = item::ingot(metal, bars + 3);
    job(&mut w);
    let it = item::item(w.chars[i].equip[0]).unwrap();
    assert_eq!((it.tier, it.mods.rarity), (3, 2));
    assert_eq!(item::id_total(&w.chars[i].pack, ingot), 3, "{bars} bars burned");
    assert_eq!(w.chars[i].inv[ESSENCE], 500 - ess);
    assert_eq!(w.chars[i].inv[ORE], 5_000, "no iron ore burned");
    w.audit().expect("essence burned through the ledger");
}

/// Part 4: every forge path, Common to Divine, live and candidate, with self-farmed hours and
/// what the guide price gains.
#[test]
#[ignore]
fn measure_upgrades() {
    use lw_kernel::progression::{live_upgrade_hours, upgrade_bars, upgrade_essence, upgrade_hours, upgrade_metal, CANDIDATE_ORE_H};
    use lw_kernel::{item, town, workshop as ws};
    println!("| Item tier | Live iron ore C>U / U>R / R>L / L>D (total) | Live hours (advanced miner) | Guide of a weapon, Common > Divine | Candidate metal | Candidate bars C>U / U>R / R>L / L>D (total) | Essence (total) | Candidate hours | Ore for it |");
    println!("|---|---|---:|---|---|---|---:|---:|---:|");
    for t in 0..=10u8 {
        let live: Vec<u32> = (1..=4).map(|to| ws::forge_ore(t, to)).collect();
        let bars: Vec<u32> = (1..=4).map(|to| upgrade_bars(t, to)).collect();
        let ess: u32 = (1..=4).map(|to| upgrade_essence(t, to)).sum();
        let m = upgrade_metal(t) as usize;
        let price = town::WEAPON_PRICES[t as usize];
        let _ = CANDIDATE_ORE_H;
        println!(
            "| T{t} | {} ({}) | {:.2} | {}M > {}M | {} | {} ({}) | {ess} | {:.1} | {} |",
            live.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" / "),
            live.iter().sum::<u32>(),
            live_upgrade_hours(t),
            price as f64 / 1e6,
            price as f64 * 100.0 / 1e6,
            item::METAL_NAMES[m],
            bars.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(" / "),
            bars.iter().sum::<u32>(),
            upgrade_hours(t),
            bars.iter().sum::<u32>() * ws::SMELT_ORE
        );
    }
}

/// §6: no upgrade loop. For every tier and rarity, scrapping gives back less of every input
/// than making and forging the piece took, live (iron ore) and under the candidate (bars);
/// and each forge step costs more than the one before.
#[test]
fn no_profitable_forge_and_scrap_loop() {
    use lw_kernel::progression::upgrade_bars;
    use lw_kernel::workshop as ws;
    for t in 0..=11u8 {
        for r in 1..=4u8 {
            let made = ws::bench_cost(t);
            let forged: u32 = (1..=r).map(|to| ws::forge_ore(t, to)).sum();
            let back = ws::scrap_yield(lw_kernel::item::weapon(0, t.min(10)) | lw_kernel::item::Mods { rarity: r, ..Default::default() }.pack()).unwrap();
            assert!(back[1] < made[1] + forged, "live T{t} r{r}");
            let bars: u32 = (1..=r).map(|to| upgrade_bars(t, to)).sum();
            assert!((bars * ws::SCRAP_PCT + 50) / 100 < bars, "candidate T{t} r{r}");
            if r > 1 {
                assert!(ws::forge_ore(t, r) > ws::forge_ore(t, r - 1) && upgrade_bars(t, r) > upgrade_bars(t, r - 1));
            }
        }
    }
}

// ---- S61: Austin's 2026-12-16 answer (rarity B, egg Formula D, recipes, scrap; all off) ---------

/// Every S61 switch on changes the world (and the ledger still balances); off is pinned above.
#[test]
fn s61_switches_on_change_the_world() {
    use lw_kernel::progression::EconConfig;
    let mut h = Harness::new(WorldConfig::for_seats(48, 60), pack(), 0);
    h.world.econ_cfg = EconConfig::B_ALL;
    h.world.egg_cfg.formula = lw_kernel::pet::EggFormula::D;
    h.mature();
    for _ in 0..secs(120) {
        h.step();
    }
    assert_ne!(h.state_hash(), LIVE_HASH, "the candidates do something");
    h.world.audit().expect("the ledger balances with every S61 candidate on");
}

fn bench_world(cfg: lw_kernel::progression::EconConfig, station: u8) -> (lw_kernel::world::World, u32) {
    use lw_kernel::workshop as ws;
    use lw_kernel::world::{Kind, World};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    w.econ_cfg = cfg;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = ws::spot(&w.terrain, station);
    for (k, n) in [(HERB, 900), (ORE, 900), (ESSENCE, 3_500)] {
        let g = w.chars[id as usize].give_stock(k, n);
        w.ledger.minted[k] += g as u64;
    }
    (w, id)
}

/// `--recipe-candidate`: the workbench wants bars of the tier's metal and twice the materials.
#[test]
fn recipe_candidate_bench_takes_bars() {
    use lw_kernel::progression::{bench_cost, EconConfig};
    use lw_kernel::world::Command;
    use lw_kernel::{item, workshop as ws};
    let (mut w, id) = bench_world(EconConfig { recipes: true, ..EconConfig::LIVE }, ws::BENCH);
    let i = id as usize;
    let made = |w: &lw_kernel::world::World| w.chars[i].pack.iter().filter(|&&g| item::item(g).is_some_and(|it| it.slot == item::WEAPON)).count();
    let before = made(&w);
    w.command(id, Command::Workshop { op: ws::OP_CRAFT, a: item::WEAPON, b: 1 });
    w.step();
    assert_eq!(made(&w), before, "no bars, nothing made");
    let (m, (metal, bars)) = bench_cost(1);
    let free = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[i].pack[free] = item::ingot(metal, bars);
    w.command(id, Command::Workshop { op: ws::OP_CRAFT, a: item::WEAPON, b: 1 });
    w.step();
    assert_eq!(made(&w), before + 1);
    assert_eq!(item::id_total(&w.chars[i].pack, item::base(item::ingot(metal, 1))), 0);
    assert_eq!(w.chars[i].inv[ORE], 900, "no Iron Ore in the candidate bench");
    assert_eq!((m[0], m[1]), (0, 0), "bars and essence only");
    assert_eq!(w.chars[i].inv[ESSENCE], 3_500 - m[2]);
    w.audit().expect("ledger");
}

/// `--recipe-candidate`: a station upgrade takes bars too.
#[test]
fn recipe_candidate_station_upgrade_takes_bars() {
    use lw_kernel::progression::{station_upgrade_cost, EconConfig};
    use lw_kernel::world::Command;
    use lw_kernel::{item, workshop as ws};
    let (mut w, id) = bench_world(EconConfig { recipes: true, ..EconConfig::LIVE }, ws::FORGE);
    let i = id as usize;
    w.command(id, Command::Workshop { op: ws::OP_UPGRADE, a: ws::FORGE, b: 0 });
    w.step();
    assert!(w.workshop(id).upgrading.is_none(), "no bars, no upgrade");
    let (m, (metal, bars)) = station_upgrade_cost(ws::FORGE, 2);
    let free = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[i].pack[free] = item::ingot(metal, bars);
    w.command(id, Command::Workshop { op: ws::OP_UPGRADE, a: ws::FORGE, b: 0 });
    w.step();
    assert_eq!(w.workshop(id).upgrading, Some(ws::FORGE));
    assert_eq!(w.chars[i].inv[ORE], 900, "no Iron Ore");
    assert_eq!(w.chars[i].inv[ESSENCE], 3_500 - m[2]);
    assert!(m[2] >= 1_000, "a large amount of essence");
    w.audit().expect("ledger");
}

/// `--scrap-candidate`: scrapping gives back 5% of the item's own recipe, far less than live.
#[test]
fn scrap_candidate_gives_far_less() {
    use lw_kernel::item::{self, Mods};
    use lw_kernel::progression::EconConfig;
    use lw_kernel::world::Command;
    use lw_kernel::workshop as ws;
    for cfg in [EconConfig { scrap: true, ..EconConfig::LIVE }, EconConfig { scrap: true, recipes: true, upgrade_bars: true, ..EconConfig::LIVE }] {
        let (mut w, id) = bench_world(cfg, ws::FORGE);
        let i = id as usize;
        let m = Mods { rarity: 2, ..Mods::default() };
        let g = item::weapon(lw_kernel::class::KNIGHT, 6) | m.pack();
        let slot = w.chars[i].pack.iter().position(|&x| x == 0).unwrap();
        w.chars[i].pack[slot] = g;
        let (recipe, b1, b2) = w.scrap_recipe(g).unwrap();
        let live = ws::scrap_yield(g).unwrap();
        let before = w.chars[i].inv;
        w.command(id, Command::Workshop { op: ws::OP_SCRAP, a: slot as u8, b: 0 });
        w.step();
        assert!(!w.chars[i].pack.contains(&g), "scrapped: {:?} had {g}", w.chars[i].pack);
        for k in 0..3 {
            let got = w.chars[i].inv[k] - before[k];
            assert_eq!(got, recipe[k] * 5 / 100, "material {k}");
            if !cfg.recipes {
                // Same recipe as live: a third of live's 15% at most.
                assert!(got * 3 <= live[k].max(1), "material {k}: {got} vs live {}", live[k]);
            }
        }
        let content = pack();
        let (_, back_bars) = cfg.scrap_back(g, &content.blueprints).unwrap();
        for (metal, n) in back_bars.into_iter().flatten() {
            let made: u32 = [b1, b2].into_iter().flatten().filter(|b| b.0 == metal).map(|b| b.1).sum();
            assert_eq!(item::id_total(&w.chars[i].pack, item::base(item::ingot(metal, 1))), n);
            assert!(n * 100 <= made * 10, "at most ~10% of the recipe's bars");
        }
        w.audit().expect("ledger");
    }
}

/// S61 measurement: rarity B by danger, per piece and per active hour (ordinary and boss),
/// against live and the §3 table; Formula D eggs against live and Formula C.
#[test]
#[ignore]
fn measure_rarity_b() {
    use lw_kernel::loot::{self, Q_BOSS, Q_ORDINARY};
    use lw_kernel::pet;
    use lw_kernel::progression::{chain_ppm, RARITY_B, RARITY_B_BOSS, RARITY_P121A};
    let lo = chain_ppm(Q_ORDINARY);
    let lb = chain_ppm(Q_BOSS);
    let h = |per_h: f64| if per_h <= 0.0 { "never".to_string() } else if 1.0 / per_h < 1.0 { format!("{:.0} min", 60.0 / per_h) } else { format!("{:.0} h", 1.0 / per_h) };
    println!("### Ordinary equipment: Legendary / Divine per piece (ppm) and mean wait, fresh 700 and endgame 2,600 kills/h\n");
    println!("| Danger | Gear/kill | Live L / D ppm | §3 L / D ppm | B L / D ppm | Live L wait fresh / endgame | B L wait fresh / endgame | Live D wait fresh / endgame | B D wait fresh / endgame | B D p90, endgame |");
    println!("|---:|---:|---|---|---|---|---|---|---|---:|");
    for d in 1..=20u8 {
        let gear = loot::LIVE.ring_bp(d).0 as f64 / 10_000.0;
        let (s3, b) = (RARITY_P121A.row(d), RARITY_B.row(d));
        let per = |ppm: u32, kph: f64| kph * gear * ppm as f64 / 1e6;
        println!(
            "| {d} | {:.1}% | {} / {} | {} / {} | {} / {} | {} / {} | {} / {} | {} / {} | {} / {} | {:.0} h |",
            gear * 100.0, lo[3], lo[4], s3[3], s3[4], b[3], b[4],
            h(per(lo[3], 700.0)), h(per(lo[3], 2600.0)), h(per(b[3], 700.0)), h(per(b[3], 2600.0)),
            h(per(lo[4], 700.0)), h(per(lo[4], 2600.0)), h(per(b[4], 700.0)), h(per(b[4], 2600.0)),
            10f64.ln() / per(b[4], 2600.0)
        );
    }
    println!("\n### Bosses: Legendary / Divine per boss kill (1.5 pieces), and boss kills per one\n");
    println!("| Danger | Live L / D per kill | B L / D per kill | Live kills per Legendary / Divine | B kills per Legendary / Divine | B at 200 boss kills/h: L / D wait |");
    println!("|---:|---|---|---|---|---|");
    for d in [1u8, 2, 3, 5, 8, 10, 12, 15, 17, 20] {
        let b = RARITY_B_BOSS.row(d);
        let k = |ppm: u32| 1.5 * ppm as f64 / 1e6;
        println!(
            "| {d} | {:.4} / {:.5} | {:.5} / {:.6} | {:.0} / {:.0} | {:.0} / {:.0} | {} / {} |",
            k(lb[3]), k(lb[4]), k(b[3]), k(b[4]), 1.0 / k(lb[3]), 1.0 / k(lb[4]), 1.0 / k(b[3]), 1.0 / k(b[4]),
            h(200.0 * k(b[3])), h(200.0 * k(b[4]))
        );
    }
    println!("\n### Eggs: Legendary / Divine share of eggs and mean wait at 700 kills/h (ordinary) and 200 boss kills/h\n");
    println!("| Danger | Eggs/h at 700 kills | Live L / D % | Formula C L / D % | Formula D L / D % | Live L / D wait | C L / D wait | D L / D wait | D boss eggs: L / D wait at 200 boss kills/h |");
    println!("|---:|---:|---|---|---|---|---|---|---|");
    for d in [1u8, 2, 5, 8, 10, 12, 15, 18, 20] {
        // Live by tier = danger up to 10 (monster tiers stop at 10).
        let t = d.min(10);
        let mut live = [0u32; 5];
        for u in 0..1000u64 {
            live[pet::found_rarity(t, false, lw_kernel::rng::mix(u ^ 0xE66)) as usize] += 1;
        }
        let live_ppm = live.map(|x| x * 1000);
        let eggs_live = 700.0 * pet::egg_chance(t, false) as f64 / 10_000.0;
        let eggs_c = 700.0 * pet::c_egg_chance(d, false) as f64 / 10_000.0;
        let c = pet::c_quality(d, false).map(|x| x * 100);
        let dq = pet::d_quality(d, false);
        let db = pet::d_quality(d, true);
        let boss_eggs = 200.0 * pet::c_egg_chance(d, true) as f64 / 10_000.0;
        let pc = |p: u32| format!("{:.4}", p as f64 / 10_000.0);
        let w = |eggs: f64, p: u32| h(eggs * p as f64 / 1e6);
        println!(
            "| {d} | {eggs_c:.1} | {} / {} | {} / {} | {} / {} | {} / {} | {} / {} | {} / {} | {} / {} |",
            pc(live_ppm[3]), pc(live_ppm[4]), pc(c[3]), pc(c[4]), pc(dq[3]), pc(dq[4]),
            w(eggs_live, live_ppm[3]), w(eggs_live, live_ppm[4]), w(eggs_c, c[3]), w(eggs_c, c[4]), w(eggs_c, dq[3]), w(eggs_c, dq[4]),
            w(boss_eggs, db[3]), w(boss_eggs, db[4])
        );
    }
}

/// S62 measurement (REV-004): every candidate cost line in hours of income of each input for
/// the player who pays it (fresh 700 kills/h at the payer's ring; endgame 2,600 at the same
/// ring), bars at the candidate's advanced gathering rate; and kill-dropped Iron Ore against
/// the iron mining band.
#[test]
#[ignore]
fn measure_recipes_and_scrap() {
    use lw_kernel::progression::*;
    use lw_kernel::{item, loot, workshop as ws};
    let content = pack();
    let metal = |m: u8| item::METAL_NAMES[m as usize];
    let line = |what: String, m: ws::Cost, bars: Option<(u8, u32)>, ring: u8| {
        let (ef, ee) = (essence_h(ring, PAYER_KILLS_H), essence_h(ring, ENDGAME_KILLS_H));
        let bh = bars.map_or(0.0, |(k, n)| n as f64 * bar_hours(k));
        let herb_h = m[0] as f64 / (PAYER_KILLS_H as f64 * loot::MATERIALS[0].0 as f64 / 100.0);
        let (eh_f, eh_e) = (m[2] as f64 / ef, m[2] as f64 / ee);
        let (tf, te) = (bh + eh_f + herb_h, bh + eh_e + herb_h);
        let b = bars.map_or("-".to_string(), |(k, n)| format!("{n} {} bars", metal(k)));
        println!(
            "| {what} | {b} | {} | {} | ring {ring} | {bh:.1} | {eh_f:.1} / {eh_e:.1} | {herb_h:.1} | **{tf:.1}** / {te:.1} | {:.0}% / {:.0}% | {} |",
            m[2], m[0], 100.0 * eh_f / tf.max(1e-9), 100.0 * eh_e / te.max(1e-9), if m[1] == 0 { "none" } else { "IRON ORE" }
        );
    };
    let head = || {
        println!("| Cost | Bars | Essence | Herb | Payer | Bar hours | Essence hours fresh / endgame | Herb hours | Total hours fresh / endgame | Essence share fresh / endgame | Raw ore |");
        println!("|---|---|---:|---:|---|---:|---|---:|---|---|---|");
    };
    let cfg = EconConfig::B_ALL;
    println!("### Forge rarity upgrades (whole Common to Divine path, and each step)\n");
    head();
    for t in 0..=10u8 {
        let ring = PAYER_RING[t as usize];
        let bars: u32 = (1..=4).map(|to| upgrade_bars(t, to)).sum();
        let ess: u32 = (1..=4).map(|to| upgrade_essence(t, to)).sum();
        line(format!("T{t} Common to Divine"), [0, 0, ess], Some((upgrade_metal(t), bars)), ring);
    }
    for t in [1u8, 6, 10] {
        for to in 1..=4u8 {
            line(format!("T{t} to {}", item::RARITY_NAMES[to as usize]), [0, 0, upgrade_essence(t, to)], Some((upgrade_metal(t), upgrade_bars(t, to))), PAYER_RING[t as usize]);
        }
    }
    println!("\n### Workbench, a Common piece\n");
    head();
    for t in 0..=10u8 {
        let (m, b) = cfg.bench(t);
        line(format!("T{t} piece"), m, b, PAYER_RING[t as usize]);
    }
    println!("\n### Station tier upgrades (every station the same), plus the build timer\n");
    head();
    for to in [2u8, 3] {
        let (m, b) = cfg.station(ws::FORGE, to);
        line(format!("Any station to tier {to} (timer {} min)", ws::upgrade_secs(to) / 60), m, b, STATION_PAYER_RING[(to - 2) as usize]);
    }
    println!("\n### Blueprints (Untiered pieces; payer at ring 20)\n");
    head();
    for bp in content.blueprints.iter() {
        let (ing, ess) = cfg.blueprint(bp);
        let name = item::item(item::def_gear(bp.def)).map_or(String::new(), |it| it.name());
        line(format!("{name}"), [0, 0, ess], Some((bp.metal, ing)), 20);
    }
    println!("\n### Gathering tools\n");
    head();
    for t in 0..item::TOOL_TIERS {
        let (m, b) = cfg.tool(item::PICKAXE, t);
        line(format!("Pickaxe T{t}"), m, b, PAYER_RING[(t as usize * 2).min(10)]);
    }
    println!("\n### Scrap: what comes back, against the item's own recipe\n");
    println!("| Item | Recipe (materials, making bars, forge bars) | Back (live) | Back (candidate, {SCRAP_PCT_CANDIDATE}%) |");
    println!("|---|---|---|---|");
    for (t, r) in [(1u8, 0u8), (6, 2), (10, 4)] {
        let g = item::weapon(0, t) | item::Mods { rarity: r, ..item::Mods::default() }.pack();
        let rec = cfg.recipe_of(g, &content.blueprints).unwrap();
        println!("| T{t} {} | {rec:?} | {:?} | {:?} |", item::RARITY_NAMES[r as usize], EconConfig::LIVE.scrap_back(g, &content.blueprints).unwrap(), cfg.scrap_back(g, &content.blueprints).unwrap());
    }
    println!("\n### Iron Ore dropped by kills against the iron mining band (425-475 an hour)\n");
    println!("| Ring | Kill ore chance live | Fresh 700 kills/h live / candidate | Endgame 2,600 kills/h live / candidate |");
    println!("|---:|---:|---|---|");
    for ring in [1u8, 3, 5, 8, 10, 15, 20] {
        let p = loot::MATERIALS[ring as usize - 1].1 as f64 / 100.0;
        let k = KILL_ORE_PCT as f64 / 100.0;
        println!("| {ring} | {:.0}% | {:.0} / {:.0} | {:.0} / {:.0} |", p * 100.0, 700.0 * p, 700.0 * p * k, 2600.0 * p, 2600.0 * p * k);
    }
}

/// REV-002: what the client shows is what the world charges. For every combination of the
/// crafting switches, the forge, bench, station upgrade and scrap as the world runs them use up
/// (and give back) exactly what `EconConfig::from_craft_bits` (the client's copy, from
/// `S_WORKSHOP`) says.
#[test]
fn client_costs_match_the_world_for_every_switch() {
    use lw_kernel::item::{self, Mods};
    use lw_kernel::progression::EconConfig;
    use lw_kernel::workshop as ws;
    use lw_kernel::world::{Command, World};
    let count = |w: &World, id: u32, m: u8| item::id_total(&w.chars[id as usize].pack, item::base(item::ingot(m, 1)));
    let stock = |w: &World, id: u32| [HERB, ORE, ESSENCE].map(|k| w.chars[id as usize].inv[k]);
    for bits in 0..8u8 {
        let cfg = EconConfig { recipes: bits & 2 != 0, upgrade_bars: bits & 1 != 0, scrap: bits & 4 != 0, ..EconConfig::LIVE };
        let shown = EconConfig::from_craft_bits(cfg.craft_bits());
        let fill = |w: &mut World, id: u32| {
            let i = id as usize;
            for m in 0..item::METALS as u8 {
                if let Some(f) = w.chars[i].pack.iter().position(|&g| g == 0) {
                    w.chars[i].pack[f] = item::ingot(m, 999);
                }
            }
        };
        // Forge: a worn T3 Common to Uncommon.
        {
            let (mut w, id) = bench_world(cfg, ws::FORGE);
            fill(&mut w, id);
            let g = item::weapon(lw_kernel::class::KNIGHT, 3);
            w.chars[id as usize].equip[0] = g;
            let (_, cost, bars) = shown.forge_cost(g, 1).unwrap();
            let (s0, b0) = (stock(&w, id), bars.map(|(m, _)| count(&w, id, m)));
            w.command(id, Command::Workshop { op: ws::OP_FORGE, a: 0, b: 0 });
            w.step();
            assert_eq!(item::item(w.chars[id as usize].equip[0]).unwrap().mods.rarity, 1, "bits {bits}: forged");
            let s1 = stock(&w, id);
            assert_eq!([s0[0] - s1[0], s0[1] - s1[1], s0[2] - s1[2]], cost, "bits {bits}: forge materials");
            if let (Some((m, n)), Some(b)) = (bars, b0) {
                assert_eq!(b - count(&w, id, m), n, "bits {bits}: forge bars");
            }
        }
        // Bench: a T2 weapon; station upgrade: the forge to tier 2.
        for (op, station, a, b) in [(ws::OP_CRAFT, ws::BENCH, item::WEAPON, 2u8), (ws::OP_UPGRADE, ws::FORGE, ws::FORGE, 0)] {
            let (mut w, id) = bench_world(cfg, station);
            fill(&mut w, id);
            let (cost, bars) = if op == ws::OP_CRAFT { shown.bench(b) } else { shown.station(ws::FORGE, 2) };
            let (s0, b0) = (stock(&w, id), bars.map(|(m, _)| count(&w, id, m)));
            w.command(id, Command::Workshop { op, a, b });
            w.step();
            let s1 = stock(&w, id);
            assert_eq!([s0[0] - s1[0], s0[1] - s1[1], s0[2] - s1[2]], cost, "bits {bits} op {op}: materials");
            if let (Some((m, n)), Some(b)) = (bars, b0) {
                assert_eq!(b - count(&w, id, m), n, "bits {bits} op {op}: bars");
            }
        }
        // Scrap: a T6 Rare from the pack.
        {
            let (mut w, id) = bench_world(cfg, ws::FORGE);
            let g = item::weapon(lw_kernel::class::KNIGHT, 6) | Mods { rarity: 2, ..Mods::default() }.pack();
            let slot = w.chars[id as usize].pack.iter().position(|&x| x == 0).unwrap();
            w.chars[id as usize].pack[slot] = g;
            let content = pack();
            let (back, bars) = shown.scrap_back(g, &content.blueprints).unwrap();
            let s0 = stock(&w, id);
            w.command(id, Command::Workshop { op: ws::OP_SCRAP, a: slot as u8, b: 0 });
            w.step();
            assert!(!w.chars[id as usize].pack.contains(&g), "bits {bits}: scrapped");
            let s1 = stock(&w, id);
            assert_eq!([s1[0] - s0[0], s1[1] - s0[1], s1[2] - s0[2]], back, "bits {bits}: scrap materials");
            for (m, n) in bars.into_iter().flatten() {
                assert_eq!(count(&w, id, m), n, "bits {bits}: scrap bars");
            }
        }
    }
}

/// GATH-010 (Austin 2026-12-18): kills drop no ore, with or without `--kill-ore-candidate`
/// (now moot); essence still drops. Mining is the only ore source.
#[test]
fn kills_drop_no_ore() {
    use lw_kernel::progression::{EconConfig, KILL_ORE_PCT};
    let run = |cfg: EconConfig| {
        let mut h = Harness::new(WorldConfig::for_seats(48, 60), pack(), 0);
        h.world.econ_cfg = cfg;
        h.mature();
        let (o0, e0) = (h.world.ledger.minted[ORE], h.world.ledger.minted[ESSENCE]);
        for _ in 0..secs(240) {
            h.step();
        }
        (h.world.ledger.minted[ORE] - o0, h.world.ledger.minted[ESSENCE] - e0)
    };
    let (live_ore, live_ess) = run(EconConfig::LIVE);
    let (cand_ore, _) = run(EconConfig { kill_ore_pct: Some(KILL_ORE_PCT), ..EconConfig::LIVE });
    println!("ore live {live_ore} candidate {cand_ore}; essence live {live_ess}");
    assert!(live_ess > 50, "the world kills enough to measure: {live_ess} essence");
    assert_eq!((live_ore, cand_ore), (0, 0), "no ore from kills");
    assert!(lw_kernel::loot::MATERIALS.iter().all(|m| m.1 == 0));
}

/// ECON-002: the shipped guide prices by tier and rarity, against what the forge route costs
/// in the guides' own material prices, and against the hours both routes take. Report only:
/// nothing here sets a price (Austin tunes prices, ECON-006).
#[test]
#[ignore]
fn measure_guides_against_acquisition() {
    use lw_kernel::progression::*;
    use lw_kernel::{item, loot, town};
    let with_rarity = |g: u64, r: u8| g | ((r & 3) as u64) << 8 | ((r >> 2) as u64) << 32;
    let ingot = |m: u8| town::resource_price(item::RES_INGOT + m);
    let essence = town::STACK_PRICES[2];
    let m = |v: f64| if v >= 1e6 { format!("{:.1}M", v / 1e6) } else if v >= 1e4 { format!("{:.0}K", v / 1e3) } else { format!("{v:.0}") };
    println!("| Tier | Plain guide | Rarity | Guide now | Forge inputs at guide prices | Forge route guide (plain + inputs) | Guide now / forge route | Forge hours fresh | Drop hours fresh (rarity B, payer ring) | Guide gold per forge hour |");
    println!("|---|---:|---|---:|---:|---:|---:|---:|---:|---:|");
    for t in 0..=10u8 {
        let g = *item::all_gear().iter().find(|&&g| item::item(g).is_some_and(|it| it.slot == item::WEAPON && it.tier == t && !it.untiered())).expect("a weapon");
        let plain = town::default_price(g) as f64;
        let ring = PAYER_RING[t as usize];
        let gear = loot::LIVE.ring_bp(ring).0 as f64 / 10_000.0;
        let (mut inputs, mut hours) = (0.0f64, 0.0f64);
        for r in 1..=4u8 {
            let (bars, ess, cat) = (upgrade_bars(t, r), upgrade_essence(t, r), catalysts_for(r));
            inputs += bars as f64 * ingot(upgrade_metal(t)) as f64 + ess as f64 * essence as f64 + cat as f64 * town::CATALYST_PRICE as f64;
            hours += bars as f64 * bar_hours(upgrade_metal(t)) + ess as f64 / essence_h(ring, PAYER_KILLS_H);
            if cat > 0 {
                // A catalyst: 10x a Divine piece's chance at the payer's ring.
                hours += 1.0 / (PAYER_KILLS_H as f64 * gear * RARITY_B.row(ring)[4] as f64 * CATALYST_X as f64 / 1e6);
            }
            let now = town::default_price(with_rarity(g, r)) as f64;
            let forge = plain + inputs;
            let ppm = RARITY_B.row(ring)[r as usize];
            let drop_h = 1.0 / (PAYER_KILLS_H as f64 * gear * ppm as f64 / 1e6);
            println!(
                "| T{t} | {} | {} | {} | {} | {} | {:.1}x | {hours:.1} | {drop_h:.0} | {} |",
                m(plain), item::RARITY_NAMES[r as usize], m(now), m(inputs), m(forge), now / forge, m((now - plain) / hours.max(1e-9))
            );
        }
    }
    // The Market lists gear plain (rarity and enchantments wiped, `town::plain`), so the guide
    // a Market sale meets is the plain one: set it beside the workbench recipe for a Common piece.
    println!("\n| Tier | Plain guide | Workbench inputs at guide prices | Guide / bench | Bench hours fresh | Guide gold per bench hour | Bench bars / essence | Ingot guide now / to match (60% of plain) | Essence guide now / to match (40%) |");
    println!("|---|---:|---:|---:|---:|---:|---|---|---|");
    let cfg = EconConfig::B_ALL;
    for t in 0..=10u8 {
        let g = *item::all_gear().iter().find(|&&g| item::item(g).is_some_and(|it| it.slot == item::WEAPON && it.tier == t && !it.untiered())).expect("a weapon");
        let plain = town::default_price(g) as f64;
        let ring = PAYER_RING[t as usize];
        let (c, bars) = cfg.bench(t);
        let val = c[0] as f64 * town::STACK_PRICES[0] as f64 + c[1] as f64 * town::STACK_PRICES[1] as f64 + c[2] as f64 * essence as f64 + bars.map_or(0.0, |(k, n)| n as f64 * ingot(k) as f64);
        let h = bars.map_or(0.0, |(k, n)| n as f64 * bar_hours(k)) + c[2] as f64 / essence_h(ring, PAYER_KILLS_H) + c[0] as f64 / (PAYER_KILLS_H as f64 * loot::MATERIALS[0].0 as f64 / 100.0);
        let (k, n) = bars.unwrap_or((0, 0));
        println!(
            "| T{t} | {} | {} | {:.1}x | {h:.1} | {} | {n} {} / {} | {} / {} | {} / {} |",
            m(plain), m(val), plain / val, m(plain / h.max(1e-9)), item::METAL_NAMES[k as usize], c[2],
            m(ingot(k) as f64), m(0.6 * plain / n.max(1) as f64), m(essence as f64), m(0.4 * plain / c[2].max(1) as f64)
        );
    }
}

/// ECON-005: ordinary combat's value per active hour by danger, at guide prices, against P121
/// §17's activity targets. Gear is valued two ways: as the Market sells it (plain: rarity and
/// enchantments wiped, `town::plain`) and at its full guide (rarity multipliers on). Materials
/// at their guides (kill ore at the deployed fifth), catalysts at their provisional 25M.
/// Report only.
#[test]
#[ignore]
fn measure_combat_value_per_hour() {
    use lw_kernel::progression::*;
    use lw_kernel::{item, loot, pricing, town};
    let c = pack();
    let m = |v: f64| if v >= 1e6 { format!("{:.2}M", v / 1e6) } else { format!("{:.0}K", v / 1e3) };
    println!("| Danger | Gear a kill | Mean piece: Market (plain) / full guide | Materials a kill | Catalyst a kill | Value/h fresh 700 kills: Market / full | Value/h endgame 2,600: Market / full | Share from catalysts (Market, endgame) |");
    println!("|---:|---:|---|---:|---:|---|---|---:|");
    for d in [1u8, 2, 4, 6, 8, 10, 12, 14, 16, 18, 20] {
        let n = 4000u64;
        let (mut plain, mut full) = (0f64, 0f64);
        for i in 0..n {
            let g = item::drop_for_ppm(d, false, Some((i % 8) as u8), (i % 7) as u8, RARITY_B.row(d), loot::Enchants::Full, lw_kernel::rng::mix(i ^ 0xEC05 ^ (d as u64) << 40));
            plain += pricing::initial_guide(town::plain(g), &c.dungeons) as f64;
            full += pricing::initial_guide(g, &c.dungeons) as f64;
        }
        let (plain, full) = (plain / n as f64, full / n as f64);
        let gear = loot::LIVE.ring_bp(d).0 as f64 / 10_000.0;
        let (h, o, e) = loot::MATERIALS[d as usize - 1];
        let mats = h as f64 / 100.0 * town::STACK_PRICES[0] as f64 + o as f64 / 100.0 * KILL_ORE_PCT as f64 / 100.0 * town::STACK_PRICES[1] as f64 + e as f64 / 100.0 * town::STACK_PRICES[2] as f64;
        let cat = catalyst_chance(d, false, loot::LIVE.ring_bp(d).0, CATALYST_X) as f64 / 1e10 * town::CATALYST_PRICE as f64;
        let per = |k: f64, v: f64| k * (gear * v + mats + cat);
        println!(
            "| {d} | {:.1}% | {} / {} | {:.0} | {:.0} | {} / {} | {} / {} | {:.0}% |",
            gear * 100.0, m(plain), m(full), mats, cat, m(per(700.0, plain)), m(per(700.0, full)), m(per(2600.0, plain)), m(per(2600.0, full)),
            100.0 * 2600.0 * cat / per(2600.0, plain)
        );
    }
}

/// REV-102: a bench request above the class's highest ability (T8) is paid at the tier of the
/// ability it makes, not of the tier asked for.
#[test]
fn bench_charges_the_tier_it_makes() {
    use lw_kernel::progression::EconConfig;
    use lw_kernel::world::Command;
    use lw_kernel::{item, workshop as ws};
    let (mut w, id) = bench_world(EconConfig::LIVE, ws::BENCH);
    let i = id as usize;
    let mut shop = w.workshop(id);
    shop.tiers[ws::BENCH as usize] = ws::MAX_TIER;
    w.restore_workshop(id, shop, 0);
    let made = ws::bench_item(w.chars[i].class, item::ABILITY, 10).unwrap();
    let t = item::item(made).unwrap().tier;
    assert!(t < 10, "abilities stop below T10 (T{t})");
    let (cost, ingots) = EconConfig::LIVE.bench(t);
    // Exactly the T{t} bars, so a dearer recipe could not be paid.
    if let Some((metal, n)) = ingots {
        let free = w.chars[i].pack.iter().position(|&g| g == 0).unwrap();
        w.chars[i].pack[free] = item::ingot(metal, n);
    }
    for (n, k) in [HERB, ORE, ESSENCE].into_iter().enumerate() {
        let short = (cost[n] as i64 - w.chars[i].inv[k] as i64).max(0) as u32;
        let g = w.chars[i].give_stock(k, short);
        w.ledger.minted[k] += g as u64;
    }
    let stock = |w: &lw_kernel::world::World| [HERB, ORE, ESSENCE].map(|k| w.chars[i].inv[k]);
    let s0 = stock(&w);
    w.command(id, Command::Workshop { op: ws::OP_CRAFT, a: item::ABILITY, b: 10 });
    w.step();
    let s1 = stock(&w);
    assert!(w.chars[i].pack.iter().any(|&g| g != 0 && item::def_id(g) == item::def_id(made)), "the T{t} ability was made for a T10 request");
    assert_eq!([s0[0] - s1[0], s0[1] - s1[1], s0[2] - s1[2]], cost, "paid at T{t}");
    w.audit().expect("ledger");
}
