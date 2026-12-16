//! DR-02 (Austin's decision response 2026-12-16, migration plan in
//! docs/market-normalization-review.md §4): the Market keeps a listed piece's rarity behind
//! `--market-rarity` (off), each rarity of a design in its own book; enchantments are still
//! wiped. Off, everything is as live. Offers saved with a rarity read back with it whatever the
//! switch says, so turning it off never turns a Rare listing into a Common one.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::exchange::{offer_parse, offer_text, Offer};
use lw_kernel::fx::*;
use lw_kernel::item::{self, Ench, Mods};
use lw_kernel::progression::EconConfig;
use lw_kernel::town;
use lw_kernel::world::{econ, Command, Kind, World};
use std::sync::Arc;

fn world(rarity: bool) -> World {
    let mut w = World::new(WorldConfig::for_seats(7, 16), Arc::new(Content::shipped()));
    w.econ_cfg.market_rarity = rarity;
    w
}

fn player(w: &mut World, seed: u64) -> u32 {
    let id = w.add_character(Kind::Visitor, seed, KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = V2 { x: w.town.x, y: w.town.y };
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    w.chars[id as usize].bank = 10_000_000_000;
    w.ledger.gold_minted += 10_000_000_000;
    id
}

fn sword() -> item::Gear {
    item::weapon(KNIGHT, 2)
}

fn at(rarity: u8) -> item::Gear {
    sword() | Mods { rarity, ..Mods::default() }.pack()
}

fn mode(w: &World, id: u32) -> econ::Counts {
    w.econ.by[w.chars[id as usize].soft as usize]
}

/// Everything in a character's pack that is the sword design.
fn swords(w: &World, id: u32) -> Vec<item::Gear> {
    w.chars[id as usize].pack.iter().copied().filter(|&g| g != 0 && town::plain(g) == sword()).collect()
}

#[test]
fn the_switch_parses_is_off_by_default_and_reaches_the_client() {
    assert!(!EconConfig::LIVE.market_rarity && !EconConfig::B_CAT.market_rarity);
    assert!(!EconConfig::from_args(&[]).market_rarity);
    let on = EconConfig::from_args(&["--market-rarity".into()]);
    assert!(on.market_rarity && !on.is_live());
    assert!(EconConfig::from_craft_bits(on.craft_bits()).market_rarity, "the client learns it on joining");
    assert!(on.describe().contains("rarity"));
}

#[test]
fn listing_keeps_rarity_and_wipes_enchantments_only() {
    let mut m = Mods { rarity: 3, ..Mods::default() };
    m.ench[0] = Ench { kind: 1, grade: 2 };
    let enchanted = sword() | m.pack();
    assert_ne!(item::item(enchanted).unwrap().mods.ench[0].kind, 0, "the test piece is enchanted");
    let l = town::listing(enchanted);
    assert_eq!(l, at(3), "Legendary kept, enchantment gone");
    assert_eq!(town::listing_rarity(l), 3);
    assert_eq!(town::plain(l), sword(), "plain still wipes rarity");
    assert_eq!(town::listing(sword()), sword(), "a Common listing is the plain code: every saved offer reads the same");
    // Things that are not worn gear list exactly as before.
    for code in [town::stackable(0), town::egg_code(2)] {
        assert_eq!(town::listing(code), town::plain(code));
    }
    for r in 0..=4 {
        assert_eq!(town::listing_rarity(town::listing(at(r))), r);
        assert!(town::tradeable(town::listing(at(r))));
    }
}

/// Off: a Rare piece is listed plain and sold as a Common one, exactly as live.
#[test]
fn off_the_market_lists_plain_as_live() {
    let mut w = world(false);
    let (seller, buyer) = (player(&mut w, 1), player(&mut w, 2));
    w.chars[seller as usize].pack[0] = at(2);
    w.command(seller, Command::Offer { slot: 0, code: at(2), buy: false, qty: 1, price: 1_000 });
    w.step();
    assert_eq!(w.exchange.offers[seller as usize][0].code, sword());
    assert_eq!(mode(&w, seller).normalized, 1, "the rarity was wiped");
    w.command(buyer, Command::Offer { slot: 0, code: sword(), buy: true, qty: 1, price: 1_000 });
    w.step();
    w.command(buyer, Command::Collect { slot: 0 });
    w.step();
    assert_eq!(swords(&w, buyer), vec![sword()], "the buyer gets a Common piece");
    w.audit().unwrap();
}

/// On: one book per rarity. A Common bid never fills a Rare ask, a Rare bid does, and the buyer
/// collects a Rare piece with no enchantments.
#[test]
fn on_each_rarity_has_its_own_book() {
    let mut w = world(true);
    let (seller, buyer) = (player(&mut w, 3), player(&mut w, 4));
    let mut m = Mods { rarity: 2, ..Mods::default() };
    m.ench[0] = Ench { kind: 1, grade: 1 };
    let enchanted_rare = sword() | m.pack();
    w.chars[seller as usize].pack[0] = enchanted_rare;
    w.chars[seller as usize].pack[1] = sword();
    w.command(seller, Command::Offer { slot: 0, code: enchanted_rare, buy: false, qty: 1, price: 5_000 });
    w.command(seller, Command::Offer { slot: 1, code: sword(), buy: false, qty: 1, price: 1_000 });
    w.step();
    assert_eq!(w.exchange.offers[seller as usize][0].code, at(2), "listed Rare, enchantment wiped");
    assert_eq!(w.exchange.offers[seller as usize][1].code, sword(), "a Common piece lists as before");
    assert_eq!(mode(&w, seller).normalized, 1, "only the enchantment counts as wiped");
    assert!(swords(&w, seller).is_empty(), "both escrowed");
    // A Common bid far above the Rare ask buys the Common piece, not the Rare one.
    w.command(buyer, Command::Offer { slot: 0, code: sword(), buy: true, qty: 2, price: 9_000 });
    w.step();
    assert_eq!(w.exchange.offers[buyer as usize][0].done, 1, "only the Common book filled");
    assert_eq!(w.exchange.offers[seller as usize][0].done, 0, "the Rare ask is untouched");
    w.command(buyer, Command::AbortOffer { slot: 0 });
    w.command(buyer, Command::Offer { slot: 1, code: at(2), buy: true, qty: 1, price: 5_000 });
    w.step();
    w.command(buyer, Command::Collect { slot: 0 });
    w.command(buyer, Command::Collect { slot: 1 });
    w.step();
    let mut got = swords(&w, buyer);
    got.sort_unstable();
    assert_eq!(got, vec![sword(), at(2)], "a Common and a plain Rare piece");
    assert_eq!(w.exchange.quote(at(2)).last, 5_000);
    w.audit().unwrap();
}

/// On: the server lists the rarity of the pieces it takes. A client that claims a rarity it does
/// not hold is refused and keeps its piece; a sale never takes a piece of another rarity.
#[test]
fn on_a_client_cannot_list_a_rarity_it_did_not_escrow() {
    let mut w = world(true);
    let seller = player(&mut w, 5);
    w.chars[seller as usize].pack[0] = at(2);
    w.command(seller, Command::Offer { slot: 0, code: at(4), buy: false, qty: 1, price: 1 });
    w.step();
    assert_eq!(w.exchange.offers[seller as usize][0].code, 0, "no Divine offer from a Rare piece");
    assert_eq!(swords(&w, seller), vec![at(2)], "the piece stays");
    w.command(seller, Command::Offer { slot: 0, code: sword(), buy: false, qty: 1, price: 1 });
    w.step();
    assert_eq!(w.exchange.offers[seller as usize][0].code, 0, "nor a Common one");
    assert_eq!(swords(&w, seller), vec![at(2)]);
    w.audit().unwrap();
}

/// The rollback path: an offer saved with its rarity while the switch was on reads back with it
/// in a world where the switch is off, still fills in its own book, and pays out a Rare piece.
#[test]
fn a_rare_offer_reads_back_rare_with_the_switch_off() {
    let mut on = world(true);
    let seller = player(&mut on, 6);
    on.chars[seller as usize].pack[0] = at(2);
    on.command(seller, Command::Offer { slot: 3, code: at(2), buy: false, qty: 1, price: 7_000 });
    on.step();
    let saved: Vec<(usize, Offer)> = on.exchange.offers[seller as usize].iter().enumerate().filter(|(_, o)| o.code != 0).map(|(s, o)| (s, offer_parse(&offer_text(o)).unwrap())).collect();
    assert_eq!(saved.iter().map(|(s, o)| (*s, o.code)).collect::<Vec<_>>(), vec![(3, at(2))], "saved Rare");

    let mut off = world(false);
    let (seller2, buyer) = (player(&mut off, 6), player(&mut off, 7));
    off.restore_trade(seller2, &[], &saved);
    off.step();
    assert_eq!(off.exchange.offers[seller2 as usize][3].code, at(2), "still Rare");
    // A plain bid does not take it; a Rare one does (the client sends the code it saw).
    off.command(buyer, Command::Offer { slot: 0, code: sword(), buy: true, qty: 1, price: 9_000 });
    off.step();
    assert_eq!(off.exchange.offers[seller2 as usize][3].done, 0);
    off.command(buyer, Command::Quote { code: at(2) });
    off.command(buyer, Command::AbortOffer { slot: 0 });
    off.step();
    // Off, a buy offer is keyed plain: a Rare listing left over from an "on" period can still
    // be collected by its seller, unfilled.
    off.command(seller2, Command::AbortOffer { slot: 3 });
    off.step();
    off.command(seller2, Command::Collect { slot: 3 });
    off.step();
    assert_eq!(swords(&off, seller2), vec![at(2)], "the seller gets the Rare piece back");
    off.audit().unwrap();

    // With no free slot to go back to, the offer is paid out to its owner, rarity kept.
    let mut full = world(false);
    let s3 = player(&mut full, 8);
    full.chars[s3 as usize].pack[0] = sword();
    for k in 0..town::OFFER_SLOTS {
        full.chars[s3 as usize].pack[0] = sword();
        full.command(s3, Command::Offer { slot: k as u8, code: sword(), buy: false, qty: 1, price: 1_000 + k as i64 });
        full.step();
    }
    assert!(full.exchange.offers[s3 as usize].iter().all(|o| o.code != 0), "every slot taken");
    full.restore_trade(s3, &[], &saved);
    full.step();
    let v = &full.vaults[s3 as usize];
    assert!(v.contains(&at(2)), "paid out Rare into the bank");
    full.audit().unwrap();
}

/// Stream A's change C: instance ids. A listed Rare piece's id is retired at escrow; collecting
/// it makes exactly one new id, also when the buyer collects twice in one tick; with a full
/// pack the goods stay in the offer and no id is made.
#[test]
fn instance_ids_retire_at_escrow_and_one_is_made_at_collect() {
    let mut w = world(true);
    let (seller, buyer) = (player(&mut w, 9), player(&mut w, 10));
    w.chars[seller as usize].pack[0] = at(2);
    w.step();
    let listed_id = w.instances_of(seller).0[item::EQUIP_SLOTS];
    assert_ne!(listed_id, 0, "the piece has an id");
    w.command(seller, Command::Offer { slot: 0, code: at(2), buy: false, qty: 1, price: 2_000 });
    w.step();
    assert!(!w.holds_instance(listed_id), "retired at escrow");
    // The buyer's pack is full: the goods wait in the offer.
    for k in 0..item::PACK_SLOTS {
        w.chars[buyer as usize].pack[k] = item::weapon(KNIGHT, 0);
    }
    w.step();
    w.command(buyer, Command::Offer { slot: 0, code: at(2), buy: true, qty: 1, price: 2_000 });
    w.step();
    w.command(buyer, Command::Collect { slot: 0 });
    w.step();
    assert_eq!(w.exchange.offers[buyer as usize][0].items, 1, "no room: still in the offer");
    assert!(swords(&w, buyer).is_empty());
    let before = w.inst.minted;
    w.chars[buyer as usize].pack[5] = 0;
    w.step();
    // Two collects in the same tick: one piece, one new id.
    w.command(buyer, Command::Collect { slot: 0 });
    w.command(buyer, Command::Collect { slot: 0 });
    w.step();
    assert_eq!(swords(&w, buyer), vec![at(2)]);
    assert_eq!(w.inst.minted - before, 1, "exactly one id made");
    let new_id = w.instances_of(buyer).0[item::EQUIP_SLOTS + 5];
    assert!(new_id != 0 && new_id != listed_id);
    w.check_instances().unwrap();
    // The buyer goes offline and comes back: the same id.
    w.set_online(buyer, false);
    w.step();
    w.set_online(buyer, true);
    w.step();
    assert_eq!(w.instances_of(buyer).0[item::EQUIP_SLOTS + 5], new_id);
    w.audit().unwrap();
}

/// Residents list in their pieces' own rarity book under the switch (the price they ask was
/// already their rarity's guide), and plain without it.
#[test]
fn residents_list_by_rarity_only_with_the_switch() {
    for on in [false, true] {
        let mut w = world(on);
        let r = w.add_character(Kind::Resident, 77, KNIGHT);
        w.set_online(r, true);
        w.chars[r as usize].pos = V2 { x: w.town.x, y: w.town.y };
        w.chars[r as usize].pack = [0; item::PACK_SLOTS];
        w.chars[r as usize].pack[0] = at(3);
        w.command(r, Command::Offer { slot: 0, code: at(3), buy: false, qty: 1, price: w.guide(at(3)) });
        w.step();
        let code = w.exchange.offers[r as usize][0].code;
        assert_eq!(code, if on { at(3) } else { sword() });
        w.audit().unwrap();
    }
}

/// REV-046: a player cannot trade with themselves (or another character of their account), so
/// nobody moves a guide by wash trading; a thing with no buy limit keeps none after a buy.
#[test]
fn no_self_trades_and_no_limit_stays_no_limit() {
    let mut w = world(true);
    let (me, alt, other) = (player(&mut w, 11), player(&mut w, 12), player(&mut w, 13));
    w.chars[me as usize].pack[0] = at(2);
    w.command(me, Command::Offer { slot: 0, code: at(2), buy: false, qty: 1, price: 5_000 });
    w.step();
    let guide = w.guide(at(2));
    w.command(me, Command::Offer { slot: 1, code: at(2), buy: true, qty: 1, price: 4_900 * 2 });
    w.step();
    assert_eq!(w.exchange.offers[me as usize][1].done, 0, "own listing not bought");
    w.move_purse(me, alt);
    w.step();
    let slot = w.exchange.offers[alt as usize].iter().position(|o| o.code == at(2) && !o.buy);
    assert!(slot.is_some(), "the listing moved with the purse");
    w.command(me, Command::Offer { slot: 2, code: at(2), buy: true, qty: 1, price: 9_800 });
    w.step();
    assert!(w.exchange.offers[me as usize].iter().all(|o| o.done == 0), "nor by the account's other character");
    assert_eq!((w.guide(at(2)), w.exchange.quote(at(2)).volume), (guide, 0), "no trade, no guide move");
    w.command(other, Command::Offer { slot: 0, code: at(2), buy: true, qty: 1, price: 5_000 });
    w.step();
    assert_eq!(w.exchange.offers[other as usize][0].done, 1, "anyone else buys it");
    let room = w.exchange.buy_room(other, at(2), w.tick as i64, 1_000_000, u32::MAX);
    assert_eq!(room, u32::MAX, "no limit stays no limit after a buy");
    w.audit().unwrap();
}
