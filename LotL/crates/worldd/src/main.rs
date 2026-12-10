//! Headless world runner.
//!
//!   worldd bench        [--seed N]                         tick cost and bandwidth estimate by world size
//!   worldd soak         [--seed N] [--seats N] [--hours N] [--visitors N]   a living world at full speed
//!   worldd determinism  [--seed N] [--seats N]             two runs, compared hash by hash

use lw_kernel::config::*;
use lw_kernel::fx::sq;
use lw_kernel::harness::Harness;
use lw_kernel::world::{Kind, Milestone};
use std::time::Instant;

/// The content pack in the working folder, or the one in the source tree.
fn pack() -> std::sync::Arc<lw_kernel::content::Content> {
    use lw_kernel::content::Content;
    std::sync::Arc::new(Content::load(std::path::Path::new("content")).unwrap_or_else(|_| Content::shipped()))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let flag = |name: &str, default: u64| -> u64 {
        args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).and_then(|v| v.parse().ok()).unwrap_or(default)
    };
    let seats = flag("--seats", 300) as u32;
    match args.first().map(String::as_str) {
        Some("bench") => bench(flag("--seed", 1)),
        Some("soak") => soak(flag("--seed", 1), seats, flag("--hours", 4) as u32, flag("--visitors", seats as u64) as u32),
        Some("determinism") => determinism(flag("--seed", 1), seats),
        _ => eprintln!("usage: worldd bench | soak | determinism   (see the top of main.rs for flags)"),
    }
}

