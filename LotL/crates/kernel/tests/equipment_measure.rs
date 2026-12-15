//! Measurements for the approved equipment changes (S39, 2026-12-15): long seeded kernel runs
//! behind `docs/equipment-measurements.md`. Every test here is `#[ignore]`: they measure, they
//! pin nothing (the fast tests in `equipment_*.rs` do). All numbers are for provisional
//! parameters that Austin benchmarks; nothing here finalises balance.
//!
//! Run them all (a few minutes in release):
//!
//! ```text
//! cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture --test-threads 1
//! ```
//!
//! or one at a time, by name:
//!
//! ```text
//! cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture measure_echo_chamber
//! cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture measure_rings
//! cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture measure_prospector
//! cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture measure_alchemist
//! cargo test --release -p lw-kernel --test equipment_measure -- --ignored --nocapture measure_poison_chains
//! ```
//!
//! An effect is measured against the same character in the same world with only that effect
//! taken out: a pack whose set row lacks it, installed for the run (`set::install` is global,
//! so every test holds `LOCK`). "Today" for the poison items is the pack with the S35 chain
//! limits taken out of the rows, which is exactly the code path the items took before S35
//! (`spreads` 0: a pool from each kill that is not a device's; the Vial spread 3 deep, with
//! no other limit).

mod eq_common;

use eq_common::*;
use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::harness::Harness;
use lw_kernel::item::{self, Gear};
use lw_kernel::set::{self, Proc, SetDef, Threshold};
use lw_kernel::status;
use lw_kernel::world::{Kind, World};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// `f(0..n)` on every core, results in order (`class_bench.rs` `par`).
fn par<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<Mutex<Option<T>>> = (0..n).map(|_| Mutex::new(None)).collect();
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(n.max(1));
    std::thread::scope(|s| {
        for _ in 0..cores {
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

fn mean(xs: &[f64]) -> f64 {
    if xs.is_empty() {
        0.0
    } else {
        xs.iter().sum::<f64>() / xs.len() as f64
    }
}

fn pct(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        0.0
    } else {
        (a / b - 1.0) * 100.0
    }
}

/// `content` with set `id`'s rows changed by `f`.
fn edited(content: &Content, id: &str, f: impl Fn(&mut Threshold)) -> Content {
    let mut c = content.clone();
    let s = c.sets.iter_mut().find(|s| s.id == id).unwrap_or_else(|| panic!("set {id}"));
    s.thresholds.iter_mut().for_each(f);
    c
}

fn edit_proc(content: &Content, id: &str, f: impl Fn(&mut Proc)) -> Content {
    edited(content, id, |t| {
        if let Some(p) = t.proc.as_mut() {
            f(p)
        }
    })
}

fn install(content: &Content) {
    set::install(&content.sets);
}

fn class_name(c: u8) -> &'static str {
    class(c).name
}

/// The weapon family a class's weapon belongs to, by name.
fn family(c: u8) -> &'static str {
    item::item(item::weapon(c, item::MAX_TIER)).unwrap().kind_name()
}

const ONE_TARGET: [(i32, i32); 1] = [(25, 0)];
/// The class benchmark's five-dummy cluster, 2.5 to 3.5 tiles away.
const CLUSTER: [(i32, i32); 5] = [(25, 0), (30, -6), (30, 6), (35, -3), (35, 3)];
const SECS: u32 = 30;

// ---- Echo Chamber ---------------------------------------------------------------------------

