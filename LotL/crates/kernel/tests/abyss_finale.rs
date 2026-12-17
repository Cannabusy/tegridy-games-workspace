//! REV-012: the Abyss's last boss. `measure_abyss_clear` collapses a realm with an endgame party
//! inside (the only way into the Abyss, `World::close_realm`) and times the three stages to the
//! throne boss's death through the real game: the clear time the finale row is set against.
//!
//!     cargo test --release -p lw-kernel --test abyss_finale -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::harness::Harness;
use lw_kernel::world::{Kind, LOOT_SRC_FINAL};
use std::sync::Arc;

fn pack() -> Arc<lw_kernel::content::Content> {
    Arc::new(lw_kernel::content::Content::shipped())
}

/// One collapse with `party` endgame residents (level 20, T10) in realm 0 and nobody else:
/// seconds from the collapse to the throne boss's death (None: not within the Abyss's time),
/// the gates opened, and deaths.
fn abyss_run(party: usize, seed: u64) -> (Option<u32>, u8, u32) {
    let (t, gates, deaths, _) = abyss_run_with(party, seed, false);
    (t, gates, deaths)
}

/// `abyss_run`, with the REV-012 finale row on or off; also the throne boss's pieces as logged.
fn abyss_run_with(party: usize, seed: u64, finale: bool) -> (Option<u32>, u8, u32, Vec<lw_kernel::item::Gear>) {
    let r = abyss_run_full(party, seed, finale, false);
    (r.done, r.gates, r.deaths, r.finale)
}

/// What one collapse and clear gave: seconds to the throne boss's death, the gates opened, the
/// second each gate opened (a stage boss's death), deaths, the throne's pieces and everything
/// the table path logged (`LOOT_SRC_TABLE`: with `--older-dungeon-loot`, the stage pieces).
struct AbyssRun {
    done: Option<u32>,
    gates: u8,
    gate_secs: [Option<u32>; 3],
    deaths: u32,
    finale: Vec<lw_kernel::item::Gear>,
    table: Vec<lw_kernel::item::Gear>,
}

/// `abyss_run_with`, also with the PC-04 stage rewards (`--older-dungeon-loot`) on or off.
fn abyss_run_full(party: usize, seed: u64, finale: bool, older: bool) -> AbyssRun {
    let content = pack();
    let mut h = Harness::new(WorldConfig::for_seats(0xAB55 + seed, party as u32), content, 0);
    h.world.econ_cfg.finale = finale;
    h.world.econ_cfg.older_dungeon_loot = older;
    h.world.sites.clear();
    let ids: Vec<usize> = (0..h.world.chars.len()).filter(|&i| h.world.chars[i].kind == Kind::Resident).collect();
    let realm_at = h.world.terrain.realm();
    for (n, &id) in ids.iter().enumerate() {
        use lw_kernel::{class, item};
        let cl = [class::KNIGHT, class::PALADIN, class::ARCHER, class::MAGE, class::WARRIOR, class::NECROMANCER, class::HUNTER, class::WIZARD][n % 8];
        h.world.chars[id].class = cl;
        h.world.grant_maturity(id as u32, 20, 10);
        let c = &mut h.world.chars[id];
        // Endgame: T10 in every slot, a ring, every elixir drunk (as `dungeon_runs` does).
        c.equip = [item::weapon(cl, 10), item::ability(cl, 10), item::armor(cl, 10), item::ring(0, 5)];
        c.elixirs = std::array::from_fn(|k| class::elixir_cap(cl, k));
        c.recompute();
        c.hp = c.max_hp();
        c.pos = realm_at;
    }
    let k = h.world.terrain.realm_of(realm_at).expect("a realm");
    h.world.loot_log = Some(Vec::new());
    h.world.close_realm(k);
    let tick0 = h.world.tick;
    for &id in &ids {
        let me = h.world.chars[id];
        h.director.brains[id].summoned(&me, &h.world.senses(), h.world.tick);
    }
    let slot = h.world.terrain.pocket_at(h.world.chars[ids[0]].pos).expect("dragged into the Abyss");
    let limit = secs(h.world.tune.get(lw_kernel::tune::ABYSS_SECS) as u32);
    let mut done = None;
    let mut gate_secs = [None; 3];
    while h.world.tick - tick0 < limit {
        h.step();
        let open = h.world.gates_open[slot.min(h.world.gates_open.len() - 1)];
        for (g, at) in gate_secs.iter_mut().enumerate().filter(|(g, at)| at.is_none() && open & 1 << g != 0) {
            let _ = g;
            *at = Some((h.world.tick - tick0) / TICK_HZ);
        }
        if std::env::var("ABYSS_TRACE").is_ok() && (h.world.tick - tick0) % secs(60) == 0 {
            let w = &h.world;
            let h_gates_len = w.gates_open.len();
            let inside = ids.iter().filter(|&&i| w.chars[i].alive() && w.terrain.pocket_at(w.chars[i].pos) == Some(slot)).count();
            let inst = w.instances[slot];
            let live = (inst.first..inst.first + inst.count).filter(|&m| w.monsters[m as usize].respawn_at == 0).count();
            println!("    {:>4} s: alive inside {inside}/{}, monsters left {live}/{}, gates {:#b}, deaths {}", (w.tick - tick0) / TICK_HZ, ids.len(), inst.count, w.gates_open[slot.min(h_gates_len - 1)], ids.iter().map(|&i| w.chars[i].deaths).sum::<u32>());
        }
        if h.world.loot_log.as_ref().unwrap().iter().any(|e| e.0 == LOOT_SRC_FINAL) {
            done = Some((h.world.tick - tick0) / TICK_HZ);
            break;
        }
    }
    let deaths = ids.iter().map(|&i| h.world.chars[i].deaths).sum();
    let log = h.world.loot_log.as_ref().unwrap();
    let pieces = log.iter().filter(|e| e.0 == LOOT_SRC_FINAL).map(|e| e.4).collect();
    let table = log.iter().filter(|e| e.0 == lw_kernel::world::LOOT_SRC_TABLE).map(|e| e.4).collect();
    AbyssRun { done, gates: h.world.gates_open[slot.min(h.world.gates_open.len() - 1)], gate_secs, deaths, finale: pieces, table }
}

