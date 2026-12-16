//! The experimental egg configuration and the egg and pet lifecycle telemetry (Austin's
//! directive of 2026-12-15 §3; Register 3 S46).
//!
//! Fast tests: the live rules are unchanged by the new code paths, Formula C in the kernel is
//! the model the investigation proposed (S41), it goes by encounter danger in the real kill
//! path, the incubator and hatching-up options do what they say and are off by default, and
//! every egg and pet is counted on the right row (permadeath, softcore, resident, tester,
//! admin) with the egg books balancing (`World::pet_audit`).
//!
//! The `#[ignore]` runs are the measurements in docs/pet-economy-investigation.md §11. Each
//! prints its tables and writes CSVs to `LOTL_BENCH_OUT` (default `target/pet-config`):
//!
//! ```text
//! cargo test --release -p lw-kernel --test pet_config -- --nocapture                       # fast tests + exact tables
//! cargo test --release -p lw-kernel --test pet_config egg_tables_exact -- --ignored --nocapture
//! cargo test --release -p lw-kernel --test pet_config kill_path_measured -- --ignored --nocapture
//! cargo test --release -p lw-kernel --test pet_config hatching_up_measured -- --ignored --nocapture
//! cargo test --release -p lw-kernel --test pet_config residents_and_players_measured -- --ignored --nocapture
//! ```

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item;
use lw_kernel::pet::{self, Book, Egg, EggConfig, EggFormula, HatchUp, Pet, Skill, EGG_LIVE, FORAGER, RARITIES};
use lw_kernel::rng::{below, mix};
use lw_kernel::status;
use lw_kernel::town;
use lw_kernel::world::pet_econ::{self, ByRarity, ADMIN, PERMADEATH, RESIDENT, SOFTCORE, TESTER, WHO, WHO_NAMES};
use lw_kernel::world::pets::*;
use lw_kernel::world::{Command, Kind, World};
use std::sync::Arc;

const DANGERS: u8 = 20;
const NAMES: [&str; RARITIES] = pet::RARITY_NAMES;
const C: EggConfig = EggConfig { formula: EggFormula::C, ..EGG_LIVE };

// ---- Output ----------------------------------------------------------------------------------

fn out_dir() -> std::path::PathBuf {
    let dir = std::env::var("LOTL_BENCH_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pet-config"));
    std::fs::create_dir_all(&dir).expect("create the output folder");
    dir
}

fn write_csv(name: &str, header: &str, rows: &[String]) {
    let path = out_dir().join(name);
    let mut s = String::from(header);
    s.push('\n');
    for r in rows {
        s.push_str(r);
        s.push('\n');
    }
    std::fs::write(&path, s).expect("write a CSV");
    println!("wrote {} ({} rows)", path.display(), rows.len());
}

fn r5(a: &[u64; RARITIES]) -> String {
    a.iter().map(|x| x.to_string()).collect::<Vec<_>>().join("/")
}

// ---- Exact tables ----------------------------------------------------------------------------------

/// A roll whose `below(r, n)` is `u` (the high word is the least that lands on `u`).
fn roll_for(u: u32, n: u32) -> u64 {
    let high = ((u as u64) << 32).div_ceil(n as u64);
    high << 32
}

/// The live egg rarity odds at `tier` per 10,000 eggs, from the game's own `found_rarity` on
/// every value of its 0-999 roll (times ten).
fn live_quality(tier: u8, boss: bool) -> [u32; RARITIES] {
    let mut n = [0; RARITIES];
    for u in 0..1000 {
        n[pet::found_rarity(tier, boss, roll_for(u, 1000)) as usize] += 10;
    }
    n
}

/// Egg chance per 10,000 kills and rarity shares per 10,000 eggs, for a kill of `tier` at
/// `danger`, under a configuration.
fn table(cfg: EggConfig, tier: u8, danger: u8, boss: bool) -> (u32, [u32; RARITIES]) {
    match cfg.formula {
        EggFormula::Live => (pet::egg_chance(tier, boss), live_quality(tier, boss)),
        EggFormula::C => (pet::c_egg_chance(danger, boss), pet::c_quality(danger, boss)),
        EggFormula::D => (pet::c_egg_chance(danger, boss), pet::d_quality(danger, boss).map(|p| p / 100)),
    }
}

/// Divine pets per Divine egg and per Legendary egg under a hatching-up rule (exact: one roll
/// in twelve hatches up).
fn divine_pets_per_egg(up: HatchUp) -> (f64, f64) {
    match up {
        HatchUp::Live => (1.0, 1.0 / 12.0),
        HatchUp::NoDivine | HatchUp::Off => (1.0, 0.0),
    }
}

/// The best Forager there is (Divine, level 10, quality 100): +239%.
fn best_forager() -> Pet {
    Pet { species: 79, rarity: 4, level: pet::MAX_LEVEL, skills: [Skill { kind: FORAGER, quality: 100 }, Skill::default(), Skill::default()] }
}

fn forager_pct(p: &Pet) -> u32 {
    pet::percent(p.power(FORAGER)) as u32
}

