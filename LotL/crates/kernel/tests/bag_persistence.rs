//! D4 (decision response DR-05, DR-10): loot bags saved with their owners, and exactly-once
//! pickup across crashes, restarts, hand-overs, replays and races. The server's half (the
//! save line and the store) is tested in `server/src/game.rs`.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear, AT_BAG, AT_PACK};
use lw_kernel::world::bag_store::{self, SavedBag, RESTORED_MIN_SECS};
use lw_kernel::world::{Bag, Command, Kind, World, PUBLIC};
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

/// A bag at `id`'s feet holding `items`, with any coins in it minted as a dungeon stack is.
fn bag_at_feet(w: &mut World, id: u32, owner: u32, items: &[Gear]) {
    let mut slots = [0; item::BAG_SLOTS];
    slots[..items.len()].copy_from_slice(items);
    let coins: i64 = items.iter().filter_map(|&g| item::coins_of(g)).sum();
    w.ledger.gold_minted += coins;
    w.econ.flow[lw_kernel::world::econ::F_RESTORED] += coins;
    let pos = w.chars[id as usize].pos;
    w.bags.push(Bag { pos, items: slots, owner, expires: w.tick + secs(120), tags: Default::default(), waiting: 0 });
    w.step();
}

/// Every copy of `g` a character holds in the world, plus those in its saved bags.
fn copies_of(w: &World, id: u32, g: Gear) -> usize {
    let c = &w.chars[id as usize];
    c.equip.iter().chain(&c.pack).filter(|&&x| x == g).count() + w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items).filter(|&x| x == g).count()
}

fn check(w: &World) {
    w.audit().unwrap();
    w.check_instances().unwrap();
}

#[test]
fn the_save_field_round_trips_and_rejects_junk() {
    let b = SavedBag { secs: 75, items: [item::weapon(KNIGHT, 3), item::coins(42_000), 0, 0, 0, 0, 0, 0], ids: [0xABC, 0, 0, 0, 0, 0, 0, 0] };
    let text = bag_store::bags_text(&[b, b]);
    assert_eq!(bag_store::parse_bags(&text), vec![b, b]);
    assert!(bag_store::parse_bags("garbage;;12:zz/1").is_empty(), "junk is dropped, never guessed at");
    assert!(bag_store::parse_bags("").is_empty());
}

#[test]
fn a_restart_brings_the_bag_back_once_with_its_coins_and_ids() {
    let mut a = world();
    let id = player(&mut a, 1);
    let sword = item::weapon(KNIGHT, 4);
    bag_at_feet(&mut a, id, id, &[sword, item::coins(30_000)]);
    check(&a);
    let id_in_bag = a.bags[0].tags[0].id;
    assert_ne!(id_in_bag, 0, "the sword in the bag has an instance id");
    let saved = a.saved_bags(id);
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].ids[0], id_in_bag);
    assert!(saved[0].secs > 100 && saved[0].secs <= 120, "it saves the time it has left");

    // The server stops. The next start restores the character offline: the bag waits.
    let mut b = world();
    let id2 = b.add_character(Kind::Visitor, 1, KNIGHT);
    b.restore_bags(id2, &saved);
    b.step();
    check(&b);
    assert_eq!(b.bags.len(), 1);
    assert!(b.bags[0].waiting > 0, "it waits for its owner");
    let supply = b.money_supply();
    assert_eq!(supply, 30_000, "its coins are back in the ledger, once");
    for _ in 0..secs(200) {
        b.step();
    }
    assert_eq!(b.bags.len(), 1, "a waiting bag never runs out while its owner is away");
    // The owner is back: the bag is under them, with at least a minute.
    b.set_online(id2, true);
    b.chars[id2 as usize].pack = [0; item::PACK_SLOTS];
    assert_eq!(b.bags[0].waiting, 0);
    assert!(b.bags[0].expires >= b.tick + secs(RESTORED_MIN_SECS));
    assert_eq!(b.bags_returned, vec![(id2, 1)], "the owner is told where the bag came from");
    b.step();
    assert_eq!(b.bags[0].tags[0].id, id_in_bag, "the copy keeps its id across the restart");
    b.command(id2, Command::MoveItem { from: AT_BAG, to: AT_PACK });
    b.command(id2, Command::MoveItem { from: AT_BAG + 1, to: AT_PACK + 1 });
    b.step();
    assert_eq!(b.chars[id2 as usize].pack[0], sword);
    assert_eq!(b.chars[id2 as usize].pack_coins(), 30_000);
    assert!(b.bags.is_empty(), "an emptied bag goes");
    check(&b);
    assert_eq!(b.money_supply(), 30_000, "picking up mints nothing");
}

#[test]
fn a_crash_after_a_pickup_never_leaves_the_item_in_both_places() {
    let mut w = world();
    let id = player(&mut w, 2);
    let ring = item::ring(0, 3);
    bag_at_feet(&mut w, id, id, &[ring]);
    // The timed save at tick T: pack and bags of the same tick.
    let (pack_t, bags_t) = (w.chars[id as usize].pack, w.saved_bags(id));
    w.command(id, Command::MoveItem { from: AT_BAG, to: AT_PACK });
    w.step();
    let (pack_t2, bags_t2) = (w.chars[id as usize].pack, w.saved_bags(id));
    // Whichever save the crash leaves on disk, a restart has exactly one ring.
    for (pack, bags) in [(pack_t, bags_t), (pack_t2, bags_t2)] {
        let mut r = world();
        let id2 = r.add_character(Kind::Visitor, 2, KNIGHT);
        r.chars[id2 as usize].pack = pack;
        r.restore_bags(id2, &bags);
        r.step();
        assert_eq!(copies_of(&r, id2, ring), 1);
        check(&r);
    }
}

