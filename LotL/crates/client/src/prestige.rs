//! The Ascendant in Pocket Dim: a character at the highest level stands by her, presses Space,
//! picks one stat and starts again at level 1 with that stat raised for good. The rules are
//! the server's (`Command::Prestige`, `class::PRESTIGE_*`); this draws her and her window.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, clip_text, ACCENT, FROST, HAZE, LINE, MUTE, PANEL, RESIN, SOFT};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::class::{prestige_bonus, prestiges, MAX_LEVEL, PRESTIGE_GAIN, PRESTIGE_MAX, STAT_COUNT};
use lw_shared::content::{Content, IDLE};
use lw_shared::fx::{sq, ONE};
use lw_shared::town;

/// The skin she wears.
const SKIN: &str = "class-wizard";
const NAME: &str = "The Ascendant";
const GOLD: u32 = 0xFFD36A;
const FULL: [&str; STAT_COUNT] = ["Health", "Magic", "Attack", "Defense", "Speed", "Dexterity", "Vitality", "Wisdom"];

#[derive(Default)]
pub struct Prestige {
    pub open: bool,
    /// The stat picked, waiting for the confirm button.
    pick: Option<usize>,
}

/// The skin index of the Ascendant, for warming the atlas.
pub fn skin(content: &Content) -> Option<usize> {
    content.skins.iter().position(|s| s.id == SKIN)
}

/// Where she stands, in tiles.
pub fn place(g: &Game) -> (f32, f32) {
    let at = town::station_at(g.map.lobby(), town::PRESTIGE);
    (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32)
}

/// Standing by her, alive.
pub fn near(g: &Game) -> bool {
    g.alive() && g.in_lobby() && g.pos.dist2(town::station_at(g.map.lobby(), town::PRESTIGE)) <= sq(town::STATION_REACH)
}

/// Headless: the way to walk to her, or None once there.
pub fn visit(g: &Game) -> Option<u16> {
    if near(g) {
        return None;
    }
    let (x, y) = place(g);
    let me = g.me_at(1.0);
    Some(crate::game::angle_of(y - me.1, x - me.0))
}

impl Prestige {
    pub fn space(&mut self) {
        self.open = !self.open;
        self.pick = None;
    }

    /// Esc closes it. True if it did.
    pub fn esc(&mut self) -> bool {
        self.pick = None;
        std::mem::take(&mut self.open)
    }

