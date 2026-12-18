//! Gathering: ore veins and fishing spots in the realms (Austin, 2026-12-13).
//!
//! Nodes are placed like scenery: whether a tile has one is a hash of the map's seed and the
//! tile, so the server and every client agree with nothing sent.
//!
//! Finite nodes (GATH-011, Austin 2026-12-18 21:01 UTC): a node holds a fixed amount
//! (`capacity`, rolled from its realm's seed and tile) shared by everyone. Working it gives one
//! piece each `piece_secs` (a "successful harvest") until it is empty; the bar over it shows
//! how much has been taken. Walking away stops the work where it is: the node keeps what is left,
//! for whoever comes back, until it is emptied. An empty node stays empty for the life of its
//! realm (a rebuilt realm has new nodes), so no node is endless.

use crate::fx::{tiles, Fx, V2, ONE};
use crate::item::{self, Gear};
use crate::rng::{below, mix};
use crate::terrain::*;

/// Node kinds: a vein of metal 0..=6 (`item::METAL_NAMES`), a coal seam, a fishing spot.
pub const COAL_SEAM: u8 = item::METALS as u8;
pub const FISHING_SPOT: u8 = COAL_SEAM + 1;
pub const KINDS: usize = FISHING_SPOT as usize + 1;
/// Not a node of the map: a dungeon's objective (a device, `DeviceDef.objective`) being
/// worked. The same key, the same message; no tool, nothing given.
pub const OBJECTIVE: u8 = KINDS as u8;

/// One open tile in this many has a vein; one shore tile in this many a fishing spot.
pub const VEIN_EVERY: u64 = 600;
pub const FISH_EVERY: u64 = 40;
pub const GATHER_SECS: u32 = 3;
/// What one vein holds in all (Austin: 5 to 25), and one fishing spot, before the gathering
/// candidate's percent (`capacity`).
pub const ORE_YIELD: (u32, u32) = (5, 25);
pub const FISH_YIELD: (u32, u32) = (1, 3);
/// The shortest a single piece takes, in seconds.
pub const PIECE_MIN_SECS: u32 = 1;
/// Re-mixes a working's roll for the fish drawn, apart from its count (`roll`).
const FISH_SALT: u64 = 0xF15B_0F15;
/// How near its node a player must stand, start to finish.
pub const REACH: Fx = tiles(2);

/// What the server tells a player about their gathering (`S_GATHER`).
pub const IDLE: u8 = 0;
/// Working: `secs` a piece; `count` the pieces had so far this working, `item` the last.
pub const WORKING: u8 = 1;
/// You took the node's last piece (or set an objective right).
pub const DONE: u8 = 2;
/// Refusals.
pub const NOTHING_HERE: u8 = 3;
pub const NEED_TOOL: u8 = 4;
/// The node is empty (someone else took its last piece, or it was empty already).
pub const SPENT: u8 = 5;
pub const PACK_FULL: u8 = 6;
pub const MOVED_AWAY: u8 = 7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Node {
    pub kind: u8,
    pub x: i32,
    pub y: i32,
}

impl Node {
    pub fn pos(&self) -> V2 {
        V2::new(tiles(self.x) + ONE / 2, tiles(self.y) + ONE / 2)
    }

    /// The tool it takes (`item::PICKAXE` or `item::ROD`) and the lowest tier of it: a
    /// pickaxe works veins up to one metal past its own (so the next pickaxe can be made).
    pub fn tool(&self) -> (u8, u8) {
        match self.kind {
            FISHING_SPOT => (item::ROD, 0),
            COAL_SEAM => (item::PICKAXE, 0),
            metal => (item::PICKAXE, metal.saturating_sub(1)),
        }
    }

    pub fn name(&self) -> String {
        match self.kind {
            FISHING_SPOT => "Fishing Spot".to_string(),
            OBJECTIVE => "Objective".to_string(),
            COAL_SEAM => "Coal Seam".to_string(),
            metal => format!("{} Vein", item::METAL_NAMES[metal as usize % item::METALS]),
        }
    }
}

/// The best metal a vein in this danger ring can be: copper by the glade, riftstone at the rim.
/// Each metal holds three rings since the open world went to twenty (2026-12-14; was one and a
/// half of the ten), so each covers the same land it did: riftstone from ring 19.
pub fn ring_metal(ring: u8) -> u8 {
    (ring.saturating_sub(1) / 3).min(item::METALS as u8 - 1)
}

