//! Pictures made by code rather than read from files: every shot type has a shape and a
//! colour in the content pack, and this turns them into sprites.

use crate::gfx::{mix, Sprite};
use crate::png;
use lw_shared::content::Content;
use lw_shared::fx::ONE;
use lw_shared::shot::{Shape, ShotDef};
use std::path::Path;
use std::sync::OnceLock;

/// A small RGBA canvas for painting icons and shots.
pub struct Paint {
    pub n: usize,
    pub rgba: Vec<u8>,
}

impl Paint {
    pub fn new(n: usize) -> Paint {
        Paint { n, rgba: vec![0; n * n * 4] }
    }

    /// Colour every pixel where `inside` is at least half covered. `inside` takes a point in
    /// units of the canvas (0..1) and is sampled four times a pixel for a soft edge.
    pub fn fill(&mut self, color: u32, inside: impl Fn(f32, f32) -> bool) {
        let n = self.n as f32;
        for y in 0..self.n {
            for x in 0..self.n {
                let hits = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)].iter().filter(|(dx, dy)| inside((x as f32 + dx) / n, (y as f32 + dy) / n)).count() as u32;
                if hits == 0 {
                    continue;
                }
                let p = &mut self.rgba[(y * self.n + x) * 4..(y * self.n + x) * 4 + 4];
                let (a, old) = (hits * 255 / 4, p[3] as u32);
                let under = (p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32;
                let c = if old == 0 { color } else { mix(under, color, a * 256 / 255) };
                p.copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, old.max(a) as u8]);
            }
        }
    }

    pub fn sprite(self) -> Sprite {
        Sprite::from_rgba(&self.rgba, self.n, self.n, self.n as i32 / 2, self.n as i32 / 2)
    }

    /// The picture with a one-pixel outline of `color`.
    pub fn sprite_outlined(self, color: u32) -> Sprite {
        Sprite::outlined(&self.rgba, self.n, self.n, self.n as i32 / 2, self.n as i32 / 2, color)
    }
}

pub fn lighten(c: u32, by: u32) -> u32 {
    mix(c, 0xFFFFFF, by)
}

pub fn darken(c: u32, by: u32) -> u32 {
    mix(c, 0x05080C, by)
}

/// Is (u, v) inside this shape? `u` runs along the direction of flight, `v` across it, both
/// in units of the shot's radius.
fn in_shape(shape: Shape, u: f32, v: f32) -> bool {
    let d = u.hypot(v);
    match shape {
        Shape::Orb => d < 1.0,
        Shape::Bolt => (u / 2.2).powi(2) + (v / 0.75).powi(2) < 1.0,
        Shape::Arrow => (u > -2.4 && u < 0.6 && v.abs() < 0.22) || (u >= 0.4 && u < 1.8 && v.abs() < (1.8 - u) * 0.6) || (u < -1.6 && u > -2.4 && v.abs() < 0.55),
        Shape::Slash => d < 1.7 && (u + 0.9).hypot(v) > 1.75 && u > -0.4,
        Shape::Blob => d < 0.9 || (u - 0.5).hypot(v - 0.5) < 0.55 || (u + 0.55).hypot(v + 0.35) < 0.6 || (u + 0.2).hypot(v - 0.65) < 0.45,
        Shape::Star => u.abs().sqrt() + v.abs().sqrt() < 1.28,
        Shape::Flame => d < 0.95 || (u < 0.0 && u > -2.6 && v.abs() < 0.9 * (1.0 + u / 2.6)),
        Shape::Blade => (u / 1.7).powi(2) + (v / 0.42).powi(2) < 1.0 || (u / 0.42).powi(2) + (v / 1.7).powi(2) < 1.0,
        Shape::Rock => d < 0.92 + 0.14 * ((v.atan2(u) * 5.0).sin()),
        Shape::Shard => u.abs() / 1.9 + v.abs() / 0.7 < 1.0,
    }
}

