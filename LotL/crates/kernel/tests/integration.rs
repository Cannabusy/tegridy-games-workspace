//! Combined integration checks (Austin's integration review 2, item 13): the moments where
//! several things happen at once. Two bosses falling in one tick, a striker who drops out
//! before the kill, two hands on one bag slot, a crowd at a full dungeon's door, a trade over
//! a slow line, one effect from many hands, and a crowded fight under load. After each, the
//! world's books must balance (`World::audit`) and every item must exist once
//! (`World::check_instances`).
//!
//! What this file cannot show: a real socket with delay or loss. The kernel sees a slow line
//! as commands that arrive late, out of date, or in a burst, and that is what is tried here.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::status;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

fn sound(w: &World, when: &str) {
    w.audit().unwrap_or_else(|e| panic!("{when}: the books do not balance: {e}"));
    w.check_instances().unwrap_or_else(|e| panic!("{when}: an item is not one item: {e}"));
}

/// `n` knights standing together in an empty realm, and the kind number of a boss.
fn party(n: usize) -> (World, Vec<u32>, u16) {
    let content = Arc::new(Content::shipped());
    let boss = content.monsters.iter().position(|m| m.boss).unwrap() as u16;
    let mut w = World::new(WorldConfig { seed: 77, seats: 0, side_tiles: 160, camps: 0 }, content);
    w.sites.clear();
    let ids: Vec<u32> = (0..n).map(|i| w.add_character(Kind::Visitor, 40 + i as u64, KNIGHT)).collect();
    for &id in &ids {
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.realm();
    }
    (w, ids, boss)
}

fn held_boss(w: &mut World, kind: u16, dx: i32) -> u32 {
    let at = V2::new(w.terrain.realm().x + tiles(dx), w.terrain.realm().y);
    let m = w.spawn_monster(kind, 5, at);
    w.monsters[m as usize].stun_until = u32::MAX;
    m
}

#[test]
fn two_bosses_falling_in_one_tick_pay_every_striker_once_for_each() {
    let (mut w, ids, kind) = party(3);
    let (m1, m2) = (held_boss(&mut w, kind, 3), held_boss(&mut w, kind, -3));
    let before: Vec<u32> = ids.iter().map(|&id| w.legacy(id).bosses.get(&kind).copied().unwrap_or(0)).collect();
    // Everyone has hurt both; the last blows land in the same tick.
    let hp = w.monsters[m1 as usize].hp;
    for &id in &ids {
        w.strike(m1, id, hp / 4);
        w.strike(m2, id, hp / 4);
    }
    w.step();
    assert!(w.monsters[m1 as usize].hp > 0 && w.monsters[m2 as usize].hp > 0);
    w.strike(m1, ids[0], 2_000_000_000);
    w.strike(m2, ids[1], 2_000_000_000);
    w.step();
    w.step();
    for (i, &id) in ids.iter().enumerate() {
        let bags = w.bags.iter().filter(|b| b.owner == id).count();
        let slain = w.legacy(id).bosses.get(&kind).copied().unwrap_or(0) - before[i];
        assert_eq!(slain, 2, "character {i} has both kills on the record, each once");
        assert!((1..=2).contains(&bags), "character {i} has loot of their own from the two kills, not more: {bags} bags");
    }
    sound(&w, "after two kills in one tick");
    // The blows again, on what is already dead: nothing more.
    let (bags, rec) = (w.bags.len(), w.legacy(ids[0]).bosses.clone());
    for _ in 0..3 {
        w.strike(m1, ids[0], 2_000_000_000);
        w.strike(m2, ids[0], 2_000_000_000);
        w.step();
    }
    assert_eq!((w.bags.len(), w.legacy(ids[0]).bosses.clone()), (bags, rec), "a kill pays once");
    sound(&w, "after striking the dead");
}

