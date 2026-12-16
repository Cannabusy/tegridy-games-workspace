//! Correctness fixes from the combat investigation (docs/combat-investigation.md, bugs B1-B3)
//! and the Staff of the Shattered Veil's lone-target fix (register S37, 2026-12-15).

mod eq_common;
use eq_common::*;
use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

/// B1: a piercing bullet strikes each enemy under it once. N dummies stacked on one spot each
/// take exactly what one dummy alone takes (it was 7 times for three or more), for a
/// one-bullet cut (Ninja, Samurai) and a three-blade cleave (Death Knight).
#[test]
fn piercing_strikes_each_stacked_enemy_once() {
    let (content, dk) = bench_content();
    for cl in [NINJA, SAMURAI, DEATH_KNIGHT] {
        let one = dummy_dps(&content, dk, cl, kit(cl), &[(25, 0)], 6, false, 7).0;
        for n in [2usize, 3, 5] {
            let (total, per) = dummy_dps(&content, dk, cl, kit(cl), &vec![(25, 0); n], 6, false, 7);
            println!("{}: one {one:.0}, {n} stacked {total:.0} ({:.2} each of one)", class(cl).name, total / one / n as f64);
            for p in per {
                // Never more than one dummy alone takes; a little less where the stack is pushed
                // apart within the tick and an edge blade misses.
                assert!(p / one < 1.02 && p / one > 0.9, "{}: a stacked dummy took {:.2} of one alone", class(cl).name, p / one);
            }
        }
    }
}

/// B1: every bullet of a piercing volley pierces, not only the first three: five piercing
/// arrows through three stacked dummies strike each of them five times, as they strike one.
#[test]
fn every_bullet_of_a_piercing_volley_pierces() {
    let (content, dk) = bench_content();
    let class = ARCHER;
    let mut equip = kit(class);
    // Five arrows a volley, made piercing by the Piercing enchantment.
    let bow = gear(&content, "bow-shattered-sky");
    let mut m = item::Mods::unpack(bow);
    m.ench[0] = item::Ench { kind: item::ENCHANTS.iter().position(|e| e.name == "Piercing").unwrap() as u8, grade: 1 };
    equip[0] = item::plain_gear(bow) | m.pack();
    assert_eq!(item::fire_spec(class, equip[0]).shots, 5);
    assert!(item::fire_spec(class, equip[0]).pierce);
    let one = dummy_dps(&content, dk, class, equip, &[(15, 0)], 6, false, 7).0;
    let (total, per) = dummy_dps(&content, dk, class, equip, &[(15, 0); 3], 6, false, 7);
    println!("five piercing arrows: one {one:.0}, three stacked {total:.0}");
    for p in per {
        assert!((p / one - 1.0).abs() < 0.03, "a stacked dummy took {:.2} of one alone", p / one);
    }
}

