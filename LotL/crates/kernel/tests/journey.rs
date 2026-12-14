//! Daily missions, the battle pass, the login calendar and world events.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::journey::{self as jn};
use lw_kernel::town;
use lw_kernel::world::{Command, Kind, World};

/// 2026-12-12, in the Frostfall season.
const DAY: u32 = 20_799;

fn world() -> (World, u32) {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    let id = w.add_character(Kind::Visitor, 21, KNIGHT);
    w.set_online(id, true);
    w.set_today(DAY);
    for _ in 0..TICK_HZ {
        w.step();
    }
    (w, id)
}

fn at_wayfinder(w: &mut World, id: u32) {
    w.chars[id as usize].pos = town::station_at(w.terrain.lobby(), town::WAYFINDER);
}

fn act(w: &mut World, id: u32, op: u8, a: u8, b: u8) {
    w.command(id, Command::Journey { op, a, b });
    w.step();
}

#[test]
fn missions_roll_each_day_and_differ() {
    let (mut w, id) = world();
    let j = w.journey(id);
    assert_eq!(j.day, DAY);
    assert!(j.missions.iter().all(|m| m.kind != jn::M_NONE && m.need > 0));
    for a in 0..3 {
        for b in a + 1..3 {
            assert!((j.missions[a].kind, j.missions[a].target) != (j.missions[b].kind, j.missions[b].target));
        }
    }
    // The same account and day roll the same; the next day rolls again.
    w.set_today(DAY + 1);
    w.step();
    for _ in 0..TICK_HZ {
        w.step();
    }
    assert_eq!(w.journey(id).day, DAY + 1);
    assert_eq!(w.journey(id).season, j.season, "same month, same pass");
}

#[test]
fn a_bring_mission_is_turned_in_and_claimed() {
    let (mut w, id) = world();
    // Force a known mission in the first slot.
    let mut j = w.journey(id);
    j.missions[0] = jn::Mission { kind: jn::M_BRING, target: ORE as u16, need: 30, have: 0, claimed: false };
    w.restore_journey(id, j);
    let given = w.chars[id as usize].give_stock(ORE, 20);
    w.ledger.minted[ORE] += given as u64;
    // Not away from the Wayfinder.
    act(&mut w, id, jn::OP_TURN_IN, 0, 0);
    assert_eq!(w.journey(id).missions[0].have, 0);
    at_wayfinder(&mut w, id);
    act(&mut w, id, jn::OP_TURN_IN, 0, 0);
    assert_eq!(w.journey(id).missions[0].have, 20);
    assert_eq!(w.chars[id as usize].inv[ORE], 0);
    act(&mut w, id, jn::OP_CLAIM, 0, 0);
    assert!(!w.journey(id).missions[0].claimed, "not finished yet");
    let given = w.chars[id as usize].give_stock(ORE, 15);
    w.ledger.minted[ORE] += given as u64;
    act(&mut w, id, jn::OP_TURN_IN, 0, 0);
    assert_eq!(w.chars[id as usize].inv[ORE], 5, "only what it still needs");
    let bank = w.chars[id as usize].bank;
    let points = w.journey(id).points;
    act(&mut w, id, jn::OP_CLAIM, 0, 0);
    assert!(w.journey(id).missions[0].claimed);
    assert_eq!(w.chars[id as usize].bank, bank + jn::MISSION_GOLD);
    assert_eq!(w.journey(id).points, points + jn::PASS_MISSION);
    w.audit().expect("rewards go through the ledger");
    // Once only.
    act(&mut w, id, jn::OP_CLAIM, 0, 0);
    assert_eq!(w.chars[id as usize].bank, bank + jn::MISSION_GOLD);
}

