//! The five item corrections (S36, 2026-12-15): Nullguard's 2-piece bonus, Ring of the Hunt,
//! Riftwalker, Black Sun and the Ring of Equilibrium do what their corrected rows say. Each
//! test compares the same character with and without the effect, so nothing else moves.
//! Numbers are provisional (Austin benchmarks them); `equipment_measure.rs` measures them in
//! longer runs.

mod eq_common;

use eq_common::*;
use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::set::{self, FX_CURSED, FX_ELITE};
use lw_kernel::status;
use lw_kernel::content::Content;
use lw_kernel::world::World;
use std::sync::Arc;

/// Weapon damage a Warrior wearing `ring` does in 6 s to one held monster of `kind` (Cursed
/// all the while with `cursed`), and the same with the ring's set effect `fx` zeroed:
/// (with, without).
fn with_and_without(content: &Arc<Content>, kind: u16, ring: &str, cursed: bool, fx: usize) -> (i64, i64) {
    let run = |zero: bool| {
        let mut w = arena(content, 41);
        let me = w.terrain.realm();
        let mut equip = kit(WARRIOR);
        equip[3] = gear(content, ring);
        let id = hero(&mut w, WARRIOR, equip, 41, me);
        let at = V2::new(me.x + tiles(2), me.y);
        let m = dummy(&mut w, kind, 1, at);
        w.monsters[m].stun_until = u32::MAX;
        let mut dealt = 0;
        for _ in 0..TICK_HZ * 6 {
            let c = &mut w.chars[id as usize];
            if zero {
                c.set_fx[fx] = 0;
            }
            (c.input.aim, c.input.fire, c.hp) = (me.angle_to(at), true, c.max_hp());
            if cursed {
                status::give(&mut w.monsters[m].status, status::CURSED, 60);
            }
            w.step();
            dealt += refill(&mut w, &[m], &[at]);
        }
        dealt
    };
    (run(false), run(true))
}

/// Elites are the kinds a dungeon lists as its elites (the Abyss's guards, the minibosses)
/// and every boss (lair bosses are the realm's elites). In the shipped pack every listed elite
/// is a boss too; the effect still reads the lists, so an elite that is not a boss counts.
#[test]
fn ring_of_the_hunt_strikes_elites_and_bosses_harder() {
    let (content, dk) = bench_content();
    let elites: Vec<u16> = content.dungeons.iter().flat_map(|d| d.elites.iter()).copied().collect();
    assert!(!elites.is_empty() && elites.iter().all(|&k| set::is_elite(&content, k)));
    let boss = (0..content.monsters.len() as u16).find(|&k| content.monster(k).boss && !elites.contains(&k)).unwrap();
    assert!(set::is_elite(&content, boss), "bosses count as elites");
    assert!(!set::is_elite(&content, dk));
    for (who, kind) in [("elite", elites[0]), ("boss", boss)] {
        let (with, without) = with_and_without(&content, kind, "ring-ring-of-the-hunt", false, FX_ELITE);
        let r = with as f64 / without as f64;
        println!("Ring of the Hunt on a {who} ({}): {with} vs {without} without its effect, {r:.3}", content.monster(kind).id);
        assert!((1.05..=1.09).contains(&r), "{who}: +8% before Defence, {r:.3}");
    }
    let (with, without) = with_and_without(&content, dk, "ring-ring-of-the-hunt", false, FX_ELITE);
    assert_eq!(with, without, "nothing on an ordinary enemy");
    // A pack whose dungeon lists an ordinary enemy as an elite: it counts.
    let mut listed = (*content).clone();
    listed.dungeons[0].elites.push(dk);
    let listed = Arc::new(listed);
    assert!(set::is_elite(&listed, dk));
    let (with, without) = with_and_without(&listed, dk, "ring-ring-of-the-hunt", false, FX_ELITE);
    println!("Ring of the Hunt on a listed elite that is no boss: {with} vs {without}");
    assert!((1.05..=1.09).contains(&(with as f64 / without as f64)));
}

#[test]
fn black_sun_strikes_cursed_enemies_harder_and_leaves_no_device() {
    let (content, dk) = bench_content();
    let (with, without) = with_and_without(&content, dk, "ring-black-sun", true, FX_CURSED);
    let r = with as f64 / without as f64;
    println!("Black Sun on a Cursed dummy: {with} vs {without}, {r:.3}");
    assert!((1.07..=1.11).contains(&r), "+10% before Defence, {r:.3}");
    let (with, without) = with_and_without(&content, dk, "ring-black-sun", false, FX_CURSED);
    assert_eq!(with, without, "nothing on an enemy that is not Cursed");
    let row = content.sets.iter().find(|s| s.id == "effect-black-sun").unwrap();
    assert!(row.thresholds.iter().all(|t| t.proc.is_none()), "the kill proc is gone");
}

