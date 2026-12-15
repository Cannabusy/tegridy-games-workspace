//! The pet economy, investigated (Austin's Protocol 107 review, section 11; Register 3 S41).
//!
//! Nothing here changes the game. The fast tests work out the current egg formula exactly from
//! the game's own functions (`pet::egg_chance`, `pet::found_rarity`), pin what was found, and
//! check the three alternative formulas proposed for the balancing audit. The alternatives
//! exist only in this file, as test-side models: the game never calls them.
//!
//! The `#[ignore]` runs are measurements. Each prints its tables and writes a CSV to
//! `LOTL_BENCH_OUT` (default `target/pet-economy` in the workspace). From `LotL/`:
//!
//! ```text
//! cargo test --release -p lw-kernel --test pet_economy -- --nocapture                        # the exact tables
//! cargo test --release -p lw-kernel --test pet_economy egg_drops_measured -- --ignored --nocapture
//! cargo test --release -p lw-kernel --test pet_economy residents_kills_and_eggs -- --ignored --nocapture
//! ```
//!
//! docs/pet-economy-investigation.md has the findings, the tables and the proposals.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item;
use lw_kernel::pet::{self, Book, Pet, Skill, FORAGER, RARITIES};
use lw_kernel::rng::{below, mix};
use lw_kernel::status;
use lw_kernel::town;
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

const DANGERS: u8 = 20;
const NAMES: [&str; RARITIES] = pet::RARITY_NAMES;

// ---- Output ----------------------------------------------------------------------------------

fn out_dir() -> std::path::PathBuf {
    let dir = std::env::var("LOTL_BENCH_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/pet-economy"));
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

// ---- The current formula, exactly -----------------------------------------------------------

/// A roll whose `below(r, n)` is `u`: the high word is the least that lands on `u`.
fn roll_for(u: u32, n: u32) -> u64 {
    let high = ((u as u64) << 32).div_ceil(n as u64);
    let r = high << 32;
    assert_eq!(below(r, n), u);
    r
}

/// Egg rarity odds of a kill at `tier`, per 1,000 eggs, by running the game's own
/// `pet::found_rarity` on every one of the 1,000 values its roll can take. (`below` maps the
/// 2^32 high-word values onto 1,000 buckets of 4,294,967 or 4,294,968: equal to within one in
/// four million, so per 1,000 is exact for any table here.)
fn current_quality(tier: u8, boss: bool) -> [u32; RARITIES] {
    let mut n = [0; RARITIES];
    for u in 0..1000 {
        n[pet::found_rarity(tier, boss, roll_for(u, 1000)) as usize] += 1;
    }
    n
}

/// The same, written out from the code's thresholds (`x = roll 0..999 + 60 x tier (+300 for a
/// boss)`; 0-699 Common, 700-899 Uncommon, 900-1019 Rare, 1020-1099 Legendary, 1100+ Divine).
fn current_quality_closed(tier: u8, boss: bool) -> [u32; RARITIES] {
    let lo = 60 * tier as i64 + if boss { 300 } else { 0 };
    let band = |a: i64, b: i64| -> u32 { (b.min(lo + 999) - a.max(lo) + 1).max(0) as u32 };
    [band(0, 699), band(700, 899), band(900, 1019), band(1020, 1099), band(1100, i64::MAX / 2)]
}

