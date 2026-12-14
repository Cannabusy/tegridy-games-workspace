//! Pictures made by code rather than read from files: every shot type has a shape and a
//! colour in the content pack, and this turns them into sprites.

use crate::gfx::{mix, Canvas, Look, Sprite};
use crate::png;
use lw_shared::content::Content;
use lw_shared::fx::ONE;
use lw_shared::shot::{Shape, ShotDef};
use std::path::Path;
use std::sync::atomic::{AtomicI32, Ordering::Relaxed};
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
    let img = png::decode(&lw_shared::pak::read(root.join(file)).ok()?).ok()?;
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

/// How many tile sizes keep their sprites. Zooming with the wheel visits about a dozen.
const KEEP_SIZES: usize = 16;
/// Sprites made exactly for the current size in one frame. The rest of what is missing is
/// drawn resized from a size already made, and made over the next frames, so a zoom never
/// costs one long frame.
const BUILDS_PER_FRAME: i32 = 6;

/// One tile size's sprites: per shot, side and step of a turn, and for each shot with a
/// picture, per frame too. Each is made the first time it is drawn at this size.
struct ShotSize {
    tile_px: i32,
    cells: Vec<OnceLock<Sprite>>,
    art: Vec<Vec<OnceLock<Sprite>>>,
}

/// Every shot of a content pack as sprites, made the first time each is drawn and kept for
/// every tile size the player has zoomed to, so zooming back and forth rebuilds nothing.
pub struct Shots {
    /// For each shot with a picture that could be read: its frames.
    strips: Vec<Option<std::sync::Arc<Strip>>>,
    /// The current size is first; the others are kept, least recently used last.
    sizes: Vec<ShotSize>,
    /// Exact sprites that may still be made this frame (`new_frame` refills it).
    budget: AtomicI32,
}

impl Shots {
    /// Shots drawn as painted shapes only.
    pub fn new(content: &Content, tile_px: i32) -> Shots {
        Shots::with_art(content, tile_px, None)
    }

    /// Shots that name a picture are drawn from it, read from `root` (`content/sprites`).
    /// One that cannot be read is drawn as its shape.
    pub fn with_art(content: &Content, tile_px: i32, root: Option<&Path>) -> Shots {
        let strips = content
            .shots
            .iter()
            .map(|d| {
                let sp = d.sprite.as_ref()?;
                read_strip(root?, &sp.file, sp.frames).map(std::sync::Arc::new)
            })
            .collect();
        let mut shots = Shots { strips, sizes: Vec::new(), budget: AtomicI32::new(BUILDS_PER_FRAME) };
        shots.sizes.push(shots.size(content.shots.len(), tile_px));
        shots
    }

    fn size(&self, kinds: usize, tile_px: i32) -> ShotSize {
        ShotSize {
            tile_px,
            cells: (0..kinds * 32).map(|_| OnceLock::new()).collect(),
            art: self.strips.iter().map(|s| (0..s.as_ref().map_or(0, |s| s.frames.len() * ART_TURNS * 2)).map(|_| OnceLock::new()).collect()).collect(),
        }
    }

    pub fn tile_px(&self) -> i32 {
        self.sizes[0].tile_px
    }

    /// Draw at another tile size. Cheap: sprites made at sizes zoomed to before are kept,
    /// and nothing is made here.
    pub fn rescale(&mut self, content: &Content, tile_px: i32) {
        if let Some(i) = self.sizes.iter().position(|s| s.tile_px == tile_px) {
            let size = self.sizes.remove(i);
            self.sizes.insert(0, size);
            return;
        }
        if self.sizes.len() >= KEEP_SIZES {
            self.sizes.pop();
        }
        let size = self.size(content.shots.len(), tile_px);
        self.sizes.insert(0, size);
    }

    /// Call once a frame, before drawing shots: lets a few more exact sprites be made.
    pub fn new_frame(&self) {
        self.budget.store(BUILDS_PER_FRAME, Relaxed);
    }