/// The node on tile (x, y), if there is one.
pub fn node_at(map: &Terrain, x: i32, y: i32) -> Option<Node> {
    map.realm_of_tile(x, y)?;
    let t = map.tile(x, y);
    if t == SHALLOW {
        let h = mix(map.seed ^ 0xF15B ^ (x as u32 as u64) << 32 ^ y as u32 as u64);
        let land = |t: u8| !matches!(t, OCEAN | SHALLOW | WALL | LAVA);
        let shore = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| land(map.tile(x + dx, y + dy)));
        return (h % FISH_EVERY == 0 && shore).then_some(Node { kind: FISHING_SPOT, x, y });
    }
    let h = mix(map.seed ^ 0x0EE5 ^ (x as u32 as u64) << 32 ^ y as u32 as u64);
    if h % VEIN_EVERY != 0 {
        return None;
    }
    let open = |t: u8| !matches!(t, OCEAN | SHALLOW | WALL | ROAD | LAVA | MARBLE | GLADE | DITCH | FLOOR);
    if !(y - 1..=y + 1).all(|yy| (x - 1..=x + 1).all(|xx| open(map.tile(xx, yy)))) {
        return None;
    }
    let ring = map.ring(V2::new(tiles(x) + ONE / 2, tiles(y) + ONE / 2));
    if ring == 0 {
        return None;
    }
    let top = ring_metal(ring);
    // One vein in seven is coal, from where cobalt can first turn up; the rest are the ring's
    // best metal or one of the two below it.
    let kind = if (h >> 12) % 7 == 0 && ring >= 9 { COAL_SEAM } else { top.saturating_sub(((h >> 20) % 3) as u8) };
    Some(Node { kind, x, y })
}

/// The node nearest `p` within reach, if any.
pub fn nearest(map: &Terrain, p: V2) -> Option<Node> {
    let (tx, ty) = (p.x.div_euclid(ONE), p.y.div_euclid(ONE));
    let r = REACH / ONE + 1;
    let mut best: Option<(i64, Node)> = None;
    for y in ty - r..=ty + r {
        for x in tx - r..=tx + r {
            if let Some(n) = node_at(map, x, y) {
                let d = p.dist2(n.pos()) as i64;
                if d <= (REACH as i64) * (REACH as i64) && best.is_none_or(|(b, _)| d < b) {
                    best = Some((d, n));
                }
            }
        }
    }
    best.map(|(_, n)| n)
}

/// The node's own roll, from its realm's seed and its tile: what it holds and nothing else.
pub fn node_hash(realm_seed: u64, node: &Node) -> u64 {
    mix(realm_seed ^ 0x9E57_0DE5 ^ (node.x as u32 as u64) << 32 ^ node.y as u32 as u64)
}

/// How many pieces a node holds in all: `ORE_YIELD` (`FISH_YIELD` for a fishing spot) rolled
/// from `h` (`node_hash`), times the gathering candidate's percent for its kind if it is on
/// (the fraction rolled for on the same hash), never under one.
pub fn capacity(kind: u8, pct: Option<&[u32; KINDS]>, h: u64) -> u32 {
    let (lo, hi) = if kind == FISHING_SPOT { FISH_YIELD } else { ORE_YIELD };
    let base = lo + below(h, hi - lo + 1);
    let Some(p) = pct.map(|p| p[kind as usize % KINDS]) else { return base };
    let s = base * p;
    (s / 100 + (below(h << 32, 100) < s % 100) as u32).max(1)
}

/// The average a node of `kind` holds (`capacity`), times 100.
pub fn mean_capacity_x100(kind: u8, pct: Option<&[u32; KINDS]>) -> u32 {
    let (lo, hi) = if kind == FISHING_SPOT { FISH_YIELD } else { ORE_YIELD };
    (lo + hi) * 50 * pct.map_or(100, |p| p[kind as usize % KINDS]) / 100
}

/// Ticks one piece takes before gathering speed: the old whole working's time (`work_secs`,
/// `GATHER_SECS` or the candidate's by kind) spread over what an average node holds, so a miner
/// at work gets pieces at the rate the whole working gave them, at least `PIECE_MIN_SECS` each.
pub fn piece_ticks(kind: u8, work_secs: u32, pct: Option<&[u32; KINDS]>, tick_hz: u32) -> u32 {
    (work_secs * tick_hz * 100 / mean_capacity_x100(kind, pct).max(1)).max(PIECE_MIN_SECS * tick_hz)
}

/// What working a node gives with a tool of tier `tool`: the item (a stack of one) and how many.
/// A rod of tier `t` can land the first `t + 2` fish, the rarer the less often.
///
/// `below` reads bits 32-63 of what it is given, so each roll here takes a 32-bit slice of `r`
/// by shifting it *up* into those bits (`r << 32` is bits 0-31), never down. A fishing spot's
/// count is bits 0-31 of `r`; the fish is the lower of two draws from bits 32-63 and 0-31 of
/// `mix(r ^ FISH_SALT)`, so no two rolls share bits (S47, 2026-12-15: the count was `r >> 40`
/// and the draws `r >> 8` and `r >> 24`, all or mostly zeros where `below` reads, so every
/// working gave one Perch; FINDINGS 26). Ore is bits 32-63 of `r`.
pub fn roll(kind: u8, tool: u8, r: u64) -> (Gear, u32) {
    let between = |(lo, hi): (u32, u32), r: u64| lo + below(r, hi - lo + 1);
    match kind {
        FISHING_SPOT => {
            let n = (tool as u32 + 2).min(item::FISH as u32);
            let s = mix(r ^ FISH_SALT);
            let fish = below(s, n).min(below(s << 32, n)) as u8;
            (item::resource(item::RES_FISH + fish, 1), between(FISH_YIELD, r << 32))
        }
        COAL_SEAM => (item::resource(item::RES_COAL, 1), between(ORE_YIELD, r)),
        metal => (item::ore(metal, 1), between(ORE_YIELD, r)),
    }
}

