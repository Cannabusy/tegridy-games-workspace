//! The realm's regions: each part of the land belongs to a faction's territory, and the
//! ground, the buildings and the monsters there follow from it. Near the landing glade it is
//! open wilds and goblin woods; further out come orc badlands, desert dunes, renegade wastes
//! and the ruined towns of the dead, then the frozen north; at the edge, cursed land,
//! hellscapes and dead cities.
//!
//! A region is a cell of a jittered grid (a Voronoi diagram with wandering borders), and what
//! it is depends on the danger ring its centre stands in and on the seed. Integers only, so
//! the server and every client draw the same borders.

use crate::rng::mix;
use crate::terrain::*;

pub const WILDS: u8 = 0;
pub const GOBLIN_WOODS: u8 = 1;
pub const ORC_BADLANDS: u8 = 2;
pub const RENEGADE_WASTES: u8 = 3;
pub const RUINED_TOWN: u8 = 4;
pub const CURSED_LAND: u8 = 5;
pub const HELLSCAPE: u8 = 6;
pub const DEAD_CITY: u8 = 7;
pub const DUNE_SEA: u8 = 8;
pub const FROSTLANDS: u8 = 9;
pub const THEMES: usize = 10;

/// The ids `world.json` names regions by (its `regions` list says who lives in each).
pub const THEME_IDS: [&str; THEMES] =
    ["wilds", "goblin-woods", "orc-badlands", "renegade-wastes", "ruined-town", "cursed-land", "hellscape", "dead-city", "dune-sea", "frostlands"];
/// What players see (the minimap names the region they stand in).
pub const THEME_NAMES: [&str; THEMES] = [
    "The Greenreach",
    "Gloomroot Forest",
    "Bloodrock Badlands",
    "Renegade Wastes",
    "Ruins of Hollowmere",
    "The Blightmire",
    "The Burning Scar",
    "The Dead City",
    "Sunscorch Dunes",
    "Frostfang Reach",
];

/// Where each kind of region may lie, as (region, first ring, last ring, how common), each
/// commonest in the middle of its span. A region may have more than one span. Danger 11-20
/// (2026-12-14) brings the harsher regions back further out, stronger (a ring's monsters take
/// its danger), in the order of the lore plan (lore-and-progression-plan.md): the wilds and
/// the frost by 11, the Blightmire through 13, the dunes by 14, the Dead City by 15, the ruins
/// by 16, the Burning Scar from 16, the frost again by 18, and the Burning Scar alone at 20.
const SPANS: [(u8, i32, i32, u32); 16] = [
    (WILDS, 1, 4, 7),
    (WILDS, 10, 12, 3),
    (1, 2, 5, 5),
    (2, 3, 7, 4),
    (3, 4, 8, 4),
    (4, 4, 8, 4),
    (4, 15, 17, 4),
    (5, 6, 13, 5),
    (6, 5, 10, 5),
    (6, 16, 20, 6),
    (7, 8, 16, 4),
    (8, 3, 7, 4),
    (8, 12, 15, 4),
    (9, 5, 9, 4),
    (9, 10, 12, 4),
    (9, 17, 19, 5),
];

/// Regions are about this many tiles across.
pub const ZONE_CELL: i32 = 88;

fn hash(seed: u64, x: i32, y: i32) -> u64 {
    mix(seed ^ (x as u32 as u64) << 32 ^ y as u32 as u64)
}

/// The danger ring (0 in the glade, 1..=RINGS) of tile (x, y), in whole tiles.
pub fn ring_of(island: i32, x: i32, y: i32) -> i32 {
    let mid = island / 2;
    let d = (((x - mid) * (x - mid) + (y - mid) * (y - mid)) as u32).isqrt() as i32;
    let (inner, band) = (RING_INNER >> crate::fx::FX_SHIFT, ring_band(island) >> crate::fx::FX_SHIFT);
    if d < inner { 0 } else { (1 + (d - inner) / band.max(1)).min(RINGS) }
}

