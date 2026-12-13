//! Status effects on monsters that the unit tests in `shared/src/status.rs` cannot reach.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::status;
use lw_kernel::world::{Kind, World, STASIS_IMMUNE_SECS};

#[test]
fn stasis_holds_a_monster_unhurt_then_cannot_land_again_at_once() {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::MAGE);
    w.set_online(id, true);
    let idx = (0..w.monsters.len()).find(|&i| w.monsters[i].respawn_at == 0 && !content.monster(w.monsters[i].kind).boss).expect("a monster") as u32;
    let boss = (0..w.monsters.len()).find(|&i| content.monster(w.monsters[i].kind).boss).expect("a boss") as u32;
    let on = |w: &World, i: u32| status::has(status::mask(&w.monsters[i as usize].status), status::STASIS);
    w.afflict(idx, status::STASIS, 30);
    w.afflict(boss, status::STASIS, 30);
    assert!(on(&w, idx));
    assert!(!on(&w, boss), "bosses are immune");
    // Hurt it first so the hold shows: frozen at this health, though a player stands by it.
    w.monsters[idx as usize].hp -= 1;
    let (hp, pos) = (w.monsters[idx as usize].hp, w.monsters[idx as usize].pos);
    for _ in 0..secs(2) {
        w.chars[id as usize].pos = V2::new(pos.x + 2 * ONE, pos.y);
        w.chars[id as usize].hp = w.chars[id as usize].stats[0] as i32;
        w.strike(idx, id, 500);
        w.step();
    }
    assert_eq!((w.monsters[idx as usize].hp, w.monsters[idx as usize].pos), (hp, pos), "held and unhurt");
    for _ in 0..secs(1) + 2 {
        w.step();
    }
    assert!(!on(&w, idx));
    w.afflict(idx, status::STASIS, 30);
    assert!(!on(&w, idx), "immune for a while after");
    for _ in 0..secs(STASIS_IMMUNE_SECS) + 1 {
        w.step();
    }
    w.afflict(idx, status::STASIS, 30);
    assert!(on(&w, idx));
    // Invulnerable: it acts, but nothing hurts it.
    let other = (0..w.monsters.len()).find(|&i| i as u32 != idx && w.monsters[i].respawn_at == 0 && !content.monster(w.monsters[i].kind).boss).unwrap() as u32;
    w.afflict(other, status::INVULNERABLE, 50);
    let hp = w.monsters[other as usize].hp;
    w.strike(other, id, 500);
    assert_eq!(w.monsters[other as usize].hp, hp);
}

/// A weapon whose shot ignores Defence hurts an armoured monster more.
#[test]
fn armour_piercing_shots_ignore_defence() {
    let lost = |pierce: bool| {
        let mut content = lw_kernel::content::Content::shipped();
        for s in content.shots.iter_mut() {
            s.armor_pierce = pierce;
        }
        let content = std::sync::Arc::new(content);
        let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
        let id = w.add_character(Kind::Visitor, 22, lw_kernel::class::ARCHER);
        w.set_online(id, true);
        // The best-armoured ordinary monster, held still so every arrow lands.
        let idx = (0..w.monsters.len()).filter(|&i| w.monsters[i].respawn_at == 0 && !content.monster(w.monsters[i].kind).boss).max_by_key(|&i| monster_def(w.monsters[i].tier)).unwrap() as u32;
        assert!(monster_def(w.monsters[idx as usize].tier) > 0);
        let at = w.monsters[idx as usize].pos;
        let full = w.monsters[idx as usize].hp;
        w.monsters[idx as usize].stun_until = u32::MAX;
        for _ in 0..secs(2) {
            let c = &mut w.chars[id as usize];
            c.pos = V2::new(at.x - 2 * ONE, at.y);
            c.hp = c.stats[0] as i32;
            c.input.fire = true;
            c.input.aim = c.pos.angle_to(at);
            w.step();
        }
        full - w.monsters[idx as usize].hp
    };
    let (plain, pierce) = (lost(false), lost(true));
    println!("lost {plain} plain, {pierce} piercing");
    assert!(plain > 0 && pierce > plain);
}
