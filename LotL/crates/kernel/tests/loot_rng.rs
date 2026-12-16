//! S45 (Austin, 2026-12-15 13:39 §1: "Investigate the measured boss Divine rarity discrepancy,
//! including possible RNG correlations"). How a kill's loot draws from the RNG, checked for bias
//! and for correlation between rolls, on the game's own functions.
//!
//! Every roll of a kill's gear comes from one 64-bit value per looter,
//! `g = rng::roll(seed ^ (idx << 8) ^ salt, tick, P_GEAR)` (`World::roll_loot`; `salt` 0 for the
//! killer, `mix((id + 1) << 32 ^ 0x5A4E)` for each other looter). A boss's first piece is
//! `item::drop_for_q(.., mix(g))`, its second is gated by `below(mix(g ^ 2), 100)` and drawn from
//! `mix(g ^ 3)`, its potion from `mix(g ^ 4)`; inside `drop_for_q` the rarity is a chain of
//! `mix` calls from `mix(r ^ 0xD5)`, one `below(.., 100)` per step. `emulate_boss` below is that
//! code path written out with the same shared functions; `emulation_is_the_kernel` checks it
//! item for item against real kills through `World::strike`, so the large samples below (which
//! skip the World for speed) measure the game's own rolls.
//!
//! The fast tests run a few hundred thousand seeded kills and must pass every check at
//! p > 1e-4; `loot_rng_audit` (`#[ignore]`) runs millions and writes `loot_rng_audit.csv` to
//! `LOTL_BENCH_OUT`:
//!
//!     LOTL_BENCH_THREADS=1 LOTL_BENCH_OUT=/path cargo test --release -p lw-kernel --test loot_rng loot_rng_audit -- --ignored --nocapture

use lw_kernel::config::*;
use lw_kernel::content::Content;
use lw_kernel::fx::*;
use lw_kernel::item::{self, Gear};
use lw_kernel::loot::{self, GearFinish, LIVE};
use lw_kernel::rng::{below, mix, roll};
use lw_kernel::world::{Kind, World};
use std::sync::Arc;

// ---- Statistics ------------------------------------------------------------------------------

fn ln_gamma(x: f64) -> f64 {
    // Lanczos (g = 7, n = 9).
    const C: [f64; 9] = [0.999_999_999_999_809_9, 676.520_368_121_885_1, -1_259.139_216_722_402_8, 771.323_428_777_653_1, -176.615_029_162_140_6, 12.507_343_278_686_905, -0.138_571_095_265_720_12, 9.984_369_578_019_572e-6, 1.505_632_735_149_311_6e-7];
    if x < 0.5 {
        return (std::f64::consts::PI / (std::f64::consts::PI * x).sin()).ln() - ln_gamma(1.0 - x);
    }
    let x = x - 1.0;
    let mut a = C[0];
    let t = x + 7.5;
    for (i, &c) in C.iter().enumerate().skip(1) {
        a += c / (x + i as f64);
    }
    0.5 * (2.0 * std::f64::consts::PI).ln() + (x + 0.5) * t.ln() - t + a.ln()
}

/// The regularized upper incomplete gamma Q(a, x).
fn gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x < a + 1.0 {
        let (mut sum, mut del, mut ap) = (1.0 / a, 1.0 / a, a);
        for _ in 0..10_000 {
            ap += 1.0;
            del *= x / ap;
            sum += del;
            if del.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        1.0 - sum * (-x + a * x.ln() - ln_gamma(a)).exp()
    } else {
        let tiny = 1e-300;
        let mut b = x + 1.0 - a;
        let mut c = 1.0 / tiny;
        let mut d = 1.0 / b;
        let mut h = d;
        for i in 1..10_000 {
            let an = -(i as f64) * (i as f64 - a);
            b += 2.0;
            d = an * d + b;
            if d.abs() < tiny {
                d = tiny;
            }
            c = b + an / c;
            if c.abs() < tiny {
                c = tiny;
            }
            d = 1.0 / d;
            let del = d * c;
            h *= del;
            if (del - 1.0).abs() < 1e-15 {
                break;
            }
        }
        (-x + a * x.ln() - ln_gamma(a)).exp() * h
    }
}

/// The chance of a chi-square of `df` degrees of freedom at least `x`.
fn chi2_p(x: f64, df: usize) -> f64 {
    gamma_q(df as f64 / 2.0, x / 2.0)
}

/// Two-sided normal p of a z score.
fn z_p(z: f64) -> f64 {
    chi2_p(z * z, 1)
}

