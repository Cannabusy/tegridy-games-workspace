//! Themed layouts for the ordinary dungeons, one per style (content `dungeons[].style`), each
//! built for its enemies: a bear's den is a cave of rough chambers ending in a great den, a
//! goblin warren a burrow maze, an orc stronghold a palisaded camp with a warlord's hall, a
//! renegade keep concrete offices off a corridor, a demon pit an ash ledge round a lava well.
//! The client scatters props over each by style (bones and skulls in the den, and so on:
//! `decor/index.json`, themes `dungeon-<style>`).
//!
//! Every layout fills a `DEN_SIDE`-square grid (local tiles), walled all round, with the
//! entrance at the bottom and the boss room at the top, large enough to dodge in (the boss
//! fights anyone within `DUNGEON_ROOM_HALF` of its home, which is `BOSS_HALL_HALF` tiles: every
//! hall must fit inside that, or the boss gives up on players standing at its edges). `path` is the way through: each
//! stretch between two of its points is dug at least three tiles wide and nothing is put
//! on it, so walking it straight always gets through.

use crate::dungeon::{DEN_SIDE, MINIONS};
use crate::rng::mix;
use crate::terrain::{ASH, CONCRETE, DIRT, LAVA, ROCK, RUBBLE, SWAMP, WALL};

/// The old winding cave, for a dungeon with no style of its own.
pub const CAVE: u8 = 0;
pub const DEN: u8 = 1;
pub const WARREN: u8 = 2;
pub const FORT: u8 = 3;
pub const KEEP: u8 = 4;
pub const PIT: u8 = 5;
/// DUNG-007 (2026-12-17): the older dungeons' own plans, so they are not the same map every
/// opening. `fort` and `keep` stay as they are for the newer dungeons that use them
/// (Convergence among them); Orc Stronghold and Renegade Keep use these instead.
pub const STRONGHOLD: u8 = 6;
pub const BASTION: u8 = 7;
pub const STYLES: usize = 8;
pub const STYLE_IDS: [&str; STYLES] = ["cave", "den", "warren", "fort", "keep", "pit", "stronghold", "bastion"];

/// How far (in tiles, on either axis) a boss hall may reach from the boss's spot. The kernel's
/// boss room (`DUNGEON_ROOM_HALF`) is built from this. The stronghold and keep halls reach 16:
/// with a 14-tile room Warlord Gorrak gave up and walked home to heal whenever a player stood
/// by the posts at the sides of his hall (Austin, 2026-12-13).
pub const BOSS_HALL_HALF: i32 = 16;

pub struct Layout {
    /// `DEN_SIDE` x `DEN_SIDE` tiles, row by row.
    pub tiles: Vec<u8>,
    pub entrance: (i32, i32),
    pub boss: (i32, i32),
    /// `MINIONS` places for the boss's followers.
    pub homes: Vec<(i32, i32)>,
    pub path: Vec<(i32, i32)>,
}

struct Grid {
    t: Vec<u8>,
    /// Tiles on (or right beside) the way through: nothing that blocks goes here.
    keep: Vec<bool>,
    seed: u64,
}

const N: i32 = DEN_SIDE;

impl Grid {
    fn new(seed: u64) -> Grid {
        Grid { t: vec![WALL; (N * N) as usize], keep: vec![false; (N * N) as usize], seed }
    }

    fn r(&self, k: u64) -> u64 {
        mix(self.seed ^ k.wrapping_mul(0x9E37_79B9_7F4A_7C15))
    }

    /// A number in `lo..=hi` from roll `k`.
    fn pick(&self, k: u64, lo: i32, hi: i32) -> i32 {
        lo + (self.r(k) % (hi - lo + 1) as u64) as i32
    }

    fn inside(x: i32, y: i32) -> bool {
        x >= 1 && y >= 1 && x < N - 1 && y < N - 1
    }

    fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= N || y >= N { WALL } else { self.t[(y * N + x) as usize] }
    }

    fn set(&mut self, x: i32, y: i32, v: u8) {
        if Self::inside(x, y) && !(self.keep[(y * N + x) as usize] && matches!(v, WALL | LAVA)) {
            self.t[(y * N + x) as usize] = v;
        }
    }

    fn disc(&mut self, cx: i32, cy: i32, r: i32, v: u8) {
        for y in cy - r..=cy + r {
            for x in cx - r..=cx + r {
                if (x - cx) * (x - cx) + (y - cy) * (y - cy) <= r * r + r / 2 {
                    self.set(x, y, v);
                }
            }
        }
    }

    fn rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, v: u8) {
        for y in y0..=y1 {
            for x in x0..=x1 {
                self.set(x, y, v);
            }
        }
    }

    /// A walled room: wall on its edge, `v` inside.
    fn room(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, v: u8) {
        self.rect(x0, y0, x1, y1, WALL);
        self.rect(x0 + 1, y0 + 1, x1 - 1, y1 - 1, v);
    }

    /// Dig a straight run from a to b, `r` either side.
    fn line(&mut self, a: (i32, i32), b: (i32, i32), r: i32, v: u8) {
        let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
        for i in 0..=steps {
            let (x, y) = (a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps);
            self.disc(x, y, r, v);
        }
    }

    /// A rough blob of a chamber: a disc with a few smaller ones bulging off it.
    fn blob(&mut self, k: u64, cx: i32, cy: i32, r: i32, v: u8) {
        self.disc(cx, cy, r, v);
        for j in 0..4 {
            let (dx, dy) = (self.pick(k * 8 + j, -r / 2 - 1, r / 2 + 1), self.pick(k * 8 + j + 4, -r / 2 - 1, r / 2 + 1));
            self.disc(cx + dx, cy + dy, (r - 2).max(2), v);
        }
    }

    /// Dig the way through, mark it so nothing blocks it, then return it.
    fn way(&mut self, path: &[(i32, i32)], v: u8) -> Vec<(i32, i32)> {
        for w in path.windows(2) {
            self.line(w[0], w[1], 1, v);
            let (a, b) = (w[0], w[1]);
            let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
            for i in 0..=steps {
                let (x, y) = (a.0 + (b.0 - a.0) * i / steps, a.1 + (b.1 - a.1) * i / steps);
                for yy in y - 2..=y + 2 {
                    for xx in x - 2..=x + 2 {
                        if Self::inside(xx, yy) {
                            self.keep[(yy * N + xx) as usize] = true;
                        }
                    }
                }
            }
        }
        path.to_vec()
    }

    /// Sprinkle `v` over the open tiles that are `under`, about `pct` in a hundred.
    fn sprinkle(&mut self, k: u64, under: u8, v: u8, pct: u64) {
        for i in 0..(N * N) as usize {
            if self.t[i] == under && mix(self.seed ^ k ^ (i as u64) << 20) % 100 < pct {
                self.t[i] = v;
            }
        }
    }

    /// A blocking `w` x `h` block at (x, y) for cover, if it is clear of the way through and
    /// stands on open ground.
    fn block(&mut self, x: i32, y: i32, w: i32, h: i32, v: u8) {
        let ok = (y..y + h).all(|yy| (x..x + w).all(|xx| Self::inside(xx, yy) && !self.keep[(yy * N + xx) as usize] && !matches!(self.get(xx, yy), WALL | LAVA)));
        if ok {
            self.rect(x, y, x + w - 1, y + h - 1, v);
        }
    }

    fn done(self, entrance: (i32, i32), boss: (i32, i32), homes: Vec<(i32, i32)>, path: Vec<(i32, i32)>) -> Layout {
        let open = |t: &Vec<u8>, (x, y): (i32, i32)| !matches!(t[(y * N + x) as usize], WALL | LAVA);
        // A home that landed on something solid moves to the nearest open tile.
        let homes = homes
            .into_iter()
            .take(MINIONS)
            .map(|h| {
                if open(&self.t, h) {
                    return h;
                }
                (1..6).flat_map(|r| (-r..=r).flat_map(move |dy| (-r..=r).map(move |dx| (h.0 + dx, h.1 + dy)))).find(|&p| Self::inside(p.0, p.1) && open(&self.t, p)).unwrap_or(entrance)
            })
            .collect();
        Layout { tiles: self.t, entrance, boss, homes, path }
    }
}

/// The layout of a dungeon of `style`, from `seed`. `None` for `CAVE` (the old cave).
pub fn layout(style: u8, seed: u64) -> Option<Layout> {
    let g = Grid::new(seed);
    Some(match style {
        DEN => den(g),
        WARREN => warren(g),
        FORT => fort(g),
        KEEP => keep(g),
        PIT => pit(g),
        STRONGHOLD => stronghold(g),
        BASTION => bastion(g),
        _ => return None,
    })
}

