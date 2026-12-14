//! Economic integrity (Austin's audit follow-up, 2026-12-14): each test here first showed a
//! finding of the economy audit (`tools/audit-export/manual/FINDINGS.md`) failing, then the
//! fix. Value must never be lost or made outside the ledger, and what a player owns must
//! survive a restart or a crash the way the rules say.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::exchange::Offer;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::town;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

fn world() -> World {
    World::new(WorldConfig::for_seats(5, 16), Arc::new(Content::shipped()))
}

fn player(w: &mut World, seed: u64, soft: bool) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = V2 { x: w.town.x, y: w.town.y };
    w.chars[id as usize].soft = soft;
    id
}

/// Everything of value a character owns in town: banked and carried gold, and what its
/// Market offers hold (gold and goods).
fn wealth(w: &World, id: u32) -> (i64, u64) {
    let c = &w.chars[id as usize];
    let offers = &w.exchange.offers[id as usize];
    let gold = c.purse() + offers.iter().map(|o| o.held_gold()).sum::<i64>();
    let goods = c.inv.iter().map(|&n| n as u64).sum::<u64>() + offers.iter().map(|o| o.held_items() as u64).sum::<u64>();
    (gold, goods)
}

/// Finding 6 (P0): a softcore death destroys the pack at once, but the server saved only
/// every 20 s, so a crash in between brought the pack back. The world now asks for a save
/// in the same step as the death, as it does for a permadeath.
#[test]
fn a_softcore_death_is_saved_at_once() {
    let mut w = world();
    let id = player(&mut w, 31, true);
    w.chars[id as usize].pos = w.terrain.realm();
    for _ in 0..70 {
        w.step();
    }
    assert!(w.chars[id as usize].alive());
    w.save_soon = false;
    w.wound(id, 1_000_000);
    for _ in 0..TICK_HZ * 2 {
        w.step();
        if !w.chars[id as usize].alive() {
            break;
        }
    }
    assert!(!w.chars[id as usize].alive(), "the character died");
    assert!(w.save_soon, "a softcore death must ask for a save in the same step");
}

/// Finding 10 (P0): restoring saved Market offers dropped any offer whose slot was taken,
/// out of range, or whose item can no longer be listed, and the gold or goods it held were
/// gone. Every offer's holdings must come back to its owner.
#[test]
fn restoring_market_offers_never_loses_what_they_hold() {
    let mut w = world();
    let id = player(&mut w, 32, false);
    let potion = town::stackable(lw_kernel::config::POTION);
    let buy = |qty: u32, price: i64| Offer { code: potion, buy: true, qty, done: 0, price, value: 0, gold: 0, items: 0, aborted: false };
    let sell = |qty: u32, price: i64| Offer { code: potion, buy: false, qty, done: 0, price, value: 0, gold: 0, items: 0, aborted: false };
    // A coin is not something the Market lists: an offer of one cannot go back in a book.
    let coin = item::coins(500);
    assert!(!town::tradeable(town::plain(coin)));
    let saved = vec![
        (3, buy(10, 1_000)),                                                       // fine
        (3, buy(5, 2_000)),                                                        // the same slot again
        (99, sell(7, 5_000)),                                                       // no such slot
        (5, Offer { code: coin, buy: false, qty: 1, done: 1, price: 9, value: 9, gold: 4_321, items: 0, aborted: false }), // cannot be listed
    ];
    let want_gold: i64 = saved.iter().map(|(_, o)| o.held_gold()).sum();
    let want_goods: u64 = saved.iter().map(|(_, o)| o.held_items() as u64).sum();
    let before = wealth(&w, id);
    w.restore_trade(id, &[], &saved);
    let after = wealth(&w, id);
    assert_eq!((after.0 - before.0, after.1 - before.1), (want_gold, want_goods), "gold and goods held by saved offers");
    w.audit().expect("the books balance after a restore");
    w.exchange.check().unwrap();
}

/// Two players in a barter, each offering the first thing in their pack.
fn barter() -> (World, u32, u32, item::Gear, item::Gear) {
    let mut w = world();
    let (a, b) = (player(&mut w, 21, false), player(&mut w, 22, false));
    w.chars[b as usize].pos.x += tiles(1);
    for id in [a, b] {
        w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    }
    w.admin_give(a, item::def_id(item::weapon(KNIGHT, 6)), 1).unwrap();
    w.admin_give(b, item::def_id(item::weapon(ARCHER, 5)), 1).unwrap();
    w.step();
    let (sword, bow) = (w.chars[a as usize].pack[0], w.chars[b as usize].pack[0]);
    for (x, y) in [(a, b), (b, a)] {
        w.command(x, lw_kernel::world::Command::BarterAsk { target: y });
        w.step();
    }
    for id in [a, b] {
        w.command(id, lw_kernel::world::Command::BarterOffer { pack: 0 });
        w.step();
    }
    assert!(w.barter_of(a).is_some());
    (w, a, b, sword, bow)
}

/// Finding 5 (P1): after both have seen the offer, one side swaps the offered item for a
/// worse one in the same pack slot, in the same tick as the other's accept. The trade must
/// hand over what was offered, or nothing; never the substitute.
#[test]
fn a_barter_never_hands_over_a_substitute() {
    use lw_kernel::world::Command;
    for a_first in [true, false] {
        let (mut w, a, b, sword, bow) = barter();
        w.admin_give(a, item::def_id(item::weapon(KNIGHT, 0)), 1).unwrap();
        w.step();
        let junk = w.chars[a as usize].pack[1];
        assert!(junk != 0 && junk != sword);
        let rev = w.barter_of(a).unwrap().offer_rev;
        w.command(a, Command::BarterAccept { rev });
        w.step();
        // One tick: a swaps pack slots 0 and 1 (slots 4 and 5) and b accepts what it saw.
        let swap = Command::MoveItem { from: 4, to: 5 };
        if a_first {
            w.command(a, swap);
            w.command(b, Command::BarterAccept { rev });
        } else {
            w.command(b, Command::BarterAccept { rev });
            w.command(a, swap);
        }
        w.step();
        let has = |id: u32, g: item::Gear| w.chars[id as usize].pack.contains(&g);
        assert!(!has(b, junk), "b was handed the substitute (a's command first: {a_first})");
        if has(b, sword) {
            assert!(has(a, bow) && !has(a, sword), "a whole trade");
        } else {
            assert!(has(a, sword) && has(b, bow), "no trade at all");
        }
        w.audit().unwrap();
        w.check_instances().unwrap();
    }
}
