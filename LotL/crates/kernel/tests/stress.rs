//! Stress and load (stability pass, phase 5, 2026-12-14). `load_report` is ignored in the
//! normal run: it measures `World::step` with the residents' AI at several player counts and
//! prints average, P95, P99 and worst step times; run it with
//! `cargo test --release -p lw-kernel --test stress -- --ignored --nocapture`.
//! `extremes_hold` runs always: full packs and banks, the largest balances, every offer slot
//! at the highest price and quantity, for a few minutes of play, then checks the books, the
//! item copies and a save and reload of every character's bank and offers.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::exchange::Offer;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item;
use lw_kernel::town;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;
use std::time::Instant;

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() as f64 - 1.0) * p).round() as usize]
}

/// One world with 100, 250, 500 and 1,000 resident players (no network): step times
/// (mean, P95, P99, max) over two minutes after a 20 s warm-up.
#[test]
#[ignore]
fn load_report() {
    for players in [100u32, 250, 500, 1000] {
        let mut h = Harness::new(
            WorldConfig::for_seats(11, players),
            Arc::new(Content::shipped()),
            0,
        );
        h.mature();
        for _ in 0..secs(20) {
            h.step();
        }
        let mut ms = Vec::with_capacity(secs(120) as usize);
        for _ in 0..secs(120) {
            let t = Instant::now();
            h.step();
            ms.push(t.elapsed().as_secs_f64() * 1000.0);
        }
        h.world.audit().expect("books");
        h.world.check_instances().expect("copies");
        let avg = ms.iter().sum::<f64>() / ms.len() as f64;
        ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let online = h.world.chars.iter().filter(|c| c.online).count();
        println!("players {players:5} (online {online:5}): avg {avg:6.2} ms  p95 {:6.2}  p99 {:6.2}  max {:6.2}  (budget {:.1} ms a tick)", pct(&ms, 0.95), pct(&ms, 0.99), ms[ms.len() - 1], 1000.0 / TICK_HZ as f64);
    }
}

