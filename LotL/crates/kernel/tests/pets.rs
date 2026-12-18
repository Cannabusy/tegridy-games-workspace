//! Pets: the Pet Sitter's services, hatching, and what an active pet does in a fight.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::pet::{self, Book, Egg, Pet, Skill, BARRAGE, FURY, GUARD, MEND, POUNCE, STATIC, VOLLEY};
use lw_kernel::world::pets::*;
use lw_kernel::world::{Command, Kind, Volley, World, NONE};

fn world() -> (World, u32) {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    let id = w.add_character(Kind::Visitor, 21, KNIGHT);
    w.set_online(id, true);
    (w, id)
}

/// Gold through the ledger, so the conservation audit still balances.
fn give(w: &mut World, id: u32, gold: i64) {
    w.chars[id as usize].bank += gold;
    w.ledger.gold_minted += gold;
}

fn pet_with(kind: u8) -> Pet {
    Pet { species: 5, rarity: 2, level: 3, skills: [Skill { kind, quality: 80 }, Skill::default(), Skill::default()] }
}

#[test]
fn eggs_are_bought_at_the_sitter_and_hatch_after_a_minute() {
    let (mut w, id) = world();
    give(&mut w, id, 1_000_000 - START_GOLD);
    // Away from the sitter, she sells nothing.
    w.command(id, Command::Pet { op: PET_BUY, arg: 0 });
    w.step();
    assert!(w.pet_book(id).map_or(true, |b| b.eggs.is_empty()));
    assert!(!w.at_sitter(id));

    w.chars[id as usize].pos = pet::incubator(&w.terrain);
    assert!(w.at_sitter(id));
    let before = w.money_supply();
    w.command(id, Command::Pet { op: PET_BUY, arg: 1 });
    w.step();
    let b = w.pet_book(id).unwrap();
    assert_eq!((b.eggs.len(), b.eggs[0].rarity), (1, 1));
    assert_eq!(w.chars[id as usize].purse(), 1_000_000 - pet::EGG_PRICE[1]);
    assert_eq!(w.money_supply(), before - pet::EGG_PRICE[1], "the price is burned");
    w.audit().expect("conservation");
    // Too dear: refused.
    w.command(id, Command::Pet { op: PET_BUY, arg: 4 });
    w.step();
    assert_eq!(w.pet_book(id).unwrap().eggs.len(), 1);

    w.command(id, Command::Pet { op: PET_INCUBATE, arg: 0 });
    w.step();
    assert!(w.pet_book(id).unwrap().incubating.is_some());
    assert_eq!(w.pet_hatch_secs(id), pet::HATCH_SECS);
    for _ in 0..secs(pet::HATCH_SECS) - 2 {
        w.step();
    }
    assert!(w.pet_book(id).unwrap().pets.is_empty(), "not before the minute is up");
    for _ in 0..4 {
        w.step();
    }
    let b = w.pet_book(id).unwrap();
    assert_eq!((b.pets.len(), b.incubating, b.active), (1, None, Some(0)), "hatched, and following its owner");
    assert!(b.pets[0].rarity >= 1 && b.pets[0].skill_count() >= 2);

    // Level up and reroll cost gold; release lets it go.
    let lv = b.pets[0].level;
    give(&mut w, id, 10_000);
    w.command(id, Command::Pet { op: PET_UPGRADE, arg: 0 });
    w.command(id, Command::Pet { op: PET_REROLL, arg: 0 });
    w.step();
    assert_eq!(w.pet_book(id).unwrap().pets[0].level, lv + 1);
    w.command(id, Command::Pet { op: PET_ACTIVE, arg: 255 });
    w.step();
    assert_eq!(w.pet_book(id).unwrap().active, None);
    w.command(id, Command::Pet { op: PET_RELEASE, arg: 0 });
    w.step();
    assert!(w.pet_book(id).unwrap().pets.is_empty());
    w.audit().expect("conservation");
}

