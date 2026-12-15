//! The six signature unique items measured (Austin's "Protocol 107 Completion Review and
//! Balancing Authorization", section 5; S43, 2026-12-15): Vial of Black Rot, Event Horizon,
//! Realitybreaker, The Origin, Mantle of Creation and Architect's Seal.
//!
//! The fast tests (run by default) pin how the six behave together: internal cooldowns hold,
//! nothing recurses, every device's damage and kill is its owner's exactly once, attack procs
//! count weapon attacks and never Echo Chamber's echoes, the ability procs (The Origin,
//! Architect's Seal, Mantle of Creation) stack without feeding each other, the Vial keeps the
//! shared contagion safeguards beside other poison items, pets and enchantments, and two
//! wearers together keep their own chains and credit.
//!
//! The `#[ignore]` tests are the measurements behind `docs/unique-utility.md`. They pin
//! nothing. Every number is for the provisional parameters in `docs/unique-rewards.md`; none
//! is approved balance. Run them one at a time by name (two threads on a loaded 4-core
//! machine; the output is the same on every machine and thread count):
//!
//! ```text
//! LOTL_BENCH_THREADS=2 cargo test --release -p lw-kernel -j 2 --test unique_utility -- --ignored --nocapture --test-threads 1 measure_damage
//! ```
//!
//! - `measure_damage`: about 25 minutes (the Seal's 20 classes take half). `LOTL_UNIQUES=5`
//!   (indices 0-5 in `UNIQUES` order) and `LOTL_CLASSES=Ninja` narrow it.
//! - `measure_vial_fields`, `measure_pull`, `measure_group`, `measure_survival`,
//!   `measure_bosses`, `measure_horizon_survival`: under 2 minutes each.
//! - `probe`: the facts the tables are read with.
//! - `expect_event_horizon_not_to_raise_damage_taken`: an expectation that fails because of
//!   the survival harness's leash, not the staff (docs/unique-utility.md section 4.2); the
//!   fast `event_horizon_lowers_damage_taken_in_a_held_fight` pins the explanation.
//!
//! Comparisons are fair: the same character (class, level 20, half of every elixir), the
//! same world seed and the same dummies, with only the item in the unique's slot changed.
//! "Effect off" is the unique with its proc taken out of its row (its stats and resistance
//! kept), installed for the run; `set::install` is global, so every test here holds `LOCK`.

mod eq_common;

use eq_common::*;
use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear};
use lw_kernel::pet::{Book, Pet, Skill, POUNCE, VOLLEY};
use lw_kernel::set::{self, Threshold};
use lw_kernel::status;
use lw_kernel::world::{devices::V_DEVICE, Command, World};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

static LOCK: Mutex<()> = Mutex::new(());

fn lock() -> std::sync::MutexGuard<'static, ()> {
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

// ---- The six ----------------------------------------------------------------------------------

/// (name, item key, effect row, device row).
const UNIQUES: [(&str, &str, &str, &str); 6] = [
    ("Vial of Black Rot", "poison-vial-of-black-rot", "effect-vial-of-black-rot", "ut-black-rot"),
    ("Event Horizon", "staff-event-horizon", "effect-event-horizon", "ut-singularity"),
    ("Realitybreaker", "greatsword-realitybreaker", "effect-realitybreaker", "ut-dimensional-fracture"),
    ("The Origin", "orb-the-origin", "effect-the-origin", "ut-temporal-anomaly"),
    ("Mantle of Creation", "robe-mantle-of-creation", "effect-mantle-of-creation", "ut-creation-pulse"),
    ("Architect's Seal", "ring-architect-s-seal", "effect-architect-s-seal", "ut-architect-echo"),
];
const VIAL: usize = 0;
const HORIZON: usize = 1;
const BREAKER: usize = 2;
const ORIGIN: usize = 3;
const MANTLE: usize = 4;
const SEAL: usize = 5;

fn ugear(content: &Content, u: usize) -> Gear {
    gear(content, UNIQUES[u].1)
}

fn udevice(content: &Content, u: usize) -> u16 {
    content.device_id(UNIQUES[u].3).unwrap_or_else(|| panic!("device {}", UNIQUES[u].3))
}

fn slot_of(g: Gear) -> u8 {
    item::item(g).unwrap().slot
}

/// Every playable class that can wear `g`.
fn wearers(g: Gear) -> Vec<u8> {
    let it = item::item(g).unwrap();
    PLAYABLE.iter().copied().filter(|&c| it.fits(c, it.slot)).collect()
}

/// The T10 kit with `g` in its slot.
fn with(class: u8, g: Gear) -> [Gear; 4] {
    let mut e = kit(class);
    e[slot_of(g) as usize] = g;
    e
}

/// `content` with effect row `id`'s proc taken out (stats and resistance kept).
fn proc_off(content: &Content, id: &str) -> Content {
    let mut c = content.clone();
    let s = c.sets.iter_mut().find(|s| s.id == id).unwrap_or_else(|| panic!("set {id}"));
    s.thresholds.iter_mut().for_each(|t: &mut Threshold| t.proc = None);
    c
}

fn install(content: &Content) {
    set::install(&content.sets);
}

fn class_name(c: u8) -> &'static str {
    class(c).name
}

fn item_name(g: Gear) -> String {
    item::item(g).map_or("-".into(), |i| i.name())
}

// ---- Small helpers ----------------------------------------------------------------------------

