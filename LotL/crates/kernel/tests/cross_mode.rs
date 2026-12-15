//! Cross-mode trading (S47, 2026-12-15). Austin's directives of 2026-12-15: "Preserve
//! unrestricted cross-mode trading and shared economic access", "Add cross-mode transaction
//! regression tests" and "Treat the absence of economic segregation as intentional, not a
//! defect" (FINDINGS 11). Every way value moves between players is tested here between a
//! Permadeath and a Softcore character: the Market both ways (a fill at the resting price, a
//! partial fill, an abort), a direct trade of gear and coins, an account's bank, vault and
//! Market offers moving between its characters of the two modes, and the Shop. Each checks
//! that gold is conserved to the coin, the Market tax is burned (and is the same whoever
//! sells), escrow is taken and given back exactly, and nothing is duplicated.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear};
use lw_kernel::town;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn world() -> World {
    World::new(WorldConfig::for_seats(5, 16), Arc::new(Content::shipped()))
}

/// A player in Pocket Dim, `dx` tiles east of its centre, with an empty pack.
fn player(w: &mut World, seed: u64, soft: bool, dx: i32) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    let c = &mut w.chars[id as usize];
    c.pos = V2 { x: w.town.x + tiles(dx), y: w.town.y };
    c.soft = soft;
    c.pack = [0; item::PACK_SLOTS];
    id
}

/// Bank gold through the ledger, as a sale or a reward would.
fn fund(w: &mut World, id: u32, gold: i64) {
    w.chars[id as usize].bank += gold;
    w.ledger.gold_minted += gold;
}

/// All the gold a character owns: bank, carried coins, and what its Market offers hold.
fn wealth(w: &World, id: u32) -> i64 {
    w.chars[id as usize].purse() + w.exchange.offers[id as usize].iter().map(|o| o.held_gold()).sum::<i64>()
}

/// Every copy of `g` anywhere a player can own it: worn, carried, banked, held by an offer.
fn copies(w: &World, g: Gear) -> u32 {
    let plain = town::plain(g);
    let held = |list: &[Gear]| list.iter().filter(|&&x| x == g).count() as u32;
    w.chars.iter().map(|c| held(&c.pack) + held(&c.equip)).sum::<u32>()
        + w.vaults.iter().map(|v| held(v)).sum::<u32>()
        + w.exchange.offers.iter().flatten().filter(|o| o.code == plain).map(|o| o.held_items()).sum::<u32>()
}

fn step(w: &mut World, id: u32, cmd: Command) {
    w.command(id, cmd);
    w.step();
}

fn sound(w: &World) {
    w.audit().expect("gold and goods match the ledger");
    w.exchange.check().expect("the order books are consistent");
}

/// The Market both ways. A Permadeath seller and a Softcore buyer, then the other way round:
/// the trade is at the resting offer's price, the buyer's change comes back, the seller gets
/// the price less the tax, the tax is burned (the same whichever mode sells), the item exists
/// once, and the trade record names both.
#[test]
fn the_market_trades_between_permadeath_and_softcore_both_ways() {
    for seller_soft in [false, true] {
        let mut w = world();
        let seller = player(&mut w, 11, seller_soft, 0);
        let buyer = player(&mut w, 12, !seller_soft, 1);
        assert_ne!(w.permadeath(seller), w.permadeath(buyer), "one of each mode");
        let sword = item::weapon(KNIGHT, 3);
        w.chars[seller as usize].pack[0] = sword;
        fund(&mut w, buyer, 100_000);
        let (s0, b0, burned0) = (wealth(&w, seller), wealth(&w, buyer), w.ledger.gold_burned);
        step(&mut w, seller, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price: 50_000 });
        assert!(!w.chars[seller as usize].pack.contains(&sword), "the sword is in escrow");
        assert_eq!(copies(&w, sword), 1);
        step(&mut w, buyer, Command::Offer { slot: 0, code: sword, buy: true, qty: 1, price: 60_000 });
        let tax = town::tax(50_000, 1);
        assert!(tax > 0);
        assert_eq!(w.ledger.gold_burned - burned0, tax, "the tax, and only the tax, is burned");
        let t = *w.exchange.trades.last().expect("the trade is recorded");
        assert_eq!((t.buyer, t.seller, t.qty, t.price, t.tax), (buyer, seller, 1, 50_000, tax), "at the resting offer's price");
        for id in [seller, buyer] {
            step(&mut w, id, Command::Collect { slot: 0 });
        }
        assert_eq!(wealth(&w, buyer), b0 - 50_000, "the buyer paid the price; the change came back");
        assert_eq!(wealth(&w, seller), s0 + 50_000 - tax, "the seller got the price less the tax");
        assert!(w.exchange.offers[buyer as usize][0].code == 0 && w.exchange.offers[seller as usize][0].code == 0, "both slots are empty once collected");
        assert!(w.chars[buyer as usize].pack.contains(&sword));
        assert_eq!(copies(&w, sword), 1, "one sword, no copy");
        sound(&w);
    }
}