#[test]
fn a_striker_who_drops_out_before_the_kill_takes_nothing_and_breaks_nothing() {
    let (mut w, ids, kind) = party(2);
    let m = held_boss(&mut w, kind, 3);
    let hp = w.monsters[m as usize].hp;
    w.strike(m, ids[0], hp / 3);
    w.strike(m, ids[1], hp / 3);
    w.step();
    // The second player's line drops; the server takes them out of the world and, later,
    // gives the seat to someone else.
    let pack = w.chars[ids[1] as usize].pack;
    w.set_online(ids[1], false);
    w.step();
    w.strike(m, ids[0], 2_000_000_000);
    w.step();
    w.step();
    assert!(w.bags.iter().any(|b| b.owner == ids[0]), "the one who stayed has their loot");
    assert!(!w.bags.iter().any(|b| b.owner == ids[1]), "nobody rolls loot for a player who is not there");
    assert_eq!(w.chars[ids[1] as usize].pack, pack, "and nothing lands in the pack of one who left");
    sound(&w, "after a kill with a striker gone");
    w.evict(ids[1]);
    for _ in 0..TICK_HZ {
        w.step();
    }
    sound(&w, "after the seat was cleared");
    // A new player in the same seat owns nothing of the old one's.
    w.set_online(ids[1], true);
    w.step();
    assert!(!w.bags.iter().any(|b| b.owner == ids[1]));
    sound(&w, "after the seat was taken again");
}

#[test]
fn two_hands_on_one_bag_slot_in_one_tick_move_one_item() {
    let (mut w, ids, _) = party(2);
    let (a, b) = (ids[0], ids[1]);
    // A public bag underfoot of both, holding one sword made the proper way (`admin_give`
    // into a pack, then dropped by moving it to the bag slot).
    let sword = item::def_id(item::weapon(KNIGHT, 6));
    w.chars[a as usize].pack = [0; item::PACK_SLOTS];
    w.chars[b as usize].pack = [0; item::PACK_SLOTS];
    w.admin_give(a, sword, 1).expect("a sword");
    w.step();
    let from = (item::AT_PACK as usize + w.chars[a as usize].pack.iter().position(|&g| g != 0).unwrap()) as u8;
    w.command(a, Command::MoveItem { from, to: item::AT_BAG });
    w.step();
    assert_eq!(w.bags.len(), 1, "dropped into a bag");
    w.bags[0].owner = lw_kernel::world::NONE;
    sound(&w, "after the drop");
    // Both take it in the same tick, and each sends the message twice (a resend on a bad line).
    for _ in 0..2 {
        w.command(a, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + 2 });
        w.command(b, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + 2 });
    }
    w.step();
    w.step();
    let count = |w: &World| {
        let packs: usize = [a, b].iter().map(|&id| w.chars[id as usize].pack.iter().filter(|&&g| g != 0 && item::def_id(g) == sword).count()).sum();
        packs + w.bags.iter().map(|g| g.items.iter().filter(|&&i| i != 0 && item::def_id(i) == sword).count()).sum::<usize>()
    };
    assert_eq!(count(&w), 1, "one sword went in, one sword exists");
    sound(&w, "after the race for the bag");
}

#[test]
fn a_crowd_at_a_full_dungeons_door_fills_it_to_the_cap_and_no_further() {
    let (mut w, ids, _) = party(12);
    let mut t = w.tune;
    t.set(lw_kernel::tune::DUNGEON_CAP, 5);
    w.set_tune(t);
    let at = w.terrain.realm();
    let kind = (0..w.content.dungeons.len()).find(|&d| w.open_instance(d as u8, at, 600, 0)).expect("a dungeon opens") as u8;
    let slot = w.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    // All twelve step through in the same tick.
    for &id in &ids {
        w.command(id, Command::EnterRealm);
    }
    w.step();
    assert_eq!(w.players_in(slot), 5, "the cap holds against a crowd arriving at once");
    let outside: Vec<u32> = ids.iter().copied().filter(|&id| w.terrain.pocket_at(w.chars[id as usize].pos).is_none()).collect();
    assert_eq!(outside.len(), 7, "the rest stand where they stood");
    // Still full a second later, however often they try.
    for _ in 0..TICK_HZ {
        for &id in &outside {
            w.command(id, Command::EnterRealm);
        }
        w.step();
    }
    assert_eq!(w.players_in(slot), 5);
    // One inside drops off the line: one more gets in, not two.
    let gone = ids.iter().copied().find(|id| !outside.contains(id)).unwrap();
    w.set_online(gone, false);
    w.step();
    for &id in &outside {
        w.command(id, Command::EnterRealm);
    }
    w.step();
    assert_eq!(w.players_in(slot), 5, "the freed place is taken once");
    sound(&w, "after the crowd");
}

