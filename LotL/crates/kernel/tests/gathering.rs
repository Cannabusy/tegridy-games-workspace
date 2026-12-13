//! Ore veins and fishing spots: placed by the map, worked with a tool, spent per player.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::gather::{self as ga, Node};
use lw_kernel::item;
use lw_kernel::terrain::realm_origin;
use lw_kernel::world::{Command, Kind, World};

fn nodes(w: &World) -> Vec<Node> {
    let (ox, oy) = realm_origin(w.terrain.island, 0);
    let n = w.terrain.island;
    (oy..oy + n).flat_map(|y| (ox..ox + n).map(move |x| (x, y))).filter_map(|(x, y)| ga::node_at(&w.terrain, x, y)).collect()
}

#[test]
fn a_realm_has_veins_of_every_metal_and_fishing_spots() {
    let w = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    let all = nodes(&w);
    let count = |k: u8| all.iter().filter(|n| n.kind == k).count();
    let line: Vec<String> = (0..ga::KINDS as u8).map(|k| format!("{}: {}", Node { kind: k, x: 0, y: 0 }.name(), count(k))).collect();
    println!("{}", line.join(", "));
    for k in 0..ga::KINDS as u8 {
        assert!(count(k) >= 3, "too few of node kind {k}: {}", count(k));
    }
    assert!(all.len() < 2500, "{} nodes is a carpet, not a find", all.len());
    // Richer further out: no riftstone by the glade, no node in it.
    for n in &all {
        let ring = w.terrain.ring(n.pos());
        if n.kind < ga::COAL_SEAM {
            assert!(ring > 0 && n.kind <= ga::ring_metal(ring));
        }
    }
}

#[test]
fn mining_takes_a_pickaxe_three_seconds_and_spends_the_vein() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let all = nodes(&w);
    let silver = *all.iter().find(|n| n.kind == 2).expect("a silver vein");
    let state = |w: &World| w.gather_view(id).1.state;
    let work = |w: &mut World| {
        // Stand by it (a visitor this deep would be eaten: keep them topped up).
        for _ in 0..secs(ga::GATHER_SECS) + 5 {
            w.chars[id as usize].pos = { let p = silver.pos(); V2::new(p.x + ONE, p.y) };
            w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
            w.step();
        }
    };
    w.chars[id as usize].pos = { let p = silver.pos(); V2::new(p.x + ONE, p.y) };
    // No pickaxe; then one too poor for silver.
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(state(&w), ga::NEED_TOOL);
    w.chars[id as usize].pack[0] = item::tool(item::PICKAXE, 0);
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(state(&w), ga::NEED_TOOL);
    // An iron pickaxe works silver (one metal past its own): three seconds, then 5 to 25
    // silver ore in the pack.
    w.chars[id as usize].pack[0] = item::tool(item::PICKAXE, 1);
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(state(&w), ga::WORKING);
    work(&mut w);
    let (_, v) = w.gather_view(id);
    assert_eq!((v.state, v.item), (ga::DONE, item::base(item::ore(2, 1))));
    let ore_id = item::bank_stack(item::ore(2, 1)).unwrap();
    let got = item::id_total(&w.chars[id as usize].pack, ore_id);
    assert!((5..=25).contains(&got) && got == v.count as u32, "got {got}");
    // Spent, for this player, for ten minutes.
    w.command(id, Command::Gather);
    w.step();
    let (_, v) = w.gather_view(id);
    assert_eq!(v.state, ga::SPENT);
    assert!(v.secs > 500 && v.secs as u32 <= ga::RESPAWN_SECS);
    // Walking off drops the work.
    let other = *all.iter().find(|n| n.kind == 0 && n.pos().dist2(silver.pos()) > sq(tiles(6))).expect("a copper vein");
    w.chars[id as usize].pos = { let p = other.pos(); V2::new(p.x + ONE, p.y) };
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(state(&w), ga::WORKING);
    w.chars[id as usize].pos = { let p = other.pos(); V2::new(p.x + tiles(5), p.y) };
    w.step();
    assert_eq!(state(&w), ga::MOVED_AWAY);
    assert_eq!(item::id_total(&w.chars[id as usize].pack, item::bank_stack(item::ore(0, 1)).unwrap()), 0);
}

#[test]
fn fishing_takes_a_rod() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::ARCHER);
    w.set_online(id, true);
    let spot = *nodes(&w).iter().find(|n| n.kind == ga::FISHING_SPOT).expect("a fishing spot");
    w.chars[id as usize].pack[0] = item::tool(item::PICKAXE, 6);
    w.chars[id as usize].pos = spot.pos();
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(w.gather_view(id).1.state, ga::NEED_TOOL, "a pickaxe is no rod");
    w.chars[id as usize].pack[1] = item::tool(item::ROD, 0);
    w.command(id, Command::Gather);
    for _ in 0..secs(ga::GATHER_SECS) + 5 {
        w.chars[id as usize].pos = spot.pos();
        w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
        w.step();
    }
    let (_, v) = w.gather_view(id);
    assert_eq!(v.state, ga::DONE);
    let fish: u32 = w.chars[id as usize].pack.iter().filter(|&&g| item::resource_of(g).is_some_and(|k| k >= item::RES_FISH)).map(|&g| item::stack_count(g)).sum();
    assert!((1..=3).contains(&fish) && fish == v.count as u32);
}
