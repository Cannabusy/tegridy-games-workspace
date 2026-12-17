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
    let n = lw_kernel::dungeon::POCKET;
    let off = lw_kernel::dungeon::DEN_AT;
    let spare = (1..n - 1).flat_map(|y| (1..n - 1).map(move |x| (x, y))).find(|&(x, y)| {
        base.tiles[(y * n + x) as usize] != WALL && overlay(vec![Edit::Tile { at: at(Anchor::Corner, x - off, y - off), w: 1, h: 1, kind: WALL }]).apply(&base).is_ok()
    });
    let (sx, sy) = spare.expect("some open tile can be walled");
    let wall = Edit::Tile { at: at(Anchor::Corner, sx - off, sy - off), w: 1, h: 1, kind: WALL };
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

/// Protocol 132 (DUNG-001, EDIT-007): an admin grows a dungeon into the rock round its
/// generated map, and a solid prop stands like rock (walls and shots stop at it) while it is
/// drawn on the ground it stands on.
#[test]
fn a_live_layout_grows_into_the_rock_and_solid_props_block() {
    use lw_kernel::terrain::{blocked, FLOOR, WALL};
    let shipped = Content::shipped();
    let kind = shipped.dungeons.iter().position(|d| !d.legendary && !d.event).unwrap() as u8;
    let id = shipped.dungeons[kind as usize].id.clone();
    let (mut w, slot) = open(shipped, kind);
    let at = |from, x, y| At { from, x, y };
    let overlay = |edits: Vec<Edit>| Overlay { dungeon: id.clone(), edits };
    let (cx, cy) = w.terrain.pockets[slot].corner;
    let off = lw_kernel::dungeon::DEN_AT;
    // The rock band west of the generated map: all wall before, floor after.
    assert!((2..10).all(|y| (2..10).all(|x| w.terrain.tile(cx + x, cy + off + y) == WALL)));
    let room = Edit::Tile { at: at(Anchor::Corner, 2 - off, 2), w: 8, h: 8, kind: FLOOR };
    w.relay_layout(slot, overlay(vec![room.clone()])).unwrap();
    assert!((2..10).all(|y| (2..10).all(|x| w.terrain.tile(cx + x, cy + off + y) == FLOOR)), "the room is dug out of the rock");

    // A solid prop on an open tile the dungeon can do without.
    let base = w.terrain.layout_base(slot).unwrap();
    let n = lw_kernel::dungeon::POCKET;
    let prop = |x: i32, y: i32, block| Edit::Prop { at: at(Anchor::Corner, x - off, y - off), sprite: "crate".into(), block };
    let (sx, sy) = (1..n - 1)
        .flat_map(|y| (1..n - 1).map(move |x| (x, y)))
        .find(|&(x, y)| !blocked(base.tiles[(y * n + x) as usize]) && overlay(vec![room.clone(), prop(x, y, true)]).apply(&base).is_ok())
        .expect("some open tile can hold a solid prop");
    let ground = base.tiles[(sy * n + sx) as usize];
    w.relay_layout(slot, overlay(vec![room.clone(), prop(sx, sy, false)])).unwrap();
    assert_eq!(w.terrain.tile(cx + sx, cy + sy), ground, "a prop that is not solid is only looks");
    assert!(w.terrain.pockets[slot].solid.is_empty());
    w.relay_layout(slot, overlay(vec![room, prop(sx, sy, true)])).unwrap();
    assert_eq!(w.terrain.tile(cx + sx, cy + sy), WALL, "nothing walks or shoots through a solid prop");
    assert_eq!(w.terrain.pockets[slot].solid, vec![(cx + sx, cy + sy, ground)], "drawn on the ground it stands on");
    assert!(w.terrain.pockets[slot].props.iter().any(|(x, y, s)| (*x, *y, s.as_str()) == (cx + sx, cy + sy, "crate")));
    // Relaid without it: open ground again.
    w.relay_layout(slot, overlay(Vec::new())).unwrap();
    assert_eq!(w.terrain.tile(cx + sx, cy + sy), ground);
}

