//! The bullet dodge shared by the measurement harnesses (`combat_investigation.rs`,
//! `class_bench.rs`): it reads the bullets in flight from the world's volleys (every bullet is a
//! pure function of its volley, so its path is known the moment it is drawn), waits a reaction
//! time, and picks the move (stand, or one of 16 directions) that the predicted bullets hit
//! least over the next half second, nearest to the move already chosen. Moved here unchanged
//! from `combat_investigation.rs` (S53, 2026-12-15) so the class benchmark can use the same dodge.
#![allow(dead_code)]

use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::world::World;

/// How the skilled controller sees and plays.
#[derive(Clone, Copy, Debug)]
pub struct Skill {
    /// Ticks a bullet, telegraph or hazard must have been on screen before it is reacted to.
    /// 0: everything drawn is used at once (an upper bound for any player); 6 (0.2 s): a
    /// quick human's reaction.
    pub react: u32,
    /// Ticks of each bullet's path looked ahead.
    pub horizon: u32,
    /// Do not move toward the fight, only dodge where it stands (for the stand-still runs).
    pub moves: bool,
    /// Never take a form (a Druid who stays in caster form).
    pub no_form: bool,
    /// Ticks between choices of move (a person does not change direction 30 times a
    /// second); in between the last move is kept.
    pub every: u32,
    /// Percent of choices that are lapses: the last move is kept whatever is coming.
    pub lapse_pct: u32,
    /// How many of the nearest bullets it keeps track of (0: all of them).
    pub attention: usize,
    /// Tiles it keeps from a boss that cannot be hurt (and has no add that can be hurt within
    /// 40 tiles). 12 in the open; in a boss hall less, so it stays in the boss's room and the
    /// boss keeps its target (a boss with none for `BOSS_CALM_SECS` heals and starts over).
    pub back_off: i32,
}

pub const SKILLED: Skill = Skill { react: 6, horizon: 15, moves: true, no_form: false, every: 1, lapse_pct: 0, attention: 0, back_off: 12 };
pub const PERFECT: Skill = Skill { react: 0, horizon: 15, moves: true, no_form: false, every: 1, lapse_pct: 0, attention: 0, back_off: 12 };
/// Closer to a good human player: sees things 0.27 s late, chooses a move every 0.1 s, and
/// one choice in ten is a lapse.
pub const HUMANLIKE: Skill = Skill { react: 8, horizon: 15, moves: true, no_form: false, every: 3, lapse_pct: 10, attention: 0, back_off: 12 };
/// An average player, roughly: sees things a third of a second late, chooses a move every
/// 0.17 s, one choice in five is a lapse, and only the 8 nearest bullets are tracked.
pub const AVERAGE: Skill = Skill { react: 10, horizon: 12, moves: true, no_form: false, every: 5, lapse_pct: 20, attention: 8, back_off: 12 };

/// One enemy bullet's path for the next ticks: `pts[j]` is where it is `j` ticks from now
/// (j = 0 is now), `alive` how many of those it still lives.
#[derive(Clone)]
pub struct Track {
    pub key: u32,
    pub pts: Vec<V2>,
    pub alive: usize,
    pub reach: Fx,
    pub dmg: i32,
}

/// Every enemy bullet within `near` of `centre` that has been drawn for at least `react`
/// ticks, with its path `horizon` ticks ahead. Beams (none in the encounters measured here)
/// are left out.
pub fn tracks(w: &World, centre: V2, near: Fx, sk: &Skill) -> Vec<Track> {
    let content = &w.content;
    let mut out = Vec::new();
    for v in w.volleys.iter().filter(|v| v.hostile && v.live != 0) {
        let sd = content.shot(v.shot);
        if matches!(sd.path, lw_kernel::shot::Path::Beam { .. }) {
            continue;
        }
        let a0 = w.tick.saturating_sub(v.start);
        if a0 < sk.react || a0 > v.life as u32 {
            continue;
        }
        for b in 0..v.count {
            if v.live & (1u64 << b) == 0 {
                continue;
            }
            let now = v.bullet_at(content, b, a0);
            if now.dist2(centre) > sq(near) {
                continue;
            }
            let alive = (v.life as u32 - a0).min(sk.horizon) as usize;
            let pts: Vec<V2> = (0..=alive as u32).map(|j| v.bullet_at(content, b, a0 + j)).collect();
            out.push(Track { key: v.bullet_key(b), pts, alive, reach: sd.radius() + CHAR_RADIUS + tenths(1), dmg: v.dmg });
        }
    }
    out
}

