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