/// What the region whose centre is at (x, y) is.
fn theme_of_site(seed: u64, island: i32, x: i32, y: i32) -> u8 {
    let ring = ring_of(island, x, y);
    if ring <= 1 {
        return WILDS;
    }
    let weight = |t: usize| {
        SPANS
            .iter()
            .filter(|&&(theme, lo, hi, _)| theme as usize == t && ring >= lo && ring <= hi)
            .map(|&(_, lo, hi, w)| {
                // Peaks in the middle of the span, never below half.
                let off = (2 * ring - (lo + hi)).unsigned_abs();
                w * (2 * (hi - lo + 1) as u32 - off) / (hi - lo + 1) as u32
            })
            .sum::<u32>()
    };
    let total: u32 = (0..THEMES).map(weight).sum();
    let mut r = (hash(seed ^ 0x2E61, x, y) >> 20) as u32 % total.max(1);
    for t in 0..THEMES {
        let w = weight(t);
        if r < w {
            return t as u8;
        }
        r -= w;
    }
    WILDS
}

/// The region tile (x, y) lies in. `wander` is smooth noise in -128..128 (two of them, for x
/// and y) that bends the borders so they are not straight lines.
pub fn theme_at(seed: u64, island: i32, x: i32, y: i32, wander: (i32, i32)) -> u8 {
    let (wx, wy) = (x + wander.0 * ZONE_CELL / 5 / 128, y + wander.1 * ZONE_CELL / 5 / 128);
    let (gx, gy) = (wx.div_euclid(ZONE_CELL), wy.div_euclid(ZONE_CELL));
    let mut best = (i64::MAX, 0, 0);
    for cy in gy - 1..=gy + 1 {
        for cx in gx - 1..=gx + 1 {
            let h = hash(seed ^ 0x51E5, cx, cy);
            let (sx, sy) = (cx * ZONE_CELL + (h % ZONE_CELL as u64) as i32, cy * ZONE_CELL + ((h >> 16) % ZONE_CELL as u64) as i32);
            let d = ((sx - wx) as i64).pow(2) + ((sy - wy) as i64).pow(2);
            if d < best.0 {
                best = (d, sx, sy);
            }
        }
    }
    theme_of_site(seed, island, best.1, best.2)
}

/// The ground of a region at (x, y). `n(salt, cell)` is the generator's smooth noise (0..=255)
/// at this tile; `wilds` is what the open wilds would put here.
pub fn ground(theme: u8, n: &dyn Fn(u64, i32) -> i32, wilds: u8) -> u8 {
    let (wet, warm) = (n(1, 26), n(2, 34));
    match theme {
        GOBLIN_WOODS => {
            if n(3, 11) > 212 {
                SHALLOW
            } else if n(21, 10) > 196 {
                DIRT
            } else if wet > 96 {
                FOREST
            } else {
                GRASS
            }
        }
        ORC_BADLANDS => {
            if n(4, 9) > 188 {
                ROCK
            } else if warm > 150 {
                SAND
            } else if wet > 180 {
                GRASS
            } else {
                DIRT
            }
        }
        RENEGADE_WASTES => {
            if n(4, 9) > 206 {
                ROCK
            } else if n(22, 13) > 160 {
                DIRT
            } else {
                SAND
            }
        }
        RUINED_TOWN => {
            if n(23, 8) > 150 {
                DIRT
            } else if wet > 170 {
                FOREST
            } else {
                GRASS
            }
        }
        CURSED_LAND => {
            if wet > 172 {
                SWAMP
            } else if n(4, 9) > 205 {
                ROCK
            } else if n(25, 7) > 200 {
                DIRT
            } else {
                CURSED
            }
        }
        HELLSCAPE => {
            if n(24, 12) > 196 && n(26, 5) > 70 {
                LAVA
            } else if n(4, 9) > 196 {
                ROCK
            } else {
                ASH
            }
        }
        DEAD_CITY => {
            if n(27, 6) > 160 {
                RUBBLE
            } else if n(23, 8) > 190 {
                DIRT
            } else {
                CONCRETE
            }
        }
        DUNE_SEA => {
            if n(4, 9) > 214 {
                ROCK
            } else if n(28, 15) > 196 && wet > 150 {
                SHALLOW
            } else if n(22, 13) > 178 {
                DIRT
            } else {
                SAND
            }
        }
        FROSTLANDS => {
            if n(4, 9) > 200 {
                ROCK
            } else if n(29, 14) > 205 {
                SHALLOW
            } else if wet > 176 {
                FOREST
            } else {
                SNOW
            }
        }
        _ => wilds,
    }
}

