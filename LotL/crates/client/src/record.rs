//! The Record window (Esc menu): the account's permanent record, which outlives every
//! character: the collection log, bosses slain and dungeons cleared, and class mastery.
//!
//! The record is the server's (`lw_shared::legacy`); the window asks for it when it opens
//! and again every few seconds while it stays open (`ACT_RECORD`, answered by `S_LEGACY`).

use crate::assets::Art;
use crate::game::Game;
use crate::missions::{bar, frame};
use crate::ui::{button, clip_text, inside, FROST, HAZE, LINE, MUTE, PANEL_2, SOFT};
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::class;
use lw_shared::item;
use lw_shared::legacy::{mastery_rank, MASTERY_RANKS};

const GOLD: u32 = 0xFFD36A;
const TABS: [&str; 5] = ["Collection", "Bosses", "Mastery", "Made", "Feats"];
/// Feats to a page.
const FEATS: usize = 9;
/// Seconds between askings while the window is open.
const ASK_EVERY: f64 = 4.0;
const COLS: usize = 12;
const ROWS: usize = 7;
const LINES: usize = 14;

#[derive(Default)]
pub struct Window {
    pub open: bool,
    tab: usize,
    page: usize,
    asked: Option<f64>,
    /// How many designs there are, counted once.
    designs: usize,
    /// The Feats tab asked to wear this title (`feat::title`'s number; 0 none): sent once.
    pub wear: Option<u8>,
}

impl Window {
    /// Whether to ask the server for the record now.
    pub fn wants(&mut self, now: f64) -> bool {
        if !self.open {
            self.asked = None;
            return false;
        }
        if self.asked.is_some_and(|at| now - at < ASK_EVERY) {
            return false;
        }
        self.asked = Some(now);
        true
    }

    /// Headless: pick the tab by name (":bosses", ":mastery").
    pub fn show(&mut self, tab: &str) {
        self.tab = if tab.starts_with(":bosses") { 1 } else if tab.starts_with(":mastery") { 2 } else if tab.starts_with(":made") { 3 } else if tab.starts_with(":feats") { 4 } else { 0 };
    }