#[test]
fn the_live_configuration_rolls_exactly_as_before() {
    assert_eq!(EggConfig::default(), EGG_LIVE);
    assert!(EGG_LIVE.is_live() && (0..5).all(|r| EGG_LIVE.sells(r)) && !EGG_LIVE.sells(5));
    // The live roll is today's expression, for every tier, boss or not, and Forager bonus;
    // danger plays no part in it.
    for s in 0..60_000u64 {
        let r = mix(s ^ 0x46);
        let tier = 1 + below(r, 20) as u8;
        let boss = s % 7 == 0;
        let forager = [0u32, 40, 84, 239][(s % 4) as usize];
        let old = (below(r, 10_000) < pet::egg_chance(tier, boss) * (100 + forager) / 100).then(|| pet::found_rarity(tier, boss, mix(r)));
        for danger in [tier, 20] {
            assert_eq!(EGG_LIVE.kill_egg(tier, danger, boss, forager, r), old);
        }
    }
    // Hatching: the live rule is today's `(egg + (1 in 12)).min(Divine)`, and `hatch` is
    // `hatch_with(.., Live)`.
    for s in 0..20_000u64 {
        let r = mix(s ^ 0x4A7C);
        let egg = (s % 5) as u8;
        assert_eq!(pet::hatched_rarity(egg, r, HatchUp::Live), (egg + (below(r, 12) == 0) as u8).min(4));
        let e = Egg { rarity: egg, look: 0 };
        assert_eq!(pet::hatch(e, r), pet::hatch_with(e, r, HatchUp::Live));
    }
    let content = Arc::new(Content::shipped());
    let w = World::new(WorldConfig::for_seats(1, 4), content);
    assert!(w.egg_cfg.is_live(), "a world runs the live egg rules unless told otherwise");
}

/// Formula C in the kernel is the model of the investigation (S41 §8, its table C), row for
/// row, and keeps its promises: Divine at most 1.74% of ordinary eggs and 2.86% of a boss's,
/// possible at every danger, Common never rising and Divine never falling with danger, the
/// chance growing to danger 10 and flat after.
#[test]
fn formula_c_is_the_proposed_model() {
    // Rows written out in docs/pet-economy-investigation.md §8 (C).
    assert_eq!(pet::c_quality(1, false), [7165, 2148, 573, 107, 7]);
    assert_eq!(pet::c_quality(10, false), [5089, 3050, 1431, 393, 37]);
    assert_eq!(pet::c_quality(20, false), [2513, 3251, 2859, 1203, 174]);
    assert_eq!(pet::c_quality(1, true), [6325, 2580, 884, 196, 15]);
    assert_eq!(pet::c_quality(20, true), [1692, 2977, 3366, 1679, 286]);
    assert_eq!((pet::c_egg_chance(1, false), pet::c_egg_chance(10, false), pet::c_egg_chance(20, false), pet::c_egg_chance(20, true)), (70, 340, 340, 2500));
    for d in 1..=DANGERS {
        let (q, qb) = (pet::c_quality(d, false), pet::c_quality(d, true));
        assert_eq!(q.iter().sum::<u32>(), 10_000);
        assert_eq!(qb.iter().sum::<u32>(), 10_000);
        assert!(q[4] >= 7 && q[4] <= 174 && qb[4] <= 286, "danger {d}");
        if d > 1 {
            let (p, pb) = (pet::c_quality(d - 1, false), pet::c_quality(d - 1, true));
            assert!(q[0] <= p[0] && q[4] >= p[4] && qb[4] >= pb[4], "danger {d}");
            assert!(pet::c_egg_chance(d, false) >= pet::c_egg_chance(d - 1, false));
        }
        // A boss's row is the ordinary row four dangers up (16 and below).
        if d <= 16 {
            assert_eq!(qb, pet::c_quality(d + 4, false));
        }
    }
    // Danger outside 1-20 is held to it.
    assert_eq!(pet::c_quality(0, false), pet::c_quality(1, false));
    assert_eq!(pet::c_quality(30, false), pet::c_quality(20, false));
    // The roll matches the table (400,000 seeded draws a row).
    for (d, boss) in [(1u8, false), (10, false), (20, false), (20, true)] {
        let mut got = [0u64; RARITIES];
        let n = 400_000u64;
        for s in 0..n {
            got[pet::c_found_rarity(d, boss, mix(s ^ (d as u64) << 32 ^ (boss as u64) << 40)) as usize] += 1;
        }
        let q = pet::c_quality(d, boss);
        for r in 0..RARITIES {
            let p = q[r] as f64 / 10_000.0;
            let sd = (p * (1.0 - p) * n as f64).sqrt().max(1.0);
            assert!((got[r] as f64 - p * n as f64).abs() < 5.0 * sd, "C d{d} boss {boss} {}: {} of {n}", NAMES[r], got[r]);
        }
    }
}

// ---- The real kill path ------------------------------------------------------------------------

fn enemy(content: &Content, id: &str) -> u16 {
    content.monsters.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("enemy {id}")) as u16
}

fn hunter(content: &Arc<Content>, seed: u64, cfg: EggConfig, forager: Option<Pet>, soft: bool) -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.egg_cfg = cfg;
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, seed, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].soft = soft;
    w.chars[id as usize].pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    if let Some(p) = forager {
        w.restore_pets(id, Book { pets: vec![p], active: Some(0), ..Book::default() }, 0);
    }
    (w, id)
}

/// Kill `kind` once with one blow from `who`, the monster at `tier` with encounter `danger`
/// (a realm monster has danger = tier; a dungeon's has its dungeon's danger). Returns the
/// rarity of the egg that landed in `who`'s bag. The bag is emptied after (outside the egg
/// books: a measurement, not play).
fn kill_for_egg(w: &mut World, who: u32, kind: u16, tier: u8, danger: u8) -> Option<u8> {
    let at = w.chars[who as usize].pos;
    let m = w.spawn_monster(kind, tier, V2::new(at.x + ONE, at.y));
    w.monsters[m as usize].danger = danger;
    (w.monsters[m as usize].hp, w.monsters[m as usize].shield) = (1, 0);
    w.monsters[m as usize].status = [0; status::COUNT];
    w.monsters[m as usize].stun_until = u32::MAX;
    w.bags.clear();
    w.strike(m, who, i32::MAX / 4);
    assert!(w.monsters[m as usize].hp <= 0, "the blow kills");
    let egg = w.bags.iter().filter(|b| b.owner == who).flat_map(|b| b.items).find_map(|g| item::item(g).and_then(|it| it.egg_rarity()));
    w.bags.clear();
    egg
}