#[test]
fn extremes_hold() {
    let mut world = World::new(WorldConfig::for_seats(13, 16), Arc::new(Content::shipped()));
    let w = &mut world;
    let town_at = V2 {
        x: w.town.x,
        y: w.town.y,
    };
    let ids: Vec<u32> = (0..12)
        .map(|i| {
            w.add_character(
                Kind::Visitor,
                7_000 + i,
                PLAYABLE[i as usize % PLAYABLE.len()],
            )
        })
        .collect();
    // One account holds a quarter of the largest balance there can be, the rest a thirty-second.
    let rich = i64::MAX / 4;
    for (k, &id) in ids.iter().enumerate() {
        w.set_online(id, true);
        let i = id as usize;
        w.chars[i].pos = town_at;
        w.chars[i].level = 20;
        let gold = if k == 0 { rich } else { i64::MAX / 32 };
        w.chars[i].bank += gold;
        w.ledger.gold_minted += gold;
        // Every other account first sells (before its pack fills) a pack of stock, one kind at the highest price and two at the lowest.
        if id % 2 == 1 {
            for k in 0..3usize {
                let n = w.chars[id as usize].give_stock(k, 3_000);
                assert_eq!(n, 3_000, "stock fits");
                w.ledger.minted[k] += n as u64;
                w.command(
                    id,
                    Command::Offer {
                        slot: k as u8,
                        code: town::stackable(k),
                        buy: false,
                        qty: n,
                        price: if k == 1 { town::MAX_PRICE } else { 1 },
                    },
                );
            }
        }
        // A full pack and a full, upgraded bank of gear.
        for t in 0..item::PACK_SLOTS {
            let _ = w.admin_give(
                id,
                item::def_id(item::weapon(PLAYABLE[t % PLAYABLE.len()], (t % 7) as u8)),
                1,
            );
        }
        for _ in 0..6 {
            w.command(id, Command::VaultUpgrade);
        }
    }
    w.step();
    for &id in &ids {
        // Bank everything carried, so both the pack and the bank are as full as they get.
        for s in 0..item::PACK_SLOTS as u8 {
            w.command(
                id,
                Command::Vault {
                    slot: 255,
                    pack: s,
                    into_bank: true,
                },
            );
        }
    }
    w.step();
    for &id in &ids {
        for t in 0..item::PACK_SLOTS {
            let _ = w.admin_give(
                id,
                item::def_id(item::armor(PLAYABLE[t % PLAYABLE.len()], (t % 7) as u8)),
                1,
            );
        }
        // Every free offer slot: buys at the highest price the Market takes. Since S48
        // (2026-12-15) `MAX_PRICE` x `MAX_QTY` is the whole 64-bit range, so the quantity is
        // what lets every account escrow all twelve slots at that price.
        let qty = (i64::MAX / 32 / town::OFFER_SLOTS as i64 / town::MAX_PRICE) as u32;
        assert!(qty > 0 && qty <= town::MAX_QTY);
        for slot in 0..town::OFFER_SLOTS as u8 {
            w.command(
                id,
                Command::Offer {
                    slot,
                    code: town::stackable(slot as usize % 3),
                    buy: true,
                    qty,
                    price: town::MAX_PRICE,
                },
            );
        }
    }
    for _ in 0..secs(180) {
        w.step();
    }
    let w = &world;
    w.audit().expect("books balance at the extremes");
    w.check_instances().expect("no copies");
    w.exchange.check().unwrap();
    assert!(
        !w.exchange.trades.is_empty(),
        "the largest buys met the cheapest sells"
    );
    println!(
        "trades {} biggest {:?}",
        w.exchange.trades.len(),
        w.exchange
            .trades
            .iter()
            .map(|t| t.qty as i64 * t.price)
            .max()
    );
    for &id in &ids {
        let i = id as usize;
        assert!(
            w.exchange.offers[i].iter().any(|o| o.code != 0),
            "offers stand for {id}"
        );
        assert!(w.chars[i].bank > 0);
    }
    // Save and reload each one's Market and bank into a fresh world: the same offers and gold.
    let now = 1_800_000_000;
    let mut w2 = World::new(WorldConfig::for_seats(13, 0), Arc::new(Content::shipped()));
    for &id in &ids {
        let id2 = w2.add_character(Kind::Visitor, 9_000 + id as u64, KNIGHT);
        w2.restore_market(id2, &w.market_field(id, now), now);
        let vault = w.vaults[id as usize].clone();
        let offers: Vec<(usize, Offer)> = w.exchange.offers[id as usize]
            .iter()
            .copied()
            .enumerate()
            .filter(|(_, o)| o.code != 0)
            .collect();
        w2.chars[id2 as usize].bank = w.chars[id as usize].bank;
        w2.restore_trade(id2, &vault, &offers);
        let held = |w: &World, i: usize| {
            (
                w.chars[i].bank,
                w.exchange.offers[i]
                    .iter()
                    .map(|o| (o.code, o.qty, o.done, o.price, o.held_gold()))
                    .collect::<Vec<_>>(),
                w.vaults[i].iter().filter(|&&g| g != 0).count(),
            )
        };
        assert_eq!(
            held(&w2, id2 as usize),
            held(w, id as usize),
            "a reload keeps what {id} had"
        );
    }
}

/// Where a step's time goes, by phase (needs the `profile` feature):
/// `cargo test --release -p lw-kernel --features profile --test stress profile_phases -- --ignored --nocapture`
#[test]
#[ignore]
fn profile_phases() {
    let players: u32 = std::env::var("LOTL_PLAYERS").ok().and_then(|s| s.parse().ok()).unwrap_or(1000);
    let mut h = Harness::new(WorldConfig::for_seats(11, players), Arc::new(Content::shipped()), 0);
    h.mature();
    for _ in 0..secs(20) {
        h.step();
    }
    lw_kernel::prof::take();
    let steps = secs(60);
    let t = Instant::now();
    for _ in 0..steps {
        h.step();
    }
    let total = t.elapsed().as_secs_f64() * 1000.0 / steps as f64;
    let ns = lw_kernel::prof::take();
    println!("players {players}: {total:.2} ms a step; monsters {}, volleys {}", h.world.monsters.len(), h.world.volleys.len());
    let mut v: Vec<(usize, u64)> = ns.iter().copied().enumerate().collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    for (i, n) in v {
        println!("  {:28} {:7.2} ms  {:5.1}%", lw_kernel::prof::PHASES[i], n as f64 / 1e6 / steps as f64, n as f64 / 1e6 / steps as f64 * 100.0 / total);
    }
}