/// Threads for the measurements: `LOTL_BENCH_THREADS` (default 2; the machine is shared).
fn threads() -> usize {
    std::env::var("LOTL_BENCH_THREADS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(2).max(1)
}

/// `f(0..n)` on `threads()` threads, results in order.
fn par<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<Mutex<Option<T>>> = (0..n).map(|_| Mutex::new(None)).collect();
    std::thread::scope(|s| {
        for _ in 0..threads().min(n.max(1)) {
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

fn births(w: &World, kind: u16) -> usize {
    w.devices.iter().filter(|d| d.live && d.kind == kind && d.born == w.tick).count()
}

/// A world (the bench arena) with one character of `class` wearing `equip` at the realm's
/// middle, and held, never-dying dummies at `at` (tenths of a tile from it).
fn stage(content: &Arc<Content>, dk: u16, class: u8, equip: [Gear; 4], at: &[(i32, i32)], seed: u64) -> (World, u32, V2, Vec<usize>, Vec<V2>) {
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let id = hero(&mut w, class, equip, seed, me);
    let pos: Vec<V2> = at.iter().map(|&(x, y)| V2::new(me.x + tenths(x), me.y + tenths(y))).collect();
    let ms: Vec<usize> = pos.iter().map(|&p| dummy(&mut w, dk, 13, p)).collect();
    (w, id, me, ms, pos)
}

/// Aim, fire and (with `cast`) cast at `p` from `me`.
fn aim_at(w: &mut World, id: u32, me: V2, p: V2, fire: bool, cast: bool) {
    let c = &mut w.chars[id as usize];
    c.input.aim = me.angle_to(p);
    c.input.reach = ((p.dist2(me) as u64).isqrt() as Fx * 4 / ONE).clamp(1, 255) as u8;
    (c.input.fire, c.input.ability) = (fire, cast);
}

const ONE_TARGET: [(i32, i32); 1] = [(25, 0)];
/// The class benchmark's five-dummy cluster, 2.5 to 3.5 tiles away.
const CLUSTER: [(i32, i32); 5] = [(25, 0), (30, -6), (30, 6), (35, -3), (35, 3)];

// =================================================================================================
// Fast tests: interactions
// =================================================================================================

/// At most one contagion is ever worn: every proc that spreads (Vial of Black Rot, Widow's
/// Tear, The Black Plague's 4 pieces) needs a piece in the ability slot, so no character can
/// run two chains at once, however it mixes them.
#[test]
fn every_contagion_needs_the_ability_slot() {
    let _l = lock();
    let content = shipped();
    let mut seen = Vec::new();
    for s in &content.sets {
        for t in s.thresholds.iter().filter(|t| t.proc.as_ref().is_some_and(|p| p.spreads > 0)) {
            // Slots its pieces can fill, apart from the ability slot.
            let mut other: BTreeSet<u8> = BTreeSet::new();
            let mut ability = false;
            for &d in &s.pieces {
                let it = item::item(item::def_gear(d)).unwrap();
                if it.slot == item::ABILITY {
                    ability = true;
                } else {
                    other.insert(it.slot);
                }
            }
            assert!(ability && (other.len() as u8) < t.pieces, "{}: its {}-piece contagion can be worn without the ability slot", s.id, t.pieces);
            seen.push(s.id.clone());
        }
    }
    println!("contagions: {seen:?}");
    assert!(seen.iter().any(|s| s == "effect-vial-of-black-rot") && seen.len() >= 3);
}

/// The Vial worn with three pieces of The Black Plague (the most poison an Assassin can wear
/// with it) in a dense field: the only chains are the Vial's, each within the shared
/// safeguards (3 deep, 64 infections), and every death is credited once.
#[test]
fn black_rot_keeps_the_shared_safeguards_beside_black_plague_pieces() {
    let _l = lock();
    let (content, dk) = bench_content();
    let vial = ugear(&content, VIAL);
    let mut equip = set_kit(&content, ASSASSIN, "the-black-plague");
    equip[item::ABILITY as usize] = vial;
    let worn = set::bonus(&equip);
    assert_eq!(worn.procs.iter().filter(|p| p.0.spreads > 0).count(), 1, "one contagion worn");
    let (w, run) = run_field(&content, dk, &[(ASSASSIN, equip)], 16, 6, 60, 12, 31);
    println!("{run:?}; chains {:?}", w.chains.values().map(|c| (c.infected, c.deepest, c.devices, c.refused)).collect::<Vec<_>>());
    assert!(!w.chains.is_empty(), "a chain ran");
    for ch in w.chains.values() {
        assert_eq!(ch.piece, item::def_id(vial), "only the Vial spreads");
        assert!(ch.infected <= 64 && ch.deepest <= 3, "within the safeguards: {} infected, {} deep", ch.infected, ch.deepest);
    }
    assert_eq!(run.kills, run.deaths, "each death credited once");
}

/// Two Vial wearers in one field: each chain is one wearer's, each within the limits, and
/// every death is credited to exactly one of them.
#[test]
fn two_vial_wearers_keep_their_own_chains() {
    let _l = lock();
    let (content, dk) = bench_content();
    let e = with(ASSASSIN, ugear(&content, VIAL));
    let (w, run) = run_field(&content, dk, &[(ASSASSIN, e), (ASSASSIN, e)], 16, 6, 60, 12, 37);
    let owners: BTreeSet<u32> = w.chains.values().map(|c| c.owner).collect();
    println!("{run:?}; owners {owners:?}");
    assert!(owners.len() == 2, "both started a chain of their own");
    assert!(w.chains.values().all(|c| c.infected <= 64 && c.deepest <= 3));
    assert_eq!(run.kills, run.deaths, "each death credited once");
}

/// Event Horizon and Realitybreaker count weapon attacks, never Echo Chamber's echoes (or
/// anything else): worn together, the devices come on every 4th and every 3rd attack
/// exactly, while the echoes still fly every 4th attack.
#[test]
fn attack_procs_count_attacks_not_echoes() {
    let _l = lock();
    let (content, dk) = bench_content();
    let echo = gear(&content, "ring-echo-chamber");
    for (u, every, class) in [(HORIZON, 4u32, WIZARD), (BREAKER, 3, DEATH_KNIGHT)] {
        let mut equip = with(class, ugear(&content, u));
        equip[3] = echo;
        let kind = udevice(&content, u);
        let (mut w, id, me, ms, pos) = stage(&content, dk, class, equip, &ONE_TARGET, 5);
        let wshot = |w: &World| w.new_volleys.iter().filter(|v| v.owner == id && v.flags & V_DEVICE != 0 && v.dmg > 0 && v.count > 0).count();
        let (mut shots, mut made, mut echoes) = (0u32, 0u32, 0u32);
        for _ in 0..TICK_HZ * 12 {
            aim_at(&mut w, id, me, pos[0], true, false);
            let s0 = w.chars[id as usize].shots;
            w.step();
            refill(&mut w, &ms, &pos);
            shots += w.chars[id as usize].shots - s0;
            made += births(&w, kind) as u32;
            // Echo Chamber's echoes: device volleys of the weapon's own shot.
            echoes += w.new_volleys.iter().filter(|v| v.owner == id && v.flags & V_DEVICE != 0 && v.count > 0 && w.devices.iter().all(|d| !d.live || d.pos != v.origin)).count() as u32;
            let _ = wshot(&w);
        }
        println!("{}: {shots} attacks, {made} devices, {echoes} device volleys", UNIQUES[u].0);
        assert!(shots >= 12, "it attacked");
        assert_eq!(made, shots / every, "one device every {every} attacks, echoes not counted");
        assert!(echoes >= shots / 4 - 1, "the echoes flew ({echoes})");
    }
}

/// The most procs one character can wear: a Mage with Event Horizon, The Origin, Mantle of
/// Creation and Architect's Seal, attacking and casting as fast as anything could let it (the
/// ability's cooldown wiped every other tick, mana kept full) for 20 s. Each device comes only
/// from its own trigger and never from another device: a Temporal Anomaly every 2nd cast, a
/// Singularity every 4th attack, a Pulse of Creation every 300 mana, and at most one
/// Architect's Echo in 4 s.
#[test]
fn four_uniques_on_one_mage_never_feed_each_other() {
    let _l = lock();
    let (content, dk) = bench_content();
    let mut equip = kit(MAGE);
    for u in [HORIZON, ORIGIN, MANTLE, SEAL] {
        let g = ugear(&content, u);
        assert!(item::item(g).unwrap().fits(MAGE, slot_of(g)), "a Mage wears {}", UNIQUES[u].0);
        equip[slot_of(g) as usize] = g;
    }
    let (mut w, id, me, ms, pos) = stage(&content, dk, MAGE, equip, &CLUSTER, 9);
    let kinds: Vec<u16> = [HORIZON, ORIGIN, MANTLE, SEAL].iter().map(|&u| udevice(&content, u)).collect();
    let (cost, _) = w.tune.ability_cost(item::ability_cost(MAGE, equip[1]));
    let (mut casts, mut shots) = (0u32, 0u32);
    let mut made = [0u32; 4];
    let mut echo_at = Vec::new();
    for _ in 0..TICK_HZ * 20 {
        {
            let c = &mut w.chars[id as usize];
            (c.mp, c.hp) = (c.max_mp(), c.max_hp());
            if w.tick % 2 == 0 {
                c.ability_cd = 0;
            }
        }
        let ready = w.chars[id as usize].ability_cd == 0;
        aim_at(&mut w, id, me, pos[0], true, ready);
        let (cd0, s0) = (w.chars[id as usize].ability_cd, w.chars[id as usize].shots);
        w.step();
        refill(&mut w, &ms, &pos);
        let cast = w.chars[id as usize].ability_cd > cd0;
        let shot = w.chars[id as usize].shots - s0;
        casts += cast as u32;
        shots += shot;
        for (k, &kind) in kinds.iter().enumerate() {
            let n = births(&w, kind) as u32;
            made[k] += n;
            match k {
                0 => assert!(n == 0 || shot > 0, "a Singularity only on an attack"),
                1 | 2 => assert!(n == 0 || cast, "{} only on a cast", UNIQUES[[ORIGIN, MANTLE][k - 1]].0),
                _ => {
                    assert!(n == 0 || cast, "an Architect's Echo only on a cast");
                    if n > 0 {
                        echo_at.push(w.tick);
                    }
                }
            }
        }
        assert!(w.devices.iter().filter(|d| d.live).all(|d| d.owner == id), "every device is the Mage's");
    }
    println!("{casts} casts ({cost} mana each), {shots} attacks; Singularities {}, Anomalies {}, Pulses {}, Echoes {} at {echo_at:?}", made[0], made[1], made[2], made[3]);
    assert!(casts > 40 && shots > 20);
    assert_eq!(made[0], shots / 4, "a Singularity every 4th attack");
    assert_eq!(made[1], casts / 2, "an Anomaly every 2nd cast");
    assert_eq!(made[2], casts * cost as u32 / 300, "a Pulse every 300 mana");
    assert!(echo_at.windows(2).all(|p| p[1] - p[0] >= 120), "never two Echoes in 4 s");
    assert!(made[3] >= 4 && made[3] as usize <= 20 * TICK_HZ as usize / 120 + 1);
}

/// The Seal's 4 s cooldown is kept per piece by the server and outlasts taking the ring off
/// and putting it on again; Mantle of Creation's mana count empties when the robe comes off.
#[test]
fn the_seal_cooldown_outlasts_a_swap() {
    let _l = lock();
    let (content, dk) = bench_content();
    let seal = ugear(&content, SEAL);
    let (mut w, id, me, ms, pos) = stage(&content, dk, PRIEST_CLASS, with(PRIEST_CLASS, seal), &ONE_TARGET, 3);
    let kind = udevice(&content, SEAL);
    let mut at = Vec::new();
    for t in 0..TICK_HZ * 6 {
        {
            let c = &mut w.chars[id as usize];
            (c.mp, c.hp, c.ability_cd) = (c.max_mp(), c.max_hp(), 0);
            // Off and on again every half second.
            if t % 15 == 7 {
                c.equip[3] = item::ring(HP as u8, 5);
                c.recompute();
                c.equip[3] = seal;
                c.recompute();
            }
        }
        aim_at(&mut w, id, me, pos[0], false, true);
        w.step();
        refill(&mut w, &ms, &pos);
        if births(&w, kind) > 0 {
            at.push(w.tick);
        }
    }
    println!("echoes at {at:?}");
    assert!(at.len() >= 2 && at.windows(2).all(|p| p[1] - p[0] >= 120), "the swaps never reset it");
}

/// A charged ability (the Ninja's Star Throw: hold to run, let go to throw) counts as a cast
/// when it is let go, so it answers Architect's Seal then, once a throw. (`bench` holds such
/// an ability to full and lets it go; holding it down every tick would never throw.)
#[test]
fn a_released_star_answers_the_seal() {
    let _l = lock();
    let (content, dk) = bench_content();
    let seal = ugear(&content, SEAL);
    let (mut w, id, me, ms, pos) = stage(&content, dk, NINJA, with(NINJA, seal), &ONE_TARGET, 3);
    let kind = udevice(&content, SEAL);
    let (mut echoes, mut throws) = (0, 0);
    for t in 0..TICK_HZ * 30 {
        {
            let c = &mut w.chars[id as usize];
            (c.mp, c.hp) = (c.max_mp(), c.max_hp());
            (c.pos, c.last_pos) = (me, me);
        }
        // Hold 2 s, let go for 3 s (longer than the Seal's 4 s cooldown in all), again.
        let hold = t % 150 < 60;
        if t % 150 == 60 {
            throws += 1;
        }
        aim_at(&mut w, id, me, pos[0], false, hold);
        w.step();
        refill(&mut w, &ms, &pos);
        echoes += births(&w, kind);
    }
    println!("{throws} throws, {echoes} echoes");
    assert_eq!(echoes, throws, "one echo a throw, on letting go");
}

/// Device damage is not a weapon hit: none of the six's devices takes the weapon's or ring's
/// on-hit enchantments (here Life Steal and Critical, from a set's effects), while the
/// wearer's own weapon hit does.
#[test]
fn device_damage_takes_no_weapon_enchantments() {
    let _l = lock();
    let (content, dk) = bench_content();
    // Mantle of Creation's Pulse does no damage; its heal is the group test's.
    for u in [VIAL, HORIZON, BREAKER, ORIGIN, SEAL] {
        let g = ugear(&content, u);
        let class = wearers(g)[0];
        let kind = udevice(&content, u);
        // Health after the device alone, with and without Life Steal; damage with and without Crit.
        let run = |steal: bool, fire: bool| -> (i32, i64) {
            let (mut w, id, me, ms, pos) = stage(&content, dk, class, with(class, g), &ONE_TARGET, 11);
            if !fire {
                w.deploy(id, kind, pos[0], 5000, item::def_id(g)).expect("placed");
            }
            let (mut done, mut healed) = (0, 0);
            for _ in 0..TICK_HZ * 3 {
                let c = &mut w.chars[id as usize];
                c.hp = c.max_hp() / 2;
                if steal {
                    (c.set_fx[set::fx_of(item::Effect::LifeSteal).unwrap()], c.set_fx[set::fx_of(item::Effect::Crit).unwrap()]) = (50, 100);
                }
                aim_at(&mut w, id, me, pos[0], fire, false);
                w.step();
                done += refill(&mut w, &ms, &pos);
                healed += w.chars[id as usize].hp - w.chars[id as usize].max_hp() / 2;
            }
            (healed, done)
        };
        let (dev_on, dev_off) = (run(true, false), run(false, false));
        println!("{}: device alone: healed {} / {} damage with the enchantments, {} / {} without", UNIQUES[u].0, dev_on.0, dev_on.1, dev_off.0, dev_off.1);
        assert!(dev_off.1 > 0, "the device hurt");
        assert_eq!(dev_on, dev_off, "{}: no enchantment on device damage", UNIQUES[u].0);
        if u == BREAKER {
            let (hit_on, hit_off) = (run(true, true), run(false, true));
            assert!(hit_on.0 > hit_off.0 && hit_on.1 > hit_off.1, "the weapon's own hit does take them");
        }
    }
}

/// Pets are their owner's own blows, never devices: a pet's kill of a Poisoned enemy starts
/// Black Rot (as the wearer's kill would), and a pet's volleys are never attacks, so they
/// open no Singularity.
#[test]
fn pets_start_black_rot_but_open_no_singularity() {
    let _l = lock();
    let (content, dk) = bench_content();
    let pet = |kind: u8| Pet { species: 5, rarity: 2, level: 3, skills: [Skill { kind, quality: 80 }, Skill::default(), Skill::default()] };
    // The Vial: the pet pounces on a Poisoned enemy at 1 health.
    let (mut w, id, _, _, _) = stage(&content, dk, ASSASSIN, with(ASSASSIN, ugear(&content, VIAL)), &[], 13);
    w.restore_pets(id, Book { pets: vec![pet(POUNCE)], active: Some(0), ..Book::default() }, 0);
    let me = w.chars[id as usize].pos;
    let m = spawn(&mut w, dk, 1, V2::new(me.x + tiles(2), me.y));
    (w.monsters[m].hp, w.monsters[m].stun_until) = (1, u32::MAX);
    status::give(&mut w.monsters[m].status, status::POISONED, 600);
    w.monsters[m].dot = 0;
    let rot = udevice(&content, VIAL);
    let mut rots = 0;
    // The device a kill leaves is placed in the next tick's step: run on a little after it.
    let mut after = 0;
    for _ in 0..TICK_HZ * 10 {
        w.chars[id as usize].input.fire = false;
        w.step();
        rots += births(&w, rot);
        after += (w.monsters[m].respawn_at != 0) as u32;
        if after > 3 {
            break;
        }
    }
    assert!(w.monsters[m].respawn_at != 0, "the pet killed it");
    println!("pet kill of a Poisoned enemy: {rots} Black Rot, {} kills", w.chars[id as usize].kills);
    assert_eq!(rots, 1, "a pet's kill starts Black Rot, as its owner's would");
    assert_eq!(w.chars[id as usize].kills, 1, "the kill is the owner's");
    // The same kill by a device (an Architect's Echo, which an Assassin with the Vial may also
    // wear) starts nothing: device kills never start a contagion.
    let (mut w, id, _, _, _) = stage(&content, dk, ASSASSIN, { let mut e = with(ASSASSIN, ugear(&content, VIAL)); e[3] = ugear(&content, SEAL); e }, &[], 13);
    let me = w.chars[id as usize].pos;
    let m = spawn(&mut w, dk, 1, V2::new(me.x + tiles(3), me.y));
    (w.monsters[m].hp, w.monsters[m].stun_until) = (1, u32::MAX);
    status::give(&mut w.monsters[m].status, status::POISONED, 600);
    w.deploy(id, udevice(&content, SEAL), w.monsters[m].pos, 500, item::def_id(ugear(&content, SEAL))).expect("placed");
    let mut rots = 0;
    for _ in 0..TICK_HZ * 3 {
        w.chars[id as usize].input.fire = false;
        w.step();
        rots += births(&w, rot);
    }
    assert!(w.monsters[m].respawn_at != 0, "the echo killed it");
    assert_eq!((rots, w.chars[id as usize].kills), (0, 1), "a device's kill starts no Black Rot, and is still the owner's kill");

    // Event Horizon: the pet fires for 10 s, the wearer never does.
    let (mut w, id, _, ms, pos) = stage(&content, dk, WIZARD, with(WIZARD, ugear(&content, HORIZON)), &[(30, 0)], 13);
    w.restore_pets(id, Book { pets: vec![pet(VOLLEY)], active: Some(0), ..Book::default() }, 0);
    let sing = udevice(&content, HORIZON);
    let (mut made, mut done) = (0, 0);
    for _ in 0..TICK_HZ * 10 {
        w.chars[id as usize].input.fire = false;
        w.step();
        done += refill(&mut w, &ms, &pos);
        made += births(&w, sing);
    }
    assert!(done > 0, "the pet fought");
    assert_eq!(made, 0, "no Singularity from a pet's volleys");
}

/// Two players: every device's damage, kill and support credit is its owner's, once. A Mage
/// (The Origin, Architect's Seal, Event Horizon) and a Death Knight (Realitybreaker) clear a
/// tight pack together; every death is one kill, every live device belongs to one of them,
/// and each has hurt the pack.
#[test]
fn two_wearers_split_kills_once() {
    let _l = lock();
    let (content, dk) = bench_content();
    let mut mage = kit(MAGE);
    for u in [HORIZON, ORIGIN, SEAL] {
        mage[slot_of(ugear(&content, u)) as usize] = ugear(&content, u);
    }
    let knight = with(DEATH_KNIGHT, ugear(&content, BREAKER));
    let mut w = arena(&content, 41);
    let me = w.terrain.realm();
    let a = hero(&mut w, MAGE, mage, 41, V2::new(me.x, me.y - tiles(1)));
    let b = hero(&mut w, DEATH_KNIGHT, knight, 42, V2::new(me.x, me.y + tiles(1)));
    let pack = field(&mut w, dk, V2::new(me.x + tiles(3), me.y - tiles(1)), 3, 8, 6000);
    let mut owners = BTreeSet::new();
    for _ in 0..TICK_HZ * 40 {
        let near = pack.iter().copied().filter(|&m| w.monsters[m].respawn_at == 0).min_by_key(|&m| w.monsters[m].pos.dist2(me));
        let Some(m) = near else { break };
        let p = w.monsters[m].pos;
        for id in [a, b] {
            let at = w.chars[id as usize].pos;
            aim_at(&mut w, id, at, p, true, true);
            let c = &mut w.chars[id as usize];
            c.hp = c.max_hp();
        }
        w.step();
        owners.extend(w.devices.iter().filter(|d| d.live).map(|d| d.owner));
    }
    let deaths = pack.iter().filter(|&&m| w.monsters[m].respawn_at != 0).count() as u32;
    let kills = w.chars[a as usize].kills + w.chars[b as usize].kills;
    println!("deaths {deaths}, kills Mage {} + Death Knight {}, device owners {owners:?}", w.chars[a as usize].kills, w.chars[b as usize].kills);
    assert_eq!(deaths as usize, pack.len(), "the pack fell");
    assert_eq!(kills, deaths, "each death is one kill");
    assert!(owners.iter().all(|&o| o == a || o == b) && owners.len() == 2);
}

/// Group effects: a Pulse of Creation heals and armours every ally within 4 tiles (and the
/// wearer), not one 6 tiles off, and credits the wearer with support; a Singularity never
/// moves a boss; The Origin's Exposed makes an ally's hits land harder.
#[test]
fn group_effects_reach_allies_in_range() {
    let _l = lock();
    let (content, dk) = bench_content();
    let robe = ugear(&content, MANTLE);
    let mut w = arena(&content, 17);
    let me = w.terrain.realm();
    let id = hero(&mut w, PRIEST_CLASS, with(PRIEST_CLASS, robe), 17, me);
    let near = hero(&mut w, KNIGHT, kit(KNIGHT), 18, V2::new(me.x + tiles(3), me.y));
    let far = hero(&mut w, ARCHER, kit(ARCHER), 19, V2::new(me.x - tiles(6), me.y));
    // Two seconds at half health first: each one's healing budget (`Character::heal_left`,
    // the heal-over-time cap) fills, as it would in a fight.
    for _ in 0..TICK_HZ * 2 {
        for c in [id, near, far] {
            let ch = &mut w.chars[c as usize];
            ch.hp = ch.max_hp() / 2;
        }
        w.step();
    }
    for c in [id, near, far] {
        let ch = &mut w.chars[c as usize];
        ch.hp = ch.max_hp() / 2;
    }
    let before: Vec<i32> = [id, near, far].iter().map(|&c| w.chars[c as usize].hp).collect();
    let s0 = w.chars[id as usize].support;
    let power = w.chars[id as usize].max_hp();
    w.deploy(id, udevice(&content, MANTLE), me, power, item::def_id(robe)).expect("placed");
    for _ in 0..3 {
        w.step();
    }
    let after: Vec<i32> = [id, near, far].iter().map(|&c| w.chars[c as usize].hp).collect();
    let armored: Vec<bool> = [id, near, far].iter().map(|&c| status::has(w.chars[c as usize].smask(), status::ARMORED)).collect();
    println!("health {before:?} -> {after:?}, armoured {armored:?}, support {} -> {}", s0, w.chars[id as usize].support);
    let wearer_max = w.chars[id as usize].max_hp();
    assert!(after[0] - before[0] >= wearer_max * 6 / 100 && after[1] - before[1] >= wearer_max * 6 / 100, "the wearer and the ally in range are healed (8% of the wearer's health)");
    assert!(after[2] <= before[2] + w.chars[far as usize].max_hp() / 50, "the ally out of range is not (beyond regeneration)");
    assert_eq!(armored, vec![true, true, false]);
    assert!(w.chars[id as usize].support > s0, "the wearer earns support for it");

    // A boss in a Singularity stays where it is; an ordinary enemy beside it is drawn in.
    let mut w = arena(&content, 19);
    let me = w.terrain.realm();
    let id = hero(&mut w, WIZARD, with(WIZARD, ugear(&content, HORIZON)), 19, me);
    let boss_kind = enemy(&content, "the-last-astronomer");
    let at = V2::new(me.x + tiles(4), me.y);
    let boss = spawn(&mut w, boss_kind, 14, V2::new(at.x, at.y + tiles(2)));
    let mob = dummy(&mut w, dk, 13, V2::new(at.x, at.y - tiles(2)));
    for m in [boss, mob] {
        (w.monsters[m].stun_until, w.monsters[m].hp) = (u32::MAX, 10_000_000);
    }
    let (b0, m0) = (w.monsters[boss].pos, w.monsters[mob].pos);
    w.deploy(id, udevice(&content, HORIZON), at, 1000, item::def_id(ugear(&content, HORIZON))).expect("placed");
    for _ in 0..TICK_HZ * 2 {
        w.chars[id as usize].input.fire = false;
        w.step();
    }
    println!("boss moved {} tenths, ordinary enemy {}", (b0.dist2(w.monsters[boss].pos) as f64).sqrt() * 10.0 / ONE as f64, (m0.dist2(w.monsters[mob].pos) as f64).sqrt() * 10.0 / ONE as f64);
    assert_eq!(w.monsters[boss].pos, b0, "a boss is never pulled");
    assert!(w.monsters[mob].pos.dist2(at) < m0.dist2(at), "an ordinary enemy is");

    // Exposed from another player's anomaly: an ally's same hit lands harder.
    let hit = |exposed: bool| {
        let (mut w, id, me, ms, pos) = stage(&content, dk, ARCHER, kit(ARCHER), &ONE_TARGET, 23);
        let mage = hero(&mut w, MAGE, with(MAGE, ugear(&content, ORIGIN)), 24, V2::new(me.x, me.y + tiles(3)));
        if exposed {
            w.deploy(mage, udevice(&content, ORIGIN), pos[0], 1, item::def_id(ugear(&content, ORIGIN))).expect("placed");
        }
        let mut done = 0;
        for _ in 0..TICK_HZ * 3 {
            aim_at(&mut w, id, me, pos[0], true, false);
            w.step();
            done += refill(&mut w, &ms, &pos);
        }
        done
    };
    let (plain, exposed) = (hit(false), hit(true));
    println!("an Archer's 3 s on a dummy: {plain} plain, {exposed} inside another's Temporal Anomaly");
    assert!(exposed > plain * 105 / 100, "Exposed helps the group");
}

/// Black Rot's devices are cut short by nothing in a normal fight, but The Origin's anomaly
/// keeps one at a time (its row's limit): a cast that makes a second while the first still
/// pulses ends the first early. Pinned so the measurement's "pulses delivered" is read right.
#[test]
fn a_second_anomaly_replaces_the_first() {
    let _l = lock();
    let (content, dk) = bench_content();
    let orb = ugear(&content, ORIGIN);
    let (mut w, id, _, _, pos) = stage(&content, dk, MAGE, with(MAGE, orb), &ONE_TARGET, 29);
    let kind = udevice(&content, ORIGIN);
    let first = w.deploy(id, kind, pos[0], 100, item::def_id(orb)).unwrap();
    w.step();
    let second = w.deploy(id, kind, pos[0], 100, item::def_id(orb)).unwrap();
    let live: Vec<u32> = (0..w.devices.len() as u32).filter(|&i| w.devices[i as usize].live && w.devices[i as usize].kind == kind).collect();
    assert_eq!(content.device(kind).limit, 1);
    assert_eq!(live, vec![second], "the first ({first}) is gone");
}

/// Facts the measurements are read with: each wearer's ability (does it deal damage, its cost
/// and cooldown) and weapon rate, and the Untiered items compared in each slot.
/// `cargo test --release -p lw-kernel --test unique_utility probe -- --ignored --nocapture`
#[test]
#[ignore]
fn probe() {
    let _l = lock();
    let (content, dk) = bench_content();
    for u in 0..6 {
        let g = ugear(&content, u);
        println!("{} (slot {}): worn by {:?}", UNIQUES[u].0, slot_of(g), wearers(g).iter().map(|&c| class_name(c)).collect::<Vec<_>>());
        for c in wearers(g) {
            let (w, id, _, _, _) = stage(&content, dk, c, with(c, g), &[], 1);
            let ch = &w.chars[id as usize];
            let a = ch.ability();
            let (cost, cd) = w.tune.ability_cost(item::ability_cost(c, ch.equip[1]));
            let alts: Vec<String> = options(&content, u, c).into_iter().skip(3).map(|o| o.what).collect();
            let reach = |g: Gear| item::weapon_reach(&content, c, g) as f64 / ONE as f64;
            println!("  {}: ability {} (damage {}, shots {}, device {:?}, cost {cost}, cooldown {cd} ticks), attack every {:.1} ticks, max mana {}, weapon reach {:.1} tiles (T10 {:.1}); compared: {alts:?}", class_name(c), a.name, a.dmg > 0 || a.dmg_per_level > 0, a.shots, a.device, ch.fire_period() as f64 / 256.0, ch.max_mp(), reach(ch.equip[0]), reach(kit(c)[0]));
        }
    }
}

// =================================================================================================
// Measurements
// =================================================================================================

/// The measurements' pack: the class benchmark's (`eq_common::bench_content`), with two
/// changes to its training dummy:
/// - immune to what bosses are immune to (`status::BOSS_IMMUNE`: Stun, Stasis, Banish and
///   the like). A Mage's Banish or a Stasis cast would otherwise shut it away from all damage
///   for seconds; Exposed and Armor Broken still land, as on a boss;
/// - a thousand times the health. The bench dummy has 2,250 at danger 13 and dies to a burst
///   bigger than that in one tick (an Assassin's Poison Vial does it every 1.5 s), which fires
///   kill effects (Black Rot) on a target that is meant not to die.
fn measure_content() -> (Arc<Content>, u16) {
    let (content, dk) = bench_content();
    let mut c = (*content).clone();
    let d = &mut c.monsters[dk as usize];
    d.immune = status::BOSS_IMMUNE;
    d.phases[0].immune = status::BOSS_IMMUNE;
    d.hp_pct = d.hp_pct.saturating_mul(1000);
    (Arc::new(c), dk)
}

/// What one dummy run did.
#[derive(Clone, Debug, Default)]
struct Bench {
    /// Damage a second, all dummies.
    dps: f64,
    /// Each unique's devices: placed, and ended by their row's limit before their life.
    made: [u32; 6],
    cut: [u32; 6],
    casts: u32,
    attacks: u32,
}

/// Weapon (and with `cast`, ability whenever ready, mana as it comes) damage a second against
/// dummies at `at` for `secs`, standing still, as `eq_common::dummy_dps`, counting the six's
/// devices and those cut short.
#[allow(clippy::too_many_arguments)]
fn bench(content: &Arc<Content>, dk: u16, class: u8, equip: [Gear; 4], at: &[(i32, i32)], secs: u32, cast: bool, seed: u64) -> Bench {
    let (mut w, id, me, ms, pos) = stage(content, dk, class, equip, at, seed);
    for _ in 0..70 {
        w.step();
        refill(&mut w, &ms, &pos);
    }
    let kinds: Vec<u16> = (0..6).map(|u| udevice(content, u)).collect();
    let mut seen: BTreeMap<usize, (usize, u32)> = BTreeMap::new();
    let mut out = Bench::default();
    let mut done = 0i64;
    // A charged ability (the Ninja's Star Throw) is held to full and let go, again and again.
    let charge = w.chars[id as usize].ability().charge.0 as u32;
    for t in 0..secs * TICK_HZ {
        aim_at(&mut w, id, me, pos[0], true, cast && (charge == 0 || t % (charge + 1) != charge));
        let (cd0, s0) = (w.chars[id as usize].ability_cd, w.chars[id as usize].shots);
        w.step();
        done += refill(&mut w, &ms, &pos);
        out.casts += (w.chars[id as usize].ability_cd > cd0) as u32;
        out.attacks += w.chars[id as usize].shots - s0;
        // Devices: new ones, and those gone before their time.
        seen.retain(|&slot, &mut (u, born)| {
            let d = &w.devices[slot];
            if d.live && d.born == born {
                return true;
            }
            if w.tick.wrapping_sub(born) < content.device(kinds[u]).life as u32 {
                out.cut[u] += 1;
            }
            false
        });
        for (slot, d) in w.devices.iter().enumerate().filter(|(_, d)| d.live && d.owner == id) {
            if let Some(u) = kinds.iter().position(|&k| k == d.kind) {
                if d.born == w.tick {
                    out.made[u] += 1;
                    seen.insert(slot, (u, d.born));
                }
            }
        }
        let c = &mut w.chars[id as usize];
        (c.pos, c.last_pos, c.hp, c.mp) = (me, me, c.max_hp(), if cast { c.mp } else { c.max_mp() });
        // The realm still spawns: put away anything that wanders up (it would take shots).
        if w.tick % TICK_HZ == 0 {
            quiet(&mut w, me, &ms);
        }
    }
    out.dps = done as f64 / secs as f64;
    assert_eq!(w.chars[id as usize].kills, 0, "the dummies never died");
    out
}

/// One loadout to compare.
#[derive(Clone)]
struct Option_ {
    what: String,
    equip: [Gear; 4],
    /// The unique's effect taken out (its pack installed for the run).
    off: bool,
}

/// The loadouts compared for unique `u` on `class`: the T10 kit (the best ordinary tiered item
/// in that slot), the unique, the unique with its effect off, every other Untiered item that
/// fits that slot, and each set the class can wear at least 3 pieces of that has a piece for
/// that slot, whole and with the unique in that piece's place.
fn options(content: &Content, u: usize, class: u8) -> Vec<Option_> {
    let g = ugear(content, u);
    let slot = slot_of(g);
    let mut out = vec![
        Option_ { what: format!("T10 {}", item_name(kit(class)[slot as usize])), equip: kit(class), off: false },
        Option_ { what: UNIQUES[u].0.into(), equip: with(class, g), off: false },
        Option_ { what: format!("{} (effect off)", UNIQUES[u].0), equip: with(class, g), off: true },
    ];
    for d in content.items.defs.iter().filter(|d| !d.retired) {
        let a = item::def_gear(d.def);
        if a != g && item::item(a).is_some_and(|i| i.untiered() && i.slot == slot && i.fits(class, slot)) {
            out.push(Option_ { what: format!("UT {}", item_name(a)), equip: with(class, a), off: false });
        }
    }
    // Sets that hold a piece for the unique's slot: wearing the unique costs that piece.
    for s in content.sets.iter().filter(|s| s.pieces.len() > 1) {
        let sk = set_kit(content, class, &s.id);
        let worn = (0..4).filter(|&k| sk[k] != kit(class)[k]).count();
        if worn >= 3 && sk[slot as usize] != kit(class)[slot as usize] {
            out.push(Option_ { what: format!("set {} ({worn})", s.name), equip: sk, off: false });
            let mut mix = sk;
            mix[slot as usize] = g;
            let left = (0..4).filter(|&k| mix[k] != kit(class)[k] && mix[k] != g).count();
            out.push(Option_ { what: format!("set {} ({left}) + {}", s.name, UNIQUES[u].0), equip: mix, off: false });
        }
    }
    out
}

/// Weapon uniques are measured weapon only for the single and cluster columns (their effect
/// answers attacks); the others with the ability pressed whenever ready.
fn casts_for(u: usize) -> bool {
    !matches!(u, HORIZON | BREAKER)
}

/// Every unique on every class that can wear it against the alternatives (`options`): one
/// dummy and the five-dummy cluster for 60 s, and the full build (attack and ability
/// whenever ready, mana as it comes) on one dummy for 300 s for the kit, the unique, the
/// unique without its effect, the best Untiered alternative and the set combinations.
#[test]
#[ignore]
fn measure_damage() {
    let _l = lock();
    let (content, dk) = measure_content();
    let only: Option<Vec<usize>> = std::env::var("LOTL_UNIQUES").ok().map(|v| v.split(',').filter_map(|x| x.trim().parse().ok()).collect());
    let only_classes: Option<Vec<String>> = std::env::var("LOTL_CLASSES").ok().map(|v| v.split(',').map(|x| x.trim().to_string()).collect());
    for u in 0..6 {
        if only.as_ref().is_some_and(|o| !o.contains(&u)) {
            continue;
        }
        let off = Arc::new(proc_off(&content, UNIQUES[u].2));
        let cast = casts_for(u);
        let classes: Vec<u8> = wearers(ugear(&content, u)).into_iter().filter(|&c| only_classes.as_ref().is_none_or(|o| o.iter().any(|n| n.eq_ignore_ascii_case(class_name(c))))).collect();
        // Every (class, option) pair; the effect-off ones run with the edited pack.
        let jobs: Vec<(u8, Option_)> = classes.iter().flat_map(|&c| options(&content, u, c).into_iter().map(move |o| (c, o))).collect();
        let short = |want_off: bool, at: &'static [(i32, i32)]| -> Vec<Option<Bench>> {
            let pack = if want_off { &off } else { &content };
            install(pack);
            par(jobs.len(), |k| (jobs[k].1.off == want_off).then(|| bench(pack, dk, jobs[k].0, jobs[k].1.equip, at, 60, cast, 7)))
        };
        let merge = |a: Vec<Option<Bench>>, b: Vec<Option<Bench>>| -> Vec<Bench> { a.into_iter().zip(b).map(|(x, y)| x.or(y).unwrap()).collect() };
        let one = merge(short(false, &ONE_TARGET), short(true, &ONE_TARGET));
        let many = merge(short(false, &CLUSTER), short(true, &CLUSTER));
        // Weapon uniques leave their device at the end of the weapon's reach: the same runs with
        // the dummies there (one, and the cluster centred on it), 60 s, weapon only.
        let reach = |want_off: bool, cluster: bool| -> Vec<Option<Bench>> {
            let pack = if want_off { &off } else { &content };
            install(pack);
            par(jobs.len(), |k| {
                (jobs[k].1.off == want_off && !cast).then(|| {
                    let r = (item::weapon_reach(pack, jobs[k].0, jobs[k].1.equip[0]) as i64 * 10 / ONE as i64) as i32 * 95 / 100;
                    let at: Vec<(i32, i32)> = if cluster { vec![(r, 0), (r - 5, -6), (r - 5, 6), (r + 5, -3), (r + 5, 3)] } else { vec![(r, 0)] };
                    bench(pack, dk, jobs[k].0, jobs[k].1.equip, &at, 60, false, 7)
                })
            })
        };
        let (far1, far5) = if cast { (Vec::new(), Vec::new()) } else { (merge(reach(false, false), reach(true, false)), merge(reach(false, true), reach(true, true))) };
        // The 300 s full build: all but the weaker Untiered alternatives.
        let best_alt: BTreeMap<u8, usize> = classes
            .iter()
            .filter_map(|&c| (0..jobs.len()).filter(|&k| jobs[k].0 == c && jobs[k].1.what.starts_with("UT ")).max_by(|&a, &b| one[a].dps.total_cmp(&one[b].dps)).map(|k| (c, k)))
            .collect();
        let long_jobs: Vec<usize> = (0..jobs.len()).filter(|&k| !jobs[k].1.what.starts_with("UT ") || best_alt.get(&jobs[k].0) == Some(&k)).collect();
        let long = |want_off: bool| -> Vec<Option<Bench>> {
            let pack = if want_off { &off } else { &content };
            install(pack);
            par(long_jobs.len(), |k| {
                let j = &jobs[long_jobs[k]];
                (j.1.off == want_off).then(|| bench(pack, dk, j.0, j.1.equip, &ONE_TARGET, 300, true, 7))
            })
        };
        let sustained = merge(long(false), long(true));
        install(&content);

        println!("\n### {} (single and cluster {}; 60 s; full build 300 s, one dummy)", UNIQUES[u].0, if cast { "with the ability whenever ready" } else { "weapon only" });
        if cast {
            println!("| Class | Loadout | One dummy | vs T10 | Cluster | vs T10 | Full build 300 s | vs T10 | Devices / min (cut short) |");
            println!("|---|---|---|---|---|---|---|---|---|");
        } else {
            println!("| Class | Loadout | One dummy | vs T10 | Cluster | vs T10 | Full build 300 s | vs T10 | Devices / min (cut short) | One at reach | vs T10 | Cluster at reach | vs T10 |");
            println!("|---|---|---|---|---|---|---|---|---|---|---|---|---|");
        }
        for &c in &classes {
            let ks: Vec<usize> = (0..jobs.len()).filter(|&k| jobs[k].0 == c).collect();
            let base = ks[0];
            let lb = long_jobs.iter().position(|&k| k == base).map(|i| sustained[i].dps).unwrap_or(0.0);
            for &k in &ks {
                let lj = long_jobs.iter().position(|&x| x == k);
                let full = lj.map_or("-".into(), |i| format!("{:.0}", sustained[i].dps));
                let fullv = lj.map_or("-".into(), |i| format!("{:+.1}%", pct(sustained[i].dps, lb)));
                let devs = lj.map_or(one[k].made[u] as f64, |i| sustained[i].made[u] as f64 / 5.0);
                let cut = lj.map_or(one[k].cut[u], |i| sustained[i].cut[u]);
                let at_reach = if cast { String::new() } else { format!(" {:.0} | {:+.1}% | {:.0} | {:+.1}% |", far1[k].dps, pct(far1[k].dps, far1[base].dps), far5[k].dps, pct(far5[k].dps, far5[base].dps)) };
                println!(
                    "| {} | {} | {:.0} | {:+.1}% | {:.0} | {:+.1}% | {} | {} | {:.1} ({}) |{at_reach}",
                    class_name(c),
                    jobs[k].1.what,
                    one[k].dps,
                    pct(one[k].dps, one[base].dps),
                    many[k].dps,
                    pct(many[k].dps, many[base].dps),
                    full,
                    fullv,
                    devs,
                    cut
                );
            }
        }
        // Summary: the unique against each comparison, averaged over its classes.
        let rel = |pick: &dyn Fn(usize) -> bool, col: &dyn Fn(usize) -> f64| -> f64 {
            mean(&classes.iter().filter_map(|&c| {
                let ks: Vec<usize> = (0..jobs.len()).filter(|&k| jobs[k].0 == c).collect();
                let uni = ks[1];
                ks.iter().copied().filter(|&k| pick(k)).map(|k| pct(col(uni), col(k))).max_by(|a, b| b.total_cmp(a))
            }).collect::<Vec<_>>())
        };
        let is_kit = |k: usize| jobs[k].1.what.starts_with("T10");
        let is_off = |k: usize| jobs[k].1.off;
        let is_alt = |k: usize| jobs[k].1.what.starts_with("UT ");
        let c1 = |k: usize| one[k].dps;
        let c5 = |k: usize| many[k].dps;
        println!(
            "Mean over {} classes, the unique against: T10 kit one {:+.1}% cluster {:+.1}%; its effect off one {:+.1}% cluster {:+.1}%; the best other Untiered item one {:+.1}% cluster {:+.1}%",
            classes.len(),
            rel(&is_kit, &c1),
            rel(&is_kit, &c5),
            rel(&is_off, &c1),
            rel(&is_off, &c5),
            rel(&is_alt, &c1),
            rel(&is_alt, &c5)
        );
        if !cast {
            let r1 = |k: usize| far1[k].dps;
            let r5 = |k: usize| far5[k].dps;
            println!(
                "At the end of the reach: T10 kit one {:+.1}% cluster {:+.1}%; effect off one {:+.1}% cluster {:+.1}%; best other Untiered one {:+.1}% cluster {:+.1}%",
                rel(&is_kit, &r1),
                rel(&is_kit, &r5),
                rel(&is_off, &r1),
                rel(&is_off, &r5),
                rel(&is_alt, &r1),
                rel(&is_alt, &r5)
            );
        }
    }
}

// ---- Fields: the Vial's chains and Event Horizon's pull ---------------------------------------

#[derive(Clone, Copy, Default, Debug)]
struct Clear {
    cleared: bool,
    secs: f64,
    deaths: u32,
    pulls: u32,
    /// Devices of the six uniques placed (Black Rot, Singularities and so on).
    devices: u32,
}

/// One character of `class` in `equip` fights a `side` x `side` field of held enemies
/// (`gap_x10` tenths apart, `hp` each) with weapon and ability at the nearest, until all are
/// dead or `limit` seconds pass. It stands still while the nearest is within 70% of its
/// weapon's reach and otherwise walks toward it at 4.5 tiles a second, so every enemy can be
/// reached and the clear time means the same for every loadout.
#[allow(clippy::too_many_arguments)]
fn clear_field(content: &Arc<Content>, dk: u16, class: u8, equip: [Gear; 4], side: i32, gap_x10: i32, hp: i32, limit: u32, seed: u64, poison_first: bool) -> Clear {
    let mut w = arena(content, seed);
    let mut me = w.terrain.realm();
    let corner = V2::new(me.x + tiles(3), me.y - tiles(side * gap_x10 / 20));
    let reach = item::weapon_reach(content, class, equip[0]) as i64 * 7 / 10;
    let ms = field(&mut w, dk, corner, side, gap_x10, hp);
    let id = hero(&mut w, class, equip, seed, me);
    let start: Vec<V2> = ms.iter().map(|&m| w.monsters[m].pos).collect();
    let kinds: Vec<u16> = (0..UNIQUES.len()).map(|u| udevice(content, u)).collect();
    let mut devices = 0u32;
    if poison_first {
        // One enemy starts Poisoned and nearly dead (as in `equipment_measure.rs`'s fields).
        let first = *ms.iter().min_by_key(|&&m| w.monsters[m].pos.dist2(me)).unwrap();
        w.monsters[first].hp = 1;
        status::give(&mut w.monsters[first].status, status::POISONED, 300);
    }
    let mut t = 0;
    while t < limit * TICK_HZ {
        let near = ms.iter().copied().filter(|&m| w.monsters[m].respawn_at == 0 && w.monsters[m].hp > 0).min_by_key(|&m| w.monsters[m].pos.dist2(me));
        let Some(m) = near else { break };
        let p = w.monsters[m].pos;
        let d2 = p.dist2(me);
        if d2 > reach * reach {
            // Walk 0.15 tiles this tick toward it.
            let d = (d2 as f64).sqrt();
            let step = (tiles(1) as f64 * 0.15).min(d - reach as f64);
            me = V2::new(me.x + ((p.x - me.x) as f64 * step / d) as Fx, me.y + ((p.y - me.y) as f64 * step / d) as Fx);
        }
        aim_at(&mut w, id, me, p, true, true);
        let c = &mut w.chars[id as usize];
        (c.hp, c.pos, c.last_pos) = (c.max_hp(), me, me);
        w.step();
        devices += kinds.iter().map(|&k| births(&w, k) as u32).sum::<u32>();
        t += 1;
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &ms);
        }
    }
    let deaths = ms.iter().filter(|&&m| w.monsters[m].respawn_at != 0).count() as u32;
    let pulls = ms.iter().zip(&start).filter(|(&m, &s)| w.monsters[m].pos != s).count() as u32;
    Clear { cleared: deaths as usize == ms.len(), secs: t as f64 / TICK_HZ as f64, deaths, pulls, devices }
}

fn clear_row(what: &str, r: &[Clear], base: Option<f64>) -> f64 {
    let n = r.len() as f64;
    let secs = mean(&r.iter().map(|x| x.secs).collect::<Vec<_>>());
    let deaths = r.iter().map(|x| x.deaths as f64).sum::<f64>() / n;
    println!(
        "| {what} | {}/{} | {:.1} | {} | {:.1} | {:.1} | {:.1} |",
        r.iter().filter(|x| x.cleared).count(),
        r.len(),
        secs,
        base.map_or("-".into(), |b| format!("{:+.1}%", pct(secs, b))),
        deaths,
        r.iter().map(|x| x.pulls as f64).sum::<f64>() / n,
        r.iter().map(|x| x.devices as f64).sum::<f64>() / n
    );
    secs
}

/// The Vial of Black Rot clearing fields (its identity): an Assassin with weapon and ability
/// at the nearest, one enemy Poisoned at the start, 8 worlds; time to clear, against the T10
/// poison, the Vial without its effect, Widow's Tear, The Black Plague's 4 pieces and 3
/// Black Plague pieces with the Vial.
#[test]
#[ignore]
fn measure_vial_fields() {
    let _l = lock();
    const WORLDS: usize = 8;
    let (content, dk) = measure_content();
    let vial = ugear(&content, VIAL);
    let off = Arc::new(proc_off(&content, UNIQUES[VIAL].2));
    let mut plague3 = set_kit(&content, ASSASSIN, "the-black-plague");
    plague3[1] = vial;
    let loadouts: Vec<(&str, [Gear; 4], bool)> = vec![
        ("T10 kit", kit(ASSASSIN), false),
        ("Vial of Black Rot", with(ASSASSIN, vial), false),
        ("Vial, effect off", with(ASSASSIN, vial), true),
        ("Widow's Tear", with(ASSASSIN, gear(&content, "poison-widow-s-tear")), false),
        ("The Black Plague (4)", set_kit(&content, ASSASSIN, "the-black-plague"), false),
        ("Black Plague (3) + Vial", plague3, false),
    ];
    let fields: [(&str, i32, i32, i32, u32); 3] = [("8x8, 1 tile apart, 1,500 health", 8, 10, 1500, 120), ("12x12, 0.8 apart, 600 health", 12, 8, 600, 120), ("6x6, 1.8 apart, 3,000 health", 6, 18, 3000, 150)];
    println!("\nVial of Black Rot: an Assassin (T10 kit, level 20) clearing a field, weapon and ability at the nearest, {WORLDS} worlds");
    for (fname, side, gap, hp, limit) in fields {
        println!("\n{fname} ({limit} s limit)");
        println!("| Loadout | Cleared | Mean seconds | vs T10 | Deaths | Moved | Unique devices |");
        println!("|---|---|---|---|---|---|---|");
        let mut base = None;
        for (what, equip, is_off) in &loadouts {
            let pack = if *is_off { &off } else { &content };
            install(pack);
            let r = par(WORLDS, |s| clear_field(pack, dk, ASSASSIN, *equip, side, gap, hp, limit, 300 + s as u64, true));
            let s = clear_row(what, &r, base);
            base.get_or_insert(s);
        }
    }
    install(&content);
}

/// Event Horizon's pull: a staff wearer clearing a loose field (enemies 2.2 tiles apart, too
/// far for one bolt to find two), weapon and ability at the nearest, 8 worlds, against the T10
/// staff, Event Horizon without its effect and the other Untiered staves.
#[test]
#[ignore]
fn measure_pull() {
    let _l = lock();
    const WORLDS: usize = 8;
    let (content, dk) = measure_content();
    let staff = ugear(&content, HORIZON);
    let off = Arc::new(proc_off(&content, UNIQUES[HORIZON].2));
    for class in [WIZARD, MAGE, PRIEST_CLASS] {
        let mut loadouts: Vec<(String, [Gear; 4], bool)> = vec![("T10 kit".into(), kit(class), false), ("Event Horizon".into(), with(class, staff), false), ("Event Horizon, effect off".into(), with(class, staff), true)];
        for o in options(&content, HORIZON, class).into_iter().filter(|o| o.what.starts_with("UT ")) {
            loadouts.push((o.what, o.equip, false));
        }
        println!("\n{}: 7x7 field, 2.2 tiles apart, 2,500 health, 150 s limit", class_name(class));
        println!("| Loadout | Cleared | Mean seconds | vs T10 | Deaths | Moved | Unique devices |");
        println!("|---|---|---|---|---|---|---|");
        let mut base = None;
        for (what, equip, is_off) in &loadouts {
            let pack = if *is_off { &off } else { &content };
            install(pack);
            let r = par(WORLDS, |s| clear_field(pack, dk, class, *equip, 7, 22, 2500, 150, 400 + s as u64, false));
            let s = clear_row(what, &r, base);
            base.get_or_insert(s);
        }
    }
    install(&content);
}

// ---- Group value -------------------------------------------------------------------------------

/// Group value of the three uniques whose identity reaches others:
/// - Realitybreaker's Armor Broken and The Origin's Exposed: what an ally (an Archer, T10)
///   deals to the same dummy beside the wearer, against the wearer in its T10 kit;
/// - Mantle of Creation: a party of four (the wearer and a Knight, an Archer and a Rogue
///   within 2 tiles) all losing 2% of their health a second, the wearer attacking and casting
///   whenever ready (mana as it comes) for 300 s: Pulses a minute, health it restores to the
///   allies and the wearer a minute (against the robe with its effect off, the same run), and
///   the share of the time allies are Armored.
#[test]
#[ignore]
fn measure_group() {
    let _l = lock();
    let (content, dk) = measure_content();
    // The pair's damage on the dummy, and the wearer's alone (the ally idle), in the same
    // world: the difference is the ally's, with whatever the wearer's statuses add to it.
    let ally_dps = |wearer: u8, equip: [Gear; 4], pack: &Arc<Content>| -> f64 {
        let (mut w, me_id, me, ms, pos) = stage(pack, dk, ARCHER, kit(ARCHER), &ONE_TARGET, 51);
        let b = hero(&mut w, wearer, equip, 52, V2::new(me.x, me.y + tiles(1)));
        let mut done = 0i64;
        for _ in 0..60 * TICK_HZ {
            let bp = w.chars[b as usize].pos;
            aim_at(&mut w, me_id, me, pos[0], true, false);
            aim_at(&mut w, b, bp, pos[0], true, true);
            w.step();
            done += refill(&mut w, &ms, &pos);
            if w.tick % TICK_HZ == 0 {
                quiet(&mut w, me, &ms);
            }
            for id in [me_id, b] {
                let c = &mut w.chars[id as usize];
                c.hp = c.max_hp();
            }
            let c = &mut w.chars[me_id as usize];
            (c.pos, c.last_pos) = (me, me);
            let c = &mut w.chars[b as usize];
            (c.pos, c.last_pos) = (bp, bp);
        }
        done as f64 / 60.0
    };
    let alone = |wearer: u8, equip: [Gear; 4], pack: &Arc<Content>| -> f64 {
        let (mut w, _, me, ms, pos) = stage(pack, dk, ARCHER, kit(ARCHER), &ONE_TARGET, 51);
        let b = hero(&mut w, wearer, equip, 52, V2::new(me.x, me.y + tiles(1)));
        // The Archer stands idle: only the wearer fights.
        let mut done = 0i64;
        for _ in 0..60 * TICK_HZ {
            let bp = w.chars[b as usize].pos;
            aim_at(&mut w, b, bp, pos[0], true, true);
            w.step();
            done += refill(&mut w, &ms, &pos);
            if w.tick % TICK_HZ == 0 {
                quiet(&mut w, me, &ms);
            }
            let c = &mut w.chars[b as usize];
            (c.pos, c.last_pos, c.hp) = (bp, bp, c.max_hp());
        }
        done as f64 / 60.0
    };
    println!("\nWhat an ally (Archer, T10 kit, weapon only) deals to one dummy beside the wearer, 60 s: the pair's damage less the wearer's alone");
    println!("| Wearer | Loadout | Pair | Wearer alone | Ally's share | vs beside the T10 kit |");
    println!("|---|---|---|---|---|---|");
    for (u, classes) in [(BREAKER, wearers(ugear(&content, BREAKER))), (ORIGIN, vec![MAGE])] {
        let off = Arc::new(proc_off(&content, UNIQUES[u].2));
        for c in classes {
            let g = ugear(&content, u);
            let rows: Vec<(&str, [Gear; 4], &Arc<Content>)> = vec![("T10 kit", kit(c), &content), (UNIQUES[u].0, with(c, g), &content), ("effect off", with(c, g), &off)];
            let mut base = 0.0;
            for (k, (what, equip, pack)) in rows.iter().enumerate() {
                install(pack);
                let r = par(2, |i| if i == 0 { ally_dps(c, *equip, pack) } else { alone(c, *equip, pack) });
                let share = r[0] - r[1];
                if k == 0 {
                    base = share;
                }
                println!("| {} | {what} | {:.0} | {:.0} | {:.0} | {:+.1}% |", class_name(c), r[0], r[1], share, pct(share, base));
            }
        }
    }
    install(&content);

    // Mantle of Creation in a party.
    let robe = ugear(&content, MANTLE);
    let off = Arc::new(proc_off(&content, UNIQUES[MANTLE].2));
    let party = |class: u8, equip: [Gear; 4], pack: &Arc<Content>| -> (f64, f64, f64, f64, f64) {
        let (mut w, id, me, ms, pos) = stage(pack, dk, class, equip, &ONE_TARGET, 61);
        let allies: Vec<u32> = [KNIGHT, ARCHER, ROGUE].iter().enumerate().map(|(k, &a)| hero(&mut w, a, kit(a), 62 + k as u64, V2::new(me.x - tiles(1), me.y + tiles(k as i32 - 1) * 2))).collect();
        let pulse = udevice(pack, MANTLE);
        let (mut pulses, mut healed_allies, mut healed_self, mut armored, mut spent) = (0u32, 0i64, 0i64, 0u64, 0i64);
        for t in 0..300 * TICK_HZ {
            aim_at(&mut w, id, me, pos[0], true, true);
            let all: Vec<u32> = std::iter::once(id).chain(allies.iter().copied()).collect();
            if t % TICK_HZ == 0 {
                for &a in &all {
                    let c = &mut w.chars[a as usize];
                    c.hp = (c.hp - c.max_hp() / 50).max(1);
                }
            }
            let hp0: Vec<i32> = all.iter().map(|&a| w.chars[a as usize].hp).collect();
            let mp0 = w.chars[id as usize].mp;
            w.step();
            refill(&mut w, &ms, &pos);
            if w.tick % TICK_HZ == 0 {
                quiet(&mut w, me, &ms);
            }
            pulses += births(&w, pulse) as u32;
            spent += (mp0 - w.chars[id as usize].mp).max(0) as i64;
            for (k, &a) in all.iter().enumerate() {
                let up = (w.chars[a as usize].hp - hp0[k]).max(0) as i64;
                if k == 0 {
                    healed_self += up;
                } else {
                    healed_allies += up;
                    armored += status::has(w.chars[a as usize].smask(), status::ARMORED) as u64;
                }
            }
            for &a in &all {
                let c = &mut w.chars[a as usize];
                (c.pos, c.last_pos) = (c.pos, c.pos);
            }
        }
        let max_ally: i64 = allies.iter().map(|&a| w.chars[a as usize].max_hp() as i64).sum::<i64>() / allies.len() as i64;
        let min = 5.0;
        (pulses as f64 / min, healed_allies as f64 / 3.0 / min / max_ally as f64 * 100.0, healed_self as f64 / min / w.chars[id as usize].max_hp() as f64 * 100.0, armored as f64 * 100.0 / (3 * 300 * TICK_HZ) as f64, spent as f64 / min)
    };
    println!("\nMantle of Creation, party of four (Knight, Archer, Rogue within 2 tiles), everyone losing 2% health a second, 300 s; health restored a minute as % of maximum health (all healing, regeneration included)");
    println!("| Wearer | Robe | Mana spent /min | Pulses /min | Each ally healed %/min | Wearer healed %/min | Allies Armored | Pulse's share: allies %/min | wearer %/min |");
    println!("|---|---|---|---|---|---|---|---|---|");
    for c in wearers(robe) {
        let rows = [("T10 robe", kit(c), &content), ("Mantle of Creation", with(c, robe), &content), ("Mantle, effect off", with(c, robe), &off)];
        let mut res = Vec::new();
        for (_, equip, pack) in rows.iter() {
            install(pack);
            res.push(par(1, |_| party(c, *equip, pack)).remove(0));
        }
        for (k, (what, _, _)) in rows.iter().enumerate() {
            let r = res[k];
            let share = if k == 1 { (format!("{:.1}", r.1 - res[2].1), format!("{:.1}", r.2 - res[2].2)) } else { ("-".into(), "-".into()) };
            println!("| {} | {what} | {:.0} | {:.2} | {:.1} | {:.1} | {:.1}% | {} | {} |", class_name(c), r.4, r.0, r.1, r.2, r.3, share.0, share.1);
        }
    }
    install(&content);
}

// ---- Survivability and bosses: the class benchmark's scripted controller ----------------------

#[derive(Clone, Copy)]
struct Policy {
    moves: bool,
    circle: bool,
    potions: bool,
    dummy: bool,
    dash: bool,
}

const FIGHT: Policy = Policy { moves: true, circle: true, potions: true, dummy: false, dash: false };

/// The nearest live monster within 20 tiles that can be hurt now (`class_bench.rs` `target`).
fn target(w: &World, at: V2) -> Option<usize> {
    let content = &w.content;
    let mut best: Option<(bool, i64, usize)> = None;
    for (i, m) in w.monsters.iter().enumerate() {
        if m.respawn_at != 0 || m.hp <= 0 {
            continue;
        }
        let d = m.pos.dist2(at);
        if d > sq(tiles(20)) {
            continue;
        }
        let key = (m.state(content, w.tick) == 2, d, i);
        if best.map_or(true, |b| key < b) {
            best = Some(key);
        }
    }
    best.map(|b| b.2)
}

/// One tick of the class benchmark's fixed policy (`class_bench.rs` `control`, word for word).
fn control(w: &mut World, id: u32, allies: &[u32], pol: Policy, t: u32) {
    let content = w.content.clone();
    let tick = w.tick;
    let c = w.chars[id as usize];
    if !c.alive() {
        return;
    }
    let mut input = c.input;
    input.fire = false;
    input.ability = false;
    input.mv = None;
    let form_reach = content.form(c.form).and_then(|f| f.weapon).map(|(s, _, _)| content.shot(s).range());
    let reach = form_reach.unwrap_or_else(|| item::weapon_reach(&content, c.class, c.equip[0]));
    let mut hold = (reach * 7 / 10).clamp(tiles(3) / 2, tiles(6));
    if form_reach.is_some() {
        hold = hold.min(reach);
    }
    let tgt = target(w, c.pos);
    let a = c.ability();
    let (cost, _) = w.tune.ability_cost(item::ability_cost(c.class, c.equip[1]));
    let mut dist = Fx::MAX;
    if let Some(m) = tgt {
        let at = w.monsters[m].pos;
        dist = (c.pos.dist2(at) as f64).sqrt() as Fx;
        input.aim = c.pos.angle_to(at);
        input.fire = true;
        input.reach = (dist / (ONE / 4)).clamp(0, 255) as u8;
        if !pol.moves && form_reach.is_some_and(|r| dist > r) {
            input.mv = Some(input.aim);
        } else if pol.moves {
            input.mv = if dist > hold + ONE / 2 {
                Some(input.aim)
            } else if dist < hold - ONE / 2 {
                Some(input.aim.wrapping_add(HALF))
            } else if pol.circle {
                Some(input.aim.wrapping_add(if (t / 90) % 2 == 0 { QUARTER } else { HALF + QUARTER }))
            } else {
                None
            };
        }
    }
    let engaged = tgt.is_some() && dist <= reach.max(a.reach) + ONE;
    let me = c.smask();
    let hurt = |h: i32, max: i32| h * 100 < max * 80;
    let someone_hurt = hurt(c.hp, c.max_hp()) || allies.iter().any(|&o| {
        let x = &w.chars[o as usize];
        x.alive() && hurt(x.hp, x.max_hp()) && x.pos.dist2(c.pos) <= sq(a.heal_radius.max(ONE))
    });
    let damaging = (a.dmg > 0 || a.dmg_per_level > 0) && (a.shots > 0 || !a.device.is_empty() || a.leech > 0);
    let control_cast = a.shots > 0 && a.on_hit.0 != NO_STATUS && !(pol.dummy && a.on_hit.0 == status::STASIS);
    let heals = a.heal > 0 && a.leech == 0 && a.ward == 0;
    let ward = a.ward > 0 && !status::has(me, status::WARDED);
    let buff = (a.on_self.0 != NO_STATUS && !status::has(me, a.on_self.0)) || (a.on_allies.0 != NO_STATUS && !status::has(me, a.on_allies.0)) || (!a.form.0.is_empty() && c.form == 0) || (!a.device.is_empty() && !damaging);
    let dash_only = a.blink > 0 && !damaging && !control_cast && !heals && a.ward == 0 && a.on_self.0 == NO_STATUS && a.on_allies.0 == NO_STATUS && a.form.0.is_empty() && a.device.is_empty();
    let stasis_skip = pol.dummy && a.on_hit.0 == status::STASIS;
    let mut want = !stasis_skip && ((engaged && (damaging || control_cast || buff || ward)) || (heals && someone_hurt));
    if dash_only {
        want = false;
        if pol.dash {
            want = true;
            if let Some(mv) = input.mv {
                input.aim = mv;
                input.reach = 255;
            }
        } else if pol.moves && tgt.is_some() && dist < hold / 2 {
            want = true;
            input.aim = input.aim.wrapping_add(HALF);
            input.reach = 255;
        }
    }
    if a.recall > 0 && c.mark.1 > tick {
        want = false;
    }
    input.ability = if a.charge.0 > 0 {
        want && c.ability_cd == 0 && c.mp >= cost as i32 && c.held < a.charge.0
    } else if a.channel > 0 {
        want && c.mp >= cost as i32
    } else {
        want && c.ability_cd == 0 && c.mp >= cost as i32
    };
    w.chars[id as usize].input = input;
    if pol.potions && c.hp * 100 < c.max_hp() * 35 && c.potion_cd == 0 && c.inv[POTION] > 0 {
        w.command(id, Command::UsePotion);
    }
}

/// Put away anything near `at` but `keep` (and their adds) (`class_bench.rs` `quiet`).
fn quiet(w: &mut World, at: V2, keep: &[usize]) {
    let r = sq(tiles(40));
    for i in 0..w.monsters.len() {
        let m = &w.monsters[i];
        if m.respawn_at == 0 && !keep.contains(&i) && !keep.contains(&(m.master as usize)) && m.pos.dist2(at) < r {
            (w.monsters[i].hp, w.monsters[i].respawn_at) = (0, u32::MAX);
        }
    }
}

/// The class benchmark's survival pack: a melee rusher, a ranged caster and a heavy hitter.
const PACK: [&str; 3] = ["grey-wolf", "renegade-caster", "orc-skullcrusher"];

/// The class benchmark's survival test (`class_bench.rs` `survival`): the pack at danger 14
/// (the end stage), 6 tiles off, never dying, against the controller with no potions, until
/// death or 120 s. Returns (seconds alive, health lost a second, nearest enemy in tiles).
fn survival(content: &Arc<Content>, class: u8, equip: [Gear; 4], seed: u64) -> (f64, f64, f64) {
    let r = survival_run(content, class, equip, seed, false);
    (r.secs, r.lost, r.near)
}

/// One survival run, measured.
#[derive(Clone, Copy, Default)]
struct Survival {
    secs: f64,
    /// Health lost a second.
    lost: f64,
    /// The nearest enemy, tiles (mean over the run).
    near: f64,
    /// Share of the run each pack enemy spends fighting the character (has it as its target),
    /// mean over the pack, in percent.
    engaged: f64,
    /// The character's distance from where it started, tiles (mean over the run).
    drift: f64,
    /// Volleys the pack fired a second.
    volleys: f64,
}

/// `survival` with what the Event Horizon lead needed (section 4.2 of docs/unique-utility.md).
/// With `held`, each pack enemy's home is moved to where it stands every tick, so the leash
/// (`config::LEASH` plus its sight, from its home: `World::step`, "lost its quarry") never
/// ends its chase: the pack fights for the whole run however far the controller backs away.
/// Without, the pack keeps the home it was spawned at, as `class_bench.rs` has it.
fn survival_run(content: &Arc<Content>, class: u8, equip: [Gear; 4], seed: u64, held: bool) -> Survival {
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let id = hero(&mut w, class, equip, seed, me);
    let ms: Vec<usize> = PACK.iter().enumerate().map(|(k, e)| spawn(&mut w, enemy(content, e), 14, me.step((k as u16).wrapping_mul(21845), tiles(6) as i64))).collect();
    let (mut lost, mut t, mut near, mut engaged, mut drift) = (0i64, 0u32, 0f64, 0u64, 0f64);
    let deaths0 = w.chars[id as usize].deaths;
    let volleys0: u64 = ms.iter().map(|&m| w.monsters[m].volleys as u64).sum();
    let pol = Policy { potions: false, ..FIGHT };
    while t < 120 * TICK_HZ && w.chars[id as usize].deaths == deaths0 {
        control(&mut w, id, &[], pol, t);
        let hp0 = w.chars[id as usize].hp;
        w.step();
        lost += (hp0 - w.chars[id as usize].hp).max(0) as i64;
        let at = w.chars[id as usize].pos;
        near += ms.iter().map(|&m| (w.monsters[m].pos.dist2(at) as f64).sqrt() / ONE as f64).fold(f64::MAX, f64::min);
        engaged += ms.iter().filter(|&&m| w.monsters[m].target == id).count() as u64;
        drift += (at.dist2(me) as f64).sqrt() / ONE as f64;
        t += 1;
        let content = w.content.clone();
        for &m in &ms {
            let mm = &mut w.monsters[m];
            (mm.hp, mm.respawn_at) = (mm.max_hp(&content), 0);
            if held {
                mm.home = mm.pos;
            }
        }
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &ms);
        }
    }
    let volleys = ms.iter().map(|&m| w.monsters[m].volleys as u64).sum::<u64>() - volleys0;
    let secs = t as f64 / TICK_HZ as f64;
    let n = t.max(1) as f64;
    Survival {
        secs,
        lost: lost as f64 / secs.max(1.0 / TICK_HZ as f64),
        near: near / n,
        engaged: engaged as f64 * 100.0 / (n * ms.len() as f64),
        drift: drift / n,
        volleys: volleys as f64 / secs.max(1.0 / TICK_HZ as f64),
    }
}

