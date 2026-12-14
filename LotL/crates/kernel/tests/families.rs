//! Integration review 2, item 2: every weapon family measured where families differ, not on
//! one held target alone. Level 20, tier 10 weapon, every elixir, ten seconds of held fire:
//! one target near and far, a group, an armoured target, a moving target and a boss-sized one.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq)]
enum Case {
    Near,
    Far,
    Group,
    Armoured,
    Moving,
    Boss,
}

/// Damage done in ten seconds, and how many volleys were fired.
fn run(class: u8, family: u8, form: Option<&str>, case: Case) -> (i64, u32) {
    let content = Arc::new(Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, 22, class);
    w.set_online(id, true);
    w.grant_maturity(id, 20, 10);
    let me = w.terrain.realm();
    let c = &mut w.chars[id as usize];
    c.equip[0] = item::weapon_in(family, 10);
    c.elixirs = std::array::from_fn(|k| elixir_cap(class, k));
    c.recompute();
    c.pos = me;
    let plain = content.monsters.iter().position(|m| !m.boss).unwrap() as u16;
    let boss = content.monsters.iter().position(|m| m.id == "the-bruiser").unwrap() as u16;
    let at = |x10: i32, y10: i32| V2::new(me.x + tenths(x10), me.y + tenths(y10));
    let spots: Vec<(u16, V2)> = match case {
        Case::Near | Case::Armoured => vec![(plain, at(15, 0))],
        Case::Far => vec![(plain, at(55, 0))],
        Case::Group => [(20, -10), (20, 0), (20, 10), (30, -10), (30, 0), (30, 10)].iter().map(|&(x, y)| (plain, at(x, y))).collect(),
        Case::Moving => vec![(plain, at(30, 0))],
        Case::Boss => vec![(boss, at(30, 0))],
    };
    let mons: Vec<usize> = spots.iter().map(|&(k, p)| w.spawn_monster(k, 1, p) as usize).collect();
    for &m in &mons {
        if case == Case::Armoured {
            w.monsters[m].danger = 20;
        }
        // As much health as a monster can have, so nothing dies or is topped up mid-run.
        w.monsters[m].hp_pct = 65_000;
        w.monsters[m].hp = w.monsters[m].max_hp(&content);
    }
    let mut done = 0i64;
    if let Some(f) = form {
        w.transform(id, content.form_id(f), 30 * 20);
    }
    let mut volleys = 0;
    for t in 0..10 * TICK_HZ as i32 + 70 {
        for &m in &mons {
            w.monsters[m].stun_until = u32::MAX;
            if case == Case::Armoured {
                w.monsters[m].status[status::ARMORED as usize] = 30;
            }
        }
        if case == Case::Moving {
            // Back and forth across the line of fire, 2.5 tiles each way, 3 tiles a second.
            let phase = t % 100;
            let y = if phase < 50 { -25 + phase } else { 75 - phase };
            w.monsters[mons[0]].pos = at(30, y);
        }
        let aim = me.angle_to(w.monsters[mons[if case == Case::Group { 1 } else { 0 }]].pos);
        let c = &mut w.chars[id as usize];
        c.hp = c.max_hp();
        c.pos = me;
        // The first two seconds are the untouchable ones after being placed: no fire yet.
        (c.input.fire, c.input.aim) = (t >= 70, aim);
        w.step();
        // Count what each lost this tick and make it whole again.
        for &m in &mons {
            let max = w.monsters[m].max_hp(&content);
            done += (max - w.monsters[m].hp) as i64;
            (w.monsters[m].hp, w.monsters[m].respawn_at) = (max, 0);
        }
        volleys += w.new_volleys.iter().filter(|v| v.owner == id && !v.hostile).count() as u32;
    }
    (done, volleys)
}

#[test]
fn every_family_measured_where_families_differ() {
    let pairs: [(u8, u8, Option<&str>); 38] = [
        (WARRIOR, item::SWORD, None), (WARRIOR, item::AXE, None), (WARRIOR, item::GREATSWORD, None),
        (KNIGHT, item::SWORD, None), (KNIGHT, item::HAMMER, None),
        (PALADIN, item::GREATSWORD, None), (PALADIN, item::SWORD, None), (PALADIN, item::HAMMER, None),
        (DEATH_KNIGHT, item::GREATSWORD, None), (DEATH_KNIGHT, item::SCYTHE, None), (DEATH_KNIGHT, item::SWORD, None),
        (NECROMANCER, item::STAFF, None), (NECROMANCER, item::SCYTHE, None),
        (SOLDIER, item::RIFLE, None), (SOLDIER, item::SHOTGUN, None),
        (GUNSLINGER, item::PISTOL, None), (GUNSLINGER, item::RIFLE, None), (GUNSLINGER, item::SHOTGUN, None),
        (ARCHER, item::BOW, None), (ARCHER, item::CROSSBOW, None), (BARD, item::BOW, None), (BARD, item::CROSSBOW, None),
        (ROGUE, item::DAGGER, None), (ROGUE, item::CROSSBOW, None), (ASSASSIN, item::DAGGER, None), (ASSASSIN, item::KATANA, None),
        (NINJA, item::KATANA, None), (NINJA, item::DAGGER, None), (SAMURAI, item::KATANA, None), (SAMURAI, item::GREATSWORD, None),
        (MAGE, item::STAFF, None), (MAGE, item::WAND, None), (PRIEST_CLASS, item::WAND, None), (PRIEST_CLASS, item::STAFF, None),
        (DRUID, item::WAND, None), (DRUID, item::STAFF, None), (DRUID, item::WAND, Some("bear")), (DRUID, item::STAFF, Some("bear")),
    ];
    println!("| Class | Weapon | Near 1.5 | Far 5.5 | Group of six | Armoured | Moving | Boss | Volleys |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (c, f, form) in pairs {
        let cases = [Case::Near, Case::Far, Case::Group, Case::Armoured, Case::Moving, Case::Boss];
        let got: Vec<(i64, u32)> = cases.iter().map(|&k| run(c, f, form, k)).collect();
        let name = format!("{}{}", item::WEAPON_KINDS[f as usize], form.map_or(String::new(), |f| format!(", {f} form")));
        println!("| {} | {name} | {} | {} | {} | {} | {} | {} | {} |", class(c).name, got[0].0, got[1].0, got[2].0, got[3].0, got[4].0, got[5].0, got[0].1);
        assert!(got[0].0 > 0 || got[1].0 > 0, "{} with {name} hits nothing", class(c).name);
    }
}