    /// Draw a shot, `age` seconds into its flight and turned to `angle` (0..65536, clockwise
    /// on screen), centred at (x, y).
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut Canvas, content: &Content, id: u16, hostile: bool, angle: u16, age: f32, x: i32, y: i32, look: &Look) {
        let Some(slot) = self.slot(content, id, hostile, angle, age) else { return };
        let now = &self.sizes[0];
        if let Some(s) = slot.cell(now).get() {
            return c.blit(s, x, y, look);
        }
        // Not made at this size yet. If the frame's budget is spent and another size has
        // it, draw that one resized: nearest larger first, for the sharpest picture.
        if self.budget.fetch_sub(1, Relaxed) <= 0 {
            let near = self.sizes[1..].iter().filter(|s| slot.cell(s).get().is_some()).min_by_key(|s| if s.tile_px >= now.tile_px { s.tile_px - now.tile_px } else { 1000 + now.tile_px - s.tile_px });
            if let Some(other) = near {
                let k = now.tile_px.max(1) as f32 / other.tile_px.max(1) as f32;
                return c.blit_scaled(slot.cell(other).get().unwrap(), x, y, k, look);
            }
        }
        c.blit(slot.cell(now).get_or_init(|| self.make(content, &slot, now.tile_px)), x, y, look);
    }

    /// Which sprite a shot needs, whatever the size.
    fn slot(&self, content: &Content, id: u16, hostile: bool, angle: u16, age: f32) -> Option<Slot> {
        let id = id as usize % content.shots.len().max(1);
        let d = content.shots.get(id)?;
        if let (Some(Some(strip)), Some(sp)) = (self.strips.get(id), d.sprite.as_ref()) {
            let frame = (age.max(0.0) * sp.fps as f32) as usize % strip.frames.len();
            // The picture is turned from the way its front points to the way the shot flies.
            let angle = angle.wrapping_sub((sp.faces_deg as i32 * 65536 / 360) as u16);
            let step = ((angle as u32 + (65536 / ART_TURNS as u32 / 2)) * ART_TURNS as u32 >> 16) as usize % ART_TURNS;
            return Some(Slot { id, hostile, step, art: Some(frame) });
        }
        let step = (angle.wrapping_add(2048) >> 12) as usize & (SHAPE_TURNS - 1);
        Some(Slot { id, hostile, step, art: None })
    }

    fn make(&self, content: &Content, slot: &Slot, tile_px: i32) -> Sprite {
        let d = &content.shots[slot.id];
        match (slot.art, &self.strips[slot.id], d.sprite.as_ref()) {
            (Some(frame), Some(strip), Some(sp)) => {
                let scale = (sp.length_x100 as f32 / 100.0 * tile_px.max(1) as f32 / strip.w.max(strip.h) as f32).max(0.01);
                turn_frame(&strip.frames[frame], strip.w, strip.h, (sp.anchor.0 as f32, sp.anchor.1 as f32), scale, slot.step as f32 * std::f32::consts::TAU / ART_TURNS as f32, shot_edge(slot.hostile))
            }
            _ => {
                let radius = (d.radius() as f32 / ONE as f32 * tile_px as f32).max(3.0);
                paint_shot(d, slot.hostile, radius, slot.step as f32 * std::f32::consts::TAU / 16.0)
            }
        }
    }
}

/// Where a shot's sprite sits in a size's cache.
struct Slot {
    id: usize,
    hostile: bool,
    step: usize,
    /// The picture's frame, for a shot drawn from a picture.
    art: Option<usize>,
}

impl Slot {
    fn cell<'a>(&self, size: &'a ShotSize) -> &'a OnceLock<Sprite> {
        match self.art {
            Some(frame) => &size.art[self.id][(frame * ART_TURNS + self.step) * 2 + self.hostile as usize],
            None => &size.cells[(self.id * 32 + self.hostile as usize * 16 + self.step) % size.cells.len()],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn made(s: &ShotSize) -> usize {
        s.cells.iter().chain(s.art.iter().flatten()).filter(|c| c.get().is_some()).count()
    }

    /// Zooming makes nothing by itself, a zoom step makes at most `BUILDS_PER_FRAME` sprites
    /// a frame (the rest are drawn resized from a size already made), and going back to a
    /// size zoomed to before makes nothing at all. A long frame on every wheel step was the
    /// zoom lag.
    #[test]
    fn zooming_rebuilds_nothing() {
        let content = Content::shipped();
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/sprites");
        let mut shots = Shots::with_art(&content, 40, Some(&root));
        let mut c = Canvas::new(320, 240);
        let frame = |shots: &Shots, c: &mut Canvas| {
            shots.new_frame();
            for id in 0..content.shots.len() as u16 {
                for turn in 0..8u16 {
                    shots.draw(c, &content, id, id % 2 == 0, turn * 8192, 0.0, 160, 120, &Look::PLAIN);
                }
            }
        };
        frame(&shots, &mut c);
        let first = made(&shots.sizes[0]);
        assert!(first > BUILDS_PER_FRAME as usize, "the first size has nothing to fall back on, so it is made whole");

        shots.rescale(&content, 46);
        assert_eq!(made(&shots.sizes[0]), 0, "rescaling makes nothing");
        frame(&shots, &mut c);
        assert_eq!(made(&shots.sizes[0]), BUILDS_PER_FRAME as usize, "a zoom step spreads its work over frames");

        shots.rescale(&content, 40);
        assert_eq!(shots.tile_px(), 40);
        frame(&shots, &mut c);
        assert_eq!(made(&shots.sizes[0]), first, "the size zoomed back to was kept");
    }
}
