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
    // Cooking (Austin, 2026-12-14): fish become food, never potions. Grilled Perch takes two
    // Perch; without them nothing is made, and another fish will not do.
    let count = |w: &World, g: item::Gear| item::id_total(&w.chars[id as usize].pack, item::base(g));
    let free: Vec<usize> = (0..item::PACK_SLOTS).filter(|&k| w.chars[id as usize].pack[k] == 0).take(3).collect();
    w.chars[id as usize].pack[free[0]] = item::resource(item::RES_FISH + 2, 4);
    job(&mut w, id, ws::OP_COOK, 0, 1);
    assert_eq!((count(&w, item::food(0, 1)), count(&w, item::resource(item::RES_FISH + 2, 1))), (0, 4), "trout is not perch");
    w.chars[id as usize].pack[free[1]] = item::resource(item::RES_FISH, 5);
    job(&mut w, id, ws::OP_COOK, 0, 2);
    assert_eq!((count(&w, item::food(0, 1)), count(&w, item::resource(item::RES_FISH, 1))), (2, 1), "four perch, two Grilled Perch");
    job(&mut w, id, ws::OP_COOK, 0, 1);
    assert_eq!(count(&w, item::food(0, 1)), 2, "one perch is not enough");
    // Smoked Trout wants coal as well; Spiced Salmon wants a better table.
    job(&mut w, id, ws::OP_COOK, 1, 1);
    assert_eq!(count(&w, item::food(1, 1)), 0, "no coal, no smoking");
    let empty = w.chars[id as usize].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[id as usize].pack[empty] = item::resource(item::RES_COAL, 1);
    job(&mut w, id, ws::OP_COOK, 1, 1);
    assert_eq!((count(&w, item::food(1, 1)), count(&w, item::resource(item::RES_COAL, 1)), count(&w, item::resource(item::RES_FISH + 2, 1))), (1, 0, 2));
    job(&mut w, id, ws::OP_COOK, 3, 1);
    assert_eq!(count(&w, item::food(3, 1)), 0);
    // Food is its own kind of thing, with its own name, and stacks.
    let it = item::item(item::food(0, 2)).unwrap();
    assert_eq!((it.slot, it.kind_name(), it.name().as_str(), item::stack_count(item::food(0, 2))), (item::FOOD, "Food", "Grilled Perch", 2));
    // Eating: one of the stack goes, its bonus holds for its minutes, and a second food
    // replaces the first instead of adding to it. A tincture is another matter: both hold.
    let slot_of = |w: &World, g: item::Gear| w.chars[id as usize].pack.iter().position(|&p| item::base(p) == item::base(g) && p != 0).unwrap() as u8;
    let hp0 = w.chars[id as usize].max_hp();
    let vit0 = w.chars[id as usize].stats[VIT];
    let s = slot_of(&w, item::food(0, 1));
    w.command(id, lw_kernel::world::Command::UseItem { slot: s });
    w.step();
    assert_eq!((count(&w, item::food(0, 1)), w.chars[id as usize].max_hp() - hp0, w.chars[id as usize].food), (1, 20, 1));
    lw_kernel::status::give(&mut w.chars[id as usize].status, lw_kernel::status::DAMAGING, 300);
    let s = slot_of(&w, item::food(1, 1));
    w.command(id, lw_kernel::world::Command::UseItem { slot: s });
    w.step();
    let c = &w.chars[id as usize];
    assert_eq!((c.max_hp() - hp0, c.stats[VIT] - vit0, c.food, c.food_ticks), (0, 3, 2, 20 * 60 * TICK_HZ - 1), "Smoked Trout in place of Grilled Perch");
    assert!(lw_kernel::status::has(lw_kernel::status::mask(&c.status), lw_kernel::status::DAMAGING), "the tincture's effect is untouched");
    // It runs out by itself.
    w.chars[id as usize].food_ticks = 2;
    w.step();
    w.step();
    let c = &w.chars[id as usize];
    assert_eq!((c.food, c.stats[VIT]), (0, vit0));
    // Saved food comes back, never for longer than the food lasts.
    w.chars[id as usize].restore_food(6, 999_999);
    let c = &w.chars[id as usize];
    assert_eq!((c.food, c.food_ticks, c.max_hp() - hp0), (6, 30 * 60 * TICK_HZ, 40));
    w.audit().expect("fish in, food out: neither is a ledgered good");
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