#[test]
fn current_egg_formula_exactly() {
    println!("Current egg odds (pet::egg_chance per 10,000 kills; pet::found_rarity per 1,000 eggs)");
    println!("tier | egg/10k | C U R L D (per 1,000)        || boss egg/10k | C U R L D");
    for t in 1..=DANGERS {
        let (q, qb) = (current_quality(t, false), current_quality(t, true));
        assert_eq!(q, current_quality_closed(t, false), "tier {t}");
        assert_eq!(qb, current_quality_closed(t, true), "boss tier {t}");
        assert_eq!(q.iter().sum::<u32>(), 1000);
        println!("{t:>4} | {:>7} | {:?} || {:>5} | {:?}", pet::egg_chance(t, false), q, pet::egg_chance(t, true), qb);
    }
    // The finding (S41): from tier 19 every egg an ordinary kill finds is Divine, and from
    // tier 14 every egg a boss finds is. Update this when the formula changes.
    for t in 19..=DANGERS {
        assert_eq!(current_quality(t, false), [0, 0, 0, 0, 1000], "tier {t}: only Divine");
    }
    assert_eq!(current_quality(18, false)[4], 980);
    for t in 14..=DANGERS {
        assert_eq!(current_quality(t, true), [0, 0, 0, 0, 1000], "boss tier {t}: only Divine");
    }
    assert_eq!(current_quality(13, true)[4], 980);
    // The first tier with any Divine: 2 for ordinary kills (2%), 1 for bosses (26%).
    assert_eq!((current_quality(1, false)[4], current_quality(2, false)[4], current_quality(1, true)[4]), (0, 20, 260));
    // The egg chance itself keeps growing to tier 20: 0.7% to 6.4%, bosses 25% everywhere.
    assert_eq!((pet::egg_chance(1, false), pet::egg_chance(20, false), pet::egg_chance(20, true)), (70, 640, 2500));
}

/// Kill `kind` once at `tier` with one blow from `who`: the game's own `World::hurt_monster`,
/// `World::pets_on_kill` and `World::roll_loot`. Returns the rarity of the egg that landed in
/// `who`'s bag, if any.
fn kill_for_egg(w: &mut World, who: u32, kind: u16, tier: u8) -> Option<u8> {
    let at = w.chars[who as usize].pos;
    let m = w.spawn_monster(kind, tier, V2::new(at.x + ONE, at.y));
    w.monsters[m as usize].danger = tier;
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

fn hunter(content: &Arc<Content>, seed: u64, forager: Option<Pet>) -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, seed, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    w.chars[id as usize].pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    if let Some(p) = forager {
        w.restore_pets(id, Book { pets: vec![p], active: Some(0), ..Book::default() }, 0);
    }
    (w, id)
}

fn enemy(content: &Content, id: &str) -> u16 {
    content.monsters.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("enemy {id}")) as u16
}

/// The best Forager there is: Divine, level 10, quality 100.
fn best_forager() -> Pet {
    Pet { species: 79, rarity: 4, level: pet::MAX_LEVEL, skills: [Skill { kind: FORAGER, quality: 100 }, Skill::default(), Skill::default()] }
}

/// A quick seeded check through the real kill path: at tier 20 every egg is Divine and they
/// come at the exact rate; at tier 10 every rarity turns up.
#[test]
fn tier_20_kills_find_only_divine_eggs_in_the_real_kill_path() {
    let content = Arc::new(Content::shipped());
    let wolf = enemy(&content, "grey-wolf");
    let (mut w, id) = hunter(&content, 41, None);
    let mut n = [0u32; RARITIES];
    let kills = 6000;
    for _ in 0..kills {
        if let Some(r) = kill_for_egg(&mut w, id, wolf, 20) {
            n[r as usize] += 1;
        }
    }
    let eggs: u32 = n.iter().sum();
    assert_eq!(eggs, n[4], "only Divine at tier 20: {n:?}");
    // 6.4% of kills, within five standard errors.
    let (p, k) = (0.064, kills as f64);
    assert!((eggs as f64 - p * k).abs() < 5.0 * (p * (1.0 - p) * k).sqrt(), "{eggs} eggs in {kills} kills");
    let mut n10 = [0u32; RARITIES];
    for _ in 0..kills {
        if let Some(r) = kill_for_egg(&mut w, id, wolf, 10) {
            n10[r as usize] += 1;
        }
    }
    assert!(n10.iter().all(|&x| x > 0), "every rarity at tier 10: {n10:?}");
}

// ---- Measurement: the real kill path against the exact tables ------------------------------------

const DROP_HEADER: &str = "enemy,boss,tier,forager_pct,kills,seed,eggs,common,uncommon,rare,legendary,divine,measured_eggs_per_10k,exact_eggs_per_10k,z_eggs,measured_divine_share_per_1000,exact_divine_share_per_1000,measurement";

