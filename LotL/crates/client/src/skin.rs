//! The interface's look: nine-slice pixel-art frames for panels, slots, buttons and bars,
//! read from `content/sprites/ui` (made by `tools/make_props.py`).
//!
//! A frame is a square picture: its four corners are drawn as they are, its edges repeat along
//! the sides, and its middle is one colour. Drawing one costs four small blits and a few fills.
//! A missing file falls back to a flat panel with an outline, so the game never depends on it.

use lw_draw::gfx::{Canvas, Font, Look, Sprite};
use lw_shared::json::Json;
use std::path::Path;

pub struct Nine {
    corner: i32,
    /// Top left, top right, bottom left, bottom right.
    corners: [Sprite; 4],
    /// Colours of each edge from the outside in: top, bottom, left, right.
    edges: [Vec<(u32, u32)>; 4],
    middle: (u32, u32),
}

impl Nine {
    fn read(dir: &Path, index: &Json, name: &str) -> Option<Nine> {
        let d = index.get(name)?;
        let img = lw_draw::png::decode(&lw_shared::pak::read(dir.join(d.get("file")?.str()?)).ok()?).ok()?;
        let c = d.get("corner")?.num()? as usize;
        let n = img.w;
        if img.h != n || c * 2 >= n {
            return None;
        }
        let px = |x: usize, y: usize| -> (u32, u32) {
            let p = &img.rgba[(y * n + x) * 4..][..4];
            ((p[0] as u32) << 16 | (p[1] as u32) << 8 | p[2] as u32, p[3] as u32)
        };
        let cut = |x0: usize, y0: usize| -> Sprite {
            let mut out = Vec::with_capacity(c * c * 4);
            for y in y0..y0 + c {
                out.extend_from_slice(&img.rgba[(y * n + x0) * 4..(y * n + x0 + c) * 4]);
            }
            Sprite::from_rgba(&out, c, c, 0, 0)
        };
        let mid = n / 2;
        Some(Nine {
            corner: c as i32,
            corners: [cut(0, 0), cut(n - c, 0), cut(0, n - c), cut(n - c, n - c)],
            edges: [
                (0..c).map(|k| px(mid, k)).collect(),
                (0..c).map(|k| px(mid, n - 1 - k)).collect(),
                (0..c).map(|k| px(k, mid)).collect(),
                (0..c).map(|k| px(n - 1 - k, mid)).collect(),
            ],
            middle: px(mid, mid),
        })
    }

    pub fn draw(&self, cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
        let c = self.corner.min(w / 2).min(h / 2);
        let put = |cv: &mut Canvas, x: i32, y: i32, w: i32, h: i32, (col, a): (u32, u32)| {
            if a >= 250 {
                cv.fill(x, y, w, h, col);
            } else if a > 0 {
                cv.shade(x, y, w, h, col, a * 256 / 255);
            }
        };
        put(cv, x + c, y + c, w - 2 * c, h - 2 * c, self.middle);
        for k in 0..c {
            put(cv, x + c, y + k, w - 2 * c, 1, self.edges[0][k as usize]);
            put(cv, x + c, y + h - 1 - k, w - 2 * c, 1, self.edges[1][k as usize]);
            put(cv, x + k, y + c, 1, h - 2 * c, self.edges[2][k as usize]);
            put(cv, x + w - 1 - k, y + c, 1, h - 2 * c, self.edges[3][k as usize]);
        }
        if c == self.corner {
            cv.blit(&self.corners[0], x, y, &Look::PLAIN);
            cv.blit(&self.corners[1], x + w - c, y, &Look::PLAIN);
            cv.blit(&self.corners[2], x, y + h - c, &Look::PLAIN);
            cv.blit(&self.corners[3], x + w - c, y + h - c, &Look::PLAIN);
        }
    }
}

/// Which frame to draw.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Frame {
    /// A large window: menus, the sidebar's sections.
    Panel,
    /// A small box: tooltips, prompts.
    Box,
    Slot,
    SlotHot,
    SlotLoot,
    Button,
    ButtonHot,
    ButtonOff,
    Bar,
    /// A window's main action (UI-007): the button shape in the accent's deep tone.
    ButtonPrimary,
    ButtonPrimaryHot,
}