/// Survivability where control or protection is part of the identity (Event Horizon's pull and
/// Slowed, The Origin's Temporal Slow, Mantle of Creation's Pulses, and for completeness
/// Realitybreaker's and the Vial's): the class benchmark's survival pack, 5 seeds, against
/// the T10 kit and the unique without its effect.
#[test]
#[ignore]
fn measure_survival() {
    let _l = lock();
    const SEEDS: usize = 5;
    let (content, _) = bench_content();
    println!("\nSurvival: grey wolf, renegade caster and orc skullcrusher at danger 14, 6 tiles off, health kept full; the class benchmark's controller, no potions; 120 s limit, {SEEDS} seeds");
    println!("| Unique | Class | Loadout | Alive at 120 s | Mean seconds | Health lost /s | vs T10 |");
    println!("|---|---|---|---|---|---|---|");
    for u in [HORIZON, ORIGIN, MANTLE, BREAKER, VIAL] {
        let g = ugear(&content, u);
        let off = Arc::new(proc_off(&content, UNIQUES[u].2));
        for c in wearers(g) {
            let mut base = 0.0;
            for (k, (what, equip, pack)) in [("T10 kit", kit(c), &content), (UNIQUES[u].0, with(c, g), &content), ("effect off", with(c, g), &off)].iter().enumerate() {
                install(pack);
                let r = par(SEEDS, |s| survival(pack, c, *equip, 700 + s as u64));
                let lost = mean(&r.iter().map(|x| x.1).collect::<Vec<_>>());
                if k == 0 {
                    base = lost;
                }
                println!(
                    "| {} | {} | {what} | {}/{SEEDS} | {:.0} | {:.0} | {:+.1}% |",
                    UNIQUES[u].0,
                    class_name(c),
                    r.iter().filter(|x| x.0 >= 120.0).count(),
                    mean(&r.iter().map(|x| x.0).collect::<Vec<_>>()),
                    lost,
                    pct(lost, base)
                );
            }
        }
    }
    install(&content);
}

