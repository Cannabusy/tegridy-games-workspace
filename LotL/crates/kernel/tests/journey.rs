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
    let fell = w.monsters[idx as usize].pos;
    w.strike(idx, id, 10_000_000);
    assert!(!w.event_view().active);
    assert!(w.journey(id).points >= points + jn::PASS_EVENT);
    // Its own dungeon opens where it fell (Register 3 M5), and the news says so.
    let hall = w.content.dungeons.iter().position(|d| d.id == "rimefathers-hall").unwrap() as u8;
    assert!(w.portals.iter().any(|p| p.dungeon == hall && (p.pos.x - fell.x).abs() < 3 * ONE && (p.pos.y - fell.y).abs() < 3 * ONE), "Rimefather's Hall opens where Rimefather fell");
    assert!(w.news.iter().any(|n| n.contains("Rimefather's Hall")));
    assert!(w.event_view().next_secs > 0);
    // The same slot is used for the next one.
    w.chars[id as usize].pos = w.terrain.realm_center(k);
    assert!(w.start_event());
    assert_eq!(w.event.idx, Some(idx));
    let _ = item::MAX_TIER;
}

/// Each world event boss opens its own dungeon where it falls as the event, and nothing else
/// does: no key in the shop, no reward key, no mission (Austin 2026-12-14, Register 3 M5).
#[test]
fn every_event_boss_opens_its_own_dungeon() {
    let (mut w, id) = world();
    let content = w.content.clone();
    let events: Vec<u8> = (0..content.dungeons.len() as u8).filter(|&d| content.dungeon(d).event).collect();
    assert!(events.len() >= 8);
    for &d in &events {
        let def = content.dungeon(d);
        assert_eq!(def.dropped_by.len(), 1, "{}: one boss", def.name);
        assert!(!def.keyed() && !lw_kernel::town::shop_catalogue(&content.dungeons).contains(&(item::key(d) as u64)), "{}: no key is sold", def.name);
        assert!(events.iter().filter(|&&o| content.dungeon(o).dropped_by == def.dropped_by).count() == 1, "{}: its boss has one dungeon", def.name);
        w.chars[id as usize].pos = w.terrain.realm_center(0);
        assert!(w.start_event());
        let idx = w.event.idx.unwrap();
        w.monsters[idx as usize].kind = def.dropped_by[0];
        w.chars[id as usize].pos = w.monsters[idx as usize].pos;
        let before = w.portals.iter().filter(|p| p.dungeon == d).count();
        w.strike(idx, id, 2_000_000_000);
        assert_eq!(w.portals.iter().filter(|p| p.dungeon == d).count(), before + 1, "{} opens when its boss falls", def.name);
        w.event.next_at = 0;
    }
    // The same boss slain outside an event leaves no portal: only the event opens the way.
    let d = events[0];
    let kind = content.dungeon(d).dropped_by[0];
    let at = w.terrain.realm_center(0);
    let m = lw_kernel::world::Monster::new(lw_kernel::world::NONE, 255, kind, 6, at, &content);
    w.monsters.push(m);
    let idx = (w.monsters.len() - 1) as u32;
    w.monsters[idx as usize].hp = w.monsters[idx as usize].max_hp(&content);
    w.chars[id as usize].pos = at;
    let before = w.portals.iter().filter(|p| p.dungeon == d).count();
    w.strike(idx, id, 2_000_000_000);
    w.step();
    assert_eq!(w.portals.iter().filter(|p| p.dungeon == d).count(), before);
}