/// EDIT-008: an admin edits the Abyss while it runs. The edit lands, a minion's home moves, the
/// gates its stage bosses opened stay open, and the saved layout lays the next Abyss.
#[test]
fn the_abyss_takes_a_live_layout_and_keeps_its_open_gates() {
    use lw_kernel::terrain::{blocked, RUBBLE, WALL};
    let shipped = Content::shipped();
    let mut w = World::new(WorldConfig::for_seats(0x1A70, 48), Arc::new(shipped));
    w.close_realm(0);
    let slot = 0;
    assert!(w.instances[slot].open, "the collapse opened realm 0's Abyss");
    let id = w.content.dungeon(w.instances[slot].dungeon).id.clone();
    let p = w.terrain.pockets[slot].clone();
    let (cx, cy) = p.corner;
    // Stage 1's boss fell: its gate is open.
    w.gates_open[slot] |= 1;
    w.terrain.set_gate(slot, 0, true);
    let (gx, gy, ..) = p.gates[0];
    assert!(!blocked(w.terrain.tile(gx, gy)));
    let (ex, ey) = ((p.entrance.x >> FX_SHIFT) - cx, (p.entrance.y >> FX_SHIFT) - cy);
    let edits = vec![
        Edit::Tile { at: At { from: Anchor::Entrance, x: 2, y: 0 }, w: 1, h: 1, kind: RUBBLE },
        Edit::Spawn { home: 40, at: At { from: Anchor::Corner, x: ex + 1, y: ey } },
    ];
    w.relay_layout(slot, Overlay { dungeon: id.clone(), edits: edits.clone() }).unwrap();
    assert_eq!(w.terrain.tile(cx + ex + 2, cy + ey), RUBBLE);
    assert!(!blocked(w.terrain.tile(gx, gy)), "the open gate stayed open");
    let (gx1, gy1, ..) = p.gates[1];
    assert_eq!(w.terrain.tile(gx1, gy1), WALL, "the shut one stayed shut");
    let first = w.instances[slot].first as usize;
    assert_eq!(w.monsters[first + 40].home, w.terrain.pockets[slot].homes[40]);
    assert_eq!(((w.monsters[first + 40].home.x >> FX_SHIFT) - cx, (w.monsters[first + 40].home.y >> FX_SHIFT) - cy), (ex + 1, ey));
    assert!(w.relay_layout(slot, Overlay { dungeon: "wolf-den".into(), edits: edits.clone() }).is_err(), "another dungeon's layout is refused");
    // Saved: the next Abyss (realm 1's) opens with it.
    w.layouts = vec![Overlay { dungeon: id, edits }];
    w.close_realm(1);
    let q = w.terrain.pockets[1].clone();
    let (qx, qy) = ((q.entrance.x >> FX_SHIFT) + 2, q.entrance.y >> FX_SHIFT);
    assert!(w.instances[1].open);
    assert_eq!(w.terrain.tile(qx, qy), RUBBLE, "laid on the next opening");
}