/// Echo Chamber against the same ring with its echo taken out (the effect alone) and against
/// the kit's tier-5 Health ring (what a player gives up for it), per class, one dummy and the
/// five-dummy cluster, weapon only; then ability builds (ability pressed whenever ready, mana
/// as it comes), Echo Chamber against Architect's Seal.
#[test]
#[ignore]
fn measure_echo_chamber() {
    let _l = lock();
    let (content, dk) = bench_content();
    let off = Arc::new(edited(&content, "effect-echo-chamber", |t| t.proc = None));
    let echo = gear(&content, "ring-echo-chamber");
    let seal = gear(&content, "ring-architect-s-seal");
    let with_ring = |c: u8, r: Gear| {
        let mut e = kit(c);
        e[3] = r;
        e
    };
    let run = |pack: &Arc<Content>, ring: Option<Gear>, at: &[(i32, i32)], cast: bool| -> Vec<f64> {
        par(PLAYABLE.len(), |k| {
            let c = PLAYABLE[k];
            let equip = ring.map_or(kit(c), |r| with_ring(c, r));
            dummy_dps(pack, dk, c, equip, at, SECS, cast, 7).0
        })
    };
    install(&off);
    let one_off = run(&off, Some(echo), &ONE_TARGET, false);
    let many_off = run(&off, Some(echo), &CLUSTER, false);
    let cast_off = run(&off, Some(echo), &ONE_TARGET, true);
    install(&content);
    let one_kit = run(&content, None, &ONE_TARGET, false);
    let one_on = run(&content, Some(echo), &ONE_TARGET, false);
    let many_kit = run(&content, None, &CLUSTER, false);
    let many_on = run(&content, Some(echo), &CLUSTER, false);
    let cast_kit = run(&content, None, &ONE_TARGET, true);
    let cast_on = run(&content, Some(echo), &ONE_TARGET, true);
    let cast_seal = run(&content, Some(seal), &ONE_TARGET, true);

    println!("\nEcho Chamber, weapon only, {SECS} s, T10 kit at level 20 (damage a second)");
    println!("| Class | Weapon family | One dummy: T5 ring | no echo | Echo | effect | vs T5 ring | Cluster: T5 ring | no echo | Echo | effect | vs T5 ring |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|---|");
    let mut fam: BTreeMap<&str, Vec<(f64, f64)>> = BTreeMap::new();
    for (k, &c) in PLAYABLE.iter().enumerate() {
        println!(
            "| {} | {} | {:.0} | {:.0} | {:.0} | {:+.1}% | {:+.1}% | {:.0} | {:.0} | {:.0} | {:+.1}% | {:+.1}% |",
            class_name(c),
            family(c),
            one_kit[k],
            one_off[k],
            one_on[k],
            pct(one_on[k], one_off[k]),
            pct(one_on[k], one_kit[k]),
            many_kit[k],
            many_off[k],
            many_on[k],
            pct(many_on[k], many_off[k]),
            pct(many_on[k], many_kit[k])
        );
        fam.entry(family(c)).or_default().push((pct(one_on[k], one_off[k]), pct(many_on[k], many_off[k])));
    }
    println!("\nBy weapon family (mean effect over its classes)");
    println!("| Weapon family | Classes | One dummy | Cluster |");
    println!("|---|---|---|---|");
    for (f, v) in &fam {
        println!("| {f} | {} | {:+.1}% | {:+.1}% |", v.len(), mean(&v.iter().map(|x| x.0).collect::<Vec<_>>()), mean(&v.iter().map(|x| x.1).collect::<Vec<_>>()));
    }
    let all: Vec<f64> = (0..PLAYABLE.len()).map(|k| pct(one_on[k], one_off[k])).collect();
    println!("All classes, one dummy: mean {:+.1}%, least {:+.1}%, most {:+.1}%", mean(&all), all.iter().cloned().fold(f64::MAX, f64::min), all.iter().cloned().fold(f64::MIN, f64::max));

    println!("\nAbility builds, one dummy, {SECS} s (ability whenever ready, mana as it comes; damage a second)");
    println!("| Class | T5 ring | Architect's Seal | vs T5 | Echo Chamber | vs T5 | Echo, no echo | Echo effect |");
    println!("|---|---|---|---|---|---|---|---|");
    let (mut s_gain, mut e_gain, mut seal_wins) = (Vec::new(), Vec::new(), 0);
    for (k, &c) in PLAYABLE.iter().enumerate() {
        println!(
            "| {} | {:.0} | {:.0} | {:+.1}% | {:.0} | {:+.1}% | {:.0} | {:+.1}% |",
            class_name(c),
            cast_kit[k],
            cast_seal[k],
            pct(cast_seal[k], cast_kit[k]),
            cast_on[k],
            pct(cast_on[k], cast_kit[k]),
            cast_off[k],
            pct(cast_on[k], cast_off[k])
        );
        s_gain.push(pct(cast_seal[k], cast_kit[k]));
        e_gain.push(pct(cast_on[k], cast_kit[k]));
        seal_wins += (cast_seal[k] > cast_on[k]) as u32;
    }
    println!("Mean over classes vs the T5 ring: Seal {:+.1}%, Echo Chamber {:+.1}%; the Seal does more for {seal_wins} of {} classes", mean(&s_gain), mean(&e_gain), PLAYABLE.len());
}

// ---- The rings ------------------------------------------------------------------------------