/// Goodness of fit: observed counts against expected shares. Cells expected below 5 are merged
/// into their neighbour. (statistic, degrees of freedom, p)
fn gof(obs: &[u64], share: &[f64]) -> (f64, usize, f64) {
    let n: u64 = obs.iter().sum();
    let (mut o, mut e) = (Vec::new(), Vec::new());
    let (mut ao, mut ae) = (0.0, 0.0);
    for (k, &s) in share.iter().enumerate() {
        ao += obs[k] as f64;
        ae += s * n as f64;
        if ae >= 5.0 {
            o.push(ao);
            e.push(ae);
            (ao, ae) = (0.0, 0.0);
        }
    }
    if ae > 0.0 || ao > 0.0 {
        if let (Some(lo), Some(le)) = (o.last_mut(), e.last_mut()) {
            *lo += ao;
            *le += ae;
        }
    }
    let x: f64 = o.iter().zip(&e).map(|(o, e)| (o - e) * (o - e) / e).sum();
    let df = o.len().saturating_sub(1).max(1);
    (x, df, chi2_p(x, df))
}

/// Independence in a contingency table (rows x columns); rows and columns with no counts are
/// dropped. (statistic, degrees of freedom, p)
fn independence(t: &[Vec<u64>]) -> (f64, usize, f64) {
    let rows: Vec<&Vec<u64>> = t.iter().filter(|r| r.iter().sum::<u64>() > 0).collect();
    let cols: Vec<usize> = (0..t[0].len()).filter(|&c| rows.iter().map(|r| r[c]).sum::<u64>() > 0).collect();
    let n: f64 = rows.iter().map(|r| r.iter().sum::<u64>() as f64).sum();
    let mut x = 0.0;
    for r in &rows {
        let rs = r.iter().sum::<u64>() as f64;
        for &c in &cols {
            let cs: f64 = rows.iter().map(|rr| rr[c] as f64).sum();
            let e = rs * cs / n;
            x += (r[c] as f64 - e).powi(2) / e;
        }
    }
    let df = (rows.len().saturating_sub(1) * cols.len().saturating_sub(1)).max(1);
    (x, df, chi2_p(x, df))
}

/// The closed form of a quality profile: the chance of each rarity.
fn rarity_exact(q: loot::Quality) -> [f64; 5] {
    let mut p = [0.0; 5];
    let mut reach = 1.0;
    for r in q.least as usize..4 {
        // `below(rr, 100) < o` holds for ceil(o * 2^32 / 100) of the 2^32 high words.
        let o = ((q.odds[r] as u64 * (1u64 << 32)).div_ceil(lw_kernel::loot::ODDS_SCALE as u64)) as f64 / (1u64 << 32) as f64;
        p[r] = reach * (1.0 - o);
        reach *= o;
    }
    p[4] = reach;
    p
}

/// Wilson 95% interval of a share.
fn wilson(k: u64, n: u64) -> (f64, f64) {
    let (k, n, z) = (k as f64, n as f64, 1.959_964);
    let p = k / n;
    let c = (p + z * z / (2.0 * n)) / (1.0 + z * z / n);
    let h = z * (p * (1.0 - p) / n + z * z / (4.0 * n * n)).sqrt() / (1.0 + z * z / n);
    (c - h, c + h)
}

// ---- The game's rolls, written out ---------------------------------------------------------------

/// A looter's `g` for a kill (`World::roll_loot`).
fn gear_roll(seed: u64, idx: u32, tick: u32, salt: u64) -> u64 {
    roll(seed ^ ((idx as u64) << 8) ^ salt, tick, P_GEAR)
}

/// A helper's salt (`World::hurt_monster`, the loop over looters).
fn helper_salt(id: u32) -> u64 {
    mix((id as u64 + 1) << 32 ^ 0x5A4E)
}

/// A boss's tiered pieces from `g` (`World::roll_loot`, the `k.boss` branch; not a world event's
/// boss or the Abyss's last): the first always, the second at 50% x loot rate.
fn emulate_boss(g: u64, gear_danger: u8, class: u8, theme: u8, gear: GearFinish, lucky: u32) -> (Gear, Option<Gear>) {
    let p0 = item::drop_for_q(gear_danger, true, Some(class), theme, gear, mix(g));
    let p1 = (below(mix(g ^ 2), 100) < (50 * lucky / 100).min(100)).then(|| item::drop_for_q(gear_danger, true, Some(class), theme, gear, mix(g ^ 3)));
    (p0, p1)
}

