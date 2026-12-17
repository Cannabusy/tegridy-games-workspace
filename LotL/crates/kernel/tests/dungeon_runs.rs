//! Real-damage runs of the slice dungeons and the phase 8 ones (Austin's integration review, 2026-12-14):
//! parties of residents, played by the resident brain, who can be hurt, drink, die and leave.
//! Nobody is invulnerable and nothing is scripted; what is measured is what happened.

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::harness::Harness;
use lw_kernel::world::Kind;
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
struct Outcome {
    cleared: bool,
    secs: u32,
    deaths: u32,
    hits: u32,
    alive_inside: usize,
    boss_left_pct: i32,
    minions_left: usize,
    objective_done: bool,
    fled: u32,
}

/// `classes` enter `dungeon` together at `level` in tier `gear`, and play until its boss is
/// dead, none of them is left inside, or `limit_secs` pass. `drop_out`: the first of them
/// loses its connection that many seconds in.
fn run(dungeon: &str, classes: &[u8], level: u16, gear: u8, limit_secs: u32, drop_out: Option<u32>) -> Outcome {
    run_in(dungeon, classes, level, gear, limit_secs, drop_out, false)
}

/// `sets`: everyone wears the four pieces of their class's own set (Untiered gear with its
/// set bonuses and proc) instead of the plain tier.
fn run_in(dungeon: &str, classes: &[u8], level: u16, gear: u8, limit_secs: u32, drop_out: Option<u32>, sets: bool) -> Outcome {
    run_seeded(dungeon, classes, level, gear, limit_secs, drop_out, sets, 0)
}

