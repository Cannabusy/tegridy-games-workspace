//! The Ascendant in Pocket Dim: a character at the highest level stands by her, presses Space,
//! picks one stat and starts again at level 1 with that stat raised for good. The rules are
//! the server's (`Command::Prestige`, `class::PRESTIGE_*`); this draws her and her window.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{clip_text, ACCENT, FROST, HAZE, LINE, MUTE, RESIN, SOFT};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::class::{prestige_bonus, prestiges, MAX_LEVEL, PRESTIGE_GAIN, PRESTIGE_MAX, STAT_COUNT};
use lw_shared::content::{Content, IDLE};
use lw_shared::fx::{sq, ONE};
use lw_shared::town;

/// The skin she wears.
const SKIN: &str = "seraph-knight";
const NAME: &str = "The Ascendant";
const GOLD: u32 = crate::ui::REWARD;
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
            crate::ui::space_prompt(c, art, ev, view_w, p);
            return (None, false);
        }
        let done = prestiges(&g.prestige);
        let level = g.me.level as u16;
        let ready = level >= MAX_LEVEL && done < PRESTIGE_MAX;
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let (bw, bh) = (206, 40);
        let (w, h) = (14 * 2 + 2 * bw + 10, TITLE_H + 52 + 4 * (bh + 8) + 56);
        let (x, y, w, h) = crate::ui::window_at(view_w, vh, w, h);
        let over = ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h;
        let closed = crate::ui::window(c, art, ev, x, y, w, h, "Prestige", GOLD);
        crate::ui::title_note(c, art, x, y, w, &format!("{done} / {PRESTIGE_MAX}"), RESIN);
        if closed {
            self.esc();
        }
        // What it does, short (Austin: no long text in the UI).
        let ly = y + TITLE_H + 6;
        c.text(small, x + crate::ui::PAD, ly, &clip_text(small, &format!("Restart at level 1 and raise one stat for good (from level {MAX_LEVEL})."), w - 2 * crate::ui::PAD), SOFT);
        c.text(small, x + crate::ui::PAD, ly + 18, &clip_text(small, "Lost if this character dies in permadeath.", w - 2 * crate::ui::PAD), MUTE);
        // The eight stats, two columns: what a pick adds and what is already added.
        let bonus = prestige_bonus(&g.prestige);
        let top = ly + 46;
        for k in 0..STAT_COUNT {
            let (bx, by) = (x + crate::ui::PAD + (k as i32 % 2) * (bw + 10), top + (k as i32 / 2) * (bh + 8));
            let picked = self.pick == Some(k);
            let hot = ready && ev.mouse.0 >= bx && ev.mouse.0 < bx + bw && ev.mouse.1 >= by && ev.mouse.1 < by + bh;
            c.fill(bx, by, bw, bh, if picked { 0x2A2410 } else if hot { 0x14222E } else { 0x0C1620 });
            c.outline(bx, by, bw, bh, if picked { GOLD } else if hot { ACCENT } else { LINE });
            if picked {
                c.fill(bx + 4, by + bh - 4, bw - 8, 2, GOLD);
            }
            c.text(small, bx + 10, by + 4, FULL[k], if ready { FROST } else { MUTE });
            c.text(small, bx + 10, by + 20, &format!("+{} a pick", PRESTIGE_GAIN[k]), MUTE);
            if bonus[k] > 0 {
                let have = format!("+{}", bonus[k]);
                c.text(body, bx + bw - 10 - body.width(&have), by + (bh - body.line) / 2, &have, HAZE);
            }
            if hot && ev.click {
                self.pick = Some(k);
            }
        }
        // Footer: why the action is off (or what it will do), and the action.
        let fy = y + h - 42;
        c.fill(x + 10, fy - 10, w - 20, 1, LINE);
        let note = if done >= PRESTIGE_MAX {
            "Prestiged as often as it can.".to_string()
        } else if level < MAX_LEVEL {
            format!("Reach level {MAX_LEVEL} first (now {level}).")
        } else if let Some(k) = self.pick {
            format!("Level 1, {} +{} for good.", FULL[k], PRESTIGE_GAIN[k])
        } else {
            "Pick the stat to raise.".to_string()
        };
        c.text(small, x + crate::ui::PAD, fy + (ACTION_H - small.line) / 2, &clip_text(small, &note, w - 2 * crate::ui::PAD - ACTION_W - 12), if ready && self.pick.is_some() { RESIN } else { MUTE });
        let mut req = None;
        if crate::ui::button_why(c, small, ev, x + w - crate::ui::PAD - ACTION_W, fy, ACTION_W, ACTION_H, "Prestige", (!(ready && self.pick.is_some())).then_some(note.as_str())) {
            req = self.pick.take().map(|k| k as u8);
            self.open = false;
        }
        (req, over)
    }
}

/// The Ascendant: a seraph knight standing on his spot in Pocket Dim, turned to face you.
/// No glow under him (Austin's ask), just a soft shadow like anyone else.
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