    /// The prompt, or the window. Returns the stat to prestige into, once confirmed, and
    /// whether the mouse is over the window.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32) -> (Option<u8>, bool) {
        if !near(g) {
            self.open = false;
            self.pick = None;
            return (None, false);
        }
        let (small, body) = (&art.small, &art.body);
        let vh = c.h as i32;
        if !self.open {
            let p = "Space   Speak to the Ascendant";
            let tw = body.width(p) + 28;
            c.panel((view_w - tw) / 2, vh - 96, tw, 36, PANEL, ACCENT);
            c.text(body, (view_w - tw) / 2 + 14, vh - 90, p, FROST);
            return (None, false);
        }
        let done = prestiges(&g.prestige);
        let level = g.me.level as u16;
        let ready = level >= MAX_LEVEL && done < PRESTIGE_MAX;
        let (w, h) = (460, 346);
        let (x, y) = ((view_w - w) / 2, (vh - h) / 2 - 30);
        let over = ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h;
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 120);
        c.fill(x, y, w, h, PANEL);
        c.outline(x, y, w, h, LINE);
        c.fill(x, y, w, 3, GOLD);
        c.text(body, x + 14, y + 12, "Prestige", FROST);
        let count = format!("{done} / {PRESTIGE_MAX}");
        c.text(small, x + w - 48 - small.width(&count), y + 16, &count, RESIN);
        if button(c, small, ev, x + w - 36, y + 10, 24, 22, "X", true) {
            self.esc();
        }
        // What it does, in a few lines.
        let mut ly = y + 44;
        for line in [
            format!("At level {MAX_LEVEL}, start this character again at level 1"),
            "and raise one stat for good. It stays with this character".to_string(),
            "only, and is lost if it dies where death is permanent.".to_string(),
        ] {
            c.text(small, x + 14, ly, &clip_text(small, &line, w - 28), SOFT);
            ly += 18;
        }
        // The eight stats, two columns: what a pick adds and what is already added.
        let bonus = prestige_bonus(&g.prestige);
        let (bw, bh) = ((w - 38) / 2, 34);
        let top = ly + 10;
        for k in 0..STAT_COUNT {
            let (bx, by) = (x + 14 + (k as i32 % 2) * (bw + 10), top + (k as i32 / 2) * (bh + 8));
            let picked = self.pick == Some(k);
            let hot = ready && ev.mouse.0 >= bx && ev.mouse.0 < bx + bw && ev.mouse.1 >= by && ev.mouse.1 < by + bh;
            c.fill(bx, by, bw, bh, if picked { 0x2A2410 } else if hot { 0x14222E } else { 0x0C1620 });
            c.outline(bx, by, bw, bh, if picked { GOLD } else if hot { ACCENT } else { LINE });
            c.text(small, bx + 10, by + 3, FULL[k], if ready { FROST } else { MUTE });
            c.text(small, bx + 10, by + 17, &format!("+{} a pick", PRESTIGE_GAIN[k]), MUTE);
            if bonus[k] > 0 {
                let have = format!("+{}", bonus[k]);
                c.text(body, bx + bw - 10 - body.width(&have), by + 7, &have, HAZE);
            }
            if hot && ev.click {
                self.pick = Some(k);
            }
        }
        let foot = top + 4 * (bh + 8) + 6;
        let note = if done >= PRESTIGE_MAX {
            "This character has prestiged as often as it can.".to_string()
        } else if level < MAX_LEVEL {
            format!("Reach level {MAX_LEVEL} first (now level {level}).")
        } else if let Some(k) = self.pick {
            format!("Back to level 1, with {} +{} for good.", FULL[k], PRESTIGE_GAIN[k])
        } else {
            "Pick the stat to raise.".to_string()
        };
        c.text(small, x + 14, foot, &clip_text(small, &note, w - 28), if ready && self.pick.is_some() { RESIN } else { MUTE });
        let mut req = None;
        if button(c, small, ev, x + 14, y + h - 40, w - 28, 28, "Prestige", ready && self.pick.is_some()) {
            req = self.pick.take().map(|k| k as u8);
            self.open = false;
        }
        (req, over)
    }
}

/// The Ascendant: she stands on her pad in Pocket Dim, turned to face you, in a slow ring of
/// golden light.
pub fn draw_world(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, sx: i32, sy: i32) {
    let Some(skin) = skin(&g.content) else { return };
    let mid = art.atlas.body_mid(skin);
    let (fx, fy) = (sx as f32, (sy + mid) as f32);
    let pulse = 0.5 + 0.5 * (now * 1.3).sin() as f32;
    c.disc(fx, fy, 0.8 * v.tile, GOLD, (45.0 + 40.0 * pulse) as u32);
    c.disc(fx, fy, 0.5 * v.tile, 0xFFF2C0, (55.0 + 45.0 * pulse) as u32);
    c.disc(fx, fy, 0.3 * v.tile, 0x000000, 60);
    // Motes rising around her.
    for k in 0..6 {
        let t = ((now * 0.45 + k as f64 / 6.0) % 1.0) as f32;
        let a = k as f32 * 1.047 + now as f32 * 0.6;
        let (mx, my) = (fx + a.cos() * 0.55 * v.tile, fy - t * 1.6 * v.tile + a.sin() * 0.12 * v.tile);
        c.disc(mx, my, (0.06 * v.tile).max(1.5), GOLD, ((1.0 - t) * 220.0) as u32);
    }
    let (px, py) = place(g);
    let (mx, my) = g.me_at(1.0);
    let face = crate::game::angle_of(my - py, mx - px);
    let top = art.atlas.draw(c, skin, IDLE, face.wrapping_sub(v.angle), At::Time(now), sx, sy + mid, &Look::PLAIN);
    art.tag(c, sx, sy + mid - top - art.tag.line - 2, NAME, 0xFFFFFF);
}
