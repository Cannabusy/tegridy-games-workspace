//! STAB-005: the Potion of Recall never leads into a place that is gone, full or another
//! instance in the same pocket, and a refused try costs nothing and changes nothing (so
//! retrying is harmless). It works only from Pocket Dim, so it can never be used to leave a
//! fight. The happy path, the realm's own expiry and dying are in `workshop.rs`.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item;
use lw_kernel::tune as tn;
use lw_kernel::world::{Command, Kind};
use std::sync::Arc;

struct Setup {
    h: Harness,
    id: u32,
    potion: item::Gear,
    slot: usize,
}

/// A player standing inside a fresh dungeon instance, with a Potion of Recall.
fn setup() -> Setup {
    let content = Arc::new(Content::shipped());
    let mut h = Harness::new(WorldConfig::for_seats(0x5EC, 4), content.clone(), 0);
    h.world.sites.clear();
    let kind = content.dungeons.iter().position(|d| !d.legendary).unwrap() as u8;
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let id = h.world.add_character(Kind::Visitor, 77, lw_kernel::class::KNIGHT);
    h.world.set_online(id, true);
    let potion = item::def_gear(content.items.by_key("potion-potion-of-recall").unwrap().def);
    h.world.chars[id as usize].pack = [0; item::PACK_SLOTS];
    h.world.chars[id as usize].pack[0] = potion;
    h.world.chars[id as usize].pos = h.world.terrain.pockets[slot].entrance;
    h.world.step();
    Setup { h, id, potion, slot }
}

/// Go home with the recall key (which marks where they stood) and stay in Pocket Dim.
fn go_home(s: &mut Setup) {
    s.h.world.command(s.id, Command::Recall);
    s.h.world.step();
    assert!(s.h.world.in_town(s.h.world.chars[s.id as usize].pos));
}

/// Try the potion `n` times: each refused try must leave everything as it was.
fn refused(s: &mut Setup, n: usize, why: &str) {
    let before = (s.h.world.chars[s.id as usize].pos, s.h.world.chars[s.id as usize].pack, s.h.world.chars[s.id as usize].recall_tag);
    for _ in 0..n {
        assert!(!s.h.world.can_recall(s.id), "{why}");
        s.h.world.command(s.id, Command::UseItem { slot: 0 });
        s.h.world.step();
        let c = &s.h.world.chars[s.id as usize];
        assert_eq!((c.pos, c.pack, c.recall_tag), before, "{why}: a refused try changes nothing");
    }
    assert_eq!(s.h.world.chars[s.id as usize].pack[0], s.potion, "{why}: the potion is kept");
}

#[test]
fn a_recall_into_a_full_dungeon_is_refused_until_there_is_room() {
    let mut s = setup();
    go_home(&mut s);
    assert!(s.h.world.can_recall(s.id), "room at first");
    // Someone else is inside, and the cap is one.
    let other = s.h.world.add_character(Kind::Visitor, 78, lw_kernel::class::KNIGHT);
    s.h.world.set_online(other, true);
    s.h.world.chars[other as usize].pos = s.h.world.terrain.pockets[s.slot].entrance;
    s.h.world.tune.set(tn::DUNGEON_CAP, 1);
    s.h.world.step();
    refused(&mut s, 10, "full");
    s.h.world.set_online(other, false);
    s.h.world.step();
    assert!(s.h.world.can_recall(s.id), "room again");
    s.h.world.command(s.id, Command::UseItem { slot: 0 });
    s.h.world.step();
    assert_eq!(s.h.world.terrain.pocket_at(s.h.world.chars[s.id as usize].pos), Some(s.slot));
    assert_eq!(s.h.world.chars[s.id as usize].pack[0], 0, "one potion, one trip");
}

#[test]
fn a_recall_into_a_closed_or_reused_instance_is_refused() {
    let mut s = setup();
    go_home(&mut s);
    let kind = s.h.world.instances[s.slot].dungeon;
    // Its time runs out: it closes.
    s.h.world.instances[s.slot].close_at = s.h.world.tick + 1;
    for _ in 0..secs(2) {
        s.h.world.step();
    }
    assert!(!s.h.world.instances[s.slot].open);
    refused(&mut s, 5, "closed");
    // The same pocket opens again for another run: a new place, not the one it left.
    let at = s.h.world.terrain.realm();
    let mut reopened = false;
    for _ in 0..s.h.world.instances.len() {
        assert!(s.h.world.open_instance(kind, at, 3600, 0));
        if s.h.world.instances[s.slot].open {
            reopened = true;
            break;
        }
    }
    assert!(reopened, "the slot was used again");
    s.h.world.step();
    refused(&mut s, 5, "another instance in the same pocket");
}

#[test]
fn a_recall_into_a_full_realm_is_refused() {
    let mut s = setup();
    // Out in the realm this time, then home.
    let out = V2::new(s.h.world.terrain.realm().x - tiles(8), s.h.world.terrain.realm().y);
    s.h.world.chars[s.id as usize].pos = out;
    s.h.world.step();
    go_home(&mut s);
    assert!(s.h.world.can_recall(s.id));
    let k = s.h.world.terrain.realm_of(out).unwrap();
    // Someone else is out there, and the cap is what is there now.
    let other = s.h.world.add_character(Kind::Visitor, 79, lw_kernel::class::KNIGHT);
    s.h.world.set_online(other, true);
    s.h.world.chars[other as usize].pos = out;
    let pop = s.h.world.realm_population(k);
    assert!(pop >= 1);
    s.h.world.tune.set(tn::REALM_CAP, pop as i32);
    s.h.world.step();
    refused(&mut s, 5, "full realm");
}

#[test]
fn a_recall_cannot_be_used_to_leave_a_fight() {
    let mut s = setup();
    go_home(&mut s);
    // Back inside (by the potion), the potion is used up; another one does nothing there.
    s.h.world.command(s.id, Command::UseItem { slot: 0 });
    s.h.world.step();
    assert_eq!(s.h.world.terrain.pocket_at(s.h.world.chars[s.id as usize].pos), Some(s.slot));
    s.h.world.chars[s.id as usize].pack[0] = s.potion;
    let before = s.h.world.chars[s.id as usize].pos;
    for _ in 0..5 {
        s.h.world.command(s.id, Command::UseItem { slot: 0 });
        s.h.world.step();
    }
    assert_eq!(s.h.world.chars[s.id as usize].pack[0], s.potion, "kept");
    assert_eq!(s.h.world.terrain.pocket_at(s.h.world.chars[s.id as usize].pos), Some(s.slot), "still inside");
    let _ = before;
}