/// Ring of the Hunt (on a dummy the pack lists as a dungeon elite), Black Sun (on a dummy kept
/// Cursed), Ring of Equilibrium (stats moved and damage), Riftwalker (Slipstreams per minute,
/// now and before) and Nullguard (debuff time), each against the same ring without its effect.
#[test]
#[ignore]
fn measure_rings() {
    let _l = lock();
    let (content, dk) = bench_content();
    // The dummy counts as an elite: a dungeon lists it.
    let mut elite = (*content).clone();
    elite.dungeons[0].elites.push(dk);
    let elite = Arc::new(elite);
    let ring = |c: u8, key: &str| {
        let mut e = kit(c);
        e[3] = gear(&content, key);
        e
    };
    install(&content);
    let hunt: Vec<(f64, f64)> = par(PLAYABLE.len(), |k| {
        let c = PLAYABLE[k];
        let on = dummy_dps(&elite, dk, c, ring(c, "ring-ring-of-the-hunt"), &ONE_TARGET, SECS, false, 7).0;
        let off = dummy_dps_with(&elite, dk, c, ring(c, "ring-ring-of-the-hunt"), &ONE_TARGET, SECS, false, 7, &mut |w, id, _| w.chars[id as usize].set_fx[set::FX_ELITE] = 0).0;
        (on, off)
    });
    let curse = |w: &mut World, ms: &[usize]| {
        for &m in ms {
            status::give(&mut w.monsters[m].status, status::CURSED, 60);
        }
    };
    let sun: Vec<(f64, f64, f64)> = par(PLAYABLE.len(), |k| {
        let c = PLAYABLE[k];
        let on = dummy_dps_with(&content, dk, c, ring(c, "ring-black-sun"), &ONE_TARGET, SECS, false, 7, &mut |w, _, ms| curse(w, ms)).0;
        let off = dummy_dps_with(&content, dk, c, ring(c, "ring-black-sun"), &ONE_TARGET, SECS, false, 7, &mut |w, id, ms| {
            curse(w, ms);
            w.chars[id as usize].set_fx[set::FX_CURSED] = 0
        })
        .0;
        let plain = dummy_dps(&content, dk, c, ring(c, "ring-black-sun"), &ONE_TARGET, SECS, false, 7).0;
        (on, off, plain)
    });
    println!("\nRing of the Hunt and Black Sun, weapon only, one dummy, {SECS} s (damage a second)");
    println!("| Class | Hunt on an elite | effect off | gain | Black Sun on a Cursed dummy | effect off | gain | not Cursed |");
    println!("|---|---|---|---|---|---|---|---|");
    for (k, &c) in PLAYABLE.iter().enumerate() {
        println!("| {} | {:.0} | {:.0} | {:+.1}% | {:.0} | {:.0} | {:+.1}% | {:.0} |", class_name(c), hunt[k].0, hunt[k].1, pct(hunt[k].0, hunt[k].1), sun[k].0, sun[k].1, pct(sun[k].0, sun[k].1), sun[k].2);
    }
    println!(
        "Mean gain: Hunt {:+.1}%, Black Sun {:+.1}%",
        mean(&hunt.iter().map(|h| pct(h.0, h.1)).collect::<Vec<_>>()),
        mean(&sun.iter().map(|s| pct(s.0, s.1)).collect::<Vec<_>>())
    );

    // Equilibrium: what moves, and what it does to weapon damage and health.
    let flat = Arc::new(edited(&content, "effect-ring-of-equilibrium", |t| t.fx[set::FX_EQUAL] = 0));
    let stats_of = |pack: &Arc<Content>, c: u8| {
        let mut w = arena(pack, 3);
        let me = w.terrain.realm();
        let id = hero(&mut w, c, ring(c, "ring-ring-of-equilibrium"), 3, me);
        let ch = &w.chars[id as usize];
        (ch.stats, ch.max_hp(), ch.max_mp())
    };
    install(&flat);
    let eq_off: Vec<_> = PLAYABLE.iter().map(|&c| stats_of(&flat, c)).collect();
    let dps_off = par(PLAYABLE.len(), |k| dummy_dps(&flat, dk, PLAYABLE[k], ring(PLAYABLE[k], "ring-ring-of-equilibrium"), &ONE_TARGET, SECS, false, 7).0);
    install(&content);
    let eq_on: Vec<_> = PLAYABLE.iter().map(|&c| stats_of(&content, c)).collect();
    let dps_on = par(PLAYABLE.len(), |k| dummy_dps(&content, dk, PLAYABLE[k], ring(PLAYABLE[k], "ring-ring-of-equilibrium"), &ONE_TARGET, SECS, false, 7).0);
    const NAMES: [&str; STAT_COUNT] = ["hp", "mp", "att", "def", "spd", "dex", "vit", "wis"];
    println!("\nRing of Equilibrium (25% of the gap, at most {} points), T10 kit, half elixirs", set::EQUALIZE_MAX);
    println!("| Class | From | To | Points | Weapon damage a second | change | Health | Mana |");
    println!("|---|---|---|---|---|---|---|---|");
    for (k, &c) in PLAYABLE.iter().enumerate() {
        let (a, b) = (eq_off[k].0, eq_on[k].0);
        let from = (ATT..STAT_COUNT).find(|&s| b[s] < a[s]);
        let to = (ATT..STAT_COUNT).find(|&s| b[s] > a[s]);
        let moved = to.map_or(0, |s| b[s] as i32 - a[s] as i32);
        println!(
            "| {} | {} | {} | {moved} | {:.0} -> {:.0} | {:+.1}% | {} -> {} | {} -> {} |",
            class_name(c),
            from.map_or("-", |s| NAMES[s]),
            to.map_or("-", |s| NAMES[s]),
            dps_off[k],
            dps_on[k],
            pct(dps_on[k], dps_off[k]),
            eq_off[k].1,
            eq_on[k].1,
            eq_off[k].2,
            eq_on[k].2
        );
    }

    // Riftwalker: Slipstreams per minute of casting whenever ready, now (movement abilities)
    // and before S36 (every ability).
    let before = Arc::new(edit_proc(&content, "effect-riftwalker", |p| p.on = set::ON_ABILITY));
    let streams = |pack: &Arc<Content>, c: u8| {
        let mut w = arena(pack, 9);
        let me = w.terrain.realm();
        let id = hero(&mut w, c, ring(c, "ring-riftwalker"), 9, me);
        let kind = pack.device_id("ring-slipstream").unwrap();
        let (mut casts, mut made) = (0u32, 0u32);
        for t in 0..TICK_HZ * 60 {
            let ch = &mut w.chars[id as usize];
            (ch.mp, ch.input.ability, ch.input.reach) = (ch.max_mp(), t % 10 < 6, 12);
            (ch.pos, ch.last_pos) = (me, me);
            ch.input.aim = (t as u16).wrapping_mul(9000);
            let cd = ch.ability_cd;
            w.step();
            casts += (w.chars[id as usize].ability_cd > cd) as u32;
            made += w.devices.iter().filter(|d| d.live && d.kind == kind && d.born == w.tick).count() as u32;
        }
        (casts, made)
    };
    install(&before);
    let old: Vec<_> = par(PLAYABLE.len(), |k| streams(&before, PLAYABLE[k]));
    install(&content);
    let new: Vec<_> = par(PLAYABLE.len(), |k| streams(&content, PLAYABLE[k]));
    println!("\nRiftwalker: Slipstreams in a minute of casting whenever ready (mana kept full)");
    println!("| Class | Ability | Moves | Casts | Before S36 | Now |");
    println!("|---|---|---|---|---|---|");
    for (k, &c) in PLAYABLE.iter().enumerate() {
        let a = ability_style(c, 0);
        println!("| {} | {} | {} | {} | {} | {} |", class_name(c), a.name, if a.blink > 0 { "yes" } else { "no" }, new[k].0, old[k].1, new[k].1);
    }

    // Nullguard: a 10 s debuff, by what is worn.
    let mut w = World::new(WorldConfig::for_seats(3, 4), content.clone());
    let id = w.add_character(Kind::Visitor, 7, WIZARD);
    let (robe, stone) = (gear(&content, "robe-nullguard-vestment"), gear(&content, "ring-nullstone"));
    let base = kit(WIZARD);
    println!("\nNullguard: what a 10.0 s debuff lasts on a Wizard (T10 kit)");
    for (what, armor, r) in [("T10 robe, T5 ring", base[2], base[3]), ("Nullguard Vestment", robe, base[3]), ("Nullstone", base[2], stone), ("both: 2 pieces", robe, stone)] {
        let c = &mut w.chars[id as usize];
        c.equip = [base[0], base[1], armor, r];
        c.recompute();
        println!("- {what}: {:.1} s", c.resisted(100) as f64 / 10.0);
    }
}

