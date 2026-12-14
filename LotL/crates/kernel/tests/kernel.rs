//! Kernel guarantees, checked without a client or a network.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::grid::Grid;
use lw_kernel::harness::Harness;
use lw_kernel::market::{Market, Order, Side};
use lw_kernel::rng::{below, mix};
use lw_kernel::world::{Kind, Volley, World, NONE};

fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

fn small(seed: u64, seats: u32, visitors: u32) -> Harness {
    let mut h = Harness::new(WorldConfig::for_seats(seed, seats), pack(), visitors);
    h.audit = true;
    h
}

/// Rule 9: the same seed and inputs give the same world, bit for bit.
#[test]
fn same_seed_same_world() {
    let (mut a, mut b) = (small(7, 60, 30), small(7, 60, 30));
    for tick in 1..=secs(240) {
        a.step();
        b.step();
        if tick % 600 == 0 {
            assert_eq!(a.state_hash(), b.state_hash(), "worlds diverged by tick {tick}");
        }
    }
    let mut c = small(8, 60, 30);
    for _ in 0..secs(240) {
        c.step();
    }
    assert_ne!(a.state_hash(), c.state_hash(), "a different seed must give a different world");
}

/// Rule 8: visitors plus awake residents always equals the seat count, through heavy churn.
/// `audit` asserts the invariant every tick; this test adds short sessions to force churn.
#[test]
fn seats_stay_full_under_churn() {
    let mut h = small(11, 50, 60);
    h.script.session = (secs(20), secs(90));
    h.script.away = (secs(5), secs(40));
    for _ in 0..secs(900) {
        h.step();
        assert!(h.seats.visitors_online <= h.seats.visitor_cap);
    }
    let s = h.seats.stats;
    assert!(s.logins > 100, "expected heavy churn, saw {} logins", s.logins);
    assert!(s.logouts > 50);
    assert_eq!(s.logins - s.logouts, h.seats.visitors_online);
}

/// Rule 11: no gold or item appears or vanishes outside the ledger.
#[test]
fn ledger_conserves_value() {
    let mut h = small(3, 80, 20);
    for _ in 0..secs(1200) {
        h.step();
    }
    h.world.audit().expect("conservation");
    // Residents bring goods to the players' Market (and never buy, so with no players
    // nothing trades): goods, and gear they looted.
    let board = h.world.exchange.board(1000);
    let trades: u64 = board.iter().map(|q| q.volume).sum();
    assert_eq!(trades, 0, "only players buy");
    let listed = h.world.exchange.offers.iter().flatten().filter(|o| o.code != 0).count();
    let gear = h.world.exchange.offers.iter().flatten().any(|o| o.code != 0 && o.code & lw_kernel::town::STACKABLE == 0);
    eprintln!("market: {} things traded {trades} times; {listed} offers open; gear offered: {gear}", board.len());
    assert!(gear, "residents should offer gear");
    h.world.exchange.check().unwrap();
    assert!(h.world.ledger.gold_burned > 0, "sinks should have burned some gold");
}

/// Rule 10: a bullet's position is a pure function of its volley and the tick.
#[test]
fn bullets_are_pure_functions() {
    let v = Volley {
        origin: V2::new(tiles(50), tiles(50)),
        start: 0,
        base: 8192,
        spread: 1820,
        count: 5,
        shot: pack().shots.iter().position(|s| s.id == "fireball").unwrap() as u16,
        dmg: 1,
        owner: NONE,
        hostile: true,
        live: 31,
        flags: 0,
        stun: 0,
        life: 60,
        far: 0,
        pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0),
    };
    // The middle bullet of a fan flies along the base angle.
    assert_eq!(v.angle(2), v.base);
    // Evaluating at any age gives the same point no matter what was evaluated before.
    let direct = v.bullet_at(&pack(), 4, 30);
    for age in 0..30 {
        let _ = v.bullet_at(&pack(), 4, age);
    }
    assert_eq!(v.bullet_at(&pack(), 4, 30), direct);
    // A fireball flies straight at 9 tiles per second: after 30 ticks it is 9 tiles out.
    let d2 = direct.dist2(v.origin);
    assert!((d2 - sq(tiles(9))).abs() < sq(tiles(9)) / 500, "distance off: {d2}");
}

/// The trig tables are the one place floats touch the simulation. Pin them.
#[test]
fn trig_tables_are_pinned() {
    assert_eq!(dir(0), (16384, 0));
    assert_eq!(dir(QUARTER), (0, 16384));
    assert_eq!(dir(HALF), (-16384, 0));
    assert_eq!(atan2(tiles(1), tiles(1)), 8192);
    assert_eq!(atan2(0, -tiles(3)), HALF);
    assert_eq!(atan2(-tiles(2), 0), 49152);
    assert_eq!(table_hash(), EXPECTED_TABLE_HASH, "trig tables differ on this platform");
}
const EXPECTED_TABLE_HASH: u64 = 15062677493121245183;

#[test]
fn grid_matches_brute_force() {
    let side = tiles(128);
    let mut grid = Grid::new(side, 2);
    let pts: Vec<(u32, V2)> = (0..500u32)
        .map(|i| {
            let r = mix(i as u64);
            (i, V2::new(below(r, side as u32) as Fx, below(mix(r), side as u32) as Fx))
        })
        .collect();
    grid.rebuild(&pts);
    for probe in 0..50u64 {
        let r = mix(probe ^ 0xABCD);
        let c = V2::new(below(r, side as u32) as Fx, below(mix(r), side as u32) as Fx);
        let radius = tiles(9);
        let mut found: Vec<u32> = Vec::new();
        grid.around(c, radius, |id| {
            if pts[id as usize].1.dist2(c) <= sq(radius) {
                found.push(id);
            }
        });
        found.sort_unstable();
        let brute: Vec<u32> = pts.iter().filter(|p| p.1.dist2(c) <= sq(radius)).map(|p| p.0).collect();
        assert_eq!(found, brute);
    }
}

#[test]
fn market_price_time_priority() {
    let mut m = Market::default();
    m.fills = vec![[0; ITEM_COUNT * 2]; 4];
    let mut fills = Vec::new();
    let order = |who, qty, price, placed| Order { who, qty, price, placed };
    // Two asks at the same price: the older one fills first. A cheaper ask beats both.
    m.place(ORE, Side::Sell, order(0, 5, 10, 1), &mut fills);
    m.place(ORE, Side::Sell, order(1, 5, 10, 2), &mut fills);
    m.place(ORE, Side::Sell, order(2, 5, 8, 3), &mut fills);
    assert!(fills.is_empty());
    m.place(ORE, Side::Buy, order(3, 8, 10, 4), &mut fills);
    let got: Vec<(u32, u32, i64)> = fills.iter().map(|f| (f.seller, f.qty, f.price)).collect();
    assert_eq!(got, vec![(2, 5, 8), (0, 3, 10)]);
    assert_eq!(m.books[ORE].last, 10);
    assert_eq!(m.escrow_items(ORE), 7);
    // A bid below the best ask rests instead of trading.
    fills.clear();
    m.place(ORE, Side::Buy, order(3, 2, 9, 5), &mut fills);
    assert!(fills.is_empty());
    assert_eq!(m.best_bid(ORE), 9);
    assert_eq!(m.escrow_gold(), 18);
}

/// Rule 7 in practice: commands are refused when the rules say no, whoever sends them.
#[test]
fn commands_are_validated() {
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(1, 20), pack());
    let id = w.add_character(Kind::Visitor, 99, 0);
    w.set_online(id, true);
    // Selling goods you do not hold, and buying with gold you do not have, both do nothing.
    w.command(id, Command::Place { item: ESSENCE, side: Side::Sell, qty: 50, price: 1 });
    w.command(id, Command::Place { item: ESSENCE, side: Side::Buy, qty: 50, price: 1_000_000 });
    w.command(id, Command::Upgrade);
    w.step();
    assert!(w.exchange.offers[id as usize].iter().all(|o| o.code == 0));
    assert_eq!(w.chars[id as usize].weapon, 0);
    w.audit().expect("conservation");
}

/// The stats do what the reference formulas say, inside the running world.
#[test]
fn stats_drive_speed_fire_rate_and_defence() {
    use lw_kernel::class::*;
    use lw_kernel::world::{Input, V_EVENT};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let knight = w.add_character(Kind::Visitor, 11, KNIGHT);
    let soldier = w.add_character(Kind::Visitor, 12, SOLDIER);
    for id in [knight, soldier] {
        w.set_online(id, true);
        // The landing glade: outside the lobby, on open ground, out of reach of every camp.
        w.chars[id as usize].pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    }
    let start = w.chars[soldier as usize].pos;
    for id in [knight, soldier] {
        w.set_input(id, Input { mv: Some(0), aim: 0, fire: true, ..Input::default() });
    }
    for _ in 0..60 {
        w.step();
    }
    // Speed: two seconds of walking east covers 2 x (4 + 5.6 x SPD / 75) tiles, half as much
    // again where it is on a road.
    let c = w.chars[soldier as usize];
    let mut p = start;
    for _ in 0..60 {
        p = lw_kernel::terrain::walk_step(p, Some(0), move_speed(c.stats[SPD]), &w.terrain);
    }
    assert_eq!(c.pos, p);
    assert!(c.pos.x - start.x >= 60 * move_speed(c.stats[SPD]));
    // Dexterity: two seconds of holding fire is 2 x (1.5 + 6.5 x DEX / 75) attacks, within one.
    let expect = (60 * 256 / c.fire_period() as u32) as i64;
    assert!((c.shots as i64 - expect).abs() <= 1, "shots {} expected {}", c.shots, expect);
    assert!(c.shots as i64 >= 2 * (1500 + 6500 * c.stats[DEX] as i64 / 75) / 1000 - 1);
    // Defence: every point comes straight off a hit. The knight has 8 and 3 from worn plate;
    // the soldier has 4 and 2 from worn leather.
    assert_eq!(after_defense(20, w.chars[knight as usize].stats[DEF] as i32), 9);
    assert_eq!(after_defense(20, w.chars[soldier as usize].stats[DEF] as i32), 14);
    // An ability spends mana and starts its cooldown.
    let mp = w.chars[soldier as usize].mp;
    w.set_input(soldier, Input { aim: 0, ability: true, reach: 16, ..Input::default() });
    w.step();
    assert_eq!(w.chars[soldier as usize].mp, mp - class(SOLDIER).ability.cost as i32);
    // The soldier's is a thrown grenade: in the air first, then its fourteen shards.
    assert_eq!(w.devices.iter().filter(|d| d.live && d.owner == soldier).count(), 1);
    w.set_input(soldier, Input::default());
    let mut burst = false;
    for _ in 0..30 {
        w.step();
        burst |= w.new_volleys.iter().any(|v| v.count == 14 && v.flags & V_EVENT != 0);
    }
    assert!(burst);
}

/// The lobby and the realm, equipment, and loot: the rules a player meets first.
#[test]
fn lobby_realm_and_equipment() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 21, KNIGHT);
    w.set_online(id, true);
    let me = |w: &World| w.chars[id as usize];
    // A new character stands in the lobby wearing its class's starting gear.
    assert!(w.in_town(me(&w).pos));
    assert_eq!(me(&w).equip, item::starter(KNIGHT));
    let bare_def = stats_at(KNIGHT, 21, 1)[DEF];
    assert_eq!(me(&w).stats[DEF], bare_def + 3, "worn plate adds its Defence");

    // The portal leads to the glade; recalling leads back.
    w.command(id, Command::EnterRealm);
    w.step();
    assert!(!w.in_town(me(&w).pos) && me(&w).pos.dist2(w.terrain.realm()) < sq(tiles(22)));
    w.command(id, Command::Recall);
    w.step();
    assert!(w.in_town(me(&w).pos));

    // Taking armour off loses its bonus; a knight cannot wear a bow; rings go in the ring slot.
    w.command(id, Command::MoveItem { from: 2, to: item::AT_PACK + 3 });
    w.step();
    assert_eq!((me(&w).equip[2], me(&w).pack[3], me(&w).stats[DEF]), (0, item::armor(KNIGHT, 0), bare_def));
    // A key is not armour: swapping it into a worn slot is refused.
    w.command(id, Command::MoveItem { from: item::AT_PACK, to: 2 });
    w.step();
    assert_eq!((me(&w).equip[2], me(&w).pack[0]), (0, item::key(3)));
    w.chars[id as usize].pack[1] = item::weapon(ARCHER, 3);
    w.chars[id as usize].pack[2] = item::ring(ATT as u8, 1);
    w.command(id, Command::MoveItem { from: item::AT_PACK + 1, to: 0 });
    w.command(id, Command::MoveItem { from: item::AT_PACK + 2, to: 3 });
    w.step();
    assert_eq!(me(&w).equip[0], item::weapon(KNIGHT, 0), "the bow stays in the pack");
    assert_eq!(me(&w).equip[3], item::ring(ATT as u8, 1));
    assert_eq!(me(&w).stats[ATT], stats_at(KNIGHT, 21, 1)[ATT] + 4);

    // Dropping an item makes a bag only its owner holds; picking it up empties the bag away.
    w.command(id, Command::MoveItem { from: item::AT_PACK + 1, to: item::AT_BAG });
    w.step();
    assert_eq!((w.bags.len(), w.bags[0].owner, w.bags[0].items[0]), (1, id, item::weapon(ARCHER, 3)));
    w.command(id, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + 5 });
    w.step();
    assert!(w.bags.is_empty());
    assert_eq!(me(&w).pack[5], item::weapon(ARCHER, 3));
}

/// Any consumable goes in any quick slot, stacked up to six; the pack holds twelve and its
/// slots can be used directly (drink, equip); the Smith upgrades a weapon without losing its
/// enchantments.
#[test]
fn quick_slots_pack_and_the_smith() {
    use lw_kernel::class::*;
    use lw_kernel::item::{self, AT_PACK, AT_QUICK};
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 22, KNIGHT);
    w.set_online(id, true);
    let me = |w: &World| w.chars[id as usize];
    assert_eq!(me(&w).pack.len(), item::PACK_SLOTS);
    // A player starts with health and mana potions in the first two slots.
    assert_eq!(me(&w).quick, [(0, 5), (1, 5), (0, 0)]);
    assert_eq!(me(&w).inv[POTION], 5);

    // Onto a stack of its kind (up to six), or into an empty slot; never onto another kind.
    let pot = |k: u8| item::consumable(k);
    w.chars[id as usize].pack[11] = pot(0);
    w.chars[id as usize].pack[10] = pot(2);
    w.chars[id as usize].pack[9] = pot(3);
    w.chars[id as usize].pack[8] = pot(0);
    w.command(id, Command::MoveItem { from: AT_PACK + 11, to: AT_QUICK });
    w.command(id, Command::MoveItem { from: AT_PACK + 10, to: AT_QUICK + 1 });
    w.command(id, Command::MoveItem { from: AT_PACK + 9, to: AT_QUICK + 2 });
    w.command(id, Command::MoveItem { from: AT_PACK + 8, to: AT_QUICK });
    w.step();
    assert_eq!(me(&w).quick, [(0, 6), (1, 5), (3, 1)]);
    assert_eq!((me(&w).pack[11], me(&w).pack[10], me(&w).pack[9], me(&w).pack[8]), (0, pot(2), 0, pot(0)));
    assert_eq!(me(&w).inv[POTION], 6);
    // Quick slot to quick slot: different kinds swap; one comes out into the pack.
    w.command(id, Command::MoveItem { from: AT_QUICK, to: AT_QUICK + 1 });
    w.command(id, Command::MoveItem { from: AT_QUICK + 1, to: AT_PACK + 11 });
    w.step();
    assert_eq!(me(&w).quick, [(1, 5), (0, 5), (3, 1)]);
    assert_eq!((me(&w).pack[11], me(&w).inv[POTION]), (pot(0), 5));

    // Drinking: from whatever slot holds it, by slot or by kind.
    w.command(id, Command::EnterRealm);
    w.step();
    w.chars[id as usize].hp = 10;
    w.chars[id as usize].mp = 0;
    w.command(id, Command::UseQuick(1));
    w.command(id, Command::UseQuick(0));
    w.command(id, Command::UseTincture(1));
    w.step();
    assert!(me(&w).hp > 10 && me(&w).mp > 0);
    assert_eq!(me(&w).quick, [(1, 4), (0, 4), (3, 0)]);
    assert_eq!(me(&w).inv[POTION], 4);
    assert!(me(&w).status[lw_kernel::status::ARMORED as usize] > 0);
    // A pack slot used directly: a potion is drunk, gear is put on (what was worn goes back).
    w.chars[id as usize].hp = 10;
    w.chars[id as usize].potion_cd = 0;
    w.command(id, Command::UseItem { slot: 11 });
    let spare = item::weapon(KNIGHT, 3);
    let worn = me(&w).equip[0];
    w.chars[id as usize].pack[5] = spare;
    w.command(id, Command::UseItem { slot: 5 });
    w.step();
    assert!(me(&w).hp > 10);
    assert_eq!((me(&w).pack[11], me(&w).equip[0], me(&w).pack[5]), (0, spare, worn));
    w.command(id, Command::Recall);
    w.step();

    w.audit().expect("potions moved in and out of quick slots are all accounted for");
}