/// How many monsters are asleep, waiting to respawn, alive and fighting at LOTL_PLAYERS (1,000).
#[test]
#[ignore]
fn monster_states() {
    let players: u32 = std::env::var("LOTL_PLAYERS").ok().and_then(|s| s.parse().ok()).unwrap_or(1000);
    let mut h = Harness::new(WorldConfig::for_seats(11, players), Arc::new(Content::shipped()), 0);
    h.mature();
    for _ in 0..secs(20) {
        h.step();
    }
    let w = &h.world;
    let asleep = w.monsters.iter().filter(|m| m.respawn_at == u32::MAX).count();
    let dead = w.monsters.iter().filter(|m| m.respawn_at != 0 && m.respawn_at != u32::MAX).count();
    let alive = w.monsters.iter().filter(|m| m.respawn_at == 0).count();
    let fighting = w.monsters.iter().filter(|m| m.respawn_at == 0 && m.target != lw_kernel::world::NONE).count();
    let dot = w.monsters.iter().filter(|m| m.dot != 0).count();
    println!("players {players}: monsters {} asleep {asleep} waiting {dead} alive {alive} with a target {fighting} dot {dot}; Monster is {} bytes; side {} tiles", w.monsters.len(), std::mem::size_of::<lw_kernel::world::Monster>(), w.terrain.side);
    let c = Content::shipped();
    let idle: Vec<(usize, &lw_kernel::world::Monster)> = w.monsters.iter().enumerate().filter(|(i, m)| m.respawn_at == 0 && m.target == lw_kernel::world::NONE && !w.dorm.is(*i)).collect();
    let n = |f: &dyn Fn(&lw_kernel::world::Monster) -> bool| idle.iter().filter(|(_, m)| f(m)).count();
    println!("dormant {}; awake idle {}: hurt {} clock {} way_on {} stuck {} status {} forms {} master {}", w.dorm.count, idle.len(),
        n(&|m| m.hp != m.max_hp(&c)), n(&|m| m.clock != 0), n(&|m| m.way_on), n(&|m| m.stuck), n(&|m| m.status.iter().any(|&t| t != 0)), n(&|m| m.forms != 0), n(&|m| m.master != lw_kernel::world::NONE));
}

/// Dormant monsters (kernel dormancy.rs) must change nothing: the same world stepped with and
/// without dormancy ends identical, monster for monster, and so do the residents.
fn same_with_and_without_dormancy(players: u32, steps: u32) {
    let run = |on: bool| {
        let mut h = Harness::new(WorldConfig::for_seats(17, players), Arc::new(Content::shipped()), 0);
        h.world.dorm.on = on;
        h.mature();
        for _ in 0..steps {
            h.step();
        }
        let ms: Vec<String> = h.world.monsters.iter().map(|m| format!("{m:?}")).collect();
        (h.state_hash(), ms, h.world.dorm.count)
    };
    let (a, am, _) = run(false);
    let (b, bm, dormant) = run(true);
    assert!(dormant > 0, "some monsters went dormant");
    assert_eq!(am.len(), bm.len(), "monster counts differ");
    let diffs: Vec<usize> = (0..am.len()).filter(|&i| am[i] != bm[i]).collect();
    for &i in diffs.iter().take(3) {
        eprintln!("monster {i}\n off: {}\n on:  {}", am[i], bm[i]);
    }
    assert!(diffs.is_empty(), "{} of {} monsters differ with dormancy on", diffs.len(), am.len());
    assert_eq!(a, b, "world differs with dormancy on");
}

#[test]
fn dormancy_changes_nothing() {
    same_with_and_without_dormancy(60, secs(90));
}

/// Sleeping monsters change nothing: 400 players for five minutes with and without dormancy
/// end in the same world (the quick version runs in every `cargo test`).
#[test]
#[ignore]
fn dormancy_changes_nothing_at_scale() {
    same_with_and_without_dormancy(400, secs(300));
}

/// A debugging aid: steps a world with and without dormancy and prints the first monster that
/// differs (it should never fire).
#[test]
#[ignore]
fn dormancy_first_divergence() {
    let mk = |on: bool| {
        let mut h = Harness::new(WorldConfig::for_seats(17, 60), Arc::new(Content::shipped()), 0);
        h.world.dorm.on = on;
        h.mature();
        h
    };
    let (mut a, mut b) = (mk(false), mk(true));
    for t in 0..secs(90) {
        a.step();
        b.step();
        let n = a.world.monsters.len().min(b.world.monsters.len());
        if let Some(i) = (0..n).find(|&i| format!("{:?}", a.world.monsters[i]) != format!("{:?}", b.world.monsters[i])) {
            eprintln!("step {t} tick {} monster {i} dormant_now={}\n off: {:?}\n on:  {:?}", a.world.tick, b.world.dorm.is(i), a.world.monsters[i], b.world.monsters[i]);
            panic!("diverged");
        }
        if a.world.monsters.len() != b.world.monsters.len() { panic!("len at {t}"); }
    }
}