#[test]
fn a_pickup_sent_twice_in_one_tick_moves_one_copy() {
    let mut w = world();
    let id = player(&mut w, 3);
    let sword = item::weapon(KNIGHT, 5);
    bag_at_feet(&mut w, id, id, &[sword]);
    // A replayed or doubled packet: the same pickup into two different pack slots.
    w.command(id, Command::MoveItem { from: AT_BAG, to: AT_PACK });
    w.command(id, Command::MoveItem { from: AT_BAG, to: AT_PACK + 1 });
    w.step();
    assert_eq!(copies_of(&w, id, sword), 1);
    check(&w);
}

#[test]
fn two_players_racing_for_a_public_bag_get_one_copy() {
    let mut w = world();
    let (a, b) = (player(&mut w, 4), player(&mut w, 5));
    let armor = item::armor(KNIGHT, 5);
    bag_at_feet(&mut w, a, PUBLIC, &[armor, item::coins(5_000)]);
    w.chars[b as usize].pos = w.chars[a as usize].pos;
    for who in [a, b] {
        w.command(who, Command::MoveItem { from: AT_BAG, to: AT_PACK });
        w.command(who, Command::MoveItem { from: AT_BAG + 1, to: AT_PACK + 1 });
    }
    w.step();
    let held = |w: &World, c: u32| w.chars[c as usize].pack.iter().filter(|&&x| x == armor).count();
    assert_eq!(held(&w, a) + held(&w, b), 1, "one of them has it");
    assert_eq!(w.chars[a as usize].pack_coins() + w.chars[b as usize].pack_coins(), 5_000, "the coins once");
    assert!(w.saved_bags(a).is_empty() && w.saved_bags(b).is_empty(), "a public bag is nobody's to save");
    check(&w);
}

#[test]
fn a_handover_takes_the_bags_with_it_and_back_without_doubling() {
    let mut w1 = world();
    let id = player(&mut w1, 6);
    let sword = item::weapon(KNIGHT, 6);
    bag_at_feet(&mut w1, id, id, &[sword, item::coins(12_345)]);
    // The hand-over: the save is taken, then the character leaves this world.
    let saved = w1.saved_bags(id);
    w1.set_online(id, false);
    w1.evict(id);
    w1.step();
    assert!(w1.bags.iter().all(|b| b.owner != id), "nothing of it is left to pick up here");
    check(&w1);
    assert_eq!(w1.money_supply(), 0, "its coins left through the ledger");
    // The other world restores it and it plays there.
    let mut w2 = world();
    let id2 = w2.add_character(Kind::Visitor, 6, KNIGHT);
    w2.restore_bags(id2, &saved);
    w2.set_online(id2, true);
    w2.step();
    check(&w2);
    let back = w2.saved_bags(id2);
    w2.set_online(id2, false);
    w2.evict(id2);
    // Back to the first world, into the same seat.
    w1.restore_bags(id, &back);
    w1.set_online(id, true);
    w1.chars[id as usize].pack = [0; item::PACK_SLOTS];
    w1.step();
    assert_eq!(copies_of(&w1, id, sword), 1, "one sword, not two");
    assert_eq!(w1.money_supply(), 12_345);
    check(&w1);
}

#[test]
fn an_id_already_in_play_sends_the_bag_copy_to_quarantine() {
    let mut w = world();
    let id = player(&mut w, 7);
    let sword = item::weapon(KNIGHT, 7);
    bag_at_feet(&mut w, id, id, &[sword]);
    let saved = w.saved_bags(id);
    // A second character arrives with a save that claims the same copy.
    let other = w.add_character(Kind::Visitor, 8, KNIGHT);
    w.restore_instances(other, &[], &[]);
    w.restore_bags(other, &saved);
    w.step();
    assert!(w.bags.iter().all(|b| b.owner != other), "the doubled copy is not in play");
    assert_eq!(w.quarantined(other).len(), 1, "it waits in quarantine for a person to decide");
    check(&w);
}

#[test]
fn a_restored_bag_runs_out_like_any_other_once_its_owner_is_back() {
    let mut w = world();
    let id = player(&mut w, 9);
    w.set_online(id, false);
    let saved = [SavedBag { secs: 5, items: [item::weapon(KNIGHT, 2), 0, 0, 0, 0, 0, 0, 0], ids: [0; 8] }];
    w.restore_bags(id, &saved);
    w.set_online(id, true);
    for _ in 0..secs(RESTORED_MIN_SECS - 2) {
        w.step();
    }
    assert_eq!(w.bags.len(), 1, "at least a minute, though it had five seconds");
    for _ in 0..secs(4) {
        w.step();
    }
    assert!(w.bags.is_empty(), "then it runs out");
    check(&w);
}

#[test]
fn a_realm_closing_burns_the_coins_in_its_bags() {
    let mut w = world();
    let id = player(&mut w, 10);
    w.chars[id as usize].pos = w.terrain.realm_center(0);
    assert_eq!(w.terrain.realm_of(w.chars[id as usize].pos), Some(0));
    bag_at_feet(&mut w, id, PUBLIC, &[item::coins(9_000), item::weapon(KNIGHT, 3)]);
    check(&w);
    w.retire_realm(0);
    assert!(w.bags.is_empty());
    assert_eq!(w.money_supply(), 0, "the coins left through the ledger");
    check(&w);
}
