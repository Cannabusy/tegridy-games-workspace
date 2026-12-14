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
        // Every free offer slot: buys at the highest price and quantity the Market takes.
        for slot in 0..town::OFFER_SLOTS as u8 {
            w.command(
                id,
                Command::Offer {
                    slot,
                    code: town::stackable(slot as usize % 3),
                    buy: true,
                    qty: town::MAX_QTY,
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
