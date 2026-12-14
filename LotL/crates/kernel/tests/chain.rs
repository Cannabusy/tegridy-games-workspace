//! Chain attacks and beams (phase 2 shared primitives): a shot whose hit jumps on to other
//! enemies, and a shot that is a line instead of a bullet.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

#[test]
fn a_chaining_shot_jumps_to_fresh_enemies_and_weakens_each_time() {
    // Every player shot chains three times, four tiles, keeping half.
    let mut content = lw_kernel::content::Content::shipped();
    for s in content.shots.iter_mut() {
        s.chain = (3, 40, 50);
        // Past Defence, so the share each jump keeps shows in the numbers.
        s.armor_pierce = true;
        s.pierce = false;
    }
    content.link().unwrap();
    let content = Arc::new(content);
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::ARCHER);
    w.set_online(id, true);
    // A lone monster with open ground round it; four more are put in a row behind it, each
    // three tiles on, and the archer stands in front.
    let first = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let (west, east) = (V2::new(m.pos.x - tiles(5), m.pos.y), V2::new(m.pos.x + tiles(13), m.pos.y));
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(15) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(west, east, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster on open ground") as u32;
    let (at, kind, tier) = (w.monsters[first as usize].pos, w.monsters[first as usize].kind, w.monsters[first as usize].tier);
    let mut row = vec![first];
    for k in 1..5 {
        row.push(w.spawn_monster(kind, tier, V2::new(at.x + tiles(3 * k), at.y)));
    }
    for &m in &row {
        w.monsters[m as usize].stun_until = u32::MAX;
    }
    let full: Vec<i32> = row.iter().map(|&m| w.monsters[m as usize].hp).collect();
    // One arrow.
    let c = &mut w.chars[id as usize];
    c.pos = V2::new(at.x - tiles(4), at.y);
    c.input.aim = 0;
    c.input.fire = true;
    w.step();
    w.chars[id as usize].input.fire = false;
    for _ in 0..secs(3) {
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
    }
    let lost: Vec<i32> = row.iter().zip(&full).map(|(&m, &f)| f - w.monsters[m as usize].hp).collect();
    // The hit and three jumps: four monsters hurt, each once, each less than the one before;
    // the fifth is out of jumps.
    assert!(lost[0] > 0, "{lost:?}");
    assert!(lost[1] > 0 && lost[2] > 0 && lost[3] > 0, "three jumps: {lost:?}");
    assert_eq!(lost[4], 0, "no fourth jump: {lost:?}");
    assert!(lost[0] > lost[1] && lost[1] > lost[2] && lost[2] > lost[3], "each jump is weaker: {lost:?}");
    println!("chain: one arrow, three jumps keeping half: damage {lost:?}");
}

#[test]
fn a_beam_hurts_everything_in_its_line_on_every_beat() {
    // Every player shot is a beam: eight tiles long, one second, hurting five times a second.
    let mut content = lw_kernel::content::Content::shipped();
    for s in content.shots.iter_mut() {
        s.path = lw_kernel::shot::Path::Beam { length_x100: 800, every: 6 };
        s.life = 30;
        s.armor_pierce = true;
        s.pierce = false;
    }
    content.link().unwrap();
    let content = Arc::new(content);
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::ARCHER);
    w.set_online(id, true);
    let first = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let (west, east) = (V2::new(m.pos.x - tiles(5), m.pos.y), V2::new(m.pos.x + tiles(13), m.pos.y));
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(15) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(west, east, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster on open ground") as u32;
    let (at, kind, tier) = (w.monsters[first as usize].pos, w.monsters[first as usize].kind, w.monsters[first as usize].tier);
    // Two in the line (2 and 5 tiles from the archer), one beyond its end, one beside it.
    let row = [first, w.spawn_monster(kind, tier, V2::new(at.x + tiles(3), at.y)), w.spawn_monster(kind, tier, V2::new(at.x + tiles(9), at.y)), w.spawn_monster(kind, tier, V2::new(at.x + tiles(1), at.y + tiles(3)))];
    for &m in &row {
        w.monsters[m as usize].stun_until = u32::MAX;
    }
    let full: Vec<i32> = row.iter().map(|&m| w.monsters[m as usize].hp).collect();
    let c = &mut w.chars[id as usize];
    c.pos = V2::new(at.x - tiles(2), at.y);
    c.input.aim = 0;
    c.input.fire = true;
    w.step();
    w.chars[id as usize].input.fire = false;
    let mut beats = Vec::new();
    for _ in 0..secs(2) {
        let before = w.monsters[first as usize].hp;
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.step();
        if w.monsters[first as usize].hp < before {
            beats.push(before - w.monsters[first as usize].hp);
        }
    }
    let lost: Vec<i32> = row.iter().zip(&full).map(|(&m, &f)| f - w.monsters[m as usize].hp).collect();
    assert_eq!(beats.len(), 5, "five beats in one second: {beats:?}");
    assert!(lost[0] > 0 && lost[1] == lost[0], "both in the line take every beat, the bullet stopping at neither: {lost:?}");
    assert_eq!((lost[2], lost[3]), (0, 0), "nothing past its end or beside it: {lost:?}");
    println!("beam: 8 tiles, 1 s, 5 beats of {} on each of two enemies in line; none beyond or beside", beats[0]);
}