/// Paint one shot type, pointing along `angle` (radians, clockwise on screen).
pub fn paint_shot(d: &ShotDef, hostile: bool, radius_px: f32, angle: f32) -> Sprite {
    let extent = 3.0f32;
    let n = ((radius_px * extent * 2.0).ceil() as usize + 4).max(8);
    let (cos, sin) = (angle.cos(), angle.sin());
    let k = n as f32 / (2.0 * extent + 4.0 / radius_px.max(1.0));
    // Canvas point (0..1) to shape space, turned to face along the flight.
    let local = move |x: f32, y: f32, grow: f32| {
        let (px, py) = ((x - 0.5) * n as f32 / k / grow, (y - 0.5) * n as f32 / k / grow);
        (px * cos + py * sin, -px * sin + py * cos)
    };
    let shape = d.shape;
    let mut p = Paint::new(n);
    p.fill(d.color, |x, y| {
        let (u, v) = local(x, y, 1.0);
        in_shape(shape, u, v)
    });
    p.fill(lighten(d.color, 170), |x, y| {
        let (u, v) = local(x, y, 0.5);
        in_shape(shape, u, v)
    });
    p.sprite_outlined(shot_edge(hostile))
}

/// Every shot is outlined so it reads against any ground: an enemy's in red, a player's dark.
pub const HOSTILE_EDGE: u32 = 0xFF2A2A;
pub const FRIENDLY_EDGE: u32 = 0x05080C;

pub fn shot_edge(hostile: bool) -> u32 {
    if hostile { HOSTILE_EDGE } else { FRIENDLY_EDGE }
}

/// A shot's sheet, read and cut into frames: straight RGBA.
struct Strip {
    w: usize,
    h: usize,
    frames: Vec<Vec<u8>>,
}

fn read_strip(root: &Path, file: &str, frames: u16) -> Option<Strip> {
    let img = png::decode(&std::fs::read(root.join(file)).ok()?).ok()?;
    let n = frames.max(1) as usize;
    let w = img.w / n;
    if w == 0 {
        return None;
    }
    let frames = (0..n)
        .map(|f| {
            let mut out = Vec::with_capacity(w * img.h * 4);
            for y in 0..img.h {
                let at = (y * img.w + f * w) * 4;
                out.extend_from_slice(&img.rgba[at..at + w * 4]);
            }
            out
        })
        .collect();
    Some(Strip { w, h: img.h, frames })
}

/// Turn and resize one frame about its anchor: the anchor lands on the sprite's own anchor.
/// Bilinear, on premultiplied colour so edges do not fringe.
fn turn_frame(src: &[u8], w: usize, h: usize, anchor: (f32, f32), scale: f32, angle: f32, edge: u32) -> Sprite {
    let reach = [(0.0, 0.0), (w as f32, 0.0), (0.0, h as f32), (w as f32, h as f32)].iter().map(|(x, y)| (x - anchor.0).hypot(y - anchor.1)).fold(0.0f32, f32::max) * scale;
    let half = reach.ceil() as i32 + 1;
    let n = (half * 2) as usize;
    let (cos, sin) = (angle.cos(), angle.sin());
    let px = |x: i32, y: i32| -> [f32; 4] {
        if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
            return [0.0; 4];
        }
        let p = &src[(y as usize * w + x as usize) * 4..][..4];
        let a = p[3] as f32 / 255.0;
        [p[0] as f32 * a, p[1] as f32 * a, p[2] as f32 * a, p[3] as f32]
    };
    let mut out = vec![0u8; n * n * 4];
    for oy in 0..n {
        for ox in 0..n {
            let (dx, dy) = ((ox as f32 + 0.5 - half as f32) / scale, (oy as f32 + 0.5 - half as f32) / scale);
            // Undo the turn: screen offset back to the frame, where the flight points right.
            let (u, v) = (dx * cos + dy * sin + anchor.0 - 0.5, -dx * sin + dy * cos + anchor.1 - 0.5);
            let (x0, y0) = (u.floor() as i32, v.floor() as i32);
            let (fx, fy) = (u - x0 as f32, v - y0 as f32);
            let (a, b, c, d) = (px(x0, y0), px(x0 + 1, y0), px(x0, y0 + 1), px(x0 + 1, y0 + 1));
            let mut m = [0.0f32; 4];
            for k in 0..4 {
                m[k] = (a[k] * (1.0 - fx) + b[k] * fx) * (1.0 - fy) + (c[k] * (1.0 - fx) + d[k] * fx) * fy;
            }
            if m[3] < 1.0 {
                continue;
            }
            let un = 255.0 / m[3];
            let p = &mut out[(oy * n + ox) * 4..][..4];
            p.copy_from_slice(&[(m[0] * un).min(255.0) as u8, (m[1] * un).min(255.0) as u8, (m[2] * un).min(255.0) as u8, m[3].min(255.0) as u8]);
        }
    }
    Sprite::outlined(&out, n, n, half, half, edge)
}

