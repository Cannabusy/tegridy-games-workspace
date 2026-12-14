//! Phase 7: the account's permanent record (collection log, boss and dungeon records, class
//! mastery points).

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::item;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

#[test]
fn bosses_drops_and_mastery_go_on_the_record_and_follow_the_account() {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content.clone());
    let id = w.add_character(Kind::Visitor, 22, KNIGHT);
    w.set_online(id, true);
    assert!(w.legacy(id).is_plain());
    // Every boss standing in the realm, one after another: stand beside it and strike.
    let bosses: Vec<usize> = (0..w.monsters.len()).filter(|&i| w.monsters[i].respawn_at == 0 && content.monster(w.monsters[i].kind).boss && w.monsters[i].pocket == 255).take(12).collect();
    assert!(!bosses.is_empty());
    let mut slain = 0;
    for &b in &bosses {
        let at = w.monsters[b].pos;
        w.monsters[b].hp = 1;
        w.monsters[b].stun_until = u32::MAX;
        w.monsters[b].status = [0; lw_kernel::status::COUNT];
        for _ in 0..TICK_HZ * 2 {
            let c = &mut w.chars[id as usize];
            c.pos = V2::new(at.x - tiles(1), at.y);
            c.hp = c.max_hp();
            c.input.aim = 0;
            c.input.fire = true;
            w.step();
            if w.monsters[b].hp <= 0 {
                slain += 1;
                break;
            }
        }
    }
    let l = w.legacy(id);
    let (kinds, kills): (usize, u32) = (l.bosses.len(), l.bosses.values().sum());
    println!("{slain} of {} bosses slain: {kinds} kinds, {kills} kills on record, Knight mastery {}, {} item designs found ({} drops)", bosses.len(), l.mastery[KNIGHT as usize], l.items.len(), l.items.values().sum::<u32>());
    assert!(slain > 0 && kills == slain && l.mastery[KNIGHT as usize] >= slain && l.mastery.iter().enumerate().all(|(c, &m)| c == KNIGHT as usize || m == 0));
    // Only worn gear is logged, by design, and every logged design is a real one.
    assert!(l.items.keys().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.slot <= item::RING)));
    // It saves and loads as it is.
    let back = lw_kernel::legacy::Legacy::load(&l.save());
    assert_eq!((&back.items, &back.bosses, back.mastery), (&l.items, &l.bosses, l.mastery));
    // The account's next character takes the whole record; the old one keeps nothing.
    let next = w.add_character(Kind::Visitor, 23, MAGE);
    w.move_purse(id, next);
    let moved = w.legacy(next);
    assert!(w.legacy(id).is_plain());
    assert_eq!((&moved.items, &moved.bosses, moved.mastery), (&l.items, &l.bosses, l.mastery));
    // The record is only written out for a few ticks after it is asked for.
    assert!(w.legacy_asked(next).is_none());
    w.ask_legacy(next);
    let (n, sent) = w.legacy_asked(next).unwrap();
    assert_eq!((n, &sent.bosses), (1, &l.bosses));
    for _ in 0..12 {
        w.step();
    }
    assert!(w.legacy_asked(next).is_none());
    w.ask_legacy(next);
    assert_eq!(w.legacy_asked(next).unwrap().0, 2);
    // Moving again from the emptied one changes nothing.
    w.move_purse(id, next);
    assert_eq!(w.legacy(next).bosses, l.bosses);
}

/// Mastery ranks give every character of that class a little, for good: the bonus follows
/// the account's record, counts for that class only, and moves with the record.
#[test]
fn mastery_ranks_give_their_class_a_small_permanent_bonus() {
    use lw_kernel::class::{ATT, DEF, HP, KNIGHT, MAGE, MP, SPD};
    use lw_kernel::legacy::{mastery_bonus, Legacy, MASTERY_RANKS};
    let mut w = World::new(WorldConfig::for_seats(5, 16), std::sync::Arc::new(lw_kernel::content::Content::shipped()));
    let (a, b, m) = (w.add_character(Kind::Visitor, 7, KNIGHT), w.add_character(Kind::Visitor, 7, KNIGHT), w.add_character(Kind::Visitor, 7, MAGE));
    let plain = w.chars[a as usize].stats;
    assert_eq!(w.chars[b as usize].stats, plain, "same seed, same class: same stats");
    // Rank 1: +10 health. Mage points do nothing for a knight.
    let mut l = Legacy::default();
    l.mastery[KNIGHT as usize] = MASTERY_RANKS[0];
    l.mastery[MAGE as usize] = 0;
    w.restore_legacy(a, l.clone());
    assert_eq!((w.chars[a as usize].mastery, w.chars[a as usize].stats[HP]), (1, plain[HP] + 10));
    // Every rank: +10 health, +10 mana, +1 Attack, +1 Defence, +1 Speed, and nothing more.
    l.mastery[KNIGHT as usize] = MASTERY_RANKS[4];
    w.restore_legacy(a, l.clone());
    let top = w.chars[a as usize].stats;
    let gained: Vec<i32> = (0..top.len()).map(|k| top[k] as i32 - plain[k] as i32).collect();
    println!("mastery: all five ranks give a knight {gained:?} (HP, MP, ATT, DEF, SPD, DEX, VIT, WIS)");
    assert_eq!(gained, mastery_bonus(5).to_vec());
    assert_eq!((gained[HP], gained[MP], gained[ATT], gained[DEF], gained[SPD]), (10, 10, 1, 1, 1));
    // The mage on another record has none of it; given this record, still none (no mage points).
    w.restore_legacy(m, l.clone());
    assert_eq!(w.chars[m as usize].mastery, 0);
    // The record moves to the account's next knight: so does the bonus, and the old one's goes.
    w.move_legacy(a, b);
    assert_eq!((w.chars[a as usize].stats, w.chars[b as usize].stats), (plain, top));
}
