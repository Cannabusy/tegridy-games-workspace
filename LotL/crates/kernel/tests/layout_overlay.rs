//! Layout overlays (EDIT-002) in the live rules: an instance opens with its dungeon's hand
//! edits laid on the generated map, its minions stand at the edited homes, and a pack whose
//! overlay is empty opens exactly the same instance as one without any.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::FX_SHIFT;
use lw_kernel::layout::{Anchor, At, Edit, Overlay};
use lw_kernel::terrain::RUBBLE;
use lw_kernel::world::World;
use std::sync::Arc;

/// Open dungeon `kind` in a fresh world on the same seed: its slot, map tiles, entrance and
/// the homes its monsters stand at.
fn open(content: Content, kind: u8) -> (World, usize) {
    let mut w = World::new(WorldConfig::for_seats(0x1A70, 0), Arc::new(content));
    w.sites.clear();
    let at = w.terrain.realm();
    assert!(w.open_instance(kind, at, 600, 0));
    let slot = w.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    (w, slot)
}

fn print(w: &World, slot: usize) -> (Vec<u8>, Vec<(i32, i32)>) {
    let inst = w.instances[slot];
    let homes = w.monsters[inst.first as usize..(inst.first + inst.count) as usize].iter().map(|m| (m.home.x, m.home.y)).collect();
    (w.terrain.layout_base(slot).unwrap().tiles, homes)
}

#[test]
fn an_instance_opens_with_its_overlay_and_an_empty_one_changes_nothing() {
    let shipped = Content::shipped();
    let kind = shipped.dungeons.iter().position(|d| !d.legendary && !d.event).unwrap() as u8;
    let id = shipped.dungeons[kind as usize].id.clone();
    let with = |edits: Vec<Edit>| {
        let mut c = shipped.clone();
        c.layouts = vec![Overlay { dungeon: id.clone(), edits }];
        c.link().unwrap();
        c
    };
    let (plain, slot) = open(shipped.clone(), kind);
    let (empty, slot_e) = open(with(Vec::new()), kind);
    assert_eq!(slot, slot_e);
    assert_eq!(print(&plain, slot), print(&empty, slot), "an empty overlay opens the very same instance");
    assert_eq!(plain.content.hash, empty.content.hash, "and the pack hashes the same as before");

    let at = |from, x, y| At { from, x, y };
    let dressed = with(vec![Edit::Tile { at: at(Anchor::Entrance, -1, -1), w: 3, h: 3, kind: RUBBLE }, Edit::Spawn { home: 0, at: at(Anchor::Home(1), 0, 0) }]);
    assert_ne!(dressed.hash, shipped.hash);
    let (w, slot) = open(dressed, kind);
    let p = &w.terrain.pockets[slot];
    assert_eq!(w.terrain.tile(p.entrance.x >> FX_SHIFT, p.entrance.y >> FX_SHIFT), RUBBLE);
    let first = w.instances[slot].first as usize;
    assert_eq!(w.monsters[first].home, plain.terrain.pockets[slot].homes[1], "minion 0 stands where the overlay moved its home");
    assert_eq!(w.monsters[first + 1].home, plain.terrain.pockets[slot].homes[1]);
}