/// Formula C goes by the encounter's danger: a tier 10 monster in a danger 20 dungeon finds
/// danger 20 eggs under C, and tier 10 eggs under the live formula (no Divine-only tier 20).
#[test]
fn formula_c_goes_by_danger_in_the_kill_path() {
    let content = Arc::new(Content::shipped());
    let grizzly = enemy(&content, "old-grizzly");
    let kills = 16_000;
    for (cfg, expect) in [(C, pet::c_quality(20, true)), (EGG_LIVE, live_quality(10, true))] {
        let (mut w, id) = hunter(&content, 46, cfg, None, false);
        let mut n = [0u64; RARITIES];
        for _ in 0..kills {
            if let Some(r) = kill_for_egg(&mut w, id, grizzly, 10, 20) {
                n[r as usize] += 1;
            }
        }
        let eggs: u64 = n.iter().sum();
        let p = 0.25;
        assert!((eggs as f64 - p * kills as f64).abs() < 5.0 * (p * (1.0 - p) * kills as f64).sqrt(), "{eggs} eggs");
        for r in 0..RARITIES {
            let q = expect[r] as f64 / 10_000.0;
            let sd = (q * (1.0 - q) * eggs as f64).sqrt().max(1.0);
            assert!((n[r] as f64 - q * eggs as f64).abs() < 5.0 * sd, "{:?} {}: {} of {eggs}", cfg.formula, NAMES[r], n[r]);
        }
        // Every egg made is on the killer's row (a permadeath player), none on a resident's.
        let row = w.pet_econ.by[PERMADEATH];
        assert_eq!(row.boss, n, "telemetry counts the eggs that dropped");
        assert_eq!(w.pet_econ.by[RESIDENT].made(), [0; RARITIES]);
    }
}

// ---- Incubator and hatching options ---------------------------------------------------------------

fn sitter_world(cfg: EggConfig) -> (World, u32) {
    let content = Arc::new(Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(5, 16), content);
    w.egg_cfg = cfg;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].bank += 20_000_000;
    w.ledger.gold_minted += 20_000_000;
    w.chars[id as usize].pos = pet::incubator(&w.terrain);
    (w, id)
}

#[test]
fn the_incubator_option_keeps_legendary_and_divine_off_the_shelf() {
    for (cfg, sells_top) in [(EGG_LIVE, true), (EggConfig { incubator_top: 2, ..EGG_LIVE }, false)] {
        let (mut w, id) = sitter_world(cfg);
        let before = w.money_supply();
        for r in 0..RARITIES as u8 {
            w.command(id, Command::Pet { op: PET_BUY, arg: r });
            w.step();
        }
        let got: Vec<u8> = w.pet_book(id).unwrap().eggs.iter().map(|e| e.rarity).collect();
        let want: Vec<u8> = if sells_top { vec![0, 1, 2, 3, 4] } else { vec![0, 1, 2] };
        assert_eq!(got, want);
        let spent: i64 = want.iter().map(|&r| pet::EGG_PRICE[r as usize]).sum();
        assert_eq!(before - w.money_supply(), spent, "only what was sold is paid (and burned)");
        let row = w.pet_econ.by[PERMADEATH];
        assert_eq!((row.incubator.iter().sum::<u64>(), row.incubator_gold), (want.len() as u64, spent));
        w.audit().unwrap();
        w.pet_audit().unwrap();
    }
}

#[test]
fn the_hatching_up_option_caps_or_stops_it() {
    let n = 240_000u64;
    for (up, legendary_to_divine, rare_up) in [(HatchUp::Live, true, true), (HatchUp::NoDivine, false, true), (HatchUp::Off, false, false)] {
        let (mut l, mut rr) = (0u64, 0u64);
        for s in 0..n {
            let r = mix(s ^ 0x4A7);
            l += (pet::hatched_rarity(3, r, up) == 4) as u64;
            rr += (pet::hatched_rarity(2, r, up) == 3) as u64;
            assert_eq!(pet::hatched_rarity(4, r, up), 4, "Divine stays Divine");
        }
        let twelfth = n as f64 / 12.0;
        let near = |x: u64| (x as f64 - twelfth).abs() < 5.0 * (twelfth * 11.0 / 12.0).sqrt();
        assert_eq!(near(l), legendary_to_divine, "{up:?}: {l}");
        assert_eq!(if rare_up { near(rr) } else { rr == 0 }, true, "{up:?}: {rr}");
        if !legendary_to_divine {
            assert_eq!(l, 0);
        }
    }
    // In the world: an incubated Legendary egg under `Off` always hatches Legendary.
    let (mut w, id) = sitter_world(EggConfig { hatch_up: HatchUp::Off, ..EGG_LIVE });
    for k in 0..24 {
        w.restore_pets(id, Book { eggs: vec![Egg { rarity: 3, look: 0 }], ..Book::default() }, 0);
        w.command(id, Command::Pet { op: PET_INCUBATE, arg: 0 });
        for _ in 0..secs(pet::HATCH_SECS) + 3 {
            w.step();
        }
        let b = w.pet_book(id).unwrap();
        assert_eq!((b.pets.len(), b.pets[0].rarity), (1, 3), "hatch {k}");
    }
    assert_eq!(w.pet_econ.by[PERMADEATH].hatched_up, [0; RARITIES]);
    w.pet_audit().unwrap();
}