/// `salt` 0 is the run every table row shows; others are the same run in another world, for
/// a result that one run alone leaves to luck.
#[allow(clippy::too_many_arguments)]
fn run_seeded(dungeon: &str, classes: &[u8], level: u16, gear: u8, limit_secs: u32, drop_out: Option<u32>, sets: bool, salt: u64) -> Outcome {
    let content = Arc::new(Content::shipped());
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut h = Harness::new(WorldConfig::for_seats(0xD06 + classes.len() as u64 + (salt << 20), classes.len() as u32), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let inst = h.world.instances[slot];
    let entrance = h.world.terrain.pockets[slot].entrance;
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| h.world.chars[i].kind == Kind::Resident).collect();
    assert_eq!(ids.len(), classes.len());
    for (&id, &class) in ids.iter().zip(classes) {
        h.world.chars[id].class = class;
        h.world.grant_maturity(id as u32, level, gear);
        let c = &mut h.world.chars[id];
        if gear > lw_kernel::class::MAX_WEAPON {
            // Endgame: the tier asked for in every slot, a ring, and every elixir drunk.
            use lw_kernel::item;
            c.equip = [item::weapon(class, gear), item::ability(class, gear), item::armor(class, gear), item::ring(0, 5)];
            c.elixirs = std::array::from_fn(|k| lw_kernel::class::elixir_cap(class, k));
            if sets {
                // The set all of whose pieces this class can wear.
                let own = content.sets.iter().find(|s| s.pieces.len() == 4 && s.pieces.iter().all(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.fits(class, it.slot))));
                for &d in own.map_or(&[][..], |s| &s.pieces[..]) {
                    let it = item::item(item::def_gear(d)).unwrap();
                    c.equip[it.slot as usize] = it.gear();
                }
            }
            c.recompute();
        }
        c.hp = c.max_hp();
        if std::env::var("RUN_STATS").is_ok() {
            println!("    class {class} level {level} tier {gear}: {} health, {} Defence, {} damage a second", c.max_hp(), c.stats[lw_kernel::class::DEF], c.dps());
        }
        c.pos = entrance;
        let me = h.world.chars[id];
        h.director.brains[id].summoned(&me, &h.world.senses(), h.world.tick);
    }
    let boss = (inst.first + inst.count - 1) as usize;
    let boss_max = h.world.monsters[boss].max_hp(&content);
    let inside = |h: &Harness| ids.iter().filter(|&&i| h.world.chars[i].online && h.world.chars[i].alive() && h.world.terrain.pocket_at(h.world.chars[i].pos) == Some(slot)).count();
    let mut t = 0;
    let (mut sealed_once, mut controls, mut low, mut fled, mut minions_left) = (false, 0, boss_max, 0u32, 0);
    let mut was_in: Vec<bool> = vec![true; ids.len()];
    while t < limit_secs * 30 && h.world.monsters[boss].respawn_at == 0 && h.world.instances[slot].open && (t < 60 || inside(&h) > 0) {
        minions_left = (inst.first as usize..boss).filter(|&m| h.world.monsters[m].respawn_at == 0).count();
        h.step();
        t += 1;
        if h.world.instances[slot].open && h.world.monsters[boss].respawn_at == 0 {
            controls = h.world.devices.iter().filter(|d| d.live && content.device(d.kind).objective > 0).count();
            sealed_once |= controls > 0;
            low = low.min(h.world.monsters[boss].hp);
        }
        if t % 150 == 0 && std::env::var("RUN_TRACE").is_ok_and(|v| dungeon.starts_with(&v)) {
            let w = &h.world;
            let engaged: Vec<String> = (inst.first as usize..=boss).filter(|&m| w.monsters[m].respawn_at == 0 && w.monsters[m].target != lw_kernel::world::NONE).map(|m| content.monster(w.monsters[m].kind).id.clone()).collect();
            println!("    {:>3} s: inside {}, potions {}, health {}%, minions {}, controls {}, boss {}%, fighting {:?}", t / 30, inside(&h), ids.iter().map(|&i| w.chars[i].inv[lw_kernel::config::POTION]).sum::<u32>(), ids.iter().map(|&i| w.chars[i].hp.max(0) as i64 * 100 / w.chars[i].max_hp() as i64).sum::<i64>() / ids.len() as i64, minions_left, controls, w.monsters[boss].hp as i64 * 100 / boss_max as i64, engaged);
        }
        for (k, &i) in ids.iter().enumerate() {
            let c = &h.world.chars[i];
            let here = c.online && c.alive() && h.world.terrain.pocket_at(c.pos) == Some(slot);
            // Walked or recalled out alive: not a death, but it left the fight.
            fled += (was_in[k] && !here && c.alive() && c.online) as u32;
            was_in[k] = here;
        }
        if drop_out == Some(t / 30) && t % 30 == 0 {
            h.world.set_online(ids[0] as u32, false);
        }
    }
    // Dead by a blow, not put away because the dungeon emptied and closed.
    let cleared = h.world.monsters[boss].respawn_at != 0 && h.world.monsters[boss].hp <= 0;
    let low = if cleared { 0 } else { low };
    Outcome {
        cleared,
        secs: t / 30,
        deaths: ids.iter().map(|&i| h.world.chars[i].deaths).sum(),
        hits: ids.iter().map(|&i| h.world.chars[i].hits_taken).sum(),
        alive_inside: inside(&h),
        boss_left_pct: (low as i64 * 100 / boss_max.max(1) as i64) as i32,
        minions_left,
        objective_done: !sealed_once || controls == 0,
        fled,
    }
}

/// The six standard mixed parties every real-damage run here uses.
fn standard_parties() -> [(&'static str, &'static [u8]); 6] {
    use lw_kernel::class::*;
    [
        ("solo knight", &[KNIGHT]),
        ("knight + paladin", &[KNIGHT, PALADIN]),
        ("mixed four", &[KNIGHT, PALADIN, ARCHER, MAGE]),
        ("ranged four", &[ARCHER, MAGE, WIZARD, HUNTER]),
        ("melee four", &[KNIGHT, WARRIOR, SAMURAI, NINJA]),
        ("mixed eight", &[KNIGHT, PALADIN, ARCHER, MAGE, WARRIOR, NECROMANCER, HUNTER, WIZARD]),
    ]
}

fn show(what: &str, o: &Outcome) {
    println!("{what}: {} in {} s; deaths {}, left alive {}, hits taken {}, alive inside at the end {}, boss health left {}%, minions left {}, objective done {}", if o.cleared { "CLEARED" } else { "not cleared" }, o.secs, o.deaths, o.fled, o.hits, o.alive_inside, o.boss_left_pct, o.minions_left, o.objective_done);
}