/// Two players side by side in Pocket Dim with a trade open and one item each on it.
fn trade() -> (World, u32, u32, item::Gear, item::Gear) {
    let content = Arc::new(Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    let (a, b) = (w.add_character(Kind::Visitor, 21, KNIGHT), w.add_character(Kind::Visitor, 22, ARCHER));
    for (id, dx) in [(a, 0), (b, 1)] {
        w.set_online(id, true);
        w.chars[id as usize].pos = V2 { x: w.town.x + tiles(dx), y: w.town.y };
        w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    }
    w.admin_give(a, item::def_id(item::weapon(KNIGHT, 4)), 1).unwrap();
    w.admin_give(b, item::def_id(item::weapon(ARCHER, 5)), 1).unwrap();
    w.step();
    let (sword, bow) = (w.chars[a as usize].pack[0], w.chars[b as usize].pack[0]);
    assert!(sword != 0 && bow != 0);
    for (x, y) in [(a, b), (b, a)] {
        w.command(x, Command::BarterAsk { target: y });
        w.step();
    }
    for id in [a, b] {
        w.command(id, Command::BarterOffer { pack: 0 });
        w.step();
    }
    assert!(w.barter_of(a).is_some());
    (w, a, b, sword, bow)
}

fn holds(w: &World, id: u32, g: item::Gear) -> bool {
    w.chars[id as usize].pack.contains(&g)
}

#[test]
fn a_trade_over_a_slow_line_never_goes_through_on_old_news() {
    // The other side changes the offer while an accept is still on its way.
    let (mut w, a, b, sword, bow) = trade();
    let seen = w.barter_of(a).unwrap().offer_rev;
    w.command(b, Command::BarterOffer { pack: 0 }); // takes the bow back off
    w.step();
    // Half a second later A's accept for what A saw arrives, twice, then B accepts the new state.
    for _ in 0..15 {
        w.step();
    }
    w.command(a, Command::BarterAccept { rev: seen });
    w.command(a, Command::BarterAccept { rev: seen });
    w.step();
    assert!(!w.barter_of(a).unwrap().sides.iter().any(|s| s.accepted), "an accept for an offer that changed counts for nothing");
    let now = w.barter_of(a).unwrap().offer_rev;
    w.command(b, Command::BarterAccept { rev: now });
    w.step();
    assert!(w.barter_of(a).is_some() && holds(&w, a, sword) && holds(&w, b, bow), "nothing has moved");
    sound(&w, "after the stale accept");

    // Both accept and one line drops in the very same tick: all of it or none of it.
    let (mut w, a, b, sword, bow) = trade();
    let rev = w.barter_of(a).unwrap().offer_rev;
    w.command(a, Command::BarterAccept { rev });
    w.step();
    w.command(b, Command::BarterAccept { rev });
    w.set_online(b, false);
    w.step();
    w.step();
    let (swapped, kept) = (holds(&w, a, bow) && holds(&w, b, sword), holds(&w, a, sword) && holds(&w, b, bow));
    assert!(swapped != kept, "the trade either happened whole or not at all (swapped {swapped}, kept {kept})");
    assert!(w.barter_of(a).is_none(), "and it is over either way");
    sound(&w, "after a drop at the accept");

    // A burst: a second of held-up messages arrives at once, some of them twice and some too late.
    let (mut w, a, b, sword, bow) = trade();
    let rev = w.barter_of(a).unwrap().offer_rev;
    for _ in 0..TICK_HZ {
        w.command(a, Command::BarterAccept { rev });
        w.command(b, Command::BarterAccept { rev });
        w.command(a, Command::BarterOffer { pack: 0 });
        w.command(b, Command::BarterCancel);
        w.command(a, Command::MoveItem { from: item::AT_PACK, to: item::AT_PACK + 1 });
    }
    w.step();
    w.step();
    let all = |g| [a, b].iter().filter(|&&id| w.chars[id as usize].pack.contains(&g)).count();
    assert_eq!((all(sword), all(bow)), (1, 1), "each item is in one pack");
    sound(&w, "after the burst");
}

#[test]
fn one_effect_from_many_hands_lasts_as_long_as_the_longest_not_the_sum() {
    let (mut w, ids, kind) = party(1);
    let m = held_boss(&mut w, kind, 3);
    w.monsters[m as usize].status = [0; status::COUNT];
    // Five players slow it for three seconds each in one tick, then one for a second.
    for _ in 0..5 {
        w.afflict(m, status::SLOWED, 30);
    }
    w.afflict(m, status::SLOWED, 10);
    let left = w.monsters[m as usize].status[status::SLOWED as usize];
    let immune = left == 0;
    assert!(immune || left == status::ticks(30), "three seconds, not fifteen: {left} ticks");
    // On a player: a hard effect lands once, and cannot be chained by a second or a different lock.
    let id = ids[0];
    w.afflict_character(id, status::STUNNED, 20);
    let first = w.chars[id as usize].status[status::STUNNED as usize];
    for _ in 0..10 {
        w.afflict_character(id, status::STUNNED, 20);
        w.afflict_character(id, status::PARALYZED, 20);
        w.afflict_character(id, status::PETRIFIED, 20);
    }
    let c = &w.chars[id as usize];
    assert_eq!(c.status[status::STUNNED as usize], first, "no refresh while it is on");
    assert_eq!((c.status[status::PARALYZED as usize], c.status[status::PETRIFIED as usize]), (0, 0), "no second lock on top");
    // Let it run out, with every lock thrown at them each tick: they get to act in between.
    let (mut locked, mut free) = (0, 0);
    for _ in 0..TICK_HZ * 20 {
        for which in status::LOCKS {
            w.afflict_character(id, which, 20);
        }
        w.chars[id as usize].hp = 9999;
        w.step();
        if status::LOCKS.iter().any(|&l| w.chars[id as usize].status[l as usize] > 0) {
            locked += 1;
        } else {
            free += 1;
        }
    }
    println!("locks thrown every tick for 20 s: held {locked} ticks, free {free} ticks");
    assert!(free > locked, "a player under constant locks is free more than held: {free} free, {locked} held");
    // Soft effects from many hands: the longest one, capped.
    let c = &mut w.chars[id as usize];
    c.status = [0; status::COUNT];
    c.guard = [0; status::COUNT];
    for _ in 0..8 {
        w.afflict_character(id, status::SLOWED, 30);
    }
    let slowed = w.chars[id as usize].status[status::SLOWED as usize];
    assert!(slowed <= status::ticks(30), "eight slows are one slow: {slowed} ticks");
}

#[test]
fn a_crowded_world_under_load_stays_sound_fast_and_the_same_twice() {
    // Two hundred residents and four players for three minutes, twice from the same seed.
    let run = || {
        let content = Arc::new(Content::shipped());
        let mut h = lw_kernel::harness::Harness::new(WorldConfig::for_seats(200, 16), content, 4);
        h.mature();
        let (mut most_bullets, mut most_volleys, mut slowest) = (0, 0, std::time::Duration::ZERO);
        let began = std::time::Instant::now();
        let ticks = TICK_HZ * 180;
        for t in 0..ticks {
            let one = std::time::Instant::now();
            h.step();
            slowest = slowest.max(one.elapsed());
            (most_bullets, most_volleys) = (most_bullets.max(h.world.stats.bullets), most_volleys.max(h.world.stats.volleys));
            if t % (TICK_HZ * 30) == 0 {
                sound(&h.world, "under load");
            }
        }
        sound(&h.world, "after the load");
        (h.state_hash(), most_bullets, most_volleys, began.elapsed() / ticks, slowest)
    };
    let (hash, bullets, volleys, mean, slowest) = run();
    println!("200 residents, 3 min: at most {bullets} bullets in {volleys} volleys in the air; a tick took {mean:?} on average, {slowest:?} at worst");
    assert!(bullets > 200, "there was a real fight: {bullets} bullets at the busiest");
    // A tick has 33 ms. The mean must leave most of it free; one slow tick is only reported,
    // since a shared test machine stalls now and then.
    assert!(mean.as_millis() < 12, "a tick takes {mean:?} on average");
    assert_eq!(run().0, hash, "the same seed gives the same world under load");
}

#[test]
fn fifty_players_and_twenty_bosses_shooting_in_one_room_stay_within_a_tick() {
    // A dungeon's cap of players on one spot, every one firing, and twenty bosses firing back.
    let (mut w, ids, kind) = party(50);
    let centre = w.terrain.realm();
    let bosses: Vec<u32> = (0..20).map(|i| w.spawn_monster(kind, 10, V2::new(centre.x + tiles(i % 5 * 2 - 4), centre.y + tiles(i / 5 * 2 + 3)))).collect();
    let (mut most, mut slowest) = (0, std::time::Duration::ZERO);
    let began = std::time::Instant::now();
    let ticks = TICK_HZ * 30;
    for t in 0..ticks {
        for (i, &id) in ids.iter().enumerate() {
            let c = &mut w.chars[id as usize];
            (c.hp, c.mp) = (c.max_hp(), c.max_mp());
            c.pos = V2::new(centre.x + tiles(i as i32 % 10 - 5), centre.y - tiles(i as i32 / 10));
            c.input.aim = (64 + (t + i as u32) % 16) as _;
            (c.input.fire, c.input.ability) = (true, t % 45 == i as u32 % 45);
        }
        for &b in &bosses {
            let m = &mut w.monsters[b as usize];
            if m.respawn_at == 0 {
                m.hp = m.max_hp(&w.content);
            }
        }
        let one = std::time::Instant::now();
        w.step();
        slowest = slowest.max(one.elapsed());
        most = most.max(w.stats.bullets);
    }
    let mean = began.elapsed() / ticks;
    println!("50 players and 20 bosses in one room, 30 s: at most {most} bullets in the air; a tick took {mean:?} on average, {slowest:?} at worst");
    assert!(most > 300, "a real storm: {most} bullets at the busiest");
    assert!(mean.as_millis() < 12, "a tick takes {mean:?} on average");
    sound(&w, "after the storm");
}

// ---- Death, in both character modes (Austin's directive of 2026-12-14, section 9) ----------

/// A level 12 knight out in the realm with a second sword and an armour in the pack, past
/// the moment of arrival when nothing can hurt it.
fn doomed(soft: bool) -> (World, u32, item::Gear, item::Gear) {
    let (mut w, ids, _) = party(1);
    let id = ids[0];
    w.grant_maturity(id, 12, 3);
    w.chars[id as usize].soft = soft;
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    w.admin_give(id, item::def_id(item::weapon(KNIGHT, 2)), 1).unwrap();
    w.admin_give(id, item::def_id(item::armor(KNIGHT, 2)), 1).unwrap();
    for _ in 0..70 {
        w.step();
    }
    let c = &w.chars[id as usize];
    let (worn, spare) = (c.equip[0], c.pack[0]);
    assert!(worn != 0 && spare != 0 && c.alive());
    (w, id, worn, spare)
}

/// Everywhere a thing could be: how many of `g` exist in packs, on bodies and in bags.
fn copies_of(w: &World, g: item::Gear) -> usize {
    w.chars.iter().map(|c| c.equip.iter().chain(c.pack.iter()).filter(|&&h| h == g).count()).sum::<usize>() + w.bags.iter().map(|b| b.items.iter().filter(|&&h| h == g).count()).sum::<usize>()
}

fn until_up(w: &mut World, id: u32) {
    for _ in 0..600 {
        w.step();
        if w.chars[id as usize].alive() {
            return;
        }
    }
    panic!("never came back");
}

#[test]
fn many_lethal_hits_in_one_tick_are_one_death_in_either_mode() {
    for soft in [true, false] {
        let (mut w, id, _, _) = doomed(soft);
        let (deaths, fallen, lost) = (w.chars[id as usize].deaths, w.fallen.len(), w.lost_to_death);
        for _ in 0..6 {
            w.wound(id, 100_000);
        }
        w.step();
        w.wound(id, 100_000);
        w.step();
        let (bags, lost_once) = (w.bags.len(), w.lost_to_death);
        for _ in 0..5 {
            w.wound(id, 100_000);
            w.step();
        }
        assert_eq!(w.chars[id as usize].deaths, deaths + 1, "soft {soft}: one death");
        assert_eq!(w.bags.len(), bags, "soft {soft}: the dead drop nothing more");
        if soft {
            assert!(w.fallen.len() == fallen && lost_once >= lost + 2 && w.lost_to_death == lost_once, "the pack's things and the quick-slot potions were destroyed, once");
            assert!(w.bags.is_empty(), "and never lay on the ground");
        } else {
            assert_eq!(w.fallen.len(), fallen + 1, "one Graveyard entry");
        }
        sound(&w, "after many lethal hits");
        until_up(&mut w, id);
        sound(&w, "after coming back");
    }
}

#[test]
fn swapping_or_dropping_gear_at_the_moment_of_death_saves_and_copies_nothing() {
    // Softcore. The swap and the drop are sent in the very tick of the lethal hit, and again
    // every tick while dead.
    for dropping in [false, true] {
        let (mut w, id, worn, spare) = doomed(true);
        let send = |w: &mut World| {
            if dropping {
                w.command(id, Command::MoveItem { from: item::AT_PACK, to: item::AT_BAG });
            } else {
                w.command(id, Command::MoveItem { from: item::AT_EQUIP, to: item::AT_PACK });
            }
        };
        w.wound(id, 100_000);
        send(&mut w);
        w.step();
        for _ in 0..10 {
            send(&mut w);
            w.step();
        }
        assert!(!w.chars[id as usize].alive());
        if !dropping {
            assert_eq!(copies_of(&w, worn) + copies_of(&w, spare), 1, "of a swap pair one is worn, the other is gone");
        }
        assert!(copies_of(&w, worn) <= 1 && copies_of(&w, spare) <= 1, "nothing is doubled");
        assert_eq!(w.chars[id as usize].pack, [0; item::PACK_SLOTS], "the pack is empty whatever was sent");
        assert!(w.chars[id as usize].equip[0] != 0, "and a weapon is still worn");
        sound(&w, "after a swap or drop at death");
        until_up(&mut w, id);
        sound(&w, "after coming back");
    }
    // Permadeath (Austin 2026-12-14): the same commands; what it wore and carried is
    // destroyed, never bagged, and the character holds only a starter kit.
    let (mut w, id, _worn, spare) = doomed(false);
    let bags = w.bags.len();
    w.wound(id, 100_000);
    w.command(id, Command::MoveItem { from: item::AT_EQUIP, to: item::AT_PACK });
    w.step();
    for _ in 0..10 {
        w.command(id, Command::MoveItem { from: item::AT_EQUIP, to: item::AT_PACK });
        w.command(id, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK });
        w.step();
    }
    assert_eq!(copies_of(&w, spare), 0, "the carried T2 weapon is destroyed");
    assert_eq!(w.bags.len(), bags, "and nothing is dropped for others");
    let c = &w.chars[id as usize];
    assert_eq!(c.pack, [0; item::PACK_SLOTS], "the pack is empty");
    sound(&w, "after a permadeath with commands in flight");
}