use lw_kernel::item;
use lw_kernel::progression::{finale_per_clear, EconConfig, FINALE_OTHER, FINALE_OWN};

/// Expected Legendary and Divine of the three pieces, counted over `n` draws.
fn count(finale: bool, n: u64) -> (f64, f64) {
    let (mut l, mut d) = (0u64, 0u64);
    for i in 0..n {
        for g in item::drop_final_boss_with(Some(lw_kernel::class::KNIGHT), finale, lw_kernel::rng::mix(i ^ 0xF1)) {
            let r = item::item(g).unwrap().mods.rarity;
            l += (r == 3) as u64;
            d += (r == 4) as u64;
        }
    }
    (l as f64 / n as f64, d as f64 / n as f64)
}

#[test]
fn the_flag_parses_and_off_is_live() {
    assert!(EconConfig::FLAGS.contains(&"--abyss-finale"));
    assert!(EconConfig::from_args(&["--abyss-finale".into()]).finale);
    assert!(!EconConfig::from_args(&[]).finale && !EconConfig::B_CAT.finale);
    assert_eq!(FINALE_OWN.iter().sum::<u32>(), 1_000_000);
    assert_eq!(FINALE_OTHER.iter().sum::<u32>(), 1_000_000);
    // Off, the throne's pieces are exactly the live ones, bit for bit.
    for i in 0..2_000u64 {
        let r = lw_kernel::rng::mix(i);
        assert_eq!(item::drop_final_boss_with(Some((i % 8) as u8), false, r), item::drop_final_boss(Some((i % 8) as u8), r));
    }
}

#[test]
fn the_finale_row_hits_its_targets_per_clear() {
    let (l, d) = finale_per_clear();
    assert!((0.10..=0.20).contains(&l) && (0.015..=0.03).contains(&d), "row {l} / {d}");
    let (cl, cd) = count(true, 200_000);
    assert!((cl - l).abs() < 0.006 && (cd - d).abs() < 0.0015, "drawn {cl} / {cd}, row {l} / {d}");
    // Live, for the record: the chained odds give several times that.
    let (ll, ld) = count(false, 200_000);
    assert!(ll > 0.6 && ld > 0.12, "live {ll} / {ld}");
    // The same pieces either way: only rarity (and enchantments) change.
    for i in 0..2_000u64 {
        let r = lw_kernel::rng::mix(i ^ 0xBEEF);
        let (a, b) = (item::drop_final_boss_with(Some(2), false, r), item::drop_final_boss_with(Some(2), true, r));
        for k in 0..3 {
            let (x, y) = (item::item(a[k]).unwrap(), item::item(b[k]).unwrap());
            assert_eq!((x.tier, x.slot, x.kind, item::base(a[k])), (y.tier, y.slot, y.kind, item::base(b[k])));
        }
    }
}

/// Through the game: a real collapse and clear with the row on hands the killer three throne
/// pieces, the same pieces as with it off, only their rarity drawn from the row.
#[test]
fn a_real_clear_uses_the_row() {
    let (t0, _, _, off) = abyss_run_with(8, 0, false);
    let (t1, _, _, on) = abyss_run_with(8, 0, true);
    assert!(t0.is_some() && t1.is_some(), "an endgame eight clears the Abyss");
    assert_eq!(off.len(), 3);
    assert_eq!(on.len(), 3);
    for k in 0..3 {
        let (x, y) = (item::item(off[k]).unwrap(), item::item(on[k]).unwrap());
        assert_eq!((x.tier, x.slot, x.kind, item::base(off[k])), (y.tier, y.slot, y.kind, item::base(on[k])));
    }
}

