//! Uniform spatial grid, rebuilt from scratch each tick by counting sort.
//!
//! At a few thousand entities a full rebuild is cheaper and simpler than incremental updates,
//! allocates nothing after warm-up, and yields a deterministic order inside each cell.

use crate::fx::{Fx, FX_SHIFT, V2};

pub struct Grid {
    shift: u32,
    side: i32,
    start: Vec<u32>,
    cursor: Vec<u32>,
    items: Vec<u32>,
}

impl Grid {
    /// `cell_tiles_log2` = 2 gives 4-tile cells, 3 gives 8-tile cells.
    pub fn new(world_side: Fx, cell_tiles_log2: u32) -> Self {
        let shift = FX_SHIFT + cell_tiles_log2;
        let side = ((world_side >> shift) + 1).max(1);
        let cells = (side * side) as usize;
        Self { shift, side, start: vec![0; cells + 1], cursor: vec![0; cells], items: Vec::new() }
    }

    #[inline]
    fn cell(&self, p: V2) -> usize {
        let cx = (p.x >> self.shift).clamp(0, self.side - 1);
        let cy = (p.y >> self.shift).clamp(0, self.side - 1);
        (cy * self.side + cx) as usize
    }

    pub fn rebuild(&mut self, entries: &[(u32, V2)]) {
        self.start.iter_mut().for_each(|c| *c = 0);
        for &(_, p) in entries {
            let c = self.cell(p);
            self.start[c + 1] += 1;
        }
        for i in 1..self.start.len() {
            self.start[i] += self.start[i - 1];
        }
        let cells = self.cursor.len();
        self.cursor.copy_from_slice(&self.start[..cells]);
        self.items.resize(entries.len(), 0);
        for &(id, p) in entries {
            let c = self.cell(p);
            self.items[self.cursor[c] as usize] = id;
            self.cursor[c] += 1;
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
            let row = (cy * self.side) as usize;
            let a = self.start[row + x0 as usize] as usize;
            let b = self.start[row + x1 as usize + 1] as usize;
            for &id in &self.items[a..b] {
                f(id);
            }
        }
    }

    #[inline]
    pub fn around(&self, pos: V2, r: Fx, f: impl FnMut(u32)) {
        self.query(V2::new(pos.x - r, pos.y - r), V2::new(pos.x + r, pos.y + r), f);
    }
}
