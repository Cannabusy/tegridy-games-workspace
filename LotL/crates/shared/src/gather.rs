//! Gathering: ore veins and fishing spots in the realms (Austin, 2026-12-13).
//!
//! Nodes are placed like scenery: whether a tile has one is a hash of the map's seed and the
//! tile, so the server and every client agree with nothing sent. A node is each player's own:
//! working it takes `GATHER_SECS` standing by it with the right tool in the pack, gives 5 to 25
//! ore (or a few fish), and that node is then spent for that player for `RESPAWN_SECS`.
//! Nobody races anybody for a vein, the same as loot.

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
/// Ore from one vein (Austin: 5 to 25) and fish from one spot.
pub const ORE_YIELD: (u32, u32) = (5, 25);
pub const FISH_YIELD: (u32, u32) = (1, 3);
/// Re-mixes a working's roll for the fish drawn, apart from its count (`roll`).
const FISH_SALT: u64 = 0xF15B_0F15;
/// How long a worked node stays spent for the player who worked it.
pub const RESPAWN_SECS: u32 = 600;
/// How near its node a player must stand, start to finish.
pub const REACH: Fx = tiles(2);

/// What the server tells a player about their gathering (`S_GATHER`).
pub const IDLE: u8 = 0;
pub const WORKING: u8 = 1;
pub const DONE: u8 = 2;
/// Refusals.
pub const NOTHING_HERE: u8 = 3;
pub const NEED_TOOL: u8 = 4;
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

/// How gathering is tuned: per node kind (veins 0-6, coal, fishing), the working's length,
/// what one working gives, and how long a worked node stays spent for that player. Data, so
/// Amendment A §4 (2026-12-16) candidates can be compared and switched without code.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GatherConfig {
    pub id: &'static str,
    pub name: &'static str,
    pub secs: [u32; KINDS],
    pub give: [(u32, u32); KINDS],
    pub respawn_secs: [u32; KINDS],
}

/// Today's gathering: 3 s a working, 5-25 ore or coal, 1-3 fish, 600 s spent. Measured
/// 2,000-6,700 ore an active hour (docs/gathering-production-audit.md).
pub const GATHER_LIVE: GatherConfig = GatherConfig {
    id: "live",
    name: "Live",
    secs: [GATHER_SECS; KINDS],
    give: [ORE_YIELD, ORE_YIELD, ORE_YIELD, ORE_YIELD, ORE_YIELD, ORE_YIELD, ORE_YIELD, ORE_YIELD, FISH_YIELD],
    respawn_secs: [RESPAWN_SECS; KINDS],
};

/// Amendment A §4 candidate, **experimental, off** (`--gather-config=ore-a`): 3-5 ore a
/// working and longer workings by metal, fitted so an advanced miner (SPD 40, straight-line
/// route on three generated realms) lands mid-band: Copper 475/h, Iron 451, Silver 424, Gold
/// 400, Cobalt 373, Crimsonite 311, Riftstone 248, Coal 352 (Austin's bands 450-500, 425-475,
/// 400-450, 375-425, 350-400, 275-350, 200-300; coal Claude's 300-400). Fishing unchanged
/// (analysed apart). Claude's fit, for review.
pub const GATHER_ORE_A: GatherConfig = GatherConfig {
    id: "ore-a",
    name: "Ore 2-3 h a stack (Amendment A §4, experimental)",
    secs: [26, 24, 27, 30, 32, 39, 48, 31, GATHER_SECS],
    give: [(3, 5), (3, 5), (3, 5), (3, 5), (3, 5), (3, 5), (3, 5), (3, 5), FISH_YIELD],
    respawn_secs: [RESPAWN_SECS; KINDS],
};

pub const GATHER_CONFIGS: [&GatherConfig; 2] = [&GATHER_LIVE, &GATHER_ORE_A];

pub fn gather_config(id: &str) -> Option<&'static GatherConfig> {
    GATHER_CONFIGS.iter().copied().find(|c| c.id == id)
}

/// `roll` under a configuration: the same draws, the configuration's amounts. Under
/// `GATHER_LIVE` it is `roll`, bit for bit.
pub fn roll_with(cfg: &GatherConfig, kind: u8, tool: u8, r: u64) -> (Gear, u32) {
    let (thing, n) = roll(kind, tool, r);
    let k = (kind as usize).min(KINDS - 1);
    if cfg.give[k] == GATHER_LIVE.give[k] {
        return (thing, n);
    }
    let (lo, hi) = cfg.give[k];
    let bits = if kind == FISHING_SPOT { r << 32 } else { r };
    (thing, lo + below(bits, hi - lo + 1))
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

/// A gathering state as sent: `op, state, node kind, x, y (i32, tiles),
/// seconds (u16: the work's length, or until a spent node is back), item id (u16), count (u16)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct View {
    pub state: u8,
    pub kind: u8,
    pub x: i32,
    pub y: i32,
    pub secs: u16,
    pub item: u16,
    pub count: u16,
}

pub const VIEW_BYTES: usize = 2 + 4 + 4 + 2 + 2 + 2;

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
    }

    pub fn decode(b: &[u8]) -> Option<View> {
        if b.len() < VIEW_BYTES {
            return None;
        }
        let i32_at = |i: usize| i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        Some(View { state: b[0], kind: b[1], x: i32_at(2), y: i32_at(6), secs: u16_at(10), item: u16_at(12), count: u16_at(14) })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_round_trips() {
        let v = View { state: DONE, kind: 4, x: 1234, y: -7, secs: 3, item: 0x203, count: 25 };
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

    #[test]
    fn rings_run_copper_to_riftstone() {
        assert_eq!(ring_metal(1), 0);
        assert_eq!(ring_metal(20), 6);
        assert!((1..20).all(|r| ring_metal(r) <= ring_metal(r + 1)));
    }
}
