//! The Abyss: where a realm goes when it collapses. One great pocket in three stages, bottom
//! to top, each a set piece built for its boss:
//!
//! 1. **The Abyssal Gate**: an entrance hall opens on a colonnaded courtyard of ash and lava
//!    pools. Vorthak waits in a round arena off its north-west side, pillars for cover and
//!    lava either side. His death opens the gate behind him.
//! 2. **Halls of Cinder**: two long pillared halls with a river of lava between them, crossed
//!    by three stone bridges. Drakhar holds a square arena off the upper hall, lava burning in
//!    its corners. His death opens the second gate.
//! 3. **The Hollow Throne**: a cavern of black spires and lava fissures, then the throne room,
//!    a great round hall ringed by pillars and braziers, Malgrath on the dais.
//!
//! Elite demons (each a boss of its own) stand guard in every stage. Everything is integer
//! and seeded, so the server and every client carve the same Abyss from the same seed.

use crate::terrain::{noise, ASH, FLOOR, LAVA, WALL};

/// An Abyss laid out on its own grid, `w` x `h`, in local tiles.
pub struct Layout {
    pub tiles: Vec<u8>,
    pub entrance: (i32, i32),
    pub boss: (i32, i32),
    pub homes: Vec<(i32, i32)>,
    pub stages: Vec<(usize, usize)>,
    pub elites: Vec<usize>,
    pub path: Vec<(i32, i32)>,
    /// Gate `g` (a rectangle x0, y0, x1, y1, inclusive) shuts the way out of stage `g` until
    /// its boss falls.
    pub gates: Vec<(i32, i32, i32, i32)>,
}

/// Minions in each stage (elites included) of a full-sized Abyss.
pub const STAGE_MINIONS: usize = 56;
/// Elite demons among them.
pub const STAGE_ELITES: usize = 4;

struct Grid {
    w: i32,
    h: i32,
    t: Vec<u8>,
}

impl Grid {
    fn ok(&self, x: i32, y: i32) -> bool {
        x >= 1 && y >= 1 && x < self.w - 1 && y < self.h - 1
    }
    fn set(&mut self, x: i32, y: i32, tile: u8) {
        if self.ok(x, y) {
            self.t[(y * self.w + x) as usize] = tile;
        }
    }
    fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { WALL } else { self.t[(y * self.w + x) as usize] }
    }
    fn disc(&mut self, cx: i32, cy: i32, r: i32, tile: u8) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r + 1 {
                    self.set(x, y, tile);
                }
            }
        }
    }
    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, tile: u8) {
        for y in y0.min(y1)..=y0.max(y1) {
            for x in x0.min(x1)..=x0.max(x1) {
                self.set(x, y, tile);
            }
        }
    }
    /// A straight way `r` tiles either side of the line from `a` to `b`.
    fn lane(&mut self, a: (i32, i32), b: (i32, i32), r: i32, tile: u8) {
        let n = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for k in 0..=n {
            let (x, y) = (a.0 + (b.0 - a.0) * k / n, a.1 + (b.1 - a.1) * k / n);
            self.disc(x, y, r, tile);
        }
    }
    fn pillar(&mut self, x: i32, y: i32) {
        self.rect(x, y, x + 1, y + 1, WALL);
    }
    fn open(&self, x: i32, y: i32) -> bool {
        matches!(self.get(x, y), FLOOR | ASH)
    }
}

fn hash(seed: u64, a: i32, b: i32) -> u32 {
    (crate::rng::mix(seed ^ (a as u32 as u64) << 32 ^ b as u32 as u64) >> 16) as u32
}

