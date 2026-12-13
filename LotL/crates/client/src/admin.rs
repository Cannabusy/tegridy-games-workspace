//! The admin panel: opened by typing `/admin` in chat, on admin accounts only.
//!
//! This window only shows what the server sent (`S_ADMIN`) and sends requests (`C_ADMIN`).
//! It grants nothing: the server checks the account is an admin before doing anything, and
//! never sends the panel to anyone else.

use crate::assets::{Art, CLASS_COLOR};
use crate::game::Game;
use crate::report::{type_into, wrap};
use crate::ui::{button, clip_text, inside, ACCENT, EMBER, FROST, LINE, MUTE, PANEL, PANEL_2, RESIN, SOFT};
use lw_draw::gfx::Canvas;
use lw_draw::platform::Events;
use lw_protocol::admin::*;
use lw_shared::item;

#[derive(Clone, Copy, PartialEq, Default)]
enum Tab {
    #[default]
    Players,
    Reports,
    Mutes,
    Server,
}

#[derive(Clone, Copy, PartialEq)]
enum Focus {
    Item,
    Announce,
    BanName,
    MuteName,
}

#[derive(Default)]
pub struct Admin {
    pub open: bool,
    seen_rev: u32,
    tab: Tab,
    /// The chosen player (their character id), if any.
    picked: Option<u16>,
    scroll: usize,
    focus: Option<Focus>,
    item_search: String,
    /// Which of the items matching the search is chosen.
    item_pick: usize,
    announce: String,
    ban_name: String,
    mute_name: String,
    spawn_kind: usize,
    spawn_tier: u8,
    /// Where the window was last drawn.
    rect: (i32, i32, i32, i32),
}

/// The mute buttons: their labels and minutes (0: until lifted).
const MUTE_LENGTHS: [(&str, u32); 3] = [("Mute 1 hour", 60), ("Mute 1 day", 24 * 60), ("Mute, no end", 0)];

/// A mute's time left, short.
fn left_words(secs: u32) -> String {
    match secs {
        MUTE_FOREVER => "until lifted".into(),
        s if s >= 86_400 => format!("{} d left", s.div_ceil(86_400)),
        s if s >= 3_600 => format!("{} h left", s.div_ceil(3_600)),
        s => format!("{} min left", s.div_ceil(60).max(1)),
    }
}

/// Items that can be given: everything but potions and materials (those are stacks).
/// Everything that can be given, as (id | tier byte << 8, name): every id, then the T7-T10
/// and Untiered gear that rides on the top ids. Searching "T9" or "UT" finds tiers.
fn givable(g: &Game, search: &str) -> Vec<(u32, String)> {
    let search = search.trim().to_ascii_lowercase();
    let codes = (0..=255u64).filter(|&id| item::item(id).is_some_and(|it| it.slot > item::RING)).chain(item::all_gear());
    codes
        .filter_map(|code| {
            let it = item::item(code)?;
            if it.slot == item::POTION || it.slot == item::MATERIAL {
                return None;
            }
            let name = if it.slot == item::KEY { format!("{} Key", g.content.dungeon(it.kind).name) } else if it.slot <= item::RING { format!("{} ({})", it.name(), it.tier_label()) } else { it.name() };
            let arg = (code & 0xFF) as u32 | ((code >> item::EXT_AT) as u32 & 0xFF) << 8;
            name.to_ascii_lowercase().contains(&search).then_some((arg, name))
        })
        .collect()
}

impl Admin {
    /// Esc closes the panel (or first lets go of a text box). True if it took the Esc.
    pub fn esc(&mut self) -> bool {
        if self.focus.take().is_some() {
            return true;
        }
        std::mem::take(&mut self.open)
    }