/// Dungeons: a key opens a portal, the portal leads to a private pocket of the map, portals
/// run out, and an abandoned or expired instance closes and frees its pocket.
#[test]
fn dungeon_portals_open_lead_somewhere_and_expire() {
    use lw_kernel::dungeon::*;
    use lw_kernel::item;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 31, 1);
    w.set_online(id, true);
    assert_eq!(w.chars[id as usize].pack[0], item::key(3), "a new character starts with one key");
    // A key does nothing in the hideout (in Pocket Dim it works: see
    // `keys_work_in_pocket_dim_and_the_way_out_leads_home`).
    let lobby = w.chars[id as usize].pos;
    w.chars[id as usize].pos = w.terrain.pockets[w.terrain.hideout_slot()].entrance;
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert!(w.portals.is_empty());
    w.chars[id as usize].pos = lobby;
    // In the realm it opens a portal where the character stands, and is used up.
    w.command(id, Command::EnterRealm);
    w.step();
    let stood = w.chars[id as usize].pos;
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!((w.portals.len(), w.portals[0].pos, w.portals[0].dungeon), (1, stood, 3));
    let reachable = |w: &World, pocket: usize| w.portals.iter().any(|p| p.pocket as usize == pocket);
    assert_eq!(w.chars[id as usize].pack[0], 0);
    let pocket = w.portals[0].pocket as usize;
    let first = w.instances[pocket].first as usize;
    assert!(w.instances[pocket].open);
    assert_eq!(w.monsters[first + MINIONS].kind, pack().dungeon(3).boss);
    assert!(w.monsters[first..=first + MINIONS].iter().all(|m| m.respawn_at == 0 && m.tier == pack().dungeon(3).tier));
    // Stepping through leads to that pocket's entrance.
    w.command(id, Command::EnterRealm);
    w.step();
    assert_eq!(w.terrain.pocket_at(w.chars[id as usize].pos), Some(pocket));
    // The instance is not part of the realm: from the realm, its ground does not exist.
    let inside = w.chars[id as usize].pos;
    assert_eq!(w.terrain.seen(inside.x >> 12, inside.y >> 12, lw_kernel::terrain::Space::Realm(0)), lw_kernel::terrain::OCEAN);
    assert_eq!(w.players_in(pocket), 1);
    // The way out leads back to where the portal stood, and the portal leads back in.
    w.command(id, Command::EnterRealm);
    w.step();
    assert_eq!(w.chars[id as usize].pos, stood);
    w.command(id, Command::EnterRealm);
    w.step();
    assert_eq!(w.terrain.pocket_at(w.chars[id as usize].pos), Some(pocket));
    // A full instance turns the next player away.
    let late = w.add_character(Kind::Visitor, 32, 2);
    w.set_online(late, true);
    w.chars[late as usize].pos = stood;
    let crowd: Vec<u32> = (0..PLAYER_CAP as u64 - 1).map(|k| w.add_character(Kind::Visitor, 100 + k, 0)).collect();
    for &c in &crowd {
        w.set_online(c, true);
        w.chars[c as usize].pos = inside;
    }
    w.command(late, Command::EnterRealm);
    w.step();
    assert_eq!(w.terrain.pocket_at(w.chars[late as usize].pos), None, "fifty are inside already");
    for &c in &crowd {
        w.set_online(c, false);
    }
    w.set_online(late, false);
    // The portal runs out, but the instance stays while someone is inside.
    for _ in 0..secs(KEYED_SECS + 2) {
        w.chars[id as usize].hp = 9999;
        w.step();
    }
    assert!(!reachable(&w, pocket) && w.instances[pocket].open);
    // When the instance closes, whoever is inside is put back where they came in.
    w.instances[pocket].close_at = w.tick;
    for _ in 0..secs(2) {
        w.step();
    }
    assert_eq!(w.chars[id as usize].pos, stood);
    // Recalling still leads to the lobby, from anywhere.
    w.command(id, Command::Recall);
    w.step();
    assert!(w.in_town(w.chars[id as usize].pos));
    // (A standing portal's site may claim the freed pocket at once, as a different dungeon.)
    let inst = w.instances[pocket];
    assert!(!inst.open || inst.dungeon != 3);
    assert!(inst.open || w.monsters[first..=first + MINIONS].iter().all(|m| m.respawn_at == u32::MAX));
    // Standing portals appear at the sites the seed chose.
    assert!(!w.sites.is_empty());
    for _ in 0..secs(30) {
        w.step();
    }
    assert!(w.portals.iter().any(|p| w.sites.iter().any(|s| s.pos == p.pos && s.dungeon == p.dungeon)));
}

/// What the editor's arena relies on: an enemy can be put into a running world, it fights
/// with the content the world holds, and that content can be swapped between ticks.
#[test]
fn spawned_enemies_follow_the_content_they_are_given() {
    use lw_kernel::content::Content;
    let mut content = Content::shipped();
    let mut w = World::new(WorldConfig { seed: 7, seats: 0, side_tiles: 160, camps: 0 }, std::sync::Arc::new(content.clone()));
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, 1);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.terrain.realm();
    let kind = content.monsters.iter().position(|m| m.id == "the-bruiser").unwrap() as u16;
    let before = w.monsters.len();
    let m = w.spawn_monster(kind, 3, V2::new(w.terrain.realm().x, w.terrain.realm().y - tiles(3))) as usize;
    assert_eq!((w.monsters.len(), w.monsters[m].kind), (before + 1, kind));
    for _ in 0..secs(4) {
        w.step();
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
    }
    assert!(w.monsters[m].target == id && w.monsters[m].volleys > 0, "it noticed the player and attacked");
    // Edit it: it now stands still and fires nothing. The same monster obeys at once.
    let def = &mut content.monsters[kind as usize];
    def.phases[0].movement = lw_kernel::monster::Move::Still;
    def.phases[0].attacks.clear();
    content.link().unwrap();
    w.content = std::sync::Arc::new(content);
    w.volleys.clear();
    let (pos, fired) = (w.monsters[m].pos, w.monsters[m].volleys);
    for _ in 0..secs(3) {
        w.step();
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
    }
    assert_eq!((w.monsters[m].pos, w.monsters[m].volleys), (pos, fired));
    // Killed, it stays dead: nothing spawned by hand comes back.
    w.monsters[m].hp = 1;
    let sword = w.content.player_shots[1];
    w.volleys.push(Volley { origin: pos, start: w.tick, base: 0, spread: 0, count: 1, shot: sword, dmg: 500, owner: id, hostile: false, live: 1, flags: 0, stun: 0, life: 30, far: 0, pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0) });
    for _ in 0..secs(30) {
        w.step();
    }
    assert_ne!(w.monsters[m].respawn_at, 0);
}

/// No Wilderness (Austin, 2026-12-14): PvP is off everywhere (`PVP_ENABLED`), and teleports
/// work the same in every ring: R home whenever, then `TELEPORT_COOLDOWN` (10 s) before the
/// next teleport, home or to a friend. A fight does not hold anyone back.
#[test]
fn a_waystone_works_once_reached_in_its_realm_and_is_forgotten_when_the_realm_closes() {
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let a = w.add_character(Kind::Visitor, 77, lw_kernel::class::ARCHER);
    w.set_online(a, true);
    for m in &mut w.monsters {
        m.respawn_at = u32::MAX;
    }
    let k = 1;
    assert!(w.dev_open_realm(k));
    let stones: Vec<_> = w.terrain.realm_waystones(k).copied().collect();
    assert!(!stones.is_empty(), "realm {k} has waystones");
    let away = w.terrain.realm_center(k);
    w.chars[a as usize].pos = away;
    w.step();
    assert_eq!(w.waystones_reached(a), 0);
    // Not reached yet: no teleport there.
    assert!(w.waystone_check(a, 0).is_err());
    w.command(a, Command::Waystone { index: 0 });
    w.step();
    assert!(w.chars[a as usize].pos.dist2(stones[0].landing()) > (tiles(5) as i64).pow(2));
    // Walk up to it (stand by it for a few ticks): it works from now on in this realm.
    w.chars[a as usize].pos = stones[0].landing();
    for _ in 0..6 {
        w.step();
    }
    assert_eq!(w.waystones_reached(a) & 1, 1);
    // From anywhere else in the realm, a click takes you there, then the cooldown runs.
    w.chars[a as usize].pos = away;
    w.step();
    assert!(w.waystone_check(a, 0).is_ok());
    w.command(a, Command::Waystone { index: 0 });
    w.step();
    assert!(w.chars[a as usize].pos.dist2(stones[0].landing()) <= (tiles(1) as i64).pow(2), "landed by the stone");
    assert!(w.chars[a as usize].tp_ready > w.tick);
    w.chars[a as usize].pos = away;
    w.step();
    assert_eq!(w.waystone_check(a, 0), Err("You can teleport again in a moment."));
    // Not from Pocket Dim (it is out in a realm that they work).
    w.chars[a as usize].tp_ready = 0;
    w.command(a, Command::Recall);
    w.step();
    assert!(w.waystone_check(a, 0).is_err() && w.waystones_reached(a) == 0);
    // The realm closes; its next island is a new one: nothing reached there any more.
    let old = w.terrain.realm_seeds[k];
    assert!(w.dev_close_realm(k));
    while !w.realm_ready(k) {
        w.step();
    }
    assert!(w.dev_open_realm(k));
    assert_ne!(w.terrain.realm_seeds[k], old);
    w.chars[a as usize].pos = w.terrain.realm_center(k);
    for _ in 0..6 {
        w.step();
    }
    assert_eq!(w.waystones_reached(a), 0, "found afresh in every new realm");
    assert!(w.waystone_check(a, 0).is_err());
}

#[test]
fn no_pvp_anywhere_and_every_teleport_waits_the_same_cooldown() {
    use lw_kernel::class::*;
    use lw_kernel::world::{Command, Input};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let ids: Vec<u32> = (0..3).map(|i| w.add_character(Kind::Visitor, 40 + i, ARCHER)).collect();
    let (a, b, c) = (ids[0], ids[1], ids[2]);
    for &id in &ids {
        w.set_online(id, true);
    }
    // No monsters: this is about players.
    for m in &mut w.monsters {
        m.respawn_at = u32::MAX;
    }
    let realm = w.terrain.realm();
    let put = |w: &mut World, id: u32, p: V2| {
        let ch = &mut w.chars[id as usize];
        ch.pos = p;
        ch.hp = ch.max_hp();
    };
    let fire_at = |w: &mut World, from: u32, to: u32| {
        let (p, q) = (w.chars[from as usize].pos, w.chars[to as usize].pos);
        w.set_input(from, Input { aim: p.angle_to(q), fire: true, ..Input::default() });
        for _ in 0..secs(1) {
            for &id in &[a, b, c] {
                w.chars[id as usize].hp = w.chars[id as usize].max_hp();
            }
            w.step();
        }
        w.set_input(from, Input::default());
    };

    // Near the middle and far out in the outer rings alike, shots pass through other players.
    for at in [V2::new(realm.x + w.terrain.scorch - tiles(10), realm.y), V2::new(realm.x + w.terrain.scorch + tiles(4), realm.y)] {
        put(&mut w, a, at);
        put(&mut w, b, V2::new(at.x + tiles(3), at.y));
        let hits = w.chars[b as usize].hits_taken;
        fire_at(&mut w, a, b);
        assert_eq!(w.chars[b as usize].foe, NONE);
        assert_eq!(w.chars[b as usize].hits_taken, hits);
    }

    // B, out in the outer rings and just hit, goes home at once...
    let hit_now = w.tick;
    w.chars[b as usize].last_hit = hit_now;
    w.command(b, Command::Recall);
    w.step();
    assert!(w.in_town(w.chars[b as usize].pos), "a fight holds nobody back");
    assert_eq!(TELEPORT_COOLDOWN, secs(10));
    // ...then waits TELEPORT_COOLDOWN before the next teleport: to C, out in the realm.
    put(&mut w, c, V2::new(realm.x + tiles(30), realm.y));
    assert!(w.teleport_check(b, c).is_err(), "inside the cooldown");
    w.command(b, Command::TeleportTo { target: c });
    w.step();
    assert!(w.in_town(w.chars[b as usize].pos));
    while w.tick < w.chars[b as usize].tp_ready {
        w.step();
    }
    w.command(b, Command::TeleportTo { target: c });
    w.step();
    assert!(w.chars[b as usize].pos.dist2(w.chars[c as usize].pos) < (tiles(3) as i64).pow(2), "once it ran out");
    // And that teleport starts the cooldown again, for R home as well.
    w.command(b, Command::Recall);
    w.step();
    assert!(!w.in_town(w.chars[b as usize].pos));
}

/// Monsters put in one spot spread out instead of stacking into one sprite.
#[test]
fn monsters_do_not_stack() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let spot = V2::new(w.terrain.realm().x + tiles(10), w.terrain.realm().y + tiles(10));
    let ids: Vec<u32> = (0..6).map(|_| w.spawn_monster(0, 1, spot)).collect();
    // Somebody near enough to see it (out of their aggro range): unwatched monsters just rest.
    let watcher = w.add_character(Kind::Visitor, 7, 0);
    w.set_online(watcher, true);
    for _ in 0..secs(10) {
        w.chars[watcher as usize].pos = V2::new(spot.x + tiles(24), spot.y);
        w.step();
    }
    for (i, &a) in ids.iter().enumerate() {
        for &b in &ids[i + 1..] {
            let d2 = w.monsters[a as usize].pos.dist2(w.monsters[b as usize].pos);
            assert!(d2 >= sq(tiles(1) / 2), "monsters {a} and {b} are still on top of each other");
        }
    }
}

/// Residents walk to the lobby's portal and step through it (no teleporting from wherever
/// they stand), and a crowd dropped on one spot spreads out instead of staying stacked.
#[test]
fn residents_walk_to_the_portal_and_keep_apart() {
    let mut h = small(21, 40, 0);
    let town = h.world.town;
    for c in h.world.chars.iter_mut() {
        c.pos = town;
    }
    let portal = h.world.terrain.portal();
    let reach = lw_kernel::terrain::PORTAL_RADIUS + tiles(1);
    let mut was: Vec<V2> = h.world.chars.iter().map(|c| c.pos).collect();
    let (mut through, mut spread_checked) = (0, false);
    for tick in 1..=secs(40) {
        h.step();
        for (i, c) in h.world.chars.iter().enumerate() {
            if h.world.in_town(was[i]) && !h.world.in_town(c.pos) && c.dead_until == 0 {
                assert!(was[i].dist2(portal) <= sq(reach), "a resident left town {} tiles from the portal", (was[i].dist2(portal) as f64).sqrt() / ONE as f64);
                through += 1;
            }
            was[i] = c.pos;
        }
        if tick == secs(3) {
            // Everyone started on one spot; by now nobody in town is still inside anyone else.
            let inside: Vec<V2> = h.world.chars.iter().filter(|c| h.world.in_town(c.pos)).map(|c| c.pos).collect();
            let close = inside.iter().enumerate().flat_map(|(i, a)| inside[i + 1..].iter().map(move |b| a.dist2(*b))).filter(|&d| d < sq(tenths(4))).count();
            assert!(inside.len() > 10, "most residents should still be in town at 3 s");
            assert_eq!(close, 0, "{close} pairs of residents are still stacked");
            spread_checked = true;
        }
    }
    assert!(spread_checked);
    assert!(through >= 20, "only {through} residents went through the portal");
}