// ---- Telemetry ---------------------------------------------------------------------------------

/// The whole life of eggs and pets on the right rows: bought, found, listed, sold, bought on
/// the Market, traded hand to hand, hatched, levelled, rerolled, released, lost to a death,
/// destroyed with an expired bag, granted by an admin, and carried off to another world. The
/// egg books balance at every step.
#[test]
fn egg_and_pet_lifecycle_is_counted_by_who() {
    let (mut w, a) = sitter_world(EGG_LIVE);
    let b = w.add_character(Kind::Visitor, 22, lw_kernel::class::KNIGHT);
    w.set_online(b, true);
    w.chars[b as usize].soft = true;
    w.chars[b as usize].bank += 20_000_000;
    w.ledger.gold_minted += 20_000_000;
    w.chars[b as usize].pos = pet::incubator(&w.terrain);
    let check = |w: &World| {
        w.audit().unwrap();
        w.pet_audit().unwrap();
    };

    // Bought at the incubator: a Rare and two Uncommon.
    for r in [2u8, 1, 1] {
        w.command(a, Command::Pet { op: PET_BUY, arg: r });
        w.step();
    }
    check(&w);
    let row = w.pet_econ.by[PERMADEATH];
    assert_eq!((row.incubator, row.incubator_gold), ([0, 2, 1, 0, 0], 600_000));

    // Hatch the Rare; level it, reroll it, release it.
    w.command(a, Command::Pet { op: PET_INCUBATE, arg: 0 });
    for _ in 0..secs(pet::HATCH_SECS) + 3 {
        w.step();
    }
    check(&w);
    let pet_r = w.pet_book(a).unwrap().pets[0].rarity as usize;
    w.command(a, Command::Pet { op: PET_UPGRADE, arg: 0 });
    w.command(a, Command::Pet { op: PET_REROLL, arg: 0 });
    w.step();
    w.command(a, Command::Pet { op: PET_RELEASE, arg: 0 });
    w.step();
    check(&w);
    let row = w.pet_econ.by[PERMADEATH];
    assert_eq!(row.hatched, [0, 0, 1, 0, 0]);
    assert_eq!(row.pets_hatched.iter().sum::<u64>(), 1);
    assert_eq!((row.levels[pet_r], row.level_gold), (1, pet::upgrade_price(pet_r as u8, 1)));
    assert_eq!((row.rerolls[pet_r], row.reroll_gold), (1, pet::reroll_price(pet_r as u8)));
    assert_eq!(row.released[pet_r], 1);

    // a sells an Uncommon egg on the Market; b (softcore) buys it.
    w.command(a, Command::Offer { slot: 0, code: town::egg_code(1), buy: false, qty: 1, price: 50_000 });
    w.step();
    w.command(b, Command::Offer { slot: 0, code: town::egg_code(1), buy: true, qty: 1, price: 50_000 });
    w.step();
    check(&w);
    w.command(b, Command::Collect { slot: 0 });
    w.command(a, Command::Collect { slot: 0 });
    w.step();
    check(&w);
    let (ra, rb) = (w.pet_econ.by[PERMADEATH], w.pet_econ.by[SOFTCORE]);
    assert_eq!((ra.listed[1], ra.sold[1], ra.sold_gold), (1, 1, 50_000));
    assert_eq!((rb.bought[1], rb.bought_gold), (1, 50_000));

    // A trade hand to hand: an egg item from a's pack to b (Pocket Dim, side by side).
    w.chars[a as usize].pack[3] = item::egg_item(0);
    w.ledger.eggs.eggs_minted[0] += 1; // put there by hand: into the books by hand
    w.chars[a as usize].pos = V2 { x: w.town.x, y: w.town.y };
    w.chars[b as usize].pos = V2 { x: w.town.x + tiles(1), y: w.town.y };
    w.step();
    check(&w);
    w.command(a, Command::BarterAsk { target: b });
    w.step();
    w.command(b, Command::BarterAsk { target: a });
    w.step();
    w.command(a, Command::BarterOffer { pack: 3 });
    w.step();
    let rev = w.barter_of(a).expect("a trade is open").offer_rev;
    w.command(a, Command::BarterAccept { rev });
    w.step();
    w.command(b, Command::BarterAccept { rev });
    w.step();
    check(&w);
    assert!(w.chars[b as usize].pack.contains(&item::egg_item(0)), "the egg changed hands");
    assert_eq!((w.pet_econ.by[PERMADEATH].traded_out[0], w.pet_econ.by[SOFTCORE].traded_in[0]), (1, 1));

    // A softcore death destroys the egg items carried.
    let held = pet_econ::eggs_in(w.chars[b as usize].pack.iter());
    w.chars[b as usize].pos = w.terrain.realm();
    for _ in 0..70 {
        w.step();
    }
    w.wound(b, 1_000_000);
    w.step();
    assert!(!w.chars[b as usize].alive());
    check(&w);
    assert_eq!(w.pet_econ.by[SOFTCORE].lost_to_death, held);

    // Eggs found on kills drop in bags; a bag left to expire takes its eggs with it.
    let content = w.content.clone();
    let wolf = enemy(&content, "grey-wolf");
    w.chars[a as usize].pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    let mut kills = 0;
    while w.bags.iter().all(|bg| pet_econ::eggs_in(bg.items.iter()) == [0; RARITIES]) {
        let at = w.chars[a as usize].pos;
        let m = w.spawn_monster(wolf, 20, V2::new(at.x + ONE, at.y));
        (w.monsters[m as usize].hp, w.monsters[m as usize].shield) = (1, 0);
        w.strike(m, a, i32::MAX / 4);
        kills += 1;
        assert!(kills < 2000);
    }
    check(&w);
    let made = w.pet_econ.by[PERMADEATH].kill;
    assert_eq!(made.iter().sum::<u64>(), 1);
    for _ in 0..secs(3600) {
        w.step();
        if w.bags.is_empty() {
            break;
        }
    }
    check(&w);
    assert_eq!(w.pet_econ.by[PERMADEATH].destroyed, made, "the expired bag's egg is destroyed");

    // An admin grant: on the admin row, and its receiver is a tester from then on.
    let egg4 = item::def_id(item::egg_item(4));
    w.admin_give(a, egg4, 1).unwrap();
    w.mark_tester(a);
    check(&w);
    assert_eq!(w.pet_econ.by[ADMIN].admin[4], 1);
    let k = w.chars[a as usize].pack.iter().position(|&g| g == item::egg_item(4)).unwrap();
    w.command(a, Command::UseItem { slot: k as u8 });
    w.step();
    w.chars[a as usize].pos = pet::incubator(&w.terrain);
    let n = w.pet_book(a).unwrap().eggs.len();
    w.command(a, Command::Pet { op: PET_INCUBATE, arg: n as u8 - 1 });
    for _ in 0..secs(pet::HATCH_SECS) + 3 {
        w.step();
    }
    check(&w);
    assert_eq!(w.pet_econ.by[TESTER].hatched[4], 1, "a tester's hatch is on the tester row");
    assert_eq!(w.pet_econ.by[PERMADEATH].hatched[4], 0);

    // Leaving for another world: everything goes, as evicted (not lost, not hatched).
    w.set_online(a, false);
    w.evict(a);
    check(&w);
    assert!(w.pet_econ.by[TESTER].pets_evicted.iter().sum::<u64>() >= 1);

    // economy.tsv: econ.rs's columns, then this module's, on every line; resident and tester
    // lines added.
    let lead = "1\t2\t";
    let text = w.economy_lines(lead);
    let lines: Vec<&str> = text.lines().collect();
    let width = 2 + lw_kernel::world::econ::COLUMNS.len() + pet_econ::COLUMNS.len();
    let names: Vec<&str> = lines.iter().map(|l| l.split('\t').nth(2).unwrap()).collect();
    assert_eq!(names, vec!["permadeath", "softcore", "admin", "resident", "tester"]);
    for l in &lines {
        assert_eq!(l.split('\t').count(), width, "{l}");
    }
    println!("{text}");
}