/// Why Event Horizon wearers lose health faster in `measure_survival`: the same survival runs
/// for three staff wearers, 10 seeds, with the Singularity's parts taken away one at a time
/// (its pull, its Slowed, its damage); how close the nearest enemy stays, how much of the run
/// the pack spends fighting (the rest it has given up the chase at its leash and walks home),
/// how far the character drifts from where it started, and the pack's volleys a second. Then
/// the same runs with the pack held in the fight (`survival_run` with `held`: its home moves
/// with it, so the leash never ends the chase). docs/unique-utility.md section 4.2.
/// `LOTL_BENCH_THREADS=2 cargo test --release -p lw-kernel -j 2 --test unique_utility measure_horizon_survival -- --ignored --nocapture`
#[test]
#[ignore]
fn measure_horizon_survival() {
    let _l = lock();
    const SEEDS: usize = 10;
    let (content, _) = bench_content();
    let staff = ugear(&content, HORIZON);
    let kind = udevice(&content, HORIZON) as usize;
    let edit = |f: &dyn Fn(&mut lw_kernel::device::Pulse)| -> Arc<Content> {
        let mut c = (*content).clone();
        f(c.devices[kind].pulse.as_mut().unwrap());
        Arc::new(c)
    };
    let off = Arc::new(proc_off(&content, UNIQUES[HORIZON].2));
    let no_pull = edit(&|p| p.pull_x10 = 0);
    let no_slow = edit(&|p| p.enemy = (u8::MAX, 0));
    let no_hurt = edit(&|p| p.dmg_pct = 0);
    let only_pull = edit(&|p| (p.enemy, p.dmg_pct) = ((u8::MAX, 0), 0));
    for held in [false, true] {
        println!(
            "\nEvent Horizon survival, the parts of its Singularity: the survival pack, controller without potions, 120 s, {SEEDS} seeds; {}",
            if held { "the pack HELD in the fight (no leash)" } else { "the pack leashed to where it was spawned, as the class benchmark has it" }
        );
        println!("| Class | Loadout | Alive at 120 s | Mean seconds | Health lost /s | vs effect off | Nearest enemy (tiles) | Pack engaged | Drift from start (tiles) | Pack volleys /s |");
        println!("|---|---|---|---|---|---|---|---|---|---|");
        for c in [WIZARD, MAGE, PRIEST_CLASS] {
            let rows: [(&str, [Gear; 4], &Arc<Content>); 7] = [
                ("T10 kit", kit(c), &content),
                ("effect off", with(c, staff), &off),
                ("Event Horizon", with(c, staff), &content),
                ("no pull", with(c, staff), &no_pull),
                ("no Slowed", with(c, staff), &no_slow),
                ("no damage", with(c, staff), &no_hurt),
                ("pull only", with(c, staff), &only_pull),
            ];
            let mut base = 0.0;
            for (k, (what, equip, pack)) in rows.iter().enumerate() {
                install(pack);
                let r = par(SEEDS, |s| survival_run(pack, c, *equip, 700 + s as u64, held));
                let m = |f: fn(&Survival) -> f64| mean(&r.iter().map(f).collect::<Vec<_>>());
                let lost = m(|x| x.lost);
                if k == 1 {
                    base = lost;
                }
                println!(
                    "| {} | {what} | {}/{SEEDS} | {:.0} | {:.1} | {} | {:.2} | {:.0}% | {:.1} | {:.2} |",
                    class_name(c),
                    r.iter().filter(|x| x.secs >= 120.0).count(),
                    m(|x| x.secs),
                    lost,
                    if k == 0 { "-".into() } else { format!("{:+.1}%", pct(lost, base)) },
                    m(|x| x.near),
                    m(|x| x.engaged),
                    m(|x| x.drift),
                    m(|x| x.volleys)
                );
            }
        }
    }
    install(&content);
}