/// Austin 2026-12-18: several pieces scrapped at once (`OP_SCRAP_MANY`, eight pack slots a
/// request), each exactly as a single scrap would; what isn't gear is left alone.
#[test]
fn the_forge_scraps_several_pieces_at_once() {
    let (mut w, id) = world();
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    let swords = [item::weapon(KNIGHT, 2), item::weapon(KNIGHT, 3), item::weapon(KNIGHT, 4)];
    for (k, &g) in [1usize, 6, 17].iter().zip(&swords) {
        w.chars[id as usize].pack[*k] = g;
    }
    w.chars[id as usize].pack[2] = item::consumable(1);
    let want = swords.iter().fold([0u32; 3], |mut t, &g| {
        let b = ws::scrap_yield(g).unwrap();
        (0..3).for_each(|m| t[m] += b[m]);
        t
    });
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    let before = w.chars[id as usize].inv;
    // Slots 1, 2 (the flask) and 6 in the first eight; slot 17 in the third eight.
    job(&mut w, id, ws::OP_SCRAP_MANY, 0, 0b0100_0110);
    job(&mut w, id, ws::OP_SCRAP_MANY, 2, 0b0000_0010);
    let c = &w.chars[id as usize];
    assert!(swords.iter().all(|g| !c.pack.contains(g)), "all three swords scrapped (their bars may stack into a freed slot)");
    assert_eq!(c.pack[2], item::consumable(1), "the flask stays");
    assert_eq!([c.inv[HERB] - before[HERB], c.inv[ORE] - before[ORE], c.inv[ESSENCE] - before[ESSENCE]], want, "the three yields together");
    w.audit().expect("conservation");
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

#[test]
fn ore_smelts_into_ingots_and_ingots_make_tools_and_gear() {
    let (mut w, id) = world();
    let total = |w: &World, g: item::Gear| item::id_total(&w.chars[id as usize].pack, item::bank_stack(g).unwrap());
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    // Copper at a tier 1 forge: two ore an ingot, as many as asked for and no more than there is ore.
    w.chars[id as usize].pack[0] = item::ore(0, 11);
    job(&mut w, id, ws::OP_SMELT, 0, 2);
    assert_eq!((total(&w, item::ore(0, 1)), total(&w, item::ingot(0, 1))), (7, 2));
    job(&mut w, id, ws::OP_SMELT, 0, 255);
    assert_eq!((total(&w, item::ore(0, 1)), total(&w, item::ingot(0, 1))), (1, 5));
    // Iron is the old ore material; its count and the ledger follow.
    stock(&mut w, id, ORE, 10);
    job(&mut w, id, ws::OP_SMELT, 1, 255);
    assert_eq!((w.chars[id as usize].inv[ORE], total(&w, item::ingot(1, 1))), (0, 5));
    w.audit().expect("iron ore burned through the ledger");
    // Cobalt needs a tier 3 forge, and a coal an ingot.
    let slot = w.chars[id as usize].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[id as usize].pack[slot] = item::ore(4, 10);
    w.chars[id as usize].pack[slot + 1] = item::resource(item::RES_COAL, 3);
    job(&mut w, id, ws::OP_SMELT, 4, 255);
    assert_eq!(total(&w, item::ore(4, 1)), 10, "not at a tier 1 forge");
    let mut shop = w.workshop(id);
    shop.tiers = [3; ws::STATIONS];
    w.restore_workshop(id, shop, 0);
    job(&mut w, id, ws::OP_SMELT, 4, 255);
    assert_eq!((total(&w, item::ore(4, 1)), total(&w, item::ingot(4, 1))), (4, 3), "three coal, three ingots");

    // The workbench: the first pickaxe from what monsters drop, the next from ingots.
    w.chars[id as usize].pos = ws::spot(&w.terrain, BENCH);
    let has = |w: &World, g: item::Gear| w.chars[id as usize].pack.contains(&g);
    job(&mut w, id, ws::OP_TOOL, item::PICKAXE, 0);
    assert!(!has(&w, item::tool(item::PICKAXE, 0)), "no herb or ore for it yet");
    stock(&mut w, id, HERB, 20);
    stock(&mut w, id, ORE, 5);
    job(&mut w, id, ws::OP_TOOL, item::PICKAXE, 0);
    job(&mut w, id, ws::OP_TOOL, item::ROD, 0);
    assert!(has(&w, item::tool(item::PICKAXE, 0)) && has(&w, item::tool(item::ROD, 0)));
    job(&mut w, id, ws::OP_TOOL, item::PICKAXE, 1);
    assert!(has(&w, item::tool(item::PICKAXE, 1)));
    assert_eq!(total(&w, item::ingot(1, 1)), 0, "five iron ingots");
    job(&mut w, id, ws::OP_TOOL, item::PICKAXE, 2);
    assert!(!has(&w, item::tool(item::PICKAXE, 2)), "no silver ingots");
    // Gear from tier 3 up takes ingots beside its materials.
    let cost = ws::bench_cost(3);
    for k in 0..3 {
        stock(&mut w, id, k, cost[k]);
    }
    let made = ws::bench_item(KNIGHT, item::WEAPON, 3).unwrap();
    job(&mut w, id, ws::OP_CRAFT, item::WEAPON, 3);
    assert!(!has(&w, made), "tier 3 takes four iron ingots");
    let slot = w.chars[id as usize].pack.iter().position(|&g| g == 0).unwrap();
    w.chars[id as usize].pack[slot] = item::ingot(1, 4);
    job(&mut w, id, ws::OP_CRAFT, item::WEAPON, 3);
    assert!(has(&w, made));
    assert_eq!(total(&w, item::ingot(1, 1)), 0);
    w.audit().expect("the books balance");
}

/// Blueprints: a sure way to an Untiered piece. Known once the account's record holds the
/// boss kills; forged at a good enough Forge from ingots, essence and a piece of gear, all of
/// which are used up; refused, with nothing taken, when anything is missing.
#[test]
fn a_blueprint_forges_its_untiered_piece_and_burns_what_it_asks() {
    use lw_kernel::legacy::Legacy;
    let (mut w, id) = world();
    let content = w.content.clone();
    let n = content.blueprints.iter().position(|b| content.items.by_key("dagger-patient-zero").is_some_and(|i| i.def == b.def)).expect("the shipped blueprint") as u8;
    let bp = content.blueprints[n as usize].clone();
    let (ingot, part) = (item::base(item::ingot(bp.metal, 1)), item::def_gear(bp.component.unwrap()));
    let made = item::def_gear(bp.def);
    println!("blueprint: {} = {} {} ingots + {} essence + {} at a tier {} Forge, known after {} kills of {}", item::item(made).unwrap().name(), bp.ingots, item::METAL_NAMES[bp.metal as usize], bp.essence, item::item(part).unwrap().name(), bp.tier, bp.kills, content.monster(bp.boss).name);
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    let mut shop = w.workshop(id);
    shop.tiers[FORGE as usize] = bp.tier;
    w.restore_workshop(id, shop, 0);
    let fill = |w: &mut World| {
        let c = &mut w.chars[id as usize];
        // (The essence is a stack in the pack too: leave it be.)
        item::id_out(&mut c.pack, ingot, 999);
        item::stack_id_into(&mut c.pack, ingot, bp.ingots as u32 + 5);
        c.pack[7] = part;
    };
    stock(&mut w, id, ESSENCE, bp.essence as u32 + 3);
    fill(&mut w);
    let has = |w: &World| w.chars[id as usize].pack.iter().any(|&g| g == made);
    // Not known yet: nothing happens, nothing is taken.
    job(&mut w, id, ws::OP_BLUEPRINT, n, 0);
    assert!(!has(&w) && item::id_total(&w.chars[id as usize].pack, ingot) == bp.ingots as u32 + 5);
    // One kill short is still not known.
    let mut l = Legacy::default();
    l.bosses.insert(bp.boss, bp.kills as u32 - 1);
    w.restore_legacy(id, l.clone());
    job(&mut w, id, ws::OP_BLUEPRINT, n, 0);
    assert!(!has(&w));
    l.bosses.insert(bp.boss, bp.kills as u32);
    w.restore_legacy(id, l);
    // Known, but without the component, or short of ingots: refused whole.
    w.chars[id as usize].pack[7] = 0;
    job(&mut w, id, ws::OP_BLUEPRINT, n, 0);
    assert!(!has(&w) && w.chars[id as usize].inv[ESSENCE] == bp.essence as u32 + 3);
    fill(&mut w);
    item::id_out(&mut w.chars[id as usize].pack, ingot, 6);
    job(&mut w, id, ws::OP_BLUEPRINT, n, 0);
    assert!(!has(&w) && w.chars[id as usize].pack[7] == part);
    // Everything there: the piece is made, and exactly what it asks is gone.
    fill(&mut w);
    job(&mut w, id, ws::OP_BLUEPRINT, n, 0);
    let c = &w.chars[id as usize];
    assert!(has(&w), "forged");
    assert_eq!((item::id_total(&c.pack, ingot), c.inv[ESSENCE], c.pack.iter().filter(|&&g| g == part).count()), (5, 3, 0));
    assert_eq!(item::item(made).unwrap().tier, item::UT_TIER);
    assert_eq!(w.legacy(id).made.get(&bp.def), Some(&1), "production is on the record");
    let again = Legacy::load(&w.legacy(id).save());
    assert_eq!(again.made, w.legacy(id).made, "and is saved");
    assert_eq!(Legacy::load("1:2;;;").made.len(), 0, "an older save reads as nothing made");
    let mut bytes = Vec::new();
    w.legacy(id).encode(0x27, &mut bytes);
    assert_eq!(Legacy::decode(&bytes).unwrap().made, w.legacy(id).made);
    w.audit().expect("essence burned through the ledger");
    // Every shipped blueprint makes an Untiered piece out of real things.
    for b in &content.blueprints {
        assert!(item::item(item::def_gear(b.def)).is_some_and(|i| i.tier == item::UT_TIER) && content.monster(b.boss).boss && b.component.is_some_and(|d| item::item(item::def_gear(d)).is_some()));
    }
}

/// Forge plans (integration review 2, item 9): a blueprint on paper. Reading one teaches the
/// account its blueprint without the kills and uses the paper up; a rare recipe (`kills` 0) is
/// known no other way; plans drop from their dungeon, sell on the Market and are saved.
#[test]
fn a_plan_teaches_its_blueprint_and_a_rare_recipe_needs_one() {
    use lw_kernel::legacy::Legacy;
    let (mut w, id) = world();
    let content = w.content.clone();
    // Every shipped blueprint row has its plan, named after what it makes, and a source.
    assert_eq!(content.blueprints.len(), item::PLANS as usize);
    assert!(item::plan(item::PLANS as u8).is_none());
    for (n, bp) in content.blueprints.iter().enumerate() {
        let g = item::plan(n as u8).unwrap();
        // Rows 0-11 kept their first ids (saves hold them); later ones skip the potions' bytes.
        assert!(n >= 12 || item::base(g) == 0x280 + n as item::Id, "row {n} kept its id");
        let it = item::item(g).unwrap();
        assert_eq!((it.slot, it.kind as usize, item::def_gear(item::def_id(g))), (item::PLAN, n, g));
        assert_eq!(it.name(), format!("Plan: {}", item::item(item::def_gear(bp.def)).unwrap().name()));
        assert!(lw_kernel::town::tradeable(g) && lw_kernel::town::default_price(g) == lw_kernel::town::PLAN_PRICE && lw_kernel::town::catalogue().contains(&g));
        // (A candidate's plan, `--older-dungeon-loot`, has its one source among the candidate rows.)
        let sources = content.dungeons.iter().flat_map(|d| d.loot.iter().chain(&d.older_loot)).filter(|l| l.def == item::def_id(g)).count();
        assert_eq!(sources, 1, "{} drops in one dungeon", it.name());
    }
    // The ordinary one: unknown, read, known; the paper is gone and a second copy stays.
    let n = content.blueprints.iter().position(|b| !b.plan_only()).unwrap();
    let bp = &content.blueprints[n];
    let paper = item::plan(n as u8).unwrap();
    w.chars[id as usize].pack[3] = paper;
    w.chars[id as usize].pack[4] = paper;
    assert!(!bp.known(&w.legacy(id)));
    w.command(id, Command::UseItem { slot: 3 });
    w.step();
    assert!(bp.known(&w.legacy(id)) && w.chars[id as usize].pack[3] == 0);
    w.command(id, Command::UseItem { slot: 4 });
    w.step();
    assert_eq!(w.chars[id as usize].pack[4], paper, "a known blueprint's plan is kept, to trade");
    // The rare recipe: no number of kills teaches it.
    let r = content.blueprints.iter().position(|b| b.plan_only()).expect("a shipped rare recipe");
    let rare = &content.blueprints[r];
    let mut l = w.legacy(id);
    l.bosses.insert(rare.boss, 5000);
    w.restore_legacy(id, l);
    assert!(!rare.known(&w.legacy(id)));
    w.chars[id as usize].pack[5] = item::plan(r as u8).unwrap();
    w.command(id, Command::UseItem { slot: 5 });
    w.step();
    assert!(rare.known(&w.legacy(id)) && w.chars[id as usize].pack[5] == 0);
    // Saved, sent, merged; an older save reads as none read.
    let mine = w.legacy(id);
    assert_eq!(mine.plans.len(), 2);
    assert_eq!(Legacy::load(&mine.save()).plans, mine.plans);
    assert!(Legacy::load("1:2;;;;").plans.is_empty());
    let mut bytes = Vec::new();
    mine.encode(0x27, &mut bytes);
    assert_eq!(Legacy::decode(&bytes).unwrap().plans, mine.plans);
    let mut other = Legacy::default();
    other.merge(&mine);
    assert_eq!(other.plans, mine.plans);
    // And the forge takes the learned blueprint like one earned by kills.
    w.chars[id as usize].pos = ws::anvil(&w.terrain);
    let mut shop = w.workshop(id);
    shop.tiers[FORGE as usize] = bp.tier;
    w.restore_workshop(id, shop, 0);
    stock(&mut w, id, ESSENCE, bp.essence as u32);
    let c = &mut w.chars[id as usize];
    item::stack_id_into(&mut c.pack, item::base(item::ingot(bp.metal, 1)), bp.ingots as u32);
    c.pack[7] = item::def_gear(bp.component.unwrap());
    job(&mut w, id, ws::OP_BLUEPRINT, n as u8, 0);
    assert!(w.chars[id as usize].pack.contains(&item::def_gear(bp.def)), "forged from a plan's knowledge");
    w.audit().expect("ledger");
}

/// Feats (integration review 2, item 9): challenges and achievements read off the account's
/// record, and titles that are a name and nothing else.
#[test]
fn feats_are_read_off_the_record_and_a_title_is_worn_only_when_earned() {
    use lw_kernel::feat;
    use lw_kernel::legacy::Legacy;
    let (mut w, id) = world();
    let content = w.content.clone();
    let row = |fid: &str| content.feats.iter().position(|f| f.id == fid).unwrap_or_else(|| panic!("feat {fid}"));
    assert!(content.feats.len() >= 40 && content.feats.iter().filter(|f| !f.title.is_empty()).count() >= 25);
    // Every playable class has its own challenge and title; every dungeon counts for the tour.
    for &c in PLAYABLE.iter() {
        assert!(content.feats.iter().any(|f| f.kind == feat::CLASS_RANK && f.of == c as u16 && !f.title.is_empty()), "{}", class(c).name);
    }
    // (A world event boss's own dungeon opens only when that boss falls, some once a year:
    // any of them counts, but the tour does not wait for them.)
    assert_eq!(content.feats[row("every-dungeon")].count as usize, content.dungeons.iter().filter(|d| !d.event).count(), "the tour is every dungeon: raise it when one is added");
    // A fresh record has done nothing, and no title can be worn.
    let fresh = Legacy::default();
    assert!(content.feats.iter().all(|f| !f.done(&fresh) && f.progress(&fresh) == 0));
    let slayer = row("bosses-1000") as u8 + 1;
    w.wear_title(id, slayer);
    assert_eq!(w.title_of(id), 0, "not earned, not worn");
    // Kills count toward it, and no further than its number.
    let boss = content.monsters.iter().position(|m| m.boss).unwrap() as u16;
    let mut l = Legacy::default();
    l.bosses.insert(boss, 999);
    assert_eq!((content.feats[row("bosses-1000")].progress(&l), content.feats[row("bosses-100")].done(&l)), (999, true));
    l.bosses.insert(boss, 5000);
    assert_eq!(content.feats[row("bosses-1000")].progress(&l), 1000);
    // Mastery: one class at rank 5 is its own title and one of the five a Grandmaster needs.
    l.mastery[KNIGHT as usize] = lw_kernel::legacy::MASTERY_RANKS[4];
    assert!(content.feats[row("master-knight")].done(&l) && content.feats[row("rank5-1")].done(&l));
    assert_eq!(content.feats[row("rank5-5")].progress(&l), 1);
    assert!(!content.feats[row("master-paladin")].done(&l));
    w.restore_legacy(id, l);
    // Earned: worn, changed, taken off; a row without a title is refused.
    w.wear_title(id, slayer);
    assert_eq!((w.title_of(id), feat::title(&content.feats, w.title_of(id))), (slayer, Some("Slayer")));
    w.wear_title(id, row("bosses-100") as u8 + 1);
    w.wear_title(id, row("master-paladin") as u8 + 1);
    w.wear_title(id, 251);
    assert_eq!(w.title_of(id), slayer);
    // Saved and sent with the record; an older save wears none.
    let mine = w.legacy(id);
    assert_eq!(Legacy::load(&mine.save()).title, slayer);
    assert_eq!(Legacy::load("1:2;;;;;").title, 0);
    let mut bytes = Vec::new();
    mine.encode(0x27, &mut bytes);
    assert_eq!(Legacy::decode(&bytes).unwrap().title, slayer);
    w.wear_title(id, 0);
    assert_eq!(w.title_of(id), 0);
    // A title changes no number of the character.
    let before = w.chars[id as usize].stats;
    w.wear_title(id, slayer);
    w.step();
    assert_eq!(w.chars[id as usize].stats, before);
}

/// Testing tools (Austin, 2026-12-14): the admin's free shop gives any design there is, and
/// god mode keeps a character whole.
#[test]
fn the_free_shop_gives_every_design_and_god_mode_takes_no_harm() {
    let (mut w, id) = world();
    // Every design the game can make can be given (coins aside), one after another.
    let mut given = 0;
    for def in item::all_defs() {
        let it = item::item(item::def_gear(def)).unwrap();
        w.chars[id as usize].pack = [0; item::PACK_SLOTS];
        let r = w.admin_give(id, def, 50);
        if it.slot == item::COIN {
            assert!(r.is_err());
            continue;
        }
        assert!(r.is_ok(), "{}: {r:?}", it.name());
        let pack = w.chars[id as usize].pack;
        assert!(pack.iter().any(|&g| g != 0 && item::item(g).is_some_and(|p| p.slot == it.slot)), "{} is in the pack", it.name());
        if matches!(it.slot, item::RESOURCE | item::FOOD) {
            assert_eq!(item::id_total(&pack, it.id), 50, "{} comes as a stack", it.name());
        }
        given += 1;
    }
    assert!(given > 700);
    w.audit().expect("materials went through the ledger");
    // A full pack says so.
    w.chars[id as usize].pack = [item::weapon(KNIGHT, 1); item::PACK_SLOTS];
    assert!(w.admin_give(id, item::def_id(item::weapon(KNIGHT, 2)), 1).is_err());
    // God mode: a wound that would kill does nothing, and mana stays full.
    for _ in 0..70 {
        w.step();
    }
    w.chars[id as usize].god = true;
    w.step();
    let full = w.chars[id as usize].max_hp();
    w.wound(id, 100_000);
    w.step();
    assert!(w.chars[id as usize].alive() && w.chars[id as usize].hp == full);
    w.chars[id as usize].god = false;
    for _ in 0..10 {
        w.step();
    }
    w.wound(id, 100_000);
    w.step();
    assert!(!w.chars[id as usize].alive(), "and without it the same wound kills");
}

/// The Potion of Recall (Austin, 2026-12-14): back to where you last were, also after dying.
#[test]
fn a_potion_of_recall_leads_back_to_where_you_died_or_left_from() {
    let (mut w, id) = world();
    let potion = item::def_gear(w.content.items.by_key("potion-potion-of-recall").expect("the registry row").def);
    assert_eq!(item::item(potion).unwrap().slot, item::RECALL);
    assert!(lw_kernel::town::shop_cost(potion, &w.content.dungeons) == Some(lw_kernel::town::SHOP_RECALL_PRICE) && lw_kernel::town::shop_catalogue(&w.content.dungeons).contains(&potion));
    let town = w.chars[id as usize].pos;
    // Nowhere to go back to yet: the potion is kept.
    w.chars[id as usize].pack[0] = potion;
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert!(w.chars[id as usize].pack[0] == potion && !w.can_recall(id));
    // Out in the realm, then home by the recall key: the potion leads back to that spot.
    let out = lw_kernel::fx::V2::new(w.terrain.realm().x - lw_kernel::fx::tiles(8), w.terrain.realm().y);
    w.chars[id as usize].pos = out;
    w.step();
    w.command(id, Command::Recall);
    w.step();
    assert!(w.in_town(w.chars[id as usize].pos) && w.can_recall(id));
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!((w.chars[id as usize].pos, w.chars[id as usize].pack[0]), (out, 0), "back, and the potion is gone");
    assert!(!w.can_recall(id), "one trip a potion");
    // Dying there: the gear is destroyed (Austin 2026-12-14), and a potion still leads back.
    for _ in 0..70 {
        w.step();
    }
    let sword = w.chars[id as usize].equip[0];
    w.wound(id, 100_000);
    for _ in 0..400 {
        w.step();
        if w.chars[id as usize].alive() {
            break;
        }
    }
    assert!(w.chars[id as usize].alive() && w.in_town(w.chars[id as usize].pos));
    assert_eq!(w.chars[id as usize].recall_to, out);
    w.chars[id as usize].pack[0] = potion;
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!(w.chars[id as usize].pos, out);
    assert!(!w.bags.iter().any(|b| b.items.contains(&sword)), "what it wore was destroyed, not dropped");
    // It does nothing outside Pocket Dim.
    w.chars[id as usize].pack[0] = potion;
    (w.chars[id as usize].recall_to, w.chars[id as usize].recall_tag) = (out, w.place_tag(out));
    w.command(id, Command::UseItem { slot: 0 });
    w.step();
    assert_eq!(w.chars[id as usize].pack[0], potion);
    let _ = town;
}

/// Austin's directive of 2026-12-14: a softcore death keeps what is worn and the character's
/// progress, and destroys everything else carried, for good. A permadeath character may
/// convert to softcore once; nothing converts back. Rewards are scaled per mode and category
/// by knobs, each thing once.
#[test]
fn softcore_keeps_what_is_worn_destroys_the_pack_and_is_paid_by_category() {
    use lw_kernel::tune as tn;
    let (mut w, id) = world();
    let out = lw_kernel::fx::V2::new(w.terrain.realm().x - lw_kernel::fx::tiles(8), w.terrain.realm().y);
    assert!(w.permadeath(id), "a character is permadeath unless it chose otherwise");
    // The conversion: by the Fatekeeper in Pocket Dim, one way.
    let at = w.chars[id as usize].pos;
    w.chars[id as usize].pos = lw_kernel::town::station_at(w.terrain.lobby(), lw_kernel::town::INSURANCE);
    assert!(w.switch_mode(id).is_ok() && w.chars[id as usize].soft && w.chars[id as usize].converted && !w.permadeath(id) && w.mode_swapped(id));
    assert!(w.switch_mode(id).is_err() && w.chars[id as usize].soft, "no way back");
    w.chars[id as usize].pos = at;
    // A softcore death with a full mix in the pack: gear, a plan, ore, coins, and potions in
    // the quick slots.
    w.grant_maturity(id, 12, 3);
    let worn = w.chars[id as usize].equip;
    w.chars[id as usize].pack = [0; item::PACK_SLOTS];
    for def in [item::def_id(item::weapon(KNIGHT, 2)), item::def_id(item::armor(KNIGHT, 2)), item::def_id(item::plan(0).unwrap())] {
        w.admin_give(id, def, 1).unwrap();
    }
    let given = w.chars[id as usize].give_stock(lw_kernel::config::ORE, 7);
    w.ledger.minted[lw_kernel::config::ORE] += given as u64;
    assert_eq!(w.chars[id as usize].carry_coins(40_000), 0);
    w.ledger.gold_minted += 40_000;
    let (bank, vault) = (w.chars[id as usize].bank, w.vaults[id as usize].clone());
    w.chars[id as usize].pos = out;
    for _ in 0..70 {
        w.step();
    }
    assert!(w.chars[id as usize].pack.iter().filter(|&&g| g != 0).count() >= 5);
    w.audit().unwrap();
    let (fallen, bags, lost) = (w.fallen.len(), w.bags.len(), w.lost_to_death);
    w.wound(id, 100_000);
    w.step();
    assert!(!w.chars[id as usize].alive());
    assert_eq!(w.chars[id as usize].pack, [0; item::PACK_SLOTS], "the whole pack is gone in the step of the death");
    assert_eq!(w.bags.len(), bags, "and none of it lies on the ground for anyone");
    for _ in 0..400 {
        w.step();
        if w.chars[id as usize].alive() {
            break;
        }
    }
    let c = &w.chars[id as usize];
    assert!(c.alive() && w.in_town(c.pos), "back in the safe zone");
    assert_eq!((c.level, c.equip, c.pack, c.pack_coins()), (12, worn, [0; item::PACK_SLOTS], 0));
    assert!(c.quick.iter().all(|q| q.1 == 0), "quick-slot potions are carried things too");
    assert_eq!((c.bank, &w.vaults[id as usize]), (bank, &vault), "the bank is untouched");
    assert_eq!(w.fallen.len(), fallen, "no Graveyard entry");
    assert!(w.lost_to_death >= lost + 5, "counted as destroyed by death");
    w.audit().expect("the ore, potions and coins left the books");
    w.check_instances().expect("the destroyed gear's ids are retired, none twice");

    // The multipliers: defaults, categories, and one thing scaled once.
    let t = w.tune;
    for cat in 0..tn::MODE_FIELDS {
        assert_eq!(t.mode_pct(false, cat), 100, "permadeath is the measure");
    }
    assert_eq!((t.mode_pct(true, tn::M_XP), t.mode_pct(true, tn::M_RARE), t.mode_pct(true, tn::M_UT), t.mode_pct(true, tn::M_SET)), (50, 25, 25, 25));
    assert_eq!((t.mode_pct(true, tn::M_GEAR), t.mode_pct(true, tn::M_GATHER), t.mode_pct(true, tn::M_QUEST), t.mode_pct(true, tn::M_GOLD)), (100, 100, 100, 100), "what is not rare follows All rewards");
    use lw_kernel::world::loot_category as cat;
    let key = |k: &str| item::def_gear(item::all_defs().into_iter().find(|&d| item::def_key(d).as_deref() == Some(k)).unwrap_or_else(|| panic!("no item {k}")));
    assert_eq!(cat(item::weapon(KNIGHT, 5), false), Some(tn::M_GEAR));
    assert_eq!(cat(item::weapon_in(item::SWORD, 8), false), Some(tn::M_RARE));
    assert_eq!(cat(key("staff-event-horizon"), false), Some(tn::M_UT));
    assert_eq!(cat(key("ring-riftwalker"), false), Some(tn::M_SET));
    assert_eq!(cat(item::weapon(KNIGHT, 5), true), Some(tn::M_EVENT), "an event boss's gear is an event reward, whatever it is");
    assert_eq!(cat(item::plan(0).unwrap(), false), Some(tn::M_PLAN));
    assert_eq!(cat(item::elixir(0), false), Some(tn::M_ELIXIR));
    assert_eq!(cat(item::consumable(0), false), None, "potions are never scaled");
    // Measured: the same 300 kills in each mode, at the defaults and with ordinary gear cut.
    let count = |soft: bool, gear_pct: i32| {
        let (mut w, id) = world();
        let mut t = w.tune;
        t.set(tn::MODE_BASE + tn::MODE_FIELDS + tn::M_GEAR, gear_pct);
        w.set_tune(t);
        w.chars[id as usize].soft = soft;
        w.chars[id as usize].pos = out;
        let (mut found, xp0) = (0usize, w.chars[id as usize].xp);
        for _ in 0..300u32 {
            let m = w.spawn_monster(0, 6, lw_kernel::fx::V2::new(out.x + lw_kernel::fx::tiles(1), out.y));
            w.monsters[m as usize].stun_until = u32::MAX;
            w.chars[id as usize].pack = [0; item::PACK_SLOTS];
            w.strike(m, id, 1_000_000);
            w.step();
            found += w.bags.iter().map(|b| b.items.iter().filter(|&&g| g != 0 && item::item(g).is_some_and(|i| i.slot <= item::RING)).count()).sum::<usize>();
            w.bags.clear();
            w.chars[id as usize].hp = w.chars[id as usize].max_hp();
        }
        (found, w.chars[id as usize].xp - xp0 + w.chars[id as usize].level as u32 * 1_000_000)
    };
    let (hard, soft, cut) = (count(false, -5), count(true, -5), count(true, 25));
    println!("300 kills of a tier 6 enemy: permadeath {} ordinary gear drops, softcore {} at the defaults, {} with ordinary gear set to 25%", hard.0, soft.0, cut.0);
    assert!(hard.0 >= 15 && soft.0 == hard.0, "ordinary gear is not rare loot: {hard:?} {soft:?}");
    assert!(cut.0 * 2 < hard.0 && cut.0 > 0, "the knob cuts it: {cut:?}");
    assert!(soft.1 < hard.1, "half the experience");
}

/// Live bug, 2026-12-15: a Potion of Recall could not be put in a quick slot. It sits in one
/// like any consumable (its own kind, `item::RECALL_KIND`), is used from it with the same
/// effect as from the pack (only in Pocket Dim, and kept when there is nowhere to go back
/// to), comes back out as the same potion, and survives a save.
#[test]
fn a_potion_of_recall_sits_in_a_quick_slot() {
    let (mut w, id) = world();
    let potion = item::def_gear(w.content.items.by_key("potion-potion-of-recall").expect("the registry row").def);
    assert_eq!(item::consumable(item::RECALL_KIND), potion, "the quick slot's kind is that potion");
    assert_eq!(item::quick_kind_of(potion), Some(item::RECALL_KIND));
    assert_eq!(w.chars[id as usize].quick[2], (0, 0), "the third quick slot starts empty");
    for k in 0..2 {
        w.chars[id as usize].pack[k] = potion;
        w.command(id, Command::MoveItem { from: item::AT_PACK + k as u8, to: item::AT_QUICK + 2 });
        w.step();
    }
    assert_eq!(w.chars[id as usize].quick[2], (item::RECALL_KIND, 2), "two potions on the slot");
    assert_eq!(&w.chars[id as usize].pack[..2], &[0, 0]);
    // A health potion does not join it.
    w.chars[id as usize].pack[0] = item::consumable(0);
    w.command(id, Command::MoveItem { from: item::AT_PACK, to: item::AT_QUICK + 2 });
    w.step();
    assert_eq!((w.chars[id as usize].quick[2], w.chars[id as usize].pack[0]), ((item::RECALL_KIND, 2), item::consumable(0)));
    w.chars[id as usize].pack[0] = 0;
    // Nowhere to go back to: kept.
    w.command(id, Command::UseQuick(2));
    w.step();
    assert_eq!(w.chars[id as usize].quick[2], (item::RECALL_KIND, 2));
    // Out in the realm, home by the recall key, then the quick slot: back there, one used.
    let out = lw_kernel::fx::V2::new(w.terrain.realm().x - lw_kernel::fx::tiles(8), w.terrain.realm().y);
    w.chars[id as usize].pos = out;
    w.step();
    w.command(id, Command::Recall);
    w.step();
    assert!(w.in_town(w.chars[id as usize].pos) && w.can_recall(id));
    w.command(id, Command::UseQuick(2));
    w.step();
    assert_eq!((w.chars[id as usize].pos, w.chars[id as usize].quick[2]), (out, (item::RECALL_KIND, 1)), "back, one potion used");
    // Out in the realm it does nothing (it works only in Pocket Dim).
    (w.chars[id as usize].recall_to, w.chars[id as usize].recall_tag) = (out, w.place_tag(out));
    w.command(id, Command::UseQuick(2));
    w.step();
    assert_eq!(w.chars[id as usize].quick[2], (item::RECALL_KIND, 1));
    // A save keeps it.
    let c = w.chars[id as usize];
    w.restore_character(id, c.level, c.xp, c.purse(), c.bank, c.inv, c.equip, c.pack, c.quick);
    assert_eq!(w.chars[id as usize].quick[2], (item::RECALL_KIND, 1), "kept across a save");
    // Off the slot: the same potion, in the pack.
    w.command(id, Command::MoveItem { from: item::AT_QUICK + 2, to: item::AT_PACK + 3 });
    w.step();
    assert_eq!((w.chars[id as usize].quick[2].1, w.chars[id as usize].pack[3]), (0, potion));
}

/// QA-02: a refused station job says why (`World::trade_refused`), and changes nothing.
#[test]
fn a_refused_station_job_says_why() {
    use lw_kernel::town;
    let (mut w, id) = world();
    let i = id as usize;
    let why = |w: &World| w.trade_refused[i].0;
    // Away from every station.
    job(&mut w, id, ws::OP_UPGRADE, FORGE, 0);
    assert_eq!(why(&w), town::REFUSE_NOT_HERE);
    // At the forge with nothing: the first thing short is named.
    w.chars[i].pos = ws::spot(&w.terrain, FORGE);
    job(&mut w, id, ws::OP_UPGRADE, FORGE, 0);
    assert_eq!(why(&w), town::short_material(ORE));
    assert_eq!(town::refusal_text(why(&w)), "Not enough Iron Ore");
    assert_eq!(w.workshop(id).upgrading, None, "nothing changed");
    // Upgrading: the forge is busy.
    stock(&mut w, id, ORE, 400);
    stock(&mut w, id, ESSENCE, 200);
    job(&mut w, id, ws::OP_UPGRADE, FORGE, 0);
    assert_eq!(w.workshop(id).upgrading, Some(FORGE));
    let seq = w.trade_refused[i].1;
    job(&mut w, id, ws::OP_SMELT, 0, 1);
    assert_eq!(w.trade_refused[i], (town::REFUSE_BUSY, seq.wrapping_add(1)), "each refusal counts");
    assert_eq!(town::refusal_text(town::REFUSE_BUSY), "Station busy");
    // Smelting copper with no copper ore names the ore.
    w.chars[i].pos = ws::spot(&w.terrain, BENCH);
    job(&mut w, id, ws::OP_SMELT, 0, 1);
    assert_eq!(why(&w), town::REFUSE_NOT_HERE, "smelting is the forge's");
    // A workbench piece with a full pack.
    stock(&mut w, id, lw_kernel::config::HERB, 400);
    let saved = w.chars[i].pack;
    for g in w.chars[i].pack.iter_mut().filter(|g| **g == 0) {
        *g = item::weapon(KNIGHT, 1);
    }
    job(&mut w, id, ws::OP_CRAFT, 0, 0);
    assert_eq!(why(&w), town::REFUSE_PACK_FULL);
    w.chars[i].pack = saved;
    w.audit().expect("refusals move nothing");
}

#[test]
fn refusal_words_are_short_and_name_the_thing() {
    use lw_kernel::town;
    assert_eq!(town::refusal_text(town::short_resource(item::RES_INGOT + 1)), "Not enough Iron Ingots");
    assert_eq!(town::refusal_text(town::short_resource(item::RES_COAL)), "Not enough Coal");
    assert_eq!(town::refusal_text(town::short_resource(item::RES_CATALYST)), "Not enough Divine Catalysts");
    assert_eq!(town::refusal_text(town::short_material(0)), "Not enough Ditch Weed");
    for why in 1..=255u8 {
        let t = town::refusal_text(why);
        assert!(!t.is_empty() && t.len() <= 40 && t.split(' ').count() <= 6, "{why}: {t}");
    }
    // A code this build does not know still gets an answer.
    assert_eq!(town::refusal_text(63), "That did not go through");
}
