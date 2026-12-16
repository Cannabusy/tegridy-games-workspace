//! The live dungeon editor's in-game mode (EDIT-004), for admins: started from the admin
//! panel's Server tab while standing in a dungeon. A small palette sits at the top of the
//! view; the left button paints with the chosen tool on the dungeon's tiles instead of
//! shooting, the right button removes the edits on a tile. Every action is an admin request
//! (`AD_LAYOUT_*`): the server checks the account and the edit, lays it for everyone inside
//! and sends the layout back (`S_LAYOUT`). Nothing here changes the map by itself.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, inside, toggle, ACCENT, EMBER, FROST, MUTE, PANEL, SOFT};
use lw_draw::gfx::Canvas;
use lw_draw::platform::Events;
use lw_protocol::admin::*;
use lw_shared::dungeon::POCKET;
use lw_shared::fx::{FX_SHIFT, ONE};
use lw_shared::layout::{Anchor, At, Base, Edit, KINDS};

const TOOLS: [&str; 4] = ["Ground", "Prop", "Clear", "Spawn"];
const SIZES: [u8; 3] = [1, 3, 5];

#[derive(Default)]
pub struct LayoutEdit {
    pub on: bool,
    tool: usize,
    kind: usize,
    prop: usize,
    size: usize,
    /// The spawn picked up by the Spawn tool.
    home: Option<u8>,
    /// The last tile painted while the button is held, so a drag sends each tile once.
    last: Option<(i32, i32)>,
    /// The instance's generated map (what edits count from), for the instance it was made for.
    base: Option<((u8, u32), Base)>,
    /// The right button last frame, for its press.
    rmb_was: bool,
}

fn req(op: u8, arg: u32, text: &str) -> AdminReq {
    AdminReq { op, target: 0, arg, text: text.to_string() }
}

impl LayoutEdit {
    /// Esc leaves edit mode.
    pub fn esc(&mut self) -> bool {
        std::mem::take(&mut self.on)
    }

