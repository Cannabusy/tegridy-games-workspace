//! The 2026-12-13 balance pass: enchantment caps, per-class gear caps, the healing cap, and
//! ability styles swapped from the pack.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Effect, Ench, Mods};
use lw_kernel::world::{Command, Input, Kind, World};

fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    std::sync::Arc::new(lw_kernel::content::Content::shipped())
}

fn gear(base: item::Gear, rarity: u8, kinds: &[u8]) -> item::Gear {
    let mut m = Mods { rarity, ..Mods::default() };
    for (i, &k) in kinds.iter().enumerate() {
        m.ench[i] = Ench { kind: k, grade: 4 };
    }
    base | m.pack()
}

fn kind(name: &str) -> u8 {
    item::ENCHANTS.iter().position(|e| e.name == name).unwrap() as u8
}

/// The build Austin found: a Paladin with only an enchanted sword and ring (and a good relic)
/// standing still. Its healing per second must stay near its cap however much it stacks.
#[test]
fn a_stacked_healer_cannot_outheal_everything() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 31, PALADIN);
    w.set_online(id, true);
    let glade = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    let sword = gear(item::weapon(PALADIN, 6), 4, &[kind("Vampiric"), kind("Siphoning"), kind("Sharp"), kind("Dawnbreak")]);
    let ring = gear(item::ring(VIT as u8, 3), 4, &[kind("Vampiric"), kind("Regenerating"), kind("Bloodpact"), kind("Attuned")]);
    let relic = gear(item::ability(PALADIN, 5), 4, &[kind("Potent"), kind("Hasted"), kind("Attuned"), kind("Wise")]);
    {
        let c = &mut w.chars[id as usize];
        c.level = MAX_LEVEL;
        c.equip = [sword, relic, item::armor(PALADIN, 6), ring];
        c.pos = glade;
        c.recompute();
        c.hp = 1;
        c.mp = c.max_mp();
    }
    // Lifesteal and mana leech capped across the worn items.
    let c = w.chars[id as usize];
    assert_eq!(c.worn_sum(Effect::LifeSteal), soft_cap(8 + 8 + 5 + 8, 6));
    assert!(c.worn_sum(Effect::LifeSteal) <= 9 && c.worn_sum(Effect::StatMod) <= 22);
    let max_hp = c.max_hp();
    let cap = c.heal_cap(100);
    let mon = w.spawn_monster(0, 6, V2::new(glade.x, glade.y - tiles(30)));
    w.set_input(id, Input { ability: true, ..Input::default() });
    let mut healed = 0;
    let secs_run = 10;
    for t in 0..secs(secs_run) {
        // Hitting hard all the while: three thousand damage a second for life steal.
        if t % 3 == 0 {
            let m = &mut w.monsters[mon as usize];
            m.hp = 1_000_000;
            w.strike(mon, id, 300);
        }
        let before = w.chars[id as usize].hp;
        w.step();
        let c = &mut w.chars[id as usize];
        healed += (c.hp - before).max(0);
        c.hp = 1;
    }
    let per_sec = healed / secs_run as i32;
    println!("max hp {max_hp}, cap {cap}/s, healed {per_sec}/s");
    // Within its cap plus a quarter of the excess: about twice the cap at most for this build.
    assert!(per_sec <= cap * 2, "healed {per_sec}/s with a cap of {cap}/s");
    assert!(per_sec * 100 / max_hp <= 20, "healed {}% of max health a second", per_sec * 100 / max_hp);
    assert!(per_sec >= cap / 2, "the cap must not stop healing outright");
}

#[test]
fn gear_adds_in_full_and_class_stats_are_capped() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 41, PALADIN);
    w.set_online(id, true);
    let bare = {
        let c = &mut w.chars[id as usize];
        c.equip = [0; 4];
        c.recompute();
        c.stats
    };
    // Everything on Vitality.
    let ring = gear(item::ring(VIT as u8, 3), 3, &[kind("Vital"), kind("Hardy"), kind("Enduring")]);
    let armor = gear(item::armor(PALADIN, 6), 4, &[kind("Vital"), kind("Warden's"), kind("Bloodthirsty"), kind("Enduring")]);
    let c = &mut w.chars[id as usize];
    c.equip = [0, 0, armor, ring];
    c.recompute();
    let got = c.stats[VIT] as i32 - bare[VIT] as i32;
    let raw: i32 = [armor, ring].iter().filter_map(|&g| item::item(g)).map(|it| it.bonus()[VIT] as i32).sum();
    assert!(got >= raw, "gear adds all its Vitality, and its percentage enchantments more (Austin, 2026-12-13): {got} < {raw}");
    // The class's own stats stop at its cap, however lucky the rolls.
    for seed in 0..200u64 {
        let s = stats_at(PALADIN, seed, MAX_LEVEL);
        assert!((0..STAT_COUNT).all(|k| s[k] <= base_cap(PALADIN, k)));
    }
}