/// Lay out a full-sized Abyss (`h` at least 150).
pub fn layout(seed: u64, w: i32, h: i32) -> Layout {
    let mut g = Grid { w, h, t: vec![WALL; (w * h) as usize] };
    let bh = (h - 6) / 3;
    // Stage s spans rows band(s).0 ..= band(s).1, stage 0 at the bottom.
    let band = |s: i32| (h - 3 - (s + 1) * bh, h - 3 - s * bh);
    let (s0, s1, s2) = (band(0), band(1), band(2));
    let mid = w / 2;

    // ---- Stage 1: the Abyssal Gate --------------------------------------------------------
    let entrance = (mid, s0.1 - 7);
    let court = (14, s0.0 + 30, w - 15, s0.1 - 13);
    g.rect(court.0, court.1, court.2, court.3, FLOOR);
    // Ragged walls: the courtyard was hewn, not built.
    for k in 0..28 {
        let r = hash(seed ^ 0xC0, k, 0);
        let (x, y) = if k % 2 == 0 { (court.0 + (r % (court.2 - court.0) as u32) as i32, if k % 4 == 0 { court.1 } else { court.3 }) } else { (if k % 4 == 1 { court.0 } else { court.2 }, court.1 + (r % (court.3 - court.1) as u32) as i32) };
        g.disc(x, y, 3 + (r >> 12) as i32 % 4, FLOOR);
    }
    g.disc(entrance.0, entrance.1, 7, FLOOR);
    // Colonnades either side of the way in.
    for dx in [-30, -14, 14, 30] {
        let mut y = court.1 + 4;
        while y < court.3 - 3 {
            g.pillar(mid + dx, y);
            y += 8;
        }
    }
    // Lava pools out on the wings.
    for k in 0..4 {
        let r = hash(seed ^ 0xC1, k, 0);
        let x = if k % 2 == 0 { court.0 + 8 + (r % 10) as i32 } else { court.2 - 8 - (r % 10) as i32 };
        let y = court.1 + 6 + ((r >> 8) % (court.3 - court.1 - 12).max(1) as u32) as i32;
        g.disc(x, y, 3 + (r >> 20) as i32 % 2, LAVA);
    }
    // Vorthak's arena, north-west, behind the courtyard.
    let a0 = (w / 4 + 4, s0.0 + 15);
    g.disc(a0.0, a0.1, 13, FLOOR);
    for (dx, dy) in [(-7, -7), (7, -7), (-7, 6), (6, 6)] {
        g.pillar(a0.0 + dx, a0.1 + dy);
    }
    g.disc(a0.0 - 10, a0.1, 2, LAVA);
    g.disc(a0.0 + 10, a0.1, 2, LAVA);

    // ---- Stage 2: Halls of Cinder ----------------------------------------------------------
    let lower = (10, s1.1 - 22, w - 11, s1.1 - 10);
    let upper = (10, s1.0 + 26, w - 11, s1.0 + 38);
    g.rect(lower.0, lower.1, lower.2, lower.3, FLOOR);
    g.rect(upper.0, upper.1, upper.2, upper.3, FLOOR);
    g.rect(lower.0, upper.3 + 1, lower.2, lower.1 - 1, LAVA);
    for bx in [w / 4, mid, 3 * w / 4] {
        g.rect(bx - 3, upper.3, bx + 3, lower.1, FLOOR);
    }
    for (k, x) in (lower.0 + 8..lower.2 - 6).step_by(12).enumerate() {
        g.pillar(x, if k % 2 == 0 { lower.1 + 2 } else { lower.3 - 3 });
        g.pillar(x + 6, if k % 2 == 0 { upper.3 - 3 } else { upper.1 + 2 });
    }
    // Drakhar's arena, north-east, off the upper hall: lava burning in its corners.
    let d = (3 * w / 4 - 4, s1.0 + 13);
    g.rect(d.0 - 11, d.1 - 11, d.0 + 11, d.1 + 11, FLOOR);
    for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
        g.disc(d.0 + sx * 8, d.1 + sy * 8, 2, LAVA);
        g.pillar(d.0 + sx * 5 - (sx < 0) as i32, d.1 + sy * 5 - (sy < 0) as i32);
    }

    // ---- Stage 3: the Hollow Throne ----------------------------------------------------------
    let cave = (10, s2.1 - 32, w - 11, s2.1 - 4);
    for y in cave.1..=cave.3 {
        for x in cave.0..=cave.2 {
            let edge = (y - cave.1).min(cave.3 - y).min(x - cave.0).min(cave.2 - x);
            if noise(seed ^ 0xCA, x, y, 9) + edge * 12 > 120 {
                g.set(x, y, ASH);
            }
        }
    }
    // Black spires and lava fissures over the ash.
    for k in 0..90 {
        let r = hash(seed ^ 0xC2, k, 1);
        let (x, y) = (cave.0 + 3 + (r % (cave.2 - cave.0 - 6) as u32) as i32, cave.1 + 3 + ((r >> 8) % (cave.3 - cave.1 - 6) as u32) as i32);
        if k % 3 == 0 {
            let len = 3 + (r >> 16) as i32 % 5;
            let (dx, dy) = [(1, 0), (1, 1), (0, 1), (1, -1)][(r >> 24) as usize % 4];
            for s in 0..len {
                g.set(x + dx * s, y + dy * s, LAVA);
            }
        } else if g.open(x, y) {
            g.set(x, y, WALL);
        }
    }
    // The throne room: pillars in a ring, braziers on the diagonals, the dais at the top.
    let t = (mid, s2.0 + 24);
    g.disc(t.0, t.1, 21, FLOOR);
    for k in 0..8 {
        let (dx, dy) = [(13, 0), (9, 9), (0, 13), (-9, 9), (-13, 0), (-9, -9), (0, -13), (9, -9)][k];
        if dy <= 9 && !(dx == 0 && dy == 13) {
            g.pillar(t.0 + dx - 1, t.1 + dy - 1);
        }
    }
    for (dx, dy) in [(-16, -9), (16, -9), (-16, 9), (16, 9)] {
        g.disc(t.0 + dx, t.1 + dy, 2, LAVA);
    }
    let boss = (t.0, t.1 - 9);

    // ---- The way through, dug last so nothing blocks it --------------------------------------
    let path = vec![
        entrance,
        (mid, court.1 + 8),
        (a0.0, court.1 + 4),
        a0,
        (a0.0, lower.1 + 6),
        (mid, lower.1 + 6),
        (mid, upper.1 + 6),
        (d.0, upper.1 + 6),
        d,
        (d.0, cave.3 - 10),
        (mid, cave.3 - 10),
        (mid, t.1 + 12),
        t,
        boss,
    ];
    for p in path.windows(2) {
        g.lane(p[0], p[1], 3, FLOOR);
    }
    // The gates: across the way out of each boss's arena, just past its rim.
    let gates = vec![(a0.0 - 4, a0.1 - 17, a0.0 + 4, a0.1 - 15), (d.0 - 4, d.1 - 15, d.0 + 4, d.1 - 13)];
    for &(x0, y0, x1, y1) in &gates {
        g.rect(x0, y0, x1, y1, WALL);
    }

    // ---- Who lives where ------------------------------------------------------------------
    // Minions anywhere open in their stage but the arenas and the entrance hall; the elites
    // where the way is narrowest or the fighting is thickest.
    let in_arena = |x: i32, y: i32| (x - a0.0).pow(2) + (y - a0.1).pow(2) <= 15 * 15 || ((x - d.0).abs() <= 12 && (y - d.1).abs() <= 12) || (x - t.0).pow(2) + (y - t.1).pow(2) <= 22 * 22 || (x - entrance.0).pow(2) + (y - entrance.1).pow(2) <= 10 * 10;
    let elite_spots = [
        [(mid - 22, court.1 + 14), (mid + 22, court.1 + 14), (a0.0 - 8, court.1 + 2), (a0.0 + 8, court.1 + 2)],
        [(w / 4, lower.1 + 6), (3 * w / 4, lower.1 + 6), (w / 4, upper.1 + 6), (mid + 16, upper.1 + 6)],
        [(w / 4, cave.1 + 12), (3 * w / 4, cave.1 + 12), (mid - 10, t.1 + 24), (mid + 10, t.1 + 24)],
    ];
    let bands = [s0, s1, s2];
    let (mut homes, mut stages, mut elites) = (Vec::new(), Vec::new(), Vec::new());
    for s in 0..3 {
        let start = homes.len();
        for &(x, y) in &elite_spots[s] {
            elites.push(homes.len());
            homes.push(nearest_open(&g, x, y));
        }
        let (lo, hi) = bands[s];
        let mut k = 0;
        while homes.len() < start + STAGE_MINIONS && k < 20_000 {
            let r = hash(seed ^ 0x40E5, s as i32, k);
            k += 1;
            let (x, y) = (2 + (r % (w - 4) as u32) as i32, lo + 2 + ((r >> 12) % (hi - lo - 4) as u32) as i32);
            if g.open(x, y) && !in_arena(x, y) && (-1..=1).all(|d| g.open(x + d, y) && g.open(x, y + d)) {
                homes.push((x, y));
            }
        }
        stages.push((start, homes.len()));
        match s {
            0 => homes.push(a0),
            1 => homes.push(d),
            _ => {}
        }
    }
    Layout { tiles: g.t, entrance, boss, homes, stages, elites, path, gates }
}

