//! Player-to-player trades in Pocket Dim.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::{tiles, V2};
use lw_kernel::item;
use lw_kernel::world::barter::*;
use lw_kernel::world::{Command, Kind, World};

/// Two players side by side in Pocket Dim, .
fn world() -> (World, u32, u32) {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    let a = w.add_character(Kind::Visitor, 21, KNIGHT);
    let b = w.add_character(Kind::Visitor, 22, ARCHER);
    for (id, dx) in [(a, 0), (b, 1)] {
        w.set_online(id, true);
        w.chars[id as usize].pos = V2 { x: w.town.x + tiles(dx), y: w.town.y };
        w.chars[id as usize].bank += 500;
        w.ledger.gold_minted += 500;
    }
    w.step();
    (w, a, b)
}

fn run(w: &mut World, id: u32, cmd: Command) {
    w.command(id, cmd);
    w.step();
}

fn open(w: &mut World, a: u32, b: u32) {
    run(w, a, Command::BarterAsk { target: b });
    assert!(w.barter_of(a).is_none(), "one ask does not open a trade");
    run(w, b, Command::BarterAsk { target: a });
    assert!(w.barter_of(a).is_some() && w.barter_of(b).is_some(), "asking back opens it");
}

#[test]
fn both_accept_and_everything_changes_hands_at_once() {
    let (mut w, a, b) = world();
    let sword = item::weapon(KNIGHT, 4);
    let bow = item::weapon(ARCHER, 5);
    w.chars[a as usize].pack[3] = sword;
    w.chars[b as usize].pack[7] = bow;
    w.chars[b as usize].pack[8] = item::coins(40);
    w.ledger.gold_minted += 40;
    let banks = (w.chars[a as usize].bank, w.chars[b as usize].bank);
    open(&mut w, a, b);
    let (sword_id, bow_id) = (w.instance_at(a, item::AT_PACK + 3), w.instance_at(b, item::AT_PACK + 7));
    assert!(sword_id != 0 && bow_id != 0);
    run(&mut w, a, Command::BarterOffer { pack: 3 });
    run(&mut w, b, Command::BarterOffer { pack: 8 });
    run(&mut w, b, Command::BarterOffer { pack: 7 });
    let rev = w.barter_of(a).unwrap().offer_rev;
    // An accept for an offer that has since changed does nothing.
    run(&mut w, a, Command::BarterAccept { rev: rev - 1 });
    assert!(!w.barter_of(a).unwrap().sides.iter().any(|s| s.accepted));
    run(&mut w, a, Command::BarterAccept { rev });
    assert!(w.barter_of(a).is_some(), "one accept is not enough");
    run(&mut w, b, Command::BarterAccept { rev });
    assert!(w.barter_of(a).is_none());
    assert_eq!(w.barter_end_of(a), (END_DONE, b));
    assert!(w.chars[a as usize].pack.contains(&bow) && !w.chars[a as usize].pack.contains(&sword));
    assert!(w.chars[b as usize].pack.contains(&sword) && !w.chars[b as usize].pack.contains(&bow));
    assert_eq!((w.chars[a as usize].bank, w.chars[b as usize].bank), banks, "gold is not traded");
    // OPS-08: the trade is on the record for the server's trades.tsv: both sides, each gear
    // copy with its id, stackables (coins here) with none.
    let done = std::mem::take(&mut w.barters_done);
    assert_eq!(done.len(), 1);
    assert_eq!(done[0].who, [a, b]);
    assert_eq!(done[0].gave, [vec![(sword, sword_id)], vec![(item::coins(40), 0), (bow, bow_id)]]);
    w.audit().expect("nothing minted or burned");
}

#[test]
fn a_change_clears_accepts_and_flags_what_was_taken_back() {
    let (mut w, a, b) = world();
    w.chars[a as usize].pack[0] = item::weapon(KNIGHT, 6);
    w.chars[a as usize].pack[1] = item::weapon(KNIGHT, 1);
    open(&mut w, a, b);
    run(&mut w, a, Command::BarterOffer { pack: 0 });
    let rev = w.barter_of(a).unwrap().offer_rev;
    run(&mut w, b, Command::BarterAccept { rev });
    // The good sword swapped for a worse one: b's accept is gone and position 0 is flagged.
    run(&mut w, a, Command::BarterOffer { pack: 0 });
    run(&mut w, a, Command::BarterOffer { pack: 1 });
    let t = *w.barter_of(a).unwrap();
    let side = t.sides[t.side_of(a).unwrap()];
    assert!(!t.sides.iter().any(|s| s.accepted));
    assert_eq!((side.slots[0], side.changed & 1), (1, 1));
    // Moving an offered item out of its pack slot takes it off the offer.
    run(&mut w, a, Command::MoveItem { from: item::AT_PACK + 1, to: item::AT_PACK + 9 });
    let t = *w.barter_of(a).unwrap();
    assert_eq!(t.sides[t.side_of(a).unwrap()].count(), 0);
}

#[test]
fn walking_apart_or_leaving_ends_it() {
    let (mut w, a, b) = world();
    open(&mut w, a, b);
    w.chars[b as usize].pos.x += tiles(4);
    w.step();
    assert!(w.barter_of(a).is_none());
    assert_eq!(w.barter_end_of(a).0, END_FAR);
    w.chars[b as usize].pos = w.chars[a as usize].pos;
    open(&mut w, a, b);
    run(&mut w, b, Command::BarterCancel);
    assert_eq!((w.barter_end_of(a).0, w.barter_end_of(b).0), (END_THEY_CANCELLED, END_YOU_CANCELLED));
    open(&mut w, a, b);
    w.set_online(b, false);
    w.step();
    assert!(w.barter_of(a).is_none());
}

#[test]
fn no_room_means_no_trade() {
    let (mut w, a, b) = world();
    for p in 0..item::PACK_SLOTS {
        w.chars[b as usize].pack[p] = item::weapon(ARCHER, 1);
    }
    w.chars[a as usize].pack[0] = item::weapon(KNIGHT, 2);
    w.chars[a as usize].pack[1] = item::weapon(KNIGHT, 3);
    open(&mut w, a, b);
    run(&mut w, a, Command::BarterOffer { pack: 0 });
    run(&mut w, a, Command::BarterOffer { pack: 1 });
    run(&mut w, b, Command::BarterOffer { pack: 5 });
    let rev = w.barter_of(a).unwrap().offer_rev;
    run(&mut w, a, Command::BarterAccept { rev });
    run(&mut w, b, Command::BarterAccept { rev });
    let t = w.barter_of(a).expect("still open");
    assert!(!t.sides.iter().any(|s| s.accepted));
    assert!(t.note == NOTE_ROOM_0 || t.note == NOTE_ROOM_1);
    assert_eq!(w.chars[a as usize].pack[0], item::weapon(KNIGHT, 2));
}

#[test]
fn residents_and_far_players_cannot_be_asked() {
    let (mut w, a, b) = world();
    let r = w.add_character(Kind::Resident, 30, PRIEST);
    w.set_online(r, true);
    w.chars[r as usize].pos = w.chars[a as usize].pos;
    assert!(w.barter_check(a, r).is_err());
    w.chars[b as usize].pos.x += tiles(40);
    assert!(w.barter_check(a, b).is_err());
}