/// A resting buy offer from one mode partly filled by the other, then aborted: the fill is
/// at the bid, the unfilled part's escrow comes back to the coin, and nothing is left behind.
#[test]
fn a_partly_filled_cross_mode_bid_returns_its_escrow_when_aborted() {
    let mut w = world();
    let (p, s) = (player(&mut w, 21, false, 0), player(&mut w, 22, true, 1));
    let bow = item::weapon(ARCHER, 4);
    fund(&mut w, p, 500_000);
    w.chars[s as usize].pack[0] = bow;
    let (p0, s0) = (wealth(&w, p), wealth(&w, s));
    step(&mut w, p, Command::Offer { slot: 3, code: bow, buy: true, qty: 2, price: 70_000 });
    assert_eq!(w.chars[p as usize].purse(), p0 - 140_000, "escrow for two");
    step(&mut w, s, Command::Offer { slot: 5, code: bow, buy: false, qty: 1, price: 40_000 });
    let tax = town::tax(70_000, 1);
    assert_eq!(w.exchange.offers[p as usize][3].done, 1, "one filled");
    assert_eq!(w.exchange.trades.last().map(|t| t.price), Some(70_000), "at the bid that rested first");
    step(&mut w, p, Command::AbortOffer { slot: 3 });
    for (id, slot) in [(p, 3), (s, 5)] {
        step(&mut w, id, Command::Collect { slot });
    }
    assert_eq!(wealth(&w, p), p0 - 70_000, "one bought, the other's escrow back to the coin");
    assert_eq!(wealth(&w, s), s0 + 70_000 - tax);
    assert_eq!(w.exchange.offers[p as usize].iter().map(|o| o.held_gold()).sum::<i64>(), 0, "nothing held back");
    assert!(w.chars[p as usize].pack.contains(&bow));
    assert_eq!(copies(&w, bow), 1);
    sound(&w);
}

/// A direct trade (barter) between the modes, with gear both ways and a stack of coins from
/// the Permadeath side: everything swaps at once, the coins join the other's purse, nothing
/// is minted, burned or doubled.
#[test]
fn a_direct_trade_of_gear_and_coins_crosses_modes() {
    let mut w = world();
    let (p, s) = (player(&mut w, 31, false, 0), player(&mut w, 32, true, 1));
    let (sword, staff) = (item::weapon(KNIGHT, 5), item::weapon(WIZARD, 6));
    w.chars[p as usize].pack[0] = sword;
    w.chars[p as usize].pack[1] = item::coins(25_000);
    w.ledger.gold_minted += 25_000;
    w.chars[s as usize].pack[0] = staff;
    let total = wealth(&w, p) + wealth(&w, s);
    let (minted, burned) = (w.ledger.gold_minted, w.ledger.gold_burned);
    for (x, y) in [(p, s), (s, p)] {
        step(&mut w, x, Command::BarterAsk { target: y });
    }
    step(&mut w, p, Command::BarterOffer { pack: 0 });
    step(&mut w, p, Command::BarterOffer { pack: 1 });
    step(&mut w, s, Command::BarterOffer { pack: 0 });
    let rev = w.barter_of(p).expect("the trade is open across modes").offer_rev;
    for id in [p, s] {
        step(&mut w, id, Command::BarterAccept { rev });
    }
    assert!(w.chars[s as usize].pack.contains(&sword) && w.chars[p as usize].pack.contains(&staff), "the gear swapped");
    assert_eq!(wealth(&w, s), 25_000, "the coins reached the Softcore side");
    assert_eq!(wealth(&w, p), 0);
    assert_eq!(wealth(&w, p) + wealth(&w, s), total);
    assert_eq!((w.ledger.gold_minted, w.ledger.gold_burned), (minted, burned), "a direct trade mints and burns nothing");
    assert_eq!((copies(&w, sword), copies(&w, staff)), (1, 1));
    sound(&w);
}

