//! Three builds per class, written down and measured on their whole power (integration
//! review 2): health, Defence, bullets stood, and damage to one target and to six. For every
//! playable class: the tiered build (tier 10 of everything, with a health ring and with an
//! attack ring), its class set, and another weapon family with a shared set and another
//! ability style. Level 20, every elixir drunk, weapon and ability both.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

/// Ten seconds on targets that cannot die, level 20, every elixir: one at 2.5 tiles, or a
/// block of six 2 to 3 tiles away. Returns (health, Defence, damage done).
fn fight(class: u8, equip: [item::Gear; 4], ability: bool, group: bool) -> (i32, i32, i64) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 22, class);
    w.set_online(id, true);
    w.grant_maturity(id, 20, 10);
    let me = w.terrain.realm();
    let c = &mut w.chars[id as usize];
    c.equip = equip;
    c.elixirs = std::array::from_fn(|k| elixir_cap(class, k));
    c.recompute();
    (c.pos, c.input.reach) = (me, 10);
    let plain = content.monsters.iter().position(|m| !m.boss).unwrap() as u16;
    let spots: &[(i32, i32)] = if group { &[(20, -10), (20, 0), (20, 10), (30, -10), (30, 0), (30, 10)] } else { &[(25, 0)] };
    let mons: Vec<usize> = spots.iter().map(|&(x, y)| w.spawn_monster(plain, 1, V2::new(me.x + tenths(x), me.y + tenths(y))) as usize).collect();
    for &m in &mons {
        w.monsters[m].hp_pct = 65_000;
        w.monsters[m].hp = w.monsters[m].max_hp(&content);
    }
    let mut done = 0i64;
    for t in 0..10 * TICK_HZ + 70 {
        for &m in &mons {
            w.monsters[m].stun_until = u32::MAX;
        }
        let c = &mut w.chars[id as usize];
        // Tapped, not held: a held key would charge or channel. A step would carry the
        // caster off the target and Stasis would shut the target away, so abilities that
        // do either are left out. The first 70 ticks are the untouchable ones after being placed.
        let a = c.ability();
        let apart = a.blink > 0 || a.on_hit.0 == lw_kernel::status::STASIS;
        (c.input.fire, c.input.aim) = (t >= 70, 0);
        c.input.ability = t >= 70 && ability && !apart && t % 4 < 2;
        (c.hp, c.pos) = (c.max_hp(), me);
        w.step();
        for &m in &mons {
            let max = w.monsters[m].max_hp(&content);
            done += (max - w.monsters[m].hp) as i64;
            (w.monsters[m].hp, w.monsters[m].respawn_at) = (max, 0);
        }
    }
    let c = w.chars[id as usize];
    (c.max_hp(), c.stats[DEF] as i32, done)
}

/// A build's whole measured power: health, Defence, how many 100-damage bullets it stands
/// (what Defence leaves of each, never under 15), and damage to one target and to six.
struct Power {
    hp: i32,
    def: i32,
    bullets: i64,
    one: i64,
    six: i64,
}

fn measure(class: u8, equip: [item::Gear; 4]) -> Power {
    let (hp, def, one) = fight(class, equip, true, false);
    let six = fight(class, equip, true, true).2;
    Power { hp, def, bullets: hp as i64 * 10 / (100 - def).max(15) as i64, one, six }
}

#[test]
fn three_builds_per_class_measured() {
    let content = lw_kernel::content::Content::shipped();
    let shared: Vec<_> = content.sets.iter().filter(|s| s.pieces.len() == 4 && s.thresholds.last().is_some_and(|t| t.pieces == 2)).collect();
    assert_eq!(shared.len(), 12);
    println!("| Class | Build | Wears | Health | Defence | Bullets stood | One target | Six targets | Whole power |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (n, &c) in PLAYABLE.iter().enumerate() {
        let tiered = [item::weapon(c, 10), item::ability(c, 10), item::armor(c, 10), item::ring(0, 5)];
        // The same with the ring a damage build would pick: the like-for-like yardstick for a set.
        let mut sharp = tiered;
        sharp[3] = item::ring(2, 5);
        // Its class set: the one all of whose pieces it can wear.
        let own = content.sets.iter().find(|s| s.pieces.len() == 4 && s.pieces.iter().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.untiered() && it.fits(c, it.slot)))).expect("a class set");
        let mut set = tiered;
        for &d in &own.pieces {
            let it = item::item(item::def_gear(d)).unwrap();
            set[it.slot as usize] = it.gear();
        }
        // Another family, another style, and a shared set's ring and armour.
        let family = item::WEAPON_ALSO[c as usize][0];
        let sh = shared[n % shared.len()];
        let mut other = [item::weapon_in(family, 10), tiered[1] | item::Mods { variant: 1, ..Default::default() }.pack(), tiered[2], tiered[3]];
        for &d in &sh.pieces {
            let it = item::item(item::def_gear(d)).unwrap();
            if it.fits(c, it.slot) {
                other[it.slot as usize] = it.gear();
            }
        }
        let style = ability_style(c, 1).name;
        let own_family = item::WEAPON_KINDS[item::WEAPON_FAMILY[c as usize] as usize];
        let builds = [
            ("Tiered, health ring", format!("tier 10 {own_family}, {}", class(c).ability.name), tiered),
            ("Tiered, attack ring", String::new(), sharp),
            ("Class set", own.name.clone(), set),
            ("Other family", format!("tier 10 {}, {style}, {}", item::WEAPON_KINDS[family as usize], sh.name), other),
        ];
        let mut base: Option<Power> = None;
        for (k, (label, wears, equip)) in builds.iter().enumerate() {
            for (slot, &g) in equip.iter().enumerate() {
                let it = item::item(g).unwrap();
                assert!(it.fits(c, slot as u8) || (slot == 0 && item::wields(c, it.kind)), "{} cannot wear {}", class(c).name, it.name());
            }
            assert!(builds.iter().take(k).all(|b| b.2 != *equip), "{}: build {label} is its own", class(c).name);
            let p = measure(c, *equip);
            assert!(p.one > 0 && p.six > 0, "{} {label} does nothing", class(c).name);
            let b = base.get_or_insert(Power { ..p });
            // Whole power: the mean of the two damage shares, times the share of bullets
            // stood, as a square root so that it reads like either of them.
            let dmg = (p.one * 100 / b.one.max(1) + p.six * 100 / b.six.max(1)) / 2;
            let whole = ((dmg * (p.bullets * 100 / b.bullets.max(1))) as f64).sqrt().round() as i64;
            println!("| {} | {label} | {wears} | {} | {} | {}.{} | {} | {} | {whole}% |", if k == 0 { class(c).name } else { "" }, p.hp, p.def, p.bullets / 10, p.bullets % 10, p.one, p.six);
            // No build is a trap. (A weapon that passes through a block of six can go far
            // over; that is the group column speaking, and is left to the reader.)
            assert!(whole >= 60, "{} {label}: whole power {whole}%", class(c).name);
        }
    }
}