/// A bear's den: rough cave chambers, a winding way between them, and the great den at the
/// top with boulders to hide behind.
fn den(mut g: Grid) -> Layout {
    let flip = g.r(1) & 1 == 0;
    let side = |x: i32| if flip { N - 1 - x } else { x };
    let e = (20, 35);
    let a = (side(g.pick(2, 8, 11)), g.pick(3, 29, 31));
    let b = (side(g.pick(4, 28, 31)), g.pick(5, 24, 26));
    let door = (20 + g.pick(6, -2, 2), 20);
    let boss = (20, 8);
    g.blob(10, e.0, e.1, 3, DIRT);
    g.blob(11, a.0, a.1, 5, DIRT);
    g.blob(12, b.0, b.1, 5, DIRT);
    // The den: a great rough hollow.
    g.blob(13, 20, 10, 9, DIRT);
    g.disc(12, 10, 5, DIRT);
    g.disc(28, 10, 5, DIRT);
    // Side pockets off the tunnels, and the tunnels widened here and there.
    for j in 0..4u64 {
        let (x, y) = (g.pick(20 + j, 4, 35), g.pick(30 + j, 22, 34));
        g.disc(x, y, 2, DIRT);
        let near = if j % 2 == 0 { a } else { b };
        g.line((x, y), near, 1, DIRT);
    }
    let path = g.way(&[e, a, b, door, boss], DIRT);
    g.sprinkle(40, DIRT, ROCK, 15);
    for j in 0..7u64 {
        let (c, s) = crate::fx::dir(g.r(50 + j) as u16);
        let r = g.pick(60 + j, 4, 7);
        g.block(20 + c * r * 13 / 10 / 16384, 10 + s * r / 16384, 2, 2, WALL);
    }
    let homes = vec![
        (a.0 - 2, a.1 - 1), (a.0 + 2, a.1), (a.0, a.1 + 2), (a.0 - 1, a.1 - 3),
        (b.0 - 2, b.1), (b.0 + 2, b.1 - 1), (b.0, b.1 + 2), (b.0 + 1, b.1 - 3),
        (14, 12), (26, 12), (17, 5), (23, 5),
    ];
    g.done(e, boss, homes, path)
}

/// A goblin warren: a maze of little burrows joined by tunnels, dead ends and loops, and a
/// low wide hall for the chief, its roof held up by earth pillars.
fn warren(mut g: Grid) -> Layout {
    let cols = [8, 20, 32];
    let rows = [33, 27, 21];
    let mut c = [[(0, 0); 3]; 3];
    for (i, &y) in rows.iter().enumerate() {
        for (j, &x) in cols.iter().enumerate() {
            let k = (i * 3 + j) as u64;
            c[i][j] = (x + g.pick(100 + k, -1, 1), y + g.pick(110 + k, -1, 1));
            let r = g.pick(120 + k, 2, 3);
            g.disc(c[i][j].0, c[i][j].1, r, DIRT);
        }
    }
    // The chief's hall.
    g.disc(13, 10, 6, DIRT);
    g.disc(27, 10, 6, DIRT);
    g.disc(20, 10, 7, DIRT);
    g.rect(9, 6, 31, 14, DIRT);
    // Extra tunnels: every burrow joins its neighbours now and then, making loops.
    for i in 0..3 {
        for j in 0..3 {
            if j < 2 && g.r(130 + (i * 3 + j) as u64) % 3 != 0 {
                g.line(c[i][j], c[i][j + 1], 1, DIRT);
            }
            if i < 2 && g.r(140 + (i * 3 + j) as u64) % 3 != 0 {
                g.line(c[i][j], c[i + 1][j], 1, DIRT);
            }
        }
    }
    // Dead-end nooks.
    for k in 0..5u64 {
        let (i, j) = ((g.r(150 + k) % 3) as usize, (g.r(160 + k) % 3) as usize);
        let to = (c[i][j].0 + g.pick(170 + k, -5, 5), c[i][j].1 + g.pick(180 + k, -3, 3));
        g.line(c[i][j], to, 1, DIRT);
        g.disc(to.0, to.1, 2, DIRT);
    }
    let e = (20, 35);
    let boss = (20, 8);
    // The way snakes through the burrows, as goblins would have it.
    let path = g.way(&[e, c[0][1], c[0][0], c[1][0], c[1][1], c[1][2], c[2][2], c[2][1], (20, 17), boss], DIRT);
    g.sprinkle(190, DIRT, SWAMP, 18);
    for k in 0..10u64 {
        g.block(g.pick(200 + k, 10, 30), g.pick(210 + k, 5, 15), 1, 1, WALL);
    }
    let mut homes: Vec<(i32, i32)> = [(0, 0), (0, 2), (1, 0), (1, 1), (1, 2), (2, 0), (2, 1), (2, 2)].iter().map(|&(i, j)| c[i][j]).collect();
    homes.extend([(13, 9), (27, 9), (17, 13), (23, 13)]);
    g.done(e, boss, homes, path)
}