/// Monsters roam whole danger rings, and come back from death somewhere else in their ring,
/// never where a player could see them appear.
#[test]
fn monsters_respawn_out_of_sight_across_their_ring() {
    use lw_kernel::class::*;
    use lw_kernel::terrain;
    use lw_kernel::world::ROAMER;
    let mut w = World::new(WorldConfig::for_seats(9, 400), pack());
    // Every ring from 1 to 10 has its roamers, each standing in its own ring.
    for tier in 1..=MAX_TIER {
        let n = w.monsters.iter().filter(|m| m.camp == ROAMER && m.tier == tier && m.respawn_at == 0).count();
        assert!(n > 0, "ring {tier} has no monsters");
    }
    assert!(w.monsters.iter().filter(|m| m.camp == ROAMER && m.respawn_at == 0).all(|m| w.terrain.ring(m.pos) == m.tier && !terrain::blocked(w.terrain.at(m.pos))));
    // A player stands in ring 2; every roamer of ring 2 dies at once.
    let id = w.add_character(Kind::Visitor, 3, KNIGHT);
    w.set_online(id, true);
    let ring2 = w.monsters.iter().find(|m| m.camp == ROAMER && m.tier == 2 && m.respawn_at == 0).unwrap().pos;
    w.chars[id as usize].pos = ring2;
    let tick = w.tick;
    let mut dead = Vec::new();
    for (i, m) in w.monsters.iter_mut().enumerate() {
        if m.camp == ROAMER && m.tier == 2 {
            (m.respawn_at, m.target) = (tick + 2, NONE);
            dead.push(i);
        }
    }
    for _ in 0..4 {
        w.chars[id as usize].pos = ring2;
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
    }
    let back: Vec<_> = dead.iter().map(|&i| w.monsters[i]).filter(|m| m.respawn_at == 0).collect();
    assert!(back.len() * 10 >= dead.len() * 9, "most come back at once: {} of {}", back.len(), dead.len());
    for m in &back {
        assert!(m.pos.dist2(ring2) >= sq(SPAWN_HIDE), "a monster appeared in sight of the player");
        assert_eq!(w.terrain.ring(m.pos), 2);
    }
    // They do not all come back where they were: spots are picked across the ring.
    let spread = back.iter().map(|m| (m.pos.angle_to(w.terrain.realm()) >> 12) as u8).collect::<std::collections::BTreeSet<_>>();
    assert!(spread.len() >= 8, "spawns should spread round the ring, saw {} sixteenths", spread.len());
}

/// A lair's boss ignores players outside its walls (it cannot be dragged through them), and
/// fights whoever comes into its room without ever leaving it.
#[test]
fn lair_bosses_wait_in_their_room() {
    use lw_kernel::class::*;
    use lw_kernel::terrain::{in_room, LAIR_HALF};
    use lw_kernel::world::Input;
    let mut w = World::new(WorldConfig::for_seats(9, 400), pack());
    let boss = w.monsters.iter().position(|m| m.pocket == 255 && w.content.monster(m.kind).boss).expect("the realm has lair bosses");
    let home = w.monsters[boss].home;
    assert!(w.terrain.lair_at(home).is_some());
    let id = w.add_character(Kind::Visitor, 3, ARCHER);
    w.set_online(id, true);
    let hold = |w: &mut World, p: V2, ticks: u32| {
        for _ in 0..ticks {
            let c = &mut w.chars[id as usize];
            (c.pos, c.hp) = (p, c.max_hp());
            w.step();
        }
    };
    // Just outside the wall, well within its sight range: nothing.
    let outside = V2::new(home.x, home.y - LAIR_HALF - tiles(3));
    hold(&mut w, outside, secs(5));
    assert_eq!(w.monsters[boss].target, NONE);
    // Shooting it from outside does not pull it out either.
    let aim = outside.angle_to(home);
    w.set_input(id, Input { aim, fire: true, ..Input::default() });
    hold(&mut w, outside, secs(3));
    w.set_input(id, Input::default());
    assert_eq!(w.monsters[boss].target, NONE);
    assert!(in_room(home, LAIR_HALF, w.monsters[boss].pos));
    // Inside: it fights, and stays in the room while the player runs about at the door.
    let inside = V2::new(home.x + tiles(5), home.y + tiles(1));
    hold(&mut w, inside, secs(3));
    assert_eq!(w.monsters[boss].target, id);
    for _ in 0..secs(10) {
        hold(&mut w, inside, 1);
        assert!(in_room(home, LAIR_HALF, w.monsters[boss].pos), "the boss left its room");
    }
    // Standing in a doorway, on the wall line, is not leaving: it keeps fighting.
    let door = V2::new(home.x, home.y - LAIR_HALF - ONE);
    w.monsters[boss].hp = w.monsters[boss].max_hp(&w.content) / 2;
    hold(&mut w, door, secs(3));
    assert_eq!(w.monsters[boss].target, id, "it gave up on a player in its doorway");
    let gone = V2::new(home.x, home.y - LAIR_HALF - tiles(6));
    hold(&mut w, gone, secs(2));
    assert_eq!(w.monsters[boss].target, NONE, "it lets go once the player has left");
    // And it does not heal the moment they step out: only after a while without a fight.
    let hurt = w.monsters[boss].hp;
    hold(&mut w, gone, secs(4));
    assert!(w.monsters[boss].hp <= hurt + w.monsters[boss].max_hp(&w.content) / 20, "it healed at once");
    hold(&mut w, gone, secs(12));
    assert!(w.monsters[boss].hp > hurt, "it never healed");
}

/// A dungeon boss keeps fighting a player anywhere in its hall, pillars and side walls
/// included (Warlord Gorrak gave up and went home to heal when a player stood by the posts at
/// the sides of his hall, Austin 2026-12-13), and lets go only once they leave it.
#[test]
fn dungeon_bosses_fight_across_their_whole_hall() {
    use lw_kernel::config::DUNGEON_ROOM_HALF;
    use lw_kernel::dungeon::*;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 31, 1);
    w.set_online(id, true);
    w.command(id, Command::EnterRealm);
    w.step();
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    let pocket = w.portals[0].pocket as usize;
    let boss = w.instances[pocket].first as usize + MINIONS;
    w.command(id, Command::EnterRealm);
    w.step();
    let home = w.monsters[boss].home;
    let hold = |w: &mut World, p: V2, ticks: u32| {
        for _ in 0..ticks {
            let c = &mut w.chars[id as usize];
            (c.pos, c.hp) = (p, 9999);
            w.step();
        }
    };
    hold(&mut w, V2::new(home.x + tiles(4), home.y + tiles(2)), secs(2));
    assert_eq!(w.monsters[boss].target, id);
    // Out at the sides of the widest halls (16 tiles from the boss), and a step past them.
    for side in [-1, 1] {
        hold(&mut w, V2::new(home.x + side * (DUNGEON_ROOM_HALF + ONE), home.y + tiles(3)), secs(4));
        assert_eq!(w.monsters[boss].target, id, "the boss gave up on a player at the side of its hall");
    }
    hold(&mut w, V2::new(home.x, home.y + DUNGEON_ROOM_HALF + tiles(8)), secs(2));
    assert_eq!(w.monsters[boss].target, NONE, "it lets go once the player has left the hall");
}

/// A monster chasing a player round a wall finds its way instead of grinding into the wall.
#[test]
fn monsters_path_around_walls() {
    use lw_kernel::class::*;
    use lw_kernel::terrain::{GRASS, WALL};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    for m in &mut w.monsters {
        m.respawn_at = u32::MAX;
    }
    // A clearing with a long wall across it.
    let (x0, y0) = ((w.terrain.realm().x >> FX_SHIFT) + 30, (w.terrain.realm().y >> FX_SHIFT) - 15);
    for y in y0..y0 + 30 {
        for x in x0..x0 + 30 {
            w.terrain.set_tile(x, y, if y == y0 + 15 && (x0 + 3..x0 + 27).contains(&x) { WALL } else { GRASS });
        }
    }
    let at = |x: i32, y: i32| V2::new(tiles(x) + ONE / 2, tiles(y) + ONE / 2);
    let kind = w.content.monsters.iter().position(|m| m.id == "grey-wolf").unwrap() as u16;
    let mon = w.spawn_monster(kind, 1, at(x0 + 15, y0 + 10)) as usize;
    let id = w.add_character(Kind::Visitor, 3, KNIGHT);
    w.set_online(id, true);
    let me = at(x0 + 15, y0 + 22);
    // It knows of the player (as if hit by it) but a wall stands between them.
    w.monsters[mon].target = id;
    for _ in 0..secs(25) {
        let c = &mut w.chars[id as usize];
        (c.pos, c.hp) = (me, c.max_hp());
        w.step();
        if w.monsters[mon].pos.dist2(me) < sq(tiles(6)) {
            return;
        }
    }
    panic!("the monster never got round the wall: at {:?}", (w.monsters[mon].pos.x >> FX_SHIFT, w.monsters[mon].pos.y >> FX_SHIFT));
}

/// The hideout, its bank chests, the shop and the Grand Exchange, end to end: every coin and
/// potion is accounted for throughout.
#[test]
fn hideout_bank_shop_and_exchange() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::town::{self, Station};
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let (a, b) = (w.add_character(Kind::Visitor, 31, KNIGHT), w.add_character(Kind::Visitor, 32, ARCHER));
    for id in [a, b] {
        w.set_online(id, true);
        // Players start with no gold: give them the old starting purse to trade with.
        w.chars[id as usize].bank += 300_000;
        w.ledger.gold_minted += 300_000;
    }
    let run = |w: &mut World, id: u32, cmd: Command| {
        w.command(id, cmd);
        w.step();
        w.audit().expect("conservation");
    };
    // Through the hideout portal: a room of your own, safe, with the way out where you arrive.
    w.chars[a as usize].pos = town::station_at(w.town, town::HIDEOUT_PORTAL);
    run(&mut w, a, Command::EnterRealm);
    let at = w.chars[a as usize].pos;
    assert!(w.terrain.in_hideout(at) && w.in_town(at));
    // A chest: what is in the pack goes in, and comes back out; only at that chest.
    let key = w.chars[a as usize].pack[0];
    assert_ne!(key, 0);
    run(&mut w, a, Command::Vault { slot: 3, pack: 0, into_bank: true });
    assert_eq!(w.chars[a as usize].pack[0], key, "not standing at the chest");
    w.chars[a as usize].pos = w.terrain.chest(0);
    assert_eq!(w.terrain.station_near(w.chars[a as usize].pos), Some(Station::Chest(0)));
    assert_eq!(w.vaults[a as usize].len(), town::VAULT_START);
    run(&mut w, a, Command::Vault { slot: 9, pack: 0, into_bank: true });
    assert_eq!(w.chars[a as usize].pack[0], key, "past the end of an 8-slot bank");
    run(&mut w, a, Command::Vault { slot: 7, pack: 0, into_bank: true });
    run(&mut w, a, Command::VaultSwap { a: 7, b: 3 });
    assert_eq!((w.chars[a as usize].pack[0], w.vaults[a as usize][3]), (0, key as u64));
    // 255 means the first free slot: out to the pack and back in again.
    run(&mut w, a, Command::Vault { slot: 3, pack: 255, into_bank: false });
    assert_eq!(w.chars[a as usize].pack[0], key);
    run(&mut w, a, Command::Vault { slot: 255, pack: 0, into_bank: true });
    assert_eq!(w.vaults[a as usize][0], key as u64);
    run(&mut w, a, Command::Vault { slot: 0, pack: 0, into_bank: true });
    run(&mut w, a, Command::Vault { slot: 3, pack: 0, into_bank: true });
    // Wearing straight from the bank: the worn weapon and a banked one change places; a key
    // does not fit the weapon slot; the bank slot that held nothing takes what is worn.
    let weapon = w.chars[a as usize].equip[0];
    assert_ne!(weapon, 0);
    run(&mut w, a, Command::VaultWear { slot: 3, worn: 0 });
    assert_eq!(w.chars[a as usize].equip[0], weapon, "a key is not a weapon");
    run(&mut w, a, Command::VaultWear { slot: 5, worn: 0 });
    assert_eq!((w.chars[a as usize].equip[0], w.vaults[a as usize][5]), (0, weapon));
    run(&mut w, a, Command::VaultWear { slot: 5, worn: 0 });
    assert_eq!((w.chars[a as usize].equip[0], w.vaults[a as usize][5]), (weapon, 0));
    // Eight more slots for 500 gold (burned), and a bank expansion token gives eight more.
    let bank = w.chars[a as usize].bank;
    run(&mut w, a, Command::VaultUpgrade);
    assert_eq!(w.vaults[a as usize].len(), town::VAULT_START, "the starting gold is not enough");
    w.chars[a as usize].bank += town::VAULT_UPGRADE_PRICE;
    w.ledger.gold_minted += town::VAULT_UPGRADE_PRICE;
    run(&mut w, a, Command::VaultUpgrade);
    assert_eq!((w.vaults[a as usize].len(), w.chars[a as usize].bank), (16, bank));
    w.chars[a as usize].pack[5] = item::BANK_EXPANSION as item::Gear;
    run(&mut w, a, Command::UseItem { slot: 5 });
    assert_eq!((w.vaults[a as usize].len(), w.chars[a as usize].pack[5]), (24, 0));
    let key_slot = 3;
    assert_eq!(w.vaults[a as usize][key_slot], key as u64);
    // Recall from the hideout lands in the lobby.
    run(&mut w, a, Command::Recall);
    assert!(w.terrain.in_lobby(w.chars[a as usize].pos));

    // The shop: potions and gear for gold, and it never buys anything back.
    w.ledger.gold_minted += 1_000_000 - w.chars[a as usize].bank;
    w.chars[a as usize].bank = 1_000_000;
    let bank = w.chars[a as usize].bank;
    let potions = w.chars[a as usize].inv[POTION];
    let potion = town::stackable(POTION);
    run(&mut w, a, Command::ShopBuy { code: potion, qty: 4 });
    assert_eq!((w.chars[a as usize].bank, w.chars[a as usize].inv[POTION]), (bank - 4 * town::SHOP_POTION_PRICE, potions + 4));
    let sword = item::weapon(KNIGHT, 1);
    let each = town::shop_cost(sword, &w.content.dungeons).unwrap();
    run(&mut w, a, Command::ShopBuy { code: sword, qty: 1 });
    assert_eq!(w.chars[a as usize].pack[0], sword);
    assert_eq!(w.chars[a as usize].bank, bank - 4 * town::SHOP_POTION_PRICE - each);
    run(&mut w, a, Command::ShopBuy { code: item::weapon(KNIGHT, 6), qty: 1 });
    assert_eq!(w.chars[a as usize].bank, bank - 4 * town::SHOP_POTION_PRICE - each, "too dear: nothing happens");
    run(&mut w, a, Command::ShopBuy { code: item::GOLD_POUCH as u64, qty: 1 });
    assert_eq!(w.chars[a as usize].bank, bank - 4 * town::SHOP_POTION_PRICE - each, "the pouch is not for sale");
    run(&mut w, a, Command::ShopBuy { code: sword, qty: 1 });
    assert_eq!((w.chars[a as usize].bank, w.chars[a as usize].pack[1]), (bank - 4 * town::SHOP_POTION_PRICE - 2 * each, sword));

    // Coins are a stack in the pack (Austin): carried coins stay carried, the bank is spent
    // first and the pack after, and coins never go on the ground.
    w.chars[b as usize].pack[7] = item::coins(5000);
    w.ledger.gold_minted += 5000;
    let bb = w.chars[b as usize].bank;
    for _ in 0..TICK_HZ {
        w.step();
    }
    assert_eq!((w.chars[b as usize].pack[7], w.chars[b as usize].bank), (item::coins(5000), bb));
    assert_eq!(w.chars[b as usize].purse(), bb + 5000);
    {
        let c = &mut w.chars[b as usize];
        assert!(!c.pay(bb + 5001), "not more than both hold");
        assert!(c.pay(bb + 1000));
        assert_eq!((c.bank, c.pack[7]), (0, item::coins(4000)), "the bank first, then the pack");
        w.ledger.gold_burned += bb + 1000;
    }
    w.audit().unwrap();
    // Two stacks dragged together join; onto the ground they do not go.
    w.chars[b as usize].pack[8] = item::coins(600);
    w.ledger.gold_minted += 600;
    run(&mut w, b, Command::MoveItem { from: item::AT_PACK + 8, to: item::AT_PACK + 7 });
    assert_eq!((w.chars[b as usize].pack[7], w.chars[b as usize].pack[8]), (item::coins(4600), 0));
    run(&mut w, b, Command::MoveItem { from: item::AT_PACK + 7, to: item::AT_BAG });
    assert_eq!(w.chars[b as usize].pack[7], item::coins(4600), "coins never go into a bag");
    w.audit().unwrap();
    // Give b back its bank for the trades below.
    w.chars[b as usize].bank = bb;
    w.ledger.gold_minted += bb;

    // The Grand Exchange: a sells the sword at 200, b bids 260 for it and pays 200.
    run(&mut w, a, Command::Offer { slot: 0, code: sword as u64, buy: false, qty: 1, price: 200 });
    assert_eq!(w.chars[a as usize].pack[0], 0, "the sword is held by the exchange");
    let bb = w.chars[b as usize].bank;
    run(&mut w, b, Command::Offer { slot: 2, code: sword as u64, buy: true, qty: 1, price: 260 });
    assert_eq!(w.chars[b as usize].bank, bb - 260);
    run(&mut w, b, Command::Collect { slot: 2 });
    assert_eq!(w.chars[b as usize].bank, bb - 200);
    assert!(w.chars[b as usize].pack.contains(&sword));
    let ab = w.chars[a as usize].bank;
    run(&mut w, a, Command::Collect { slot: 0 });
    assert_eq!(w.chars[a as usize].bank, ab + 200 - 4, "2% tax");
    assert_eq!(w.exchange.offers[a as usize][0].code, 0, "a collected offer frees its slot");
    // Ore trades by the stack (phase 7): 70 of a's 120 silver ore listed, b buys 50, a takes
    // the unsold 20 back; the counts add up and nothing else in either pack moves.
    let ore = |w: &World, who: u32| item::id_total(&w.chars[who as usize].pack, item::base(item::ore(2, 1)));
    w.chars[a as usize].pack[5] = item::ore(2, 120);
    let listed = item::ore(2, 120);
    assert!(town::tradeable(town::plain(listed)) && town::plain(listed) == town::plain(item::ore(2, 3)));
    run(&mut w, a, Command::Offer { slot: 0, code: listed, buy: false, qty: 70, price: 30 });
    assert_eq!(ore(&w, a), 50, "seventy are held by the Market");
    run(&mut w, a, Command::Offer { slot: 3, code: listed, buy: false, qty: 51, price: 30 });
    assert_eq!((ore(&w, a), w.exchange.offers[a as usize][3].code), (50, 0), "more than it has is refused");
    let (ab, bb) = (w.chars[a as usize].bank, w.chars[b as usize].bank);
    run(&mut w, b, Command::Offer { slot: 2, code: town::plain(listed), buy: true, qty: 50, price: 30 });
    run(&mut w, b, Command::Collect { slot: 2 });
    assert_eq!((ore(&w, b), w.chars[b as usize].bank), (50, bb - 1500));
    run(&mut w, a, Command::AbortOffer { slot: 0 });
    run(&mut w, a, Command::Collect { slot: 0 });
    assert_eq!((ore(&w, a), w.chars[a as usize].bank, w.exchange.offers[a as usize][0].code), (70, ab + 1500 - town::tax(30, 50), 0));
    w.chars[a as usize].pack[5] = 0;
    for k in 0..item::PACK_SLOTS {
        if item::resource_of(w.chars[b as usize].pack[k]).is_some() {
            w.chars[b as usize].pack[k] = 0;
        }
        if item::resource_of(w.chars[a as usize].pack[k]).is_some() {
            w.chars[a as usize].pack[k] = 0;
        }
    }
    // Potions trade as a stack; an aborted offer hands back what did not sell.
    let p = w.chars[a as usize].inv[POTION];
    run(&mut w, a, Command::Offer { slot: 1, code: town::stackable(POTION), buy: false, qty: 3, price: 40 });
    run(&mut w, b, Command::Offer { slot: 0, code: town::stackable(POTION), buy: true, qty: 2, price: 40 });
    run(&mut w, a, Command::AbortOffer { slot: 1 });
    run(&mut w, a, Command::Collect { slot: 1 });
    assert_eq!(w.chars[a as usize].inv[POTION], p - 2);
    // Offers you cannot back are refused.
    run(&mut w, a, Command::Offer { slot: 3, code: town::stackable(POTION), buy: false, qty: 999, price: 1 });
    run(&mut w, a, Command::Offer { slot: 3, code: sword as u64, buy: true, qty: 1, price: 1_000_000_000 });
    assert_eq!(w.exchange.offers[a as usize][3].code, 0);
    w.exchange.check().unwrap();
    // You can buy your own listing: the trade goes through and the tax is still taken.
    let (ab, p) = (w.chars[a as usize].bank, w.chars[a as usize].inv[POTION]);
    run(&mut w, a, Command::Offer { slot: 4, code: town::stackable(POTION), buy: false, qty: 1, price: 100 });
    run(&mut w, a, Command::Offer { slot: 5, code: town::stackable(POTION), buy: true, qty: 1, price: 100 });
    assert_eq!(w.exchange.offers[a as usize][5].done, 1);
    run(&mut w, a, Command::Collect { slot: 4 });
    run(&mut w, a, Command::Collect { slot: 5 });
    assert_eq!((w.chars[a as usize].bank, w.chars[a as usize].inv[POTION]), (ab - 2, p));
    // Pet eggs trade by rarity: out of the seller's basket, into the buyer's.
    let book = lw_kernel::pet::Book { eggs: vec![lw_kernel::pet::Egg { rarity: 2, look: 0 }], ..Default::default() };
    w.restore_pets(a, book, 0);
    run(&mut w, a, Command::Offer { slot: 4, code: town::egg_code(2), buy: false, qty: 1, price: 900 });
    assert_eq!(w.pet_book(a).unwrap().eggs.len(), 0);
    w.chars[b as usize].bank += 900;
    w.ledger.gold_minted += 900;
    run(&mut w, b, Command::Offer { slot: 4, code: town::egg_code(2), buy: true, qty: 1, price: 900 });
    run(&mut w, b, Command::Collect { slot: 4 });
    run(&mut w, a, Command::Collect { slot: 4 });
    assert_eq!(w.pet_book(b).unwrap().eggs.iter().filter(|e| e.rarity == 2).count(), 1);
    assert_eq!(w.exchange.offers[a as usize][4].code, 0);
    // One purse per account: a's gold, chests and offers move to b, and nothing is made.
    run(&mut w, a, Command::Offer { slot: 6, code: town::stackable(POTION), buy: true, qty: 1, price: 7 });
    let (total, chest) = (w.chars[a as usize].bank + w.chars[b as usize].bank, w.vaults[a as usize][3]);
    w.set_online(a, false);
    w.move_purse(a, b);
    w.audit().expect("conservation");
    assert_eq!((w.chars[a as usize].bank, w.chars[b as usize].bank), (0, total));
    assert!(w.vaults[b as usize].contains(&chest) && w.vaults[a as usize].iter().all(|&v| v == 0));
    assert_eq!(w.vaults[b as usize].len(), 24, "the bigger bank is the account's");
    assert!(w.exchange.offers[a as usize].iter().all(|o| o.code == 0));
    assert!(w.exchange.offers[b as usize].iter().any(|o| o.code == town::stackable(POTION) && o.price == 7));
    w.exchange.check().unwrap();
    // Going to play on another world: b leaves empty, through the ledger, and comes back
    // whole from its save (offers and all) without making or losing anything.
    let (bank_b, vault_b, offers_b) = (w.chars[b as usize].bank, w.vaults[b as usize].clone(), w.exchange.offers[b as usize]);
    let (level_b, equip_b, pack_b) = (w.chars[b as usize].level, w.chars[b as usize].equip, w.chars[b as usize].pack);
    let money = w.money_supply();
    let online_b = w.chars[b as usize].online;
    w.set_online(b, false);
    w.evict(b);
    w.audit().expect("conservation after leaving");
    w.exchange.check().unwrap();
    assert_eq!((w.chars[b as usize].bank, w.chars[b as usize].level), (0, 1));
    assert!(w.exchange.offers[b as usize].iter().all(|o| o.code == 0) && w.vaults[b as usize].iter().all(|&v| v == 0));
    let offers: Vec<_> = offers_b.iter().enumerate().filter(|(_, o)| o.code != 0).map(|(i, o)| (i, *o)).collect();
    w.restore_character(b, level_b, 0, 0, bank_b, Default::default(), equip_b, pack_b, Default::default());
    w.restore_trade(b, &vault_b, &offers);
    w.audit().expect("conservation after coming back");
    w.exchange.check().unwrap();
    assert_eq!((w.chars[b as usize].bank, &w.vaults[b as usize], w.money_supply()), (bank_b, &vault_b, money));
    assert_eq!(w.exchange.offers[b as usize], offers_b);
    w.set_online(b, online_b);
    w.set_online(a, true);
    // Away from safety, nothing trades, but bought gold arrives anywhere (no payment backend
    // yet: it is simply granted).
    w.chars[a as usize].pos = w.terrain.realm();
    let ab = w.chars[a as usize].bank;
    run(&mut w, a, Command::BuyGold { pack: 2 });
    assert_eq!(w.chars[a as usize].bank, ab + town::GOLD_PACKS[2].gold);
    run(&mut w, a, Command::BuyGold { pack: 99 });
    assert_eq!(w.chars[a as usize].bank, ab + town::GOLD_PACKS[2].gold);
    run(&mut w, a, Command::ShopBuy { code: lw_kernel::town::stackable(POTION), qty: 1 });
    assert_eq!(w.chars[a as usize].inv[POTION], p);
}

