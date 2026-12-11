//! The sky behind the sign-in, world and character screens: deep space between realities.
//!
//! Each time the game opens it picks one of two nebulae and a handful of worlds (planets, a
//! black hole), places them at random, and lets them drift: stars slide past at their own
//! pace, planets float and bob, asteroids tumble across. Art: `content/sprites/space/`
//! (see `tools/import_space.py`). Without it the screens fall back to a plain night sky.

use lw_draw::gfx::{Canvas, Look, Sprite};
use std::path::Path;

struct Body {
    sprite: usize,
    /// Where it starts, as a share of the screen, how fast it drifts (pixels a second at
    /// scale 1), how big it is drawn, and its bobbing phase.
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    scale: f32,
    phase: f32,
}

pub struct Space {
    /// The nebula, scaled to the screen once and copied each frame.
    back: (usize, usize, Vec<u32>),
    back_img: (usize, usize, Vec<u8>),
    stars: Sprite,
    far: Option<Sprite>,
    sprites: Vec<Sprite>,
    bodies: Vec<Body>,
}

fn load(dir: &Path, name: &str) -> Option<lw_draw::png::Image> {
    lw_draw::png::decode(&lw_shared::pak::read(dir.join(format!("{name}.png"))).ok()?).ok()
}

fn sprite(img: &lw_draw::png::Image) -> Sprite {
    Sprite::from_rgba(&img.rgba, img.w, img.h, img.w as i32 / 2, img.h as i32 / 2)
}

/// A small random number generator: this is decoration, not the game's rules.
struct Dice(u64);

impl Dice {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }
    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.next()
    }
}

const PLANETS: [&str; 9] = ["planet-terran", "planet-ice", "planet-lava", "planet-barren", "black-hole", "planet-blue-big", "planet-blue-small", "planet-red-big", "planet-ringed"];
const ASTEROIDS: [&str; 2] = ["asteroid-1", "asteroid-2"];

impl Space {
    pub fn load(content: &Path) -> Option<Space> {
        let dir = content.join("sprites").join("space");
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(7, |d| d.as_nanos() as u64) | 1;
        let mut dice = Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        dice.next();
        let red = dice.next() < 0.5;
        let theme = if red { "red" } else { "blue" };
        let back = load(&dir, &format!("{theme}-back"))?;
        let stars = sprite(&load(&dir, &format!("{theme}-stars"))?);
        let far = if red { load(&dir, "red-far").map(|i| sprite(&i)) } else { None };
        let mut sprites = Vec::new();
        for name in PLANETS.iter().chain(ASTEROIDS.iter()) {
            sprites.push(load(&dir, name).map(|i| sprite(&i)).unwrap_or_else(|| Sprite::from_rgba(&[0; 4], 1, 1, 0, 0)));
        }
        // Three to five worlds, no two alike, spread over the screen, the nearer ones bigger
        // and faster; then a few asteroids.
        let mut bodies = Vec::new();
        let mut pool: Vec<usize> = (0..PLANETS.len()).collect();
        let worlds = 3 + (dice.next() * 3.0) as usize;
        for k in 0..worlds {
            let pick = pool.remove((dice.next() * pool.len() as f32) as usize % pool.len());
            let near = dice.next();
            bodies.push(Body {
                sprite: pick,
                x: (k as f32 + dice.range(0.15, 0.85)) / worlds as f32,
                y: dice.range(0.12, 0.88),
                vx: dice.range(1.0, 4.0) * (0.5 + near) * if dice.next() < 0.5 { -1.0 } else { 1.0 },
                vy: 0.0,
                scale: dice.range(1.6, 3.2) * (0.6 + near * 0.8),
                phase: dice.range(0.0, 6.28),
            });
        }
        for _ in 0..5 {
            bodies.push(Body {
                sprite: PLANETS.len() + (dice.next() * 2.0) as usize % 2,
                x: dice.next(),
                y: dice.next(),
                vx: dice.range(10.0, 26.0),
                vy: dice.range(3.0, 9.0),
                scale: dice.range(1.5, 2.6),
                phase: dice.range(0.0, 6.28),
            });
        }
        Some(Space { back: (0, 0, Vec::new()), back_img: (back.w, back.h, back.rgba), stars, far, sprites, bodies })
    }

    pub fn draw(&mut self, c: &mut Canvas, now: f64) {
        let (w, h) = (c.w, c.h);
        let (bw, bh) = (self.back_img.0, self.back_img.1);
        // The nebula covers the screen, cropped to keep its shape, scaled by whole pixels'
        // nearest neighbours. Built once per screen size.
        if (self.back.0, self.back.1) != (w, h) {
            let k = (w as f32 / bw as f32).max(h as f32 / bh as f32);
            let (ox, oy) = ((bw as f32 * k - w as f32) / 2.0, (bh as f32 * k - h as f32) / 2.0);
            let mut px = vec![0u32; w * h];
            for y in 0..h {
                let sy = (((y as f32 + oy) / k) as usize).min(bh - 1);
                for x in 0..w {
                    let sx = (((x as f32 + ox) / k) as usize).min(bw - 1);
                    let i = (sy * bw + sx) * 4;
                    let p = &self.back_img.2[i..i + 3];
                    px[y * w + x] = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
                }
            }
            self.back = (w, h, px);
        }
        c.px.copy_from_slice(&self.back.2);
        let k = (w as f32 / bw as f32).max(h as f32 / bh as f32);
        let t = now as f32;
        let (lw, lh) = (bw as f32 * k, bh as f32 * k);
        // Layers that slide sideways and wrap: far planets slowly, stars a little faster.
        let slide = |c: &mut Canvas, s: &Sprite, speed: f32| {
            let off = (t * speed).rem_euclid(lw);
            for copy in 0..2 {
                let x = w as f32 / 2.0 - off + copy as f32 * lw;
                c.blit_scaled(s, x as i32, (h as f32 / 2.0) as i32, k, &Look::PLAIN);
            }
            let _ = lh;
        };
        if let Some(far) = &self.far {
            slide(c, far, 3.0);
        }
        slide(c, &self.stars, 7.0);
        for b in &self.bodies {
            let s = &self.sprites[b.sprite];
            let size = s.w.max(s.h) as f32 * b.scale;
            let span_x = w as f32 + size * 2.0;
            let span_y = h as f32 + size * 2.0;
            let x = (b.x * w as f32 + b.vx * t + size).rem_euclid(span_x) - size;
            let y = (b.y * h as f32 + b.vy * t + size).rem_euclid(span_y) - size + (t * 0.4 + b.phase).sin() * 4.0;
            c.blit_scaled(s, x as i32, y as i32, b.scale, &Look::PLAIN);
        }
        // A light veil so the panels on top read clearly.
        c.shade(0, 0, w as i32, h as i32, 0x02040A, 70);
    }
}
