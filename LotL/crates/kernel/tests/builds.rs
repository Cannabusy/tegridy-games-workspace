//! Register item 10: three builds per class, written down and measured. For every playable
//! class: the tiered build (tier 10 of everything), its class set, and another weapon family
//! with a shared set and another ability style. Each on a held monster for ten seconds,
//! weapon and ability both, at level 20 with every elixir drunk.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

fn scene(class: u8, equip: [item::Gear; 4], back_x10: i32) -> (World, u32, u32) {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, class);
    w.set_online(id, true);
    let mon = (0..w.monsters.len())
        .find(|&i| {
            let m = &w.monsters[i];
            let (west, east) = (V2::new(m.pos.x - tiles(10), m.pos.y), V2::new(m.pos.x + tiles(8), m.pos.y));
            let alone = w.monsters.iter().filter(|o| o.respawn_at == 0 && o.pos.dist2(m.pos) < (tiles(14) as i64).pow(2)).count() == 1;
            m.respawn_at == 0 && !content.monster(m.kind).boss && alone && w.terrain.line_open(west, east, tenths(5), true) && !w.in_town(west)
        })
        .expect("a lone monster with open ground beside it") as u32;
    let at = w.monsters[mon as usize].pos;
    w.monsters[mon as usize].stun_until = u32::MAX;
    w.monsters[mon as usize].hp = 100_000_000;
    w.grant_maturity(id, 20, 10);
    let c = &mut w.chars[id as usize];
    c.equip = equip;
    c.elixirs = std::array::from_fn(|k| elixir_cap(class, k));
    c.recompute();
    c.hp = c.max_hp();
    c.pos = V2::new(at.x - tenths(back_x10), at.y);
    c.input.aim = 0;
    c.input.reach = (back_x10 * 4 / 10) as u8;
    (w, id, mon)
}

/// (health, Defence, weapon damage in ten seconds, weapon and ability together).
fn measure(class: u8, equip: [item::Gear; 4]) -> (i32, i32, i64, i64) {
    let run = |ability: bool| {
        let (mut w, id, mon) = scene(class, equip, 25);
        let hp0 = w.monsters[mon as usize].hp as i64;
        for t in 0..10 * TICK_HZ {
            let c = &mut w.chars[id as usize];
            c.input.fire = true;
            // Tapped, not held: a held key would charge or channel. A step would carry the
            // caster off the target and Stasis would shut the target away, so abilities that
            // do either are left out: for them the last two columns are the same.
            let a = c.ability();
            let apart = a.blink > 0 || a.on_hit.0 == lw_kernel::status::STASIS;
            c.input.ability = ability && !apart && t % 4 < 2;
            c.hp = c.max_hp();
            w.monsters[mon as usize].stun_until = u32::MAX;
            w.step();
        }
        let c = w.chars[id as usize];
        (c.max_hp(), c.stats[DEF] as i32, hp0 - w.monsters[mon as usize].hp as i64)
    };
    let (hp, def, weapon) = run(false);
    (hp, def, weapon, run(true).2)
}

#[test]
fn three_builds_per_class_measured() {
    let content = lw_kernel::content::Content::shipped();
    let shared: Vec<_> = content.sets.iter().filter(|s| s.pieces.len() == 4 && s.thresholds.last().is_some_and(|t| t.pieces == 2)).collect();
    assert_eq!(shared.len(), 12);
    println!("| Class | Build | Wears | Health | Defence | Weapon, 10 s | With ability | vs tiered |");
    println!("|---|---|---|---|---|---|---|---|");
    for (n, &c) in PLAYABLE.iter().enumerate() {
        let tiered = [item::weapon(c, 10), item::ability(c, 10), item::armor(c, 10), item::ring(0, 5)];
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
        let builds = [
            ("Tiered", format!("tier 10 {}, {}", item::WEAPON_KINDS[item::WEAPON_FAMILY[c as usize] as usize], class(c).ability.name), tiered),
            ("Class set", own.name.clone(), set),
            ("Other family", format!("tier 10 {}, {style}, {}", item::WEAPON_KINDS[family as usize], sh.name), other),
        ];
        let mut base = 0;
        for (k, (label, wears, equip)) in builds.iter().enumerate() {
            for (slot, &g) in equip.iter().enumerate() {
                let it = item::item(g).unwrap();
                assert!(it.fits(c, slot as u8) || (slot == 0 && item::wields(c, it.kind)), "{} cannot wear {}", class(c).name, it.name());
            }
            assert!(builds.iter().take(k).all(|b| b.2 != *equip), "{}: build {label} is its own", class(c).name);
            let (hp, def, weapon, both) = measure(c, *equip);
            assert!(weapon > 0 && both > 0, "{} {label} does nothing", class(c).name);
            if k == 0 {
                base = both;
            }
            // Sidegrades, not upgrades or traps: no build under two fifths of the tiered one
            // or over twice it.
            assert!(both * 100 >= base * 40 && both <= base * 2, "{} {label}: {both} against {base}", class(c).name);
            println!("| {} | {label} | {wears} | {hp} | {def} | {weapon} | {both} | {}% |", if k == 0 { class(c).name } else { "" }, both * 100 / base.max(1));
        }
    }
}
