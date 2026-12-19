//! Dormant monsters (performance pass, 2026-12-14). A big world holds hundreds of thousands of
//! living monsters, nearly all far from anyone. An idle one out of everyone's reach (no target,
//! not warm, at full health, no status, nothing in progress) does nothing in a step: the idle
//! branch of the monster loop writes back what was already there. Such a monster is marked
//! dormant and skipped by the loop, the enemy grid and the damage-over-time pass, so the step
//! only touches what can change. Nothing about the simulation differs:
//!
//! - its chunk turning warm, any code that changes it (`World::wake`), a change of its health
//!   scale, or its being sealed wakes it before the loop reaches it;
//! - a dormant wanderer still strolls on its own ticks (`stroll_dormant`), exactly as the idle
//!   branch would have moved its home;
//! - the enemy grid still holds it: dormant monsters sit in the grid's fixed part, merged into
//!   every query in the same order a full rebuild gives (test `dormancy_changes_nothing`
//!   compares whole worlds with dormancy on and off).
//!
//! It is a cache: never saved; after a load every monster starts awake and settles in a tick.

use super::*;

#[derive(Default)]
pub struct Dormancy {
    /// Off: every monster is stepped as before (for the equivalence tests).
    pub on: bool,
    /// One bit per monster: dormant.
    bits: Vec<u64>,
    /// Dormant monsters by warm chunk (may hold stale entries; checked when used).
    by_chunk: Vec<Vec<u32>>,
    /// Per monster: the chunk whose list holds it (`u32::MAX`: none), so a monster woken and
    /// asleep again in the same chunk is not listed twice (SEC-12: each realm or instance
    /// cycle added one entry per monster to chunks nobody visits, without bound).
    listed_in: Vec<u32>,
    /// Entries in all of `by_chunk`; past twice the monsters, stale ones are dropped.
    listed: usize,
    /// Scratch for `compact` (one bit per monster).
    seen: Vec<u64>,
    /// One bit per monster: may have damage over time running.
    dotted: Vec<u64>,
    pub count: u32,
    /// Monsters whose dormancy changed since the enemy grid last took them in or out.
    touched: Vec<u32>,
    /// The cell each dormant monster holds in the enemy grid's fixed part (`u32::MAX`: none).
    cell: Vec<u32>,
    /// Everything was forgotten: empty the grid's fixed part at the next sync.
    reset: bool,
    /// One bit per monster: asleep (`respawn_at` is `u32::MAX`) when the loop last saw it,
    /// and nothing has woken it since. The loop and the grid pass over these too.
    parked: Vec<u64>,
    /// The chunks warm this tick (to unmark them next tick, and to wake their monsters).
    pub warm_list: Vec<u32>,
    /// Per monster: how many times it has fallen dormant (`nap`).
    naps: Vec<u32>,
}

impl Dormancy {
    pub fn new() -> Self {
        Self { on: true, ..Self::default() }
    }

    #[inline]
    pub fn is(&self, i: usize) -> bool {
        self.bits.get(i >> 6).is_some_and(|w| w >> (i & 63) & 1 != 0)
    }

    /// If monster `i` is dormant, which of its naps this is: while the number stays the same
    /// nothing about the monster has changed (a server can keep what it worked out from it).
    #[inline]
    pub fn nap(&self, i: usize) -> Option<u32> {
        self.is(i).then(|| self.naps.get(i).copied().unwrap_or(0))
    }

    fn fit(&mut self, monsters: usize, chunks: usize) {
        let words = monsters.div_ceil(64);
        if self.bits.len() < words {
            self.bits.resize(words, 0);
            self.dotted.resize(words, 0);
            self.parked.resize(words, 0);
        }
        if self.listed_in.len() < monsters {
            self.listed_in.resize(monsters, u32::MAX);
        }
        if self.by_chunk.len() != chunks {
            // A new map size: forget everything (nothing is lost, they are only awake).
            self.by_chunk = vec![Vec::new(); chunks];
            self.listed_in.iter_mut().for_each(|c| *c = u32::MAX);
            self.listed = 0;
            self.bits.iter_mut().for_each(|w| *w = 0);
            self.count = 0;
            self.reset = true;
        }
    }