/// Residents and monsters dropped into the corners of walled boss arenas find the doorways
/// out instead of piling up in the corners.
#[test]
fn nobody_stays_jammed_in_arena_corners() {
    use lw_kernel::terrain::{in_room, LAIR_HALF};
    let mut h = small(31, 300, 0);
    h.mature();
    for _ in 0..secs(20) {
        h.step();
    }
    // The lairs are empty for this: it is about walking, not fighting.
    for m in h.world.monsters.iter_mut().filter(|m| m.pocket == 255 && h.world.terrain.lair_at(m.home).is_some()) {
        m.respawn_at = u32::MAX;
    }
    let lairs: Vec<V2> = h.world.terrain.lairs.iter().map(|l| l.center()).collect();
    let corners = [(-1, -1), (1, -1), (1, 1), (-1, 1)];
    let mut placed = Vec::new();
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| {
        let c = &h.world.chars[i];
        c.online && c.dead_until == 0 && !h.world.in_town(c.pos) && h.world.terrain.pocket_at(c.pos).is_none()
    }).collect();
    assert!(ids.len() >= 40, "only {} residents out hunting", ids.len());
    for (n, &i) in ids.iter().enumerate() {
        let (l, (sx, sy)) = (lairs[n / 4 % lairs.len()], corners[n % 4]);
        let at = V2::new(l.x + sx * (tiles(5) + ONE / 2), l.y + sy * (tiles(5) + ONE / 2));
        h.world.chars[i].pos = at;
        placed.push((i, l, at));
    }
    // A monster in every corner too, chasing nobody: it should walk back home through a door.
    let kind = h.world.content.monsters.iter().position(|m| m.id == "grey-wolf").unwrap() as u16;
    let mut mons = Vec::new();
    for (k, l) in lairs.iter().enumerate().take(8) {
        let (sx, sy) = corners[k % 4];
        let at = V2::new(l.x + sx * (tiles(5) + ONE / 2), l.y + sy * (tiles(5) + ONE / 2));
        let m = h.world.spawn_monster(kind, 1, at) as usize;
        h.world.monsters[m].home = V2::new(l.x - sx * tiles(22), l.y - sy * tiles(22));
        mons.push((m, *l));
    }
    for _ in 0..secs(30) {
        h.step();
    }
    let stuck = placed.iter().filter(|&&(i, l, at)| {
        let c = &h.world.chars[i];
        c.online && c.dead_until == 0 && in_room(l, LAIR_HALF, c.pos) && c.pos.dist2(at) < sq(tiles(3))
    }).count();
    assert!(stuck * 10 <= placed.len(), "{stuck} of {} residents still jammed in arena corners", placed.len());
    // (It may have met residents on the way and fought, or died: out of the arena is enough.)
    let jammed = mons.iter().filter(|&&(m, l)| h.world.monsters[m].respawn_at == 0 && in_room(l, LAIR_HALF - ONE, h.world.monsters[m].pos)).count();
    assert_eq!(jammed, 0, "{jammed} monsters never got out of their arena corner");
}

/// Enough elites fall, the realm collapses and everyone in it, players and residents alike,
/// is dragged into its Abyss: set-piece arenas whose stage bosses open the gates on. The
/// realm's portal takes nobody meanwhile. The boss on the throne rewards everyone inside, and
/// then the realm opens again.
#[test]
fn the_realm_closes_into_the_abyss() {
    use lw_kernel::config::{ELITES_TO_CLOSE, ELITE_RING};
    use lw_kernel::world::Command;
    use lw_shared::terrain::ABYSS;
    let mut w = World::new(WorldConfig::for_seats(9, 400), pack());
    let mut ids: Vec<u32> = (0..2).map(|k| w.add_character(Kind::Visitor, 40 + k, 0)).collect();
    ids.push(w.add_character(Kind::Resident, 90, 0));
    for &id in &ids {
        w.set_online(id, true);
        w.chars[id as usize].pos = V2::new(w.terrain.realm().x + tiles(3), w.terrain.realm().y + tiles(2));
    }
    let keep_alive = |w: &mut World| {
        for &id in &ids {
            let c = &mut w.chars[id as usize];
            c.hp = c.max_hp();
        }
    };
    let elite = |w: &World, i: usize, ring_ok: bool| w.monsters[i].pocket == 255 && w.monsters[i].camp != NONE && w.content.monster(w.monsters[i].kind).boss && w.terrain.realm_of(w.monsters[i].pos) == Some(0) && (w.terrain.ring(w.monsters[i].pos) >= ELITE_RING) == ring_ok;
    // An easy elite near the glade does not count.
    let easy = (0..w.monsters.len()).find(|&i| elite(&w, i, false)).expect("an elite in the first rings");
    w.strike(easy as u32, ids[0], 10_000_000);
    assert_eq!(w.elites[0], 0, "inner elites don't count");
    let elites: Vec<usize> = (0..w.monsters.len()).filter(|&i| elite(&w, i, true)).collect();
    assert!(elites.len() >= 10, "the realm has elites");
    // The minimap's skulls: a lair's bit is set while its elite lives, cleared when it falls.
    let lair = |w: &World, i: usize| w.lair_alive()[w.monsters[i].camp as usize / 8] >> (w.monsters[i].camp % 8) & 1;
    assert_eq!(lair(&w, elites[0]), 1, "a living elite shows");
    assert_eq!(lair(&w, easy), 0, "a slain elite does not");
    for k in 0..ELITES_TO_CLOSE as usize {
        assert_eq!(w.realm_status()[2] as usize, k);
        let i = elites[k % elites.len()];
        w.monsters[i].respawn_at = 0;
        w.strike(i as u32, ids[0], 10_000_000);
    }
    assert!(w.closing_at[0] != 0, "the realm is collapsing");
    assert!(w.realm_status()[4] > 0, "and everyone is shown the countdown");
    // Its portal takes nobody from the moment it starts to collapse.
    let late = w.add_character(Kind::Visitor, 77, 0);
    let bot = w.add_character(Kind::Resident, 78, 0);
    for id in [late, bot] {
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.realm_portal(0);
        w.command(id, Command::EnterRealm);
    }
    w.step();
    while w.closing_at[0] != 0 {
        keep_alive(&mut w);
        w.step();
    }
    // Everyone who was in the realm, the resident too, is in the Abyss together.
    for &id in &ids {
        assert_eq!(w.terrain.pocket_at(w.chars[id as usize].pos), Some(ABYSS), "{id} dragged into the Abyss");
    }
    assert!(w.content.dungeon(w.instances[ABYSS].dungeon).legendary);
    assert_eq!(w.realm_status()[0] & 2, 2, "the realm is shut");
    let p = &w.terrain.pockets[ABYSS];
    assert!(p.size.0 > lw_kernel::dungeon::POCKET && p.size.1 >= 150 && p.stages.len() == 3 && p.gates.len() == 2, "the great Abyss, three stages, two gates");
    // Still nobody gets in, player or resident.
    for id in [late, bot] {
        w.command(id, Command::EnterRealm);
    }
    w.step();
    for id in [late, bot] {
        assert!(w.in_town(w.chars[id as usize].pos), "the realm's portal is closed");
    }

    // Elite demons stand guard in every stage.
    let (first, count) = (w.instances[ABYSS].first as usize, w.instances[ABYSS].count as usize);
    let guards = w.terrain.pockets[ABYSS].elites.clone();
    assert!(guards.len() >= 9 && guards.iter().all(|&j| w.content.monster(w.monsters[first + j].kind).boss), "elites in every stage");
    let chain: Vec<u8> = {
        let mut c = vec![w.instances[ABYSS].dungeon];
        while let Some(n) = w.content.dungeon(*c.last().unwrap()).next {
            c.push(n);
        }
        c
    };
    assert_eq!(chain.len(), 3);
    // Each stage boss's death opens the gate out of its arena; it closes nothing.
    for s in 0..2 {
        let boss = first + w.terrain.pockets[ABYSS].stages[s].1;
        assert_eq!(w.monsters[boss].kind, w.content.dungeon(chain[s]).boss, "stage {s}'s boss");
        let (x0, y0, ..) = w.terrain.pockets[ABYSS].gates[s];
        assert_eq!(w.terrain.tile(x0, y0), lw_shared::terrain::WALL, "gate {s} shut");
        w.strike(boss as u32, ids[0], 100_000_000);
        assert_ne!(w.terrain.tile(x0, y0), lw_shared::terrain::WALL, "gate {s} open");
        assert_eq!(w.realm_status()[5] >> s & 1, 1);
        for _ in 0..secs(lw_kernel::dungeon::CLEARED_SECS + 2) {
            keep_alive(&mut w);
            w.step();
        }
        assert!(w.instances[ABYSS].open && w.closed_until[0] != 0, "a stage boss clears the way on, not the Abyss");
    }
    let last = first + count - 1;
    assert_eq!(w.monsters[last].kind, w.content.dungeon(chain[2]).boss, "on the throne");
    let bags_before = w.bags.iter().filter(|b| b.owner == ids[1]).count();
    w.strike(last as u32, ids[0], 100_000_000);
    // The one who did not land the blow is rewarded too.
    assert!(w.bags.iter().filter(|b| b.owner == ids[1]).count() > bags_before, "everyone in the Abyss gets loot");
    // A way out opens where Malgrath fell: step through it and you are home.
    let at = w.monsters[last].pos;
    let exit = w.portals.iter().find(|p| p.pocket as usize == ABYSS && p.pos.dist2(at) < sq(tiles(5))).expect("a way out by the throne").pos;
    w.chars[ids[1] as usize].pos = exit;
    w.command(ids[1], Command::EnterRealm);
    w.step();
    assert!(w.in_town(w.chars[ids[1] as usize].pos), "through the way out, home in Pocket Dim");
    // Soon after, the Abyss closes, everyone is home in Pocket Dim, and the realm opens.
    for _ in 0..secs(lw_kernel::dungeon::CLEARED_SECS + 2) {
        keep_alive(&mut w);
        w.step();
    }
    assert_eq!((w.closed_until[0], w.elites[0]), (0, 0), "the realm is open again");
    for &id in &ids {
        assert!(w.in_town(w.chars[id as usize].pos), "home in Pocket Dim");
    }
    w.command(late, Command::EnterRealm);
    w.step();
    assert!(!w.in_town(w.chars[late as usize].pos), "the portal is open again");
}