fn percentile(sorted: &[u64], p: f64) -> u64 {
    if sorted.is_empty() {
        return 0;
    }
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn mean(v: &[u64]) -> f64 {
    if v.is_empty() {
        0.0
    } else {
        v.iter().sum::<u64>() as f64 / v.len() as f64
    }
}

/// Worst case for the server: every seat is a resident, so every character costs a brain.
/// Characters start at seeded levels so all five tiers and their bullet patterns are in play.
fn bench(seed: u64) {
    println!("Tick cost with every seat held by a resident. 4 minutes of warm-up, then 2 minutes measured.");
    println!("Budget per tick at 30 Hz: 33.3 ms. Target: p99 under 8 ms.\n");
    println!(
        "{:>5} {:>8} | {:>7} {:>7} {:>7} {:>7} | {:>6} {:>6} | {:>7} {:>7} {:>7}",
        "seats", "monsters", "mean ms", "p50 ms", "p99 ms", "max ms", "world", "brains", "bullets", "volleys", "engaged"
    );
    let mut net = Vec::new();
    for seats in [300u32, 600, 1200, 2400, 3000, 4800] {
        let mut h = Harness::new(WorldConfig::for_seats(seed, seats), pack(), 0);
        h.mature();
        for _ in 0..secs(240) {
            h.step();
        }

        let n = secs(120) as usize;
        let mut total = Vec::with_capacity(n);
        let (mut t_world, mut t_brain) = (0u64, 0u64);
        let (mut bullets, mut volleys, mut engaged) = (0u64, 0u64, 0u64);
        // Replication estimate: every 8th character is treated as a connected client.
        let watchers: Vec<u32> = (0..seats).step_by(8).collect();
        let mut events = vec![0u64; watchers.len()];
        let (mut ents, mut seen, mut snap, mut naive, mut evented) =
            (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());

        for k in 0..n {
            let t0 = Instant::now();
            h.world.step();
            let t1 = Instant::now();
            h.director.run(&mut h.world);
            h.seats.update(&mut h.world, &mut h.director);
            let t2 = Instant::now();
            total.push((t2 - t0).as_nanos() as u64);
            t_world += (t1 - t0).as_nanos() as u64;
            t_brain += (t2 - t1).as_nanos() as u64;
            bullets += h.world.stats.bullets as u64;
            volleys += h.world.stats.volleys as u64;
            engaged += h.world.stats.engaged as u64;

            // Not timed: what would each client be sent? Sampled once per second per client.
            for (wi, &w) in watchers.iter().enumerate() {
                let pos = h.world.chars[w as usize].pos;
                events[wi] += h.world.spawned.iter().filter(|p| p.dist2(pos) <= sq(VIEW_RADIUS)).count() as u64;
                if (k + 1) % TICK_HZ as usize == 0 {
                    let (chars, mons, live) = h.world.count_in_view(pos);
                    let e = (chars + mons) as u64;
                    ents.push(e);
                    seen.push(live as u64);
                    snap.push(15 * (SNAP_HEADER + SNAP_ENTITY * e) * 8);
                    naive.push(15 * BULLET_BYTES * live as u64 * 8);
                    evented.push(VOLLEY_BYTES * events[wi] * 8);
                    events[wi] = 0;
                }
            }
        }

        total.sort_unstable();
        let ms = |ns: u64| ns as f64 / 1e6;
        println!(
            "{:>5} {:>8} | {:>7.2} {:>7.2} {:>7.2} {:>7.2} | {:>6.2} {:>6.2} | {:>7.0} {:>7.0} {:>7.0}",
            seats,
            h.world.monsters.len(),
            ms(total.iter().sum::<u64>() / n as u64),
            ms(percentile(&total, 0.50)),
            ms(percentile(&total, 0.99)),
            ms(*total.last().unwrap()),
            ms(t_world / n as u64),
            ms(t_brain / n as u64),
            bullets as f64 / n as f64,
            volleys as f64 / n as f64,
            engaged as f64 / n as f64,
        );
        for v in [&mut ents, &mut seen, &mut snap, &mut naive, &mut evented] {
            v.sort_unstable();
        }
        net.push((seats, ents, seen, snap, naive, evented));
    }

    println!("\nWhat one client would be sent, estimated. Assumed wire sizes: 15 Hz snapshots of a");
    println!("{SNAP_HEADER}-byte header plus {SNAP_ENTITY} bytes per entity; {VOLLEY_BYTES} bytes per volley event; {BULLET_BYTES} bytes per bullet per snapshot if");
    println!("bullets were replicated one by one. Mean / 95th percentile / max across clients and seconds.\n");
    println!(
        "{:>5} | {:>20} | {:>20} | {:>22} | {:>22} | {:>20}",
        "seats", "entities in view", "bullets in view", "snapshot kbps", "bullets one by one kbps", "volley events kbps"
    );
    let cell = |v: &[u64], div: f64| {
        format!("{:.1} / {:.1} / {:.1}", mean(v) / div, percentile(v, 0.95) as f64 / div, *v.last().unwrap_or(&0) as f64 / div)
    };
    for (seats, ents, seen, snap, naive, evented) in &net {
        println!(
            "{:>5} | {:>20} | {:>20} | {:>22} | {:>22} | {:>20}",
            seats,
            cell(ents, 1.0),
            cell(seen, 1.0),
            cell(snap, 1000.0),
            cell(naive, 1000.0),
            cell(evented, 1000.0)
        );
    }
}

/// Wire-size assumptions for the bandwidth estimate, in bytes.
const SNAP_HEADER: u64 = 12;
const SNAP_ENTITY: u64 = 6;
const VOLLEY_BYTES: u64 = 16;
const BULLET_BYTES: u64 = 5;

fn clock(tick: u32) -> String {
    let s = tick / TICK_HZ;
    format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60)
}

