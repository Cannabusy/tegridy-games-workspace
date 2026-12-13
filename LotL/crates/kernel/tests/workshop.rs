//! The hideout's crafting stations: tier upgrades that take time, and each station's job.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::item::{self, Ench, Mods};
use lw_kernel::workshop::{self as ws, ALCHEMY, BENCH, ENCHANT, FORGE};
use lw_kernel::world::{Command, Kind, World};

fn world() -> (World, u32) {
    let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    let id = w.add_character(Kind::Visitor, 21, KNIGHT);
    w.set_online(id, true);
    (w, id)
}

/// Materials into the pack, through the ledger, so the conservation audit still balances.
fn stock(w: &mut World, id: u32, k: usize, n: u32) {
    let given = w.chars[id as usize].give_stock(k, n);
    w.ledger.minted[k] += given as u64;
}

fn job(w: &mut World, id: u32, op: u8, a: u8, b: u8) {
    w.command(id, Command::Workshop { op, a, b });
    w.step();
}

#[test]
fn stations_upgrade_for_materials_and_take_time() {
    let (mut w, id) = world();
    stock(&mut w, id, ORE, 400);
    stock(&mut w, id, ESSENCE, 200);
    // Not from Pocket Dim.
    job(&mut w, id, ws::OP_UPGRADE, FORGE, 0);
    assert_eq!(w.workshop(id).upgrading, None);
    // At the forge (or its anvil) in the hideout.
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    job(&mut w, id, ws::OP_UPGRADE, FORGE, 0);
    let cost = ws::upgrade_cost(FORGE, 2);
    assert_eq!(w.workshop(id).upgrading, Some(FORGE));
    assert_eq!(w.chars[id as usize].inv[ORE], 400 - cost[1]);
    assert_eq!(w.workshop_secs(id), ws::upgrade_secs(2));
    w.audit().expect("materials burned through the ledger");
    // Not usable while it is upgraded, and one upgrade at a time.
    let worn = w.chars[id as usize].equip[0];
    job(&mut w, id, ws::OP_FORGE, 0, 0);
    assert_eq!(w.chars[id as usize].equip[0], worn);
    for _ in 0..secs(ws::upgrade_secs(2)) - 2 {
        w.step();
    }
    assert_eq!(w.workshop(id).tier(FORGE), 1, "not before the time is up");
    w.step();
    w.step();
    assert_eq!((w.workshop(id).tier(FORGE), w.workshop(id).upgrading), (2, None));
    // A save keeps the tiers and an upgrade's time left.
    w.chars[id as usize].pos = ws::spot(&w.terrain, ENCHANT);
    job(&mut w, id, ws::OP_UPGRADE, ENCHANT, 0);
    let (saved, secs_left) = lw_kernel::workshop::Workshop::load(&w.workshop(id).save(w.workshop_secs(id)));
    assert_eq!((saved.tiers[FORGE as usize], saved.upgrading, secs_left), (2, Some(ENCHANT), ws::upgrade_secs(2)));
    // The account's: another character who plays gets them.
    let other = w.add_character(Kind::Visitor, 22, ARCHER);
    w.move_workshop(id, other);
    assert_eq!((w.workshop(other).tier(FORGE), w.workshop(other).upgrading), (2, Some(ENCHANT)));
    assert!(w.workshop(id).is_plain());
}

#[test]
fn the_forge_raises_rarity_for_ore_and_keeps_the_item() {
    let (mut w, id) = world();
    let m = Mods { variant: 0, rarity: 1, ench: [Ench { kind: 1, grade: 1 }, Ench::default(), Ench::default(), Ench::default()], ext: 0 };
    let start = item::weapon(KNIGHT, 3) | m.pack();
    w.chars[id as usize].equip[0] = start;
    w.chars[id as usize].pos = ws::spot(&w.terrain, FORGE);
    // Not enough ore: nothing.
    job(&mut w, id, ws::OP_FORGE, 0, 0);
    assert_eq!(w.chars[id as usize].equip[0], start);
    stock(&mut w, id, ORE, 600);
    job(&mut w, id, ws::OP_FORGE, 0, 0);
    let it = item::item(w.chars[id as usize].equip[0]).unwrap();
    assert_eq!((it.tier, it.mods.rarity, it.mods.iter().count()), (3, 2, 2), "same tier, one rarity up, a new enchantment");
    assert!(it.mods.ench[0].kind == 1 && it.mods.ench[0].grade == 2, "the one it had grew a grade");
    assert_eq!(w.chars[id as usize].inv[ORE], 600 - ws::forge_ore(3, 2));
    // A tier 1 forge stops at Rare.
    job(&mut w, id, ws::OP_FORGE, 0, 0);
    assert_eq!(item::item(w.chars[id as usize].equip[0]).unwrap().mods.rarity, 2);
    w.audit().expect("ore burned through the ledger");
}

#[test]
fn the_table_rerolls_for_gold_or_essence() {
    let (mut w, id) = world();
    let m = Mods { variant: 0, rarity: 2, ench: [Ench { kind: 1, grade: 1 }, Ench { kind: 12, grade: 1 }, Ench::default(), Ench::default()], ext: 0 };
    w.chars[id as usize].equip[2] = item::armor(KNIGHT, 2) | m.pack();
    w.chars[id as usize].pos = ws::spot(&w.terrain, ENCHANT);
    w.chars[id as usize].bank += 10_000_000;
    w.ledger.gold_minted += 10_000_000;
    let gold = w.chars[id as usize].purse();
    job(&mut w, id, ws::OP_ENCHANT, 2, 0);
    assert_eq!(w.chars[id as usize].purse(), gold - ws::enchant_gold(2));
    assert_eq!(item::item(w.chars[id as usize].equip[2]).unwrap().mods.rarity, 2);
    stock(&mut w, id, ESSENCE, 200);
    job(&mut w, id, ws::OP_ENCHANT, 2, 1);
    assert_eq!(w.chars[id as usize].inv[ESSENCE], 200 - ws::enchant_essence(2, 2));
    w.audit().expect("gold and essence burned");
}

