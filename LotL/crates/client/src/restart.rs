//! The top of the view's announcements (Austin, 2026-12-13: one short line, never over other
//! UI, never in chat):
//!
//! - A server announcement (`chat::KIND_ANNOUNCE`: an admin's, or the release's "Server restart
//!   in 10 min" heads-up) slides down, stands a few seconds, and slides away.
//! - The restart countdown (`lw_protocol::restart`) slides down while the server counts down
//!   to a restart. With a boss bar or event banner up it shows for a few seconds, steps aside,
//!   and comes back for the last ten seconds.
//!
//! While either is down, the boss bar and the event banner are hidden (`taken`), so nothing up
//! there overlaps. When the connection then drops after a countdown, the game goes back to the
//! login screen and says the server was updated.

use crate::assets::Art;
use crate::game::Game;
use crate::ui::{HAZE, LINE, PANEL, RESIN};
use lw_draw::gfx::Canvas;

/// How long a banner takes to slide in or out, in seconds.
const SLIDE_SECS: f64 = 0.45;
/// How long an announcement stands, slides included.
const ANNOUNCE_SECS: f64 = 6.0;
/// How long the countdown shows before stepping aside for a boss bar or banner.
const HOLD_SECS: f64 = 6.0;
/// The countdown comes back over everything for its last this many seconds.
const LAST_SECS: f64 = 10.0;

/// What the game knows of a coming restart, and the announcements waiting to be shown.
#[derive(Default)]
pub struct Restart {
    /// When the restart happens, on the game's clock (None: no warning standing).
    pub at: Option<f64>,
    /// When the countdown began sliding in, or out.
    since: f64,
    /// Set once a warning has been given this session: a drop after it was the restart.
    pub warned: bool,
    /// Announcements, oldest first, each with when it began showing (None: still waiting).
    queue: Vec<(String, Option<f64>)>,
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

    /// A server announcement to show across the top (after any already waiting).
    pub fn announce(&mut self, text: String, arrival: f64) {
        if self.queue.len() < 4 && !self.queue.iter().any(|(t, _)| *t == text) {
            let start = self.queue.is_empty().then_some(arrival);
            self.queue.push((text, start));
        }
    }

    /// Drop the announcement that has had its time and start the next.
    fn step(&mut self, now: f64) {
        while self.queue.first().is_some_and(|(_, t0)| t0.is_some_and(|t0| now - t0 >= ANNOUNCE_SECS)) {
            self.queue.remove(0);
        }
        if let Some((_, t0)) = self.queue.first_mut() {
            t0.get_or_insert(now);
        }
    }

    /// The announcement showing now and how far down it is (0..1).
    fn current(&self, now: f64) -> Option<(&str, f64)> {
        let (text, t0) = self.queue.first()?;
        let e = now - (*t0)?;
        (e < ANNOUNCE_SECS).then(|| (text.as_str(), slide(e.min(ANNOUNCE_SECS - e))))
    }

    /// How far down the countdown is (0..1). `others`: a boss bar or event banner wants the top.
    fn countdown(&self, now: f64, others: bool) -> f64 {
        let t = slide(now - self.since);
        let Some(at) = self.at else { return 1.0 - t };
        if !others {
            return t;
        }
        let held = slide(self.since + HOLD_SECS - now).min(t);
        let last = slide(LAST_SECS + SLIDE_SECS - (at - now));
        held.max(last)
    }
}

/// 0 at `e` = 0, 1 once `e` reaches `SLIDE_SECS`, eased so it settles softly.
fn slide(e: f64) -> f64 {
    let s = (e / SLIDE_SECS).clamp(0.0, 1.0);
    1.0 - (1.0 - s).powi(3)
}

/// True when a boss bar or the event banner would be drawn at the top.
fn others(g: &Game) -> bool {
    g.boss_bar().is_some() || crate::missions::banner_wanted(g)
}

/// True while an announcement or the countdown has the top of the view: the boss bar and the
/// event banner stay hidden until it has gone.
pub fn taken(g: &Game, now: f64) -> bool {
    g.restart.current(now).is_some() || g.restart.countdown(now, others(g)) > 0.0
}

/// Draw whichever has the top over the middle of the game view (`view_w` wide).
pub fn draw(c: &mut Canvas, art: &Art, g: &mut Game, view_w: i32, now: f64) {
    g.restart.step(now);
    if let Some((text, shown)) = g.restart.current(now) {
        banner(c, art, view_w, text, HAZE, shown, None);
        return;
    }
    let o = others(g);
    let r = &g.restart;
    let shown = r.countdown(now, o);
    if shown <= 0.0 {
        return;
    }
    let left = r.at.map_or(0.0, |at| (at - now).max(0.0)).ceil() as u64;
    let title = if r.at.is_some() && left == 0 { "Server restarting now".to_string() } else { format!("Server restart in {}:{:02}", left / 60, left % 60) };
    let urgent = r.at.is_some() && left <= 10 && (now * 2.0) as i64 % 2 == 0;
    // A thin accent along the bottom edge that runs down with the time left (full at a minute).
    let frac = r.at.map_or(0.0, |_| (left as f32 / 60.0).min(1.0));
    banner(c, art, view_w, &title, if urgent { RESIN } else { HAZE }, shown, Some(frac));
}

/// One slim line in a box at the top middle, `shown` (0..1) of the way down.
fn banner(c: &mut Canvas, art: &Art, view_w: i32, text: &str, color: u32, shown: f64, frac: Option<f32>) {
    if shown <= 0.0 {
        return;
    }
    let font = &art.body;
    let rows = crate::chat::wrap(font, "", text, (view_w - 80).max(200));
    let tw = rows.iter().map(|r| font.width(r)).max().unwrap_or(0);
    let w = tw + 40;
    let h = rows.len() as i32 * font.line + 14;
    let x = (view_w - w) / 2;
    let y = 8 - ((h + 12) as f64 * (1.0 - shown)) as i32;
    c.shade(x, y, w, h, PANEL, 225);
    c.outline(x, y, w, h, LINE);
    if let Some(frac) = frac {
        c.fill(x + 1, y + h - 3, ((w - 2) as f32 * frac) as i32, 2, HAZE);
    }
    for (i, r) in rows.iter().enumerate() {
        c.text(font, x + (w - font.width(r)) / 2, y + 6 + i as i32 * font.line, r, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn announcement_shows_once_then_goes() {
        let mut r = Restart::default();
        r.announce("Server restart in 10 min".into(), 100.0);
        r.announce("Server restart in 10 min".into(), 100.5);
        r.step(103.0);
        assert!(r.current(103.0).is_some_and(|(_, s)| s == 1.0));
        r.step(100.0 + ANNOUNCE_SECS + 0.1);
        assert!(r.current(100.0 + ANNOUNCE_SECS + 0.1).is_none());
    }

    #[test]
    fn countdown_steps_aside_for_a_boss_and_comes_back() {
        let mut r = Restart::default();
        r.on_message(&lw_protocol::restart::encode(60), 1000.0);
        // Alone at the top: stands the whole time.
        assert_eq!(r.countdown(1030.0, false), 1.0);
        // With a boss bar: shows first, steps aside, back for the last ten seconds.
        assert_eq!(r.countdown(1003.0, true), 1.0);
        assert_eq!(r.countdown(1030.0, true), 0.0);
        assert_eq!(r.countdown(1055.0, true), 1.0);
    }
}