fn rarity(g: Gear) -> usize {
    item::item(g).map_or(0, |it| (it.mods.rarity as usize).min(4))
}

/// The piece's slot in `LOOT_BIAS` order: weapon, armour, ability, ring.
fn slot(g: Gear) -> usize {
    let s = item::item(g).map_or(0, |it| it.slot);
    [item::WEAPON, item::ARMOR, item::ABILITY, item::RING].iter().position(|&x| x == s).unwrap_or(0)
}

/// Is it tiered equipment (not Untiered, not a set piece), as the comparison counts it?
fn tiered(g: Gear) -> bool {
    item::item(g).is_some_and(|it| it.slot <= item::RING && !it.untiered() && lw_kernel::set::of(item::def_id(g)).is_none())
}

// ---- The kernel, for the check ----------------------------------------------------------------

fn boss_world(content: &Arc<Content>, seed: u64) -> (World, u32) {
    let mut w = World::new(WorldConfig::for_seats(seed, 16), content.clone());
    w.sites.clear();
    let id = w.add_character(Kind::Visitor, seed, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let pos = V2::new(w.terrain.realm().x - tiles(8), w.terrain.realm().y);
    w.chars[id as usize].pos = pos;
    (w, id)
}

/// Kill `kind` once in the realm at `tier`; the idx and tick it died with, and the tiered gear
/// in its looter's bags.
fn kill(w: &mut World, who: u32, kind: u16, tier: u8) -> (u32, u32, Vec<Gear>) {
    let at = w.chars[who as usize].pos;
    let m = w.spawn_monster(kind, tier, V2::new(at.x + ONE, at.y)) as usize;
    let mm = &mut w.monsters[m];
    (mm.danger, mm.hp, mm.shield, mm.stun_until) = (tier, 1, 0, u32::MAX);
    w.bags.clear();
    let tick = w.tick;
    w.strike(m as u32, who, i32::MAX / 4);
    let mut got: Vec<Gear> = w.bags.iter().filter(|b| b.owner == who).flat_map(|b| b.items.iter().copied()).filter(|&g| tiered(g)).collect();
    got.sort_unstable();
    w.bags.clear();
    (m as u32, tick, got)
}

fn enemy(content: &Content, id: &str) -> u16 {
    content.monsters.iter().position(|m| m.id == id).unwrap_or_else(|| panic!("no enemy {id}")) as u16
}

/// The emulation gives the very items the kernel gives, kill for kill: a realm boss at
/// dangers 1, 10, 15 and 20, 600 kills each.
#[test]
fn emulation_is_the_kernel() {
    let content = Arc::new(Content::shipped());
    let boss = enemy(&content, "old-grizzly");
    let theme = content.monster(boss).loot;
    for (n, tier) in [1u8, 10, 15, 20].into_iter().enumerate() {
        let (mut w, id) = boss_world(&content, 0x5EED + n as u64);
        let lucky = w.chars[id as usize].loot_pct();
        let rules = LIVE.kill_rules(None, boss, true, tier, tier);
        let mut pieces = 0;
        for _ in 0..600 {
            let (idx, tick, got) = kill(&mut w, id, boss, tier);
            let (p0, p1) = emulate_boss(gear_roll(w.cfg.seed, idx, tick, 0), rules.gear_danger, lw_kernel::class::KNIGHT, theme, rules.gear, lucky);
            let mut want: Vec<Gear> = std::iter::once(p0).chain(p1).filter(|&g| tiered(g)).collect();
            want.sort_unstable();
            assert_eq!(got, want, "danger {tier}, monster {idx}");
            pieces += got.len();
        }
        assert!(pieces > 800, "both pieces counted");
    }
}

// ---- The samples ------------------------------------------------------------------------------

/// How a stream walks its kills.
#[derive(Clone, Copy)]
enum Stream {
    /// As the comparison benchmark: one world seed, monster index counting up, the tick still.
    Bench,
    /// As a live world: 4,096 monster slots reused, the tick moving on.
    Game,
}

#[derive(Clone)]
struct Tally {
    kills: u64,
    /// Rarity of all pieces, of first pieces, of second pieces.
    all: [u64; 5],
    first: [u64; 5],
    second: [u64; 5],
    /// First piece's rarity x second piece's (5 = no second piece).
    pair: Vec<Vec<u64>>,
    /// First piece's rarity x the potion roll's kind (health, mana, fury, ward, other).
    potion: Vec<Vec<u64>>,
    /// First piece's rarity x the next kill's first piece's rarity.
    lag: Vec<Vec<u64>>,
    /// Killer's first piece's rarity x a helper's (looter id 1) on the same kill.
    helper: Vec<Vec<u64>>,
    /// Rarity x slot, and slot counts.
    by_slot: Vec<Vec<u64>>,
    /// Rarity x whether the looter (a Knight) can wear it.
    by_fit: Vec<Vec<u64>>,
    /// Rarity x the piece's tier minus the lowest tier the roll can give.
    by_tier: Vec<Vec<u64>>,
    /// Ordinary monsters' gate: rarity of pieces that passed `below(g, 10000) < 1650` (the boss
    /// profile, as the candidate's dungeon monsters), and of the ordinary profile.
    gated_boss: [u64; 5],
    gated_ordinary: [u64; 5],
}

impl Tally {
    fn new() -> Tally {
        let t = |r: usize, c: usize| vec![vec![0u64; c]; r];
        Tally { kills: 0, all: [0; 5], first: [0; 5], second: [0; 5], pair: t(5, 6), potion: t(5, 5), lag: t(5, 5), helper: t(5, 5), by_slot: t(5, 4), by_fit: t(5, 2), by_tier: t(5, 3), gated_boss: [0; 5], gated_ordinary: [0; 5] }
    }

    fn add(&mut self, o: &Tally) {
        self.kills += o.kills;
        for r in 0..5 {
            (self.all[r], self.first[r], self.second[r], self.gated_boss[r], self.gated_ordinary[r]) = (self.all[r] + o.all[r], self.first[r] + o.first[r], self.second[r] + o.second[r], self.gated_boss[r] + o.gated_boss[r], self.gated_ordinary[r] + o.gated_ordinary[r]);
        }
        for (a, b) in [(&mut self.pair, &o.pair), (&mut self.potion, &o.potion), (&mut self.lag, &o.lag), (&mut self.helper, &o.helper), (&mut self.by_slot, &o.by_slot), (&mut self.by_fit, &o.by_fit), (&mut self.by_tier, &o.by_tier)] {
            for (ra, rb) in a.iter_mut().zip(b) {
                for (x, y) in ra.iter_mut().zip(rb) {
                    *x += y;
                }
            }
        }
    }
}

/// `kills` boss kills at danger `danger` on world seed `seed`, walked as `stream`.
fn sample(stream: Stream, seed: u64, danger: u8, kills: u64, theme: u8) -> Tally {
    let rules = LIVE.kill_rules(None, 0, true, danger, danger);
    let ordinary = GearFinish { q: loot::Q_ORDINARY, e: loot::Enchants::Full };
    let base = item::gear_tier_for(danger);
    let mut t = Tally::new();
    let mut prev: Option<usize> = None;
    let knight = lw_kernel::class::KNIGHT;
    for k in 0..kills {
        let (idx, tick) = match stream {
            Stream::Bench => (1000 + k as u32, 7),
            Stream::Game => ((mix(seed ^ k) % 4096) as u32, 1000 + (k * 37) as u32),
        };
        let g = gear_roll(seed, idx, tick, 0);
        let (p0, p1) = emulate_boss(g, rules.gear_danger, knight, theme, rules.gear, 100);
        let r0 = rarity(p0);
        t.kills += 1;
        t.first[r0] += 1;
        t.all[r0] += 1;
        for p in std::iter::once(p0).chain(p1) {
            let r = rarity(p);
            t.by_slot[r][slot(p)] += 1;
            let it = item::item(p).unwrap();
            t.by_fit[r][it.fits(knight, it.slot) as usize] += 1;
            let lo = if danger > 10 { base } else { base.saturating_sub(1) + 1 };
            t.by_tier[r][(it.tier.saturating_sub(lo) as usize).min(2)] += 1;
        }
        match p1 {
            Some(p) => {
                let r1 = rarity(p);
                (t.second[r1], t.all[r1]) = (t.second[r1] + 1, t.all[r1] + 1);
                t.pair[r0][r1] += 1;
            }
            None => t.pair[r0][5] += 1,
        }
        let pot = item::potion_drop(danger, mix(g ^ 4));
        let kind = [item::HEALTH_POTION, item::MANA_POTION, item::FURY_TINCTURE, item::WARD_TINCTURE].iter().position(|&x| x as Gear == pot).unwrap_or(4);
        t.potion[r0][kind] += 1;
        if let Some(p) = prev {
            t.lag[p][r0] += 1;
        }
        prev = Some(r0);
        let h = emulate_boss(gear_roll(seed, idx, tick, helper_salt(1)), rules.gear_danger, knight, theme, rules.gear, 100).0;
        t.helper[r0][rarity(h)] += 1;
        // An ordinary monster of the same kill: the gate reads `g`'s high word, the piece is
        // drawn from `mix(g)`.
        if below(g, 10_000) < 1650 {
            t.gated_boss[rarity(item::drop_for_q(rules.gear_danger, false, Some(knight), theme, rules.gear, mix(g)))] += 1;
            t.gated_ordinary[rarity(item::drop_for_q(rules.gear_danger, false, Some(knight), theme, ordinary, mix(g)))] += 1;
        }
    }
    t
}

/// One line per check: (check, n, statistic, df, p, note).
type Check = (String, u64, f64, usize, f64, String);

fn checks(name: &str, t: &Tally, theme: u8) -> Vec<Check> {
    let boss = rarity_exact(loot::Q_BOSS);
    let ord = rarity_exact(loot::Q_ORDINARY);
    let mut out: Vec<Check> = Vec::new();
    let mut push = |what: &str, n: u64, (x, df, p): (f64, usize, f64), note: String| out.push((format!("{name}: {what}"), n, x, df, p, note));
    let n_all: u64 = t.all.iter().sum();
    push("rarity of every boss piece vs the boss profile", n_all, gof(&t.all, &boss), format!("{:?}", t.all));
    push("rarity of first pieces vs the boss profile", t.first.iter().sum(), gof(&t.first, &boss), String::new());
    push("rarity of second pieces vs the boss profile", t.second.iter().sum(), gof(&t.second, &boss), String::new());
    let d = t.all[4];
    let z = (d as f64 / n_all as f64 - boss[4]) / (boss[4] * (1.0 - boss[4]) / n_all as f64).sqrt();
    let (lo, hi) = wilson(d, n_all);
    push("Divine share of boss pieces (z test)", n_all, (z, 1, z_p(z)), format!("measured {:.4}% (95% CI {:.4}-{:.4}%) against exact {:.4}%", 100.0 * d as f64 / n_all as f64, 100.0 * lo, 100.0 * hi, 100.0 * boss[4]));
    push("first piece rarity x second piece rarity (or none)", t.kills, independence(&t.pair), String::new());
    push("first piece rarity x potion kind (same kill)", t.kills, independence(&t.potion), String::new());
    push("first piece rarity x next kill's first piece rarity", t.kills - 1, independence(&t.lag), String::new());
    push("killer's first piece rarity x a helper's (same kill)", t.kills, independence(&t.helper), String::new());
    push("rarity x slot", n_all, independence(&t.by_slot), String::new());
    push("rarity x wearable by the looter", n_all, independence(&t.by_fit), String::new());
    push("rarity x tier step", n_all, independence(&t.by_tier), String::new());
    let slots: Vec<u64> = (0..4).map(|s| (0..5).map(|r| t.by_slot[r][s]).sum()).collect();
    let w = item::LOOT_BIAS[(theme as usize).min(item::LOOT_BIAS.len() - 1)].slots;
    let tw: u32 = w.iter().sum();
    push("slot vs the loot theme's weights", n_all, gof(&slots, &w.map(|x| x as f64 / tw as f64)), format!("{slots:?}"));
    push("ordinary monster gate passed: boss profile rarity", t.gated_boss.iter().sum(), gof(&t.gated_boss, &boss), format!("{:?}", t.gated_boss));
    push("ordinary monster gate passed: ordinary profile rarity", t.gated_ordinary.iter().sum(), gof(&t.gated_ordinary, &ord), format!("{:?}", t.gated_ordinary));
    out
}

fn par<T: Send, F: Fn(usize) -> T + Sync>(n: usize, f: F) -> Vec<T> {
    let next = std::sync::atomic::AtomicUsize::new(0);
    let out: Vec<std::sync::Mutex<Option<T>>> = (0..n).map(|_| std::sync::Mutex::new(None)).collect();
    let most = std::env::var("LOTL_BENCH_THREADS").ok().and_then(|v| v.parse::<usize>().ok()).unwrap_or(usize::MAX).max(1);
    let cores = std::thread::available_parallelism().map_or(4, |c| c.get()).min(most).min(n.max(1));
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

fn run(stream: Stream, cells: usize, kills: u64, theme: u8) -> Tally {
    let dangers = [1u8, 5, 9, 10, 12, 15, 18, 20];
    let parts = par(cells, |j| sample(stream, 0x5420 + j as u64 * 0x1_0001, dangers[j % dangers.len()], kills, theme));
    let mut t = Tally::new();
    for p in &parts {
        t.add(p);
    }
    t
}

/// 160,000 seeded boss kills in each stream: the boss profile's rarity is right for both
/// pieces, and the rarity of a piece is independent of the other piece, the potion, the next
/// kill, another looter's piece, its slot, tier and wearer.
#[test]
fn boss_rolls_are_unbiased_and_independent() {
    let content = Content::shipped();
    let theme = content.monster(enemy(&content, "old-grizzly")).loot;
    for stream in [Stream::Bench, Stream::Game] {
        let t = run(stream, 8, 20_000, theme);
        for (what, n, x, df, p, note) in checks(if matches!(stream, Stream::Bench) { "bench" } else { "game" }, &t, theme) {
            assert!(p > 1e-4, "{what}: n {n}, statistic {x:.2} on {df} df, p {p:.2e} {note}");
        }
    }
}

/// No roll on a loot path reads a shifted value with `below`, which takes the high 32 bits of
/// its argument: `below(r >> k, n)` is 0 (or nearly) for every roll once k reaches 32 minus the
/// bits `n` needs (the fishing count's fault, FINDINGS #26). Kept out of every function a kill's
/// loot goes through.
#[test]
fn no_shifted_below_on_loot_paths() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let files = [("shared/src/item.rs", None), ("shared/src/loot.rs", None), ("kernel/src/world.rs", Some("fn roll_loot")), ("kernel/src/world.rs", Some("fn dungeon_row_item"))];
    for (f, only) in files {
        let text = std::fs::read_to_string(root.join(f)).expect("read source");
        let text = match only {
            Some(name) => {
                let at = text.find(name).unwrap_or_else(|| panic!("{name} in {f}"));
                let tail = &text[at + 1..];
                let end = ["\n    fn ", "\n    pub fn ", "\n    pub(crate) fn ", "\nfn ", "\npub fn "].iter().filter_map(|p| tail.find(p)).min().map_or(text.len(), |e| at + 1 + e);
                text[at..end].to_string()
            }
            None => text,
        };
        for (n, line) in text.lines().enumerate() {
            let mut rest = line;
            while let Some(i) = rest.find("below(") {
                let arg: String = rest[i + 6..].chars().take_while(|&c| c != ',').collect();
                assert!(!(arg.contains(">>") && !arg.contains("mix(")), "{f}:{}: below() of a shifted value: {line}", n + 1);
                rest = &rest[i + 6..];
            }
        }
    }
}

/// The large run. `LOTL_RNG_KILLS` per cell (default 400,000), 32 cells per stream (8 dangers x
/// 4 seeds): 12.8 million boss kills per stream, about 19 million boss pieces.
#[test]
#[ignore]
fn loot_rng_audit() {
    let t0 = std::time::Instant::now();
    let content = Content::shipped();
    let theme = content.monster(enemy(&content, "old-grizzly")).loot;
    let kills: u64 = std::env::var("LOTL_RNG_KILLS").ok().and_then(|v| v.parse().ok()).unwrap_or(400_000);
    let mut rows = Vec::new();
    for stream in [Stream::Bench, Stream::Game] {
        let name = if matches!(stream, Stream::Bench) { "bench stream (index counting up, tick still)" } else { "game stream (4096 slots reused, tick moving)" };
        let t = run(stream, 32, kills, theme);
        for (what, n, x, df, p, note) in checks(name, &t, theme) {
            println!("{what}: n {n}, statistic {x:.3} on {df} df, p {p:.4} {note}");
            rows.push(format!("\"{what}\",{n},{x:.4},{df},{p:.6},\"{note}\""));
        }
    }
    let dir = std::env::var("LOTL_BENCH_OUT").map(std::path::PathBuf::from).unwrap_or_else(|_| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/loot-rng"));
    std::fs::create_dir_all(&dir).expect("output folder");
    let mut s = String::from("check,n,statistic,df,p,note\n");
    for r in &rows {
        s.push_str(r);
        s.push('\n');
    }
    std::fs::write(dir.join("loot_rng_audit.csv"), s).expect("write");
    println!("loot_rng_audit: {:.0} s, wrote {}", t0.elapsed().as_secs_f64(), dir.join("loot_rng_audit.csv").display());
}