/// Protocol 134 (EDIT-009): an admin changes a realm place (prefab) live. Every copy of it in
/// every realm changes at once; anyone a new wall covers steps out; a wall over its monster
/// camp, or a place of another size, is refused and changes nothing; a realm made new is built
/// with the changed place.
#[test]
fn a_realm_place_changes_at_every_copy_and_in_new_realms() {
    use lw_kernel::fx::{V2, ONE};
    use lw_kernel::terrain::{blocked, WALL};
    use lw_kernel::world::Kind;
    let shipped = Content::shipped();
    let mut w = World::new(WorldConfig::for_seats(0x1A70, 48), Arc::new(shipped.clone()));
    let def = (0..w.places.len()).max_by_key(|&i| w.terrain.pois.iter().filter(|s| s.def as usize == i).count()).unwrap() as u8;
    let sites: Vec<_> = w.terrain.pois.iter().copied().filter(|s| s.def == def).collect();
    assert!(sites.len() >= 2, "a place with several copies");
    let old = w.places[def as usize].clone();
    // A wall over the place's first row (away from its camps).
    let row = (0..old.h).find(|&y| old.camps.iter().all(|c| c.1 != y)).unwrap() as i32;
    let line = format!("tile wall corner 0 {row} {} 1", old.w);
    let d = lw_kernel::layout::edit_place(&old, &line).unwrap();
    // Someone stands where the wall will go, at the first copy.
    let s0 = sites[0];
    let c = w.add_character(Kind::Visitor, 7, 0) as usize;
    w.chars[c].pos = V2::new((s0.corner.0 + 1) * ONE + ONE / 2, (s0.corner.1 + row) * ONE + ONE / 2);
    let ver = w.places_ver;
    w.set_place(def, d.clone()).unwrap();
    assert_ne!(w.places_ver, ver);
    for s in &sites {
        assert!((0..old.w as i32).all(|x| w.terrain.tile(s.corner.0 + x, s.corner.1 + row) == WALL), "copy at {:?}", s.corner);
    }
    let p = w.chars[c].pos;
    assert!(!blocked(w.terrain.at(p)), "stepped out of the wall");
    assert!(((p.y >> FX_SHIFT) - (s0.corner.1 + row)).abs() <= 3, "to a tile close by");
    // A wall over a camp leaves the camp's tile open (EDIT-010: the brush skips it; walling
    // the camp in is refused by `check_place`). Refused, nothing changes: another size.
    if let Some(&(cx, cy)) = old.camps.first() {
        let e = lw_kernel::layout::edit_place(&d, &format!("tile wall corner {cx} {cy} 1 1")).unwrap();
        assert!(!blocked(e.cell(cx as i32, cy as i32)));
    }
    let mut big = d.clone();
    big.w += 1;
    big.cells = vec![lw_kernel::terrain::POI_KEEP; big.w as usize * big.h as usize];
    let ver = w.places_ver;
    assert!(w.set_place(def, big).is_err());
    assert_eq!(w.places_ver, ver);
    // A realm made new has the changed place at its copies.
    let seed0 = w.terrain.realm_seeds[0];
    w.close_realm(0);
    assert_ne!(w.terrain.realm_seeds[0], seed0, "realm 0 was made new");
    let fresh: Vec<_> = w.terrain.pois.iter().copied().filter(|s| s.def == def && s.realm == 0).collect();
    assert!(!fresh.is_empty(), "the new realm has copies of the place");
    for s in &fresh {
        assert!((0..old.w as i32).all(|x| w.terrain.tile(s.corner.0 + x, s.corner.1 + row) == WALL), "new copy at {:?}", s.corner);
    }
    // Put back: the pack's place at every copy again.
    w.set_place(def, old.clone()).unwrap();
    for s in w.terrain.pois.iter().filter(|s| s.def == def) {
        assert!((0..old.w as i32).all(|x| (old.cell(x, row) == lw_kernel::terrain::POI_KEEP) || w.terrain.tile(s.corner.0 + x, s.corner.1 + row) == old.cell(x, row)));
    }
}

