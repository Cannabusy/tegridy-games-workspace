//! Item instances (ARCHITECTURE-SPEC 3.2): every copy of gear has an id that follows it
//! through moves, the bank, bags, a rework and a save, and a second copy of an id is caught.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::item::{self, AT_BAG, AT_PACK};
use lw_kernel::world::copies::{instance_def, Cause, ItemEvent, Place, What};
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn world() -> (World, u32, u32) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    let a = w.add_character(Kind::Visitor, 22, 1);
    let b = w.add_character(Kind::Visitor, 23, 1);
    w.set_online(a, true);
    w.set_online(b, true);
    w.step();
    (w, a, b)
}

fn events(w: &mut World) -> Vec<ItemEvent> {
    std::mem::take(&mut w.inst.events)
}

#[test]
fn a_copy_keeps_its_id_through_moves_bags_a_rework_and_is_gone_when_destroyed() {
    let (mut w, a, b) = world();
    // The starting gear has ids already, each of its own design, none shared.
    let n0 = w.check_instances().unwrap();
    assert!(n0 >= 6, "{n0} copies");
    events(&mut w);

    // A drop lands in the pack: a new copy, on the record.
    let sword = item::forge_rarity(item::weapon_in(item::SWORD, 5), 77);
    w.chars[a as usize].pack[0] = sword;
    w.step();
    let id = w.instance_at(a, AT_PACK);
    assert!(id != 0 && instance_def(id) == item::def_id(sword));
    assert_eq!(events(&mut w), vec![ItemEvent::new(w.tick, id, What::Made, Place::Held(a), Cause::Unknown)]);

    // Moved within the pack, then worn: the same copy, and nothing to record.
    w.command(a, Command::MoveItem { from: AT_PACK, to: AT_PACK + 7 });
    w.step();
    assert_eq!((w.instance_at(a, AT_PACK), w.instance_at(a, AT_PACK + 7)), (0, id));
    let worn_before = w.instance_at(a, 0);
    w.command(a, Command::MoveItem { from: AT_PACK + 7, to: 0 });
    w.step();
    assert_eq!((w.instance_at(a, 0), w.instance_at(a, AT_PACK + 7)), (id, worn_before), "the two copies changed places");
    assert!(events(&mut w).is_empty());

    // Reworked where it is (forge, enchanting table): other rolls, the same copy.
    let c = &mut w.chars[a as usize];
    c.equip[0] = item::reroll(item::forge_rarity(c.equip[0], 5), 9);
    assert_ne!(c.equip[0], sword);
    w.step();
    assert_eq!(w.instance_at(a, 0), id);
    assert!(events(&mut w).is_empty());

    // Dropped into a bag, and picked up by someone else: it moved twice, and is one copy.
    w.command(a, Command::MoveItem { from: 0, to: AT_BAG });
    w.step();
    let bag = w.bags.iter().find(|bag| bag.tags.iter().any(|t| t.id == id)).expect("the copy is in a bag");
    let owner = bag.owner;
    assert_eq!(events(&mut w), vec![ItemEvent::new(w.tick, id, What::Moved { from: Place::Held(a) }, Place::Bag(owner), Cause::Dropped)]);
    // (Handed over directly: who may open whose bag is another test's business.)
    let bi = w.bags.iter().position(|bag| bag.tags.iter().any(|t| t.id == id)).unwrap();
    let k = w.bags[bi].tags.iter().position(|t| t.id == id).unwrap();
    let g = std::mem::take(&mut w.bags[bi].items[k]);
    w.chars[b as usize].pack[3] = g;
    w.step();
    assert_eq!(w.instance_at(b, AT_PACK + 3), id);
    assert_eq!(events(&mut w), vec![ItemEvent::new(w.tick, id, What::Moved { from: Place::Bag(owner) }, Place::Held(b), Cause::Pickup)]);

    // Into the bank and back.
    w.vaults[b as usize][2] = std::mem::take(&mut w.chars[b as usize].pack[3]);
    w.step();
    assert_eq!(w.inst.vaults[b as usize][2].id, id);
    assert_eq!(events(&mut w)[0].what, What::Moved { from: Place::Held(b) });
    w.chars[b as usize].pack[0] = std::mem::take(&mut w.vaults[b as usize][2]);
    w.step();
    assert_eq!(w.instance_at(b, AT_PACK), id);
    events(&mut w);

    // Scrapped (or listed, or lost): gone, on the record, and the id is on nothing.
    w.chars[b as usize].pack[0] = 0;
    w.step();
    assert_eq!(events(&mut w), vec![ItemEvent::new(w.tick, id, What::Gone, Place::Held(b), Cause::Unknown)]);
    assert!(!w.holds_instance(id));
    assert_eq!(w.check_instances().unwrap(), n0);
}