// ---- Prospector -----------------------------------------------------------------------------

/// Ore and fish a working, ticks a working, and what that comes to in an hour of working
/// nodes one after another (no walking, no node waiting to come back: an upper bound), at 0
/// and 2 shipped pieces and 0 to 4 pieces of the test set (3 and 4 cannot be worn).
#[test]
#[ignore]
fn measure_prospector() {
    let _l = lock();
    const TIMES: u32 = 6000;
    let content = shipped();
    let plate = gear(&content, "plate-prospector-plate");
    let ring = gear(&content, "ring-ring-of-the-wanderer");
    let mut two = test_gear(2);
    two[2] = plate;
    two[3] = ring;
    let row = |what: &str, r: (f64, f64, f64), base: (f64, f64, f64)| {
        let per_hour = (3600 * TICK_HZ) as f64 / r.2;
        println!(
            "| {what} | {:.2} | {:+.1}% | {:.2} | {:+.1}% | {:.1} | {:.0} | {:.0} | {:+.1}% |",
            r.0,
            pct(r.0, base.0),
            r.1,
            pct(r.1, base.1),
            r.2,
            per_hour,
            per_hour * (r.0 + r.1) / 2.0,
            pct(per_hour * (r.0 + r.1), (3600 * TICK_HZ) as f64 / base.2 * (base.0 + base.1))
        );
    };
    println!("\nProspector, {TIMES} workings of a copper vein and of a fishing spot each, tier-3 tools (Knight)");
    println!("| Worn | Ore a working | vs none | Fish a working | vs none | Ticks a working | Workings an hour | Resources an hour | vs none |");
    println!("|---|---|---|---|---|---|---|---|---|");
    let plain = gathering(&content, test_gear(2), TIMES);
    row("nothing (shipped pack)", plain, plain);
    row("2 shipped pieces (Plate + Ring of the Wanderer)", gathering(&content, two, TIMES), plain);
    let pack = test_pack();
    let gear = test_gear(5);
    let base = gathering(&pack, wearing(gear, 0), TIMES);
    for n in [0, 2, 3, 4] {
        row(&format!("{n} pieces of the test set"), gathering(&pack, wearing(gear, n), TIMES), base);
    }
}

