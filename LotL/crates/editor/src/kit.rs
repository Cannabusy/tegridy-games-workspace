#![allow(dead_code)]
//! A small immediate-mode widget kit on the shared canvas: rows of label and control, drawn
//! and handled in the same call. Enough for an inspector: text, numbers, choices, toggles,
//! colours, buttons, tabs and lists.
//!
//! Widgets are told apart by an id made from their label and the current scope, so two
//! "Speed" rows in different sections do not share focus.

use lw_draw::gfx::{Canvas, Font};
use lw_draw::platform::{Events, KEY_BACK, KEY_ENTER, KEY_ESC, KEY_TAB};

pub const BG: u32 = 0x0B1016;
pub const PANEL: u32 = 0x111922;
pub const FIELD: u32 = 0x0A0F15;
pub const LINE: u32 = 0x243342;
pub const MUTE: u32 = 0x6F8496;
pub const SOFT: u32 = 0xA9BBCB;
pub const FROST: u32 = 0xE8F4FC;
pub const ACCENT: u32 = 0x5FD4FF;
pub const RESIN: u32 = 0xFFD24A;
pub const EMBER: u32 = 0xFF5A4A;
pub const LEAF: u32 = 0x7BE08A;

pub const ROW: i32 = 26;
const LABEL: i32 = 118;

/// What outlives a frame: which field is being typed into, an open list of choices, scroll
/// positions, and whether anything changed.
#[derive(Default)]
pub struct State {
    focus: Option<u64>,
    buf: String,
    popup: Option<Popup>,
    picked: Option<(u64, usize)>,
    scroll: std::collections::HashMap<u64, i32>,
    /// The focused field was drawn this frame. If it was not, it is gone, and so is the focus.
    focus_seen: bool,
    /// Something was edited this frame.
    pub changed: bool,
}

struct Popup {
    id: u64,
    x: i32,
    y: i32,
    w: i32,
    options: Vec<String>,
    scroll: i32,
    fresh: bool,
}

impl State {
    /// Is the keyboard going to a text field? Then it is not for the arena.
    pub fn typing(&self) -> bool {
        self.focus.is_some()
    }

    pub fn busy(&self) -> bool {
        self.popup.is_some()
    }
}

pub struct Ui<'a> {
    pub c: &'a mut Canvas,
    pub ev: &'a Events,
    pub font: &'a Font,
    pub st: &'a mut State,
    /// Where the next row goes, and how wide rows are.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    /// How wide the caption column is.
    pub label: i32,
    /// Text fields show stars instead of what is typed (a password).
    pub masked: bool,
    scope: u64,
}

fn hash(scope: u64, label: &str) -> u64 {
    label.bytes().fold(scope ^ 0xCBF2_9CE4_8422_2325, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3))
}