/// Residents find eggs on their own row, never a player's; a resident's find with a full
/// basket is counted as not made; the books balance after a few minutes of a busy world.
#[test]
fn residents_eggs_are_counted_apart() {
    let mut h = Harness::new(WorldConfig::for_seats(146, 24), Arc::new(Content::shipped()), 4);
    h.mature();
    for _ in 0..secs(240) {
        h.step();
    }
    h.world.audit().unwrap();
    h.world.pet_audit().unwrap();
    let res = h.world.pet_econ.by[RESIDENT];
    println!("resident row: made {:?} kill {:?} boss {:?} listed {:?} no room {:?}", res.made(), res.kill, res.boss, res.listed, res.no_room);
    for w in [PERMADEATH, SOFTCORE] {
        let p = h.world.pet_econ.by[w];
        assert_eq!(p.incubator, [0; RARITIES], "stand-in visitors buy no eggs");
    }
    let (eggs, _) = h.world.egg_stock();
    let resident_held: u64 = eggs[RESIDENT].iter().sum();
    assert!(res.made().iter().sum::<u64>() >= resident_held, "residents hold no more eggs than they found");
}

// ---- Measurements -----------------------------------------------------------------------------

/// Exact tables by danger 1-20, live and Formula C: egg chance per kill, rarity shares,
/// Divine eggs per 10,000 kills, Divine pets per 10,000 kills under each hatching rule (and
/// the share hatching up gives), and Forager's best effect. Written to `egg_tables_exact.csv`
/// and `forager_and_hatching_exact.csv`.
#[test]
#[ignore]
fn egg_tables_exact() {
    let mut rows = Vec::new();
    println!("Exact egg tables (chance per 10,000 kills; rarities per 10,000 eggs)");
    println!("formula   | where            | danger | tier | boss | egg/10k | C U R L D           | Divine eggs/10k kills");
    for d in 1..=DANGERS {
        // Live, realm ring d (tier = danger); live, a danger-d dungeon (tier min(d,10)); C.
        let cases = [("live", "realm ring", EGG_LIVE, d), ("live", "dungeon", EGG_LIVE, d.min(10)), ("C", "realm or dungeon", C, d)];
        for (name, place, cfg, tier) in cases {
            if name == "live" && place == "dungeon" && d <= 10 {
                continue;
            }
            for boss in [false, true] {
                let (f, q) = table(cfg, tier, d, boss);
                let div = f as f64 * q[4] as f64 / 10_000.0;
                println!("{name:<9} | {place:<16} | {d:>6} | {tier:>4} | {boss:<5} | {f:>7} | {q:?} | {div:.3}");
                rows.push(format!("{name},{place},{d},{tier},{boss},{f},{},{},{},{},{},{div:.4},exact (pet::egg_chance/found_rarity or pet::c_egg_chance/c_quality)", q[0], q[1], q[2], q[3], q[4]));
            }
        }
    }
    write_csv("egg_tables_exact.csv", "formula,where,danger,tier,boss,egg_per_10k_kills,common_per_10k_eggs,uncommon,rare,legendary,divine,divine_eggs_per_10k_kills,how", &rows);

    // Forager: the bonus by rarity at level 1 quality 50 and level 10 quality 100; the best
    // one (only the active pet counts, and a pet rolls each ability once).
    let mut frows = Vec::new();
    println!("\nForager bonus (% more egg chance): rarity, level 1 / quality 50, level 10 / quality 100");
    for r in 0..RARITIES as u8 {
        let at = |level: u8, quality: u8| forager_pct(&Pet { species: 0, rarity: r, level, skills: [Skill { kind: FORAGER, quality }, Skill::default(), Skill::default()] });
        println!("  {:<10} +{}% / +{}%", NAMES[r as usize], at(1, 50), at(pet::MAX_LEVEL, 100));
        frows.push(format!("forager_bonus,{},{},{},,,,,exact (Pet::power)", NAMES[r as usize], at(1, 50), at(pet::MAX_LEVEL, 100)));
    }
    let best = forager_pct(&best_forager());
    assert_eq!(best, 239);
    println!("\nBest Forager (+{best}%): egg chance and Divine eggs per 10,000 ordinary kills, live and C");
    for d in 1..=DANGERS {
        for (name, cfg) in [("live", EGG_LIVE), ("C", C)] {
            for boss in [false, true] {
                let (f, q) = table(cfg, d, d, boss);
                let fb = (f * (100 + best) / 100).min(10_000);
                let (div, divb) = (f as f64 * q[4] as f64 / 10_000.0, fb as f64 * q[4] as f64 / 10_000.0);
                frows.push(format!("forager_max,{name},{d},{boss},{f},{fb},{div:.4},{divb:.4},exact (chance x (100 + 239) / 100; the roll is below(r, 10000) < that)"));
                if !boss && d % 5 == 0 {
                    println!("  {name:<4} danger {d:>2}: {f} -> {fb} eggs / 10k kills; Divine {div:.2} -> {divb:.2}");
                }
            }
        }
    }
    // Hatching up: Divine pets per 10,000 kills if every egg is hatched, and the share of them
    // that came from a Legendary egg hatching up.
    println!("\nDivine pets per 10,000 ordinary kills (every egg hatched), and the hatch-up share");
    for d in 1..=DANGERS {
        for (name, cfg) in [("live", EGG_LIVE), ("C", C)] {
            for boss in [false, true] {
                let (f, q) = table(cfg, d, d, boss);
                for (up_name, up) in pet::HATCH_UPS {
                    let (per_d, per_l) = divine_pets_per_egg(up);
                    let from_d = f as f64 * q[4] as f64 / 10_000.0 * per_d;
                    let from_l = f as f64 * q[3] as f64 / 10_000.0 * per_l;
                    let share = if from_d + from_l > 0.0 { from_l / (from_d + from_l) } else { 0.0 };
                    frows.push(format!("hatch_up,{name},{d},{boss},{up_name},{:.4},{:.4},{:.4},exact (Divine eggs x1 + Legendary eggs x1/12 under live)", from_d + from_l, from_l, share));
                    if !boss && d % 5 == 0 && up == HatchUp::Live {
                        println!("  {name:<4} danger {d:>2}: {:.3} Divine pets / 10k kills, {:.1}% from hatching up", from_d + from_l, 100.0 * share);
                    }
                }
            }
        }
    }
    write_csv("forager_and_hatching_exact.csv", "table,formula_or_rarity,danger_or_l1q50,boss_or_l10q100,a,b,c,d,how", &frows);
}

