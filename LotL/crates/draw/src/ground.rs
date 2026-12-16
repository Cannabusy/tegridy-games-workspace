//! The ground's textures, painted in code: one seamless texture per kind of tile, and the
//! warp field the renderer uses to make borders between kinds wander.

use crate::gfx::GROUND_PERIOD;
use lw_shared::terrain::*;

fn hash(a: u32, b: u32, c: u32) -> u32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA77) ^ c.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ h >> 13
}

/// Each kind's dark and light colour: its texture runs between them.
const TILE_RANGE: [(u32, u32); TILE_KINDS] = [
    (0x1C3448, 0x2C5068),
    (0x3A6A74, 0x5E9094),
    (0xB09868, 0xD6C290),
    (0x4B5E33, 0x6E8048),
    (0x2E4228, 0x4A6040),
    (0x37422D, 0x5C6642),
    (0xC4CDD4, 0xEEF2F4),
    (0x67645F, 0x928F88),
    (0x8E8B84, 0xB8B5AC),
    (0x56703E, 0x7C9456),
    (0x262529, 0x403E44),
    (0x45404C, 0x625C6A),
    (0x343537, 0x4E4F52),
    (0x6A1A14, 0xA82E22),
    (0x7E7C76, 0xA6A49C),
    (0x5E4B31, 0x8A7050),
    (0x34302E, 0x58524C),
    (0x9A2A0A, 0xFF8A24),
    (0x3A2638, 0x5E4058),
    (0x55514B, 0x837D73),
];

/// Value noise that repeats every `GROUND_PERIOD` texels, 0..1, with features `cell` across.
fn tiled_noise(seed: u32, x: usize, y: usize, cell: usize) -> f32 {
    let n = GROUND_PERIOD / cell;
    let (gx, gy) = (x / cell, y / cell);
    let (fx, fy) = ((x % cell) as f32 / cell as f32, (y % cell) as f32 / cell as f32);
    let ease = |f: f32| f * f * (3.0 - 2.0 * f);
    let (fx, fy) = (ease(fx), ease(fy));
    let v = |dx: usize, dy: usize| (hash((gx + dx) as u32 % n as u32, (gy + dy) as u32 % n as u32, seed) & 0xFFFF) as f32 / 65535.0;
    let top = v(0, 0) * (1.0 - fx) + v(1, 0) * fx;
    let bottom = v(0, 1) * (1.0 - fx) + v(1, 1) * fx;
    top * (1.0 - fy) + bottom * fy
}

fn fbm(seed: u32, x: usize, y: usize) -> f32 {
    let mut sum = 0.0;
    for (i, (cell, w)) in [(128, 0.3), (64, 0.27), (32, 0.2), (16, 0.12), (8, 0.07), (4, 0.04)].into_iter().enumerate() {
        sum += tiled_noise(seed + i as u32 * 101, x, y, cell) * w;
    }
    sum
}

