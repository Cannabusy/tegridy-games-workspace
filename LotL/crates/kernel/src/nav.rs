//! Finding a way around walls: a small A* over the tile grid, in a window around the walker.
//!
//! Monsters walk straight at what they want whenever the line is open (`Terrain::line_open`),
//! which out in the realm is nearly always. Only when a wall is in the way do they ask `Nav`
//! for a route, and then they head for the furthest point of it they can walk to in a straight
//! line, which smooths the grid's zigzag into natural turns.
//!
//! Integers only, with a fixed tie-break, so the kernel stays deterministic. The scratch
//! buffers are reused between searches, so a search allocates nothing.

use crate::fx::*;
use crate::terrain::{blocked, Terrain};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The search window is this many tiles on a side, centred on the walker.
const WIN: i32 = 56;
/// A search gives up after looking at this many tiles, and uses the best it found.
const MAX_EXPAND: u32 = 1400;
/// How far along the found path to look for the furthest point in a straight line.
const LOOK_AHEAD: usize = 14;

pub struct Nav {
    cost: Vec<u32>,
    from: Vec<u16>,
    stamp: Vec<u32>,
    gen: u32,
    heap: BinaryHeap<Reverse<(u32, u32, u16)>>,
    path: Vec<u16>,
    /// Searches made this tick (the world resets it every tick).
    pub used: u32,
}

impl Default for Nav {
    fn default() -> Self {
        let n = (WIN * WIN) as usize;
        Nav { cost: vec![0; n], from: vec![0; n], stamp: vec![0; n], gen: 0, heap: BinaryHeap::new(), path: Vec::new(), used: 0 }
    }
}

const STEPS: [(i32, i32, u32); 8] = [(1, 0, 10), (-1, 0, 10), (0, 1, 10), (0, -1, 10), (1, 1, 14), (1, -1, 14), (-1, 1, 14), (-1, -1, 14)];

fn octile(dx: i32, dy: i32) -> u32 {
    let (a, b) = (dx.unsigned_abs(), dy.unsigned_abs());
    10 * a.max(b) + 4 * a.min(b)
}

impl Nav {
    /// Where to walk next to get from `from` toward `to`, for something `r` wide: a point on
    /// the way that can be reached in a straight line. None when there is no way at all
    /// within the window (the caller then just slides along the wall).
    pub fn route(&mut self, map: &Terrain, from: V2, to: V2, r: Fx) -> Option<V2> {
        self.used += 1;
        self.gen = self.gen.wrapping_add(1).max(1);
        let gen = self.gen;
        let (sx, sy) = (from.x >> FX_SHIFT, from.y >> FX_SHIFT);
        let (ox, oy) = (sx - WIN / 2, sy - WIN / 2);
        let (gx, gy) = (((to.x >> FX_SHIFT) - ox).clamp(0, WIN - 1), ((to.y >> FX_SHIFT) - oy).clamp(0, WIN - 1));
        let open = |x: i32, y: i32| !blocked(map.tile(ox + x, oy + y));
        let start = (WIN / 2 * WIN + WIN / 2) as u16;
        let goal = (gy * WIN + gx) as u16;

        self.heap.clear();
        self.cost[start as usize] = 0;
        self.stamp[start as usize] = gen;
        self.from[start as usize] = start;
        self.heap.push(Reverse((octile(gx - WIN / 2, gy - WIN / 2), 0, start)));
        let (mut best, mut best_h) = (start, octile(gx - WIN / 2, gy - WIN / 2));
        let mut expanded = 0;
        while let Some(Reverse((_, g, at))) = self.heap.pop() {
            if g > self.cost[at as usize] {
                continue;
            }
            if at == goal {
                best = goal;
                break;
            }
            expanded += 1;
            if expanded > MAX_EXPAND {
                break;
            }
            let (x, y) = (at as i32 % WIN, at as i32 / WIN);
            for &(dx, dy, c) in &STEPS {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= WIN || ny >= WIN || !open(nx, ny) {
                    continue;
                }
                // No cutting corners: a diagonal step needs both of its sides open.
                if dx != 0 && dy != 0 && (!open(x + dx, y) || !open(x, y + dy)) {
                    continue;
                }
                let n = (ny * WIN + nx) as usize;
                let ng = g + c;
                if self.stamp[n] != gen || ng < self.cost[n] {
                    self.stamp[n] = gen;
                    self.cost[n] = ng;
                    self.from[n] = at;
                    let h = octile(gx - nx, gy - ny);
                    if h < best_h {
                        (best, best_h) = (n as u16, h);
                    }
                    self.heap.push(Reverse((ng + h, ng, n as u16)));
                }
            }
        }
        if best == start {
            return None;
        }
        self.path.clear();
        let mut at = best;
        while at != start {
            self.path.push(at);
            at = self.from[at as usize];
        }
        self.path.reverse();
        let centre = |i: u16| V2::new(tiles(ox + i as i32 % WIN) + ONE / 2, tiles(oy + i as i32 / WIN) + ONE / 2);
        // The furthest point along the path still in a straight, open line.
        let mut pick = centre(self.path[0]);
        for &i in self.path.iter().take(LOOK_AHEAD).skip(1) {
            let p = centre(i);
            if map.line_open(from, p, r, true) {
                pick = p;
            } else {
                break;
            }
        }
        Some(pick)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::{move_step, WALL};

    #[test]
    fn walks_around_a_wall_it_would_otherwise_stick_on() {
        let mut t = Terrain::generate(3, 200, &[]);
        // Clear a patch of land, then stand a long wall across it with a gap at one end.
        let (x0, y0) = (60, 60);
        for y in y0..y0 + 30 {
            for x in x0..x0 + 30 {
                let side = t.side;
                t.tiles[(y * side + x) as usize] = crate::terrain::GRASS;
            }
        }
        for x in x0 + 2..x0 + 26 {
            let side = t.side;
            t.tiles[((y0 + 15) * side + x) as usize] = WALL;
        }
        let (a, b) = (V2::new(tiles(x0 + 14), tiles(y0 + 8)), V2::new(tiles(x0 + 14), tiles(y0 + 22)));
        assert!(!t.line_open(a, b, ONE / 3, true));
        // Straight at it: stuck against the wall.
        let mut p = a;
        for _ in 0..600 {
            p = move_step(p, Some(p.angle_to(b)), ONE / 15, &t);
        }
        assert!(p.dist2(b) > sq(tiles(5)));
        // With the route: there.
        let mut nav = Nav::default();
        let mut p = a;
        for i in 0..1600 {
            let goal = if t.line_open(p, b, ONE / 3, true) { b } else { nav.route(&t, p, b, ONE / 3).unwrap() };
            p = move_step(p, Some(p.angle_to(goal)), ONE / 15, &t);
            if p.dist2(b) < sq(ONE / 2) {
                return;
            }
            assert!(i < 1599, "never arrived: at {:?}", (p.x >> FX_SHIFT, p.y >> FX_SHIFT));
        }
    }
}