const KILL_HEADER: &str = "formula,enemy,boss,tier,danger,forager_pct,kills,seed,eggs,common,uncommon,rare,legendary,divine,measured_eggs_per_10k,exact_eggs_per_10k,z_eggs,measured_divine_per_1000_eggs,exact_divine_per_1000_eggs,chi2_rarity_4df,telemetry_player_row_eggs,telemetry_resident_row_eggs,measurement";

/// Real kills through the kernel (`World::strike` -> `hurt_monster` -> `pets_on_kill`) under
/// live and Formula C, at danger 1, 5, 10, 15, 20 (realm: tier = danger), a tier 10 monster
/// at danger 20 (a danger-20 dungeon), ordinary and boss, and with the best Forager at danger
/// 10 and 20. Every row checks itself against the exact table and against the telemetry
/// (the killer is a player: every egg on the permadeath row, none on the resident row).
#[test]
#[ignore]
fn kill_path_measured() {
    let content = Arc::new(Content::shipped());
    let (wolf, grizzly) = (enemy(&content, "grey-wolf"), enemy(&content, "old-grizzly"));
    let mut rows = Vec::new();
    let mut cases: Vec<(&str, EggConfig, &str, u16, bool, u8, u8, Option<Pet>, u32)> = Vec::new();
    for (name, cfg) in [("live", EGG_LIVE), ("C", C)] {
        for d in [1u8, 5, 10, 15, 20] {
            cases.push((name, cfg, "grey-wolf", wolf, false, d, d, None, 100_000));
            cases.push((name, cfg, "old-grizzly", grizzly, true, d, d, None, 20_000));
        }
        cases.push((name, cfg, "grey-wolf", wolf, false, 10, 20, None, 100_000));
        cases.push((name, cfg, "old-grizzly", grizzly, true, 10, 20, None, 20_000));
        for d in [10u8, 20] {
            cases.push((name, cfg, "grey-wolf", wolf, false, d, d, Some(best_forager()), 100_000));
        }
    }
    for (i, (name, cfg, ename, kind, boss, tier, danger, fp, kills)) in cases.into_iter().enumerate() {
        let seed = std::env::var("LOTL_PET_SEED_BASE").ok().and_then(|v| v.parse().ok()).unwrap_or(4600u64) + i as u64;
        let forager = fp.as_ref().map_or(0, forager_pct);
        let (mut w, id) = hunter(&content, seed, cfg, fp, false);
        let mut n = [0u64; RARITIES];
        for _ in 0..kills {
            if let Some(r) = kill_for_egg(&mut w, id, kind, tier, danger) {
                n[r as usize] += 1;
            }
        }
        let eggs: u64 = n.iter().sum();
        let (f, q) = table(cfg, tier, danger, boss);
        let exact = (f * (100 + forager) / 100).min(10_000);
        let (p, k) = (exact as f64 / 10_000.0, kills as f64);
        let z = (eggs as f64 - p * k) / (p * (1.0 - p) * k).sqrt();
        let chi2: f64 = (0..RARITIES).filter(|&r| q[r] > 0).map(|r| {
            let e = eggs as f64 * q[r] as f64 / 10_000.0;
            (n[r] as f64 - e).powi(2) / e
        }).sum();
        let tele_player = w.pet_econ.by[PERMADEATH].made();
        let tele_res = w.pet_econ.by[RESIDENT].made();
        assert_eq!(tele_player, n, "telemetry agrees with the eggs that dropped");
        assert_eq!(tele_res, [0; RARITIES]);
        assert!(z.abs() < 5.0, "{name} {ename} t{tier} d{danger}: z {z}");
        // Rarities whose exact share is 0 never turn up.
        for r in 0..RARITIES {
            if q[r] == 0 {
                assert_eq!(n[r], 0, "{name} {ename} t{tier} d{danger} {}", NAMES[r]);
            }
        }
        let div = if eggs > 0 { n[4] as f64 * 1000.0 / eggs as f64 } else { 0.0 };
        println!("{name:<4} {ename:<11} boss={boss:<5} tier {tier:>2} danger {danger:>2} forager {forager:>3}%: {kills} kills, {eggs} eggs ({:.1}/10k, exact {exact}, z {z:+.2}), split {n:?} (Divine {div:.1}/1000, exact {:.1}); chi2 {chi2:.2}", eggs as f64 * 1e4 / k, q[4] as f64 / 10.0);
        rows.push(format!(
            "{name},{ename},{boss},{tier},{danger},{forager},{kills},{seed},{eggs},{},{},{},{},{},{:.2},{exact},{z:.2},{div:.1},{:.1},{chi2:.2},{},{},measured (kernel simulation; real kills through World::strike; a permadeath Visitor killer; telemetry rows read after)",
            n[0], n[1], n[2], n[3], n[4], eggs as f64 * 1e4 / k, q[4] as f64 / 10.0, r5(&tele_player), r5(&tele_res)
        ));
    }
    write_csv(&std::env::var("LOTL_PET_CSV").unwrap_or_else(|_| "kill_path_measured.csv".into()), KILL_HEADER, &rows);
}