#[test]
fn dropping_the_line_while_dying_brings_nothing_back() {
    let (mut w, id, worn, spare) = doomed(true);
    w.wound(id, 100_000);
    w.set_online(id, false);
    w.step();
    // The hit landed on a character that was already gone from the world, or it did not:
    // either way what follows a reconnect is consistent.
    w.set_online(id, true);
    w.step();
    let died = w.chars[id as usize].deaths > 0;
    assert_eq!(copies_of(&w, spare), if died { 0 } else { 1 }, "died {died}");
    // Now the other order: the hit lands, then the line drops before the respawn.
    let (mut w, id, worn2, spare2) = doomed(true);
    w.wound(id, 100_000);
    w.step();
    assert!(!w.chars[id as usize].alive());
    w.set_online(id, false);
    for _ in 0..30 {
        w.step();
    }
    w.set_online(id, true);
    w.step();
    let c = &w.chars[id as usize];
    assert!(c.alive() && c.equip[0] == worn2 && c.pack == [0; item::PACK_SLOTS], "back, wearing what was worn, with an empty pack");
    assert_eq!(copies_of(&w, spare2), 0, "a reconnect does not bring back what the death destroyed");
    sound(&w, "after a drop while dead");
    let _ = worn;
}

#[test]
fn the_two_modes_trade_and_share_a_purse_without_limits() {
    // A softcore and a permadeath character trade as any two players do.
    let (mut w, a, b, sword, bow) = trade();
    w.chars[a as usize].soft = true;
    assert!(w.permadeath(b) && !w.permadeath(a));
    let rev = w.barter_of(a).unwrap().offer_rev;
    for id in [a, b] {
        w.command(id, Command::BarterAccept { rev });
        w.step();
    }
    assert!(holds(&w, a, bow) && holds(&w, b, sword), "the trade went through across modes");
    // The same item is the same thing in either mode's hands: same design, same value.
    assert_eq!(item::def_id(sword), item::def_id(item::weapon(KNIGHT, 4)));
    // One account's purse and bank move between its characters of different modes.
    w.chars[a as usize].bank += 90_000;
    w.ledger.gold_minted += 90_000;
    let before = w.chars[a as usize].purse() + w.chars[b as usize].purse();
    w.move_purse(a, b);
    assert_eq!(w.chars[b as usize].purse(), before, "all of it moved to the permadeath character");
    sound(&w, "after cross-mode trade and purse");
    // Conversion mid-trade changes nothing about what is held.
    let (mut w, a, _b, sword, _) = trade();
    w.chars[a as usize].pos = lw_kernel::town::station_at(w.terrain.lobby(), lw_kernel::town::INSURANCE);
    assert!(w.switch_mode(a).is_ok() && w.chars[a as usize].converted);
    assert!(holds(&w, a, sword), "a converted character keeps its things");
    sound(&w, "after a conversion");
}

