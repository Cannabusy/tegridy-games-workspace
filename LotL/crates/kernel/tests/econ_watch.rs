//! The economy watch (S48, `kernel/src/watch.rs`): residents counted apart from the players'
//! modes, and the abuse signals raised. Logging only: every test also checks that nothing a
//! signal saw was changed (the books balance and the trade went through).

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::town;
use lw_kernel::world::watch::Signal;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn world() -> World {
    World::new(WorldConfig::for_seats(7, 16), Arc::new(Content::shipped()))
}

fn player(w: &mut World, seed: u64) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = V2 { x: w.town.x, y: w.town.y };
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    id
}

fn signals(w: &World, s: Signal) -> usize {
    w.watch.flags.iter().filter(|f| f.signal == s).count()
}

#[test]
fn residents_count_apart_from_the_players_modes() {
    let mut w = world();
    let r = w.add_character(Kind::Resident, 5, KNIGHT);
    w.set_online(r, true);
    let modes = w.econ.by;
    w.grant_daily(r);
    for _ in 0..TICK_HZ * 3 {
        w.step();
    }
    assert_eq!(w.econ.by, modes, "a resident's gold is never a mode's");
    // Residents get no daily gold since P121 §14 (2026-12-16): nothing issued, to anyone.
    assert_eq!(w.watch.residents.gold_made, 0, "residents receive no daily gold");
    assert!(w.watch.residents.played_secs >= 2);
    let line = w.watch_report("0\t0\t");
    assert!(line.starts_with("0\t0\tresidents\t"));
    assert_eq!(line.trim_end().split('\t').count(), 2 + lw_kernel::world::watch::RESIDENT_COLUMNS.len());
    w.audit().unwrap();
}

#[test]
fn every_gold_package_is_logged_and_too_many_flag() {
    let mut w = world();
    let id = player(&mut w, 11);
    for _ in 0..4 {
        w.command(id, Command::BuyGold { pack: 0 });
        w.step();
    }
    assert_eq!(signals(&w, Signal::Payment), 4);
    assert_eq!(signals(&w, Signal::PaymentVelocity), 1, "the fourth in a day is over the threshold of three");
    assert_eq!(w.watch.payments, (4, 4 * town::GOLD_PACKS[0].gold));
    // Bought gold is not gold made by play: no gold-rate signal however short the window.
    for _ in 0..TICK_HZ * 700 {
        w.step();
    }
    w.watch_report("");
    assert_eq!(signals(&w, Signal::GoldRate), 0);
    w.audit().unwrap();
}

#[test]
fn a_trade_far_from_its_guide_is_noted_and_still_trades() {
    let mut w = world();
    let (a, b) = (player(&mut w, 12), player(&mut w, 13));
    w.chars[b as usize].bank += 100_000_000;
    w.ledger.gold_minted += 100_000_000;
    w.admin_give(a, item::def_id(item::weapon(KNIGHT, 2)), 1).unwrap();
    w.step();
    let sword = town::plain(item::weapon(KNIGHT, 2));
    // Far from the guide, and over a million (the day-zero baseline prices a T2 sword low).
    let price = (w.guide(sword) * 50).max(2_000_000);
    w.command(a, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price });
    w.step();
    w.command(b, Command::Offer { slot: 0, code: sword, buy: true, qty: 1, price });
    w.step();
    assert_eq!(w.exchange.offers[b as usize][0].done, 1, "the trade happened");
    let f = w.watch.flags.iter().find(|f| f.signal == Signal::PriceOutlier).expect("noted");
    assert_eq!((f.who, f.other, f.value, f.code), (a, b, price, sword));
    // Both are new characters (level 1) and over a million moved: a mule-ring signal too.
    assert_eq!(signals(&w, Signal::NewTransfer), 1);
    w.audit().unwrap();
}

#[test]
fn repeated_one_sided_barters_are_noted() {
    let mut w = world();
    let (a, b) = (player(&mut w, 14), player(&mut w, 15));
    w.chars[b as usize].pos.x += tiles(1);
    for (x, y) in [(a, b), (b, a)] {
        w.command(x, Command::BarterAsk { target: y });
        w.step();
    }
    for round in 0..3 {
        w.admin_give(a, item::def_id(item::weapon(KNIGHT, 6)), 1).unwrap();
        w.step();
        if round > 0 {
            for (x, y) in [(a, b), (b, a)] {
                w.command(x, Command::BarterAsk { target: y });
                w.step();
            }
        }
        let slot = w.chars[a as usize].pack.iter().position(|&g| g != 0).unwrap() as u8;
        w.command(a, Command::BarterOffer { pack: slot });
        w.step();
        let rev = w.barter_of(a).expect("open").offer_rev;
        w.command(a, Command::BarterAccept { rev });
        w.command(b, Command::BarterAccept { rev });
        w.step();
        assert!(w.barter_of(a).is_none(), "round {round} traded");
    }
    assert!(w.chars[b as usize].pack.iter().filter(|&&g| g != 0).count() == 3, "b got all three");
    let f = w.watch.flags.iter().find(|f| f.signal == Signal::OneSided).expect("a third one-sided barter is noted");
    assert_eq!((f.who, f.other, f.qty), (a, b, 3));
    w.audit().unwrap();
}

#[test]
fn testers_and_residents_raise_no_rate_signals() {
    let mut w = world();
    let p = player(&mut w, 16);
    w.mark_tester(p);
    let r = w.add_character(Kind::Resident, 17, KNIGHT);
    w.set_online(r, true);
    for _ in 0..TICK_HZ * 700 {
        w.step();
    }
    w.chars[p as usize].kills += 1_000_000;
    w.chars[r as usize].kills += 1_000_000;
    w.watch_report("");
    assert!(w.watch.flags.is_empty(), "{:?}", w.watch.flags);
    // A player who is neither is judged.
    let q = player(&mut w, 18);
    for _ in 0..TICK_HZ * 700 {
        w.step();
    }
    w.chars[q as usize].kills += 1_000_000;
    w.watch_report("");
    assert_eq!(signals(&w, Signal::KillRate), 1);
}
