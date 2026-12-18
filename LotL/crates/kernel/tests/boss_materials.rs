//! Boss materials (2026-12-13): bosses leave more herbs, ore and essence the further out they
//! live, and now and then one big stack, until ore veins and pickaxes exist.

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::world::{Kind, Volley, World, NONE};

#[test]
fn boss_materials_grow_with_tier_and_sometimes_hit_a_big_stack() {
    // Since GATH-010 (2026-12-18) no ring drops ore, so bosses leave none, and the big stack is
    // herbs or essence (essence in half stacks).
    let n = 20_000u64;
    let total = |tier: u8, event: u8, fin: bool| -> ([u64; 3], u64, u32) {
        let mut sum = [0u64; 3];
        let (mut jackpots, mut biggest) = (0u64, 0u32);
        let (h, o, e) = DROPS[tier as usize - 1];
        // The most the ordinary share can be: base x 1.5.
        let cap = [h, o, e].map(|p| (p * (tier as u32 + 2) + 7) / 15 * 150 / 100);
        for r in 0..n {
            let m = boss_materials(tier, event, fin, lw_kernel::rng::mix(r * 7919 + 1));
            for k in 0..3 {
                sum[k] += m[k] as u64;
            }
            biggest = biggest.max(m[2]);
            if (0..3).any(|k| m[k] > cap[k]) {
                jackpots += 1;
            }
        }
        (sum, jackpots, biggest)
    };
    let (low, low_jack, _) = total(1, 0, false);
    let (high, high_jack, high_big) = total(10, 0, false);
    assert_eq!((low[1], high[1]), (0, 0), "no ore from bosses (GATH-010)");
    assert!(high[2] > low[2] * 4 && high[2] > 0, "ring 10 bosses leave far more essence: {} vs {}", high[2], low[2]);
    assert!(low[0] > 0, "even ring 1 bosses leave a little");
    assert_eq!(low_jack, 0, "no big stacks below ring {JACKPOT_TIER}");
    // About one in twenty, less the jackpots too small to tell from an ordinary roll.
    assert!(high_jack * 1000 / n > 25 && high_jack * 1000 / n < 70, "ring 10 jackpots {high_jack} in {n}");
    assert!(high_big >= 25, "a ring 10 jackpot of essence is a half stack of 25 or more: {high_big}");
    let (_, event_jack, _) = total(10, 1, false);
    assert!(event_jack > high_jack * 3 / 2, "event bosses hit it about twice as often");
    let (_, _, fin_big) = total(10, 0, true);
    assert!(fin_big >= 50, "the Abyss's last boss doubles it: {fin_big}");
    for t in 1..=MAX_TIER {
        let m = boss_materials(t, 2, true, 12345);
        assert!(m.iter().all(|&x| x < item::STACK_MAX), "never more than a stack at once");
    }
}

/// A player's boss kill puts its materials in their loot bag as stacks.
#[test]
fn a_boss_kill_fills_the_bag_with_materials() {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let boss = content.monsters.iter().position(|m| m.boss).expect("a boss kind") as u16;
    let mut w = World::new(WorldConfig { seed: 11, seats: 0, side_tiles: 160, camps: 0 }, content);
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 1, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = w.terrain.realm();
    let sword = w.content.player_shots[1];
    let mut got = 0u32;
    for _ in 0..6 {
        w.bags.clear();
        let at = V2::new(w.terrain.realm().x + tiles(1), w.terrain.realm().y);
        let m = w.spawn_monster(boss, 10, at);
        w.monsters[m as usize].hp = 1;
        w.volleys.push(Volley { origin: at, start: w.tick, base: 0, spread: 0, count: 1, shot: sword, dmg: 500, owner: id, hostile: false, live: 1, flags: 0, stun: 0, life: 30, far: 0, pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0) });
        for _ in 0..secs(1) {
            w.step();
            let max = w.chars[id as usize].max_hp();
            w.chars[id as usize].hp = max;
        }
        got += w.bags.iter().filter(|b| b.owner == id).flat_map(|b| b.items).filter(|&g| item::material_of(g).is_some()).map(item::stack_count).sum::<u32>();
    }
    assert!(got >= 6 * 8, "six ring 10 boss kills leave a good pile of materials: {got}");
    w.audit().expect("bag materials are not yet anyone's");
}