/// An orc stronghold: a gate yard, a palisaded courtyard with two barracks huts and watch
/// posts, and the warlord's long hall behind a wide doorway, pillared down both sides.
fn fort(mut g: Grid) -> Layout {
    // Gate yard and courtyard.
    g.rect(14, 31, 26, 37, DIRT);
    g.rect(3, 21, 36, 29, DIRT);
    g.rect(18, 29, 22, 31, DIRT);
    // Barracks huts with a door onto the courtyard.
    for (x0, x1, door) in [(4, 12, 12), (27, 35, 27)] {
        g.room(x0, 22, x1, 28, ROCK);
        g.rect(door, 24, door, 26, ROCK);
    }
    // The warlord's hall.
    g.rect(4, 2, 35, 19, ROCK);
    g.rect(17, 19, 23, 21, DIRT);
    let e = (20, 35);
    let boss = (20, 7);
    let path = g.way(&[e, (20, 24), (20, 16), boss], DIRT);
    for y in [5, 10, 15] {
        g.block(9, y, 2, 2, WALL);
        g.block(29, y, 2, 2, WALL);
    }
    g.block(15, 24, 2, 2, WALL);
    g.block(23, 24, 2, 2, WALL);
    g.sprinkle(300, DIRT, ROCK, 12);
    let homes = vec![
        (16, 33), (24, 33),
        (7, 24), (9, 26), (6, 27),
        (31, 24), (30, 26), (33, 27),
        (12, 8), (28, 8), (14, 14), (26, 14),
    ];
    g.done(e, boss, homes, path)
}

/// A renegade keep: a concrete corridor with offices off both sides (crates for cover), and
/// the commander's hall at the end, its floor cluttered with barricades.
fn keep(mut g: Grid) -> Layout {
    g.rect(18, 20, 22, 37, CONCRETE);
    let mut homes = Vec::new();
    for (k, &(x0, x1, door)) in [(3, 15, 15), (25, 37, 25)].iter().enumerate() {
        for (j, &(y0, y1)) in [(29, 37), (20, 28)].iter().enumerate() {
            g.room(x0, y0, x1, y1, CONCRETE);
            let dy = (y0 + y1) / 2 + g.pick(400 + (k * 2 + j) as u64, -1, 1);
            g.rect(door.min(18), dy - 1, door.max(18), dy + 1, CONCRETE);
            g.rect(door.min(22), dy - 1, door.max(22), dy + 1, CONCRETE);
            let cx = (x0 + x1) / 2;
            g.block(cx + g.pick(410 + (k * 2 + j) as u64, -3, 2), (y0 + y1) / 2 + g.pick(420 + (k * 2 + j) as u64, -2, 1), 2, 1, WALL);
            homes.push((cx - 2, (y0 + y1) / 2 - 1));
            homes.push((cx + 2, (y0 + y1) / 2 + 1));
        }
    }
    g.room(3, 1, 36, 19, CONCRETE);
    g.rect(17, 19, 23, 20, CONCRETE);
    let e = (20, 35);
    let boss = (20, 6);
    let path = g.way(&[e, (20, 22), boss], CONCRETE);
    for k in 0..8u64 {
        let (x, y) = (g.pick(430 + k, 6, 32), g.pick(440 + k, 4, 16));
        let horiz = g.r(450 + k) & 1 == 0;
        g.block(x, y, if horiz { 3 } else { 1 }, if horiz { 1 } else { 3 }, WALL);
    }
    g.sprinkle(460, CONCRETE, RUBBLE, 14);
    homes.extend([(10, 8), (30, 8), (12, 15), (28, 15)]);
    g.done(e, boss, homes, path)
}