impl<'a> Ui<'a> {
    pub fn new(c: &'a mut Canvas, ev: &'a Events, font: &'a Font, st: &'a mut State) -> Ui<'a> {
        Ui { c, ev, font, st, x: 0, y: 0, w: 100, label: LABEL, masked: false, scope: 0 }
    }

    /// Start laying rows out in a column.
    pub fn column(&mut self, x: i32, y: i32, w: i32) {
        (self.x, self.y, self.w) = (x, y, w);
    }

    /// Tell widgets with the same labels apart: call with something unique to the section.
    pub fn scope(&mut self, n: u64) {
        self.scope = n.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn over(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        let (mx, my) = self.ev.mouse;
        self.st.popup.is_none() && mx >= x && mx < x + w && my >= y && my < y + h
    }

    fn clicked(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.ev.click && self.over(x, y, w, h)
    }

    fn row(&mut self) -> (i32, i32) {
        let at = (self.x, self.y);
        self.y += ROW;
        at
    }

    pub fn gap(&mut self, px: i32) {
        self.y += px;
    }

    pub fn heading(&mut self, text: &str) {
        self.y += 6;
        let (x, y) = self.row();
        self.c.text(self.font, x, y + 3, text, RESIN);
        self.c.fill(x + self.font.width(text) + 8, y + 12, self.w - self.font.width(text) - 8, 1, LINE);
    }

    pub fn note(&mut self, text: &str, color: u32) {
        let (x, y) = self.row();
        self.c.text(self.font, x, y + 3, text, color);
    }

    fn caption(&mut self, x: i32, y: i32, label: &str) {
        self.c.text(self.font, x, y + 4, label, SOFT);
    }

    fn boxed(&mut self, x: i32, y: i32, w: i32, hot: bool, focused: bool) {
        self.c.fill(x, y + 1, w, ROW - 3, FIELD);
        let edge = if focused { ACCENT } else if hot { MUTE } else { LINE };
        self.c.fill(x, y + ROW - 3, w, 1, edge);
    }

    /// A plain button, drawn where asked. True on the frame it is clicked.
    pub fn button_at(&mut self, x: i32, y: i32, w: i32, label: &str, lit: bool) -> bool {
        let hot = self.over(x, y, w, ROW - 2);
        self.c.fill(x, y, w, ROW - 2, if lit { 0x1B3A4C } else if hot { 0x1A2633 } else { PANEL });
        self.c.fill(x, y + ROW - 3, w, 1, if lit { ACCENT } else { LINE });
        self.c.text(self.font, x + (w - self.font.width(label)) / 2, y + 3, label, if lit || hot { FROST } else { SOFT });
        self.clicked(x, y, w, ROW - 2)
    }

    /// A row of buttons sharing the column's width. Returns which was clicked.
    pub fn buttons(&mut self, labels: &[&str]) -> Option<usize> {
        let (x, y) = self.row();
        let each = (self.w - 4 * (labels.len() as i32 - 1)) / labels.len().max(1) as i32;
        let mut hit = None;
        for (i, label) in labels.iter().enumerate() {
            if self.button_at(x + i as i32 * (each + 4), y, each, label, false) {
                hit = Some(i);
            }
        }
        hit
    }

    /// Tabs: one lit, click another to switch. `extra` adds a last button (such as "+") and
    /// returns true when that is clicked.
    pub fn tabs(&mut self, labels: &[String], current: &mut usize, extra: Option<&str>) -> bool {
        let (x, y) = self.row();
        let count = labels.len() + extra.is_some() as usize;
        let each = ((self.w - 3 * (count as i32 - 1)) / count.max(1) as i32).min(110);
        for (i, label) in labels.iter().enumerate() {
            if self.button_at(x + i as i32 * (each + 3), y, each, label, i == *current) {
                *current = i;
            }
        }
        extra.is_some_and(|label| self.button_at(x + labels.len() as i32 * (each + 3), y, each, label, false))
    }

    /// Edit a line of text in place. Returns true when it was changed (on Enter, Tab, or
    /// clicking away).
    fn edit(&mut self, id: u64, x: i32, y: i32, w: i32, shown: &str, keep: impl Fn(char) -> bool) -> Option<String> {
        let focused = self.st.focus == Some(id);
        let hot = self.over(x, y, w, ROW);
        self.boxed(x, y, w, hot, focused);
        let stars = |s: &str| "*".repeat(s.chars().count());
        if !focused {
            let show = if self.masked { stars(shown) } else { shown.to_string() };
            self.c.text(self.font, x + 6, y + 4, &show, FROST);
            if self.clicked(x, y, w, ROW) {
                self.st.focus = Some(id);
                self.st.buf = shown.to_string();
            }
            return None;
        }
        self.st.focus_seen = true;
        for &ch in self.ev.text.iter().filter(|c| keep(**c) && !c.is_control()) {
            if self.st.buf.len() < 60 {
                self.st.buf.push(ch);
            }
        }
        if self.ev.hit(KEY_BACK) {
            self.st.buf.pop();
        }
        let typed = if self.masked { stars(&self.st.buf) } else { self.st.buf.clone() };
        let tw = self.c.text(self.font, x + 6, y + 4, &typed, FROST);
        self.c.fill(x + 7 + tw, y + 5, 1, ROW - 11, ACCENT);
        let away = self.ev.click && !hot;
        if self.ev.hit(KEY_ESC) {
            self.st.focus = None;
            return None;
        }
        if self.ev.hit(KEY_ENTER) || self.ev.hit(KEY_TAB) || away {
            self.st.focus = None;
            return Some(std::mem::take(&mut self.st.buf));
        }
        None
    }

    /// A password: like `text`, shown as stars, and an empty value is allowed.
    pub fn secret(&mut self, label: &str, value: &mut String) -> bool {
        let id = hash(self.scope, label);
        let (x, y) = self.row();
        self.caption(x, y, label);
        self.masked = true;
        let got = self.edit(id, x + self.label, y, self.w - self.label, &value.clone(), |_| true);
        self.masked = false;
        match got {
            Some(new) if new != *value => {
                *value = new;
                true
            }
            _ => false,
        }
    }

    /// Is this field (by its label) being typed in?
    pub fn focused(&self, label: &str) -> bool {
        self.st.focus == Some(hash(self.scope, label))
    }

    pub fn text(&mut self, label: &str, value: &mut String) -> bool {
        let id = hash(self.scope, label);
        let (x, y) = self.row();
        self.caption(x, y, label);
        match self.edit(id, x + self.label, y, self.w - self.label, &value.clone(), |_| true) {
            Some(new) if new != *value && !new.trim().is_empty() => {
                *value = new.trim().to_string();
                self.st.changed = true;
                true
            }
            _ => false,
        }
    }

    /// A number with - and + beside it. Stored as an integer; `div` says how many of it make
    /// one of what is shown (10 for tenths). Type a value, click the buttons, or roll the
    /// wheel over it.
    pub fn number(&mut self, label: &str, value: &mut i64, range: (i64, i64), step: i64, div: i64, unit: &str) -> bool {
        let (x, y) = self.row();
        self.caption(x, y, label);
        let (fx, fw) = (x + self.label, self.w - self.label);
        self.number_at(label, fx, y, fw, value, range, step, div, unit)
    }

    /// The same control with no caption, drawn where asked (a table cell). `key` tells it
    /// apart from others.
    #[allow(clippy::too_many_arguments)]
    pub fn number_at(&mut self, key: &str, fx: i32, y: i32, fw: i32, value: &mut i64, range: (i64, i64), step: i64, div: i64, unit: &str) -> bool {
        let id = hash(self.scope, key);
        let show = |v: i64| if div == 1 { v.to_string() } else { format!("{:.*}", if div >= 100 { 2 } else { 1 }, v as f64 / div as f64) };
        let before = *value;
        if self.button_at(fx, y, 22, "-", false) {
            *value -= step;
        }
        if self.button_at(fx + fw - 22, y, 22, "+", false) {
            *value += step;
        }
        let (vx, vw) = (fx + 25, fw - 50);
        if self.over(fx, y, fw, ROW) && self.ev.wheel != 0 && self.st.focus != Some(id) {
            *value += self.ev.wheel as i64 * step;
        }
        if let Some(typed) = self.edit(id, vx, y, vw, &show(*value), |c| c.is_ascii_digit() || c == '.' || c == '-') {
            if let Ok(v) = typed.trim().parse::<f64>() {
                *value = (v * div as f64).round() as i64;
            }
        }
        if self.st.focus != Some(id) && !unit.is_empty() {
            self.c.text(self.font, vx + vw - self.font.width(unit) - 6, y + 4, unit, MUTE);
        }
        *value = (*value).clamp(range.0, range.1);
        self.st.changed |= *value != before;
        *value != before
    }

    pub fn toggle(&mut self, label: &str, value: &mut bool) -> bool {
        let (x, y) = self.row();
        self.caption(x, y, label);
        let fx = x + self.label;
        let hot = self.over(fx, y, 60, ROW);
        self.c.fill(fx, y + 4, 36, ROW - 9, if *value { 0x1F5A46 } else { FIELD });
        self.c.fill(fx + if *value { 20 } else { 2 }, y + 6, 14, ROW - 13, if *value { LEAF } else if hot { SOFT } else { MUTE });
        self.c.text(self.font, fx + 44, y + 4, if *value { "yes" } else { "no" }, SOFT);
        if self.clicked(fx, y, 80, ROW) {
            *value = !*value;
            self.st.changed = true;
            return true;
        }
        false
    }

    /// One of a list, by name. A click opens the list; the wheel steps through it.
    pub fn choice(&mut self, label: &str, value: &mut usize, options: &[&str]) -> bool {
        let id = hash(self.scope, label);
        let (x, y) = self.row();
        self.caption(x, y, label);
        let (fx, fw) = (x + self.label, self.w - self.label);
        let hot = self.over(fx, y, fw, ROW);
        self.boxed(fx, y, fw, hot, false);
        let before = *value;
        let name = options.get(*value).copied().unwrap_or("(none)");
        self.c.text(self.font, fx + 6, y + 4, name, FROST);
        self.c.text(self.font, fx + fw - 14, y + 4, "v", MUTE);
        if hot && self.ev.wheel != 0 && !options.is_empty() {
            *value = (*value as i64 - self.ev.wheel as i64).clamp(0, options.len() as i64 - 1) as usize;
        }
        if self.clicked(fx, y, fw, ROW) && !options.is_empty() {
            let shown = options.len().min(16) as i32;
            let top = if y + ROW + shown * 22 + 4 > self.c.h as i32 { (y - shown * 22 - 4).max(0) } else { y + ROW };
            self.st.popup = Some(Popup { id, x: fx, y: top, w: fw.max(180), options: options.iter().map(|s| s.to_string()).collect(), scroll: (*value as i32 - 8).max(0), fresh: true });
        }
        if let Some((pid, pick)) = self.st.picked {
            if pid == id {
                *value = pick.min(options.len().saturating_sub(1));
                self.st.picked = None;
            }
        }
        self.st.changed |= *value != before;
        *value != before
    }

    /// A colour as `#RRGGBB`, with a swatch.
    pub fn color(&mut self, label: &str, value: &mut u32) -> bool {
        let id = hash(self.scope, label);
        let (x, y) = self.row();
        self.caption(x, y, label);
        let fx = x + self.label;
        self.c.fill(fx, y + 2, 26, ROW - 6, *value & 0xFFFFFF);
        self.c.fill(fx, y + ROW - 4, 26, 1, LINE);
        let typed = self.edit(id, fx + 30, y, self.w - self.label - 30, &format!("#{:06X}", *value & 0xFFFFFF), |c| c.is_ascii_hexdigit() || c == '#');
        if let Some(v) = typed.and_then(|t| u32::from_str_radix(t.trim().trim_start_matches('#'), 16).ok()).filter(|v| *v <= 0xFFFFFF && *v != *value) {
            *value = v;
            self.st.changed = true;
            return true;
        }
        false
    }

    /// A list to pick from, `rows` tall, scrolled with the wheel. `marks` colours a dot
    /// beside entries (for "this one has a problem" or "this one is a boss").
    pub fn list(&mut self, key: &str, items: &[String], marks: &[u32], current: &mut usize, rows: i32) -> bool {
        let id = hash(self.scope, key);
        let (x, y, w) = (self.x, self.y, self.w);
        let h = rows * 24;
        self.c.fill(x, y, w, h, FIELD);
        let max_scroll = (items.len() as i32 - rows).max(0);
        let mut scroll = self.st.scroll.get(&id).copied().unwrap_or(0).clamp(0, max_scroll);
        if self.over(x, y, w, h) {
            scroll = (scroll - self.ev.wheel * 2).clamp(0, max_scroll);
        }
        let before = *current;
        for (row, (i, item)) in items.iter().enumerate().skip(scroll as usize).take(rows as usize).enumerate() {
            let ry = y + row as i32 * 24;
            let hot = self.over(x, y + row as i32 * 24, w, 24);
            if i == *current {
                self.c.fill(x, ry, w, 24, 0x17303F);
                self.c.fill(x, ry, 3, 24, ACCENT);
            } else if hot {
                self.c.fill(x, ry, w, 24, 0x121C26);
            }
            if let Some(&mark) = marks.get(i).filter(|m| **m != 0) {
                self.c.fill(x + w - 14, ry + 9, 6, 6, mark & 0xFFFFFF);
            }
            self.c.text(self.font, x + 10, ry + 3, item, if i == *current { FROST } else { SOFT });
            if self.clicked(x, ry, w, 24) {
                *current = i;
            }
        }
        if max_scroll > 0 {
            let bar = (h * rows / items.len() as i32).max(12);
            self.c.fill(x + w - 3, y + (h - bar) * scroll / max_scroll, 3, bar, LINE);
        }
        self.st.scroll.insert(id, scroll);
        self.y += h + 4;
        *current != before
    }

    /// Draw whatever sits on top of everything (an open list of choices) and settle clicks.
    /// Call once, last.
    pub fn finish(self) {
        if let Some(mut p) = self.st.popup.take() {
            let shown = p.options.len().min(16) as i32;
            let (h, max_scroll) = (shown * 22 + 4, (p.options.len() as i32 - shown).max(0));
            let (mx, my) = self.ev.mouse;
            let inside = mx >= p.x && mx < p.x + p.w && my >= p.y && my < p.y + h;
            if inside {
                p.scroll = (p.scroll - self.ev.wheel * 2).clamp(0, max_scroll);
            }
            p.scroll = p.scroll.clamp(0, max_scroll);
            self.c.fill(p.x - 1, p.y - 1, p.w + 2, h + 2, ACCENT);
            self.c.fill(p.x, p.y, p.w, h, 0x0E151D);
            let mut keep = true;
            for row in 0..shown {
                let i = (p.scroll + row) as usize;
                let ry = p.y + 2 + row * 22;
                let hot = inside && my >= ry && my < ry + 22;
                if hot {
                    self.c.fill(p.x, ry, p.w, 22, 0x17303F);
                }
                self.c.text(self.font, p.x + 8, ry + 2, &p.options[i], if hot { FROST } else { SOFT });
                if hot && self.ev.click && !p.fresh {
                    self.st.picked = Some((p.id, i));
                    keep = false;
                }
            }
            if (self.ev.click && !inside && !p.fresh) || self.ev.hit(KEY_ESC) {
                keep = false;
            }
            p.fresh = false;
            if keep {
                self.st.popup = Some(p);
            }
        }
        if !std::mem::take(&mut self.st.focus_seen) {
            self.st.focus = None;
        }
    }
}