/// A gathering state as sent: `op, state, node kind, x, y (i32, tiles), seconds (u16: a piece's
/// length while working, an objective's whole length), item id (u16), count (u16), what the node
/// has left and held in all (u16 each; 0 for an objective)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub state: u8,
    pub kind: u8,
    pub x: i32,
    pub y: i32,
    pub secs: u16,
    pub item: u16,
    pub count: u16,
    pub left: u16,
    pub cap: u16,
}

pub const VIEW_BYTES: usize = 2 + 4 + 4 + 2 + 2 + 2 + 2 + 2;

impl View {
    pub fn encode(&self, op: u8, out: &mut Vec<u8>) {
        out.push(op);
        out.push(self.state);
        out.push(self.kind);
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.extend_from_slice(&self.secs.to_le_bytes());
        out.extend_from_slice(&self.item.to_le_bytes());
        out.extend_from_slice(&self.count.to_le_bytes());
        out.extend_from_slice(&self.left.to_le_bytes());
        out.extend_from_slice(&self.cap.to_le_bytes());
    }

    pub fn decode(b: &[u8]) -> Option<View> {
        if b.len() < VIEW_BYTES {
            return None;
        }
        let i32_at = |i: usize| i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        Some(View { state: b[0], kind: b[1], x: i32_at(2), y: i32_at(6), secs: u16_at(10), item: u16_at(12), count: u16_at(14), left: u16_at(16), cap: u16_at(18) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_round_trips() {
        let v = View { state: DONE, kind: 4, x: 1234, y: -7, secs: 3, item: 0x203, count: 25, left: 3, cap: 19 };
        let mut b = Vec::new();
        v.encode(0x26, &mut b);
        assert_eq!(b.len(), VIEW_BYTES + 1);
        assert_eq!(View::decode(&b[1..]), Some(v));
    }

    #[test]
    fn rolls_stay_in_range_and_match_the_node() {
        for r in 0..2000u64 {
            let r = mix(r);
            let (g, n) = roll(3, 3, r);
            assert_eq!(item::resource_of(g), Some(2), "gold vein, gold ore");
            assert!((5..=25).contains(&n));
            let (g, n) = roll(1, 1, r);
            assert_eq!(item::material_of(g), Some(1), "iron is the old ore");
            assert!((5..=25).contains(&n));
            let (g, n) = roll(FISHING_SPOT, 0, r);
            assert!(matches!(item::resource_of(g), Some(k) if k == item::RES_FISH || k == item::RES_FISH + 1), "a driftwood rod lands the first two fish");
            assert!((1..=3).contains(&n));
            let (g, _) = roll(FISHING_SPOT, 6, r);
            assert!(item::resource_of(g).is_some_and(|k| k >= item::RES_FISH && k < item::RES_FISH + item::FISH as u8));
        }
        assert_eq!(roll(COAL_SEAM, 0, 9).0, item::resource(item::RES_COAL, 1));
    }

    /// A node holds 5 to 25 (or the candidate's share, never none), and a piece is the old
    /// working's time over the average node.
    #[test]
    fn nodes_hold_a_fixed_amount() {
        let pct = crate::progression::GATHER_P121A;
        let (mut lo, mut hi, mut sum) = (u32::MAX, 0, 0u64);
        for h in 0..4000u64 {
            let n = capacity(0, None, mix(h));
            (lo, hi) = (lo.min(n), hi.max(n));
            assert!((1..=5).contains(&capacity(0, Some(&pct), mix(h))));
            sum += capacity(0, Some(&pct), mix(h)) as u64;
        }
        assert_eq!((lo, hi), ORE_YIELD);
        // The fraction is rolled: the average matches 15 x 19%.
        assert!((sum as f64 / 4000.0 - 2.85).abs() < 0.1, "{}", sum as f64 / 4000.0);
        assert!((1..=3).contains(&capacity(FISHING_SPOT, Some(&pct), 7)));
        assert_eq!(piece_ticks(0, 20, Some(&pct), 30), 20 * 30 * 100 / 285);
        assert_eq!(piece_ticks(0, GATHER_SECS, None, 30), 30, "never under a second");
    }

    #[test]
    fn rings_run_copper_to_riftstone() {
        assert_eq!(ring_metal(1), 0);
        assert_eq!(ring_metal(20), 6);
        assert!((1..20).all(|r| ring_metal(r) <= ring_metal(r + 1)));
    }
}