/// Protocol 135 (EDIT-010): a solid prop in a realm place stands like rock at every copy (and
/// anyone on it steps out); a camp moved takes its monsters' homes along in every open copy,
/// and a new realm's camps stand where the place now has them; the number of camps never
/// changes.
#[test]
fn realm_place_props_and_camps_change_live() {
    use lw_kernel::fx::{V2, ONE};
    use lw_kernel::terrain::{blocked, WALL};
    use lw_kernel::world::Kind;
    let shipped = Content::shipped();
    let mut w = World::new(WorldConfig::for_seats(0x1A70, 48), Arc::new(shipped.clone()));
    let def = (0..w.places.len()).filter(|&i| !w.places[i].camps.is_empty()).max_by_key(|&i| w.terrain.pois.iter().filter(|s| s.def as usize == i).count()).unwrap() as u8;
    let pack = w.places[def as usize].clone();
    let sites: Vec<_> = w.terrain.pois.iter().copied().filter(|s| s.def == def).collect();
    // A solid prop on an open cell away from the camps, with someone standing there.
    let (px, py) = (0..pack.h as i32).flat_map(|y| (0..pack.w as i32).map(move |x| (x, y))).find(|&(x, y)| lw_kernel::layout::edit_place(&pack, &format!("prop crate_1 corner {x} {y} block")).is_ok() && pack.camps.iter().all(|&(cx, cy)| (cx as i32 - x).abs() + (cy as i32 - y).abs() > 2)).unwrap();
    let d = lw_kernel::layout::edit_place(&pack, &format!("prop crate_1 corner {px} {py} block")).unwrap();
    let s0 = sites[0];
    let c = w.add_character(Kind::Visitor, 7, 0) as usize;
    w.chars[c].pos = V2::new((s0.corner.0 + px) * ONE + ONE / 2, (s0.corner.1 + py) * ONE + ONE / 2);
    w.set_place(def, d.clone()).unwrap();
    for s in &sites {
        assert_eq!(w.terrain.tile(s.corner.0 + px, s.corner.1 + py), WALL, "solid at {:?}", s.corner);
    }
    assert!(!blocked(w.terrain.at(w.chars[c].pos)), "stepped off the solid prop");
    // The camp moves: its camp and monsters' homes go along in each copy.
    let (cx, cy) = pack.camps[0];
    let (nx, ny) = (0..pack.h as i32).flat_map(|y| (0..pack.w as i32).map(move |x| (x, y))).filter(|&(x, y)| (x, y) != (cx as i32, cy as i32)).find(|&(x, y)| lw_kernel::layout::edit_place(&d, &format!("spawn 0 corner {x} {y}")).is_ok() && (x - cx as i32).abs() + (y - cy as i32).abs() >= 2).unwrap();
    let m = lw_kernel::layout::edit_place(&d, &format!("spawn 0 corner {nx} {ny}")).unwrap();
    let at = |s: &lw_kernel::terrain::PoiSite, x: i32, y: i32| V2::new((s.corner.0 + x) * ONE + ONE / 2, (s.corner.1 + y) * ONE + ONE / 2);
    let camp_of = |w: &World, s: &lw_kernel::terrain::PoiSite, x: i32, y: i32| w.camps.iter().position(|k| k.realm == s.realm && k.pos == at(s, x, y));
    let before: Vec<Option<usize>> = sites.iter().map(|s| camp_of(&w, s, cx as i32, cy as i32)).collect();
    assert!(before.iter().any(|k| k.is_some()), "the copies' camps are found where the place puts them");
    let camps_before = w.camps.iter().filter(|k| k.pos != V2::default()).count();
    w.set_place(def, m.clone()).unwrap();
    for (s, k) in sites.iter().zip(&before) {
        let Some(k) = *k else { continue };
        assert_eq!(w.camps[k].pos, at(s, nx, ny), "camp moved at {:?}", s.corner);
        for mon in w.monsters.iter().filter(|mon| mon.camp == k as u32) {
            let d = (mon.home.x - w.camps[k].pos.x).abs().max((mon.home.y - w.camps[k].pos.y).abs());
            assert!(d <= 3 * ONE && !blocked(w.terrain.at(mon.home)), "home went along");
        }
    }
    assert_eq!(w.camps.iter().filter(|k| k.pos != V2::default()).count(), camps_before, "no camp added or lost");
    // Adding a camp is refused.
    let mut more = m.clone();
    more.camps.push((0, 0));
    assert!(w.set_place(def, more).is_err());
    // A new realm 0 puts the camp where the place has it now.
    w.close_realm(0);
    for s in w.terrain.pois.iter().filter(|s| s.def == def && s.realm == 0) {
        assert!(camp_of(&w, s, nx, ny).is_some() && camp_of(&w, s, cx as i32, cy as i32).is_none(), "new copy at {:?}", s.corner);
        assert_eq!(w.terrain.tile(s.corner.0 + px, s.corner.1 + py), WALL);
    }
}