#[test]
fn the_bench_makes_gear_and_the_alchemy_table_brews() {
    let (mut w, id) = world();
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    stock(&mut w, id, HERB, 300);
    stock(&mut w, id, ORE, 300);
    stock(&mut w, id, ESSENCE, 100);
    w.chars[id as usize].pos = ws::spot(&w.terrain, BENCH);
    // Tier 3 is past a tier 1 bench.
    job(&mut w, id, ws::OP_CRAFT, item::WEAPON, 3);
    job(&mut w, id, ws::OP_CRAFT, item::ARMOR, 2);
    let made: Vec<_> = w.chars[id as usize].pack.iter().filter_map(|&g| item::item(g)).filter(|i| i.slot <= item::RING).collect();
    assert_eq!(made.len(), 1);
    assert_eq!((made[0].slot, made[0].tier, made[0].mods.rarity), (item::ARMOR, 2, 0));
    assert!(made[0].fits(KNIGHT, item::ARMOR));
    w.audit().expect("bench");

    w.chars[id as usize].pos = ws::spot(&w.terrain, ALCHEMY);
    let pots = w.chars[id as usize].inv[POTION];
    job(&mut w, id, ws::OP_BREW, 0, 5);
    assert_eq!(w.chars[id as usize].inv[POTION], pots + 5);
    let mana = w.chars[id as usize].quick_count(1) + w.chars[id as usize].pack.iter().filter(|&&g| g == item::consumable(1)).count() as u32;
    job(&mut w, id, ws::OP_BREW, 1, 2);
    let now = w.chars[id as usize].quick_count(1) + w.chars[id as usize].pack.iter().filter(|&&g| g == item::consumable(1)).count() as u32;
    assert_eq!(now, mana + 2);
    // A tincture needs a better table.
    let herbs = w.chars[id as usize].inv[HERB];
    job(&mut w, id, ws::OP_BREW, 2, 1);
    assert_eq!(w.chars[id as usize].inv[HERB], herbs);
    w.audit().expect("herbs in, potions out, all through the ledger");
}

#[test]
fn the_forge_scraps_pack_gear_for_a_share_of_its_making() {
    let (mut w, id) = world();
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    let m = Mods { variant: 0, rarity: 2, ench: [Ench { kind: 1, grade: 1 }, Ench { kind: 12, grade: 1 }, Ench::default(), Ench::default()], ext: 0 };
    let sword = item::weapon(KNIGHT, 4) | m.pack();
    w.chars[id as usize].pack[3] = sword;
    w.chars[id as usize].pack[5] = item::consumable(1);
    let back = ws::scrap_yield(sword).unwrap();
    let made = ws::bench_cost(4);
    assert_eq!(back[0], (made[0] * 15 + 50) / 100, "15% of the herbs it takes to make");
    assert_eq!(back[1], ((made[1] + ws::forge_ore(4, 1) + ws::forge_ore(4, 2)) * 15 + 50) / 100, "and of the ore, with what its rarity took");
    // Only at the forge.
    job(&mut w, id, ws::OP_SCRAP, 3, 0);
    assert_eq!(w.chars[id as usize].pack[3], sword);
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    // Not a flask.
    job(&mut w, id, ws::OP_SCRAP, 5, 0);
    assert_eq!(w.chars[id as usize].pack[5], item::consumable(1));
    job(&mut w, id, ws::OP_SCRAP, 3, 0);
    let c = &w.chars[id as usize];
    assert!(!c.pack.contains(&sword), "the sword is gone");
    assert_eq!([c.inv[HERB], c.inv[ORE], c.inv[ESSENCE]], back);
    w.audit().expect("scrap materials minted through the ledger");
}

#[test]
fn a_speed_ring_makes_a_maxed_character_faster() {
    use lw_kernel::world::Kind;
    for class_id in 0..CLASS_COUNT as u8 {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut w = World::new(WorldConfig::for_seats(5, 16), content);
        let id = w.add_character(Kind::Visitor, 40 + class_id as u64, class_id);
        w.set_online(id, true);
        w.grant_maturity(id, MAX_LEVEL, 6);
        let c = &mut w.chars[id as usize];
        c.equip[3] = 0;
        c.recompute();
        let (spd, fast) = (c.stats[SPD], c.speed());
        c.equip[3] = item::ring(SPD as u8, 3);
        c.recompute();
        eprintln!("class {class_id}: SPD {spd} -> {}, speed {fast} -> {}", c.stats[SPD], c.speed());
        assert_eq!(c.stats[SPD], spd + 8, "a +8 Speed ring adds 8 Speed");
        assert!(c.speed() > fast, "and moves the character faster");
        // Every stat ring adds what it says, short of the class's gear cap.
        for st in ATT..STAT_COUNT {
            c.equip[3] = 0;
            c.recompute();
            let before = c.stats[st];
            c.equip[3] = item::ring(st as u8, 3);
            c.recompute();
            assert_eq!(c.stats[st], before + 8, "class {class_id} stat {st}");
        }
    }
}