/// A world has three realms. The first is always up; when it fills, a second opens beside it
/// in Pocket Dim, and a third after that. Each is a place of its own.
#[test]
fn a_full_realm_opens_the_next() {
    use lw_kernel::config::REALM_CAP;
    use lw_kernel::world::Command;
    use lw_shared::terrain::REALMS;
    let mut w = World::new(WorldConfig::for_seats(4, 100), pack());
    assert_eq!(w.realm_up, [true, false, false, false, false]);
    for k in 0..REALMS {
        assert_eq!(w.terrain.realm_of(w.terrain.realm_center(k)), Some(k));
        assert_eq!(w.terrain.ring(w.terrain.realm_center(k)), 0, "realm {k}'s glade");
        assert!(w.camps.iter().any(|c| c.realm as usize == k), "realm {k} has hunting grounds");
    }
    assert!(w.terrain.realm_center(1).dist2(w.terrain.realm_center(0)) > sq(tiles(w.terrain.island)));
    let ids: Vec<u32> = (0..REALM_CAP as u32 + 1).map(|k| w.add_character(Kind::Visitor, 1000 + k as u64, 0)).collect();
    for &id in &ids[..REALM_CAP] {
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.realm_portal(0);
        w.command(id, Command::EnterRealm);
    }
    for _ in 0..secs(2) {
        w.step();
    }
    assert_eq!(w.realm_population(0), REALM_CAP);
    assert!(w.realm_up[1], "the first realm is full: the second opens");
    let last = ids[REALM_CAP];
    w.set_online(last, true);
    w.chars[last as usize].pos = w.terrain.realm_portal(1);
    w.command(last, Command::EnterRealm);
    w.step();
    assert_eq!(w.terrain.realm_of(w.chars[last as usize].pos), Some(1), "through the second portal, into the second realm");
    // A full realm takes nobody, players included (Austin: 200 a realm instance).
    let extra = w.add_character(Kind::Visitor, 9999, 0);
    w.set_online(extra, true);
    w.chars[extra as usize].pos = w.terrain.realm_portal(0);
    w.command(extra, Command::EnterRealm);
    w.step();
    assert!(w.terrain.in_lobby(w.chars[extra as usize].pos), "the first realm is full");
    assert_eq!((REALM_CAP, lw_kernel::dungeon::PLAYER_CAP, lw_kernel::dungeon::ABYSS_CAP, lw_kernel::config::WORLD_CAP), (200, 50, 200, 1000));
    assert_eq!(lw_kernel::config::MAX_SEATS + lw_kernel::config::FREE_SLOTS, lw_kernel::config::WORLD_CAP);
    // Five realms (Austin) hold a full world. Positions in view travel as 1/16 tile read near
    // the receiver, bags and portals as u32 (protocol 100), so the map's size no longer has to
    // fit 4,096 tiles; what is still sent in whole tiles as u16 (the map, the minimap's
    // friends) has 65,536 (stage D2, 2026-12-14: twenty rings made the map 7,040 tiles across).
    assert_eq!(lw_shared::terrain::REALMS * REALM_CAP, lw_kernel::config::WORLD_CAP as usize);
    let big = WorldConfig::for_seats(1, lw_kernel::config::MAX_SEATS).side_tiles;
    let side = lw_shared::terrain::SQUARE_COLUMNS * (big + lw_shared::terrain::REALM_GAP) - lw_shared::terrain::REALM_GAP + lw_shared::dungeon::STRIP;
    assert!(side < 65_536, "map side {side} tiles");
    assert_eq!(w.realm_for_resident(), Some(1), "residents go where there is room");
}

/// Austin (2026-12-12): every realm is an instance of its own. A realm that closes is gone
/// (its monsters and portals with it), and the next time it opens it is a new realm from a new
/// seed. Pocket Dim is its own place, seen from no realm.
#[test]
fn realms_are_instances_made_new_each_time_they_open() {
    use lw_kernel::config::{REALM_CAP, REALM_IDLE_SECS};
    use lw_kernel::world::Command;
    use lw_shared::terrain::Space;
    let mut w = World::new(WorldConfig::for_seats(4, 100), pack());
    assert_eq!(w.terrain.space_at(w.town), Space::PocketDim);
    let awake = |w: &World, k: usize| {
        let b = w.realm_blocks[k];
        w.monsters[b.mons as usize..(b.mons + b.mon_cap) as usize].iter().filter(|m| m.respawn_at == 0).count()
    };
    assert!(awake(&w, 0) > 0 && awake(&w, 1) == 0, "only the realm that is up has monsters");
    let seed1 = w.terrain.realm_seeds[1];
    // Fill the first realm: the second opens, and its monsters appear.
    let ids: Vec<u32> = (0..REALM_CAP as u32).map(|k| w.add_character(Kind::Visitor, 1000 + k as u64, 0)).collect();
    for &id in &ids {
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.realm_portal(0);
        w.command(id, Command::EnterRealm);
    }
    for _ in 0..secs(3) {
        w.step();
    }
    assert!(w.realm_up[1]);
    assert!(awake(&w, 1) > 100, "the second realm is stocked when it opens: {}", awake(&w, 1));
    assert!(w.sites.iter().any(|s| s.realm == 1));
    // Everyone leaves; left empty, the second realm closes, and is gone.
    for &id in &ids {
        w.set_online(id, false);
    }
    let rev = w.map_rev;
    for _ in 0..secs(REALM_IDLE_SECS + 3) {
        w.step();
    }
    assert!(!w.realm_up[1]);
    assert_eq!(awake(&w, 1), 0, "a closed realm has no monsters");
    assert!(!w.portals.iter().any(|p| w.terrain.realm_of(p.pos) == Some(1)), "nor portals");
    assert_ne!(w.terrain.realm_seeds[1], seed1, "the next one is a new realm");
    // No two realms share a name (Austin's list), then or now.
    let names: std::collections::HashSet<usize> = w.terrain.realm_seeds.iter().map(|&s| lw_shared::terrain::realm_name_index(s)).collect();
    assert_eq!(names.len(), lw_shared::terrain::REALMS);
    assert_ne!(lw_shared::terrain::realm_name_index(w.terrain.realm_seeds[1]), lw_shared::terrain::realm_name_index(seed1));
    assert!(w.map_rev > rev, "clients are told");
    let b = w.realm_blocks[1];
    assert!(w.camps[b.camps as usize..(b.camps + b.camp_cap) as usize].iter().all(|c| c.realm == 1 || c.realm == u8::MAX));
    // Filling the first again opens the new second realm.
    for &id in &ids {
        w.set_online(id, true);
        w.chars[id as usize].pos = w.terrain.realm_portal(0);
        w.command(id, Command::EnterRealm);
    }
    for _ in 0..secs(3) {
        w.step();
    }
    assert!(w.realm_up[1] && awake(&w, 1) > 100);
    w.audit().expect("conservation");
}

/// Austin's rule: gold comes from logging in, the rare Gold Pouch and trade; never from monsters.
#[test]
fn gold_comes_from_logins_pouches_and_trade_not_monsters() {
    use lw_kernel::item;
    use lw_kernel::town;
    use lw_kernel::world::Command;
    let mut h = small(7, 40, 0);
    h.step();
    let minted = h.world.ledger.gold_minted;
    for _ in 0..secs(300) {
        h.step();
    }
    let kills: u32 = h.world.chars.iter().map(|c| c.kills).sum();
    assert!(kills > 0, "residents should have hunted");
    assert_eq!(h.world.ledger.gold_minted, minted, "{kills} kills minted gold");
    h.world.audit().expect("conservation");

    // The daily login reward, and the Gold Pouch: its coins land in the pack where it was.
    let w = &mut h.world;
    let a = (0..w.chars.len() as u32).find(|&i| w.chars[i as usize].online).unwrap();
    let bank = w.chars[a as usize].bank;
    w.grant_daily(a);
    assert_eq!(w.chars[a as usize].bank, bank + DAILY_GOLD);
    let slot = w.chars[a as usize].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[a as usize].pack[slot] = item::GOLD_POUCH as item::Gear;
    let purse = w.chars[a as usize].purse();
    w.command(a, Command::UseItem { slot: slot as u8 });
    w.step();
    let got = w.chars[a as usize].purse() - purse;
    assert!((item::GOLD_POUCH_MIN..=item::GOLD_POUCH_MAX).contains(&got), "pouch gave {got}");
    assert_ne!(w.chars[a as usize].pack[slot], item::GOLD_POUCH as item::Gear, "the pouch is used up");
    assert!(w.chars[a as usize].pack.iter().any(|&g| item::coins_of(g).is_some()), "as coins in the pack");
    w.audit().expect("conservation");

    // Keys cost more the harder the dungeon, and the shop asks more than the Market's guide.
    let ds = &w.content.dungeons;
    let keyed: Vec<_> = ds.iter().filter(|d| d.tier < 10 && d.keyed()).collect();
    for pair in keyed.windows(2) {
        if pair[1].tier > pair[0].tier {
            assert!(town::key_price(pair[1]) > town::key_price(pair[0]), "{} vs {}", pair[1].name, pair[0].name);
        }
    }
    for d in 0..ds.len() as u8 {
        if ds[d as usize].keyed() {
            let worth = town::key_price(&ds[d as usize]);
            assert!(town::shop_cost(item::key(d), ds).unwrap() > worth);
        } else if ds[d as usize].event {
            // A world event boss's own dungeon: no key is sold.
            assert!(town::shop_cost(item::key(d), ds).is_none() && !town::shop_catalogue(ds).contains(&(item::key(d) as u64)), "{}", ds[d as usize].name);
        }
    }
}

#[test]
fn hits_bring_status_effects() {
    use lw_kernel::class::{move_speed, KNIGHT};
    use lw_kernel::status;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 22, KNIGHT);
    w.set_online(id, true);
    let at = w.terrain.realm();
    (w.chars[id as usize].pos, w.chars[id as usize].last_pos) = (at, at);
    for m in &mut w.monsters {
        m.respawn_at = u32::MAX;
    }
    let normal = w.chars[id as usize].speed();
    // An enemy bullet that slows: it lands, and for two seconds Speed counts for nothing.
    let shot = w.content.shots.iter().position(|s| s.id == "fireball").unwrap() as u16;
    w.volleys.push(Volley { origin: V2::new(at.x - tiles(1), at.y), start: w.tick, base: 0, spread: 0, count: 1, shot, dmg: 10, owner: NONE, hostile: true, live: 1, flags: 0, stun: 0, pierced: [NONE; 6], inflict: status::SLOWED, inflict_x10: 20, chain: 0, leech: (0, 0), life: w.content.shot(shot).life, far: 0 });
    for _ in 0..10 {
        w.step();
    }
    let c = w.chars[id as usize];
    assert!(c.status[status::SLOWED as usize] > 0);
    assert!(c.speed() < normal && c.speed() == move_speed(0));
    for _ in 0..70 {
        w.step();
    }
    assert_eq!(w.chars[id as usize].status[status::SLOWED as usize], 0, "it wears off");

    // Arriving somewhere new: a moment of Invincible.
    let far = V2::new(at.x + tiles(20), at.y);
    w.chars[id as usize].pos = far;
    w.step();
    assert!(w.chars[id as usize].status[status::INVINCIBLE as usize] > 0);
}

/// Austin (2026-12-10): 150 per realm, and the bots spread out instead of crowding one realm.
/// 150 residents keep two realms up, at most `RESIDENT_SHARE` in each; the third stays down
/// until players fill the first two.
#[test]
fn residents_spread_over_two_realms() {
    use lw_kernel::config::RESIDENT_SHARE;
    let mut h = small(11, 150, 0);
    for _ in 0..secs(180) {
        h.step();
    }
    let w = &h.world;
    assert_eq!(w.realm_up, [true, true, false, false, false]);
    let (a, b) = (w.realm_residents(0), w.realm_residents(1));
    assert!(a <= RESIDENT_SHARE && b <= RESIDENT_SHARE, "residents {a} and {b}");
    assert!(a + b > 100, "most residents are out hunting: {a} + {b}");
}

/// Herbs, ore and essence: a player's drop in the loot bag as items, stack in the pack (up to
/// `STACK_MAX` a slot), and are counted as held only while carried.
#[test]
fn materials_drop_in_the_bag_and_stack() {
    use lw_kernel::class::*;
    use lw_kernel::item::{self, AT_BAG, AT_PACK};
    use lw_kernel::world::Command;
    let content = lw_kernel::content::Content::shipped();
    let mut w = World::new(WorldConfig { seed: 7, seats: 0, side_tiles: 160, camps: 0 }, std::sync::Arc::new(content));
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, KNIGHT);
    w.set_online(id, true);
    let me = |w: &World| w.chars[id as usize];
    w.chars[id as usize].pos = w.terrain.realm();
    // Kill a few monsters: their materials are in the bag, not in the counts.
    let sword = w.content.player_shots[1];
    for k in 0..30 {
        let at = V2::new(w.terrain.realm().x + tiles(1), w.terrain.realm().y);
        let m = w.spawn_monster(0, 5, at);
        w.monsters[m as usize].hp = 1;
        w.volleys.push(Volley { origin: at, start: w.tick, base: 0, spread: 0, count: 1, shot: sword, dmg: 500, owner: id, hostile: false, live: 1, flags: 0, stun: 0, life: 30, far: 0, pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0) });
        for _ in 0..secs(1) {
            w.step();
            w.chars[id as usize].hp = me(&w).max_hp();
        }
        let _ = k;
    }
    let in_bags: Vec<item::Gear> = w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items).filter(|&g| item::material_of(g).is_some()).collect();
    assert!(!in_bags.is_empty(), "thirty tier-5 kills leave some material");
    assert_eq!(me(&w).inv[ORE] + me(&w).inv[HERB] + me(&w).inv[ESSENCE], 0);
    // One stack per material in a bag: the same material joins it.
    let mut kinds: Vec<u8> = in_bags.iter().filter_map(|&g| item::material_of(g)).collect();
    let n = kinds.len();
    kinds.sort_unstable();
    kinds.dedup();
    assert!(kinds.len() == n || w.bags.iter().filter(|b| b.owner == id).count() > 1);
    w.audit().expect("materials in a bag are not yet anyone's");

    // In the pack: picked up, counted; dropped again, not.
    w.bags.clear();
    w.chars[id as usize].pack[3] = item::material(0, 5);
    let max = item::STACK_MAX;
    w.chars[id as usize].pack[4] = item::material(0, max - 2);
    w.command(id, Command::MoveItem { from: AT_PACK + 3, to: AT_PACK + 4 });
    w.step();
    assert_eq!((me(&w).pack[3], me(&w).pack[4], me(&w).inv[HERB]), (item::material(0, 3), item::material(0, max), max + 3));
    w.command(id, Command::MoveItem { from: AT_PACK + 3, to: AT_BAG });
    w.step();
    assert_eq!((me(&w).pack[3], me(&w).inv[HERB]), (0, max));
    w.command(id, Command::MoveItem { from: AT_BAG, to: AT_PACK + 6 });
    w.step();
    assert_eq!((me(&w).pack[6], me(&w).inv[HERB]), (item::material(0, 3), max + 3));
    // Brewing takes from the stacks, last first, and the potions go to the quick slots.
    w.chars[id as usize].pos = w.spawn_point(id);
    let (q0, h0) = (me(&w).quick, me(&w).inv[POTION]);
    w.command(id, Command::Craft { potions: 2 });
    w.step();
    assert_eq!((me(&w).pack[6], me(&w).pack[4], me(&w).inv[HERB]), (0, item::material(0, max - 3), max - 3));
    assert_eq!(me(&w).inv[POTION], h0 + 2, "one joins the stack of five, the other starts a stack in an empty quick slot");
    assert_ne!(me(&w).quick, q0);
    w.audit().expect("materials and potions are all accounted for");

    // An old save's counts become stacks in the pack.
    let mut inv = [0; 4];
    inv[ORE] = max + 21;
    w.restore_character(id, 3, 0, 0, 0, inv, me(&w).equip, [0; item::PACK_SLOTS], [(0, 2), (0, 0), (0, 0)]);
    assert_eq!((me(&w).pack[0], me(&w).pack[1], me(&w).inv[ORE], me(&w).inv[POTION]), (item::material(1, max), item::material(1, 21), max + 21, 2));
    w.audit().expect("a restore balances the ledger");
}