/// Real kills through the kernel (`World::strike` -> `hurt_monster` -> `pets_on_kill`) at tiers
/// 1, 5, 10, 15, 18, 19, 20, ordinary and boss, and once at tier 20 with the best Forager pet:
/// eggs per 10,000 kills and the rarity split, beside the exact figures. A permadeath Visitor
/// killer (its eggs land in its bag as items).
#[test]
#[ignore]
fn egg_drops_measured() {
    let content = Arc::new(Content::shipped());
    let (wolf, grizzly) = (enemy(&content, "grey-wolf"), enemy(&content, "old-grizzly"));
    let mut rows = Vec::new();
    let mut cases: Vec<(&str, u16, bool, u8, Option<Pet>, u32)> = Vec::new();
    for t in [1, 5, 10, 15, 18, 19, 20] {
        cases.push(("grey-wolf", wolf, false, t, None, 100_000));
        cases.push(("old-grizzly", grizzly, true, t, None, 20_000));
    }
    cases.push(("grey-wolf", wolf, false, 20, Some(best_forager()), 100_000));
    for (i, (name, kind, boss, t, pet, kills)) in cases.into_iter().enumerate() {
        let seed = 4100 + i as u64;
        let forager = pet.map_or(0, |p| pet::percent(p.power(FORAGER)));
        let (mut w, id) = hunter(&content, seed, pet);
        let mut n = [0u32; RARITIES];
        for _ in 0..kills {
            if let Some(r) = kill_for_egg(&mut w, id, kind, t) {
                n[r as usize] += 1;
            }
        }
        let eggs: u32 = n.iter().sum();
        let exact_bps = (pet::egg_chance(t, boss) * (100 + forager as u32) / 100).min(10_000);
        let p = exact_bps as f64 / 10_000.0;
        let k = kills as f64;
        let z = if p > 0.0 && p < 1.0 { (eggs as f64 - p * k) / (p * (1.0 - p) * k).sqrt() } else { 0.0 };
        let q = current_quality(t, boss);
        let div_share = if eggs > 0 { n[4] as f64 * 1000.0 / eggs as f64 } else { 0.0 };
        println!("{name:<12} boss={boss:<5} tier {t:>2} forager {forager:>3}%: {kills} kills, {eggs} eggs ({:.1}/10k, exact {exact_bps}, z {z:+.2}), split {n:?} vs exact {q:?} per 1,000", eggs as f64 * 10_000.0 / k);
        rows.push(format!(
            "{name},{boss},{t},{forager},{kills},{seed},{eggs},{},{},{},{},{},{:.2},{exact_bps},{z:.2},{div_share:.1},{},measured (kernel simulation; real kills through World::strike; permadeath Visitor killer)",
            n[0], n[1], n[2], n[3], n[4], eggs as f64 * 10_000.0 / k, q[4]
        ));
        assert!(z.abs() < 5.0, "egg rate far from exact: {name} tier {t}");
    }
    write_csv("egg_drops_measured.csv", DROP_HEADER, &rows);
}

// ---- Measurement: residents' kills and eggs per hour --------------------------------------------