/// Sixteenths of a turn for painted shapes; finer for pictures, whose long trails show the step.
const SHAPE_TURNS: usize = 16;
const ART_TURNS: usize = 32;

/// Every shot of a content pack as sprites, each made the first time it is drawn: one per
/// shot, side (hostile or not) and step of a turn, and for a shot with a picture, per frame.
pub struct Shots {
    tile_px: i32,
    cells: Vec<OnceLock<Sprite>>,
    /// For each shot with a picture that could be read: its frames, and a sprite cache per
    /// frame and turn.
    art: Vec<Option<(std::sync::Arc<Strip>, Vec<OnceLock<Sprite>>)>>,
}

impl Shots {
    /// Shots drawn as painted shapes only.
    pub fn new(content: &Content, tile_px: i32) -> Shots {
        Shots::with_art(content, tile_px, None)
    }

    /// Shots that name a picture are drawn from it, read from `root` (`content/sprites`).
    /// One that cannot be read is drawn as its shape.
    pub fn with_art(content: &Content, tile_px: i32, root: Option<&Path>) -> Shots {
        let art = content
            .shots
            .iter()
            .map(|d| {
                let sp = d.sprite.as_ref()?;
                let strip = read_strip(root?, &sp.file, sp.frames)?;
                let cells = (0..strip.frames.len() * ART_TURNS * 2).map(|_| OnceLock::new()).collect();
                Some((std::sync::Arc::new(strip), cells))
            })
            .collect();
        Shots { tile_px, cells: (0..content.shots.len() * 32).map(|_| OnceLock::new()).collect(), art }
    }

    /// The same shots at another tile size: pictures already read are kept, not read again.
    pub fn resized(&self, content: &Content, tile_px: i32) -> Shots {
        let art = self.art.iter().map(|a| a.as_ref().map(|(strip, cells)| (strip.clone(), (0..cells.len()).map(|_| OnceLock::new()).collect()))).collect();
        Shots { tile_px, cells: (0..content.shots.len() * 32).map(|_| OnceLock::new()).collect(), art }
    }

    /// A shot's sprite, turned to `angle` (0..65536, clockwise on screen).
    pub fn get(&self, content: &Content, id: u8, hostile: bool, angle: u16) -> &Sprite {
        self.get_at(content, id, hostile, angle, 0.0)
    }

    /// The same, `age` seconds into its flight: a shot with a picture plays its frames.
    pub fn get_at(&self, content: &Content, id: u8, hostile: bool, angle: u16, age: f32) -> &Sprite {
        let id = id as usize % content.shots.len().max(1);
        let d = &content.shots[id];
        if let (Some(Some((strip, cells))), Some(sp)) = (self.art.get(id), d.sprite.as_ref()) {
            let n = strip.frames.len();
            let frame = (age.max(0.0) * sp.fps as f32) as usize % n;
            let step = ((angle as u32 + (65536 / ART_TURNS as u32 / 2)) * ART_TURNS as u32 >> 16) as usize % ART_TURNS;
            return cells[(frame * ART_TURNS + step) * 2 + hostile as usize].get_or_init(|| {
                let scale = (sp.length_x100 as f32 / 100.0 * self.tile_px.max(1) as f32 / strip.w.max(strip.h) as f32).max(0.01);
                turn_frame(&strip.frames[frame], strip.w, strip.h, (sp.anchor.0 as f32, sp.anchor.1 as f32), scale, step as f32 * std::f32::consts::TAU / ART_TURNS as f32, shot_edge(hostile))
            });
        }
        let step = (angle.wrapping_add(2048) >> 12) as usize & (SHAPE_TURNS - 1);
        self.cells[(id * 32 + hostile as usize * 16 + step) % self.cells.len()].get_or_init(|| {
            let radius = (d.radius() as f32 / ONE as f32 * self.tile_px as f32).max(3.0);
            paint_shot(d, hostile, radius, step as f32 * std::f32::consts::TAU / 16.0)
        })
    }
}