    /// The palette and the clicks on the map. Returns the requests to send, and whether the
    /// mouse is over the palette (so nothing else takes the click).
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, view: &View, view_w: i32, busy: bool) -> (Vec<AdminReq>, bool) {
        let mut out = Vec::new();
        let rmb_press = ev.rmb && !std::mem::replace(&mut self.rmb_was, ev.rmb);
        if !self.on {
            return (out, false);
        }
        // Only inside a dungeon the server has told us about.
        let Some(((slot, seed), kind)) = g.carved().zip(g.dungeon) else {
            self.on = false;
            return (out, false);
        };
        let style = g.content.dungeon(kind).style;
        if self.base.as_ref().is_none_or(|(k, _)| *k != (slot, seed)) {
            self.base = g.map.generated_base(slot as usize, seed as u64, style).map(|b| ((slot, seed), b));
            self.home = None;
        }
        let props = art.decor.style_names(style);
        let small = &art.small;

        // The palette.
        let (w, h) = (880.min(view_w - 16), 66);
        let (x, y) = ((view_w - w) / 2, 8);
        c.shade(x, y, w, h, PANEL, 235);
        c.outline(x, y, w, h, ACCENT);
        let over = inside(ev, x, y, w, h);
        let name = &g.content.dungeon(kind).name;
        c.text(small, x + 10, y + 8, &crate::ui::clip_text(small, &format!("Layout: {name}"), 200), FROST);
        let mut bx = x + 10;
        let by = y + 32;
        for (i, t) in TOOLS.iter().enumerate() {
            if toggle(c, small, ev, bx, by, 62, 26, t, self.tool == i, true) {
                (self.tool, self.home) = (i, None);
            }
            bx += 66;
        }
        bx += 6;
        let choice: Option<(String, usize)> = match self.tool {
            0 => Some((KINDS[self.kind % KINDS.len()].0.to_string(), KINDS.len())),
            1 if !props.is_empty() => Some((props[self.prop % props.len()].clone(), props.len())),
            _ => None,
        };
        if let Some((label, n)) = choice {
            let cur = if self.tool == 0 { &mut self.kind } else { &mut self.prop };
            if button(c, small, ev, bx, by, 26, 26, "<", true) {
                *cur = (*cur + n - 1) % n;
            }
            c.text(small, bx + 32, by + 5, &crate::ui::clip_text(small, &label, 130), SOFT);
            if button(c, small, ev, bx + 166, by, 26, 26, ">", true) {
                *cur = (*cur + 1) % n;
            }
        }
        bx += 198;
        if matches!(self.tool, 0 | 2) {
            let s = SIZES[self.size % SIZES.len()];
            if button(c, small, ev, bx, by, 54, 26, &format!("{s}x{s}"), true) {
                self.size = (self.size + 1) % SIZES.len();
            }
        }
        bx += 60;
        let right = x + w - 10;
        let labels = [("Exit", 0), ("Revert", 1), ("Save", 2), ("Undo", 3)];
        let mut rx = right;
        for (label, k) in labels {
            let bw = 58;
            rx -= bw;
            if button(c, small, ev, rx, by, bw, 26, label, true) {
                match k {
                    0 => self.on = false,
                    1 => out.push(req(AD_LAYOUT_REVERT, 0, "")),
                    2 => out.push(req(AD_LAYOUT_SAVE, 0, "")),
                    _ => out.push(req(AD_LAYOUT_UNDO, LAYOUT_LAST, "")),
                }
            }
            rx -= 4;
        }
        let _ = bx;
        let hint = match self.tool {
            3 if self.home.is_some() => "Click where the spawn should stand",
            3 => "Click a numbered spawn to pick it up",
            _ => "Left button edits   right button removes edits on a tile",
        };
        c.text(small, x + 220, y + 8, hint, MUTE);

        // The map under the mouse.
        let Some((_, base)) = self.base.as_ref() else { return (out, over) };
        let pocket = &g.map.pockets[slot as usize];
        let (px, py) = pocket.corner;
        if self.tool == 3 {
            for (j, hm) in pocket.homes.iter().enumerate() {
                let (sx, sy) = view.at(hm.x as f32 / ONE as f32, hm.y as f32 / ONE as f32);
                let col = if self.home == Some(j as u8) { FROST } else { 0xFF9A3A };
                c.outlined(small, sx as i32 - 4, sy as i32 - 8, &j.to_string(), col);
            }
        }
        if over || busy {
            self.last = None;
            return (out, over);
        }
        let (wx, wy) = view.world(ev.mouse.0 as f32, ev.mouse.1 as f32);
        let (tx, ty) = (wx.floor() as i32 - px, wy.floor() as i32 - py);
        if tx < 1 || ty < 1 || tx > POCKET - 2 || ty > POCKET - 2 {
            return (out, false);
        }
        let s = if matches!(self.tool, 0 | 2) { SIZES[self.size % SIZES.len()] as i32 } else { 1 };
        let half = s / 2;
        // The brush, on the map.
        let corners = [(tx - half, ty - half), (tx + half + 1, ty - half), (tx + half + 1, ty + half + 1), (tx - half, ty + half + 1)];
        let pts: Vec<(f32, f32)> = corners.iter().map(|&(cx, cy)| view.at((px + cx) as f32, (py + cy) as f32)).collect();
        for k in 0..4 {
            let (a, b) = (pts[k], pts[(k + 1) % 4]);
            let steps = ((b.0 - a.0).abs().max((b.1 - a.1).abs()) as i32).max(1);
            for i in 0..=steps {
                let t = i as f32 / steps as f32;
                c.fill((a.0 + (b.0 - a.0) * t) as i32, (a.1 + (b.1 - a.1) * t) as i32, 2, 2, if self.tool == 0 { ACCENT } else { EMBER });
            }
        }
        if rmb_press {
            out.push(req(AD_LAYOUT_UNDO, tx as u32 | (ty as u32) << 8, ""));
            return (out, false);
        }
        if !ev.lmb {
            self.last = None;
            return (out, false);
        }
        let (a, dx, dy) = Anchor::nearest(base, (tx, ty));
        let edit = match self.tool {
            0 if self.last != Some((tx, ty)) => Some(Edit::Tile { at: At { from: a, x: dx - half, y: dy - half }, w: s as u8, h: s as u8, kind: KINDS[self.kind % KINDS.len()].1 }),
            1 if ev.click && !props.is_empty() => Some(Edit::Prop { at: At { from: a, x: dx, y: dy }, sprite: props[self.prop % props.len()].clone() }),
            2 if ev.click => Some(Edit::Bare { at: At { from: a, x: dx - half, y: dy - half }, w: s as u8, h: s as u8 }),
            3 if ev.click => match self.home.take() {
                None => {
                    self.home = pocket.homes.iter().position(|hm| ((hm.x >> FX_SHIFT) - px - tx).abs() <= 1 && ((hm.y >> FX_SHIFT) - py - ty).abs() <= 1).map(|j| j as u8);
                    None
                }
                Some(j) => {
                    let (a, dx, dy) = if a == Anchor::Home(j) { (Anchor::Corner, tx, ty) } else { (a, dx, dy) };
                    Some(Edit::Spawn { home: j, at: At { from: a, x: dx, y: dy } })
                }
            },
            _ => None,
        };
        self.last = Some((tx, ty));
        if let Some(e) = edit {
            out.push(req(AD_LAYOUT_EDIT, 0, &e.to_line()));
        }
        (out, false)
    }
}