fn mix_color(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| ((a >> s & 255) as f32 * (1.0 - t) + (b >> s & 255) as f32 * t).round() as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

fn shade(c: u32, k: f32) -> u32 {
    let ch = |s: u32| ((c >> s & 255) as f32 * k).clamp(0.0, 255.0) as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// One kind's texture, `GROUND_PERIOD` square and seamless: soft fractal noise between its
/// two colours, plus a touch of what the kind is made of (ripples, blades, slabs, cracks).
fn texture(kind: usize) -> Vec<u32> {
    let (dark, light) = TILE_RANGE[kind];
    let seed = kind as u32 * 7919 + 17;
    let k = kind as u8;
    let n = GROUND_PERIOD;
    let mut out = vec![0u32; n * n];
    for y in 0..n {
        for x in 0..n {
            let f = fbm(seed, x, y);
            let mut t = (f - 0.5) * 2.2 + 0.5;
            let grain = (hash(x as u32, y as u32, seed ^ 0xA5) % 1000) as f32 / 1000.0 - 0.5;
            t += grain * 0.12;
            let h = hash(x as u32, y as u32, seed ^ 0x5A);
            let mut c = mix_color(dark, light, t);
            match k {
                OCEAN | SHALLOW => {
                    // Long soft swells and the odd glint.
                    let swell = tiled_noise(seed ^ 9, x, y / 2 * 2, 32);
                    if (swell * 40.0).fract() < 0.06 {
                        c = shade(c, 1.18);
                    }
                }
                GRASS | GLADE | FOREST | SWAMP => {
                    if h % 61 < 2 {
                        c = shade(c, if h % 2 == 0 { 0.78 } else { 1.2 });
                    }
                    if k == FOREST && tiled_noise(seed ^ 3, x, y, 16) > 0.68 {
                        c = shade(c, 0.8);
                    }
                    if k == SWAMP && tiled_noise(seed ^ 4, x, y, 32) > 0.7 {
                        c = mix_color(c, 0x3A5450, 0.3);
                    }
                }
                ROAD | ROCK | DITCH | DIRT | SAND => {
                    // Thin cracks along the zero lines of a second noise.
                    let crack = tiled_noise(seed ^ 7, x, y, 32) * 0.6 + tiled_noise(seed ^ 8, x, y, 16) * 0.4;
                    if (crack - 0.5).abs() < 0.005 && matches!(k, ROAD | ROCK | DIRT) {
                        c = shade(c, 0.7);
                    }
                    if h % 97 == 0 {
                        c = shade(c, 1.15);
                    }
                    if k == DITCH && tiled_noise(seed ^ 11, x, y, 8) > 0.72 {
                        c = shade(c, 0.75);
                    }
                }
                MARBLE | CONCRETE | FLOOR => {
                    // Slabs a tile (or half a tile) across, each a little different, with joints.
                    let slab = if k == FLOOR { 32 } else { 64 };
                    let tone = (hash((x / slab) as u32, (y / slab) as u32, seed) % 100) as f32 / 100.0 - 0.5;
                    c = shade(c, 1.0 + tone * 0.08);
                    // Joints 3 texels wide: at the farthest zoom a screen pixel spans about 2.3
                    // texels, so a 1-texel joint was hit on some rows and missed on others and
                    // showed as stray dark lines in one direction only (gallery defect 6).
                    if x % slab < 3 || y % slab < 3 {
                        c = shade(c, 0.84);
                    }
                }
                ASH => {
                    // Cinders: a few embers glowing in the grey.
                    if h % 173 == 0 {
                        c = mix_color(c, 0xFF6A20, 0.7);
                    } else if h % 37 == 0 {
                        c = shade(c, 0.7);
                    }
                }
                LAVA => {
                    // A dark cooling crust over the glow, in veins.
                    let crust = tiled_noise(seed ^ 12, x, y, 16) * 0.6 + tiled_noise(seed ^ 13, x, y, 8) * 0.4;
                    if crust > 0.58 {
                        c = mix_color(0x2A1410, 0x4A2014, (crust - 0.58) * 3.0);
                    } else if crust > 0.53 {
                        c = shade(c, 1.2);
                    }
                }
                CURSED => {
                    // Dark veins through the blighted earth.
                    let vein = tiled_noise(seed ^ 14, x, y, 32) * 0.6 + tiled_noise(seed ^ 15, x, y, 16) * 0.4;
                    if (vein - 0.5).abs() < 0.012 {
                        c = mix_color(c, 0x7A1E3A, 0.6);
                    }
                    if h % 89 == 0 {
                        c = shade(c, 1.25);
                    }
                }
                RUBBLE => {
                    // Broken slabs and loose chunks.
                    let slab = 32;
                    let tone = (hash((x / slab) as u32, (y / slab) as u32, seed) % 100) as f32 / 100.0 - 0.5;
                    c = shade(c, 1.0 + tone * 0.16);
                    if (x % slab < 3 || y % slab < 3) && tiled_noise(seed ^ 16, x, y, 16) > 0.45 {
                        c = shade(c, 0.7);
                    }
                    if h % 53 < 2 {
                        c = shade(c, if h % 2 == 0 { 0.6 } else { 1.3 });
                    }
                }
                WALL => {
                    let row = y / 16;
                    let off = if row % 2 == 0 { 0 } else { 16 };
                    // Mortar 3 texels wide so it shows on every course at any zoom (1 texel
                    // aliased into stray lines).
                    if y % 16 < 3 || (x + off) % 32 < 3 {
                        c = shade(c, 0.7);
                    } else if y % 16 == 3 {
                        c = shade(c, 1.2);
                    }
                }
                _ => {}
            }
            out[y * n + x] = c;
        }
    }
    out
}

/// The ground's textures, one per kind of tile, painted here so they need no art files,
/// and the warp field that makes the borders between kinds wander.
pub fn textures() -> (Vec<Vec<u32>>, Vec<u32>) {
    let texels = std::thread::scope(|s| {
        let jobs: Vec<_> = (0..TILE_KINDS).map(|k| s.spawn(move || texture(k))).collect();
        jobs.into_iter().map(|j| j.join().unwrap_or_default()).collect()
    });
    let n = GROUND_PERIOD;
    let warp = (0..n * n)
        .map(|i| {
            let (x, y) = (i % n, i / n);
            let wx = ((tiled_noise(31, x, y, 32) * 0.75 + tiled_noise(37, x, y, 64) * 0.25) - 0.5) * 2.0 * 26.0;
            let wy = ((tiled_noise(41, x, y, 32) * 0.75 + tiled_noise(43, x, y, 64) * 0.25) - 0.5) * 2.0 * 26.0;
            ((wx as i32 + 128) as u32) | ((wy as i32 + 128) as u32) << 8
        })
        .collect();
    (texels, warp)
}


/// The sides of raised walls: pale dressed stone in courses, `GROUND_PERIOD` square, laid
/// along each face with the top of the wall at row 0.
pub fn wall_side() -> Vec<u32> {
    let (dark, light) = (0xA89C84, 0xD8CEB6);
    let n = GROUND_PERIOD;
    let mut out = vec![0u32; n * n];
    for y in 0..n {
        for x in 0..n {
            let f = fbm(9301, x, y);
            let grain = (hash(x as u32, y as u32, 0x51DE) % 1000) as f32 / 1000.0 - 0.5;
            let mut c = mix_color(dark, light, (f - 0.5) * 1.6 + 0.6 + grain * 0.1);
            // Courses 21 texels high (two to a wall), blocks 40 across, staggered.
            let (row, ry) = (y / 21, y % 21);
            let off = if row % 2 == 0 { 0 } else { 20 };
            let bx = (x + off) / 40;
            let tone = (hash(bx as u32, row as u32, 0x51DF) % 100) as f32 / 100.0 - 0.5;
            c = shade(c, 1.0 + tone * 0.07);
            if ry == 20 || (x + off) % 40 == 0 {
                c = shade(c, 0.74);
            } else if ry == 0 {
                c = shade(c, 1.08);
            }
            // The odd hairline crack.
            let crack = tiled_noise(9311, x, y, 32) * 0.6 + tiled_noise(9313, x, y, 16) * 0.4;
            if (crack - 0.5).abs() < 0.004 {
                c = shade(c, 0.8);
            }
            out[y * n + x] = c;
        }
    }
    out
}
