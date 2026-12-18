//! Ore veins and fishing spots: placed by the map, worked with a tool a piece at a time, each
//! holding a fixed amount shared by everyone (GATH-011).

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
fn mining_takes_a_pickaxe_and_empties_the_vein_a_piece_at_a_time() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let all = nodes(&w);
    let silver = *all.iter().find(|n| n.kind == 2).expect("a silver vein");
    // Nothing fights back: the waits below are long.
    w.monsters.iter_mut().for_each(|m| m.stun_until = u32::MAX);
    let state = |w: &World| w.gather_view(id).1.state;
    let work = |w: &mut World| {
        // Stand by it (a visitor this deep would be eaten: keep them topped up).
        for _ in 0..secs(ga::GATHER_SECS) * 30 {
            w.chars[id as usize].pos = { let p = silver.pos(); V2::new(p.x + ONE, p.y) };
            w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
            w.step();
            if w.gather_view(id).1.state != ga::WORKING {
                break;
            }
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
    // An iron pickaxe works silver (one metal past its own): a piece a step until the vein's 5
    // to 25 silver ore are all in the pack.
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
    assert_eq!((v.left, v.cap as u32), (0, got), "the vein held exactly that");
    // Empty, for everyone, and it stays empty: no respawn.
    for _ in 0..secs(1200) {
        w.step();
    }
    w.chars[id as usize].pos = { let p = silver.pos(); V2::new(p.x + ONE, p.y) };
    w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
    w.command(id, Command::Gather);
    w.step();
    let (_, v) = w.gather_view(id);
    assert_eq!((v.state, v.left), (ga::SPENT, 0));
    let ore_total = |w: &World, who: u32| item::id_total(&w.chars[who as usize].pack, item::bank_stack(item::ore(0, 1)).unwrap());
    // Walking off stops the work where it is: the vein keeps what is left.
    let other = *all.iter().find(|n| n.kind == 0 && n.pos().dist2(silver.pos()) > sq(tiles(6)) && w.node_left(n).0 >= 3).expect("a copper vein of 3+");
    let (cap, _) = w.node_left(&other);
    let by = |n: &Node| { let p = n.pos(); V2::new(p.x + ONE, p.y) };
    w.chars[id as usize].pos = by(&other);
    w.command(id, Command::Gather);
    w.step();
    assert_eq!(state(&w), ga::WORKING);
    while ore_total(&w, id) < 2 {
        w.chars[id as usize].pos = by(&other);
        w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
        w.step();
    }
    w.chars[id as usize].pos = { let p = other.pos(); V2::new(p.x + tiles(5), p.y) };
    w.step();
    assert_eq!(state(&w), ga::MOVED_AWAY);
    assert_eq!(w.node_left(&other), (cap, cap - 2), "frozen where it was");
    for _ in 0..secs(1200) {
        w.step();
    }
    assert_eq!(w.node_left(&other), (cap, cap - 2), "and still so later: it never refills");
    // It survives a save; a rebuilt realm's nodes are forgotten.
    let text = w.nodes_text();
    let mut again = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    again.restore_nodes(&text);
    assert_eq!(again.node_left(&other), (cap, cap - 2));
    let stale = text.replace(&format!("{:x}", w.terrain.realm_seeds[0]), "1234");
    let mut fresh = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    fresh.restore_nodes(&stale);
    assert_eq!(fresh.node_left(&other), (cap, cap));
    // Someone else finishes it: the node is shared, and what is left is all they get.
    let b = w.add_character(Kind::Visitor, 23, lw_kernel::class::KNIGHT);
    w.set_online(b, true);
    w.chars[b as usize].pack[0] = item::tool(item::PICKAXE, 0);
    w.chars[b as usize].pos = by(&other);
    w.command(b, Command::Gather);
    for _ in 0..secs(ga::GATHER_SECS) * 30 {
        w.chars[b as usize].pos = by(&other);
        w.chars[b as usize].hp = w.chars[b as usize].stats[0] as i32;
        w.step();
        if w.gather_view(b).1.state != ga::WORKING {
            break;
        }
    }
    assert_eq!(w.gather_view(b).1.state, ga::DONE);
    assert_eq!(ore_total(&w, b), cap - 2);
    w.command(id, Command::Gather);
    w.chars[id as usize].pos = by(&other);
    w.step();
    assert_eq!(state(&w), ga::SPENT, "the first miner finds it empty");
    w.audit().expect("ledger");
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
    for _ in 0..secs(ga::GATHER_SECS) * 30 {
        w.chars[id as usize].pos = spot.pos();
        w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
        w.step();
        if w.gather_view(id).1.state != ga::WORKING {
            break;
        }
    }
    let (_, v) = w.gather_view(id);
    assert_eq!(v.state, ga::DONE);
    let fish: u32 = w.chars[id as usize].pack.iter().filter(|&&g| item::resource_of(g).is_some_and(|k| k >= item::RES_FISH)).map(|&g| item::stack_count(g)).sum();
    assert!((1..=3).contains(&fish) && fish == v.count as u32);
}

/// The audit Austin asked for (2026-12-14) after ore looked as if it was not adding up: for
/// every kind of node the map has (each metal's vein, coal, fishing spots), a player works
/// several of them and ends with exactly what the "+N" lines said, in as few slots as the
/// stack size allows. With the pack full but for a stack of that ore, it still goes onto the
/// stack; with no room at all the node refuses and stays unspent.
#[test]
fn every_node_kind_adds_up_over_several_nodes() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let i = id as usize;
    let all = nodes(&w);
    // Nothing fights back: this is about the counting.
    w.monsters.iter_mut().for_each(|m| m.stun_until = u32::MAX);
    let work = |w: &mut World, n: Node| -> ga::View {
        // Stand on open ground beside it (veins come in rows: the next tile may be another).
        let p = n.pos();
        let at = [(1, 0), (-1, 0), (0, 1), (0, -1)]
            .iter()
            .map(|&(dx, dy)| V2::new(p.x + dx * ONE, p.y + dy * ONE))
            .find(|&q| !lw_kernel::terrain::blocked(w.terrain.at(q)) && ga::node_at(&w.terrain, q.x.div_euclid(ONE), q.y.div_euclid(ONE)).is_none())
            .expect("open ground beside the node");
        w.chars[i].pos = at;
        w.command(id, Command::Gather);
        for _ in 0..secs(ga::GATHER_SECS) * 30 {
            w.chars[i].pos = at;
            w.chars[i].hp = w.chars[i].stats[0] as i32;
            w.step();
            if w.gather_view(id).1.state != ga::WORKING {
                break;
            }
        }
        w.gather_view(id).1
    };
    let held = |w: &World, base: item::Id| -> (u32, usize) {
        let slots: Vec<u32> = w.chars[i].pack.iter().filter(|&&g| g != 0 && item::base(g) == base).map(|&g| item::stack_count(g)).collect();
        (slots.iter().sum(), slots.len())
    };
    let mut kinds_seen = 0;
    for kind in 0..ga::KINDS as u8 {
        let mine: Vec<Node> = all.iter().copied().filter(|n| n.kind == kind).take(4).collect();
        if mine.is_empty() {
            continue;
        }
        kinds_seen += 1;
        w.chars[i].pack = [0; item::PACK_SLOTS];
        w.chars[i].pack[0] = item::tool(item::PICKAXE, item::METALS as u8 - 1);
        w.chars[i].pack[1] = item::tool(item::ROD, 0);
        let mut said = 0;
        let mut last = 0;
        for &n in &mine {
            let v = work(&mut w, n);
            assert_eq!(v.state, ga::DONE, "kind {kind}: {:?} alive {} pos {:?} node {:?} v {:?}", n, w.chars[i].alive(), w.chars[i].pos, n.pos(), v);
            assert!(v.count > 0);
            assert_eq!((v.left, v.count), (0, v.cap), "kind {kind}: the whole node");
            said += v.count as u32;
            last = v.item;
        }
        // A fishing spot lands several kinds of fish; a vein one ore, in one stack.
        let total: u32 = w.chars[i].pack[2..].iter().filter(|&&g| g != 0).map(|&g| item::stack_count(g).max(1)).sum();
        assert_eq!(total, said, "kind {kind}: the pack holds what the +N lines said");
        if kind != ga::FISHING_SPOT {
            let (n, slots) = held(&w, last);
            assert_eq!((n, slots as u32), (said, said.div_ceil(item::STACK_MAX)), "kind {kind}: in one stack");
        }
    }
    assert!(kinds_seen >= 5, "veins of most metals, coal or fish were there to try: {kinds_seen}");

    // A pack with no free slot but a stack of copper ore with room: it goes onto the stack.
    let copper: Vec<Node> = all.iter().copied().filter(|n| n.kind == 0).skip(4).take(2).collect();
    assert_eq!(copper.len(), 2, "two more copper veins");
    w.chars[i].pack = [item::weapon(lw_kernel::class::KNIGHT, 1); item::PACK_SLOTS];
    w.chars[i].pack[0] = item::tool(item::PICKAXE, 0);
    w.chars[i].pack[1] = item::ore(0, 7);
    let v = work(&mut w, copper[0]);
    assert_eq!(v.state, ga::DONE);
    assert_eq!(held(&w, item::base(item::ore(0, 1))), (7 + v.count as u32, 1));
    // No room at all: refused, and the vein still holds all it did for when there is.
    w.chars[i].pack[1] = item::weapon(lw_kernel::class::KNIGHT, 1);
    let v = work(&mut w, copper[1]);
    assert_eq!(v.state, ga::PACK_FULL);
    w.chars[i].pack[1] = 0;
    let v = work(&mut w, copper[1]);
    assert_eq!((v.state, held(&w, item::base(item::ore(0, 1)))), (ga::DONE, (v.count as u32, 1)));
    w.audit().expect("the books balance after all of it");
}