/// EXPECTATION THAT FAILS, BY DESIGN OF THE HARNESS, NOT OF THE GAME (docs/unique-utility.md
/// section 4.2). With the class benchmark's survival harness a Wizard with Event Horizon loses
/// about 70% more health a second than with the staff's effect off (17.1 against 10.0 over
/// 10 seeds). The cause is the harness: the pack keeps the home it was spawned at, and the
/// controller, which backs away and circles without limit, drifts about 25 tiles from there,
/// which is the leash (`config::LEASH`, 16 tiles, plus the enemies' sight, 9). There the pack
/// gives up the chase and walks home, so with the effect off it fights for only about a
/// third of the run. The Singularity's pull, holding the pack
/// back while its Slowed keeps it from walking out of the pull, keeps the controller nearer
/// its start (19 tiles against 25), so the pack stays inside its leash and fires about twice
/// as many volleys. Hits per volley are unchanged. With the pack held in the fight the
/// Singularity lowers damage taken (`event_horizon_lowers_damage_taken_in_a_held_fight`).
/// So this stays ignored: it measures the harness's leash, not the staff.
/// `cargo test --release -p lw-kernel -j 2 --test unique_utility expect_event_horizon_not_to_raise_damage_taken -- --ignored`
#[test]
#[ignore]
fn expect_event_horizon_not_to_raise_damage_taken() {
    let _l = lock();
    let (content, _) = bench_content();
    let staff = ugear(&content, HORIZON);
    let off = Arc::new(proc_off(&content, UNIQUES[HORIZON].2));
    let lost = |pack: &Arc<Content>| -> f64 {
        install(pack);
        mean(&par(10, |s| survival(pack, WIZARD, with(WIZARD, staff), 700 + s as u64).1))
    };
    let (with_effect, without) = (lost(&content), lost(&off));
    install(&content);
    println!("health lost a second: {with_effect:.1} with the Singularity, {without:.1} without");
    assert!(with_effect <= without * 1.15, "the Singularity should not raise its wearer's damage taken ({with_effect:.1} against {without:.1})");
}