/// One account's characters of both modes share its bank, vault and Market offers: the purse
/// moves from the Permadeath character to the Softcore one when it plays, and back. A sale
/// resting for the Permadeath character fills, for a third player, while the Softcore one
/// holds it; the takings follow the purse back. Nothing is lost or doubled on the way.
#[test]
fn an_accounts_bank_and_offers_move_between_its_characters_of_both_modes() {
    let mut w = world();
    let (p, s, other) = (player(&mut w, 41, false, 0), player(&mut w, 42, true, 1), player(&mut w, 43, true, 2));
    let (ring, sword) = (item::ring(HP as u8, 3), item::weapon(KNIGHT, 4));
    fund(&mut w, p, 300_000);
    w.chars[p as usize].pack[0] = item::coins(7_000);
    w.ledger.gold_minted += 7_000;
    w.vaults[p as usize][0] = ring;
    w.chars[p as usize].pack[1] = sword;
    step(&mut w, p, Command::Offer { slot: 2, code: sword, buy: false, qty: 1, price: 90_000 });
    let account = wealth(&w, p) + wealth(&w, s);
    // The Softcore character plays: the account's purse, bank and offers come with it.
    w.move_purse(p, s);
    assert_eq!((wealth(&w, p), wealth(&w, s)), (0, account), "all the gold moved, carried coins too");
    assert!(w.vaults[s as usize].contains(&ring) && !w.vaults[p as usize].contains(&ring), "the vault moved");
    let slot_of = |w: &World, id: u32| w.exchange.offers[id as usize].iter().position(|o| o.code == sword);
    assert!(slot_of(&w, s).is_some() && slot_of(&w, p).is_none(), "the Market offer moved (into the first free slot)");
    // A buyer fills it while the Softcore character holds it.
    fund(&mut w, other, 100_000);
    step(&mut w, other, Command::Offer { slot: 0, code: sword, buy: true, qty: 1, price: 95_000 });
    let tax = town::tax(90_000, 1);
    assert_eq!(wealth(&w, s), account + 90_000 - tax);
    // And back to the Permadeath character.
    w.move_purse(s, p);
    assert_eq!((wealth(&w, s), wealth(&w, p)), (0, account + 90_000 - tax), "the takings followed the purse");
    let slot = slot_of(&w, p).expect("the filled offer came back with the purse") as u8;
    step(&mut w, p, Command::Collect { slot });
    assert_eq!(wealth(&w, p), account + 90_000 - tax);
    assert!(w.vaults[p as usize].contains(&ring));
    assert_eq!((copies(&w, ring), copies(&w, sword)), (1, 1));
    sound(&w);
}

/// The Shop asks both modes the same price, burns it the same way and sells the same thing.
#[test]
fn the_shop_is_the_same_for_both_modes() {
    let mut w = world();
    let (p, s) = (player(&mut w, 51, false, 0), player(&mut w, 52, true, 1));
    let sword = item::weapon(KNIGHT, 3);
    let cost = town::shop_cost(sword, &w.content.dungeons).expect("the Shop sells a T3 sword");
    for id in [p, s] {
        fund(&mut w, id, 1_000_000);
        let (before, burned) = (wealth(&w, id), w.ledger.gold_burned);
        step(&mut w, id, Command::ShopBuy { code: sword, qty: 1 });
        assert_eq!(before - wealth(&w, id), cost, "mode {} pays the price", w.chars[id as usize].soft);
        assert_eq!(w.ledger.gold_burned - burned, cost, "and it is burned");
        assert!(w.chars[id as usize].pack.iter().any(|&g| item::def_id(g) == item::def_id(sword)));
    }
    sound(&w);
}

/// Tax and price do not depend on mode anywhere: the same sale in a Permadeath-only world and
/// a Softcore-only world leaves the same books.
#[test]
fn the_same_sale_leaves_the_same_books_in_either_mode() {
    let books = |soft: bool| {
        let mut w = world();
        let (a, b) = (player(&mut w, 61, soft, 0), player(&mut w, 62, soft, 1));
        let sword = item::weapon(KNIGHT, 3);
        w.chars[a as usize].pack[0] = sword;
        fund(&mut w, b, 200_000);
        step(&mut w, a, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price: 123_456 });
        step(&mut w, b, Command::Offer { slot: 0, code: sword, buy: true, qty: 1, price: 123_456 });
        sound(&w);
        (w.ledger.gold_burned, wealth(&w, a), wealth(&w, b))
    };
    assert_eq!(books(false), books(true));
}