    /// Monster `i` was asleep (`respawn_at` is `u32::MAX`) when the loop last passed it, and
    /// nothing has woken it since: it is still asleep (anything that wakes it clears this).
    #[inline]
    pub fn parked(&self, i: usize) -> bool {
        self.parked.get(i >> 6).is_some_and(|w| w >> (i & 63) & 1 != 0)
    }

    /// Monster `i` is asleep and the loop passed it: pass it over until something wakes it.
    #[inline]
    pub fn park(&mut self, i: usize) {
        if let Some(w) = self.parked.get_mut(i >> 6) {
            *w |= 1u64 << (i & 63);
        }
    }

    #[inline]
    pub fn clear(&mut self, i: usize) {
        if let Some(w) = self.parked.get_mut(i >> 6) {
            *w &= !(1u64 << (i & 63));
        }
        if let Some(w) = self.bits.get_mut(i >> 6) {
            if *w >> (i & 63) & 1 != 0 {
                *w &= !(1u64 << (i & 63));
                self.count -= 1;
                self.touched.push(i as u32);
            }
        }
    }

    /// The first monster at or after `i` that is not dormant (`len` if none): whole words of
    /// dormant ones are passed over at once.
    #[inline]
    pub fn next_awake(&self, i: usize, len: usize) -> usize {
        let mut w = i >> 6;
        let skip = |w: usize| self.bits.get(w).map(|&b| b | self.parked.get(w).copied().unwrap_or(0));
        let mut free = match skip(w) {
            Some(b) => !b & (!0u64 << (i & 63)),
            None => return i.min(len),
        };
        loop {
            if free != 0 {
                return (w * 64 + free.trailing_zeros() as usize).min(len);
            }
            w += 1;
            match skip(w) {
                Some(b) => free = !b,
                None => return (w * 64).min(len),
            }
        }
    }

    /// Entries in the chunk lists, stale ones included (tests, `/status`).
    pub fn listed(&self) -> usize {
        self.listed
    }

    /// List monster `i` under `chunk`, unless it is listed there already; drop the stale
    /// entries once there are more than twice as many as monsters.
    fn list(&mut self, i: usize, chunk: usize) {
        if self.listed_in[i] == chunk as u32 {
            return;
        }
        self.listed_in[i] = chunk as u32;
        self.by_chunk[chunk].push(i as u32);
        self.listed += 1;
        if self.listed > 2 * self.listed_in.len() + 64 {
            self.compact();
        }
    }

    /// Keep each monster's one live entry (in the chunk `listed_in` names), in list order.
    /// Dropping a stale entry only spares a monster an early wake, which changes nothing
    /// (waking is always safe: it is stepped and falls dormant again).
    fn compact(&mut self) {
        self.seen.clear();
        self.seen.resize(self.listed_in.len().div_ceil(64), 0);
        let (listed_in, seen) = (&self.listed_in, &mut self.seen);
        let mut total = 0;
        for (ch, list) in self.by_chunk.iter_mut().enumerate() {
            list.retain(|&e| {
                let e = e as usize;
                if listed_in.get(e) != Some(&(ch as u32)) || seen[e >> 6] >> (e & 63) & 1 != 0 {
                    return false;
                }
                seen[e >> 6] |= 1u64 << (e & 63);
                true
            });
            total += list.len();
        }
        self.listed = total;
    }

    #[inline]
    pub fn mark_dot(&mut self, i: usize) {
        if let Some(w) = self.dotted.get_mut(i >> 6) {
            *w |= 1u64 << (i & 63);
        }
    }