#[test]
fn ids_are_saved_with_the_character_and_a_second_copy_of_one_is_caught() {
    let (mut w, a, b) = world();
    let ring = item::forge_rarity(item::ring(HP as u8, 3), 4);
    w.chars[a as usize].pack[2] = ring;
    w.vaults[a as usize][1] = item::weapon_in(item::AXE, 4);
    w.step();
    let (held, vault) = w.instances_of(a);
    let (ring_id, axe_id) = (held[item::EQUIP_SLOTS + 2], vault[1]);
    assert!(ring_id != 0 && axe_id != 0 && held.iter().filter(|&&i| i != 0).count() >= 4);

    // The character leaves and comes back: the same ids, nothing new minted.
    let (equip, pack, bank) = (w.chars[a as usize].equip, w.chars[a as usize].pack, w.vaults[a as usize].clone());
    w.chars[a as usize].equip = [0; 4];
    w.chars[a as usize].pack = [0; item::PACK_SLOTS];
    w.vaults[a as usize].iter_mut().for_each(|v| *v = 0);
    w.step();
    assert!(!w.holds_instance(ring_id));
    let minted = w.inst.minted;
    w.chars[a as usize].equip = equip;
    w.chars[a as usize].pack = pack;
    w.vaults[a as usize] = bank;
    w.restore_instances(a, &held, &vault);
    w.step();
    assert_eq!(w.instances_of(a), (held.clone(), vault.clone()));
    assert_eq!(w.inst.minted, minted);
    w.inst.events.clear();

    // Someone else's save claims the same ring: the mark of a duplicated item. The copy is
    // not destroyed and not left in play: it goes into that character's quarantine.
    w.chars[b as usize].pack[5] = ring;
    let mut claim = vec![0; item::EQUIP_SLOTS + item::PACK_SLOTS];
    claim[item::EQUIP_SLOTS + 5] = ring_id;
    w.restore_quarantine(b, Vec::new());
    w.restore_instances(b, &claim, &[]);
    assert_eq!(w.chars[b as usize].pack[5], 0, "out of the pack");
    assert_eq!(w.quarantined(b), &[(ring, ring_id)], "and kept");
    assert!(w.inst.events.iter().any(|e| e.id == ring_id && e.what == What::Quarantined && e.at == Place::Held(b)));
    assert!(w.holds_instance(ring_id), "the first holder keeps theirs");
    // An old save has no ids at all: its gear gets them on arrival.
    assert!(w.instance_at(b, 0) != 0);
    w.step();
    w.check_instances().unwrap();
    // An admin gives it back: it returns to the pack under a new id, on the record.
    assert_eq!(w.release_quarantined(b, 0), Ok(ring));
    let slot = w.chars[b as usize].pack.iter().position(|&g| g == ring).unwrap();
    let new_id = w.instance_at(b, AT_PACK + slot as u8);
    assert!(new_id != 0 && new_id != ring_id && w.quarantined(b).is_empty());
    assert!(w.inst.events.iter().any(|e| e.id == ring_id && e.what == What::Released { new_id }));
    w.step();
    w.check_instances().unwrap();
    assert_eq!(w.instance_at(b, AT_PACK + slot as u8), new_id, "the id it was released under stays");
    // An id the saves on disk hold twice (the server's scan): every copy arriving with it
    // is quarantined, the first too, since neither can be told from the other.
    let sus = item::def_id(item::weapon_in(item::AXE, 6)) as u64;
    let sus_id = sus << 44 | 77;
    w.inst.suspect = vec![sus_id];
    w.chars[b as usize].pack[7] = item::weapon_in(item::AXE, 6);
    claim[item::EQUIP_SLOTS + 5] = 0;
    claim[item::EQUIP_SLOTS + 7] = sus_id;
    w.restore_instances(b, &claim, &[]);
    assert_eq!((w.chars[b as usize].pack[7], w.quarantined(b).len()), (0, 1));
    assert_eq!(w.discard_quarantined(b, 0), Ok(item::weapon_in(item::AXE, 6)));
    w.chars[b as usize].pack[slot] = 0;
    w.step();

    // An id for another design is not believed.
    w.chars[b as usize].pack[6] = item::weapon_in(item::SWORD, 2);
    claim[item::EQUIP_SLOTS + 6] = axe_id;
    w.restore_instances(b, &claim, &[]);
    assert_eq!(instance_def(w.instance_at(b, AT_PACK + 6)), item::def_id(item::weapon_in(item::SWORD, 2)));
}