/// Hatching up, measured: 240,000 hatches of each egg rarity through `pet::hatch_with` under
/// each rule, and 600 incubator hatches of Legendary eggs through the world under the live
/// rule (the telemetry's `egg_hatched_up` column against the pets that came out).
#[test]
#[ignore]
fn hatching_up_measured() {
    let mut rows = Vec::new();
    let n = 240_000u64;
    for (up_name, up) in pet::HATCH_UPS {
        for egg in 0..RARITIES as u8 {
            let mut out = [0u64; RARITIES];
            for s in 0..n {
                out[pet::hatch_with(Egg { rarity: egg, look: 0 }, mix(s ^ 0x7A7C ^ (egg as u64) << 40), up).rarity as usize] += 1;
            }
            let ups = out.iter().enumerate().filter(|&(r, _)| r > egg as usize).map(|(_, &x)| x).sum::<u64>();
            println!("{up_name:<9} {:<9} egg: {n} hatches -> {out:?} ({:.4} up; live exact 1/12 = 0.0833 below Divine)", NAMES[egg as usize], ups as f64 / n as f64);
            rows.push(format!("pet::hatch_with,{up_name},{},{n},{},{:.5},measured (seeded rolls of the game's hatch function)", NAMES[egg as usize], r5(&out), ups as f64 / n as f64));
        }
    }
    // Through the world: Legendary eggs in the incubator, one after another.
    let (mut w, id) = sitter_world(EGG_LIVE);
    let hatches = 600;
    let mut divine = 0;
    for _ in 0..hatches {
        w.restore_pets(id, Book { eggs: vec![Egg { rarity: 3, look: 0 }], ..Book::default() }, 0);
        w.command(id, Command::Pet { op: PET_INCUBATE, arg: 0 });
        for _ in 0..secs(pet::HATCH_SECS) + 2 {
            w.step();
        }
        divine += (w.pet_book(id).unwrap().pets[0].rarity == 4) as u64;
    }
    let row = w.pet_econ.by[PERMADEATH];
    assert_eq!((row.hatched[3], row.hatched_up[3], row.pets_hatched[4]), (hatches, divine, divine));
    w.pet_audit().unwrap();
    println!("world, live: {hatches} Legendary eggs incubated -> {divine} Divine pets ({:.4}); telemetry hatched_up {}", divine as f64 / hatches as f64, row.hatched_up[3]);
    rows.push(format!("World incubator,live,Legendary,{hatches},{divine} Divine,{:.5},measured (kernel simulation; telemetry egg_hatched_up agrees)", divine as f64 / hatches as f64));
    write_csv("hatching_up_measured.csv", "path,rule,egg,hatches,pets_by_rarity_CURLD,hatched_up_share,measurement", &rows);
}