/// The open tile nearest (x, y), searching outward a little.
fn nearest_open(g: &Grid, x: i32, y: i32) -> (i32, i32) {
    for r in 0..12i32 {
        for dy in -r..=r {
            for dx in -r..=r {
                if (dx.abs() == r || dy.abs() == r) && g.open(x + dx, y + dy) {
                    return (x + dx, y + dy);
                }
            }
        }
    }
    (x, y)
}

/// A small Abyss for a small map (tests, tiny worlds): rows of chambers joined end to end.
pub fn small(seed: u64, w: i32, h: i32) -> Layout {
    let mut g = Grid { w, h, t: vec![WALL; (w * h) as usize] };
    let across = if w >= 100 { 4 } else { 3 };
    let (bottom, top) = (h - 8, 8);
    let mut rooms: Vec<(i32, i32, i32)> = Vec::new();
    let mut ends = Vec::new();
    for r in 0..3 {
        let y = bottom - (bottom - top) * r / 2;
        for k in 0..across {
            let col = if r % 2 == 0 { k } else { across - 1 - k };
            let x = 10 + (w - 20) * col / (across - 1);
            let size = if r == 0 && k == 0 { 6 } else if k == across - 1 { 7 } else { 3 + hash(seed ^ 0xAB3, r, k) as i32 % 3 };
            rooms.push((x, y, size));
            if k == across - 1 && r < 2 {
                ends.push(rooms.len() - 1);
            }
        }
    }
    for p in rooms.windows(2) {
        g.lane((p[0].0, p[0].1), (p[1].0, p[0].1), 2, FLOOR);
        g.lane((p[1].0, p[0].1), (p[1].0, p[1].1), 2, FLOOR);
    }
    for &(x, y, r) in &rooms {
        g.disc(x, y, r, FLOOR);
    }
    let path: Vec<(i32, i32)> = rooms.windows(2).flat_map(|p| [(p[0].0, p[0].1), (p[1].0, p[0].1)]).chain([(rooms[rooms.len() - 1].0, rooms[rooms.len() - 1].1)]).collect();
    let (mut homes, mut stages) = (Vec::new(), Vec::new());
    let across = across as usize;
    for s in 0..3usize {
        let start = homes.len();
        let chambers: Vec<usize> = (s * across..(s + 1) * across).filter(|&k| k != 0 && !ends.contains(&k) && k != rooms.len() - 1).collect();
        for m in 0..8 {
            let (x, y, _) = rooms[chambers[m % chambers.len()]];
            homes.push(nearest_open(&g, x + (m as i32 % 3) - 1, y + (m as i32 / 3 % 3) - 1));
        }
        stages.push((start, homes.len()));
        if let Some(&e) = ends.get(s) {
            homes.push((rooms[e].0, rooms[e].1));
        }
    }
    let last = rooms[rooms.len() - 1];
    Layout { tiles: g.t, entrance: (rooms[0].0, rooms[0].1), boss: (last.0, last.1), homes, stages, elites: Vec::new(), path, gates: Vec::new() }
}