    /// While a text box has the keyboard, typing goes there. Returns a request if Enter sent one.
    pub fn keys(&mut self, ev: &mut Events, g: &Game) -> Option<AdminReq> {
        if !self.open {
            self.focus = None;
            return None;
        }
        let focus = self.focus?;
        let field = match focus {
            Focus::Item => &mut self.item_search,
            Focus::Announce => &mut self.announce,
            Focus::BanName => &mut self.ban_name,
            Focus::MuteName => &mut self.mute_name,
        };
        let before = field.len();
        let enter = type_into(ev, field, ADMIN_TEXT_MAX);
        if focus == Focus::Item && field.len() != before {
            self.item_pick = 0;
        }
        if !enter {
            return None;
        }
        self.focus = None;
        let me = g.admin.as_ref().map_or(0, |p| p.me);
        match focus {
            Focus::Announce if !self.announce.trim().is_empty() => Some(AdminReq { op: AD_ANNOUNCE, target: me, arg: 0, text: std::mem::take(&mut self.announce) }),
            Focus::BanName if !self.ban_name.trim().is_empty() => Some(AdminReq { op: AD_BAN, target: me, arg: 0, text: std::mem::take(&mut self.ban_name) }),
            _ => None,
        }
    }

    /// Headless: show tab `name` and pick the first other player.
    pub fn show_tab(&mut self, name: &str, g: &Game) {
        self.tab = match name {
            "reports" => Tab::Reports,
            "server" => Tab::Server,
            "mutes" => Tab::Mutes,
            _ => Tab::Players,
        };
        if self.picked.is_none() {
            self.picked = g.admin.as_ref().and_then(|p| p.players.iter().find(|q| q.ch != p.me).or(p.players.first()).map(|q| q.ch));
        }
    }

    /// The mouse wheel over the window scrolls its list. True if it took the wheel.
    pub fn wheel(&mut self, ev: &Events) -> bool {
        let (x, y, w, h) = self.rect;
        if !self.open || ev.wheel == 0 || !inside(ev, x, y, w, h) {
            return false;
        }
        self.scroll = (self.scroll as i32 - ev.wheel.signum()).max(0) as usize;
        true
    }