    /// Monsters that may have damage over time, in index order, including ones marked while
    /// the walk is under way (as the old full walk saw them).
    pub fn next_dot(&self, from: usize) -> Option<usize> {
        let mut w = from >> 6;
        let mut bits = self.dotted.get(w)? & (!0u64).checked_shl((from & 63) as u32).unwrap_or(0);
        loop {
            if bits != 0 {
                return Some(w * 64 + bits.trailing_zeros() as usize);
            }
            w += 1;
            bits = *self.dotted.get(w)?;
        }
    }

    #[inline]
    pub fn unmark_dot(&mut self, i: usize) {
        if let Some(w) = self.dotted.get_mut(i >> 6) {
            *w &= !(1u64 << (i & 63));
        }
    }
}

/// The idle branch's stroll period must visit every index once a period (see `stroll_dormant`).
const _: () = assert!(STROLL_EVERY % 37 != 0);

impl World {
    /// A monster about to change: no longer dormant.
    #[inline]
    pub(super) fn wake(&mut self, i: u32) {
        self.dorm.clear(i as usize);
    }

    pub(super) fn wake_range(&mut self, a: usize, b: usize) {
        for i in a..b {
            self.dorm.clear(i);
        }
    }

    /// Before the monster loop: size the sets, wake what is sealed and every dormant monster in
    /// a chunk that is warm now, and let dormant wanderers stroll on their ticks.
    pub(super) fn dormancy_prologue(&mut self, chunks: i32) {
        if !self.dorm.on {
            self.dorm.parked.iter_mut().for_each(|w| *w = 0);
            if self.dorm.count > 0 {
                self.dorm.bits.iter_mut().for_each(|w| *w = 0);
                self.dorm.count = 0;
                self.dorm.reset = true;
            }
            self.dorm.fit(self.monsters.len(), (chunks * chunks) as usize);
            return;
        }
        self.dorm.fit(self.monsters.len(), (chunks * chunks) as usize);
        for k in 0..self.sealed.len() {
            let s = self.sealed[k];
            self.wake(s);
        }
        for k in 0..self.dorm.warm_list.len() {
            let ch = self.dorm.warm_list[k] as usize;
            if !self.dorm.by_chunk[ch].is_empty() {
                let list = std::mem::take(&mut self.dorm.by_chunk[ch]);
                self.dorm.listed -= list.len();
                for &i in &list {
                    if self.dorm.listed_in[i as usize] == ch as u32 {
                        self.dorm.listed_in[i as usize] = u32::MAX;
                    }
                    self.dorm.clear(i as usize);
                }
                // The emptied list keeps its room (no allocation when it fills again).
                self.dorm.by_chunk[ch] = list;
                self.dorm.by_chunk[ch].clear();
            }
        }
        self.stroll_dormant();
    }

    /// The idle branch moves a wanderer's home on ticks where `(tick + i * 37) % STROLL_EVERY`
    /// is 0: the same here for dormant ones (it reads only the terrain and the monster).
    fn stroll_dormant(&mut self) {
        let (tick, s) = (self.tick, STROLL_EVERY);
        // i * 37 = -tick (mod s): i = -tick * inverse(37) (mod s).
        let inv = (1..s).find(|k| k * 37 % s == 1).unwrap_or(1);
        let first = ((s - tick % s) % s) as u64 * inv as u64 % s as u64;
        let content = self.content.clone();
        let mut i = first as usize;
        while i < self.monsters.len() {
            if self.dorm.is(i) && self.monsters[i].camp == ROAMER {
                let m = &self.monsters[i];
                debug_assert_eq!((tick + i as u32 * 37) % STROLL_EVERY, 0);
                let def = content.monster(m.kind);
                let r = roll(self.cfg.seed ^ (i as u64) << 24, tick, P_SPAWN + 8);
                let to = m.home.step((r & 0xFFFF) as Angle, (tiles(2) + below(r >> 16, tiles(4) as u32) as Fx) as i64);
                let walk_r = def.radius().min(tenths(3));
                if self.terrain.ring(to) == m.tier && !terrain::blocked(self.terrain.at(to)) && self.terrain.line_open(m.home, to, walk_r, true) {
                    self.monsters[i].home = to;
                }
            }
            i += s as usize;
        }
    }