/// A residents-only world (no players, no admin activity): every kill each tick by tier and
/// boss, open realm or dungeon, and the eggs the residents hold (basket plus live Market
/// offers: residents never hatch or buy, so the rise is what they found). Expected eggs from
/// the measured kills and the exact tables sit beside the measured ones. Residents carry no
/// pets, so no Forager.
#[test]
#[ignore]
fn residents_kills_and_eggs() {
    let residents: u32 = std::env::var("LOTL_PET_RESIDENTS").ok().and_then(|v| v.parse().ok()).unwrap_or(100);
    let run_s: u32 = std::env::var("LOTL_PET_SECS").ok().and_then(|v| v.parse().ok()).unwrap_or(3600);
    let mut rows = Vec::new();
    for seed in [107u64, 108] {
        let t0 = std::time::Instant::now();
        let mut h = Harness::new(WorldConfig::for_seats(seed, residents), Arc::new(Content::shipped()), 0);
        h.mature();
        for _ in 0..secs(300) {
            h.step();
        }
        let held = |h: &Harness| -> [u64; RARITIES] {
            let mut n = [0u64; RARITIES];
            for c in h.world.chars.iter().filter(|c| c.kind == Kind::Resident) {
                if let Some(b) = h.world.pet_book(c.id) {
                    for e in &b.eggs {
                        n[e.rarity as usize] += 1;
                    }
                }
                if let Some(slots) = h.world.exchange.offers.get(c.id as usize) {
                    for o in slots.iter().filter(|o| o.live() && !o.buy) {
                        if let Some(r) = town::egg_of(o.code) {
                            n[r as usize] += (o.qty - o.done) as u64;
                        }
                    }
                }
            }
            n
        };
        // Realm monsters by tier at the start: is there a ring 19-20 to hunt in?
        let mut realm_tiers = [0u32; DANGERS as usize + 1];
        for m in h.world.monsters.iter().filter(|m| m.pocket == 255) {
            realm_tiers[m.tier as usize] += 1;
        }
        let eggs0 = held(&h);
        let mut alive: Vec<bool> = h.world.monsters.iter().map(|m| m.respawn_at == 0).collect();
        // kills[tier][boss][dungeon]
        let mut kills = [[[0u64; 2]; 2]; DANGERS as usize + 1];
        for _ in 0..secs(run_s) {
            h.step();
            let content = h.world.content.clone();
            alive.resize(h.world.monsters.len(), false);
            for (i, m) in h.world.monsters.iter().enumerate() {
                let now = m.respawn_at == 0 && m.hp > 0;
                // A kill leaves it dead (health 0 or less); a realm or event putting it away
                // does not.
                if alive[i] && !now && m.hp <= 0 {
                    kills[(m.tier as usize).min(DANGERS as usize)][content.monster(m.kind).boss as usize][(m.pocket != 255) as usize] += 1;
                }
                alive[i] = now;
            }
        }
        h.world.audit().expect("the books balance");
        let eggs1 = held(&h);
        let hours = run_s as f64 / 3600.0;
        let mut expected = [0f64; RARITIES];
        let how = format!("measured (kernel simulation, {residents} residents (bots) only, no players and no admin activity, seed {seed}, {run_s} s after 300 s warm-up)");
        let mut total = 0u64;
        for t in 1..=DANGERS as usize {
            for boss in 0..2 {
                for dg in 0..2 {
                    let k = kills[t][boss][dg];
                    if k == 0 {
                        continue;
                    }
                    total += k;
                    let p = pet::egg_chance(t as u8, boss == 1) as f64 / 10_000.0;
                    let q = current_quality(t as u8, boss == 1);
                    for r in 0..RARITIES {
                        expected[r] += k as f64 * p * q[r] as f64 / 1000.0;
                    }
                    rows.push(format!("{seed},{residents},{run_s},kills_per_hour,{t},{boss},{},{:.1},kills per simulated hour,{how}", if dg == 1 { "dungeon" } else { "realm" }, k as f64 / hours));
                }
            }
        }
        for r in 0..RARITIES {
            let found = eggs1[r] as i64 - eggs0[r] as i64;
            rows.push(format!("{seed},{residents},{run_s},eggs_found_per_hour,,,{},{:.1},eggs per simulated hour (basket + live Market offers; residents never hatch),{how}", NAMES[r], found as f64 / hours));
            rows.push(format!("{seed},{residents},{run_s},eggs_expected_per_hour,,,{},{:.1},eggs per simulated hour (measured kills x exact egg_chance x exact found_rarity),{how}", NAMES[r], expected[r] / hours));
        }
        for t in 1..=DANGERS as usize {
            rows.push(format!("{seed},{residents},{run_s},realm_monsters_at_start,{t},,,{},monsters,{how}", realm_tiers[t]));
        }
        println!("seed {seed}: {total} kills in {run_s} s ({:.0}/h, {:.1}/h a resident); {:.0} s wall", total as f64 / hours, total as f64 / hours / residents as f64, t0.elapsed().as_secs_f64());
        println!("  realm monsters by tier at start: {:?}", &realm_tiers[1..]);
        for t in 1..=DANGERS as usize {
            let k = kills[t];
            if k.iter().flatten().any(|&x| x > 0) {
                println!("  tier {t:>2}: realm {:>6} (+{} bosses), dungeon {:>5} (+{} bosses) kills/h", k[0][0] as f64 / hours, k[1][0] as f64 / hours, k[0][1] as f64 / hours, k[1][1] as f64 / hours);
            }
        }
        println!("  eggs found per hour {:?}", (0..RARITIES).map(|r| (eggs1[r] as f64 - eggs0[r] as f64) / hours).collect::<Vec<_>>());
        println!("  eggs expected per hour {:?}", expected.iter().map(|e| (e * 10.0).round() / 10.0 / hours).collect::<Vec<_>>());
    }
    write_csv("residents_kills_and_eggs.csv", "seed,residents,measured_s,metric,tier,boss,where_or_rarity,value,units,measurement", &rows);
}