// ---- Alchemist ------------------------------------------------------------------------------

#[derive(Default, Clone, Copy)]
struct Farm {
    runs: u32,
    cleared: u32,
    secs: u64,
    char_secs: u64,
    deaths: u32,
    hits: u32,
    drinks: u32,
    used: u32,
}

impl Farm {
    fn add(&mut self, o: &Farm) {
        self.runs += o.runs;
        self.cleared += o.cleared;
        self.secs += o.secs;
        self.char_secs += o.char_secs;
        self.deaths += o.deaths;
        self.hits += o.hits;
        self.drinks += o.drinks;
        self.used += o.used;
    }
    fn per_hour(&self, n: u32) -> f64 {
        n as f64 * 3600.0 / self.char_secs.max(1) as f64
    }
}

/// `party` (class, equip) farm `dungeon` once, played by the resident brain, each carrying
/// `potions` health potions: drinks (a potion cooldown begun) and potions used up.
fn farm(content: &Arc<Content>, dungeon: &str, party: &[(u8, [Gear; 4])], level: u16, potions: u32, salt: u64) -> Farm {
    let kind = content.dungeons.iter().position(|d| d.id == dungeon).unwrap() as u8;
    let mut h = Harness::new(WorldConfig::for_seats(0xA1C + party.len() as u64 + (salt << 20), party.len() as u32), content.clone(), 0);
    h.world.sites.clear();
    let at = h.world.terrain.realm();
    assert!(h.world.open_instance(kind, at, 3600, 0));
    let slot = h.world.instances.iter().position(|i| i.open && i.dungeon == kind).unwrap();
    let inst = h.world.instances[slot];
    let entrance = h.world.terrain.pockets[slot].entrance;
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| h.world.chars[i].kind == Kind::Resident).collect();
    for (&id, &(class, equip)) in ids.iter().zip(party) {
        h.world.chars[id].class = class;
        h.world.grant_maturity(id as u32, level, equip[0] as u8);
        let c = &mut h.world.chars[id];
        c.equip = equip;
        c.elixirs = std::array::from_fn(|k| elixir_cap(class, k));
        c.recompute();
        (c.hp, c.pos, c.inv[POTION]) = (c.max_hp(), entrance, potions);
        let me = h.world.chars[id];
        h.director.brains[id].summoned(&me, &h.world.senses(), h.world.tick);
    }
    let boss = (inst.first + inst.count - 1) as usize;
    let inside = |h: &Harness| ids.iter().filter(|&&i| h.world.chars[i].online && h.world.chars[i].alive() && h.world.terrain.pocket_at(h.world.chars[i].pos) == Some(slot)).count();
    let mut out = Farm { runs: 1, ..Farm::default() };
    let mut t = 0u32;
    let mut was: Vec<(u32, i32)> = ids.iter().map(|&i| (h.world.chars[i].inv[POTION], h.world.chars[i].potion_cd as i32)).collect();
    while t < 900 * TICK_HZ && h.world.monsters[boss].respawn_at == 0 && h.world.instances[slot].open && (t < 60 || inside(&h) > 0) {
        h.step();
        t += 1;
        for (k, &i) in ids.iter().enumerate() {
            let c = &h.world.chars[i];
            // A drink: a potion cooldown begun. Used up: the potion count fell in that tick
            // (not counting what a death takes).
            let drink = was[k].1 == 0 && c.potion_cd > 0;
            out.drinks += drink as u32;
            out.used += if drink { was[k].0.saturating_sub(c.inv[POTION]) } else { 0 };
            out.char_secs += (c.alive() && h.world.terrain.pocket_at(c.pos) == Some(slot)) as u64;
            was[k] = (c.inv[POTION], c.potion_cd as i32);
        }
    }
    out.char_secs /= TICK_HZ as u64;
    out.secs = (t / TICK_HZ) as u64;
    out.cleared = (h.world.monsters[boss].respawn_at != 0 && h.world.monsters[boss].hp <= 0) as u32;
    out.deaths = ids.iter().map(|&i| h.world.chars[i].deaths).sum();
    out.hits = ids.iter().map(|&i| h.world.chars[i].hits_taken).sum();
    out
}