/// A demon pit: an ash ledge round a well of lava, cracks of fire across it, and a round
/// arena above with burning pools and black spires. Each opening moves the well, widens or
/// narrows the ledge, sends the way round either side and scatters the arena's pools anew
/// (DUNG-007: Demon Pit was the same map every time).
fn pit(mut g: Grid) -> Layout {
    let well = (20 + g.pick(501, -4, 4), 27 + g.pick(502, -1, 1));
    let ledge = g.pick(503, 9, 11);
    g.disc(well.0, well.1, ledge, ASH);
    g.disc(20, 35, 3, ASH);
    // The arena, and now and then a side chamber off the ledge for those who wander.
    let arena = g.pick(504, 8, 10);
    g.disc(20, 10, arena, ASH);
    g.rect(17, 17, 23, 19, ASH);
    let left = g.r(500) & 1 == 0;
    if g.r(505) % 3 != 0 {
        let cx = if left { 33 } else { 6 };
        g.blob(506, cx, 30, 3, ASH);
        g.line((cx, 30), well, 1, ASH);
    }
    let e = (20, 35);
    let boss = (20, 8);
    let side = |d: i32| if left { (well.0 - d).max(3) } else { (well.0 + d).min(N - 4) };
    let path = g.way(&[e, (side(7), 33), (side(ledge - 1), well.1 - 2), (side(5), 19), (20, 17), boss], ASH);
    g.disc(well.0, well.1, 3 + g.pick(507, 0, 1), LAVA);
    // Fire cracks running out from the well, broken where the way crosses.
    let cracks = g.pick(508, 4, 8) as u64;
    for k in 0..cracks {
        let (c, s) = crate::fx::dir(g.r(510 + k) as u16);
        for d in 5..9 {
            g.set(well.0 + c * d / 16384, well.1 + s * d / 16384, LAVA);
        }
    }
    // Burning pools in the arena: the four corners, or a ring of six.
    let pools: Vec<(i32, i32)> = if g.r(509) & 1 == 0 { vec![(13, 6), (27, 6), (13, 14), (27, 14)] } else { vec![(12, 10), (28, 10), (15, 4), (25, 4), (15, 16), (25, 16)] };
    for &(x, y) in &pools {
        if !g.keep[(y * N + x) as usize] {
            g.disc(x, y, 1, LAVA);
        }
    }
    for k in 0..6u64 {
        g.block(g.pick(520 + k, 13, 27), g.pick(530 + k, 4, 16), 1, 1, WALL);
    }
    g.sprinkle(540, ASH, RUBBLE, 8);
    let ring = |a: u16, r: i32| {
        let (c, s) = crate::fx::dir(a);
        (well.0 + c * r / 16384, well.1 + s * r / 16384)
    };
    let mut homes: Vec<(i32, i32)> = (0..8u16).map(|k| ring(k * 8192 + 2000, ledge - 1)).collect();
    homes.extend([(14, 10), (26, 10), (17, 4), (23, 4)]);
    g.done(e, boss, homes, path)
}

