//! ECON-012 (P121 §37): item lifecycle telemetry in `economy.tsv`. Where the players' gear is
//! (carried, bank, Market escrow) and three counters: pack items used up by using them, gear
//! destroyed in loot bags that went unopened, and gear listed with its rarity or enchantments
//! wiped. Logging only: nothing here changes play.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Mods};
use lw_kernel::town;
use lw_kernel::world::{econ, Bag, Command, Kind, World};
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

fn mode(w: &World, id: u32) -> econ::Counts {
    w.econ.by[w.chars[id as usize].soft as usize]
}

#[test]
fn every_line_has_every_column() {
    let w = world();
    let text = w.econ.lines("0\t0\t", w.gear_held(), w.gear_where());
    assert_eq!(text.lines().count(), 3, "two modes and the admin line");
    for line in text.lines() {
        assert_eq!(line.split('\t').count(), 2 + econ::COLUMNS.len(), "{line}");
    }
    // ECON-012's columns, then CD-05's coin columns, each appended after the last.
    assert!(econ::COLUMNS.ends_with(&["held_carried", "held_bank", "held_escrow", "consumed", "destroyed", "normalized", "coin_rolls", "coin_stacks", "coin_gold", "coin_expected"]));
}

#[test]
fn using_up_a_pack_item_counts_and_an_egg_does_not() {
    let mut w = world();
    let id = player(&mut w, 31);
    w.chars[id as usize].pack[0] = item::GOLD_POUCH as item::Gear;
    w.chars[id as usize].pack[1] = item::egg_item(1);
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!(mode(&w, id).consumed, 1, "the pouch was opened");
    w.command(id, Command::UseItem { slot: 1 });
    w.step();
    assert_eq!(w.chars[id as usize].pack[1], 0, "the egg went to the basket");
    assert_eq!(mode(&w, id).consumed, 1, "an egg moved to the basket is not consumed");
    w.audit().unwrap();
}

#[test]
fn a_listing_that_wipes_rarity_is_counted_and_escrow_is_held() {
    let mut w = world();
    let id = player(&mut w, 32);
    let plain = item::weapon(KNIGHT, 2);
    let rare = plain | Mods { rarity: 2, ..Mods::default() }.pack();
    w.chars[id as usize].pack[0] = plain;
    w.chars[id as usize].pack[1] = rare;
    w.step();
    assert_eq!(w.gear_where()[0][0] + w.gear_where()[1][0], w.gear_held()[0] + w.gear_held()[1]);
    let carried = w.gear_where();
    let price = w.guide(town::plain(plain)) * 100;
    w.command(id, Command::Offer { slot: 0, code: plain, buy: false, qty: 1, price });
    w.step();
    assert_eq!(mode(&w, id).normalized, 0, "a plain piece loses nothing");
    w.command(id, Command::Offer { slot: 1, code: rare, buy: false, qty: 1, price });
    w.step();
    assert_eq!(mode(&w, id).normalized, 1, "a Rare piece listed plain");
    let m = w.chars[id as usize].soft as usize;
    let now = w.gear_where();
    assert_eq!(now[m][2], 2, "both pieces held by the Market");
    assert_eq!(now[m][0] + 2, carried[m][0], "and gone from the pack");
    w.audit().unwrap();
}

#[test]
fn gear_in_a_bag_that_expires_is_destroyed() {
    let mut w = world();
    let id = player(&mut w, 33);
    let mut items = [0; item::BAG_SLOTS];
    (items[0], items[1], items[2]) = (item::weapon(KNIGHT, 3), item::armor(KNIGHT, 3), item::potion_drop(3, 7));
    let pos = w.chars[id as usize].pos;
    w.bags.push(Bag { pos: V2 { x: pos.x + tiles(20), y: pos.y }, items, owner: id, expires: w.tick + 2, tags: Default::default(), waiting: 0 });
    for _ in 0..secs(3) {
        w.step();
    }
    assert!(w.bags.iter().all(|b| b.owner != id), "the bag expired");
    assert_eq!(mode(&w, id).destroyed, 2, "two worn pieces, not the potion");
    w.audit().unwrap();
}