    /// After the idle branch has written monster `i` back: dormant if nothing about it can
    /// change until something wakes it.
    pub(super) fn maybe_sleep(&mut self, i: usize, chunk: usize) {
        if !self.dorm.on {
            return;
        }
        let m = &self.monsters[i];
        let settled = m.respawn_at == 0
            && m.stun_until <= self.tick
            && m.target == NONE
            && m.master == NONE
            && m.forms == 0
            && m.dot == 0
            && m.clock == 0
            && !m.way_on
            && !m.stuck
            && m.status.iter().all(|&t| t == 0)
            && m.hp == m.max_hp(&self.content);
        if settled && chunk < self.dorm.by_chunk.len() && !self.dorm.is(i) {
            self.dorm.bits[i >> 6] |= 1u64 << (i & 63);
            self.dorm.count += 1;
            if self.dorm.naps.len() < self.monsters.len() {
                self.dorm.naps.resize(self.monsters.len(), 0);
            }
            self.dorm.naps[i] = self.dorm.naps[i].wrapping_add(1);
            if self.dorm.listed_in.len() < self.monsters.len() {
                self.dorm.listed_in.resize(self.monsters.len(), u32::MAX);
            }
            self.dorm.list(i, chunk);
            self.dorm.touched.push(i as u32);
        }
    }

    /// When the enemy grid is rebuilt: dormant monsters sit in its fixed part (they do not
    /// move), the rest are rebuilt as before. Until the next rebuild the grid shows every
    /// living monster where it stood at this one, as it always did, whatever wakes since.
    pub(super) fn dormancy_grid_sync(&mut self) {
        let d = &mut self.dorm;
        if d.cell.len() < self.monsters.len() {
            d.cell.resize(self.monsters.len(), u32::MAX);
        }
        if d.reset {
            self.mon_grid.unfix_all();
            d.cell.iter_mut().for_each(|c| *c = u32::MAX);
            d.reset = false;
        }
        for k in 0..d.touched.len() {
            let i = d.touched[k] as usize;
            let (want, have) = (d.is(i), d.cell[i] != u32::MAX);
            if have && !want {
                self.mon_grid.unfix(i as u32, d.cell[i]);
                d.cell[i] = u32::MAX;
            } else if want && !have {
                let c = self.mon_grid.cell_of(self.monsters[i].pos);
                self.mon_grid.fix(i as u32, c);
                d.cell[i] = c;
            }
        }
        d.touched.clear();
    }
}

#[cfg(test)]
mod tests {
    use crate::config::WorldConfig;
    use crate::harness::Harness;

    /// SEC-12: monsters woken by a realm or instance cycle (`wake_range`) and asleep again in
    /// chunks nobody visits were listed again each time: the lists grew by one entry per
    /// monster per cycle, without bound. Now each monster is listed once.
    #[test]
    fn waking_and_sleeping_again_does_not_grow_the_chunk_lists() {
        let mut h = Harness::new(WorldConfig::for_seats(5, 0), std::sync::Arc::new(crate::content::Content::shipped()), 0);
        for _ in 0..crate::config::TICK_HZ * 3 {
            h.step();
        }
        let n = h.world.monsters.len();
        let asleep = h.world.dorm.count as usize;
        assert!(asleep >= 100, "monsters fall dormant: {asleep} of {n}");
        for cycle in 0..50 {
            h.world.wake_range(0, n);
            h.step();
            h.step();
            let listed = h.world.dorm.listed();
            let total: usize = h.world.dorm.by_chunk.iter().map(Vec::len).sum();
            assert_eq!(listed, total, "cycle {cycle}: the count matches the lists");
            assert!(listed <= n, "cycle {cycle}: {listed} entries for {n} monsters ({} dormant)", h.world.dorm.count);
        }
        assert!(h.world.dorm.count as usize >= asleep / 2, "they still fall dormant: {} of {n}", h.world.dorm.count);
    }
}