/// Distance from `p` to the segment `a`-`b` (squared, fixed point).
pub fn seg_d2(a: V2, b: V2, p: V2) -> i64 {
    let (abx, aby) = ((b.x - a.x) as i64, (b.y - a.y) as i64);
    let (apx, apy) = ((p.x - a.x) as i64, (p.y - a.y) as i64);
    let len = abx * abx + aby * aby;
    let t = if len == 0 { 0.0 } else { ((apx * abx + apy * aby) as f64 / len as f64).clamp(0.0, 1.0) };
    let (cx, cy) = (a.x as f64 + t * abx as f64, a.y as f64 + t * aby as f64);
    let (dx, dy) = (p.x as f64 - cx, p.y as f64 - cy);
    (dx * dx + dy * dy) as i64
}

/// How bad a move is over the horizon: each bullet that would hit counts its damage, more the
/// sooner it hits; standing in a hazard or a telegraph counts too.
pub fn move_danger(w: &World, c: &lw_kernel::world::Character, mv: Option<Angle>, tr: &[Track], hz: &[lw_kernel::world::HazardView], near: &[(V2, Fx)]) -> i64 {
    let speed = c.speed();
    let h = tr.iter().map(|t| t.alive).max().unwrap_or(0).max(8);
    let mut pos = Vec::with_capacity(h + 1);
    let mut p = c.pos;
    pos.push(p);
    for _ in 0..h {
        p = lw_kernel::terrain::move_step(p, mv, speed, &w.terrain);
        pos.push(p);
    }
    let mut score = 0i64;
    for t in tr {
        if c.pierced_by.contains(&t.key) {
            continue;
        }
        let r2 = sq(t.reach);
        for k in 1..=t.alive {
            if seg_d2(t.pts[k - 1], t.pts[k], pos[k]) <= r2 {
                score += t.dmg.max(1) as i64 * (h as i64 + 2 - k as i64);
                break;
            }
        }
    }
    // Standing close to an enemy that is not the one being fought gives its bullets no time
    // to be seen: keep 3 tiles beyond its edge.
    for &(at, r) in near {
        let d = pos[8.min(h)].dist2(at);
        let keep = r + tiles(3);
        if d < sq(keep) {
            score += 4 * (keep - (d as f64).sqrt() as Fx) as i64 / tenths(1) as i64 + 4;
        }
    }
    for hv in hz {
        for k in [3usize, 8] {
            let d = hv.depth(pos[k.min(h)], CHAR_RADIUS);
            if d > 0 {
                score += 40 * (16 + (d / tenths(1)) as i64);
            }
        }
    }
    score
}

pub fn angle_gap(a: Angle, b: Angle) -> u32 {
    let d = a.wrapping_sub(b) as u32;
    d.min(65536 - d)
}



/// The skilled controller's dodge laid over another controller's input: if the move already
/// chosen would be hit by the predicted bullets (or ends in a hazard), the least-hit move
/// nearest to it is taken instead. Reaction time, choice rate, lapses and attention as `sk`.
pub fn dodge(w: &mut World, id: u32, sk: &Skill, tr: &[Track]) {
    let c = w.chars[id as usize];
    if !c.alive() || !c.online {
        return;
    }
    let tick = w.tick;
    let roll = lw_kernel::rng::mix(w.cfg.seed ^ (id as u64) << 40 ^ tick as u64) % 100;
    if (sk.every > 1 && (tick + id) % sk.every != 0) || (roll as u32) < sk.lapse_pct {
        return;
    }
    let desired = c.input.mv;
    let mut hz = Vec::new();
    w.senses().hazards_near(c.pos, &mut hz);
    hz.retain(|h| h.len > 0 && h.age as u32 >= sk.react);
    let mut mine: Vec<Track> = tr.iter().filter(|t| t.pts[0].dist2(c.pos) <= sq(tiles(9))).cloned().collect();
    if sk.attention > 0 && mine.len() > sk.attention {
        mine.sort_by_key(|t| t.pts[0].dist2(c.pos));
        mine.truncate(sk.attention);
    }
    let want_d = move_danger(w, &c, desired, &mine, &hz, &[]);
    if want_d == 0 {
        return;
    }
    let mut best = (want_d, 0u32, desired);
    let mut consider = |mv: Option<Angle>| {
        let gap = match (mv, desired) {
            (Some(x), Some(d)) => angle_gap(x, d),
            (None, None) => 0,
            _ => 20000,
        };
        let d = move_danger(w, &c, mv, &mine, &hz, &[]);
        if (d, gap) < (best.0, best.1) {
            best = (d, gap, mv);
        }
    };
    consider(None);
    for k in 0..16u32 {
        consider(Some((k * 4096) as Angle));
    }
    w.chars[id as usize].input.mv = best.2;
}