// ---- Progression costs and duplicates, exactly --------------------------------------------------

#[test]
fn pet_progression_costs_exactly() {
    println!("Gold to raise a pet from level 1 to 10, one reroll, and the incubator price, by rarity");
    let mut totals = [0i64; RARITIES];
    for r in 0..RARITIES as u8 {
        let steps: Vec<i64> = (1..pet::MAX_LEVEL).map(|l| pet::upgrade_price(r, l)).collect();
        totals[r as usize] = steps.iter().sum();
        // upgrade_price = 40,000 x level^2 x (rarity+1); 1^2 + .. + 9^2 = 285.
        assert_eq!(totals[r as usize], 40_000 * 285 * (r as i64 + 1));
        assert_eq!(pet::reroll_price(r), 150_000 * (r as i64 + 1).pow(2));
        println!("{:<10} level 1->10 {:>11} (last step {:>10}) | reroll {:>9} | egg {:>9} | egg guide {:>9}", NAMES[r as usize], totals[r as usize], steps[8], pet::reroll_price(r), pet::EGG_PRICE[r as usize], town::default_price(town::egg_code(r)));
    }
    assert_eq!((totals[0], totals[4]), (11_400_000, 57_000_000));
    // What Forager adds to the egg chance, in percent (it multiplies egg_chance by 1 + this).
    println!("Forager bonus (% more eggs) by rarity at level 1 / quality 50, level 10 / quality 100:");
    for r in 0..RARITIES as u8 {
        let at = |level: u8, quality: u8| pet::percent(Pet { species: 0, rarity: r, level, skills: [Skill { kind: FORAGER, quality }, Skill::default(), Skill::default()] }.power(FORAGER));
        println!("  {:<10} {:>4}% / {:>4}%", NAMES[r as usize], at(1, 50), at(pet::MAX_LEVEL, 100));
    }
    assert_eq!(pet::percent(best_forager().power(FORAGER)), 239);
    // Rerolls: ten ability kinds can be rolled (eleven less retired Fortune), all different.
    let kinds = (1..=pet::ABILITY_KINDS).filter(|&k| k != pet::FORTUNE).count() as u64;
    assert_eq!(kinds, 10);
    let choose = |n: u64, k: u64| (0..k).fold(1u64, |a, i| a * (n - i) / (i + 1));
    for slots in 1..=3u64 {
        println!("  {slots} slot(s): a given ability {:.0}% of rolls; one given set of abilities 1 in {}", 100.0 * (1.0 - choose(kinds - 1, slots) as f64 / choose(kinds, slots) as f64), choose(kinds, slots));
    }
    // Seeded check of the reroll odds through the game's own roll_skills.
    let mut has = 0;
    let n = 200_000u64;
    for s in 0..n {
        let mut p = Pet { species: 79, rarity: 4, level: 1, skills: Default::default() };
        pet::roll_skills(&mut p, mix(s ^ 0x541));
        has += p.skills.iter().any(|k| k.kind == FORAGER) as u64;
    }
    let share = has as f64 / n as f64;
    assert!((share - 0.3).abs() < 0.005, "Forager on a three-slot pet: {share}");
}

// ---- The alternatives (models only; the game does not call these) --------------------------------

/// A proposal: egg frequency (per 10,000 kills) and egg quality (per 10,000 eggs) set apart,
/// by danger 1-20, ordinary kills and bosses.
struct Alt {
    name: &'static str,
    freq: [u32; DANGERS as usize],
    boss_freq: [u32; DANGERS as usize],
    quality: [[u32; RARITIES]; DANGERS as usize],
    boss_quality: [[u32; RARITIES]; DANGERS as usize],
}