/// The live editor (EDIT-004): a layout relaid on an open instance changes its map and its
/// minions' homes at once and bumps the version clients are sent; anyone a new wall covers steps
/// out; one that breaks the dungeon is refused and changes nothing; a
/// saved live layout comes before the pack's when the dungeon next opens.
#[test]
fn a_live_layout_relays_an_open_instance_or_changes_nothing() {
    use lw_kernel::fx::ONE;
    use lw_kernel::terrain::WALL;
    use lw_kernel::world::Kind;
    let shipped = Content::shipped();
    let kind = shipped.dungeons.iter().position(|d| !d.legendary && !d.event).unwrap() as u8;
    let id = shipped.dungeons[kind as usize].id.clone();
    let (mut w, slot) = open(shipped.clone(), kind);
    let (tiles0, homes0) = print(&w, slot);
    let ver0 = w.slot_layout_ver[slot];
    assert!(w.slot_layout[slot].is_none(), "no live layout yet: clients lay the pack's");
    let at = |from, x, y| At { from, x, y };
    let overlay = |edits: Vec<Edit>| Overlay { dungeon: id.clone(), edits };

    // A wall tile the dungeon keeps working without, away from the way through.
    let base = w.terrain.layout_base(slot).unwrap();
    let spare = (1..39).flat_map(|y| (1..39).map(move |x| (x, y))).find(|&(x, y)| {
        base.tiles[(y * 40 + x) as usize] != WALL && overlay(vec![Edit::Tile { at: at(Anchor::Corner, x, y), w: 1, h: 1, kind: WALL }]).apply(&base).is_ok()
    });
    let (sx, sy) = spare.expect("some open tile can be walled");
    let wall = Edit::Tile { at: at(Anchor::Corner, sx, sy), w: 1, h: 1, kind: WALL };
    let (cx, cy) = w.terrain.pockets[slot].corner;
    let centre = lw_kernel::fx::V2::new((cx + sx) * ONE + ONE / 2, (cy + sy) * ONE + ONE / 2);

    // Someone stands there: the wall goes down and they step out to an open tile beside it.
    let c = w.add_character(Kind::Visitor, 7, 0) as usize;
    let ci = c;
    w.chars[ci].pos = centre;
    w.relay_layout(slot, overlay(vec![wall.clone()])).unwrap();
    assert_eq!(w.terrain.tile(cx + sx, cy + sy), WALL);
    let p = w.chars[ci].pos;
    assert!(!lw_kernel::terrain::blocked(w.terrain.at(p)), "stepped out of the wall");
    assert!(((p.x >> FX_SHIFT) - (cx + sx)).abs().max(((p.y >> FX_SHIFT) - (cy + sy)).abs()) <= 2, "to a tile close by");
    w.relay_layout(slot, overlay(Vec::new())).unwrap();
    assert_eq!(print(&w, slot), (tiles0.clone(), homes0.clone()));
    let ver0 = w.slot_layout_ver[slot];

    // A broken dungeon (the entrance walled): refused, nothing changes.
    assert!(w.relay_layout(slot, overlay(vec![Edit::Tile { at: at(Anchor::Entrance, 0, 0), w: 1, h: 1, kind: WALL }])).is_err());
    assert_eq!(print(&w, slot), (tiles0.clone(), homes0.clone()));

    // The minion's home moved too: the minion moves home, the version goes up.
    w.relay_layout(slot, overlay(vec![wall.clone(), Edit::Spawn { home: 0, at: at(Anchor::Home(1), 0, 0) }])).unwrap();
    assert_eq!(w.terrain.tile(cx + sx, cy + sy), WALL);
    let first = w.instances[slot].first as usize;
    assert_eq!(w.monsters[first].home, w.terrain.pockets[slot].homes[1]);
    assert_ne!(w.slot_layout_ver[slot], ver0);
    assert_eq!(w.layout_in(slot).edits.len(), 2);

    // Relaid with nothing: the generated map again.
    w.relay_layout(slot, overlay(Vec::new())).unwrap();
    assert_eq!(print(&w, slot).0, tiles0);

    // A saved live layout comes before the pack's at the next opening of that dungeon.
    let mut fresh = World::new(WorldConfig::for_seats(0x1A70, 0), Arc::new(shipped));
    fresh.sites.clear();
    fresh.layouts = vec![overlay(vec![wall])];
    let at_realm = fresh.terrain.realm();
    assert!(fresh.open_instance(kind, at_realm, 600, 0));
    let s2 = fresh.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    assert!(fresh.slot_layout[s2].is_some(), "clients inside are told the live layout");
    let (fx, fy) = fresh.terrain.pockets[s2].corner;
    assert_eq!(fresh.terrain.tile(fx + sx, fy + sy), WALL, "laid with the live layout");
}
