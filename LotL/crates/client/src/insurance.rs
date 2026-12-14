//! The Insurance Agent in Pocket Dim (Austin 2026-12-13): walk up, press Space, pick worn or
//! pack items and insure them for `town::INSURANCE_PCT` of their stock value. Insured items
//! are kept through the next death (then the cover is used up). The rules are the server's
//! (`Command::Insure`); this draws the agent and the window.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, clip_text, ACCENT, EMBER, FROST, HAZE, LINE, MUTE, PANEL, RESIN, SOFT};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::content::{Content, IDLE};
use lw_shared::fx::{sq, ONE};
use lw_shared::item::{self, AT_PACK, EQUIP_SLOTS, PACK_SLOTS};
use lw_shared::town;

const SKIN: &str = "iron-warden";
pub const NAME: &str = "Insurance Agent";
const SLOTS: usize = EQUIP_SLOTS + PACK_SLOTS;

#[derive(Default)]
pub struct Insurance {
    pub open: bool,
    /// Slots picked (worn 0..4, then pack), waiting for the Insure button.
    pick: [bool; SLOTS],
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

fn held(g: &Game, k: usize) -> u64 {
    if k < EQUIP_SLOTS { g.equip[k] } else { g.pack[k - EQUIP_SLOTS] }
}

impl Insurance {
    pub fn space(&mut self) {
        self.open = !self.open;
        self.pick = [false; SLOTS];
    }

    /// Esc closes it. True if it did.
    pub fn esc(&mut self) -> bool {
        self.pick = [false; SLOTS];
        std::mem::take(&mut self.open)
    }

    /// Headless: pick every insurable item that is not insured yet.
    pub fn pick_all(&mut self, g: &Game) {
        let done = g.insured_slots();
        for k in 0..SLOTS {
            self.pick[k] = !done[k] && town::insurable(held(g, k));
        }
    }

    /// The prompt, or the window. Returns the slot addresses to insure, once confirmed, the
    /// item under the mouse (for its tooltip), and whether the mouse is over the window.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32) -> (Vec<u8>, Option<u64>, bool) {
        if !near(g) {
            self.open = false;
            self.pick = [false; SLOTS];
            return (Vec::new(), None, false);
        }
        let (small, body) = (&art.small, &art.body);
        let vh = c.h as i32;
        if !self.open {
            let p = "Space   Speak to the Insurance Agent";
            let tw = body.width(p) + 28;
            let (x, y) = crate::chat::prompt_at(view_w, vh, tw, 36);
            c.panel(x, y, tw, 36, PANEL, ACCENT);
            c.text(body, x + 14, y + 6, p, FROST);
            return (Vec::new(), None, false);
        }
        let done = g.insured_slots();
        // An item that moved or changed is no longer what was picked.
        for k in 0..SLOTS {
            self.pick[k] &= !done[k] && town::insurable(held(g, k));
        }
        let (cell, gap, cols) = (44, 6, 8);
        let w = cols * (cell + gap) - gap + 28;
        let h = 44 + (cell + 20) + 3 * (cell + gap) + 96 + 40;
        let (x, y) = ((view_w - w) / 2, (vh - h) / 2 - 30);
        let over = ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h;
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 120);
        c.fill(x, y, w, h, PANEL);
        c.outline(x, y, w, h, LINE);
        c.fill(x, y, w, 3, HAZE);
        c.text(body, x + 14, y + 12, "Insurance", FROST);
        if button(c, small, ev, x + w - 36, y + 10, 24, 22, "X", true) {
            self.esc();
            return (Vec::new(), None, over);
        }
        // Worn on the first row, the pack below, eight to a row.
        let spot = |k: usize| -> (i32, i32) {
            if k < EQUIP_SLOTS {
                (x + 14 + k as i32 * (cell + gap), y + 44)
            } else {
                let p = (k - EQUIP_SLOTS) as i32;
                (x + 14 + (p % cols) * (cell + gap), y + 44 + cell + 20 + (p / cols) * (cell + gap))
            }
        };
        c.text(small, x + 14 + 4 * (cell + gap) + 6, y + 58, "Worn", MUTE);
        let mut hover = None;
        for k in 0..SLOTS {
            let (sx, sy) = spot(k);
            let g0 = held(g, k);
            let ok = town::insurable(g0) && !done[k];
            let hot = ev.mouse.0 >= sx && ev.mouse.0 < sx + cell && ev.mouse.1 >= sy && ev.mouse.1 < sy + cell;
            crate::skin::slot(c, sx, sy, cell, cell, hot && ok);
            if let Some(s) = art.icon(g0) {
                c.blit_scaled(s, sx + cell / 2, sy + cell / 2, (cell - 8) as f32 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
                if !ok && !done[k] {
                    c.shade(sx + 1, sy + 1, cell - 2, cell - 2, 0x000000, 150);
                }
            }
            if done[k] {
                c.outline(sx, sy, cell, cell, HAZE);
                c.outline(sx + 1, sy + 1, cell - 2, cell - 2, HAZE);
            } else if self.pick[k] {
                c.outline(sx, sy, cell, cell, RESIN);
                c.outline(sx + 1, sy + 1, cell - 2, cell - 2, RESIN);
            }
            if hot && g0 != 0 {
                hover = Some(g0);
            }
            if hot && ok && ev.click {
                self.pick[k] = !self.pick[k];
            }
        }
        // The bill.
        let foot = y + h - 122;
        let total: i64 = (0..SLOTS).filter(|&k| self.pick[k]).filter_map(|k| town::insurance_cost(held(g, k), &g.content.dungeons)).sum();
        let purse = g.trade.as_ref().map_or(0, |t| t.bank as i64) + g.pack.iter().filter_map(|&p| item::coins_of(p)).sum::<i64>();
        let n = self.pick.iter().filter(|&&p| p).count();
        let covered = done.iter().filter(|&&d| d).count();
        c.text(small, x + 14, foot, &clip_text(small, &format!("{covered} insured. Kept on your next death."), w - 28), SOFT);
        let price = format!("Cost {}", item::short_gold(total));
        c.text(small, x + w - 14 - small.width(&price), foot, &price, if total > purse { EMBER } else { RESIN });
        let mut out = Vec::new();
        let label = if n == 0 { "Insure".to_string() } else { format!("Insure {n}") };
        if button(c, small, ev, x + 14, y + h - 86, w - 28, 30, &label, n > 0 && total <= purse) {
            out = (0..SLOTS).filter(|&k| self.pick[k]).map(|k| if k < EQUIP_SLOTS { k as u8 } else { AT_PACK + (k - EQUIP_SLOTS) as u8 }).collect();
            self.pick = [false; SLOTS];
        }
        // The character's mode. A permadeath character may convert to softcore, once, for
        // good (asked twice: it cannot be undone). There is no way back.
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
        (out, hover, over)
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