/// A row from integer weights: per 10,000, the remainder of rounding going to Common.
fn row_from_weights(w: [u64; RARITIES]) -> [u32; RARITIES] {
    let total: u64 = w.iter().sum();
    let mut row = [0u32; RARITIES];
    for r in 1..RARITIES {
        row[r] = (w[r] * 10_000 / total) as u32;
    }
    row[0] = 10_000 - row[1..].iter().sum::<u32>();
    row
}

/// Linear between anchor rows (per 10,000) at the given dangers; Common takes the remainder.
fn ladder(anchors: &[(u8, [u32; RARITIES])], d: u8) -> [u32; RARITIES] {
    let i = anchors.iter().rposition(|a| a.0 <= d).unwrap_or(0).min(anchors.len() - 2);
    let ((d0, a), (d1, b)) = (anchors[i], anchors[i + 1]);
    let d = d.clamp(d0, d1);
    let mut row = [0u32; RARITIES];
    for r in 1..RARITIES {
        row[r] = (a[r] as i64 + (b[r] as i64 - a[r] as i64) * (d - d0) as i64 / (d1 - d0) as i64) as u32;
    }
    row[0] = 10_000 - row[1..].iter().sum::<u32>();
    row
}

/// A: the egg chance stays as it is; quality climbs a ladder (anchors at danger 1, 10, 20, and
/// a virtual 25 that bosses reach five dangers early). Divine tops out at 2% of eggs (4% from a
/// boss).
fn alt_a() -> Alt {
    let anchors = [(1, [7000, 2200, 700, 100, 0]), (10, [4500, 3000, 1800, 600, 100]), (20, [2500, 3200, 2800, 1300, 200]), (25, [1900, 3000, 3100, 1600, 400])];
    let mut a = Alt { name: "A: quality ladder, frequency unchanged", freq: [0; 20], boss_freq: [0; 20], quality: [[0; 5]; 20], boss_quality: [[0; 5]; 20] };
    for d in 1..=DANGERS {
        let i = d as usize - 1;
        a.freq[i] = pet::egg_chance(d, false);
        a.boss_freq[i] = pet::egg_chance(d, true);
        a.quality[i] = ladder(&anchors, d);
        a.boss_quality[i] = ladder(&anchors, d + 5);
    }
    a
}

/// B: five quality bands of four dangers each (bosses one band up), and a flatter egg chance:
/// 0.6% at danger 1 to 3.45% at 20, bosses 15% everywhere. Divine tops out at 1.5% of eggs
/// (3% from a boss).
fn alt_b() -> Alt {
    const BANDS: [[u32; RARITIES]; 6] = [
        [7500, 2000, 450, 50, 0],
        [6000, 2700, 1000, 280, 20],
        [4800, 3000, 1600, 550, 50],
        [3800, 3100, 2100, 900, 100],
        [3000, 3000, 2500, 1350, 150],
        [2400, 2900, 2800, 1600, 300],
    ];
    let mut a = Alt { name: "B: five bands, flatter frequency", freq: [0; 20], boss_freq: [0; 20], quality: [[0; 5]; 20], boss_quality: [[0; 5]; 20] };
    for d in 1..=DANGERS {
        let i = d as usize - 1;
        a.freq[i] = 60 + 15 * (d as u32 - 1);
        a.boss_freq[i] = 1500;
        a.quality[i] = BANDS[i / 4];
        a.boss_quality[i] = BANDS[i / 4 + 1];
    }
    a
}