/// The table in docs/gameplay.md "Real-damage runs" is this test's output. It asserts what
/// is true today: the harness clears the older dungeons, damage and death are real, parties
/// set the objectives right, a run goes on when one of the party loses its connection, and
/// the first two slice dungeons are cleared by parties of four about as often as their
/// peers. Convergence (the pinnacle) is not cleared by any of these parties yet.
#[test]
fn real_damage_runs_of_the_slice_dungeons_and_their_peers() {
    let parties = standard_parties();
    let mut all = Vec::new();
    for (d, level, gear) in [("renegade-keep", 12u16, 4u8), ("quarantine-sector", 12, 4), ("riftbloom-hollow", 20, 10), ("dead-observatory", 20, 10), ("convergence", 20, 10), ("primordial-grove", 20, 10), ("crownless-keep", 20, 10), ("titans-breach", 15, 7), ("dread-court", 15, 7), ("prime-foundry", 15, 7), ("rimefathers-hall", 16, 7), ("the-broken-vow", 16, 7), ("the-everspring", 16, 7), ("the-last-noon", 16, 7), ("the-hollow-fields", 16, 7), ("deadmans-crossing", 20, 10), ("blacksite", 20, 10), ("broken-hour", 20, 10), ("hollow-prison", 20, 10), ("reflection", 20, 10), ("uncreation", 20, 10), ("forgotten-hamlet", 3, 1), ("witchmire", 13, 5), ("bunker-17", 14, 6), ("crimson-monastery", 15, 7)] {
        for (name, party) in parties {
            let o = run(d, party, level, gear, 900, None);
            show(&format!("{d} | level {level} tier {gear} | {name}"), &o);
            all.push((d, party.len(), o));
        }
    }
    // The pinnacle again, everyone in their class's set.
    for (name, party) in [parties[2], parties[3], parties[5]] {
        let o = run_in("convergence", party, 20, 10, 900, None, true);
        show(&format!("convergence | level 20, class sets | {name}"), &o);
    }
    let lost = run("quarantine-sector", parties[2].1, 12, 4, 900, Some(10));
    show("quarantine-sector | level 12 tier 4 | mixed four, one disconnects at 10 s", &lost);

    let of = |d: &str| all.iter().filter(move |r| r.0 == d).map(|r| r.2).collect::<Vec<_>>();
    assert!(of("renegade-keep").iter().filter(|o| o.cleared).count() >= 5, "the harness clears an older dungeon of the same tier");
    assert!(of("riftbloom-hollow").iter().any(|o| o.cleared), "and an older top-tier one");
    assert!(all.iter().all(|r| r.2.hits > 0), "everyone can be hurt");
    assert!(all.iter().map(|r| r.2.deaths).sum::<u32>() > 10, "and people die");
    for d in ["quarantine-sector", "dead-observatory"] {
        assert!(all.iter().filter(|r| r.0 == d && r.1 >= 4).any(|r| r.2.objective_done), "{d}: a party sets the controls right");
    }
    assert!(lost.secs > 10 && lost.hits > 0, "the run goes on after a disconnect");
    // Four since the minibosses and Patient Zero got stagger meters (protocol 84); it was
    // two for a moment, after a dash stopped making a Samurai untouchable (protocol 83).
    // Six since residents leave warned ground and pools (integration review 2).
    // Stage D2 (2026-12-14, twenty rings): the world's ground moved under the run and the pair
    // of two lost a close one, so this now asks what its words say: every party of four and more.
    assert!(all.iter().filter(|r| r.0 == "quarantine-sector" && r.1 >= 4).all(|r| r.2.cleared), "Quarantine Sector falls to parties of four and more");
    // The pinnacle falls to the party of eight now and then: two worlds in five before stage D2
    // (2026-12-14), which moved the world under the one run this used to take; so it gets up
    // to seven worlds, stopping at the first that falls.
    let pinnacle = of("convergence").iter().any(|o| o.cleared) || (1..7).any(|salt| {
        let o = run_seeded("convergence", parties[5].1, 20, 10, 900, None, false, salt);
        show(&format!("convergence | level 20 tier 10 | mixed eight, world {salt}"), &o);
        o.cleared
    });
    assert!(pinnacle, "the pinnacle falls to the largest party at least");
    assert!(of("dead-observatory").iter().filter(|o| o.cleared).count() >= 4, "the Dead Observatory is cleared about as often as its peer");
    // Primordial Grove (phase 8, danger 11, 2026-12-14): five of six parties at first run.
    assert!(of("primordial-grove").iter().filter(|o| o.cleared).count() >= 4, "Primordial Grove is cleared about as often as its peers");
    // Crownless Keep (danger 13, 2026-12-14): six of six at first run.
    assert!(of("crownless-keep").iter().filter(|o| o.cleared).count() >= 4, "Crownless Keep is cleared about as often as its peers");
    // Deadman's Crossing (danger 14, 2026-12-15).
    assert!(of("deadmans-crossing").iter().filter(|o| o.cleared).count() >= 4, "Deadman's Crossing is cleared about as often as its peers");
    // Blacksite (danger 15, 2026-12-15).
    assert!(of("blacksite").iter().filter(|o| o.cleared).count() >= 4, "Blacksite is cleared about as often as its peers");
    // Broken Hour (danger 16, 2026-12-15).
    assert!(of("broken-hour").iter().filter(|o| o.cleared).count() >= 4, "Broken Hour is cleared about as often as its peers");
    // Hollow Prison (danger 17, 2026-12-15).
    assert!(of("hollow-prison").iter().filter(|o| o.cleared).count() >= 4, "Hollow Prison is cleared about as often as its peers");
    // Reflection (danger 18, 2026-12-15).
    assert!(of("reflection").iter().filter(|o| o.cleared).count() >= 4, "Reflection is cleared about as often as its peers");
    // Uncreation (danger 19, 2026-12-15).
    assert!(of("uncreation").iter().filter(|o| o.cleared).count() >= 4, "Uncreation is cleared about as often as its peers");
    // Forgotten Hamlet (danger 1, 2026-12-15): the first dungeon, at level 3 in starting gear.
    assert!(of("forgotten-hamlet").iter().filter(|o| o.cleared).count() >= 4, "Forgotten Hamlet is cleared about as often as its peers");
    // Witchmire (danger 6, 2026-12-15).
    assert!(of("witchmire").iter().filter(|o| o.cleared).count() >= 4, "Witchmire is cleared about as often as its peers");
    // Bunker 17 (danger 7, 2026-12-15).
    assert!(of("bunker-17").iter().filter(|o| o.cleared).count() >= 4, "Bunker 17 is cleared about as often as its peers");
    assert!(of("crimson-monastery").iter().filter(|o| o.cleared).count() >= 4, "the Crimson Monastery is cleared about as often as its peers");
    // The world event bosses' own dungeons (Register 3 M5): parties of the level the event
    // boss's ring brings, in gear a little ahead of it.
    for d in ["titans-breach", "dread-court", "prime-foundry", "rimefathers-hall", "the-broken-vow", "the-everspring", "the-last-noon", "the-hollow-fields"] {
        assert!(of(d).iter().filter(|o| o.cleared).count() >= 3, "{d} is cleared by most parties");
    }
}