pub struct Skin {
    frames: Vec<Option<Nine>>,
}

const NAMES: [&str; 11] = ["panel", "box", "slot", "slot-hot", "slot-loot", "button", "button-hot", "button-off", "bar", "button-primary", "button-primary-hot"];

impl Skin {
    /// `dir` is the content pack's `sprites` folder.
    pub fn load(dir: &Path) -> Skin {
        let index = lw_shared::pak::read_to_string(dir.join("ui").join("index.json")).ok().and_then(|t| Json::parse(&t).ok());
        Skin { frames: NAMES.iter().map(|n| index.as_ref().and_then(|i| Nine::read(dir, i, n))).collect() }
    }

    /// Draw a frame; with no art, a flat fill and an outline.
    pub fn frame(&self, c: &mut Canvas, f: Frame, x: i32, y: i32, w: i32, h: i32) {
        match &self.frames[f as usize] {
            Some(n) => n.draw(c, x, y, w, h),
            None => {
                let (fill, line) = match f {
                    Frame::SlotHot | Frame::ButtonHot => (0x163247, 0x5FD4FF),
                    Frame::ButtonPrimary | Frame::ButtonPrimaryHot => (0x1D4C66, 0x05070A),
                    Frame::SlotLoot => (0x1A1608, 0x5A4A1C),
                    Frame::Slot | Frame::Bar => (0x060B11, 0x1C2D3D),
                    _ => (0x0A121A, 0x1C2D3D),
                };
                c.panel(x, y, w, h, fill, line);
            }
        }
    }

    /// A bar: a sunken trough, the filled part lit along its top, a label in the middle.
    #[allow(clippy::too_many_arguments)]
    pub fn bar(&self, c: &mut Canvas, font: &Font, x: i32, y: i32, w: i32, h: i32, value: u32, max: u32, color: u32, label: &str) {
        self.frame(c, Frame::Bar, x, y, w, h);
        let inset = if h >= 10 { 3 } else { 1 };
        let (ix, iy, iw, ih) = (x + inset, y + inset, w - inset * 2, h - inset * 2);
        let fw = (iw as i64 * value.min(max) as i64 / max.max(1) as i64) as i32;
        if fw > 0 && ih > 0 {
            c.fill(ix, iy, fw, ih, color);
            let light = lw_draw::paint::lighten(color, 70);
            let dark = lw_draw::paint::darken(color, 70);
            c.fill(ix, iy, fw, 1.max(ih / 5), light);
            if ih >= 6 {
                c.fill(ix, iy + ih - 2, fw, 2, dark);
                // A glint at the leading edge.
                c.fill(ix + fw - 1, iy, 1, ih, lw_draw::paint::lighten(color, 120));
            }
        }
        // Ticks every tenth, so a glance reads the fraction.
        if h >= 12 && iw >= 100 {
            for k in 1..10 {
                c.shade(ix + iw * k / 10, iy + ih - 3, 1, 3, 0x000000, 120);
            }
        }
        if !label.is_empty() {
            c.label(font, x + (w - font.width(label)) / 2, y + (h - font.line) / 2, label, 0xF2F6FA);
        }
    }
}

static SKIN: std::sync::OnceLock<Skin> = std::sync::OnceLock::new();

/// Read the interface art once, at start (`Art::load` does it).
pub fn init(dir: &Path) {
    let _ = SKIN.set(Skin::load(dir));
}

/// The interface art, or a plain look before `init`.
pub fn get() -> &'static Skin {
    SKIN.get_or_init(|| Skin { frames: NAMES.iter().map(|_| None).collect() })
}

/// A window: menus, the sidebar.
pub fn panel(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    get().frame(c, Frame::Panel, x, y, w, h);
}

/// A small box: tooltips, prompts, the boss bar.
pub fn boxed(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    get().frame(c, Frame::Box, x, y, w, h);
}

/// An item slot (or any sunken well), lit when `hot`.
pub fn slot(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, hot: bool) {
    get().frame(c, if hot { Frame::SlotHot } else { Frame::Slot }, x, y, w, h);
}