/// Residents (bots) and stand-in players in one world, an hour under live and under Formula C:
/// eggs made by source and rarity, listed, sold and bought, by row, straight from the new
/// telemetry; residents and players never mixed. `LOTL_PET_RESIDENTS` (100), `LOTL_PET_VISITORS`
/// (0), `LOTL_PET_SECS` (3600) and `LOTL_PET_SEEDS` (107,108) set the run.
#[test]
#[ignore]
fn residents_and_players_measured() {
    let env = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (residents, visitors, run_s) = (env("LOTL_PET_RESIDENTS", 100), env("LOTL_PET_VISITORS", 0), env("LOTL_PET_SECS", 3600));
    let seeds: Vec<u64> = std::env::var("LOTL_PET_SEEDS").unwrap_or_else(|_| "107,108".into()).split(',').filter_map(|s| s.trim().parse().ok()).collect();
    let configs: Vec<(&str, EggConfig)> = match std::env::var("LOTL_PET_CONFIGS").as_deref() {
        Ok("live") => vec![("live", EGG_LIVE)],
        Ok("C") => vec![("C", C)],
        _ => vec![("live", EGG_LIVE), ("C", C)],
    };
    let mut rows = Vec::new();
    for &seed in &seeds {
        for &(name, cfg) in &configs {
            let t0 = std::time::Instant::now();
            let mut h = Harness::new(WorldConfig::for_seats(seed, residents), Arc::new(Content::shipped()), visitors);
            h.world.egg_cfg = cfg;
            h.mature();
            for _ in 0..secs(300) {
                h.step();
            }
            let before = h.world.pet_econ;
            let mut kills = [[0u64; 2]; 21];
            let mut alive: Vec<bool> = h.world.monsters.iter().map(|m| m.respawn_at == 0).collect();
            for _ in 0..secs(run_s) {
                h.step();
                alive.resize(h.world.monsters.len(), false);
                for (i, m) in h.world.monsters.iter().enumerate() {
                    let now = m.respawn_at == 0 && m.hp > 0;
                    if alive[i] && !now && m.hp <= 0 {
                        kills[(m.danger.max(m.tier) as usize).min(20)][(m.pocket != 255) as usize] += 1;
                    }
                    alive[i] = now;
                }
            }
            h.world.audit().expect("the books balance");
            h.world.pet_audit().expect("the egg books balance");
            let after = h.world.pet_econ;
            let hours = run_s as f64 / 3600.0;
            let how = format!("measured (kernel simulation, {residents} residents (bots) and {visitors} stand-in player accounts, seed {seed}, egg config {name}, {run_s} s after 300 s warm-up; telemetry rows, per simulated hour)");
            let per_h = |a: ByRarity, b: ByRarity| -> String { (0..RARITIES).map(|r| format!("{:.1}", (a[r] - b[r]) as f64 / hours)).collect::<Vec<_>>().join("/") };
            println!("seed {seed} {name}: {:.0} s wall", t0.elapsed().as_secs_f64());
            for w in 0..WHO {
                let (a, b) = (after.by[w], before.by[w]);
                let made = per_h(a.made(), b.made());
                let line = format!(
                    "{seed},{name},{residents},{visitors},{run_s},{},{made},{},{},{},{},{},{},{},{},{},{},{},{},{how}",
                    WHO_NAMES[w], per_h(a.kill, b.kill), per_h(a.boss, b.boss), per_h(a.loot, b.loot), per_h(a.journey, b.journey), per_h(a.incubator, b.incubator), per_h(a.no_room, b.no_room), per_h(a.listed, b.listed), per_h(a.sold, b.sold), per_h(a.bought, b.bought), per_h(a.hatched, b.hatched), per_h(a.destroyed, b.destroyed), per_h(a.lost_to_death, b.lost_to_death)
                );
                if a != b {
                    println!("  {:<10} made/h C/U/R/L/D {made}; kill {} boss {} loot {}; listed {}; no room {}; destroyed {}", WHO_NAMES[w], per_h(a.kill, b.kill), per_h(a.boss, b.boss), per_h(a.loot, b.loot), per_h(a.listed, b.listed), per_h(a.no_room, b.no_room), per_h(a.destroyed, b.destroyed));
                }
                rows.push(line);
            }
            let mut kl = String::new();
            for d in 1..=20 {
                if kills[d][0] + kills[d][1] > 0 {
                    kl += &format!(" d{d}: {:.0} realm + {:.0} dungeon;", kills[d][0] as f64 / hours, kills[d][1] as f64 / hours);
                }
            }
            println!("  kills per hour by danger (all characters):{kl}");
            rows.push(format!("{seed},{name},{residents},{visitors},{run_s},kills_by_danger,{kl},,,,,,,,,,,,,{how}"));
        }
    }
    write_csv(
        &format!("residents_and_players_{}v.csv", visitors),
        "seed,config,residents,visitor_accounts,measured_s,row,made_per_h_CURLD,kill,boss,loot,journey,incubator,no_room,listed,sold,bought,hatched,destroyed,lost_to_death,measurement",
        &rows,
    );
}