#[test]
fn equilibrium_moves_points_from_the_highest_stat_to_the_lowest() {
    let content = lw_kernel::content::Content::shipped();
    let eq = gear(&content, "ring-ring-of-equilibrium");
    for &class in PLAYABLE.iter() {
        let mut w = World::new(WorldConfig::for_seats(3, 4), std::sync::Arc::new(content.clone()));
        let id = w.add_character(lw_kernel::world::Kind::Visitor, 7, class);
        let c = &mut w.chars[id as usize];
        c.equip = kit(class);
        c.equip[3] = eq;
        c.recompute();
        let with = c.stats;
        c.recompute();
        assert_eq!(c.stats, with, "recompute is stable");
        // The same character with a plain ring, plus the Equilibrium ring's own stats: what
        // it would have without the conversion.
        let mut without = with;
        let plain = {
            let mut ch = *c;
            ch.equip[3] = item::ring(0, 0);
            ch.recompute();
            ch.stats
        };
        let own = item::item(eq).unwrap().bonus();
        let mut up = 0;
        for k in ATT..STAT_COUNT {
            without[k] = (plain[k] as i32 + own[k] as i32) as u16;
            up += (with[k] as i32 - without[k] as i32).max(0);
        }
        let total = |s: &[u16; STAT_COUNT]| (ATT..STAT_COUNT).map(|k| s[k] as i32).sum::<i32>();
        assert_eq!(total(&with), total(&without), "{}: a conversion adds nothing", class_name(class));
        assert!(up <= set::EQUALIZE_MAX, "{}: {up} moved, {} at most", class_name(class), set::EQUALIZE_MAX);
        let lo = (ATT..STAT_COUNT).min_by_key(|&k| (without[k], k)).unwrap();
        let hi = (ATT..STAT_COUNT).min_by_key(|&k| (std::cmp::Reverse(without[k]), k)).unwrap();
        let moved = ((without[hi] - without[lo]) as i32 * 25 / 100).min(set::EQUALIZE_MAX);
        assert_eq!(with[lo] as i32, without[lo] as i32 + moved);
        assert_eq!(with[hi] as i32, without[hi] as i32 - moved);
    }
}

fn class_name(c: u8) -> &'static str {
    class(c).name
}

/// Slipstreams a character leaves in `secs` of casting whenever ready.
fn slipstreams(class: u8, ring: &str) -> (u32, u32) {
    let (content, _) = bench_content();
    let mut w = arena(&content, 9);
    let me = w.terrain.realm();
    let mut equip = kit(class);
    equip[3] = gear(&content, ring);
    let id = hero(&mut w, class, equip, 9, me);
    let kind = content.device_id("ring-slipstream").unwrap();
    let (mut casts, mut made) = (0, 0);
    for t in 0..TICK_HZ * 20 {
        let c = &mut w.chars[id as usize];
        (c.mp, c.input.ability, c.input.reach) = (c.max_mp(), t % 10 < 6, 12);
        // Walk back home so a step never runs out of room.
        (c.pos, c.last_pos) = (me, me);
        c.input.aim = (t as u16).wrapping_mul(9000);
        let cd = c.ability_cd;
        w.step();
        if w.chars[id as usize].ability_cd > cd {
            casts += 1;
        }
        made += w.devices.iter().filter(|d| d.live && d.kind == kind && d.born == w.tick).count() as u32;
    }
    (casts, made)
}

#[test]
fn riftwalker_answers_movement_abilities_only() {
    let movers: Vec<u8> = PLAYABLE.iter().copied().filter(|&c| ability_style(c, 0).blink > 0).collect();
    assert!(!movers.is_empty());
    for &c in &movers {
        let (casts, made) = slipstreams(c, "ring-riftwalker");
        println!("{} ({}): {casts} casts, {made} slipstreams", class_name(c), ability_style(c, 0).name);
        assert!(casts >= 3 && made == casts, "every step, dash or blink leaves one");
    }
    let still = PLAYABLE.iter().copied().find(|&c| ability_style(c, 0).blink == 0 && ability_style(c, 0).device != "ring-slipstream").unwrap();
    let (casts, made) = slipstreams(still, "ring-riftwalker");
    println!("{} ({}): {casts} casts, {made} slipstreams", class_name(still), ability_style(still, 0).name);
    assert!(casts >= 3 && made == 0, "an ability that does not move leaves none");
    // The tooltip says so.
    let content = lw_kernel::content::Content::shipped();
    let row = content.sets.iter().find(|s| s.id == "effect-riftwalker").unwrap();
    let line = row.thresholds[0].lines(&|_| "Slipstream".into()).join(" ");
    assert_eq!(line, "Every movement ability: Slipstream");
}

#[test]
fn nullguard_two_pieces_shorten_debuffs() {
    let content = lw_kernel::content::Content::shipped();
    let mut w = World::new(WorldConfig::for_seats(3, 4), std::sync::Arc::new(content.clone()));
    let id = w.add_character(lw_kernel::world::Kind::Visitor, 7, WIZARD);
    let (robe, ring) = (gear(&content, "robe-nullguard-vestment"), gear(&content, "ring-nullstone"));
    let c = &mut w.chars[id as usize];
    let base = kit(WIZARD);
    let mut at = |armor: item::Gear, r: item::Gear| {
        c.equip = [base[0], base[1], armor, r];
        c.recompute();
        (c.resisted(100), c.stats)
    };
    let (none, _) = at(base[2], base[3]);
    let (robe_only, robe_stats) = at(robe, base[3]);
    let (ring_only, _) = at(base[2], ring);
    let (both, both_stats) = at(robe, ring);
    println!("Debuff of 10 s: {none} plain, {robe_only} robe, {ring_only} Nullstone, {both} both (tenths)");
    assert_eq!((none, robe_only, ring_only, both), (100, 100, 60, 45), "Nullstone 40% and the set's 15% more");
    // The 2-piece bonus no longer gives Defence or health; the pieces keep their own stats.
    let robe_own = item::item(robe).unwrap().bonus();
    let ring_own = item::item(ring).unwrap().bonus();
    for k in 0..STAT_COUNT {
        assert_eq!(both_stats[k] as i32 - robe_stats[k] as i32, ring_own[k] as i32 - item::item(base[3]).unwrap().bonus()[k] as i32, "{}", STAT_NAMES[k]);
    }
    let _ = robe_own;
}