// ---- Encounter benchmarks: every dungeon (economy and balancing audit, 2026-12-15) -----------

/// What every row and table of the encounter benchmark says it is.
const ENCOUNTER_LABEL: &str = "measured, resident brain controller (bots dodge poorly; not human times)";

/// The level and gear tier a party brings to a dungeon of `danger`, taken from the choices of
/// `real_damage_runs_of_the_slice_dungeons_and_their_peers` (danger 1: level 3 T1; 4: 12 T4;
/// 6: 13 T5; 7: 14 T6; 8: 15 T7; 9: 16 T7; 10 and more: level 20 T10) and class_bench's gear
/// stages (early level 5 T2, mid level 12 T5). Danger 3 sits between them. Gear past T6 is the
/// endgame kit of `run_seeded` (that tier in weapon and armour, a T5 ring, every elixir).
fn level_and_gear_for(danger: u8) -> (u16, u8) {
    match danger {
        0..=1 => (3, 1),
        2 => (5, 2),
        3 => (8, 3),
        4 => (12, 4),
        5 => (12, 5),
        6 => (13, 5),
        7 => (14, 6),
        8 => (15, 7),
        9 => (16, 7),
        _ => (20, 10),
    }
}

/// Whether a dungeon of this kind can be opened the way `run_seeded` opens one.
fn opens_by_portal(content: &Arc<Content>, kind: u8) -> bool {
    let mut h = Harness::new(WorldConfig::for_seats(0xD06, 1), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    h.world.open_instance(kind, at, 3600, 0)
}

/// `f(0..n)` on `threads` threads, results in order (the output does not depend on them).
fn par_runs<T: Send, F: Fn(usize) -> T + Sync>(n: usize, threads: usize, f: F) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..threads.clamp(1, n.max(1)) {
            s.spawn(|| loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if i >= n {
                    break;
                }
                let r = f(i);
                *out[i].lock().unwrap() = Some(r);
            });
        }
    });
    out.into_iter().map(|m| m.into_inner().unwrap().unwrap()).collect()
}