#[test]
fn a_busy_world_keeps_one_id_per_copy() {
    // Residents fighting, looting, dying, banking and trading for a while, with players in.
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut h = lw_kernel::harness::Harness::new(WorldConfig::for_seats(40, 16), content, 4);
    for t in 0..TICK_HZ * 240 {
        h.step();
        if t % (TICK_HZ * 20) == 0 {
            h.world.check_instances().unwrap_or_else(|e| panic!("tick {t}: {e}"));
        }
    }
    let n = h.world.check_instances().unwrap();
    assert!(n > 60 && h.world.inst.minted >= n as u64, "{n} copies, {} minted", h.world.inst.minted);
}

/// OPS-07: every event says why. A grant, a Market listing (with its code) and what comes
/// back from the offer, a forge upgrade into another design (the two copies name each other),
/// a rework at a station, the bank, a death, and a bag running out.
#[test]
fn every_event_carries_its_cause() {
    use lw_kernel::world::Bag;
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(7, 16), content);
    let a = w.add_character(Kind::Visitor, 31, KNIGHT);
    w.set_online(a, true);
    w.chars[a as usize].pos = lw_kernel::fx::V2 { x: w.town.x, y: w.town.y };
    w.chars[a as usize].pack = [0; item::PACK_SLOTS];
    w.step();
    events(&mut w);
    let of = |ev: &[ItemEvent], id: u64| ev.iter().find(|e| e.id == id).copied().unwrap_or_else(|| panic!("no event for {id:x}: {ev:?}"));

    // An admin's grant.
    let sword = item::weapon(KNIGHT, 2);
    w.admin_give(a, item::def_id(sword), 1).unwrap();
    w.step();
    let id = w.instance_at(a, AT_PACK);
    let ev = events(&mut w);
    assert_eq!((of(&ev, id).what, of(&ev, id).cause), (What::Made, Cause::Admin));
    assert_eq!(Cause::Admin.name(), "admin");

    // Listed on the Market: gone, with the listing's code; stopped and collected: a new copy,
    // made by the Market, with the same code.
    let price = w.guide(lw_kernel::town::plain(sword)) * 100;
    w.command(a, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price });
    w.step();
    let ev = events(&mut w);
    let gone = of(&ev, id);
    let code = w.exchange.offers[a as usize][0].code;
    assert!(code != 0, "listed");
    assert_eq!((gone.what, gone.cause, gone.link), (What::Gone, Cause::MarketList, code));
    w.command(a, Command::AbortOffer { slot: 0 });
    w.command(a, Command::Collect { slot: 0 });
    w.step();
    let back = w.instance_at(a, AT_PACK + w.chars[a as usize].pack.iter().position(|&g| g != 0).unwrap() as u8);
    assert!(back != 0 && back != id, "a new copy");
    let ev = events(&mut w);
    assert_eq!((of(&ev, back).what, of(&ev, back).cause, of(&ev, back).link), (What::Made, Cause::MarketCollect, code));

    // A forge upgrade into another design where it stands: the old copy's end and the new
    // one's start name each other. A rework of the same design keeps the id, on the record.
    let slot = w.chars[a as usize].pack.iter().position(|&g| g != 0).unwrap();
    let better = item::weapon(KNIGHT, 3);
    w.chars[a as usize].pack[slot] = better;
    w.note_cause(a, Cause::Forge, 0);
    w.step();
    let up = w.instance_at(a, AT_PACK + slot as u8);
    let ev = events(&mut w);
    assert_eq!((of(&ev, back).what, of(&ev, back).cause, of(&ev, back).link), (What::Gone, Cause::Forge, up));
    assert_eq!((of(&ev, up).what, of(&ev, up).cause, of(&ev, up).link), (What::Made, Cause::Forge, back));
    w.chars[a as usize].pack[slot] = item::forge_rarity(better, 5);
    w.note_cause(a, Cause::Enchant, 0);
    w.step();
    assert_eq!(w.instance_at(a, AT_PACK + slot as u8), up);
    assert_eq!(events(&mut w), vec![ItemEvent::new(w.tick, up, What::Reworked, Place::Held(a), Cause::Enchant)]);

    // Into the bank and out, by the shape alone.
    w.vaults[a as usize][0] = std::mem::take(&mut w.chars[a as usize].pack[slot]);
    w.step();
    assert_eq!(events(&mut w)[0].cause, Cause::Bank);
    w.chars[a as usize].pack[slot] = std::mem::take(&mut w.vaults[a as usize][0]);
    w.step();
    assert_eq!(events(&mut w)[0].cause, Cause::Bank);

    // Scrapped at the forge: the command names the cause (`command_cause`), and what it
    // takes away is gone by it.
    use lw_kernel::workshop as ws;
    for (op, cause) in [(ws::OP_SCRAP, Cause::Scrap), (ws::OP_SCRAP_MANY, Cause::Scrap), (ws::OP_FORGE, Cause::Forge), (ws::OP_ENCHANT, Cause::Enchant), (ws::OP_CRAFT, Cause::Craft)] {
        assert_eq!(w.command_cause(a, &Command::Workshop { op, a: 0, b: 0 }), Some((cause, 0)));
    }
    assert_eq!(w.command_cause(a, &Command::BarterAccept { rev: 0 }), Some((Cause::Trade, 0)));
    assert_eq!(w.command_cause(a, &Command::Recall), None);
    w.chars[a as usize].pack[slot] = 0;
    w.note_cause(a, Cause::Scrap, 0);
    w.step();
    let ev = events(&mut w);
    assert_eq!((of(&ev, up).what, of(&ev, up).cause), (What::Gone, Cause::Scrap));

    // A softcore death out in the realm takes the pack: gone, by death.
    w.admin_give(a, item::def_id(sword), 1).unwrap();
    w.step();
    let last = w.instance_at(a, AT_PACK + w.chars[a as usize].pack.iter().position(|&g| g != 0).unwrap() as u8);
    events(&mut w);
    w.chars[a as usize].soft = true;
    w.chars[a as usize].pos = w.terrain.portal();
    w.command(a, Command::EnterRealm);
    w.step();
    assert!(!w.in_town(w.chars[a as usize].pos), "out in the realm");
    for _ in 0..90 {
        w.step();
    }
    events(&mut w);
    w.wound(a, 100_000);
    let mut ev = Vec::new();
    for _ in 0..30 {
        w.step();
        ev.extend(events(&mut w));
    }
    assert!(!w.chars[a as usize].alive() || w.chars[a as usize].pack.iter().all(|&g| g == 0), "died");
    assert_eq!((of(&ev, last).what, of(&ev, last).cause), (What::Gone, Cause::Death));

    // A kill's bag: made by the drop; left to run out: expired.
    for _ in 0..400 {
        w.step();
        if w.chars[a as usize].alive() {
            break;
        }
    }
    let pos = w.chars[a as usize].pos;
    let mut items = [0; item::BAG_SLOTS];
    items[0] = item::armor(KNIGHT, 3);
    w.bags.push(Bag { pos: lw_kernel::fx::V2 { x: pos.x + lw_kernel::fx::tiles(20), y: pos.y }, items, owner: a, expires: w.tick + 2, tags: Default::default(), waiting: 0 });
    w.step();
    let ev = events(&mut w);
    let bagged = ev.iter().find(|e| matches!(e.at, Place::Bag(_))).expect("the bag's copy");
    assert_eq!((bagged.what, bagged.cause), (What::Made, Cause::Drop));
    let bag_id = bagged.id;
    for _ in 0..90 {
        w.step();
    }
    let ev = events(&mut w);
    assert_eq!((of(&ev, bag_id).what, of(&ev, bag_id).cause), (What::Gone, Cause::Expired));
}