/// C: every rarity has a weight that grows by its own factor each danger (Common 10,000 flat;
/// Uncommon 3,000 x1.08; Rare 800 x1.15; Legendary 150 x1.20; Divine 10 x1.25), so Divine is
/// possible but rare at every danger (0.07% of eggs at 1, 1.7% at 20; bosses four dangers on).
/// The egg chance grows to danger 10 and then stays (like the gear and potion chance, S18);
/// danger 11-20 pays in quality alone. Integer weights, in thousandths, so a kernel can use the
/// same tables.
fn alt_c() -> Alt {
    const BASE: [u64; RARITIES] = [10_000_000, 3_000_000, 800_000, 150_000, 10_000];
    const GROWTH: [u64; RARITIES] = [1000, 1080, 1150, 1200, 1250];
    let weights = |d: u8| -> [u64; RARITIES] {
        let mut w = BASE;
        for _ in 1..d {
            for r in 0..RARITIES {
                w[r] = w[r] * GROWTH[r] / 1000;
            }
        }
        w
    };
    let mut a = Alt { name: "C: weighted tilt, Divine never zero, frequency stops at 10", freq: [0; 20], boss_freq: [0; 20], quality: [[0; 5]; 20], boss_quality: [[0; 5]; 20] };
    for d in 1..=DANGERS {
        let i = d as usize - 1;
        a.freq[i] = pet::egg_chance(d.min(10), false);
        a.boss_freq[i] = pet::egg_chance(d, true);
        a.quality[i] = row_from_weights(weights(d));
        a.boss_quality[i] = row_from_weights(weights(d + 4));
    }
    a
}

/// Today's formula in the same shape, per 10,000 (the per-1,000 table times ten).
fn alt_now() -> Alt {
    let mut a = Alt { name: "Today", freq: [0; 20], boss_freq: [0; 20], quality: [[0; 5]; 20], boss_quality: [[0; 5]; 20] };
    for d in 1..=DANGERS {
        let i = d as usize - 1;
        a.freq[i] = pet::egg_chance(d, false);
        a.boss_freq[i] = pet::egg_chance(d, true);
        a.quality[i] = current_quality(d, false).map(|x| x * 10);
        a.boss_quality[i] = current_quality(d, true).map(|x| x * 10);
    }
    a
}

/// How a kernel would roll a proposal: one roll for the egg, one for its rarity, each
/// `below(.., 10_000)` against the table (Forager scales the frequency only, as today).
fn roll_alt(a: &Alt, danger: u8, boss: bool, forager: u32, r: u64) -> Option<u8> {
    let i = danger.clamp(1, DANGERS) as usize - 1;
    let f = if boss { a.boss_freq[i] } else { a.freq[i] };
    if below(r, 10_000) >= f * (100 + forager) / 100 {
        return None;
    }
    let q = if boss { a.boss_quality[i] } else { a.quality[i] };
    let mut x = below(mix(r), 10_000);
    for (rarity, &p) in q.iter().enumerate() {
        if x < p {
            return Some(rarity as u8);
        }
        x -= p;
    }
    Some(RARITIES as u8 - 1)
}

/// Default worth of an egg of each rarity (the Market's starting guide: 4/5 of the incubator).
fn egg_worth() -> [f64; RARITIES] {
    std::array::from_fn(|r| town::default_price(town::egg_code(r as u8)) as f64)
}

/// Projected kill rates for a player, kills per hour (not measured; see the doc).
const PROJECTED_KILLS_PER_HOUR: [f64; 3] = [300.0, 600.0, 1200.0];