/// The Event Horizon lead explained (docs/unique-utility.md section 4.2), pinned on a Wizard
/// in the survival pack, 4 seeds. In the class benchmark's harness the pack is leashed to
/// where it was spawned and, with the staff's effect off, spends much of the run walking home;
/// the Singularity keeps it fighting longer, which is all of the extra damage. Held in the
/// fight (no leash), the Singularity's pull and Slowed lower its wearer's damage taken.
#[test]
fn event_horizon_lowers_damage_taken_in_a_held_fight() {
    let _l = lock();
    let (content, _) = bench_content();
    let staff = ugear(&content, HORIZON);
    let off = Arc::new(proc_off(&content, UNIQUES[HORIZON].2));
    let run = |pack: &Arc<Content>, held: bool| -> (f64, f64) {
        install(pack);
        let r = par(4, |s| survival_run(pack, WIZARD, with(WIZARD, staff), 700 + s as u64, held));
        (mean(&r.iter().map(|x| x.lost).collect::<Vec<_>>()), mean(&r.iter().map(|x| x.engaged).collect::<Vec<_>>()))
    };
    let ((on_leashed, on_engaged), (off_leashed, off_engaged)) = (run(&content, false), run(&off, false));
    let ((on_held, on_held_engaged), (off_held, off_held_engaged)) = (run(&content, true), run(&off, true));
    install(&content);
    println!("leashed: lost {on_leashed:.1} on / {off_leashed:.1} off, pack engaged {on_engaged:.0}% / {off_engaged:.0}%");
    println!("held:    lost {on_held:.1} on / {off_held:.1} off, pack engaged {on_held_engaged:.0}% / {off_held_engaged:.0}%");
    // Leashed, the effect-off pack is out of the fight much of the time, and the Singularity
    // keeps it in: that is where the extra damage comes from.
    assert!(off_engaged < 70.0 && on_engaged > off_engaged + 15.0, "leash: pack engaged {on_engaged:.0}% with the Singularity, {off_engaged:.0}% without");
    // Held, both fight the whole run, and the Singularity lowers the damage taken.
    assert!(on_held_engaged > 90.0 && off_held_engaged > 90.0, "held: pack engaged {on_held_engaged:.0}% / {off_held_engaged:.0}%");
    assert!(on_held <= off_held, "held in the fight, the Singularity should not raise damage taken ({on_held:.1} against {off_held:.1})");
}