/// Austin 2026-12-18: rewards' items wait in the reward chest beside the bank chest in the
/// hideout; only gold goes straight to the bank. Items are made when taken out.
#[test]
fn reward_items_wait_in_the_hideout_chest() {
    let (mut w, id) = world();
    let i = id as usize;
    let (pack, vault, bank) = (w.chars[i].pack, w.vaults[i].clone(), w.chars[i].bank);
    let mut gold = 0;
    for d in 0..14u32 {
        w.set_today(DAY + d);
        let day = w.login_day(id).expect("a new day");
        gold += jn::calendar_reward(day).gold;
    }
    assert_eq!(w.chars[i].bank, bank + gold, "gold to the bank");
    assert_eq!((w.chars[i].pack, &w.vaults[i]), (pack, &vault), "nothing into the pack or bank");
    let chest = w.journey(id).chest;
    assert!(chest.iter().any(|s| s.count > 0 && item::item(s.item).and_then(|t| t.egg_rarity()).is_some()), "day 14's egg");
    assert!(chest.iter().any(|s| item::material_of(s.item) == Some(ESSENCE as u8) && s.count == 4), "days 3 and 10 stack");
    w.audit().expect("chest items are not made yet");
    w.pet_audit().expect("nor eggs");
    // Not from anywhere but the chest.
    act(&mut w, id, jn::OP_CHEST_TAKE, 255, 0);
    assert_eq!(w.journey(id).chest, chest);
    let hideout = w.terrain.pockets[w.terrain.hideout_slot()].entrance;
    w.chars[i].pos = hideout;
    act(&mut w, id, jn::OP_CHEST_TAKE, 255, 0);
    assert_eq!(w.journey(id).chest, chest, "the entrance is out of reach");
    w.chars[i].pos = jn::reward_chest(&w.terrain);
    // One slot.
    act(&mut w, id, jn::OP_CHEST_TAKE, 0, 0);
    let left = w.journey(id).chest.iter().filter(|s| s.count > 0).count();
    assert_eq!(left, chest.iter().filter(|s| s.count > 0).count() - 1);
    // A full pack keeps the rest in the chest.
    let saved = w.chars[i].pack;
    for g in w.chars[i].pack.iter_mut().filter(|g| **g == 0) {
        *g = item::weapon(KNIGHT, 1);
    }
    act(&mut w, id, jn::OP_CHEST_TAKE, 255, 0);
    assert_eq!(w.journey(id).chest.iter().filter(|s| s.count > 0).count(), left);
    assert_eq!(w.trade_refused[i].0, town::REFUSE_PACK_FULL, "told why");
    w.chars[i].pack = saved;
    act(&mut w, id, jn::OP_CHEST_TAKE, 255, 0);
    assert!(w.journey(id).chest.iter().all(|s| s.count == 0), "all taken");
    assert!(w.chars[i].pack.iter().any(|&g| item::item(g).and_then(|t| t.egg_rarity()).is_some()));
    assert!(w.chars[i].inv[ESSENCE] >= 4);
    w.audit().expect("materials made through the ledger");
    w.pet_audit().expect("the egg counted when taken");
    // A full chest refuses the item but still pays the gold.
    let mut j = w.journey(id);
    for (k, s) in j.chest.iter_mut().enumerate() {
        *s = jn::ChestSlot { item: item::weapon(PLAYABLE[k / 10], (k % 10) as u8), count: 1 };
    }
    j.cal_days = 16;
    w.restore_journey(id, j);
    let bank = w.chars[i].bank;
    w.set_today(DAY + 15);
    assert_eq!(w.login_day(id), Some(17), "a materials day");
    assert_eq!(w.chars[i].bank, bank + jn::calendar_reward(17).gold);
    assert_eq!(w.journey(id).chest, j.chest, "no room: the materials stay back");
    assert!(!jn::chest_room(&j.chest, &jn::calendar_reward(17)) && jn::chest_room(&j.chest, &jn::calendar_reward(16)));
    // A pass tier with an item is refused and stays unclaimed; the client greys its button.
    let mut j = w.journey(id);
    j.points = jn::PASS_STEP * 30;
    w.restore_journey(id, j);
    let tier = (1..=30u8).find(|&t| jn::pass_reward(t as usize, false).item != 0).unwrap();
    act(&mut w, id, jn::OP_PASS_CLAIM, tier, 0);
    assert_eq!(w.journey(id).free & (1 << (tier - 1)), 0);
    assert_eq!(w.trade_refused[i].0, town::REFUSE_CHEST_FULL);
}