/// PC-04 (`--older-dungeon-loot`): through the game, with the stage rewards on, the throne
/// hands out exactly the pieces it does with them off (the approved finale is not touched),
/// and the stage bosses leave pieces that are never Legendary or Divine.
#[test]
fn stage_rewards_leave_the_real_finale_alone() {
    let off = abyss_run_full(8, 0, true, false);
    let on = abyss_run_full(8, 0, true, true);
    assert!(off.done.is_some() && on.done.is_some(), "an endgame eight clears the Abyss");
    assert_eq!(off.finale, on.finale, "the same throne pieces, rarity and all");
    assert!(off.table.is_empty(), "no stage reward with the flag off: {:?}", off.table);
    assert!(on.table.len() >= 2, "each stage boss left its looters a piece: {:?}", on.table);
    for &g in &on.table {
        let it = item::item(g).expect("a piece");
        assert!(it.slot <= item::RING && !it.untiered() && (1..=2).contains(&it.mods.rarity), "{}: Uncommon or Rare only", it.name());
    }
}

/// PC-04: when each stage boss falls (its gate opens), for the stage-against-finale per-hour
/// table of docs/older-dungeon-rewards-2026-12-17.md.
#[test]
#[ignore]
fn measure_abyss_stage_times() {
    println!("party,world,gate_s,halls_s,throne_s,cleared_s,stage_pieces");
    for party in [5usize, 8] {
        for seed in 0..10u64 {
            let r = abyss_run_full(party, seed, true, true);
            let s = |x: Option<u32>| x.map_or(String::new(), |v| v.to_string());
            println!("{party},{seed},{},{},{},{},{}", s(r.gate_secs[0]), s(r.gate_secs[1]), s(r.gate_secs[2]), s(r.done), r.table.len());
        }
    }
}

#[test]
#[ignore]
fn measure_abyss_clear() {
    for party in [5usize, 8] {
        for seed in 0..10u64 {
            let (t, gates, deaths) = abyss_run(party, seed);
            println!("party {party}, world {seed}: {} ; gates opened {gates:#b}, deaths {deaths}", t.map_or("not cleared in the Abyss's time".to_string(), |s| format!("cleared in {s} s")));
        }
    }
}

#[test]
#[ignore]
fn print_d20_ordinary() {
    use lw_kernel::progression::RARITY_B;
    let gear = lw_kernel::loot::LIVE.ring_bp(20).0 as f64 / 10_000.0;
    let row = RARITY_B.row(20);
    for kph in [700.0, 2600.0] {
        println!("D20 {kph} kills/h: gear {:.4}/kill, Legendary {:.4}/h, Divine {:.5}/h; row {:?}", gear, kph * gear * row[3] as f64 / 1e6, kph * gear * row[4] as f64 / 1e6, row);
    }
    println!("boss D20 row {:?}", lw_kernel::progression::RARITY_B_BOSS.row(20));
}

/// How often a realm collapses in a populated world: residents only, `seats` of them, one
/// world-hour (or `ABYSS_HOURS`), elites counted every five minutes and each collapse timed.
#[test]
#[ignore]
fn measure_collapse_cadence() {
    let seats: u32 = std::env::var("ABYSS_SEATS").ok().and_then(|v| v.parse().ok()).unwrap_or(175);
    let hours: u32 = std::env::var("ABYSS_HOURS").ok().and_then(|v| v.parse().ok()).unwrap_or(1);
    let mut h = Harness::new(WorldConfig::for_seats(0xC011, seats), pack(), 0);
    let start = std::time::Instant::now();
    let mut was = h.world.closed_until;
    let mut collapses = 0;
    for t in 1..=hours * 3600 * TICK_HZ {
        h.step();
        for k in 0..was.len() {
            if was[k] == 0 && h.world.closed_until[k] != 0 {
                collapses += 1;
                println!("    {:>5} s: realm {k} collapsed ({} in it)", t / TICK_HZ, "-");
            }
        }
        was = h.world.closed_until;
        if t % secs(300) == 0 {
            println!("  {:>5} s: elites {:?}, realms up {:?}, closed {:?}  ({:.0} s real)", t / TICK_HZ, h.world.elites, h.world.realm_up, h.world.closed_until.map(|c| c != 0), start.elapsed().as_secs_f64());
        }
    }
    println!("{seats} residents, {hours} h: {collapses} collapses");
}