#[test]
fn an_active_pet_heals_guards_and_fights() {
    let (mut w, id) = world();
    // Mend heals a hurt owner out in the realm.
    w.restore_pets(id, Book { pets: vec![pet_with(MEND)], active: Some(0), ..Book::default() }, 0);
    w.chars[id as usize].pos = w.terrain.realm();
    for m in &mut w.monsters {
        m.respawn_at = u32::MAX;
    }
    w.step();
    let max = w.chars[id as usize].max_hp();
    w.chars[id as usize].hp = max / 2;
    for _ in 0..10 {
        w.step();
    }
    assert!(w.chars[id as usize].hp > max / 2, "mend heals");

    // Guard takes some off every hit: the same bullet hurts less with a guarding pet.
    let hurt = |guarded: bool| {
        let (mut w, id) = world();
        if guarded {
            w.restore_pets(id, Book { pets: vec![pet_with(GUARD)], active: Some(0), ..Book::default() }, 0);
        }
        let at = w.terrain.realm();
        w.chars[id as usize].pos = at;
        // Put there, not teleported: no moment of Invincible.
        w.chars[id as usize].last_pos = at;
        for m in &mut w.monsters {
            m.respawn_at = u32::MAX;
        }
        let shot = w.content.shots.iter().position(|s| s.id == "fireball").unwrap() as u16;
        w.volleys.push(Volley { origin: V2::new(at.x - tiles(1), at.y), start: w.tick, base: 0, spread: 0, count: 1, shot, dmg: 60, owner: NONE, hostile: true, live: 1, flags: 0, stun: 0, pierced: [NONE; 6], inflict: u8::MAX, inflict_x10: 0, chain: 0, leech: (0, 0), life: w.content.shot(shot).life, far: 0 });
        let before = w.chars[id as usize].hp;
        for _ in 0..10 {
            w.step();
        }
        before - w.chars[id as usize].hp
    };
    let (plain, guarded) = (hurt(false), hurt(true));
    assert!(plain > 0 && guarded < plain, "guard: {guarded} taken against {plain}");

    // Pounce, Volley, Barrage and Static kill a monster standing by the owner, and the kill
    // is the owner's.
    for kind in [POUNCE, VOLLEY, BARRAGE, STATIC] {
        let (mut w, id) = world();
        w.restore_pets(id, Book { pets: vec![pet_with(kind)], active: Some(0), ..Book::default() }, 0);
        let realm = w.terrain.realm();
        w.chars[id as usize].pos = realm;
        for m in &mut w.monsters {
            m.respawn_at = u32::MAX;
        }
        let m = w.spawn_monster(0, 1, V2::new(realm.x + tiles(match kind { POUNCE | STATIC => 2, BARRAGE => 4, _ => 5 }), realm.y));
        w.monsters[m as usize].stun_until = u32::MAX;
        let kills = w.chars[id as usize].kills;
        for _ in 0..secs(60) {
            w.chars[id as usize].hp = w.chars[id as usize].max_hp();
            w.step();
            if w.monsters[m as usize].respawn_at != 0 {
                break;
            }
        }
        assert!(w.monsters[m as usize].respawn_at != 0, "the pet's {} killed the monster", pet::ability(kind).name);
        assert_eq!(w.chars[id as usize].kills, kills + 1, "the kill is the owner's");
        w.audit().expect("conservation");
    }

    // Rising Fury: nothing while the owner moves about; stand still, then step, and it blasts.
    let (mut w, id) = world();
    w.restore_pets(id, Book { pets: vec![pet_with(FURY)], active: Some(0), ..Book::default() }, 0);
    let realm = w.terrain.realm();
    w.chars[id as usize].pos = realm;
    for m in &mut w.monsters {
        m.respawn_at = u32::MAX;
    }
    let m = w.spawn_monster(0, 1, V2::new(realm.x + tiles(2), realm.y));
    w.monsters[m as usize].stun_until = u32::MAX;
    let hp = w.monsters[m as usize].hp;
    for _ in 0..secs(4) {
        w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        w.chars[id as usize].pos = realm;
        w.step();
    }
    assert_eq!(w.monsters[m as usize].hp, hp, "no blast while charging");
    w.chars[id as usize].pos = V2::new(realm.x, realm.y + tenths(3));
    for _ in 0..10 {
        w.step();
    }
    assert!(w.monsters[m as usize].hp < hp || w.monsters[m as usize].respawn_at != 0, "moving releases the blast");
}