#[derive(Clone, Copy, Default)]
struct Attempt {
    cleared: bool,
    secs: f64,
    deaths: u32,
    left_pct: f64,
}

/// One character against `boss` in the open, 7 tiles north, at its dungeon's tier and danger,
/// with the class benchmark's controller and potions, until either dies or `limit` seconds
/// (`class_bench.rs` `fight_boss`, alone).
fn fight_boss(content: &Arc<Content>, class: u8, equip: [Gear; 4], boss: &str, dungeon: &str, seed: u64, limit: u32) -> Attempt {
    let d = content.dungeons.iter().find(|d| d.id == dungeon).unwrap_or_else(|| panic!("dungeon {dungeon}"));
    let (tier, danger) = (d.tier, d.danger.max(d.tier));
    let mut w = arena(content, seed);
    let me = w.terrain.realm();
    let id = hero(&mut w, class, equip, seed * 31, me);
    let m = w.spawn_monster(enemy(content, boss), tier.min(MAX_TIER), V2::new(me.x, me.y - tiles(7))) as usize;
    w.monsters[m].danger = danger;
    w.monsters[m].hp = w.monsters[m].max_hp(content);
    let max = w.monsters[m].max_hp(content) as f64;
    let deaths0 = w.chars[id as usize].deaths;
    let (mut t, mut low) = (0u32, max);
    while t < limit * TICK_HZ && w.monsters[m].respawn_at == 0 && w.chars[id as usize].deaths == deaths0 {
        control(&mut w, id, &[], FIGHT, t);
        w.step();
        t += 1;
        if w.monsters[m].respawn_at == 0 {
            low = low.min(w.monsters[m].hp as f64);
        }
        if t % TICK_HZ == 0 {
            quiet(&mut w, me, &[m]);
        }
    }
    let cleared = w.monsters[m].respawn_at != 0;
    Attempt { cleared, secs: t as f64 / TICK_HZ as f64, deaths: w.chars[id as usize].deaths - deaths0, left_pct: if cleared { 0.0 } else { low.max(0.0) * 100.0 / max } }
}