fn farm_many(content: &Arc<Content>, dungeon: &str, party: &[(u8, [Gear; 4])], level: u16, worlds: u64) -> Farm {
    let runs = par(worlds as usize, |s| farm(content, dungeon, party, level, 60, s as u64));
    let mut all = Farm::default();
    runs.iter().for_each(|r| all.add(r));
    all
}

fn farm_row(what: &str, f: &Farm, base: &Farm) {
    let kept = f.drinks.saturating_sub(f.used);
    println!(
        "| {what} | {}/{} | {:.0} | {:.2} | {:.1} | {:.1} | {:.1} | {:.1} | {:.1} | {:.0} | {:.0} |",
        f.cleared,
        f.runs,
        f.secs as f64 / f.runs as f64,
        f.deaths as f64 / f.runs as f64,
        f.per_hour(f.deaths),
        f.per_hour(f.hits),
        f.per_hour(f.drinks),
        f.per_hour(f.used),
        f.per_hour(kept),
        f.per_hour(kept) * town_potion_price(),
        (base.per_hour(base.used) - f.per_hour(f.used)) * town_potion_price()
    );
}

fn town_potion_price() -> f64 {
    lw_kernel::town::SHOP_POTION_PRICE as f64
}

fn alchemist_armour(content: &Content, class: u8) -> Gear {
    ["robe-alchemist-vestment", "plate-alchemist-plate", "leather-alchemist-garb"].iter().map(|k| gear(content, k)).find(|&g| item::item(g).unwrap().fits(class, item::ARMOR)).expect("an Alchemist armour")
}

/// Health potions drunk and used up an hour inside, deaths, hits and clears, for a party of
/// four farming a dungeon with the resident brain: the shipped 2 pieces at T10 (against the
/// same gear with the Alchemist row taken out), and the 2-, 3- and 4-piece test set at tier 4
/// (against the same gear with no row). Gold saved: potions not used up, at the shop price.
#[test]
#[ignore]
fn measure_alchemist() {
    let _l = lock();
    const WORLDS: u64 = 64;
    let party = [KNIGHT, PALADIN, ARCHER, MAGE];
    let shipped = Arc::new(Content::shipped());
    let none = Arc::new(edited(&shipped, "alchemist", |t| t.fx[set::FX_POTION_POWER] = 0));
    let ring = gear(&shipped, "ring-ring-of-equilibrium");
    let t10: Vec<(u8, [Gear; 4])> = party
        .iter()
        .map(|&c| {
            let t = item::MAX_TIER;
            (c, [item::weapon(c, t), item::ability(c, t), alchemist_armour(&shipped, c), ring])
        })
        .collect();
    install(&none);
    let off = farm_many(&none, "riftbloom-hollow", &t10, 20, WORLDS);
    install(&shipped);
    let on = farm_many(&shipped, "riftbloom-hollow", &t10, 20, WORLDS);
    println!("\nAlchemist farming, party of four (Knight, Paladin, Archer, Mage) played by the resident brain, {WORLDS} worlds each; per character-hour inside");
    println!("| Worn | Cleared | Seconds a run | Deaths a run | Deaths /h | Hits taken /h | Drinks /h | Used up /h | Kept /h | Gold kept /h | Gold saved /h vs no bonus |");
    println!("|---|---|---|---|---|---|---|---|---|---|---|");
    farm_row("Riftbloom Hollow, T10, Alchemist armour + Ring of Equilibrium, no Alchemist bonus", &off, &off);
    farm_row("the same, Alchemist 2 pieces (+15% potions)", &on, &off);

    // The test set at tier 4: every party member's tier-4 weapon, ability and armour and the
    // tier-4 Health ring are its pieces, so all four are worn.
    let tier = 4;
    let gear4 = |c: u8| [item::weapon(c, tier), item::ability(c, tier), item::armor(c, tier), item::ring(HP as u8, tier)];
    let mut pieces: Vec<item::DefId> = party.iter().flat_map(|&c| gear4(c).map(item::def_id)).collect();
    pieces.sort();
    pieces.dedup();
    let rows = |n: usize| -> Vec<Threshold> {
        let all = [(2u8, set::FX_POTION_POWER, 15i16), (3, set::FX_DURATION, 20), (4, set::FX_POTION_SAVE, 15)];
        all.iter()
            .take(n)
            .map(|&(p, fx, v)| {
                let mut t = Threshold { pieces: p, ..Threshold::default() };
                t.fx[fx] = v;
                t
            })
            .collect()
    };
    let pack = |n: usize| {
        let mut c = Content::shipped();
        c.sets.push(SetDef { id: "test-alchemist".into(), name: "test".into(), pieces: pieces.clone(), thresholds: rows(n), src: Default::default() });
        Arc::new(c)
    };
    let four: Vec<(u8, [Gear; 4])> = party.iter().map(|&c| (c, gear4(c))).collect();
    let mut base = Farm::default();
    for (n, what) in [(0, "Quarantine Sector, tier 4, level 12, no bonus"), (1, "the test set, 2 pieces"), (2, "3 pieces"), (3, "4 pieces")] {
        let p = pack(n);
        install(&p);
        let f = farm_many(&p, "quarantine-sector", &four, 12, WORLDS);
        if n == 0 {
            base = f;
        }
        farm_row(what, &f, &base);
    }
    install(&shipped);
}

