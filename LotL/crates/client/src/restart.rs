//! The restart warning: a slim banner that slides down from the top of the view while the
//! server counts down to a restart (see `lw_protocol::restart`), then slides away if it is
//! called off. When the connection then drops, the game goes back to the login screen and says
//! the server was updated.

use crate::assets::Art;
use crate::game::Game;
use crate::ui::{HAZE, LINE, PANEL, RESIN, SOFT};
use lw_draw::gfx::Canvas;

/// How long the banner takes to slide in or out, in seconds.
const SLIDE_SECS: f64 = 0.45;

/// What the game knows of a coming restart.
#[derive(Default)]
pub struct Restart {
    /// When the restart happens, on the game's clock (None: no warning standing).
    pub at: Option<f64>,
    /// When the banner began sliding in, or out.
    since: f64,
    /// Set once a warning has been given this session: a drop after it was the restart.
    pub warned: bool,
}

impl Restart {
    pub fn on_message(&mut self, b: &[u8], arrival: f64) {
        let Some(secs) = lw_protocol::restart::decode(b) else { return };
        if secs == 0 {
            if self.at.take().is_some() {
                self.since = arrival;
            }
            self.warned = false;
            return;
        }
        if self.at.is_none() {
            self.since = arrival;
        }
        self.at = Some(arrival + secs as f64);
        self.warned = true;
    }
}

/// Draw the banner over the top middle of the game view (`view_w` wide).
pub fn draw(c: &mut Canvas, art: &Art, g: &Game, view_w: i32, now: f64) {
    let r = &g.restart;
    // 0 hidden .. 1 fully down; eased so it settles softly.
    let t = ((now - r.since) / SLIDE_SECS).clamp(0.0, 1.0);
    let shown = if r.at.is_some() { t } else { 1.0 - t };
    if shown <= 0.0 {
        return;
    }
    let ease = 1.0 - (1.0 - shown).powi(3);
    let left = r.at.map_or(0.0, |at| (at - now).max(0.0)).ceil() as u64;
    let title = if r.at.is_some() && left == 0 { "Server restarting now...".to_string() } else { format!("Server restarting for an update in {}:{:02}", left / 60, left % 60) };
    let sub = "Your progress is saved. Reopen the LotL Launcher afterwards to update.";
    let (tw, sw) = (art.body.width(&title), art.small.width(sub));
    let w = tw.max(sw) + 40;
    let h = art.body.line + art.small.line + 18;
    let x = (view_w - w) / 2;
    let y = 8 - ((h + 12) as f64 * (1.0 - ease)) as i32;
    c.shade(x, y, w, h, PANEL, 225);
    c.outline(x, y, w, h, LINE);
    // A thin accent along the bottom edge that runs down with the time left (full at a minute).
    let frac = r.at.map_or(0.0, |_| (left as f32 / 60.0).min(1.0));
    c.fill(x + 1, y + h - 3, ((w - 2) as f32 * frac) as i32, 2, HAZE);
    let urgent = r.at.is_some() && left <= 10 && (now * 2.0) as i64 % 2 == 0;
    c.text(&art.body, x + (w - tw) / 2, y + 6, &title, if urgent { RESIN } else { HAZE });
    c.text(&art.small, x + (w - sw) / 2, y + 8 + art.body.line, sub, SOFT);
}