/// B1, the party case (DR-12, 2026-12-16): a piercing bullet strikes a big enemy once however
/// many other piercing bullets are inside it at the same time. Eight Archers with five-arrow
/// piercing bows, all Berserk, standing on one spot against the pack's largest enemy body: the
/// eight together deal eight times what one deals alone. With a memory of eight bullets this
/// was about 2.5 times too much for two bows on a boss-sized body.
#[test]
fn a_party_of_piercing_bows_strikes_a_big_enemy_once_a_bullet() {
    let (content, dk) = bench_content();
    let mut c = (*content).clone();
    let big = c.monsters.iter().map(|m| m.radius_x10).max().unwrap();
    c.monsters[dk as usize].radius_x10 = big;
    let content = Arc::new(c);
    let bow = gear(&content, "bow-shattered-sky");
    let mut m = item::Mods::unpack(bow);
    m.ench[0] = item::Ench { kind: item::ENCHANTS.iter().position(|e| e.name == "Piercing").unwrap() as u8, grade: 1 };
    let mut equip = kit(ARCHER);
    equip[0] = item::plain_gear(bow) | m.pack();
    let run = |n: usize| -> i64 {
        let mut w = arena(&content, 7);
        let me = w.terrain.realm();
        let ids: Vec<u32> = (0..n).map(|k| hero(&mut w, ARCHER, equip, 7 + k as u64, me)).collect();
        let at = [V2::new(me.x + tiles(3), me.y)];
        let ms = [dummy(&mut w, dk, 13, at[0])];
        for _ in 0..70 {
            w.step();
            refill(&mut w, &ms, &at);
        }
        let mut done = 0;
        for _ in 0..5 * TICK_HZ {
            for &id in &ids {
                let c = &mut w.chars[id as usize];
                (c.input.aim, c.input.reach, c.input.fire, c.input.ability) = (me.angle_to(at[0]), 12, true, false);
                lw_kernel::status::give(&mut c.status, lw_kernel::status::BERSERK, 30);
            }
            w.step();
            done += refill(&mut w, &ms, &at);
            for &id in &ids {
                let c = &mut w.chars[id as usize];
                (c.pos, c.last_pos) = (me, me);
            }
        }
        done
    };
    let one = run(1);
    let eight = run(8);
    println!("one piercing bow {one}, eight {eight} ({:.2} each of one)", eight as f64 / one as f64 / 8.0);
    assert!(one > 0);
    let r = eight as f64 / one as f64 / 8.0;
    assert!(r < 1.05 && r > 0.85, "eight bows did {r:.2} of eight times one");
}

/// B2: a weapon pattern with fewer shots than the wielder's own keeps the wielder's volley:
/// Riftreaver's one cleave is three blades' worth for the Death Knight, Warrior and Samurai,
/// and unchanged for the Paladin (whose one slash it was measured against). Patterns that do
/// not lower the count, and Paradox (the Sheriff is the Pistol's only wielder), are unchanged.
#[test]
fn riftreaver_keeps_the_wielders_volley() {
    let content = lw_kernel::content::Content::shipped();
    let rift = gear(&content, "greatsword-riftreaver");
    let spec = |c: u8, g| item::fire_spec(c, g);
    assert_eq!((spec(PALADIN, rift).shots, spec(PALADIN, rift).dmg_pct), (1, 110));
    for c in [DEATH_KNIGHT, WARRIOR, SAMURAI] {
        assert_eq!((spec(c, rift).shots, spec(c, rift).dmg_pct), (1, 330), "{}", class(c).name);
    }
    assert_eq!(spec(GUNSLINGER, gear(&content, "pistol-paradox")).dmg_pct, 170);
    assert_eq!(spec(ROGUE, gear(&content, "dagger-riftfang")).dmg_pct, 50);
    assert_eq!(spec(ARCHER, gear(&content, "bow-shattered-sky")).dmg_pct, 80);
    assert_eq!(spec(WIZARD, gear(&content, "staff-staff-of-the-shattered-veil")).dmg_pct, 75);
}

/// B2, measured: the Death Knight's Riftreaver deals about what its own tiered greatsword
/// does to one target (it was 34%), and the Paladin's is what it was.
#[test]
fn riftreaver_damage_in_each_hand() {
    let (content, dk) = bench_content();
    let rift = gear(&content, "greatsword-riftreaver");
    let row = |c: u8| {
        let own = dummy_dps(&content, dk, c, kit(c), &[(20, 0)], 8, false, 9).0;
        let mut e = kit(c);
        e[0] = rift;
        let r = dummy_dps(&content, dk, c, e, &[(20, 0)], 8, false, 9).0;
        println!("{}: T10 greatsword {own:.0}, Riftreaver {r:.0} ({:.0}%)", class(c).name, r * 100.0 / own);
        r / own
    };
    let dk_ratio = row(DEATH_KNIGHT);
    assert!((0.75..1.4).contains(&dk_ratio), "Death Knight Riftreaver {dk_ratio:.2} of its own weapon");
    let pal = row(PALADIN);
    assert!((0.75..1.4).contains(&pal), "Paladin Riftreaver {pal:.2} of its own weapon");
}