/// Austin (2026-12-10): residents don't idle in Pocket Dim, and take bosses on in parties of
/// 5 to 10.
#[test]
fn residents_hunt_and_raid_lairs_in_parties() {
    let mut h = small(42, 150, 0);
    let mut biggest = 0;
    for t in 0..secs(360) {
        h.step();
        if t % secs(5) == 4 {
            let mut by_camp = std::collections::BTreeMap::new();
            for b in h.director.brains.iter().filter(|b| b.party != NONE) {
                *by_camp.entry(b.party).or_insert(0usize) += 1;
            }
            for &n in by_camp.values() {
                assert!(n <= PARTY_MAX, "a party of {n}");
                biggest = biggest.max(n);
            }
        }
    }
    let w = &h.world;
    let town = w.chars.iter().filter(|c| c.online && c.kind == Kind::Resident && w.in_town(c.pos)).count();
    assert!(town < 45, "{town} residents standing about Pocket Dim");
    assert!(biggest >= PARTY_MIN, "no party formed");
    assert!(w.elites.iter().sum::<u32>() > 0, "no lair boss fell");
}

/// Austin: materials stack in the bank as in the pack (F onto existing stacks, drag one stack
/// onto another), and Sort tidies the bank.
#[test]
fn bank_stacks_materials_and_sorts() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::town;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let a = w.add_character(Kind::Visitor, 31, KNIGHT);
    w.set_online(a, true);
    let run = |w: &mut World, cmd: Command| {
        w.command(a, cmd);
        w.step();
        w.audit().expect("conservation");
    };
    w.chars[a as usize].pos = town::station_at(w.town, town::HIDEOUT_PORTAL);
    run(&mut w, Command::EnterRealm);
    w.chars[a as usize].pos = w.terrain.chest(0);
    let i = a as usize;
    w.chars[i].pack = [0; lw_kernel::item::PACK_SLOTS];
    w.chars[i].pack[0] = item::material(1, 30);
    let max = item::STACK_MAX;
    w.chars[i].pack[1] = item::material(1, max - 19);
    w.chars[i].pack[2] = item::weapon(KNIGHT, 1);
    w.chars[i].pack[3] = item::weapon(KNIGHT, 3);
    // F (first free slot, into the bank): 30 ore, then STACK_MAX - 19 more onto that stack:
    // a full stack and 11.
    run(&mut w, Command::Vault { slot: 255, pack: 0, into_bank: true });
    assert_eq!(w.vaults[i][0], item::material(1, 30));
    run(&mut w, Command::Vault { slot: 255, pack: 1, into_bank: true });
    assert_eq!((w.vaults[i][0], w.vaults[i][1], w.chars[i].pack[1]), (item::material(1, max), item::material(1, 11), 0));
    // Gear goes in; then dragging the 11 onto the full stack moves nothing, and back out
    // onto a pack stack of ore merges.
    run(&mut w, Command::Vault { slot: 255, pack: 2, into_bank: true });
    run(&mut w, Command::Vault { slot: 5, pack: 3, into_bank: true });
    run(&mut w, Command::VaultSwap { a: 1, b: 0 });
    assert_eq!((w.vaults[i][0], w.vaults[i][1]), (item::material(1, max), item::material(1, 11)));
    w.chars[i].pack[4] = item::material(1, 5);
    run(&mut w, Command::Vault { slot: 1, pack: 4, into_bank: false });
    assert_eq!((w.vaults[i][1], w.chars[i].pack[4]), (0, item::material(1, 16)));
    // Split ore stacks merge into one; sorting merges and packs to the front, best tier first.
    w.vaults[i][6] = item::material(1, 50);
    w.vaults[i][0] = item::material(1, 40);
    run(&mut w, Command::VaultSort);
    let v = &w.vaults[i];
    assert_eq!(v[0], item::material(1, 90));
    assert_eq!((v[1], v[2]), (item::weapon(KNIGHT, 3), item::weapon(KNIGHT, 1)));
    assert!(v[3..].iter().all(|&g| g == 0));

    // Consumables stack in the bank too, and come apart on the way out: quick slots first.
    let mana = item::consumable(1);
    w.chars[i].pack[5] = mana;
    w.chars[i].pack[6] = mana;
    run(&mut w, Command::Vault { slot: 255, pack: 5, into_bank: true });
    run(&mut w, Command::Vault { slot: 255, pack: 6, into_bank: true });
    let at = w.vaults[i].iter().position(|&g| item::consumable_of(g) == Some(1)).unwrap();
    assert_eq!(item::stack_count(w.vaults[i][at]), 2);
    let had: u32 = w.chars[i].quick.iter().filter(|q| q.0 == 1).map(|q| q.1 as u32).sum();
    run(&mut w, Command::Vault { slot: at as u8, pack: 255, into_bank: false });
    let has: u32 = w.chars[i].quick.iter().filter(|q| q.0 == 1).map(|q| q.1 as u32).sum();
    let in_pack = w.chars[i].pack.iter().filter(|&&g| g == mana).count() as u32;
    assert_eq!(has - had + in_pack, 2);
    assert_eq!(w.vaults[i][at], 0);
}

/// Dungeon monsters and bosses grow with the party inside, keeping their share of health.
#[test]
fn dungeon_health_follows_the_party() {
    use lw_kernel::config::{PARTY_HP_EVERY, PARTY_HP_PCT};
    use lw_kernel::dungeon::*;
    use lw_kernel::world::{party_hp_pct, Command};
    assert_eq!((party_hp_pct(0), party_hp_pct(1), party_hp_pct(5), party_hp_pct(50)), (100, 100, 380, 730));
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 31, 1);
    w.set_online(id, true);
    w.command(id, Command::EnterRealm);
    w.step();
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    let pocket = w.portals[0].pocket as usize;
    let boss = w.instances[pocket].first as usize + MINIONS;
    w.command(id, Command::EnterRealm);
    w.step();
    let inside = w.chars[id as usize].pos;
    w.chars[id as usize].pos = inside;
    for _ in 0..PARTY_HP_EVERY {
        w.chars[id as usize].hp = 9999;
        w.step();
    }
    let solo = w.monsters[boss].max_hp(&w.content);
    assert_eq!(w.monsters[boss].hp_pct, 100);
    // A friend joins: half-way through the fight the boss is still half-way.
    let friend = w.add_character(Kind::Visitor, 32, 2);
    w.set_online(friend, true);
    w.chars[friend as usize].pos = inside;
    w.monsters[boss].hp = solo / 2;
    for _ in 0..PARTY_HP_EVERY {
        w.chars[id as usize].hp = 9999;
        w.chars[friend as usize].hp = 9999;
        w.step();
    }
    let m = w.monsters[boss];
    assert_eq!(m.hp_pct as u32, 100 + PARTY_HP_PCT);
    // (It may also have healed a little while nobody hit it; it never drops to a third.)
    let share = m.hp * 100 / m.max_hp(&w.content);
    assert!((45..=70).contains(&share), "{} of {}", m.hp, m.max_hp(&w.content));
}

/// A hacked client can send any bytes in any order. Thousands of hostile commands (edge
/// values, slots past the end, codes it does not hold, from every spot in town and out) never
/// crash the world and never make gold or goods outside the ledger.
#[test]
fn hostile_commands_never_crash_or_mint() {
    use lw_kernel::class::*;
    use lw_kernel::town;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(9, 16), pack());
    let (a, b) = (w.add_character(Kind::Visitor, 41, KNIGHT), w.add_character(Kind::Visitor, 42, ARCHER));
    for id in [a, b] {
        w.set_online(id, true);
        w.command(id, Command::BuyGold { pack: 3 });
    }
    w.set_today(20_799);
    w.step();
    let spots = [
        town::station_at(w.town, town::WAYFINDER),
        town::station_at(w.town, town::HIDEOUT_PORTAL),
        town::station_at(w.town, town::SHOP),
        town::station_at(w.town, town::PRESTIGE),
        lw_kernel::workshop::spot(&w.terrain, 0),
        lw_kernel::workshop::anvil(&w.terrain),
        lw_kernel::workshop::spot(&w.terrain, 1),
        lw_kernel::workshop::spot(&w.terrain, 2),
        lw_kernel::workshop::spot(&w.terrain, 3),
        w.terrain.chest(0),
        w.terrain.realm(),
    ];
    let mut seed = 0x5eed_u64;
    let mut next = || {
        seed = mix(seed);
        seed
    };
    for n in 0..60_000u32 {
        let r = next();
        let id = if r & 1 == 0 { a } else { b };
        // Mostly edge values, sometimes anything.
        let byte = |r: u64| -> u8 { [0, 1, 7, 8, 23, 24, 254, 255, r as u8][below(mix(r), 9) as usize] };
        let wide = |r: u64| -> u32 { [0, 1, 2, 99, 100, 101, u32::MAX, r as u32][below(mix(r), 8) as usize] };
        let price = |r: u64| -> i64 { [i64::MIN, -1, 0, 1, 1_000_000_000, i64::MAX, r as i64][below(mix(r), 7) as usize] };
        // Sometimes a code the player does hold, so real offers go through too.
        let held = w.chars[id as usize].pack[below(mix(r ^ 1), 8) as usize];
        let code = match below(mix(r ^ 2), 4) {
            0 => held,
            1 => town::stackable(below(mix(r ^ 3), ITEM_COUNT as u32 + 2) as usize),
            2 => town::egg_code(byte(mix(r ^ 4))),
            _ => next(),
        };
        if n % 1000 == 0 {
            w.command(id, Command::BuyGold { pack: 1 });
        }
        if n % 50 == 0 {
            w.chars[id as usize].pos = spots[below(mix(r ^ 5), spots.len() as u32) as usize];
        }
        let (x, y) = (next(), next());
        let cmd = match below(mix(r ^ 6), 19) {
            0 => Command::UseQuick(byte(x)),
            1 => Command::UseItem { slot: byte(x) },
            2 => Command::MoveItem { from: byte(x), to: byte(y) },
            3 => Command::Pet { op: byte(x), arg: byte(y) },
            4 => Command::Vault { slot: byte(x), pack: byte(y), into_bank: x & 1 == 0 },
            5 => Command::VaultSwap { a: byte(x), b: byte(y) },
            6 => Command::VaultSort,
            7 => Command::VaultUpgrade,
            8 => Command::ShopBuy { code, qty: wide(y) },
            9 => Command::Offer { slot: byte(x), code, buy: y & 1 == 0, qty: wide(mix(y)), price: price(mix(x)) },
            10 => Command::AbortOffer { slot: byte(x) },
            11 => Command::Collect { slot: byte(x) },
            12 => Command::Quote { code },
            13 => Command::Workshop { op: byte(x) % 8, a: byte(y), b: byte(mix(y)) },
            14 => Command::Recall,
            15 => Command::EnterRealm,
            16 => Command::Prestige { stat: byte(x) },
            17 => Command::Journey { op: byte(x) % 8, a: byte(y) % 40, b: byte(mix(y)) % 3 },
            _ => Command::UseItem { slot: byte(x) & 7 },
        };
        w.command(id, cmd);
        if n % 4 == 0 {
            w.step();
        }
        if let Err(e) = w.audit() {
            panic!("command {n} ({id}) broke conservation: {e}");
        }
    }
    w.exchange.check().unwrap();
}

/// Prestige: only at the Ascendant and only at the highest level; back to level 1 with the
/// picked stat raised for good, at most `PRESTIGE_MAX` times; restored saves are capped.
#[test]
fn prestige_resets_the_level_and_keeps_the_stat() {
    use lw_kernel::class::*;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 22, KNIGHT);
    w.set_online(id, true);
    let me = |w: &World| w.chars[id as usize];
    let at = lw_kernel::town::station_at(w.terrain.lobby(), lw_kernel::town::PRESTIGE);
    w.chars[id as usize].pos = at;
    // Below the highest level nothing happens.
    w.chars[id as usize].level = MAX_LEVEL - 1;
    w.command(id, Command::Prestige { stat: ATT as u8 });
    w.step();
    assert_eq!((me(&w).level, me(&w).prestige), (MAX_LEVEL - 1, [0; STAT_COUNT]));
    // Away from the Ascendant nothing happens either.
    w.chars[id as usize].level = MAX_LEVEL;
    w.chars[id as usize].pos = w.terrain.lobby();
    w.command(id, Command::Prestige { stat: ATT as u8 });
    w.step();
    assert_eq!(me(&w).level, MAX_LEVEL);
    // At her: level 1, the stat raised on top of level 1's.
    w.chars[id as usize].pos = at;
    w.chars[id as usize].xp = 50;
    w.command(id, Command::Prestige { stat: ATT as u8 });
    w.step();
    assert_eq!((me(&w).level, me(&w).xp, me(&w).prestige[ATT]), (1, 0, 1));
    let base = stats_at(KNIGHT, 22, 1);
    let worn = me(&w).stats[DEF] - base[DEF];
    w.chars[id as usize].level = MAX_LEVEL;
    w.command(id, Command::Prestige { stat: HP as u8 });
    w.step();
    assert_eq!(me(&w).prestige[HP], 1);
    assert_eq!(me(&w).stats[DEF] - base[DEF], worn, "defense untouched");
    // A nonsense stat does nothing.
    w.chars[id as usize].level = MAX_LEVEL;
    w.command(id, Command::Prestige { stat: 200 });
    w.step();
    assert_eq!((me(&w).level, prestiges(&me(&w).prestige)), (MAX_LEVEL, 2));
    // Up to the limit, never past it.
    for _ in 0..30 {
        w.chars[id as usize].level = MAX_LEVEL;
        w.command(id, Command::Prestige { stat: SPD as u8 });
        w.step();
    }
    assert_eq!(prestiges(&me(&w).prestige), PRESTIGE_MAX);
    assert_eq!(me(&w).level, MAX_LEVEL, "the 21st is refused");
    // The bonus is exactly the picks.
    w.chars[id as usize].recompute();
    let mut no_bonus = me(&w);
    no_bonus.prestige = [0; STAT_COUNT];
    no_bonus.recompute();
    let gain = prestige_bonus(&me(&w).prestige);
    for k in 0..STAT_COUNT {
        assert_eq!(me(&w).stats[k] - no_bonus.stats[k], gain[k], "{}", STAT_NAMES[k]);
    }
    assert_eq!(gain[HP], PRESTIGE_GAIN[HP]);
    // A save with too many picks comes back capped.
    w.restore_prestige(id, [20, 20, 0, 0, 0, 0, 0, 0]);
    assert_eq!(me(&w).prestige, [20, 0, 0, 0, 0, 0, 0, 0]);
    w.audit().expect("prestige mints nothing");
}