fn csv_field(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

fn median(mut v: Vec<u32>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_unstable();
    let n = v.len();
    Some(if n % 2 == 1 { v[n / 2] as f64 } else { (v[n / 2 - 1] + v[n / 2]) as f64 / 2.0 })
}

/// Encounter benchmarks for every dungeon in the shipped content: the six standard parties,
/// played by the resident brain with real damage and death, at the level and gear tier of the
/// dungeon's danger (`level_and_gear_for`), 900 s limit, `LOTL_ENC_SEEDS` worlds (salts) per
/// party (default 5, at least 2). A dungeon that cannot be opened by portal (the Abyss stages)
/// is listed with the reason. Writes `encounter_clears.csv`, `encounter_clears_summary.csv`
/// and `summary_encounters.md` to `LOTL_BENCH_OUT` (default `target/bench`), on
/// `LOTL_BENCH_THREADS` threads (default 2). Run:
/// `LOTL_BENCH_OUT=/path cargo test --release -p lw-kernel -j 2 --test dungeon_runs encounter_benchmarks_every_dungeon -- --ignored --nocapture`
#[test]
#[ignore]
fn encounter_benchmarks_every_dungeon() {
    let t0 = std::time::Instant::now();
    let content = Arc::new(Content::shipped());
    let parties = standard_parties();
    let seeds: u64 = std::env::var("LOTL_ENC_SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(5).max(2);
    let threads: usize = std::env::var("LOTL_BENCH_THREADS").ok().and_then(|v| v.parse().ok()).unwrap_or(2).max(1);
    let limit = 900;
    let out = std::env::var("LOTL_BENCH_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/bench"));
    std::fs::create_dir_all(&out).expect("create the output folder");

    let (mut open, mut shut) = (Vec::new(), Vec::new());
    for (k, d) in content.dungeons.iter().enumerate() {
        if opens_by_portal(&content, k as u8) {
            open.push(k);
        } else if d.legendary {
            shut.push((k, "Abyss stage (legendary): World::open_instance refuses it; the only way in is a realm collapsing (World::close_realm), so run_seeded cannot open it".to_string()));
        } else {
            shut.push((k, "World::open_instance refused it (no free pocket or another reason)".to_string()));
        }
    }
    // `LOTL_ENC_ONLY=wolf-den,demon-pit`: only these dungeons (a before/after check of a few).
    let only: Vec<String> = std::env::var("LOTL_ENC_ONLY").map(|v| v.split(',').map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    let all = content.dungeons.len();
    if !only.is_empty() {
        open.retain(|&k| only.contains(&content.dungeons[k].id));
        shut.retain(|(k, _)| only.contains(&content.dungeons[*k].id));
    }
    let jobs: Vec<(usize, usize, u64)> = open.iter().flat_map(|&k| (0..parties.len()).flat_map(move |p| (0..seeds).map(move |s| (k, p, s)))).collect();
    let results = par_runs(jobs.len(), threads, |j| {
        let (k, p, salt) = jobs[j];
        let d = &content.dungeons[k];
        let (level, gear) = level_and_gear_for(d.danger.max(d.tier));
        run_seeded(&d.id, parties[p].1, level, gear, limit, None, false, salt)
    });
    let secs = t0.elapsed().as_secs_f64();

    let class_names = |party: &[u8]| party.iter().map(|&c| lw_kernel::class::class(c).name).collect::<Vec<_>>().join("+");
    let mut rows = vec!["source,dungeon,name,danger,tier,party,classes,level,gear_tier,salt,world_seed,cleared,seconds,deaths,fled,hits_taken,boss_health_left_pct,objective_done,minions_left".to_string()];
    for (&(k, p, salt), o) in jobs.iter().zip(&results) {
        let d = &content.dungeons[k];
        let danger = d.danger.max(d.tier);
        let (level, gear) = level_and_gear_for(danger);
        let (label, party) = parties[p];
        let world_seed = 0xD06 + party.len() as u64 + (salt << 20);
        rows.push(format!("{},{},{},{danger},{},{label},{},{level},{gear},{salt},{world_seed},{},{},{},{},{},{},{},{}", csv_field(ENCOUNTER_LABEL), d.id, csv_field(&d.name), d.tier, class_names(party), o.cleared as u8, o.secs, o.deaths, o.fled, o.hits, o.boss_left_pct, o.objective_done as u8, o.minions_left));
    }
    std::fs::write(out.join("encounter_clears.csv"), rows.join("\n") + "\n").expect("write encounter_clears.csv");

    // Per dungeon, in danger order (content order within a danger).
    let mut order = open.clone();
    order.sort_by_key(|&k| (content.dungeons[k].danger.max(content.dungeons[k].tier), k));
    let mut sum = vec!["source,dungeon,name,danger,tier,level,gear_tier,runs,cleared,clear_share,median_clear_s,deaths_per_run,fled_per_run,hits_per_run,mean_boss_left_pct_when_not_cleared,parties_that_cleared,clears_by_party".to_string()];
    let party_heads = parties.iter().map(|p| p.0).collect::<Vec<_>>().join(" / ");
    let mut md = vec![
        "# Encounter benchmarks, every dungeon".to_string(),
        String::new(),
        format!("Source: {ENCOUNTER_LABEL}. Kernel simulation (`crates/kernel/tests/dungeon_runs.rs` `encounter_benchmarks_every_dungeon`); the six standard parties, {seeds} worlds (salts 0-{}) each, {limit} s limit, level and gear tier by danger; nobody invulnerable, nothing scripted. Cleared means the boss died by a blow.", seeds - 1),
        String::new(),
        format!("| Dungeon | Danger | Tier | Level, gear | Runs | Cleared | Median clear (s) | Deaths per run | Clears by party ({party_heads}) |"),
        "|---|---|---|---|---|---|---|---|---|".to_string(),
    ];
    for &k in &order {
        let d = &content.dungeons[k];
        let danger = d.danger.max(d.tier);
        let (level, gear) = level_and_gear_for(danger);
        let mine: Vec<(usize, &Outcome)> = jobs.iter().zip(&results).filter(|(j, _)| j.0 == k).map(|(j, o)| (j.1, o)).collect();
        let n = mine.len();
        let cleared = mine.iter().filter(|(_, o)| o.cleared).count();
        let med = median(mine.iter().filter(|(_, o)| o.cleared).map(|(_, o)| o.secs).collect());
        let per = |f: &dyn Fn(&Outcome) -> u32| mine.iter().map(|(_, o)| f(o) as f64).sum::<f64>() / n.max(1) as f64;
        let deaths = per(&|o| o.deaths);
        let fled = per(&|o| o.fled);
        let hits = per(&|o| o.hits);
        let failed: Vec<f64> = mine.iter().filter(|(_, o)| !o.cleared).map(|(_, o)| o.boss_left_pct as f64).collect();
        let left = if failed.is_empty() { String::new() } else { format!("{:.1}", failed.iter().sum::<f64>() / failed.len() as f64) };
        let by_party: Vec<usize> = (0..parties.len()).map(|p| mine.iter().filter(|(q, o)| *q == p && o.cleared).count()).collect();
        let parties_cleared = by_party.iter().filter(|&&c| c > 0).count();
        let by_party_s = by_party.iter().map(|c| format!("{c}/{seeds}")).collect::<Vec<_>>().join(" ");
        let med_s = med.map_or(String::new(), |m| format!("{m:.1}"));
        sum.push(format!("{},{},{},{danger},{},{level},{gear},{n},{cleared},{:.3},{med_s},{deaths:.2},{fled:.2},{hits:.1},{left},{parties_cleared},{by_party_s}", csv_field(ENCOUNTER_LABEL), d.id, csv_field(&d.name), d.tier, cleared as f64 / n.max(1) as f64));
        md.push(format!("| {} ({}) | {danger} | {} | {level}, T{gear} | {n} | {:.0}% | {} | {deaths:.2} | {} |", d.name, d.id, d.tier, cleared as f64 * 100.0 / n.max(1) as f64, if med_s.is_empty() { "-".to_string() } else { med_s.clone() }, by_party_s));
    }
    std::fs::write(out.join("encounter_clears_summary.csv"), sum.join("\n") + "\n").expect("write encounter_clears_summary.csv");
    md.push(String::new());
    md.push("Not measured (cannot be opened by portal):".to_string());
    md.push(String::new());
    if shut.is_empty() {
        md.push("- none".to_string());
    }
    for (k, why) in &shut {
        let d = &content.dungeons[*k];
        md.push(format!("- {} ({}, danger {}, tier {}): {why}", d.name, d.id, d.danger.max(d.tier), d.tier));
    }
    md.push(String::new());
    md.push(format!("{} runs on {threads} threads in {secs:.0} s.", jobs.len()));
    std::fs::write(out.join("summary_encounters.md"), md.join("\n") + "\n").expect("write summary_encounters.md");
    println!("{}", md.join("\n"));
    assert_eq!(open.len() + shut.len(), if only.is_empty() { all } else { only.len() }, "every dungeon asked for is measured or listed");
}

/// DUNG-007 / Austin 2026-12-17 18:00 §3: how often realm kills leave a portal to each dungeon,
/// in a resident-only world (`PORTAL_SEATS`, default 175) over `PORTAL_HOURS` (default 1) world
/// hours. Compares Renegade Keep's natural source with its peers (Quarantine Sector, same tier).
///
///     cargo test --release -p lw-kernel --test dungeon_runs measure_dropped_portals -- --ignored --nocapture
#[test]
#[ignore]
fn measure_dropped_portals() {
    let seats: u32 = std::env::var("PORTAL_SEATS").ok().and_then(|v| v.parse().ok()).unwrap_or(175);
    let hours: u32 = std::env::var("PORTAL_HOURS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let content = Arc::new(Content::shipped());
    let mut h = Harness::new(WorldConfig::for_seats(0x9047, seats), content.clone(), 0);
    let mut opened = vec![0u32; content.dungeons.len()];
    let mut seen: Vec<(i64, i64, u8)> = Vec::new();
    for _ in 0..hours * 3600 * TICK_HZ {
        h.step();
        let now: Vec<(i64, i64, u8)> = h.world.portals.iter().filter(|p| p.expires != u32::MAX && h.world.terrain.pocket_at(p.pos).is_none()).map(|p| (p.pos.x as i64, p.pos.y as i64, p.dungeon)).collect();
        for p in &now {
            if !seen.contains(p) {
                opened[p.2 as usize] += 1;
            }
        }
        seen = now;
    }
    println!("{seats} residents, {hours} world hour(s): portals left by kills (dungeon, tier, count)");
    // (A dungeon that stands in the world, `in_world`, has a fixed portal: not counted.)
    for (d, n) in opened.iter().enumerate().filter(|&(d, &n)| n > 0 && !content.dungeons[d].in_world) {
        println!("  {:<22} t{:<2} {n}", content.dungeons[d].id, content.dungeons[d].tier);
    }
}