/// B3, checked and refuted: the Architect's four Dimensional Anchors are placed by stepping
/// out from the boss over open ground, so each stands in the hall (one of the four usually
/// against its wall, 4.5 tiles out). On twelve seeds a Wizard put on the nearest walkable tile
/// with a clear shot past the boss's body (found by a walk from the party's start) damages
/// every one, and every anchor can be shot at from 30 or more walkable tiles within 6 tiles.
/// The investigation's "no spot" came from asking for a 0.4-tile walking corridor all the way
/// to an anchor's centre, which an anchor against a wall never has; its stalls are its
/// controller holding 7 tiles off the boss (docs/combat-investigation.md, A4). Not changed.
#[test]
fn architect_anchors_can_be_reached_and_hit() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let kind = content.dungeons.iter().position(|d| d.id == "convergence").unwrap() as u8;
    let mut checked = 0;
    let mut spots = Vec::new();
    for seed in 2000..2012u64 {
        let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
        w.sites.clear();
        let at = w.terrain.realm();
        assert!(w.open_instance(kind, at, 3600, 0));
        let slot = w.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
        w.instances[slot].close_at = u32::MAX;
        let inst = w.instances[slot];
        let boss = (inst.first + inst.count - 1) as usize;
        for i in inst.first as usize..boss {
            (w.monsters[i].hp, w.monsters[i].respawn_at) = (0, u32::MAX);
        }
        let bp = w.monsters[boss].pos;
        let start = (0..16u32).map(|k| bp.step((k * 4096) as Angle, tiles(7) as i64)).find(|&p| !lw_kernel::terrain::blocked(w.terrain.at(p)) && w.terrain.line_open(p, bp, tenths(4), true)).unwrap();
        let id = w.add_character(Kind::Visitor, seed, WIZARD);
        w.set_online(id, true);
        w.grant_maturity(id, MAX_LEVEL, MAX_WEAPON);
        w.chars[id as usize].equip = kit(WIZARD);
        w.chars[id as usize].recompute();
        // Below 80%: the anchors are called.
        let mx = w.monsters[boss].max_hp(&content);
        w.monsters[boss].hp = mx * 79 / 100;
        for _ in 0..60 {
            let c = &mut w.chars[id as usize];
            (c.hp, c.pos, c.last_pos) = (c.max_hp(), start, start);
            w.step();
        }
        let anchors: Vec<usize> = (0..w.monsters.len()).filter(|&i| w.monsters[i].master == boss as u32 && w.monsters[i].respawn_at == 0).collect();
        assert_eq!(anchors.len(), 4, "seed {seed}: four anchors");
        // Every tile a character can walk to from the start (no diagonal corner cutting).
        let centre = |x: i32, y: i32| V2::new(((x as i64) << FX_SHIFT) as Fx + ONE / 2, ((y as i64) << FX_SHIFT) as Fx + ONE / 2);
        let s = (start.x >> FX_SHIFT, start.y >> FX_SHIFT);
        let mut seen = std::collections::BTreeSet::from([s]);
        let mut q = std::collections::VecDeque::from([s]);
        while let Some((x, y)) = q.pop_front() {
            for n in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                if (n.0 - s.0).abs() < 40 && (n.1 - s.1).abs() < 40 && !lw_kernel::terrain::blocked(w.terrain.at(centre(n.0, n.1))) && seen.insert(n) {
                    q.push_back(n);
                }
            }
        }
        for &a in &anchors {
            let ap = w.monsters[a].pos;
            assert!(!lw_kernel::terrain::blocked(w.terrain.at(ap)), "seed {seed}: anchor in a wall");
            // A spot whose line to the anchor clears the boss's and the other anchors' bodies.
            let clear = |p: V2| {
                (0..w.monsters.len()).filter(|&i| i != a && w.monsters[i].respawn_at == 0 && (i == boss || anchors.contains(&i))).all(|i| {
                    let m = &w.monsters[i];
                    let r = content.monster(m.kind).radius() + tenths(5);
                    // Closest point of the segment p-ap to the monster, sampled every quarter tile.
                    let n = ((p.dist2(ap) as u64).isqrt() as i64 * 4 / ONE as i64).max(1);
                    (0..=n).all(|k| V2::new((p.x as i64 + (ap.x - p.x) as i64 * k / n) as Fx, (p.y as i64 + (ap.y - p.y) as i64 * k / n) as Fx).dist2(m.pos) > sq(r))
                })
            };
            let spot = seen.iter().map(|&(x, y)| centre(x, y)).filter(|&p| p.dist2(ap) <= sq(tiles(5)) && p.dist2(ap) >= sq(tiles(2)) && w.terrain.line_open(p, ap, 0, false) && clear(p)).min_by_key(|p| p.dist2(ap));
            let spot = spot.unwrap_or_else(|| panic!("seed {seed}: no walkable tile with a clear shot within 5 tiles of an anchor"));
            spots.push(seen.iter().map(|&(x, y)| centre(x, y)).filter(|&p| p.dist2(ap) <= sq(tiles(6)) && w.terrain.line_open(p, ap, 0, false) && clear(p)).count());
            let hp0 = w.monsters[a].hp;
            for _ in 0..TICK_HZ * 3 {
                let c = &mut w.chars[id as usize];
                (c.hp, c.pos, c.last_pos) = (c.max_hp(), spot, spot);
                c.input.aim = spot.angle_to(w.monsters[a].pos);
                c.input.fire = true;
                w.step();
            }
            w.chars[id as usize].input.fire = false;
            assert!(w.monsters[a].hp < hp0 || w.monsters[a].respawn_at != 0, "seed {seed}: an anchor took no damage from a clear shot");
            checked += 1;
        }
    }
    assert_eq!(checked, 48);
    spots.sort_unstable();
    println!("walkable tiles within 6 tiles with a clear shot past the boss, per anchor: fewest {}, median {}", spots[0], spots[spots.len() / 2]);
    assert!(spots[0] >= 10, "every anchor can be shot at from ten tiles or more");
}

