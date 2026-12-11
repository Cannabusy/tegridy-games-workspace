//! Bug reports: a small bug button in the top-right corner of the view, and the window it
//! opens. A report is a short description; the server adds who and where, and limits how
//! often anyone may send one (see `lw_protocol::admin`). Its answer arrives as a chat notice.

use crate::assets::Art;
use crate::ui::{button, inside, ACCENT, FROST, LINE, MUTE, PANEL, SOFT};
use lw_draw::gfx::{Canvas, Font};
use lw_draw::platform::{Events, KEY_BACK, KEY_ENTER, KEY_ESC};
use lw_protocol::admin::{Report, REPORT_GAP_SECS, REPORT_MAX};

#[derive(Default)]
pub struct Reporter {
    pub open: bool,
    text: String,
    /// When the last report went (seconds since the game started).
    sent_at: Option<f64>,
}

/// Type into `s` (at most `max` bytes) from this frame's keys. True when Enter was pressed.
/// The game sees none of the keys.
pub fn type_into(ev: &mut Events, s: &mut String, max: usize) -> bool {
    for &ch in &ev.text {
        if !ch.is_control() && s.len() + ch.len_utf8() <= max {
            s.push(ch);
        }
    }
    if ev.hit(KEY_BACK) {
        s.pop();
    }
    let enter = ev.hit(KEY_ENTER);
    ev.keys = [false; 256];
    ev.pressed.retain(|&k| k == KEY_ESC);
    ev.text.clear();
    enter
}

/// `s` broken into lines no wider than `w`.
pub fn wrap(font: &Font, s: &str, w: i32) -> Vec<String> {
    let mut lines = vec![String::new()];
    for word in s.split(' ') {
        let last = lines.last_mut().unwrap();
        let joined = if last.is_empty() { word.to_string() } else { format!("{last} {word}") };
        if font.width(&joined) <= w || last.is_empty() {
            *last = joined;
        } else {
            lines.push(word.to_string());
        }
    }
    lines
}

impl Reporter {
    /// Seconds until another report may be sent (0: now).
    fn wait(&self, now: f64) -> u64 {
        self.sent_at.map_or(0, |t| (REPORT_GAP_SECS as f64 - (now - t)).max(0.0).ceil() as u64)
    }

    /// Open the window with `text` typed in (headless screenshots and tests).
    pub fn fill(&mut self, text: &str) {
        self.open = true;
        self.text = text.chars().take(REPORT_MAX).collect();
    }

    /// Esc closes the window. True if it did.
    pub fn esc(&mut self) -> bool {
        std::mem::take(&mut self.open)
    }

    /// While the window is open, the keyboard is its own (Esc still closes it).
    pub fn keys(&mut self, ev: &mut Events) -> bool {
        self.open && type_into(ev, &mut self.text, REPORT_MAX)
    }

    /// The button, and the window when open. Returns a report to send, and whether the mouse
    /// is over either (so a click there is not a shot). `enter`: Enter was pressed in the box.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, ev: &Events, view_w: i32, now: f64, enter: bool, stats: (f32, f32, f32)) -> (Option<Report>, bool) {
        let small = &art.small;
        // The button: small, see-through until the mouse is on it.
        let (bx, by, bs) = (view_w - 30, 8, 22);
        let hot = inside(ev, bx, by, bs, bs);
        if hot || self.open {
            c.panel(bx, by, bs, bs, PANEL, ACCENT);
        } else {
            c.shade(bx, by, bs, bs, 0x000000, 90);
        }
        bug(c, bx + bs / 2, by + bs / 2, if hot || self.open { FROST } else { MUTE });
        if hot {
            let tip = "Report a bug";
            let tw = small.width(tip) + 14;
            c.panel(bx + bs - tw, by + bs + 4, tw, 22, PANEL, LINE);
            c.text(small, bx + bs - tw + 7, by + bs + 6, tip, FROST);
            if ev.click {
                self.open = !self.open;
            }
        }
        if !self.open {
            return (None, hot);
        }

        let (w, h) = (440.min(view_w - 20), 230);
        let (x, y) = ((view_w - w) / 2, (c.h as i32 - h) / 2 - 40);
        let over = inside(ev, x, y, w, h) || hot;
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 120);
        c.fill(x, y, w, h, PANEL);
        c.outline(x, y, w, h, LINE);
        c.fill(x, y, w, 3, ACCENT);
        c.text(&art.body, x + 14, y + 12, "Report a bug", FROST);
        if button(c, small, ev, x + w - 36, y + 10, 24, 22, "X", true) {
            self.open = false;
            return (None, over);
        }
        c.text(small, x + 14, y + 42, "What went wrong, and what did you expect?", SOFT);
        c.text(small, x + 14, y + 60, "Where you are and your frame rate are added for you.", MUTE);
        // The box: the description, wrapped, with a caret.
        let (tx, ty, tw, th) = (x + 14, y + 84, w - 28, 80);
        crate::skin::slot(c, tx, ty, tw, th, true);
        let mut lines = wrap(small, &self.text, tw - 20);
        if (now * 2.0) as i64 % 2 == 0 {
            lines.last_mut().unwrap().push('|');
        }
        for (i, l) in lines.iter().rev().take(4).rev().enumerate() {
            c.text(small, tx + 8, ty + 6 + i as i32 * 17, l, FROST);
        }
        let count = format!("{}/{REPORT_MAX}", self.text.len());
        c.text(small, x + 14, y + h - 40, &count, MUTE);
        let wait = self.wait(now);
        let ready = wait == 0 && !lw_protocol::chat::clean(&self.text).is_empty();
        let label = if wait > 0 { format!("Wait {wait} s") } else { "Send".to_string() };
        let mut out = None;
        if button(c, small, ev, x + w - 120, y + h - 44, 106, 30, &label, ready) || (enter && ready) {
            out = Some(Report { fps: stats.0.round().clamp(0.0, 255.0) as u8, frame_ms: stats.1.round().clamp(0.0, 255.0) as u8, kbps: stats.2.round().clamp(0.0, 65535.0) as u16, text: std::mem::take(&mut self.text) });
            self.sent_at = Some(now);
            self.open = false;
        }
        (out, over)
    }
}

/// A little pixel bug, centred on `(x, y)`.
fn bug(c: &mut Canvas, x: i32, y: i32, col: u32) {
    // Body and head.
    c.fill(x - 3, y - 2, 6, 8, col);
    c.fill(x - 2, y - 6, 4, 3, col);
    c.fill(x, y - 1, 1, 6, PANEL);
    // Legs and feelers.
    for (dx, dy) in [(-6, -1), (-6, 2), (-6, 5), (4, -1), (4, 2), (4, 5)] {
        c.fill(x + dx, y + dy, 2, 1, col);
    }
    c.fill(x - 4, y - 8, 1, 2, col);
    c.fill(x + 3, y - 8, 1, 2, col);
}