    /// The window. Returns the requests made this frame and whether the mouse is over it.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, now: f64) -> (Vec<AdminReq>, bool) {
        let mut out = Vec::new();
        if g.admin_rev != self.seen_rev {
            self.seen_rev = g.admin_rev;
            self.open = true;
        }
        let Some(panel) = g.admin.as_ref().filter(|_| self.open) else { return (out, false) };
        let (small, body) = (&art.small, &art.body);
        let (w, h) = (600.min(view_w - 16), 440.min(c.h as i32 - 60));
        let (x, y) = ((view_w - w) / 2, ((c.h as i32 - h) / 2 - 30).max(8));
        let over = inside(ev, x, y, w, h);
        self.rect = (x, y, w, h);
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 130);
        c.fill(x, y, w, h, PANEL);
        c.outline(x, y, w, h, LINE);
        c.fill(x, y, w, 3, EMBER);
        c.text(body, x + 14, y + 12, "Admin", FROST);
        let req = |op: u8, target: u16, arg: u32, text: &str| AdminReq { op, target, arg, text: text.to_string() };
        // Tabs, refresh, close.
        let mut tx = x + 90;
        for (t, name) in [(Tab::Players, "Players"), (Tab::Reports, "Reports"), (Tab::Mutes, "Mutes"), (Tab::Server, "Server")] {
            let label = if t == self.tab { format!("[{name}]") } else { name.to_string() };
            if button(c, small, ev, tx, y + 10, 84, 24, &label, true) {
                self.tab = t;
                self.scroll = 0;
                self.focus = None;
            }
            tx += 88;
        }
        if button(c, small, ev, x + w - 120, y + 10, 76, 24, "Refresh", true) {
            out.push(req(AD_REFRESH, panel.me, 0, ""));
        }
        if button(c, small, ev, x + w - 36, y + 10, 24, 24, "X", true) {
            self.open = false;
            self.focus = None;
        }
        let top = y + 46;
        let field = |c: &mut Canvas, fx: i32, fy: i32, fw: i32, text: &str, hint: &str, focused: bool| -> bool {
            crate::skin::slot(c, fx, fy, fw, 26, focused);
            let shown = if text.is_empty() && !focused { hint.to_string() } else { clip_text(small, text, fw - 20) };
            let tw = c.text(small, fx + 8, fy + 4, &shown, if text.is_empty() && !focused { MUTE } else { FROST });
            if focused && (now * 2.0) as i64 % 2 == 0 {
                c.fill(fx + 10 + if text.is_empty() { 0 } else { tw }, fy + 5, 2, 16, ACCENT);
            }
            ev.click && inside(ev, fx, fy, fw, 26)
        };

        match self.tab {
            Tab::Players => {
                // The list on the left.
                let (lx, lw, row) = (x + 12, 250, 22);
                let rows = ((h - 60) / row) as usize;
                self.scroll = self.scroll.min(panel.players.len().saturating_sub(rows));
                c.text(small, lx, top, &format!("{} online", panel.players.len()), MUTE);
                for (i, p) in panel.players.iter().skip(self.scroll).take(rows - 1).enumerate() {
                    let ry = top + 20 + i as i32 * row;
                    let picked = self.picked == Some(p.ch);
                    if picked || inside(ev, lx, ry, lw, row - 2) {
                        c.fill(lx, ry, lw, row - 2, if picked { PANEL_2 } else { 0x0D1720 });
                    }
                    if picked {
                        c.fill(lx, ry, 3, row - 2, ACCENT);
                    }
                    let name = if p.ch == panel.me { format!("{} (you)", p.name) } else { p.name.clone() };
                    c.text(small, lx + 8, ry + 2, &clip_text(small, &name, 120), CLASS_COLOR[p.class as usize % 8]);
                    c.text(small, lx + 130, ry + 2, &format!("L{}", p.level), SOFT);
                    c.text(small, lx + 166, ry + 2, &clip_text(small, &p.place, if p.muted != 0 { 68 } else { 82 }), MUTE);
                    if p.muted != 0 {
                        c.text(small, lx + lw - 12, ry + 2, "M", EMBER);
                    }
                    if ev.click && inside(ev, lx, ry, lw, row - 2) {
                        self.picked = Some(p.ch);
                    }
                }
                // What can be done to the chosen player, on the right.
                let (rx, rw) = (x + 280, w - 292);
                c.fill(rx - 10, top, 1, h - 60, LINE);
                let Some(p) = self.picked.and_then(|ch| panel.players.iter().find(|p| p.ch == ch)) else {
                    c.text(small, rx, top, "Pick a player on the left.", MUTE);
                    return (out, over);
                };
                c.text(body, rx, top - 2, &clip_text(body, &p.name, rw), CLASS_COLOR[p.class as usize % 8]);
                c.text(small, rx, top + 22, &format!("{} L{}, {}", lw_shared::class::class(p.class).name, p.level, p.place), SOFT);
                let bw = (rw - 12) / 3;
                let mut by = top + 48;
                for (k, (label, op)) in [("Go to", AD_GOTO), ("Bring", AD_BRING), ("Heal", AD_HEAL)].into_iter().enumerate() {
                    if button(c, small, ev, rx + k as i32 * (bw + 6), by, bw, 26, label, p.ch != panel.me || op == AD_HEAL) {
                        out.push(req(op, p.ch, 0, ""));
                    }
                }
                by += 34;
                let mine = p.ch == panel.me;
                if button(c, small, ev, rx, by, bw, 26, "Kick", !mine) {
                    out.push(req(AD_KICK, p.ch, 0, ""));
                }
                if button(c, small, ev, rx + bw + 6, by, bw, 26, "Ban", !mine) {
                    out.push(req(AD_BAN, p.ch, 0, ""));
                }
                // Muting: no world chat, whispers or clan chat (players have their own ignore).
                by += 34;
                if p.muted != 0 {
                    c.text(small, rx, by + 5, &format!("Muted {}", left_words(p.muted)), EMBER);
                    if button(c, small, ev, rx + 2 * (bw + 6), by, bw, 26, "Unmute", true) {
                        out.push(req(AD_UNMUTE, p.ch, 0, ""));
                    }
                } else {
                    for (k, (label, minutes)) in MUTE_LENGTHS.into_iter().enumerate() {
                        if button(c, small, ev, rx + k as i32 * (bw + 6), by, bw, 26, label, !mine) {
                            out.push(req(AD_MUTE, p.ch, minutes, ""));
                        }
                    }
                }
                by += 42;
                c.text(small, rx, by, "Give gold (to their bank)", MUTE);
                by += 20;
                let gw = (rw - 18) / 4;
                for (k, (label, n)) in [("+100", 100), ("+1k", 1_000), ("+10k", 10_000), ("+100k", 100_000)].into_iter().enumerate() {
                    if button(c, small, ev, rx + k as i32 * (gw + 6), by, gw, 26, label, true) {
                        out.push(req(AD_GOLD, p.ch, n, ""));
                    }
                }
                by += 42;
                c.text(small, rx, by, "Give an item (type to search)", MUTE);
                by += 20;
                if field(c, rx, by, rw, &self.item_search, "Search items...", self.focus == Some(Focus::Item)) {
                    self.focus = Some(Focus::Item);
                }
                by += 32;
                let found = givable(g, &self.item_search);
                if found.is_empty() {
                    c.text(small, rx, by + 4, "No item matches.", MUTE);
                } else {
                    self.item_pick = self.item_pick.min(found.len() - 1);
                    if button(c, small, ev, rx, by, 26, 26, "<", true) {
                        self.item_pick = (self.item_pick + found.len() - 1) % found.len();
                    }
                    if button(c, small, ev, rx + rw - 26, by, 26, 26, ">", true) {
                        self.item_pick = (self.item_pick + 1) % found.len();
                    }
                    let (id, name) = &found[self.item_pick];
                    let shown = format!("{} ({}/{})", clip_text(small, name, rw - 110), self.item_pick + 1, found.len());
                    c.text(small, rx + 34, by + 4, &shown, RESIN);
                    by += 32;
                    if button(c, small, ev, rx, by, bw, 26, "Give", true) {
                        out.push(req(AD_ITEM, p.ch, *id, ""));
                    }
                }
            }
            Tab::Reports => {
                if panel.reports.is_empty() {
                    c.text(small, x + 14, top, "No bug reports yet.", MUTE);
                    return (out, over);
                }
                c.text(small, x + 14, top, "Newest first. Every report is also in reports.log on the server.", MUTE);
                let mut lines: Vec<(String, bool)> = Vec::new();
                for r in &panel.reports {
                    for (i, l) in wrap(small, r, w - 40).into_iter().enumerate() {
                        lines.push((l, i == 0));
                    }
                    lines.push((String::new(), false));
                }
                let rows = ((h - 80) / 17) as usize;
                self.scroll = self.scroll.min(lines.len().saturating_sub(rows));
                for (i, (l, first)) in lines.iter().skip(self.scroll).take(rows).enumerate() {
                    c.text(small, x + 14 + if *first { 0 } else { 12 }, top + 22 + i as i32 * 17, l, if *first { FROST } else { SOFT });
                }
            }
            Tab::Mutes => {
                let (sx, sw) = (x + 14, w - 28);
                let mut sy = top;
                c.text(small, sx, sy, "Mute an account by name (offline too): no chat, whispers or clan chat.", MUTE);
                sy += 20;
                if field(c, sx, sy, sw, &self.mute_name, "Account name...", self.focus == Some(Focus::MuteName)) {
                    self.focus = Some(Focus::MuteName);
                }
                sy += 32;
                let bw = (sw - 12) / 3;
                for (k, (label, minutes)) in MUTE_LENGTHS.into_iter().enumerate() {
                    if button(c, small, ev, sx + k as i32 * (bw + 6), sy, bw, 26, label, !self.mute_name.trim().is_empty()) {
                        out.push(req(AD_MUTE, panel.me, minutes, self.mute_name.trim()));
                        self.mute_name.clear();
                        self.focus = None;
                    }
                }
                sy += 42;
                c.text(small, sx, sy, &format!("Muted accounts ({})", panel.mutes.len()), MUTE);
                sy += 20;
                if panel.mutes.is_empty() {
                    c.text(small, sx, sy + 4, "Nobody is muted.", SOFT);
                }
                let rows = ((y + h - sy - 8) / 28).max(0) as usize;
                self.scroll = self.scroll.min(panel.mutes.len().saturating_sub(rows));
                for (i, (name, left)) in panel.mutes.iter().skip(self.scroll).take(rows).enumerate() {
                    let ry = sy + i as i32 * 28;
                    c.text(small, sx, ry + 4, &clip_text(small, name, 200), SOFT);
                    c.text(small, sx + 210, ry + 4, &left_words(*left), MUTE);
                    if button(c, small, ev, sx + sw - 80, ry, 80, 24, "Unmute", true) {
                        out.push(req(AD_UNMUTE, panel.me, 0, name));
                    }
                }
            }
            Tab::Server => {
                let (sx, sw) = (x + 14, w - 28);
                let mut sy = top;
                c.text(small, sx, sy, "Announce to everyone on this world", MUTE);
                sy += 20;
                if field(c, sx, sy, sw - 90, &self.announce, "Message...", self.focus == Some(Focus::Announce)) {
                    self.focus = Some(Focus::Announce);
                }
                if button(c, small, ev, sx + sw - 80, sy, 80, 26, "Send", !self.announce.trim().is_empty()) {
                    out.push(req(AD_ANNOUNCE, panel.me, 0, &std::mem::take(&mut self.announce)));
                    self.focus = None;
                }
                sy += 42;
                c.text(small, sx, sy, "Spawn an enemy beside you (not in safe places)", MUTE);
                sy += 20;
                let kinds = &g.content.monsters;
                if !kinds.is_empty() {
                    self.spawn_kind %= kinds.len();
                    self.spawn_tier = self.spawn_tier.clamp(1, lw_shared::terrain::RINGS as u8);
                    if button(c, small, ev, sx, sy, 26, 26, "<", true) {
                        self.spawn_kind = (self.spawn_kind + kinds.len() - 1) % kinds.len();
                    }
                    c.text(small, sx + 34, sy + 4, &clip_text(small, &kinds[self.spawn_kind].name, 200), FROST);
                    if button(c, small, ev, sx + 240, sy, 26, 26, ">", true) {
                        self.spawn_kind = (self.spawn_kind + 1) % kinds.len();
                    }
                    if button(c, small, ev, sx + 280, sy, 26, 26, "-", self.spawn_tier > 1) {
                        self.spawn_tier -= 1;
                    }
                    c.text(small, sx + 314, sy + 4, &format!("Tier {}", self.spawn_tier), SOFT);
                    if button(c, small, ev, sx + 370, sy, 26, 26, "+", (self.spawn_tier as i32) < lw_shared::terrain::RINGS) {
                        self.spawn_tier += 1;
                    }
                    if button(c, small, ev, sx + sw - 80, sy, 80, 26, "Spawn", true) {
                        out.push(req(AD_SPAWN, panel.me, self.spawn_kind as u32 | (self.spawn_tier as u32) << 8, ""));
                    }
                }
                sy += 42;
                c.text(small, sx, sy, "Ban an account by name (offline players too)", MUTE);
                sy += 20;
                if field(c, sx, sy, sw - 90, &self.ban_name, "Account name...", self.focus == Some(Focus::BanName)) {
                    self.focus = Some(Focus::BanName);
                }
                if button(c, small, ev, sx + sw - 80, sy, 80, 26, "Ban", !self.ban_name.trim().is_empty()) {
                    out.push(req(AD_BAN, panel.me, 0, &std::mem::take(&mut self.ban_name)));
                    self.focus = None;
                }
                sy += 42;
                c.text(small, sx, sy, &format!("Banned accounts ({})", panel.bans.len()), MUTE);
                sy += 20;
                let rows = ((y + h - sy - 8) / 28).max(0) as usize;
                self.scroll = self.scroll.min(panel.bans.len().saturating_sub(rows));
                for (i, b) in panel.bans.iter().skip(self.scroll).take(rows).enumerate() {
                    let ry = sy + i as i32 * 28;
                    c.text(small, sx, ry + 4, b, SOFT);
                    if button(c, small, ev, sx + 220, ry, 80, 24, "Unban", true) {
                        out.push(req(AD_UNBAN, panel.me, 0, b));
                    }
                }
            }
        }
        (out, over)
    }
}