/// The Staff of the Shattered Veil (register S37): its three weaving bolts passed either
/// side of a lone target at 1.5-2.5 and 6 tiles and hit nothing there. They now braid, each a
/// third of a weave behind the last (`"stagger_deg": 120`), so at every distance one is within
/// half the weave's width of the aim line, and each bolt is half a tile wide (was 0.22). The
/// weave is as wide as before, and a lone target takes at least two bolts' worth at every
/// distance from 1.5 to 8 tiles (it was none at 2.5).
#[test]
fn shattered_veil_hits_a_lone_target_and_still_weaves() {
    let (content, dk) = bench_content();
    let veil = gear(&content, "staff-staff-of-the-shattered-veil");
    let sd = content.shot(item::fire_spec(MAGE, veil).shot.unwrap());
    let o = V2::new(tiles(50), tiles(50));
    let mut widest = 0;
    for age in 1..sd.life as u32 {
        let off: Vec<i64> = (0..3u8).map(|b| (lw_kernel::shot::shot_pos(sd, o, 0, b, age).y - o.y).abs() as i64).collect();
        widest = widest.max(*off.iter().max().unwrap());
        assert!(*off.iter().min().unwrap() <= (ONE as i64) * 61 / 100, "age {age}: every bolt off the aim line");
    }
    assert!(widest >= ONE as i64, "the bolts still weave a tile or more to each side");
    let mut sum = 0.0;
    let dists = [15, 20, 25, 30, 40, 50, 60, 70, 80];
    for dist in dists {
        let mut e = kit(MAGE);
        e[0] = veil;
        let staff = dummy_dps(&content, dk, MAGE, e, &[(dist, 0)], 4, false, 3).0;
        let tiered = dummy_dps(&content, dk, MAGE, kit(MAGE), &[(dist, 0)], 4, false, 3).0;
        println!("Mage at {:.1} tiles: Veil {staff:.0}, T10 staff {tiered:.0}", dist as f64 / 10.0);
        assert!(staff > tiered * 0.55, "at {:.1} tiles the Veil does {staff:.0} against {tiered:.0}", dist as f64 / 10.0);
        sum += staff / tiered;
    }
    assert!(sum / dists.len() as f64 > 0.8, "on average {:.2} of the tiered staff", sum / dists.len() as f64);
}