/// Elixirs raise a stat for good up to the class's cap; a prestige wipes them. Dying at the
/// highest level is for good: everything worn and carried drops in bags anyone can open,
/// prestige and elixirs go, and the character starts again at level 1 with a starter kit.
/// Below the highest level a death is ordinary.
#[test]
fn elixirs_and_max_level_permadeath() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::world::{Command, PUBLIC};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 22, KNIGHT);
    let other = w.add_character(Kind::Visitor, 23, ARCHER);
    w.set_online(id, true);
    w.set_online(other, true);
    let me = |w: &World| w.chars[id as usize];
    // Drinking: +1 ATT for good, refused past the cap.
    let att = me(&w).stats[ATT];
    let cap = elixir_cap(KNIGHT, ATT);
    for _ in 0..cap + 2 {
        w.chars[id as usize].pack[0] = item::elixir(ATT);
        w.command(id, Command::UseItem { slot: 0 });
        w.step();
    }
    assert_eq!(me(&w).elixirs[ATT], cap);
    assert_eq!(me(&w).stats[ATT], att + cap as u16 * ELIXIR_GAIN[ATT]);
    assert_eq!(me(&w).pack[0], item::elixir(ATT), "the one past the cap stays in the pack");
    // A prestige wipes them.
    w.chars[id as usize].level = MAX_LEVEL;
    w.chars[id as usize].pos = lw_kernel::town::station_at(w.terrain.lobby(), lw_kernel::town::PRESTIGE);
    w.command(id, Command::Prestige { stat: DEF as u8 });
    w.step();
    assert_eq!((me(&w).level, me(&w).elixirs), (1, [0; STAT_COUNT]));
    // A save over the cap comes back capped.
    w.restore_elixirs(id, [200; STAT_COUNT]);
    assert_eq!(me(&w).elixirs[DEF], elixir_cap(KNIGHT, DEF));
    // A death is for good at any level (Austin, 2026-12-13; it was only at the highest).
    assert!(w.fallen.is_empty() && !w.bags.iter().any(|b| b.owner == PUBLIC));
    let t6 = item::weapon(KNIGHT, 6);
    w.chars[id as usize].level = 3;
    w.chars[id as usize].equip[0] = t6;
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    for k in 0..12 {
        w.chars[id as usize].pack[k] = item::weapon(KNIGHT, 1);
    }
    w.chars[id as usize].recompute();
    let fell_at = me(&w).pos;
    w.chars[id as usize].status = [0; lw_kernel::status::COUNT];
    w.wound(id, 1_000_000);
    assert_eq!(w.fallen.len(), 1);
    assert_eq!((w.fallen[0].id, w.fallen[0].level, w.fallen[0].prestige[DEF]), (id, 3, 1));
    assert_eq!(me(&w).level, 1);
    assert_eq!((me(&w).prestige, me(&w).elixirs), ([0; STAT_COUNT], [0; STAT_COUNT]));
    assert_eq!(me(&w).equip, item::starter(KNIGHT));
    assert!(me(&w).pack.iter().all(|&g| g == 0));
    let public: Vec<_> = w.bags.iter().filter(|b| b.owner == PUBLIC).copied().collect();
    let dropped: Vec<item::Gear> = public.iter().flat_map(|b| b.items).filter(|&g| g != 0).collect();
    assert!(dropped.contains(&t6) && dropped.len() >= 4 + 12, "everything worn and carried: {dropped:?}");
    assert!(public.iter().all(|b| b.pos.dist2(fell_at) <= (ONE as i64 * 2).pow(2)));
    // Anyone may take from them: the other player stands on the first and takes a slot.
    while !me(&w).alive() {
        w.step();
    }
    let first = public[0].pos;
    w.chars[other as usize].pos = first;
    w.chars[other as usize].pack = [0; item::PACK_SLOTS];
    let had: Vec<item::Gear> = w.bags.iter().filter(|b| b.owner == PUBLIC && b.pos == first).flat_map(|b| b.items).collect();
    let pick = had.iter().position(|&g| g != 0).unwrap();
    w.command(other, Command::MoveItem { from: item::AT_BAG + pick as u8, to: item::AT_PACK });
    w.step();
    assert_eq!(w.chars[other as usize].pack[0], had[pick]);
}

#[test]
#[ignore]
fn level_pace_report() {
    let mut h = small(42, 150, 0);
    for m in (5..=40).step_by(5) {
        for _ in 0..secs(300) {
            h.step();
        }
        let mut lv: Vec<u16> = h.world.chars.iter().filter(|c| c.online && c.kind == Kind::Resident).map(|c| c.level).collect();
        lv.sort();
        let n = lv.len();
        println!("{m:2} min: median {} p90 {} max {}", lv[n / 2], lv[n * 9 / 10], lv[n - 1]);
    }
}

/// Austin (2026-12-11): when the Abyss's final boss falls, a way out opens beside it and the
/// residents leave through it, instead of standing about until the Abyss closes.
#[test]
fn residents_leave_the_abyss_when_its_boss_falls() {
    use lw_kernel::terrain::ABYSS;
    let mut h = small(42, 60, 0);
    for _ in 0..secs(60) {
        h.step();
    }
    h.world.close_realm(0);
    h.step();
    let inside = |h: &Harness| h.world.chars.iter().filter(|c| c.online && c.kind == Kind::Resident && h.world.terrain.pocket_at(c.pos) == Some(ABYSS)).count();
    let dragged = inside(&h);
    assert!(dragged >= 10, "only {dragged} residents in the Abyss");
    let (first, count) = (h.world.instances[ABYSS].first, h.world.instances[ABYSS].count);
    // Every demon down at once (the fight itself is another test's business).
    let killer = h.world.chars.iter().find(|c| c.online && h.world.terrain.pocket_at(c.pos) == Some(ABYSS)).unwrap().id;
    for m in first..first + count {
        if h.world.monsters[m as usize].respawn_at == 0 {
            h.world.strike(m, killer, 100_000_000);
        }
    }
    assert!(h.world.portals.iter().filter(|p| p.pocket as usize == ABYSS).count() >= 2, "a way out by the throne, besides the entrance");
    let mut gone_by = None;
    for t in 0..secs(30) {
        h.step();
        if gone_by.is_none() && inside(&h) * 4 <= dragged {
            gone_by = Some(t);
        }
    }
    let left = inside(&h);
    // They walked out, long before the Abyss would have thrown them out.
    assert!(gone_by.is_some_and(|t| t < secs(lw_kernel::dungeon::CLEARED_SECS) - secs(10)), "left by tick {gone_by:?}");
    assert!(left * 4 <= dragged, "{left} of {dragged} residents still in the Abyss 30 s after the boss fell");
}

/// Austin (2026-12-11): a key can be used in Pocket Dim, and the way out that opens where a
/// dungeon's boss falls leads back where the run began: Pocket Dim for that one; the realm
/// for one opened out there, unless the realm has collapsed meanwhile.
#[test]
fn keys_work_in_pocket_dim_and_the_way_out_leads_home() {
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(9, 16), pack());
    let me = w.add_character(Kind::Visitor, 77, 0);
    w.set_online(me, true);
    let run = |w: &mut World, start: V2| -> V2 {
        w.chars[me as usize].pos = start;
        w.chars[me as usize].pack[0] = lw_kernel::item::key(0);
        w.command(me, Command::UseItem { slot: 0 });
        w.step();
        assert_eq!(w.chars[me as usize].pack[0], 0, "the key was used");
        w.command(me, Command::EnterRealm);
        w.step();
        let slot = w.terrain.pocket_at(w.chars[me as usize].pos).expect("into the dungeon");
        let (first, count) = (w.instances[slot].first, w.instances[slot].count);
        w.strike(first + count - 1, me, 100_000_000);
        let exit = w.portals.iter().filter(|p| p.pocket as usize == slot && w.terrain.pocket_at(p.pos) == Some(slot)).map(|p| p.pos).find(|p| p.dist2(w.terrain.pockets[slot].entrance) > sq(tiles(4))).expect("a way out where the boss fell");
        let c = &mut w.chars[me as usize];
        (c.pos, c.hp) = (exit, c.max_hp());
        w.command(me, Command::EnterRealm);
        w.step();
        w.chars[me as usize].pos
    };
    let start = V2::new(w.town.x + tiles(3), w.town.y + tiles(3));
    let home = run(&mut w, start);
    assert!(w.in_town(home), "opened in Pocket Dim, back to Pocket Dim: at {:?}, town {:?}, pocket {:?}, dead {}", home, w.town, w.terrain.pocket_at(home), w.chars[me as usize].dead_until);
    let field = V2::new(w.terrain.realm().x + tiles(30), w.terrain.realm().y);
    let back = run(&mut w, field);
    assert!(back.dist2(field) <= sq(ONE), "opened in the realm, back to the spot");
    // Again, but the realm collapses while we are inside.
    w.chars[me as usize].pos = field;
    w.chars[me as usize].pack[0] = lw_kernel::item::key(0);
    w.command(me, Command::UseItem { slot: 0 });
    w.step();
    w.command(me, Command::EnterRealm);
    w.step();
    w.closed_until[0] = w.tick + secs(600);
    let slot = w.terrain.pocket_at(w.chars[me as usize].pos).unwrap();
    w.chars[me as usize].pos = w.terrain.pockets[slot].entrance;
    w.command(me, Command::EnterRealm);
    w.step();
    assert!(w.in_town(w.chars[me as usize].pos), "the realm is gone: out to Pocket Dim");
}

/// Austin's Market, after the Grand Exchange: listings are plain (enchantments wiped), buys
/// have a four-hour limit, and offers of players away for days wait for them.
#[test]
fn market_lists_plain_limits_buys_and_pauses_the_away() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::town;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let (a, b) = (w.add_character(Kind::Visitor, 31, KNIGHT), w.add_character(Kind::Visitor, 32, ARCHER));
    for id in [a, b] {
        w.set_online(id, true);
        assert!(w.in_town(w.chars[id as usize].pos));
    }
    let run = |w: &mut World, id: u32, cmd: Command| {
        w.command(id, cmd);
        w.step();
        w.audit().expect("conservation");
    };
    let sword = item::weapon(KNIGHT, 2);
    let shiny = sword | item::Mods { rarity: 2, ..Default::default() }.pack();
    assert_ne!(shiny, sword);
    let (ai, bi) = (a as usize, b as usize);
    w.chars[ai].pack = [0; item::PACK_SLOTS];
    w.chars[ai].pack[0] = sword;
    w.chars[ai].pack[1] = shiny;
    // Selling the enchanted one: that one goes, listed as the plain sword.
    run(&mut w, a, Command::Offer { slot: 0, code: shiny, buy: false, qty: 1, price: 500 });
    assert_eq!((w.chars[ai].pack[0], w.chars[ai].pack[1]), (sword, 0));
    assert_eq!(w.exchange.offers[ai][0].code, sword);
    assert!(w.guide(sword) > 0);
    // a goes away for days: the offer stays but does not trade.
    w.set_online(a, false);
    w.away_since[ai] = -OFFERS_PAUSE_AFTER;
    for _ in 0..secs(61) {
        w.step();
    }
    assert!(w.exchange.paused[ai]);
    w.chars[bi].bank = 100_000;
    w.ledger.gold_minted += 100_000 - START_GOLD;
    // A buy for 20 swords is cut to the limit of 8; nothing trades while a is away.
    run(&mut w, b, Command::Offer { slot: 0, code: sword, buy: true, qty: 20, price: 600 });
    let o = w.exchange.offers[bi][0];
    assert_eq!((o.qty, o.done), (town::buy_limit(sword), 0));
    w.exchange.check().unwrap();
    // a comes back: the sword sells at once, at the waiting buyer's price.
    w.set_online(a, true);
    assert!(!w.exchange.paused[ai]);
    assert_eq!(w.exchange.offers[bi][0].done, 1);
    assert_eq!(w.exchange.offers[ai][0].gold, 600 - town::tax(600, 1));
    w.audit().expect("conservation");
    w.exchange.check().unwrap();
    // A restart keeps guide prices, buy-limit counts and time away (in real seconds, so the
    // time the server was down counts too).
    w.set_online(a, false);
    for _ in 0..secs(10) {
        w.step();
    }
    let now = 1_800_000_000;
    let (fa, fb, guides) = (w.market_field(a, now), w.market_field(b, now), w.guides_text());
    assert!(fa.starts_with(&(now - 10).to_string()), "{fa}");
    assert!(fb.starts_with("0;") && fb.contains(&format!("{sword}:")), "{fb}");
    let mut w2 = World::new(WorldConfig::for_seats(5, 16), pack());
    let (a2, b2) = (w2.add_character(Kind::Visitor, 31, KNIGHT), w2.add_character(Kind::Visitor, 32, ARCHER));
    // Restored a day later: a has been away a day and ten seconds; b's window is over.
    let later = now + 86_400;
    w2.restore_market(a2, &fa, later);
    w2.restore_market(b2, &fb, now + 60);
    w2.restore_guides(&guides);
    assert_eq!(w2.guide(sword), w.guide(sword));
    assert_eq!(w2.tick as i64 - w2.away_since[a2 as usize], (86_400 + 10) * TICK_HZ as i64);
    let room = w2.exchange.buy_room(b2, sword, w2.tick as i64, BUY_WINDOW, town::buy_limit(sword));
    assert_eq!(room, town::buy_limit(sword) - 8, "b already bought its 8");
}

#[test]
fn overgrown_portals_stand_in_the_outer_rings_for_good() {
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(9, 16), pack());
    let fixed: Vec<_> = w.sites.iter().filter(|s| s.fixed).copied().collect();
    assert_eq!(fixed.len(), lw_kernel::dungeon::OVERGROWN_PER_REALM * lw_kernel::terrain::REALMS, "two in every realm");
    for s in &fixed {
        assert!(w.content.dungeon(s.dungeon).overgrown());
        assert!(w.terrain.ring(s.pos) >= lw_kernel::terrain::OUTER_RING as u8, "in the outer rings: ring {}", w.terrain.ring(s.pos));
    }
    // No key leads there: the shop has none.
    let ds = &w.content.dungeons;
    for d in (0..ds.len()).filter(|&d| ds[d].overgrown()) {
        assert!(!lw_kernel::town::shop_catalogue(ds).contains(&(lw_kernel::item::key(d as u8) as u64)));
    }
    for _ in 0..TICK_HZ * 3 {
        w.step();
    }
    // Only the realms that are up have theirs standing (at the start, the first alone).
    for s in &fixed {
        if s.realm != 0 {
            assert!(!w.portals.iter().any(|p| p.pos == s.pos), "a realm that is not up has no portals");
            continue;
        }
        let p = w.portals.iter().find(|p| p.pos == s.pos).expect("its portal stands");
        assert_eq!(p.expires, u32::MAX, "and never runs out");
    }
    // In, the boss down: the instance closes, and a fresh one opens behind the same portal.
    let me = w.add_character(Kind::Visitor, 78, 0);
    w.set_online(me, true);
    let site = fixed[0];
    w.chars[me as usize].pos = site.pos;
    w.command(me, Command::EnterRealm);
    w.step();
    let slot = w.terrain.pocket_at(w.chars[me as usize].pos).expect("into the Overgrown dungeon");
    assert_eq!(w.instances[slot].dungeon, site.dungeon);
    let (first, count) = (w.instances[slot].first, w.instances[slot].count);
    w.strike(first + count - 1, me, 100_000_000);
    for _ in 0..TICK_HZ * (lw_kernel::dungeon::CLEARED_SECS + 3) {
        w.step();
        w.chars[me as usize].hp = w.chars[me as usize].max_hp();
    }
    assert!(w.terrain.pocket_at(w.chars[me as usize].pos).is_none(), "out when it closed");
    assert!(w.portals.iter().any(|p| p.pos == site.pos && p.expires == u32::MAX), "the portal still stands");
}

/// Shared kills (Austin, 2026-12-12): everyone near who dealt enough of an enemy's health
/// rolls its loot into their own bag, the killer gets all its XP and every other helper or
/// bystander half; someone who only scratched it gets XP but no loot roll.
#[test]
fn kills_share_loot_by_damage_and_xp_by_presence() {
    use lw_kernel::class::*;
    let content = lw_kernel::content::Content::shipped();
    let mut w = World::new(WorldConfig { seed: 11, seats: 0, side_tiles: 160, camps: 0 }, std::sync::Arc::new(content));
    w.sites.clear();
    let realm = w.terrain.realm();
    let ids: Vec<u32> = (0..4).map(|k| {
        let id = w.add_character(Kind::Visitor, 1, [KNIGHT, KNIGHT, KNIGHT, KNIGHT][k]);
        w.set_online(id, true);
        w.chars[id as usize].pos = V2::new(realm.x + tiles(k as i32), realm.y);
        id
    }).collect();
    let (killer, helper, scratcher, bystander) = (ids[0], ids[1], ids[2], ids[3]);
    w.step();
    // A boss always drops something, so the helper's own roll must leave a bag.
    let boss = (0..w.content.monsters.len()).find(|&k| w.content.monsters[k].boss).expect("a boss") as u16;
    let at = V2::new(realm.x + tiles(2), realm.y + tiles(2));
    let m = w.spawn_monster(boss, 3, at);
    let hp = w.monsters[m as usize].hp;
    let total = |w: &World, i: u32| (1..w.chars[i as usize].level).map(xp_need).sum::<u32>() + w.chars[i as usize].xp;
    let xp0: Vec<u32> = ids.iter().map(|&i| total(&w, i)).collect();
    w.strike(m, helper, hp / 2);
    w.strike(m, scratcher, 1);
    w.strike(m, killer, hp);
    assert!(w.monsters[m as usize].hp <= 0, "it died");
    let bags = |w: &World, id: u32| w.bags.iter().filter(|b| b.owner == id).count();
    assert!(bags(&w, killer) > 0, "the killer has a bag");
    assert!(bags(&w, helper) > 0, "the helper rolled its own loot");
    assert_eq!(bags(&w, scratcher), 0, "a scratch does not qualify for loot");
    assert_eq!(bags(&w, bystander), 0, "standing by does not qualify for loot");
    let got: Vec<u32> = ids.iter().zip(&xp0).map(|(&i, &x)| total(&w, i) - x).collect();
    assert!(got[0] > 0);
    assert_eq!(got[1], got[0] / 2, "a helper gets half");
    assert_eq!(got[2], got[0] / 2, "so does anyone who hurt it");
    assert_eq!(got[3], got[0] / 2, "and anyone standing near");
    assert!(w.dealt.get(&m).is_none(), "the damage record goes with it");
    w.audit().expect("conservation");
}