#[test]
fn ability_styles_swap_from_the_pack() {
    let mut w = World::new(WorldConfig::for_seats(5, 16), pack());
    let id = w.add_character(Kind::Visitor, 51, PALADIN);
    let ally = w.add_character(Kind::Visitor, 52, KNIGHT);
    for c in [id, ally] {
        w.set_online(c, true);
        w.chars[c as usize].pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    }
    // A Relic of Valor in the pack: its key puts it on, the standard relic goes to the pack.
    let valor = item::ability(PALADIN, 2) | Mods { variant: 1, ..Mods::default() }.pack();
    assert_eq!(item::item(valor).unwrap().name(), "Phial of Holy Water of Valor");
    w.chars[id as usize].pack[0] = valor;
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!(w.chars[id as usize].equip[1], valor);
    assert_eq!(w.chars[id as usize].ability().name, "Valor");
    // Casting it makes everyone near Berserk, and costs its own mana.
    let mp = w.chars[id as usize].mp;
    w.set_input(id, Input { ability: true, ..Input::default() });
    w.step();
    let cost = ability_style(PALADIN, 1).cost as i32;
    assert_eq!(w.chars[id as usize].mp, mp - cost);
    // The aura's first beat comes the tick after it is cast.
    w.set_input(id, Input::default());
    w.step();
    w.step();
    for c in [id, ally] {
        assert!(lw_kernel::status::has(w.chars[c as usize].smask(), lw_kernel::status::BERSERK));
    }
    // Swapping back does not reset the cooldown.
    let cd = w.chars[id as usize].ability_cd;
    assert!(cd > 0);
    w.set_input(id, Input::default());
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!(w.chars[id as usize].ability().name, "Mend");
    assert_eq!(w.chars[id as usize].ability_cd, cd - 1);
}

#[test]
fn every_class_has_its_styles_and_they_drop() {
    for c in PLAYABLE {
        for s in 1..=STYLES as u8 {
            let a = ability_style(c, s);
            assert!(!a.name.is_empty() && a.cost > 0 && a.cooldown > 0);
            assert!(a.shots > 0 || a.blesses() || a.on_self.0 != NO_STATUS || !a.form.0.is_empty() || !a.device.is_empty(), "{} style {s} does nothing", class(c).name);
            let g = item::ability(c, 3) | Mods { variant: s, ..Mods::default() }.pack();
            let it = item::item(g).unwrap();
            assert!(it.name().ends_with(STYLE_NAMES[c as usize][s as usize - 1]));
            // The Market's plain item keeps its style.
            assert_eq!(item::item(item::plain_gear(g)).unwrap().mods.variant, s);
        }
    }
    let mut styled = 0;
    let mut abilities = 0;
    for r in 0..20_000u64 {
        let g = item::drop_for(5, false, None, 0, lw_kernel::rng::mix(r));
        if let Some(it) = item::item(g).filter(|i| i.slot == item::ABILITY) {
            abilities += 1;
            styled += (it.mods.variant > 0) as u32;
        }
    }
    let pct = styled * 100 / abilities.max(1);
    assert!((40..=60).contains(&pct), "{pct}% of ability drops are styled");
}

#[test]
fn soft_caps() {
    assert_eq!(soft_cap(5, 10), 5);
    assert_eq!(soft_cap(10, 10), 10);
    assert_eq!(soft_cap(14, 10), 12);
    assert_eq!(soft_cap(100, 10), 15);
    assert_eq!(item::capped(Effect::LifeSteal, 24), 9);
    assert_eq!(item::capped(Effect::Twin, 3), 3);
}