    /// Draws the window. True while the mouse is over it.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, _now: f64) -> bool {
        let (small, body) = (&art.small, &art.body);
        let (w, h) = (640, 476);
        let (x, y) = ((view_w - w) / 2, (c.h as i32 - h) / 2 - 10);
        if frame(c, art, ev, x, y, w, h, "Record", crate::ui::ACCENT) {
            self.open = false;
        }
        // Equal-width tabs in the title bar, after the title and before the close box.
        let tw = 88;
        for (k, name) in TABS.iter().enumerate() {
            let tx = x + w - 52 - (TABS.len() - k) as i32 * (tw + 6);
            if crate::ui::toggle(c, small, ev, tx, y + 8, tw, crate::ui::ROW_H, name, self.tab == k, true) {
                (self.tab, self.page) = (k, 0);
            }
        }
        let top = y + 48;
        let foot = y + h - 38;
        if g.records == 0 {
            c.text(small, x + 14, top, "Loading", MUTE);
            return inside(ev, x, y, w, h);
        }
        let l = &g.record;
        let pages = match self.tab {
            0 | 3 => {
                // The collection log, and what the account has made at its stations: one grid.
                let made = self.tab == 3;
                let shown = if made { &l.made } else { &l.items };
                if self.designs == 0 {
                    // Only gear goes on the log (`World::drop_item`).
                    self.designs = item::all_defs().into_iter().filter(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.slot <= item::RING)).count();
                }
                if made {
                    let total: u64 = shown.values().map(|&n| n as u64).sum();
                    c.text(body, x + 14, top, &total.to_string(), FROST);
                } else {
                    c.text(body, x + 14, top, &format!("{} / {}", l.items.len(), self.designs), FROST);
                    bar(c, x + 130, top + 6, 220, 12, l.items.len() as u32, self.designs as u32, GOLD);
                }
                let per = COLS * ROWS;
                let pages = shown.len().div_ceil(per).max(1);
                self.page = self.page.min(pages - 1);
                let (cell, gx, gy) = (50, x + 20, top + 30);
                if shown.is_empty() {
                    let t = if made { "Nothing made yet" } else { "No gear collected yet" };
                    c.text(body, x + (w - body.width(t)) / 2, y + h / 2 - 10, t, MUTE);
                }
                let mut hover = None;
                for (k, (&d, &n)) in shown.iter().skip(self.page * per).take(per).enumerate() {
                    let (cx, cy) = (gx + (k % COLS) as i32 * cell, gy + (k / COLS) as i32 * cell);
                    let hot = inside(ev, cx, cy, 44, 44);
                    crate::skin::slot(c, cx, cy, 44, 44, hot);
                    let gear = item::def_gear(d);
                    if let Some(sprite) = art.icon(gear) {
                        c.blit_scaled(sprite, cx + 22, cy + 22, 34.0 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
                    }
                    if n > 1 {
                        let t = if n > 999 { "999+".to_string() } else { n.to_string() };
                        c.text(small, cx + 42 - small.width(&t), cy + 28, &t, SOFT);
                    }
                    if hot {
                        hover = item::item(gear).map(|it| it.name());
                    }
                }
                if let Some(name) = hover {
                    c.text(small, x + 14, foot + 6, &clip_text(small, &name, w - 260), FROST);
                }
                pages
            }
            1 => {
                let half = (w - 40) / 2;
                let bosses: Vec<(String, u32)> = l.bosses.iter().map(|(&k, &n)| (g.content.monster(k).name.clone(), n)).collect();
                let dungeons: Vec<(String, u32)> = l.dungeons.iter().filter_map(|(&k, &n)| Some((g.content.dungeons.get(k as usize)?.name.clone(), n))).collect();
                let pages = bosses.len().max(dungeons.len()).div_ceil(LINES).max(1);
                if bosses.is_empty() && dungeons.is_empty() {
                    let t = "No bosses slain yet";
                    c.text(body, x + (w - body.width(t)) / 2, y + h / 2 - 10, t, MUTE);
                }
                self.page = self.page.min(pages - 1);
                for (col, (title, rows)) in [("Bosses slain", &bosses), ("Dungeons cleared", &dungeons)].into_iter().enumerate() {
                    let cx = x + 14 + col as i32 * (half + 12);
                    let total: u64 = rows.iter().map(|r| r.1 as u64).sum();
                    c.text(small, cx, top, title, SOFT);
                    let t = total.to_string();
                    c.text(small, cx + half - small.width(&t) - 8, top, &t, GOLD);
                    for (k, (name, n)) in rows.iter().skip(self.page * LINES).take(LINES).enumerate() {
                        let ry = top + 24 + k as i32 * 24;
                        c.fill(cx, ry, half, 22, PANEL_2);
                        c.outline(cx, ry, half, 22, LINE);
                        let t = n.to_string();
                        c.text(small, cx + 8, ry + 3, &clip_text(small, name, half - 70), FROST);
                        c.text(small, cx + half - small.width(&t) - 8, ry + 3, &t, HAZE);
                    }
                }
                pages
            }
            4 => {
                // Feats: what the record has reached, and the titles that gives. Done ones first.
                let feats = &g.content.feats;
                let mut order: Vec<usize> = (0..feats.len()).collect();
                order.sort_by_key(|&k| (!feats[k].done(l), k));
                let done = feats.iter().filter(|f| f.done(l)).count();
                c.text(body, x + 14, top, &format!("{done} / {}", feats.len()), FROST);
                if let Some(t) = lw_shared::feat::title(feats, l.title) {
                    c.text(small, x + 130, top + 4, t, GOLD);
                }
                let pages = feats.len().div_ceil(FEATS).max(1);
                self.page = self.page.min(pages - 1);
                for (row, &k) in order.iter().skip(self.page * FEATS).take(FEATS).enumerate() {
                    let f = &feats[k];
                    let (ry, rw) = (top + 30 + row as i32 * 38, w - 28);
                    let (have, is_done) = (f.progress(l), f.done(l));
                    c.fill(x + 14, ry, rw, 34, PANEL_2);
                    c.outline(x + 14, ry, rw, 34, if is_done { crate::ui::ACCENT } else { LINE });
                    c.text(small, x + 22, ry + 3, &clip_text(small, &f.name, 300), if is_done { FROST } else { MUTE });
                    let t = format!("{} / {}", item::short_gold(have as i64), item::short_gold(f.count as i64));
                    c.text(small, x + 330, ry + 3, &t, if is_done { GOLD } else { HAZE });
                    bar(c, x + 22, ry + 22, 400, 7, have, f.count, if is_done { GOLD } else { HAZE });
                    if !f.title.is_empty() {
                        let worn = l.title as usize == k + 1;
                        c.text(small, x + 434, ry + 9, &clip_text(small, &f.title, 110), if is_done { GOLD } else { MUTE });
                        if button(c, small, ev, x + w - 22 - crate::ui::ROW_W, ry + 5, crate::ui::ROW_W, crate::ui::ROW_H, if worn { "Worn" } else { "Wear" }, is_done) {
                            self.wear = Some(if worn { 0 } else { k as u8 + 1 });
                        }
                    }
                }
                pages
            }
            _ => {
                let half = (w - 40) / 2;
                for (k, &id) in class::PLAYABLE.iter().enumerate() {
                    let (cx, ry) = (x + 14 + (k / 10) as i32 * (half + 12), top + (k % 10) as i32 * 36);
                    let points = l.mastery[id as usize % class::CLASS_COUNT];
                    let rank = mastery_rank(points) as usize;
                    c.fill(cx, ry, half, 32, PANEL_2);
                    c.outline(cx, ry, half, 32, if rank == MASTERY_RANKS.len() { crate::ui::ACCENT } else { LINE });
                    c.text(small, cx + 8, ry + 2, &clip_text(small, class::class(id).name, 120), if points > 0 { FROST } else { MUTE });
                    let t = format!("Rank {rank}");
                    c.text(small, cx + half - small.width(&t) - 8, ry + 2, &t, if rank > 0 { GOLD } else { MUTE });
                    // What the next rank gives, between the name and the rank.
                    let next = lw_shared::legacy::mastery_reward_text(rank + 1);
                    let room = half - 136 - small.width(&t) - 20;
                    if !next.is_empty() && small.width(&next) <= room {
                        c.text(small, cx + 136, ry + 2, &next, MUTE);
                    }
                    let (from, to) = (if rank == 0 { 0 } else { MASTERY_RANKS[rank - 1] }, MASTERY_RANKS.get(rank).copied());
                    match to {
                        Some(to) => bar(c, cx + 8, ry + 20, half - 16, 8, points - from, to - from, HAZE),
                        None => bar(c, cx + 8, ry + 20, half - 16, 8, 1, 1, GOLD),
                    }
                }
                1
            }
        };
        if pages > 1 {
            let t = format!("{} / {pages}", self.page + 1);
            let (bw, bh) = (crate::ui::ROW_W, crate::ui::ROW_H);
            let right = x + w - 14 - bw;
            let left = right - 64 - bw;
            c.text(small, left + bw + 32 - small.width(&t) / 2, foot + 4, &t, SOFT);
            if button(c, small, ev, left, foot, bw, bh, "<", self.page > 0) {
                self.page -= 1;
            }
            if button(c, small, ev, right, foot, bw, bh, ">", self.page + 1 < pages) {
                self.page += 1;
            }
        }
        inside(ev, x, y, w, h)
    }
}