/// A fresh world from level 1, run as fast as the machine allows, audited every tick.
fn soak(seed: u64, seats: u32, hours: u32, visitors: u32) {
    let mut h = Harness::new(WorldConfig::for_seats(seed, seats), pack(), visitors);
    h.audit = true;
    println!("Soak: {seats} seats, {visitors} stand-in visitor accounts, {hours} simulated hours, seed {seed}.");
    println!("Seat invariant asserted every tick, ledger conservation every 10 seconds.\n");
    println!(
        "{:>4} {:>8} {:>7} {:>7} {:>7} {:>7} {:>9} | {:>5} {:>5} {:>7} {:>6} | {:>7}",
        "hour", "visitors", "resting", "avg lvl", "max lvl", "deaths", "money", "herb", "ore", "essence", "potion", "trades"
    );
    let start = Instant::now();
    for hour in 1..=hours {
        for _ in 0..secs(3600) {
            h.step();
        }
        let w = &h.world;
        let levels: Vec<u64> = w.chars.iter().map(|c| c.level as u64).collect();
        let deaths: u32 = w.chars.iter().map(|c| c.deaths).sum();
        let trades: u64 = w.market.books.iter().map(|b| b.trades).sum();
        println!(
            "{:>4} {:>8} {:>7} {:>7.1} {:>7} {:>7} {:>9} | {:>5} {:>5} {:>7} {:>6} | {:>7}",
            hour,
            h.seats.visitors_online,
            h.seats.resting(),
            mean(&levels),
            levels.iter().max().unwrap(),
            deaths,
            w.money_supply(),
            w.market.books[HERB].last,
            w.market.books[ORE].last,
            w.market.books[ESSENCE].last,
            w.market.books[POTION].last,
            trades
        );
    }
    let wall = start.elapsed().as_secs_f64();
    let sim = (hours * 3600) as f64;
    println!("\n{:.0} simulated seconds in {:.1} s of wall time: {:.0}x real time.", sim, wall, sim / wall);

    let s = h.seats.stats;
    println!(
        "Seats: {} logins, {} logouts. {} displacements served at once by an idle resident, {} after a wind-down (average {:.0} s, longest {:.0} s).",
        s.logins,
        s.logouts,
        s.immediate,
        s.wound_down,
        s.wind_ticks_total as f64 / s.wound_down.max(1) as f64 / TICK_HZ as f64,
        s.wind_ticks_max as f64 / TICK_HZ as f64
    );
    let l = &h.world.ledger;
    println!("Ledger: gold minted {}, burned {}. Conservation held on every audit.", l.gold_minted, l.gold_burned);
    for item in 0..ITEM_COUNT {
        let b = &h.world.market.books[item];
        println!(
            "  {:<8} minted {:>7}  burned {:>7}  traded {:>6} units in {:>5} trades  book: {} bids, {} asks",
            ITEM_NAMES[item], l.minted[item], l.burned[item], b.volume, b.trades, b.bids.len(), b.asks.len()
        );
    }

    println!("\nChronicle, the world's firsts:");
    for e in &h.world.chronicle {
        let c = &h.world.chars[e.who as usize];
        let who = match c.kind {
            Kind::Resident => format!("resident #{}", c.id),
            Kind::Visitor => format!("visitor #{}", c.id),
        };
        let what = match e.what {
            Milestone::Level(l) => format!("first to reach level {l}"),
            Milestone::TierKill(t) => format!("first tier {t} kill"),
            Milestone::Weapon(w) => format!("first tier {w} weapon"),
        };
        println!("  {:>8}  {who:<14} {what}", clock(e.tick));
    }

    // Same rules, different seeds, different lives.
    println!("\nResidents at the extremes (courage / greed / diligence / aim / dodge talent out of 255):");
    let mut res: Vec<u32> = h.world.chars.iter().filter(|c| c.kind == Kind::Resident).map(|c| c.id).collect();
    res.sort_by_key(|&id| std::cmp::Reverse(h.world.chars[id as usize].level as u64 * 1_000_000 + h.world.chars[id as usize].xp as u64));
    for &id in res.iter().take(3).chain(res.iter().rev().take(3)) {
        let c = &h.world.chars[id as usize];
        let b = &h.director.brains[id as usize];
        let p = b.persona;
        println!(
            "  #{:<4} level {:>2}  weapon {}  kills {:>5}  deaths {:>3}  bank {:>6}  reaction {:>3} ms | {:>3} {:>3} {:>3} {:>3} {:>3}",
            c.id,
            c.level,
            c.weapon,
            c.kills,
            c.deaths,
            c.bank,
            b.reaction_ticks() as u32 * 1000 / TICK_HZ,
            p.courage,
            p.greed,
            p.diligence,
            p.aim_talent,
            p.dodge_talent
        );
    }
}

fn determinism(seed: u64, seats: u32) {
    let make = || {
        let mut h = Harness::new(WorldConfig::for_seats(seed, seats), pack(), seats / 2);
        h.audit = true;
        h
    };
    let (mut a, mut b) = (make(), make());
    println!("Two worlds, seed {seed}, {seats} seats, {} stand-in visitors, stepped side by side.", seats / 2);
    for tick in 1..=secs(600) {
        a.step();
        b.step();
        if tick % secs(60) == 0 {
            let (ha, hb) = (a.state_hash(), b.state_hash());
            println!("  tick {:>6}  {:016x}  {:016x}  {}", tick, ha, hb, if ha == hb { "match" } else { "DIVERGED" });
            if ha != hb {
                std::process::exit(1);
            }
        }
    }
    println!("Identical at every checkpoint.");
}
