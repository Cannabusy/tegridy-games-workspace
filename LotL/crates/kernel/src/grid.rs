//! Spatial grid, rebuilt from scratch each tick by counting sort.
//!
//! At a few thousand entities a full rebuild is cheaper and simpler than incremental updates,
//! allocates nothing after warm-up, and yields a deterministic order inside each cell.
//!
//! Cells are hashed into a table sized by how many entities there are, not by the map: a big
//! realm has hundreds of thousands of cells, nearly all empty, and clearing and summing all of
//! them every tick cost more than everything else the grid does. Each item remembers its cell,
//! so cells that share a bucket never mix: a query sees exactly what a dense grid would, in the
//! same order.

use crate::fx::{Fx, FX_SHIFT, V2};

pub struct Grid {
    shift: u32,
    side: i32,
    /// Buckets minus one (a power of two minus one).
    mask: u32,
    start: Vec<u32>,
    cursor: Vec<u32>,
    /// (id, cell) in bucket order.
    items: Vec<(u32, u32)>,
}

impl Grid {
    /// `cell_tiles_log2` = 2 gives 4-tile cells, 3 gives 8-tile cells.
    pub fn new(world_side: Fx, cell_tiles_log2: u32) -> Self {
        let shift = FX_SHIFT + cell_tiles_log2;
        let side = ((world_side >> shift) + 1).max(1);
        let mut g = Self { shift, side, mask: 0, start: Vec::new(), cursor: Vec::new(), items: Vec::new() };
        g.size(256);
        g
    }

    fn size(&mut self, buckets: usize) {
        self.mask = buckets as u32 - 1;
        self.start = vec![0; buckets + 1];
        self.cursor = vec![0; buckets];
    }

    #[inline]
    fn cell(&self, p: V2) -> u32 {
        let cx = (p.x >> self.shift).clamp(0, self.side - 1);
        let cy = (p.y >> self.shift).clamp(0, self.side - 1);
        (cy * self.side + cx) as u32
    }

    #[inline]
    fn bucket(&self, cell: u32) -> usize {
        (cell.wrapping_mul(0x9E37_79B1) >> 7 & self.mask) as usize
    }

    pub fn rebuild(&mut self, entries: &[(u32, V2)]) {
        // About four buckets an entity, so most buckets hold one cell or none.
        let want = (entries.len() * 4).next_power_of_two().clamp(256, 1 << 20);
        if want > self.cursor.len() {
            self.size(want);
        }
        self.start.iter_mut().for_each(|c| *c = 0);
        for &(_, p) in entries {
            let b = self.bucket(self.cell(p));
            self.start[b + 1] += 1;
        }
        for i in 1..self.start.len() {
            self.start[i] += self.start[i - 1];
        }
        let buckets = self.cursor.len();
        self.cursor.copy_from_slice(&self.start[..buckets]);
        self.items.resize(entries.len(), (0, 0));
        for &(id, p) in entries {
            let cell = self.cell(p);
            let b = self.bucket(cell);
            self.items[self.cursor[b] as usize] = (id, cell);
            self.cursor[b] += 1;
        }
    }

    /// Calls `f` with every id whose cell overlaps the box. Callers do the exact distance test.
    #[inline]
    pub fn query(&self, min: V2, max: V2, mut f: impl FnMut(u32)) {
        let x0 = (min.x >> self.shift).clamp(0, self.side - 1);
        let x1 = (max.x >> self.shift).clamp(0, self.side - 1);
        let y0 = (min.y >> self.shift).clamp(0, self.side - 1);
        let y1 = (max.y >> self.shift).clamp(0, self.side - 1);
        for cy in y0..=y1 {
            for cx in x0..=x1 {
                let cell = (cy * self.side + cx) as u32;
                let b = self.bucket(cell);
                for &(id, c) in &self.items[self.start[b] as usize..self.start[b + 1] as usize] {
                    if c == cell {
                        f(id);
                    }
                }
            }
        }
    }

    #[inline]
    pub fn around(&self, pos: V2, r: Fx, f: impl FnMut(u32)) {
        self.query(V2::new(pos.x - r, pos.y - r), V2::new(pos.x + r, pos.y + r), f);
    }
}
