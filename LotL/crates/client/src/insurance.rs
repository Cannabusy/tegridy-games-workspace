//! The Insurance Agent in Pocket Dim. Insurance itself was removed in the stability pass
//! (Austin 2026-12-14: Softcore already keeps worn gear; saved cover is paid back). The agent
//! stays as the place where a Permadeath character converts to Softcore (`Command::SwitchMode`).

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, clip_text, ACCENT, FROST, HAZE, LINE, PANEL, SOFT};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::content::{Content, IDLE};
use lw_shared::fx::{sq, ONE};
use lw_shared::town;

const SKIN: &str = "iron-warden";
pub const NAME: &str = "Insurance Agent";

#[derive(Default)]
pub struct Insurance {
    pub open: bool,
    /// The mode switch was clicked once (it asks twice), and then confirmed: sent by `main`.
    confirm: bool,
    pub switch: bool,
}

/// The agent's skin index, for warming the atlas.
pub fn skin(content: &Content) -> Option<usize> {
    content.skins.iter().position(|s| s.id == SKIN)
}

/// Where the agent stands, in tiles.
pub fn place(g: &Game) -> (f32, f32) {
    let at = town::station_at(g.map.lobby(), town::INSURANCE);
    (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32)
}

/// Standing by the agent, alive.
pub fn near(g: &Game) -> bool {
    g.alive() && g.in_lobby() && g.pos.dist2(town::station_at(g.map.lobby(), town::INSURANCE)) <= sq(town::STATION_REACH)
}

/// Headless: the way to walk to the agent, or None once there.
pub fn visit(g: &Game) -> Option<u16> {
    if near(g) {
        return None;
    }
    let (x, y) = place(g);
    let me = g.me_at(1.0);
    Some(crate::game::angle_of(y - me.1, x - me.0))
}

impl Insurance {
    pub fn space(&mut self) {
        self.open = !self.open;
        self.confirm = false;
    }

    /// Esc closes it. True if it did.
    pub fn esc(&mut self) -> bool {
        self.confirm = false;
        std::mem::take(&mut self.open)
    }

    /// The prompt, or the window. Returns whether the mouse is over the window.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32) -> bool {
        if !near(g) {
            self.open = false;
            self.confirm = false;
            return false;
        }
        let (small, body) = (&art.small, &art.body);
        let vh = c.h as i32;
        if !self.open {
            let p = "Space   Speak to the Insurance Agent";
            let tw = body.width(p) + 28;
            let (x, y) = crate::chat::prompt_at(view_w, vh, tw, 36);
            c.panel(x, y, tw, 36, PANEL, ACCENT);
            c.text(body, x + 14, y + 6, p, FROST);
            return false;
        }
        let (w, h) = (420, 130);
        let (x, y) = ((view_w - w) / 2, (vh - h) / 2 - 30);
        let over = ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h;
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 120);
        c.fill(x, y, w, h, PANEL);
        c.outline(x, y, w, h, LINE);
        c.fill(x, y, w, 3, HAZE);
        c.text(body, x + 14, y + 12, "Character mode", FROST);
        if button(c, small, ev, x + w - 36, y + 10, 24, 22, "X", true) {
            self.esc();
            return over;
        }
        let note = if g.soft { "Softcore keeps worn gear through death." } else { "Permadeath loses worn and carried gear on death." };
        c.text(small, x + 14, y + 48, &clip_text(small, note, w - 28), SOFT);
        // A permadeath character may convert to softcore, once, for good (asked twice: it
        // cannot be undone). There is no way back.
        c.fill(x + 14, y + h - 48, w - 28, 1, LINE);
        c.text(small, x + 14, y + h - 34, if g.mode_swapped { "Softcore (converted)" } else if g.soft { "Softcore" } else { "Permadeath" }, FROST);
        if !g.soft {
            let label = if self.confirm { "Confirm: no way back" } else { "Convert to Softcore" };
            if button(c, small, ev, x + w - 14 - 220, y + h - 40, 220, 28, label, true) {
                if self.confirm {
                    self.switch = true;
                }
                self.confirm = !self.confirm;
            }
        }
        over
    }
}

/// The agent, standing on its pad in Pocket Dim, turned to face you.
pub fn draw_world(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, sx: i32, sy: i32) {
    let Some(skin) = skin(&g.content) else { return };
    let mid = art.atlas.body_mid(skin);
    c.disc(sx as f32, (sy + mid) as f32, 0.3 * v.tile, 0x000000, 60);
    let (px, py) = place(g);
    let (mx, my) = g.me_at(1.0);
    let face = crate::game::angle_of(my - py, mx - px);
    let top = art.atlas.draw(c, skin, IDLE, face.wrapping_sub(v.angle), At::Time(now), sx, sy + mid, &Look::PLAIN);
    art.tag(c, sx, sy + mid - top - art.tag.line - 2, NAME, 0xFFFFFF);
}