/// GATH-004 (reviewer's ratio: optimized within about 1.5x ordinary): the most gathering yield and
/// speed equipment can add. A set gives a threshold only with that many pieces worn, and pieces
/// sharing a slot cannot be worn together (the Prospector's are three armours and a ring: two at
/// most). Summed over every set as an upper bound, the gear share stays at or under 1.5x; today it
/// is the Prospector's 2 pieces, +15% yield (docs/gathering-gath004-2026-12-16.md).
#[test]
fn gathering_gear_cannot_trivialize_the_work() {
    use lw_kernel::set;
    let content = lw_kernel::content::Content::shipped();
    let (mut yield_pct, mut speed_pct) = (0i64, 0i64);
    for s in &content.sets {
        let mut slots: Vec<u8> = s.pieces.iter().filter_map(|&d| item::item(item::def_gear(d)).map(|it| it.slot)).collect();
        slots.sort();
        slots.dedup();
        let wearable = slots.len() as u8;
        for t in s.thresholds.iter().filter(|t| t.pieces <= wearable) {
            yield_pct += t.fx[set::FX_GATHER_YIELD] as i64;
            speed_pct += t.fx[set::FX_GATHER_SPEED] as i64;
        }
    }
    let yield_pct = yield_pct.min(set::UTILITY_MAX as i64);
    let speed_pct = speed_pct.min(set::UTILITY_MAX as i64);
    println!("gathering gear at most: +{yield_pct}% yield, +{speed_pct}% speed");
    assert!((100 + yield_pct) * (100 + speed_pct) <= 150 * 100, "+{yield_pct}% yield and +{speed_pct}% speed beat 1.5x");
    assert_eq!((yield_pct, speed_pct), (15, 0), "a new gathering bonus: remeasure GATH-004");
}