// ---- Poison chains --------------------------------------------------------------------------

#[derive(Default, Clone, Debug)]
struct Spread {
    poisoned: u32,
    deaths: u32,
    devices: u32,
    events: u64,
    most_events: usize,
    ticks: u32,
    chains: Vec<(u32, u8, u32)>,
}

/// One character of `class` wearing `equip` kills the poisoned enemy nearest it in a field;
/// with `keep_firing` it then fires and casts at the nearest enemy for `secs`, otherwise it
/// stands while what the kill set off runs. Enemies ever Poisoned, deaths, devices placed,
/// server events (new volleys, devices placed and deaths) a tick, and each chain's size.
#[allow(clippy::too_many_arguments)]
fn spread(content: &Arc<Content>, dk: u16, class: u8, equip: [Gear; 4], side: i32, gap_x10: i32, hp: i32, secs: u32, seed: u64, keep_firing: bool) -> Spread {
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let corner = V2::new(me.x + tiles(3), me.y - tiles(side * gap_x10 / 20));
    let ms = field(&mut w, dk, corner, side, gap_x10, hp);
    let id = hero(&mut w, class, equip, seed, me);
    let first = *ms.iter().min_by_key(|&&m| w.monsters[m].pos.dist2(me)).unwrap();
    w.monsters[first].hp = 1;
    status::give(&mut w.monsters[first].status, status::POISONED, 300);
    let target = w.monsters[first].pos;
    for _ in 0..TICK_HZ * 3 {
        let c = &mut w.chars[id as usize];
        (c.input.aim, c.input.fire, c.hp) = (me.angle_to(target), true, c.max_hp());
        w.step();
        if w.monsters[first].hp <= 0 {
            break;
        }
    }
    let mut out = Spread::default();
    let mut ever: BTreeSet<usize> = BTreeSet::new();
    let mut chains: BTreeMap<u32, (u32, u8, u32)> = BTreeMap::new();
    let alive = |w: &World| ms.iter().filter(|&&m| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 0).count() as u32;
    let alive0 = alive(&w);
    for _ in 0..secs * TICK_HZ {
        let near = ms.iter().filter(|&&m| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 0).min_by_key(|&&m| w.monsters[m].pos.dist2(me)).copied();
        let c = &mut w.chars[id as usize];
        (c.hp, c.mp, c.pos, c.last_pos) = (c.max_hp(), c.max_mp(), me, me);
        let firing = keep_firing && near.is_some();
        (c.input.fire, c.input.ability) = (firing, firing);
        if let Some(m) = near.filter(|_| firing) {
            let p = w.monsters[m].pos;
            let c = &mut w.chars[id as usize];
            c.input.aim = me.angle_to(p);
            c.input.reach = ((p.dist2(me) as u64).isqrt() as Fx * 4 / ONE).clamp(1, 255) as u8;
        }
        let before = alive(&w);
        w.step();
        let placed = w.devices.iter().filter(|d| d.live && d.born == w.tick).count();
        let died = before.saturating_sub(alive(&w)) as usize;
        let ev = w.new_volleys.len() + placed + died;
        (out.events, out.most_events, out.ticks) = (out.events + ev as u64, out.most_events.max(ev), out.ticks + 1);
        out.devices += placed as u32;
        for &m in &ms {
            if w.monsters[m].status[status::POISONED as usize] > 0 {
                ever.insert(m);
            }
        }
        for (&k, ch) in &w.chains {
            chains.insert(k, (ch.infected as u32, ch.deepest, ch.devices as u32));
        }
    }
    out.poisoned = ever.len() as u32;
    out.deaths = alive0 - alive(&w);
    out.chains = chains.into_values().collect();
    out
}

fn quantiles(mut xs: Vec<u32>) -> String {
    if xs.is_empty() {
        return "-".into();
    }
    xs.sort();
    let q = |f: f64| xs[((xs.len() - 1) as f64 * f).round() as usize];
    format!("{} / {} / {} / {}", xs[0], q(0.5), q(0.9), xs[xs.len() - 1])
}