/// Bag colours rank by the best item inside, and the best three last twice as long.
#[test]
fn bag_colours_follow_the_best_item() {
    use lw_kernel::item::{self, *};
    let key = (0..=255u8).find(|&b| item::item(b as Gear).is_some_and(|i| i.slot == KEY)).unwrap() as Gear;
    assert_eq!(bag_color(&[HEALTH_POTION as Gear]), BAG_BROWN);
    assert_eq!(bag_color(&[FURY_TINCTURE as Gear, HEALTH_POTION as Gear]), BAG_PINK);
    assert_eq!(bag_color(&[EGG_ITEM as Gear, FURY_TINCTURE as Gear]), BAG_EGG);
    assert_eq!(bag_color(&[key, EGG_ITEM as Gear]), BAG_GOLD);
    assert_eq!(bag_color(&[GOLD_POUCH as Gear, key]), BAG_WHITE);
    assert_eq!(bag_color(&[0, 0]), BAG_BROWN);
    assert!(bag_lasts_long(BAG_ORANGE) && bag_lasts_long(BAG_WHITE) && bag_lasts_long(BAG_GOLD) && bag_lasts_long(BAG_PINK) && !bag_lasts_long(BAG_BROWN));
}

/// Austin: residents never buy anything on the Market; they only sell, at the guide price.
#[test]
fn residents_only_sell_on_the_market() {
    let mut h = small(11, 60, 0);
    for _ in 0..secs(900) {
        h.step();
        for (id, slots) in h.world.exchange.offers.iter().enumerate() {
            for o in slots.iter().filter(|o| o.code != 0) {
                assert!(!o.buy || h.world.chars[id].kind == Kind::Visitor, "resident {id} placed a buy offer");
            }
        }
    }
    let listed = h.world.exchange.offers.iter().flatten().filter(|o| o.code != 0 && !o.buy).count();
    assert!(listed > 0, "residents should list things for sale");
    h.world.audit().expect("conservation");
}

/// Gold is coins (Austin, 2026-12-12): the bank's coins and the carried stack move at the
/// chest, the account's whole purse follows the character played, dying costs no gold, and a
/// permadeath leaves the carried coins on the ground for anyone, until the bag runs out.
#[test]
fn coins_bank_purse_and_deaths() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::town;
    use lw_kernel::world::Command;
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let (a, b) = (w.add_character(Kind::Visitor, 31, KNIGHT), w.add_character(Kind::Visitor, 32, ARCHER));
    for id in [a, b] {
        w.set_online(id, true);
    }
    let run = |w: &mut World, id: u32, cmd: Command| {
        w.command(id, cmd);
        w.step();
        w.audit().expect("conservation");
    };
    w.chars[a as usize].pos = town::station_at(w.town, town::HIDEOUT_PORTAL);
    run(&mut w, a, Command::EnterRealm);
    w.chars[a as usize].pos = w.terrain.chest(0);
    assert_eq!(w.chars[a as usize].bank, START_GOLD, "players start with no gold");
    w.chars[a as usize].bank += 300_000;
    w.ledger.gold_minted += 300_000;
    let bank = w.chars[a as usize].bank;
    // Take some out: one stack in the pack; more joins it; all of it empties the bank.
    run(&mut w, a, Command::BankCoins { amount: 1_000 });
    let slot = w.chars[a as usize].pack.iter().position(|&g| item::coins_of(g).is_some()).unwrap();
    assert_eq!((w.chars[a as usize].pack[slot], w.chars[a as usize].bank), (item::coins(1_000), bank - 1_000));
    run(&mut w, a, Command::BankCoins { amount: 0 });
    assert_eq!((w.chars[a as usize].pack[slot], w.chars[a as usize].bank), (item::coins(bank), 0));
    assert_eq!(w.chars[a as usize].pack.iter().filter(|&&g| item::coins_of(g).is_some()).count(), 1);
    // And back in, onto the bank's coins (no slot used).
    let used = w.vaults[a as usize].iter().filter(|&&v| v != 0).count();
    run(&mut w, a, Command::Vault { slot: 255, pack: slot as u8, into_bank: true });
    assert_eq!((w.chars[a as usize].pack[slot], w.chars[a as usize].bank), (0, bank));
    assert_eq!(w.vaults[a as usize].iter().filter(|&&v| v != 0).count(), used);
    // Only at the chest.
    let ch = w.terrain.chest(0);
    w.chars[a as usize].pos = lw_kernel::fx::V2::new(ch.x + tiles(6), ch.y);
    run(&mut w, a, Command::BankCoins { amount: 0 });
    assert_eq!(w.chars[a as usize].bank, bank, "away from the chest nothing moves");

    // Splitting a carried stack: an exact amount into a free slot, or half; never all of it.
    w.chars[a as usize].pos = w.terrain.chest(0);
    run(&mut w, a, Command::BankCoins { amount: 25_000 });
    let slot = w.chars[a as usize].pack.iter().position(|&g| item::coins_of(g).is_some()).unwrap();
    run(&mut w, a, Command::SplitCoins { slot: slot as u8, amount: 10_000 });
    let stacks: Vec<i64> = w.chars[a as usize].pack.iter().filter_map(|&g| item::coins_of(g)).collect();
    assert_eq!(stacks, vec![15_000, 10_000]);
    run(&mut w, a, Command::SplitCoins { slot: slot as u8, amount: 15_000 });
    run(&mut w, a, Command::SplitCoins { slot: slot as u8, amount: 0 });
    let stacks: Vec<i64> = w.chars[a as usize].pack.iter().filter_map(|&g| item::coins_of(g)).collect();
    assert_eq!(stacks.iter().sum::<i64>(), 25_000);
    assert_eq!(stacks.len(), 3, "half split off; the whole stack is not a split");

    // One purse: b's bank and carried coins go to a.
    w.chars[b as usize].pack[4] = item::coins(777);
    w.ledger.gold_minted += 777;
    let total = w.chars[a as usize].purse() + w.chars[b as usize].purse();
    w.set_online(b, false);
    w.move_purse(b, a);
    w.audit().unwrap();
    assert_eq!((w.chars[a as usize].purse(), w.chars[b as usize].purse()), (total, 0));

    // A death costs no gold fee, but it is for good at any level (Austin, 2026-12-13): the
    // carried coins go on the ground with the rest (the bank's stay), and are gone when the
    // bag runs out.
    let p2 = w.chars[a as usize].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[a as usize].pack[p2] = item::coins(5_000);
    w.ledger.gold_minted += 5_000;
    w.chars[a as usize].pos = w.terrain.chest(0);
    let banked = w.chars[a as usize].bank;
    let money = w.money_supply();
    w.chars[a as usize].status = [0; lw_kernel::status::COUNT];
    w.wound(a, 1_000_000);
    w.step();
    w.audit().unwrap();
    assert_eq!((w.chars[a as usize].bank, w.chars[a as usize].pack_coins()), (banked, 0));
    let on_ground: i64 = w.bags.iter().flat_map(|b| b.items).filter_map(item::coins_of).sum();
    let carried = 5_000 + 25_000;
    assert_eq!(on_ground, carried);
    assert_eq!(w.money_supply(), money, "nothing is burned yet");
    for _ in 0..lw_kernel::world::PUBLIC_BAG_TTL + 3 * TICK_HZ {
        w.step();
    }
    w.audit().unwrap();
    assert_eq!(w.money_supply(), money - carried, "the bag ran out, and its coins with it");
}

/// Residents anywhere inside a walled lair, alive boss and all, walk out through a doorway on
/// their way to their hunt instead of pacing up and down a wall (Austin saw them pace for ten
/// seconds or so, 2026-12-13: the plan led to the door, then the open floor ahead pulled them
/// back in).
#[test]
fn residents_walk_out_of_lairs_without_pacing() {
    use lw_kernel::terrain::{blocked, in_room, LAIR_HALF};
    for seed in [31u64, 9] {
        let mut h = small(seed, 300, 0);
        h.mature();
        for _ in 0..secs(20) {
            h.step();
        }
        let lairs: Vec<V2> = h.world.terrain.lairs.iter().map(|l| l.center()).collect();
        let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| {
            let c = &h.world.chars[i];
            c.online && c.dead_until == 0 && !h.world.in_town(c.pos) && h.world.terrain.pocket_at(c.pos).is_none()
        }).collect();
        let offs = [-12, -9, -6, -3, 0, 3, 6, 9, 12];
        let mut placed = Vec::new();
        'fill: for l in &lairs {
            for &dx in &offs {
                for &dy in &offs {
                    if placed.len() >= ids.len() {
                        break 'fill;
                    }
                    let at = V2::new(l.x + tiles(dx), l.y + tiles(dy));
                    if blocked(h.world.terrain.at(at)) {
                        continue;
                    }
                    let i = ids[placed.len()];
                    h.world.chars[i].pos = at;
                    placed.push((i, *l));
                }
            }
        }
        assert!(placed.len() >= 100, "only {} placed", placed.len());
        let mut left = vec![false; placed.len()];
        for _ in 0..secs(16) {
            h.step();
            for (k, &(i, l)) in placed.iter().enumerate() {
                let c = &h.world.chars[i];
                left[k] |= !in_room(l, LAIR_HALF, c.pos) || !c.online || c.dead_until != 0;
            }
        }
        let stuck = left.iter().filter(|&&l| !l).count();
        assert_eq!(stuck, 0, "seed {seed}: {stuck} of {} residents never got out of the lair", placed.len());
    }
}

/// The Insurance Agent (Austin 2026-12-13): only at the agent, 15% of stock value, one cover
/// per item; insured items stay out of the death bags and come back, and the cover is used up.
#[test]
fn insurance_keeps_items_through_one_death() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::world::{Command, PUBLIC};
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 31, KNIGHT);
    w.set_online(id, true);
    let sword = item::weapon(KNIGHT, 6);
    let spare = item::weapon(KNIGHT, 3);
    let ring = item::ring(ATT as u8, 2);
    let i = id as usize;
    w.chars[i].equip[0] = sword;
    w.chars[i].pack = [0; item::PACK_SLOTS];
    w.chars[i].pack[1] = spare;
    w.chars[i].pack[2] = ring;
    w.chars[i].bank = 10_000_000;
    w.chars[i].recompute();
    let cost = lw_kernel::town::insurance_cost(sword, &w.content.dungeons).unwrap();
    assert_eq!(cost, lw_kernel::town::price_in(sword, &w.content.dungeons) * 15 / 100);
    // Away from the agent nothing happens.
    w.command(id, Command::Insure { at: 0 });
    w.step();
    assert!(w.insured[i].is_empty());
    w.chars[i].pos = lw_kernel::town::station_at(w.terrain.lobby(), lw_kernel::town::INSURANCE);
    let burned = w.ledger.gold_burned;
    w.command(id, Command::Insure { at: 0 });
    w.command(id, Command::Insure { at: 0 });
    w.command(id, Command::Insure { at: item::AT_PACK + 1 });
    w.step();
    assert_eq!(w.insured[i], vec![sword, spare], "one cover per item");
    let spare_cost = lw_kernel::town::insurance_cost(spare, &w.content.dungeons).unwrap();
    assert_eq!(w.ledger.gold_burned - burned, (cost + spare_cost) as _);
    assert_eq!(w.chars[i].bank, 10_000_000 - cost - spare_cost);
    // Coins can't be insured.
    w.chars[i].pack[3] = item::coins(500);
    w.command(id, Command::Insure { at: item::AT_PACK + 3 });
    w.step();
    assert_eq!(w.insured[i].len(), 2);
    // Death: the sword comes back worn, the spare in the pack, the ring drops.
    w.chars[i].level = 5;
    w.chars[i].status = [0; lw_kernel::status::COUNT];
    w.wound(id, 1_000_000);
    assert_eq!(w.fallen.last().unwrap().kept, 2);
    assert_eq!(w.chars[i].equip[0], sword);
    assert_eq!(w.chars[i].pack[0], spare);
    assert_eq!(w.chars[i].level, 1);
    let dropped: Vec<item::Gear> = w.bags.iter().filter(|b| b.owner == PUBLIC).flat_map(|b| b.items).filter(|&g| g != 0).collect();
    assert!(dropped.contains(&ring) && !dropped.contains(&sword) && !dropped.contains(&spare));
    assert!(w.insured[i].is_empty(), "the cover is used up");
}

/// Fortunate rolls at most 10% a piece; an Elixir of Fortune adds 15% for 30 minutes of play.
#[test]
fn fortune_elixir_and_loot_enchant() {
    use lw_kernel::class::*;
    use lw_kernel::item;
    use lw_kernel::world::Command;
    assert_eq!(item::ENCHANTS.iter().find(|e| e.name == "Fortunate").map(|e| (*e.values.iter().max().unwrap(), e.slots)), Some((10, 0b1111)));
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 32, ARCHER);
    w.set_online(id, true);
    let i = id as usize;
    assert_eq!(w.chars[i].loot_pct(), 100);
    w.chars[i].pack[4] = item::FORTUNE_ELIXIR as item::Gear;
    w.command(id, Command::UseItem { slot: 4 });
    w.step();
    assert_eq!(w.chars[i].pack[4], 0);
    assert_eq!(w.chars[i].loot_pct(), 115);
    assert!(w.chars[i].luck > secs(item::LOOT_BOOST_SECS) - 5);
    assert_eq!(w.chars[i].elixirs, [0; STAT_COUNT], "not a stat elixir");
    w.chars[i].luck = 1;
    w.step();
    assert_eq!(w.chars[i].loot_pct(), 100);
}

/// Admin bot summon: residents come to an open realm or a dungeon instance, never past its cap,
/// and can be sent home again.
#[test]
fn summoned_residents_fill_a_place_up_to_its_cap() {
    let mut h = small(11, 120, 0);
    for _ in 0..secs(20) {
        h.step();
    }
    // Pocket Dim takes no summons.
    let town = h.world.spawn_point(0);
    assert!(h.summon_residents(town, 10).is_err());
    // A realm: the centre of the first open one.
    let k = (0..lw_kernel::terrain::REALMS).find(|&k| h.world.realm_open(k)).expect("an open realm");
    let at = h.world.terrain.realm_center(k);
    let before = h.world.realm_population(k);
    let came = h.summon_residents(at, 7).expect("summon to a realm");
    assert!(came > 0 && came <= 7);
    assert_eq!(h.world.realm_population(k), before + came);
    // A dungeon: open one beside the realm centre and summon into it, with the cap set low.
    let mut t = h.world.tune;
    t.set(lw_kernel::tune::DUNGEON_CAP, 5);
    t.set(lw_kernel::tune::ABYSS_CAP, 5);
    h.world.set_tune(t);
    let kind = (0..h.world.content.dungeons.len()).find(|&d| h.world.open_instance(d as u8, at, 600, 0)).expect("a dungeon opens");
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind as u8).unwrap();
    let inside = h.world.terrain.pockets[slot].entrance;
    assert_eq!(h.summon_residents(inside, 50), Ok(5));
    assert_eq!(h.world.players_in(slot), 5);
    assert!(h.summon_residents(inside, 1).is_err(), "full");
    for _ in 0..secs(2) {
        h.step();
    }
    assert!(h.send_residents_home(inside) > 0);
    for _ in 0..secs(5) {
        h.step();
    }
    assert!(h.world.players_in(slot) < 5, "sent home");
}

/// Monsters are named on the wire in 15 bits: within its realm for a realm's monster, past the
/// largest realm block for the rest. A full-sized world (more than 32,768 monsters in all) still
/// gives every monster a name nobody near it shares: none twice in one realm, and the rest
/// (dungeons, events, adds) each once.
#[test]
fn monster_tags_are_unique_where_anyone_can_see_them() {
    let w = World::new(WorldConfig::for_seats(7, MAX_SEATS), pack());
    assert!(w.monster_tags_fit(), "{} monsters", w.monsters.len());
    let tags = w.monster_tags();
    let widest = w.realm_blocks.iter().map(|b| b.mon_cap).max().unwrap() as u16;
    let end = w.realm_blocks.iter().map(|b| b.mons + b.mon_cap).max().unwrap() as usize;
    for b in &w.realm_blocks {
        let mut seen: Vec<u16> = (b.mons as usize..(b.mons + b.mon_cap) as usize).map(|i| tags.tag(i)).collect();
        assert!(seen.iter().all(|&t| t < widest));
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), b.mon_cap as usize);
    }
    let mut rest: Vec<u16> = (end..w.monsters.len()).map(|i| tags.tag(i)).collect();
    assert!(rest.iter().all(|&t| t >= widest && t < 0x8000));
    rest.sort_unstable();
    rest.dedup();
    assert_eq!(rest.len(), w.monsters.len() - end);
    assert_eq!(w.monster_tag(end), widest);
}