#[test]
fn alternatives_separate_frequency_from_quality() {
    let worth = egg_worth();
    let mut csv = Vec::new();
    for a in [alt_now(), alt_a(), alt_b(), alt_c()] {
        for d in 1..=DANGERS {
            let i = d as usize - 1;
            let (q, qb) = (a.quality[i], a.boss_quality[i]);
            csv.push(format!("{},{d},{},{},{},{},{},{},{},{},{},{},{},{}", a.name.split(':').next().unwrap_or(""), a.freq[i], q[0], q[1], q[2], q[3], q[4], a.boss_freq[i], qb[0], qb[1], qb[2], qb[3], qb[4]));
        }
        println!("\n{}", a.name);
        println!("danger | egg/10k kills | C U R L D per 10,000 eggs | boss egg/10k | boss C U R L D | kills per Divine (boss kills) | egg worth per 1,000 kills | hours per Divine at 300/600/1200 kills/h");
        for d in 1..=DANGERS {
            let i = d as usize - 1;
            let (q, qb) = (a.quality[i], a.boss_quality[i]);
            assert_eq!(q.iter().sum::<u32>(), 10_000, "{} danger {d}", a.name);
            assert_eq!(qb.iter().sum::<u32>(), 10_000, "{} boss danger {d}", a.name);
            let div = a.freq[i] as f64 / 10_000.0 * q[4] as f64 / 10_000.0;
            let divb = a.boss_freq[i] as f64 / 10_000.0 * qb[4] as f64 / 10_000.0;
            let per_kill = |p: f64| if p > 0.0 { format!("{:.0}", 1.0 / p) } else { "never".into() };
            let value = a.freq[i] as f64 / 10_000.0 * (0..RARITIES).map(|r| q[r] as f64 / 10_000.0 * worth[r]).sum::<f64>() * 1000.0;
            let hours: Vec<String> = PROJECTED_KILLS_PER_HOUR.iter().map(|k| if div > 0.0 { format!("{:.2}", 1.0 / div / k) } else { "-".into() }).collect();
            println!("{d:>6} | {:>5} | {:?} | {:>5} | {:?} | {} ({}) | {:.1}M | {}", a.freq[i], q, a.boss_freq[i], qb, per_kill(div), per_kill(divb), value / 1e6, hours.join(" / "));
        }
        if a.name == "Today" {
            continue;
        }
        // What the directive asks of a proposal: Divine stays rare at every danger (at most 2%
        // of eggs from ordinary kills and 4% from bosses), quality only climbs with danger, and
        // frequency is its own curve.
        for i in 0..DANGERS as usize {
            assert!(a.quality[i][4] <= 200 && a.boss_quality[i][4] <= 400, "{} danger {}: Divine too common", a.name, i + 1);
            if i > 0 {
                assert!(a.quality[i][0] <= a.quality[i - 1][0], "{}: Common share falls with danger", a.name);
                assert!(a.quality[i][4] >= a.quality[i - 1][4], "{}: Divine share never falls with danger", a.name);
                assert!(a.freq[i] >= a.freq[i - 1], "{}: frequency never falls with danger", a.name);
            }
        }
    }
    write_csv("egg_tables.csv", "formula,danger,egg_per_10k,common,uncommon,rare,legendary,divine,boss_egg_per_10k,boss_common,boss_uncommon,boss_rare,boss_legendary,boss_divine", &csv);
}

/// Each proposal's roll, as a kernel would make it, matches its own tables (seeded draws).
#[test]
fn alternative_rolls_match_their_tables() {
    for a in [alt_a(), alt_b(), alt_c()] {
        for (d, boss) in [(1u8, false), (10, false), (20, false), (20, true)] {
            let n = 400_000u64;
            let mut got = [0u64; RARITIES];
            let mut eggs = 0u64;
            for s in 0..n {
                if let Some(r) = roll_alt(&a, d, boss, 0, mix(s ^ ((d as u64) << 40) ^ ((boss as u64) << 48))) {
                    got[r as usize] += 1;
                    eggs += 1;
                }
            }
            let i = d as usize - 1;
            let (f, q) = if boss { (a.boss_freq[i], a.boss_quality[i]) } else { (a.freq[i], a.quality[i]) };
            let p = f as f64 / 10_000.0;
            assert!((eggs as f64 - p * n as f64).abs() < 5.0 * (p * (1.0 - p) * n as f64).sqrt(), "{} d{d}: {eggs} eggs", a.name);
            for r in 0..RARITIES {
                let pr = q[r] as f64 / 10_000.0;
                let sd = (pr * (1.0 - pr) * eggs as f64).sqrt().max(1.0);
                assert!((got[r] as f64 - pr * eggs as f64).abs() < 5.0 * sd, "{} d{d} boss {boss} rarity {r}: {} of {eggs}", a.name, got[r]);
            }
        }
    }
}

/// Formula C was built into the kernel as an experimental egg configuration (S46,
/// `pet::EggConfig`, `--egg-formula-c`): the kernel's tables are this model's, every row.
#[test]
fn alt_c_is_what_the_kernel_runs() {
    let a = alt_c();
    for d in 1..=DANGERS {
        let i = d as usize - 1;
        assert_eq!((a.freq[i], a.boss_freq[i]), (pet::c_egg_chance(d, false), pet::c_egg_chance(d, true)), "danger {d}");
        assert_eq!((a.quality[i], a.boss_quality[i]), (pet::c_quality(d, false), pet::c_quality(d, true)), "danger {d}");
    }
}