#[test]
fn the_economy_is_counted_by_mode_and_testers_are_left_out() {
    use lw_kernel::world::econ::{PERMADEATH, SOFTCORE};
    let (mut w, id, _, _) = doomed(true);
    let before = w.econ;
    // A softcore player's daily gold, a kill, and a death that destroys the pack.
    w.grant_daily(id);
    let rat = w.spawn_monster(0, 3, V2::new(w.chars[id as usize].pos.x + tiles(1), w.chars[id as usize].pos.y));
    w.strike(rat, id, 1_000_000);
    w.step();
    w.wound(id, 100_000);
    for _ in 0..TICK_HZ * 2 {
        w.step();
    }
    let (soft, hard) = (w.econ.by[SOFTCORE], w.econ.by[PERMADEATH]);
    assert!(soft.gold_made > before.by[SOFTCORE].gold_made && soft.kills == 1 && soft.deaths == 1 && soft.lost_to_death >= 2 && soft.played_secs >= 2, "{soft:?}");
    assert_eq!(hard, before.by[PERMADEATH], "nothing of it is on the other mode's line");
    println!("{}", w.econ.lines("", w.gear_held(), w.gear_where()));
    // A tester: god mode or the free shop marks the character, and nothing counts after.
    let (mut w, id, _, _) = doomed(false);
    w.mark_tester(id);
    let before = w.econ;
    w.grant_daily(id);
    let rat = w.spawn_monster(0, 3, V2::new(w.chars[id as usize].pos.x + tiles(1), w.chars[id as usize].pos.y));
    w.strike(rat, id, 1_000_000);
    w.step();
    w.wound(id, 100_000);
    for _ in 0..TICK_HZ * 2 {
        w.step();
    }
    // The statistics leave a tester out; the currency flows (ECON-011) count every gold minted,
    // testers' too, so the books stay whole.
    assert_eq!((w.econ.by, w.econ.admin_gold, w.econ.admin_items), (before.by, before.admin_gold, before.admin_items), "a tester's play is not in the statistics");
    assert!(w.legacy(id).is_plain(), "nor on the account's record");
}