/// A well-filled record, for looking at the window without playing for it (headless only).
pub fn demo(content: &lw_shared::content::Content) -> lw_shared::legacy::Legacy {
    let mut l = lw_shared::legacy::Legacy::default();
    for (k, d) in item::all_defs().into_iter().enumerate().filter(|(k, _)| k % 3 != 1).take(200) {
        l.items.insert(d, 1 + (k as u32 * 7) % 23 * (k as u32 % 4 / 3 * 60 + 1));
    }
    for (k, m) in content.monsters.iter().enumerate().filter(|(_, m)| m.boss).take(40) {
        l.bosses.insert(k as u16, 3 + k as u32 * 11 % 400 + m.name.len() as u32);
    }
    for (k, d) in item::all_defs().into_iter().enumerate().filter(|(k, _)| k % 9 == 2).take(30) {
        l.made.insert(d, 1 + (k as u32 * 13) % 700);
    }
    for k in 0..content.dungeons.len() {
        l.dungeons.insert(k as u16, 1 + k as u32 * 37 % 90);
    }
    l.plans.extend(content.blueprints.iter().take(3).map(|b| b.def));
    l.title = content.feats.iter().position(|f| f.id == "dungeons-100").map_or(0, |k| k as u8 + 1);
    for (k, &id) in class::PLAYABLE.iter().enumerate() {
        l.mastery[id as usize] = [0, 40, 250, 900, 2_000, 5_000, 9_000][k % 7];
    }
    l
}