/// Orc Stronghold's own plan (DUNG-007): a gate yard, then one of three yards (a parade ground
/// round a watchtower, two yards split by a palisade with one gap, or a yard with a long
/// barracks down one side), then the warlord's hall, its door and pillars placed anew each
/// opening.
fn stronghold(mut g: Grid) -> Layout {
    let e = (20, 35);
    let boss = (20, 7);
    let flip = g.r(601) & 1 == 0;
    let s = |x: i32| if flip { N - 1 - x } else { x };
    g.rect(15, 31, 25, 37, DIRT);
    // The warlord's hall.
    g.rect(4, 2, 35, 19, ROCK);
    let o = g.pick(602, -5, 5);
    g.rect(17 + o, 19, 23 + o, 21, DIRT);
    let door = (20 + o, 20);
    let mut homes = vec![(17, 33), (23, 33)];
    let mid: Vec<(i32, i32)> = match g.r(600) % 3 {
        0 => {
            // Parade ground round a watchtower, a barracks hut each side.
            g.rect(3, 21, 36, 30, DIRT);
            for (x0, x1, d) in [(4, 11, 11), (28, 35, 28)] {
                g.room(x0, 22, x1, 29, ROCK);
                g.rect(d, 25, d, 26, ROCK);
            }
            g.rect(18, 24, 21, 26, WALL);
            homes.extend([(7, 24), (8, 27), (32, 24), (31, 27), (15, 23), (25, 28)]);
            vec![(20, 30), (s(15), 27), (s(15), 22), door]
        }
        1 => {
            // Two yards and a palisade between them with one gap.
            g.rect(4, 26, 35, 30, DIRT);
            g.rect(4, 21, 35, 24, DIRT);
            g.rect(s(7).min(s(10)), 25, s(7).max(s(10)), 25, DIRT);
            g.room(s(27).min(s(35)), 20, s(27).max(s(35)), 25, ROCK);
            g.rect(s(27), 23, s(27), 23, ROCK);
            homes.extend([(s(12), 28), (s(26), 28), (s(32), 29), (s(14), 22), (s(31), 22), (s(22), 23)]);
            vec![(20, 29), (s(9), 28), (s(9), 22), door]
        }
        _ => {
            // A yard with a long barracks down one side, its door onto the yard.
            g.rect(s(4).min(s(27)), 21, s(4).max(s(27)), 30, DIRT);
            g.room(s(29).min(s(36)), 9, s(29).max(s(36)), 30, ROCK);
            g.rect(s(29), 24, s(29), 27, ROCK);
            g.rect(s(29), 19, s(29), 21, WALL);
            homes.extend([(s(8), 24), (s(10), 28), (s(32), 14), (s(33), 22), (s(32), 28), (s(16), 25)]);
            vec![(20, 30), (s(14), 25), door]
        }
    };
    let mut way = vec![e];
    way.extend(mid);
    way.extend([(20, 16), boss]);
    let path = g.way(&way, DIRT);
    // Pillars down the hall: two rows of three, or four pairs.
    if g.r(603) & 1 == 0 {
        for y in [5, 10, 15] {
            g.block(9, y, 2, 2, WALL);
            g.block(29, y, 2, 2, WALL);
        }
    } else {
        for x in [7, 13, 26, 32] {
            g.block(x, 6, 2, 2, WALL);
            g.block(x, 13, 2, 2, WALL);
        }
    }
    g.sprinkle(300, DIRT, ROCK, 12);
    homes.extend([(12, 8), (28, 8), (14, 14), (26, 14)]);
    g.done(e, boss, homes, path)
}