/// Streets, houses and the like, built over the ground: called by the generator once the
/// roads and prefabs are down. `free(x, y)` says a tile may be built on (land, not a road, not
/// a prefab, not the glade). Every building has a doorway and none touches another, so no
/// space can ever be closed off.
pub fn build(map: &mut [u8], seed: u64, island: i32, total: i32, zones: &[u8], free: &dyn Fn(&[u8], i32, i32) -> bool) {
    const BLOCK: i32 = 20;
    let zone = |x: i32, y: i32| if x < 0 || y < 0 || x >= island || y >= island { WILDS } else { zones[(y * island + x) as usize] };
    // Towns stand in patches of their region, not over all of it, and their streets bend: a
    // straight grid over the whole region read as graph paper from afar.
    let core = |x: i32, y: i32| crate::terrain::noise(seed ^ 0x70_C0, x, y, 37) > if zone(x, y) == DEAD_CITY { 112 } else { 136 };
    let town = |x: i32, y: i32| matches!(zone(x, y), RUINED_TOWN | DEAD_CITY) && core(x, y);
    // Streets: cracked roads on a warped grid, some stretches gone to rubble and weeds.
    for y in 0..island {
        for x in 0..island {
            if !town(x, y) {
                continue;
            }
            let (wx, wy) = (x + (crate::terrain::noise(seed ^ 0x51, x, y, 23) - 128) / 7, y + (crate::terrain::noise(seed ^ 0x52, x, y, 23) - 128) / 7);
            let street = wx.rem_euclid(BLOCK) < 3 || wy.rem_euclid(BLOCK) < 3;
            let broken = crate::terrain::noise(seed ^ 0x53, x, y, 9) > 178;
            if street && !broken && free(map, x, y) {
                map[(y * total + x) as usize] = ROAD;
            }
        }
    }
    // Houses: up to four to a block, each in its own 8 x 8 quarter (so two never touch), each
    // with a doorway and some of its wall fallen in.
    for by in 0..island / BLOCK + 1 {
        for bx in 0..island / BLOCK + 1 {
            for q in 0..4 {
                let (gx, gy) = (bx * BLOCK + 3 + (q % 2) * 9, by * BLOCK + 3 + (q / 2) * 9);
                // On the same bent grid as the streets.
                let (qx, qy) = (gx - (crate::terrain::noise(seed ^ 0x51, gx, gy, 23) - 128) / 7, gy - (crate::terrain::noise(seed ^ 0x52, gx, gy, 23) - 128) / 7);
                let r = hash(seed ^ 0x40_05E, qx, qy);
                let city = zone(qx + 4, qy + 4) == DEAD_CITY;
                if !town(qx + 4, qy + 4) || (r % 100) as u32 >= if city { 88 } else { 62 } {
                    continue;
                }
                let (w, h) = (5 + ((r >> 8) % 4) as i32, 4 + ((r >> 12) % 4) as i32);
                let (x0, y0) = (qx + ((r >> 16) % (9 - w) as u64) as i32, qy + ((r >> 20) % (9 - h) as u64) as i32);
                if !(y0..y0 + h).all(|y| (x0..x0 + w).all(|x| town(x, y) && free(map, x, y))) {
                    continue;
                }
                let door_side = (r >> 24) % 4;
                let fall = if city { 10 } else { 22 };
                for y in y0..y0 + h {
                    for x in x0..x0 + w {
                        let (top, bottom, left, right) = (y == y0, y == y0 + h - 1, x == x0, x == x0 + w - 1);
                        let edge = top || bottom || left || right;
                        let corner = (top || bottom) && (left || right);
                        let (mx, my) = (x0 + w / 2, y0 + h / 2);
                        let door = match door_side {
                            0 => top && (x == mx || x == mx - 1),
                            1 => right && (y == my || y == my - 1),
                            2 => bottom && (x == mx || x == mx - 1),
                            _ => left && (y == my || y == my - 1),
                        };
                        let fallen = !corner && (hash(seed ^ 0xFA11, x, y) % 100) < fall;
                        map[(y * total + x) as usize] = if edge && !door && !fallen { WALL } else if (hash(seed ^ 0xF1, x, y) % 5) == 0 { CONCRETE } else { RUBBLE };
                    }
                }
            }
        }
    }
    // Hellscapes: lone spires of black rock.
    for y in 1..island - 1 {
        for x in 1..island - 1 {
            if zone(x, y) == HELLSCAPE && hash(seed ^ 0x5B12E, x, y) % 260 == 0 && free(map, x, y) {
                map[(y * total + x) as usize] = WALL;
            }
        }
    }
}
