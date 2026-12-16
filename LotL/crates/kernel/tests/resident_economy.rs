//! Resident economy corrections (directive P121 §14, approved; register RES rows, 2026-12-16):
//! residents start with no gold, get no daily gold, never buy on the Market or from the Shop,
//! receive no mission/calendar/pass gold, and still sell.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::town;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn world() -> World {
    World::new(WorldConfig::for_seats(5, 16), Arc::new(Content::shipped()))
}

fn resident(w: &mut World, seed: u64) -> u32 {
    let id = w.add_character(Kind::Resident, seed, KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = V2 { x: w.town.x, y: w.town.y };
    id
}

#[test]
fn a_new_resident_starts_with_no_gold() {
    let mut w = world();
    let before = w.ledger.gold_minted;
    let id = resident(&mut w, 1);
    assert_eq!(w.chars[id as usize].purse(), 0);
    assert_eq!(w.ledger.gold_minted, before, "no gold issued for a resident");
    w.audit().unwrap();
}

#[test]
fn residents_get_no_daily_gold() {
    let mut w = world();
    let id = resident(&mut w, 2);
    w.grant_daily(id);
    assert_eq!(w.chars[id as usize].bank, 0);
    // A whole day of uptime gives nothing either.
    let mut w = world();
    let id = resident(&mut w, 3);
    for _ in 0..secs(86_400) + 2 {
        w.step();
    }
    assert_eq!(w.chars[id as usize].bank, 0, "no passive daily grant");
    w.audit().unwrap();
}

#[test]
fn residents_never_buy_but_still_sell() {
    let mut w = world();
    let id = resident(&mut w, 4);
    // Give gold as if earned (through the ledger) so only the rule can stop a purchase.
    w.chars[id as usize].bank += 50_000_000;
    w.ledger.gold_minted += 50_000_000;
    let sword = town::plain(item::weapon(KNIGHT, 3));
    w.command(id, Command::Offer { slot: 0, code: sword, buy: true, qty: 1, price: 1_000 });
    w.step();
    assert!(w.exchange.offers[id as usize].iter().all(|o| o.qty == 0 || !o.buy), "no resident buy offer");
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    w.command(id, Command::ShopBuy { code: item::weapon(KNIGHT, 1), qty: 1 });
    w.step();
    assert!(w.chars[id as usize].pack.iter().all(|&g| g == 0), "no Shop purchase");
    assert_eq!(w.chars[id as usize].bank, 50_000_000, "no gold spent");
    // Selling still works.
    w.chars[id as usize].pack[0] = item::weapon(KNIGHT, 3);
    w.command(id, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price: 50_000 });
    w.step();
    assert!(w.exchange.offers[id as usize].iter().any(|o| o.qty > 0 && !o.buy), "a resident sell offer stands");
    w.audit().unwrap();
}

#[test]
fn residents_get_no_calendar_gold() {
    let mut w = world();
    let id = resident(&mut w, 5);
    w.set_today(10);
    let _ = w.login_day(id);
    assert_eq!(w.chars[id as usize].purse(), 0, "calendar pays residents no gold");
    w.audit().unwrap();
}