/// Renegade Keep's own plan (DUNG-007): the corridor jogs to one side halfway, each side has
/// two offices or one long armoury, and the commander's hall is barricaded one of three ways.
fn bastion(mut g: Grid) -> Layout {
    let cx = 20 + g.pick(700, -2, 2);
    g.rect(cx - 2, 29, cx + 2, 37, CONCRETE);
    g.rect(18, 20, 22, 30, CONCRETE);
    g.rect(cx.min(20) - 2, 28, cx.max(20) + 2, 30, CONCRETE);
    let mut homes = Vec::new();
    for (k, &(x0, x1, door)) in [(3, 15, 15), (25, 37, 25)].iter().enumerate() {
        let to = |dy: i32, g: &mut Grid| {
            g.rect(door.min(18), dy - 1, door.max(18), dy + 1, CONCRETE);
            g.rect(door.min(22), dy - 1, door.max(22), dy + 1, CONCRETE);
            g.rect(door.min(cx - 2), dy - 1, door.max(cx + 2), dy + 1, CONCRETE);
        };
        if g.r(710 + k as u64) % 3 == 0 {
            // One long armoury, two doors.
            g.room(x0, 20, x1, 37, CONCRETE);
            to(24, &mut g);
            to(33, &mut g);
            let cxr = (x0 + x1) / 2;
            for j in 0..3 {
                g.block(cxr + g.pick(720 + k as u64 * 4 + j, -3, 2), 23 + j as i32 * 5, 3, 1, WALL);
            }
            homes.extend([(cxr - 2, 23), (cxr + 2, 27), (cxr - 2, 31), (cxr + 2, 35)]);
        } else {
            for (j, &(y0, y1)) in [(29, 37), (20, 28)].iter().enumerate() {
                g.room(x0, y0, x1, y1, CONCRETE);
                let dy = (y0 + y1) / 2 + g.pick(400 + (k * 2 + j) as u64, -1, 1);
                to(dy, &mut g);
                let c = (x0 + x1) / 2;
                g.block(c + g.pick(410 + (k * 2 + j) as u64, -3, 2), (y0 + y1) / 2 + g.pick(420 + (k * 2 + j) as u64, -2, 1), 2, 1, WALL);
                homes.push((c - 2, (y0 + y1) / 2 - 1));
                homes.push((c + 2, (y0 + y1) / 2 + 1));
            }
        }
    }
    g.room(3, 1, 36, 19, CONCRETE);
    g.rect(17, 19, 23, 20, CONCRETE);
    let e = (cx, 35);
    let boss = (20, 6);
    let path = g.way(&[e, (cx, 29), (20, 27), (20, 22), boss], CONCRETE);
    match g.r(730) % 3 {
        0 => {
            for k in 0..8u64 {
                let (x, y) = (g.pick(430 + k, 6, 32), g.pick(440 + k, 4, 16));
                let horiz = g.r(450 + k) & 1 == 0;
                g.block(x, y, if horiz { 3 } else { 1 }, if horiz { 1 } else { 3 }, WALL);
            }
        }
        1 => {
            // Two lines of cover across the hall, gaps staggered.
            for (y, gap) in [(13, g.pick(731, 8, 14)), (9, g.pick(732, 25, 31))] {
                for x in (5..35).step_by(4) {
                    if (x - gap).abs() > 2 {
                        g.block(x, y, 2, 1, WALL);
                    }
                }
            }
        }
        _ => {
            // Pillboxes in the corners and a broken ring round the commander's post.
            for &(x, y) in &[(7, 4), (31, 4), (7, 15), (31, 15)] {
                g.block(x, y, 2, 2, WALL);
            }
            for a in 0..8u16 {
                let (c, s) = crate::fx::dir(a * 8192 + 4096);
                g.block(20 + c * 7 / 16384, 9 + s * 5 / 16384, 1, 1, WALL);
            }
        }
    }
    g.sprinkle(460, CONCRETE, RUBBLE, 14);
    homes.extend([(10, 8), (30, 8), (12, 15), (28, 15)]);
    g.done(e, boss, homes, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every style: walled all round, the way through open, homes on open ground, and a boss
    /// room big enough to move in.
    #[test]
    fn every_style_is_sound() {
        for style in 1..STYLES as u8 {
            for seed in 0..40u64 {
                let l = layout(style, seed).unwrap();
                let at = |x: i32, y: i32| l.tiles[(y * N + x) as usize];
                for i in 0..N {
                    assert!(at(i, 0) == WALL && at(i, N - 1) == WALL && at(0, i) == WALL && at(N - 1, i) == WALL, "{} {seed}: border", STYLE_IDS[style as usize]);
                }
                for w in l.path.windows(2) {
                    let (a, b) = (w[0], w[1]);
                    let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).max(1);
                    for i in 0..=steps * 4 {
                        let (x, y) = (a.0 + (b.0 - a.0) * i / (steps * 4), a.1 + (b.1 - a.1) * i / (steps * 4));
                        assert!(!matches!(at(x, y), WALL | LAVA), "{} {seed}: the way is blocked at {x},{y}", STYLE_IDS[style as usize]);
                    }
                }
                assert_eq!(l.homes.len(), MINIONS);
                for &(x, y) in &l.homes {
                    assert!(!matches!(at(x, y), WALL | LAVA), "{} {seed}: home {x},{y}", STYLE_IDS[style as usize]);
                }
                // The hall (everything open within ten rows below the boss, reached without
                // going through a wall) fits the boss room.
                let mut seen = vec![false; (N * N) as usize];
                let mut todo = vec![l.boss];
                seen[(l.boss.1 * N + l.boss.0) as usize] = true;
                while let Some((x, y)) = todo.pop() {
                    assert!((x - l.boss.0).abs() <= BOSS_HALL_HALF && (y - l.boss.1).abs() <= BOSS_HALL_HALF, "{} {seed}: hall tile {x},{y} is outside the boss room", STYLE_IDS[style as usize]);
                    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                        let (nx, ny) = (x + dx, y + dy);
                        if nx >= 0 && ny >= 0 && nx < N && ny < N && ny - l.boss.1 <= 10 && !seen[(ny * N + nx) as usize] && !matches!(at(nx, ny), WALL | LAVA) {
                            seen[(ny * N + nx) as usize] = true;
                            todo.push((nx, ny));
                        }
                    }
                }
                let room = (-6..=6).flat_map(|dy| (-6..=6).map(move |dx| (dx, dy))).filter(|&(dx, dy)| !matches!(at(l.boss.0 + dx, l.boss.1 + dy), WALL | LAVA)).count();
                assert!(room > 100, "{} {seed}: boss room has {room} open tiles round the boss", STYLE_IDS[style as usize]);
            }
        }
    }
}