/// Chain size distribution for The Black Plague (4 pieces), Widow's Tear and the Vial of
/// Black Rot, with the S35 safeguards and as today (the limits taken out), over fields of
/// different density and toughness and several worlds; then a character that keeps fighting
/// in the field for 30 s, for server events a tick.
#[test]
#[ignore]
fn measure_poison_chains() {
    let _l = lock();
    const WORLDS: u64 = 8;
    let (content, dk) = bench_content();
    let today = {
        let mut c = (*content).clone();
        for id in ["the-black-plague", "effect-widow-s-tear"] {
            c = edit_proc(&c, id, |p| (p.spreads, p.chain_targets, p.chain_total, p.chain_keep_pct) = (0, 0, 0, 100));
        }
        c = edit_proc(&c, "effect-vial-of-black-rot", |p| (p.chain_targets, p.chain_total) = (0, 0));
        Arc::new(c)
    };
    let items: Vec<(&str, [Gear; 4])> = vec![
        ("The Black Plague (4)", set_kit(&content, ASSASSIN, "the-black-plague")),
        ("Widow's Tear", {
            let mut e = kit(ASSASSIN);
            e[1] = gear(&content, "poison-widow-s-tear");
            e
        }),
        ("Vial of Black Rot", {
            let mut e = kit(ASSASSIN);
            e[1] = gear(&content, "poison-vial-of-black-rot");
            e
        }),
    ];
    let fields: [(&str, i32, i32, i32); 4] =
        [("14x14, 0.9 tiles apart, 400 health", 14, 9, 400), ("16x16, 0.6 apart, 60 health", 16, 6, 60), ("12x12, 1.5 apart, 400 health", 12, 15, 400), ("24x24, 0.8 apart, 200 health", 24, 8, 200)];
    println!("\nPoison chains after one kill, 25 s, {WORLDS} worlds (Assassin, T10 kit). Quantiles: least / median / 90th / most");
    println!("| Item | Field | Rules | Enemies poisoned | Deaths | Devices | Chain size (infected) | Deepest | Most events a tick | Mean events a tick |");
    println!("|---|---|---|---|---|---|---|---|---|---|");
    for (name, equip) in &items {
        for &(fname, side, gap, hp) in &fields {
            for (rules, pack) in [("today", &today), ("S35", &content)] {
                install(pack);
                let runs = par(WORLDS as usize, |s| spread(pack, dk, ASSASSIN, *equip, side, gap, hp, 25, 100 + s as u64, false));
                let chain_sizes: Vec<u32> = runs.iter().flat_map(|r| r.chains.iter().map(|c| c.0)).collect();
                let deepest = runs.iter().flat_map(|r| r.chains.iter().map(|c| c.1)).max().unwrap_or(0);
                println!(
                    "| {name} | {fname} | {rules} | {} | {} | {} | {} | {} | {} | {:.2} |",
                    quantiles(runs.iter().map(|r| r.poisoned).collect()),
                    quantiles(runs.iter().map(|r| r.deaths).collect()),
                    quantiles(runs.iter().map(|r| r.devices).collect()),
                    quantiles(chain_sizes),
                    if deepest == 0 { "-".to_string() } else { deepest.to_string() },
                    runs.iter().map(|r| r.most_events).max().unwrap(),
                    runs.iter().map(|r| r.events as f64 / r.ticks as f64).sum::<f64>() / runs.len() as f64
                );
            }
        }
    }
    println!("\nThe same character fighting on for 30 s (weapon and ability at the nearest enemy), 24x24 field, 0.8 tiles apart, 200 health, {WORLDS} worlds");
    println!("| Item | Rules | Enemies poisoned | Deaths | Devices | Chains | Largest chain | Most events a tick | Mean events a tick |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for (name, equip) in &items {
        for (rules, pack) in [("today", &today), ("S35", &content)] {
            install(pack);
            let runs = par(WORLDS as usize, |s| spread(pack, dk, ASSASSIN, *equip, 24, 8, 200, 30, 200 + s as u64, true));
            println!(
                "| {name} | {rules} | {} | {} | {} | {} | {} | {} | {:.2} |",
                quantiles(runs.iter().map(|r| r.poisoned).collect()),
                quantiles(runs.iter().map(|r| r.deaths).collect()),
                quantiles(runs.iter().map(|r| r.devices).collect()),
                quantiles(runs.iter().map(|r| r.chains.len() as u32).collect()),
                runs.iter().flat_map(|r| r.chains.iter().map(|c| c.0)).max().map_or("-".into(), |v| v.to_string()),
                runs.iter().map(|r| r.most_events).max().unwrap(),
                runs.iter().map(|r| r.events as f64 / r.ticks as f64).sum::<f64>() / runs.len() as f64
            );
        }
    }
    install(&content);
}