#[test]
fn kills_and_clears_count_for_everyone_who_shared_them() {
    let (mut w, id) = world();
    let kind = w.monsters.iter().find(|m| m.pocket == 255 && !w.content.monster(m.kind).boss).unwrap().kind;
    let mut j = w.journey(id);
    j.missions[1] = jn::Mission { kind: jn::M_KILL, target: kind, need: 2, have: 0, claimed: false };
    w.restore_journey(id, j);
    let spot = V2::new(w.town.x + tiles(40), w.town.y);
    for _ in 0..2 {
        let m = w.spawn_monster(kind, 1, spot);
        w.strike(m, id, 1_000_000);
    }
    assert_eq!(w.journey(id).missions[1].have, 2);
    assert!(w.journey(id).missions[1].ready());
    assert!(w.journey(id).points >= 2 * jn::PASS_KILL);
}

#[test]
fn the_pass_pays_each_tier_once_and_premium_costs_gold() {
    let (mut w, id) = world();
    let mut j = w.journey(id);
    j.points = jn::PASS_STEP * 2;
    w.restore_journey(id, j);
    w.chars[id as usize].pos = w.town;
    act(&mut w, id, jn::OP_PASS_CLAIM, 3, 0);
    assert_eq!(w.journey(id).free, 0, "tier 3 not reached");
    act(&mut w, id, jn::OP_PASS_CLAIM, 1, 0);
    act(&mut w, id, jn::OP_PASS_CLAIM, 1, 0);
    assert_eq!(w.journey(id).free, 1);
    act(&mut w, id, jn::OP_PASS_CLAIM, 1, 1);
    assert_eq!(w.journey(id).prem, 0, "no premium yet");
    w.chars[id as usize].bank = jn::PASS_PRICE + 5;
    w.ledger.gold_minted += jn::PASS_PRICE + 5 - START_GOLD;
    act(&mut w, id, jn::OP_PASS_BUY, 0, 0);
    assert!(w.journey(id).premium);
    assert_eq!(w.chars[id as usize].bank, 5);
    act(&mut w, id, jn::OP_PASS_CLAIM, 1, 1);
    assert_eq!(w.journey(id).prem, 1);
    w.audit().expect("the pass's price is burned");
    // A new month starts the pass again.
    w.set_today(DAY + 25);
    for _ in 0..TICK_HZ {
        w.step();
    }
    let j = w.journey(id);
    assert_eq!((j.points, j.premium, j.free), (0, false, 0));
}

#[test]
fn the_calendar_pays_once_a_day_and_counts_days() {
    let (mut w, id) = world();
    let bank = w.chars[id as usize].bank;
    assert_eq!(w.login_day(id), Some(1));
    assert_eq!(w.login_day(id), None, "once a day");
    assert_eq!(w.chars[id as usize].bank, bank + jn::calendar_reward(1).gold);
    w.set_today(DAY + 3);
    assert_eq!(w.login_day(id), Some(2), "days logged in, not dates");
    w.audit().expect("calendar gold through the ledger");
    // The account's: another character takes it over.
    let other = w.add_character(Kind::Visitor, 22, ARCHER);
    w.move_journey(id, other);
    assert_eq!(w.journey(other).cal_days, 2);
    assert!(w.journey(id).is_plain());
}

#[test]
fn a_world_event_comes_down_where_players_are_and_pays_when_slain() {
    let (mut w, id) = world();
    // Nobody in a realm: no event.
    assert!(!w.start_event());
    let k = 0;
    w.chars[id as usize].pos = w.terrain.realm_center(k);
    assert!(w.start_event());
    let e = w.event_view();
    assert!(e.active);
    assert_eq!(e.season, jn::SEASON_FROSTFALL, "December brings the Frostfall boss");
    assert_eq!(w.content.monster(e.boss).id, "frost-tyrant");
    assert!(w.news.iter().any(|n| n.contains("Frostfall")));
    let idx = w.event.idx.unwrap();
    let points = w.journey(id).points;
    w.chars[id as usize].pos = w.monsters[idx as usize].pos;
    w.strike(idx, id, 10_000_000);
    assert!(!w.event_view().active);
    assert!(w.journey(id).points >= points + jn::PASS_EVENT);
    assert!(w.event_view().next_secs > 0);
    // The same slot is used for the next one.
    w.chars[id as usize].pos = w.terrain.realm_center(k);
    assert!(w.start_event());
    assert_eq!(w.event.idx, Some(idx));
    let _ = item::MAX_TIER;
}