#[test]
fn pets_belong_to_the_account() {
    let (mut w, a) = world();
    let b = w.add_character(Kind::Visitor, 22, KNIGHT);
    w.restore_pets(a, Book { pets: vec![pet_with(MEND), pet_with(GUARD)], eggs: vec![Egg { rarity: 1, look: 8 }], active: Some(1), ..Book::default() }, 0);
    w.restore_pets(b, Book { pets: vec![pet_with(POUNCE)], ..Book::default() }, 0);
    w.move_purse(a, b);
    let (from, to) = (w.pet_book(a).unwrap(), w.pet_book(b).unwrap());
    assert!(from.is_empty());
    assert_eq!((to.pets.len(), to.eggs.len()), (3, 1));
    assert_eq!(to.active_pet().map(|p| p.skills[0].kind), Some(GUARD), "the pet that was following still follows");
}

#[test]
fn pets_and_the_incubator_survive_a_save() {
    let (mut w, id) = world();
    let book = Book { eggs: vec![Egg { rarity: 3, look: 16 }], incubating: Some(Egg { rarity: 0, look: 1 }), pets: vec![pet_with(POUNCE)], active: Some(0), ..Book::default() };
    w.restore_pets(id, book.clone(), 25);
    assert_eq!(w.pet_hatch_secs(id), 25);
    let saved = w.pet_book(id).unwrap().save(w.pet_hatch_secs(id));
    let (back, secs_left) = Book::load(&saved);
    assert_eq!((back.eggs, back.incubating, back.pets, back.active, secs_left), (book.eggs, book.incubating, book.pets, book.active, 25));
}

#[test]
fn eggs_are_loot_items_that_go_in_the_basket_when_used() {
    use lw_kernel::item;
    let (mut w, id) = world();
    let egg = item::egg_item(3);
    let it = item::item(egg).unwrap();
    assert_eq!((it.egg_rarity(), it.name().as_str()), (Some(3), "Legendary Egg"));
    w.chars[id as usize].pack[2] = egg;
    w.command(id, Command::UseItem { slot: 2 });
    w.step();
    assert_eq!(w.chars[id as usize].pack[2], 0, "used up");
    let b = w.pet_book(id).unwrap();
    assert_eq!(b.eggs.iter().map(|e| e.rarity).collect::<Vec<_>>(), vec![3]);
}

/// Austin 2026-12-18: an egg can be taken back out of the basket into the pack (to sell it,
/// trade it, or make room), at the incubator, and only with a free pack slot.
#[test]
fn an_egg_can_be_taken_out_of_the_basket() {
    let (mut w, id) = world();
    give(&mut w, id, 1_000_000 - START_GOLD);
    w.chars[id as usize].pos = pet::incubator(&w.terrain);
    w.chars[id as usize].pack = [0; lw_kernel::item::PACK_SLOTS];
    w.command(id, Command::Pet { op: PET_BUY, arg: 1 });
    w.step();
    assert_eq!(w.pet_book(id).unwrap().eggs.len(), 1);
    // A full pack: refused, the egg stays.
    w.chars[id as usize].pack = [lw_kernel::item::egg_item(0); lw_kernel::item::PACK_SLOTS];
    w.command(id, Command::Pet { op: PET_TAKE_EGG, arg: 0 });
    w.step();
    assert_eq!(w.pet_book(id).unwrap().eggs.len(), 1, "no room, no move");
    w.chars[id as usize].pack = [0; lw_kernel::item::PACK_SLOTS];
    // Away from the incubator: nothing.
    let home = w.chars[id as usize].pos;
    w.chars[id as usize].pos = V2::new(home.x + tiles(40), home.y);
    w.command(id, Command::Pet { op: PET_TAKE_EGG, arg: 0 });
    w.step();
    assert_eq!(w.pet_book(id).unwrap().eggs.len(), 1);
    w.chars[id as usize].pos = home;
    w.command(id, Command::Pet { op: PET_TAKE_EGG, arg: 0 });
    w.step();
    assert!(w.pet_book(id).unwrap().eggs.is_empty());
    let g = w.chars[id as usize].pack[0];
    assert_eq!(lw_kernel::world::pet_econ::egg_item_rarity(g), Some(1), "an Uncommon egg item in the pack");
    w.pet_audit().expect("every egg still counted once");
}