/// Boss time-to-kill: each unique on the wearers the class benchmark rates strongest with it,
/// alone against The Last Astronomer (Dead Observatory) and The Fallen King (Crownless Keep),
/// the class benchmark's controller with potions, 5 seeds, 300 s; against the T10 kit and
/// the unique without its effect.
#[test]
#[ignore]
fn measure_bosses() {
    let _l = lock();
    const SEEDS: usize = 5;
    let (content, _) = bench_content();
    let picks: [(usize, &[u8]); 6] = [(VIAL, &[ASSASSIN]), (HORIZON, &[WIZARD, MAGE]), (BREAKER, &[DEATH_KNIGHT, PALADIN]), (ORIGIN, &[MAGE]), (MANTLE, &[PRIEST_CLASS, MAGE]), (SEAL, &[MAGE, ARCHER, KNIGHT])];
    for (boss, dungeon) in [("the-last-astronomer", "dead-observatory"), ("the-fallen-king", "crownless-keep")] {
        println!("\n{boss} ({dungeon}), alone in the open, the class benchmark's controller with potions, 300 s limit, {SEEDS} seeds");
        println!("| Unique | Class | Loadout | Cleared | Mean seconds (cleared) | Deaths | Boss health left | TTK vs T10 |");
        println!("|---|---|---|---|---|---|---|---|");
        for (u, classes) in picks {
            let g = ugear(&content, u);
            let off = Arc::new(proc_off(&content, UNIQUES[u].2));
            for &c in classes {
                let mut base = f64::NAN;
                for (k, (what, equip, pack)) in [("T10 kit", kit(c), &content), (UNIQUES[u].0, with(c, g), &content), ("effect off", with(c, g), &off)].iter().enumerate() {
                    install(pack);
                    let r = par(SEEDS, |s| fight_boss(pack, c, *equip, boss, dungeon, 1000 + s as u64, 300));
                    let won: Vec<f64> = r.iter().filter(|a| a.cleared).map(|a| a.secs).collect();
                    let ttk = if won.is_empty() { f64::NAN } else { mean(&won) };
                    if k == 0 {
                        base = ttk;
                    }
                    println!(
                        "| {} | {} | {what} | {}/{SEEDS} | {} | {} | {:.0}% | {} |",
                        UNIQUES[u].0,
                        class_name(c),
                        won.len(),
                        if ttk.is_nan() { "-".into() } else { format!("{ttk:.0}") },
                        r.iter().map(|a| a.deaths).sum::<u32>(),
                        mean(&r.iter().map(|a| a.left_pct).collect::<Vec<_>>()),
                        if ttk.is_nan() || base.is_nan() { "-".into() } else { format!("{:+.1}%", pct(ttk, base)) }
                    );
                }
            }
        }
    }
    install(&content);
}
