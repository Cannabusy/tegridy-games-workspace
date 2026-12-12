//! The mouse cursor. The system's own crosshair is hard to see over the world, so the game
//! draws its own: one of several, picked in Settings. Choice 0 is the system's cursor.
//!
//! The art is `content/sprites/ui/cursors.png` (one strip of square cells) and
//! `cursors.json` (each one's name and hot spot), made by `tools/make_props.py`.

use lw_draw::gfx::{scale_nearest, Canvas, Look, Sprite};
use lw_shared::json::Json;
use std::path::Path;

/// Each cursor is drawn at this many screen pixels an art pixel.
const SCALE: f32 = 2.0;

pub struct Cursors {
    /// Name and sprite (anchored at its hot spot) of each drawn cursor; choice k is entry k - 1.
    list: Vec<(String, Sprite)>,
}

impl Cursors {
    /// `dir` is the content pack's `sprites` folder.
    pub fn load(dir: &Path) -> Cursors {
        let ui = dir.join("ui");
        let mut list = Vec::new();
        let (Some(index), Some(img)) = (
            lw_shared::pak::read_to_string(ui.join("cursors.json")).ok().and_then(|t| Json::parse(&t).ok()),
            lw_shared::pak::read(ui.join("cursors.png")).ok().and_then(|b| lw_draw::png::decode(&b).ok()),
        ) else {
            return Cursors { list };
        };
        let cell = index.get("cell").and_then(|c| c.num()).unwrap_or(17.0) as usize;
        for (i, d) in index.get("cursors").map(|c| c.items()).unwrap_or(&[]).iter().enumerate() {
            let x0 = i * cell;
            if x0 + cell > img.w || cell > img.h {
                break;
            }
            let mut px = Vec::with_capacity(cell * cell * 4);
            for y in 0..cell {
                px.extend_from_slice(&img.rgba[(y * img.w + x0) * 4..(y * img.w + x0 + cell) * 4]);
            }
            let hot = d.get("hot").map(|h| h.items()).unwrap_or(&[]);
            let (hx, hy) = (hot.first().and_then(|v| v.num()).unwrap_or(0.0), hot.get(1).and_then(|v| v.num()).unwrap_or(0.0));
            let (big, w, h) = scale_nearest(&px, cell, cell, SCALE);
            let anchor = ((hx * SCALE as f64) as i32 + SCALE as i32 / 2, (hy * SCALE as f64) as i32 + SCALE as i32 / 2);
            let name = d.get("name").and_then(|n| n.str()).unwrap_or("Cursor").to_string();
            list.push((name, Sprite::from_rgba(&big, w, h, anchor.0, anchor.1)));
        }
        Cursors { list }
    }

    /// How many choices there are, the system's cursor included.
    pub fn count(&self) -> u32 {
        self.list.len() as u32 + 1
    }

    pub fn name(&self, choice: u32) -> &str {
        match choice {
            0 => "System",
            k => self.list.get(k as usize - 1).map_or("System", |(n, _)| n.as_str()),
        }
    }

    /// True when the game draws this choice (and the system's cursor should be hidden).
    pub fn drawn(&self, choice: u32) -> bool {
        choice >= 1 && (choice as usize) <= self.list.len()
    }

    /// Draw cursor `choice` with its hot spot at (x, y), at `size` percent (Settings > Cursor
    /// size). The system cursor draws nothing.
    pub fn draw(&self, c: &mut Canvas, choice: u32, x: i32, y: i32, size: u32) {
        if let Some((_, s)) = choice.checked_sub(1).and_then(|k| self.list.get(k as usize)) {
            if size == 100 {
                c.blit(s, x, y, &Look::PLAIN);
            } else {
                c.blit_scaled(s, x, y, size as f32 / 100.0, &Look::PLAIN);
            }
        }
    }
}
