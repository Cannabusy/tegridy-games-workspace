//! The admin panel: opened by typing `/admin` in chat, on admin accounts only.
//!
//! This window only shows what the server sent (`S_ADMIN`) and sends requests (`C_ADMIN`).
//! It grants nothing: the server checks the account is an admin before doing anything, and
//! never sends the panel to anyone else.

use crate::assets::{Art, CLASS_COLOR};
use crate::game::Game;
use crate::report::type_into;
use crate::ui::wrap;
use crate::ui::{button, clip_text, inside, ACCENT, EMBER, FROST, HAZE, LINE, MUTE, PANEL_2, RESIN, SOFT};
use lw_draw::gfx::Canvas;
use lw_draw::platform::Events;
use lw_protocol::admin::*;
use lw_shared::item;

#[derive(Clone, Copy, PartialEq, Default)]
enum Tab {
    #[default]
    Players,
    Items,
    Bots,
    Tuning,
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
    Rename,
}

#[derive(Default)]
pub struct Admin {
    pub open: bool,
    /// Set for one frame when "Edit layout" is pressed (EDIT-004): main starts the layout mode.
    pub layout_start: bool,
    /// While the layout editor is on, a fresh panel from the server does not pop the window
    /// open over the map.
    pub hold: bool,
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
    rename: String,
    /// Tuning: which page of knobs (`tune::TABS`, then the boosts page).
    tune_page: usize,
    dungeon_kind: usize,
    /// Where the window was last drawn.
    rect: (i32, i32, i32, i32),
    /// The free shop: every design there is, listed once (`shop_list`), the group and family
    /// shown (family 0: all of the group), and what the mouse was last over.
    shop: Vec<ShopItem>,
    shop_group: usize,
    shop_family: usize,
}

/// One thing in the free shop.
struct ShopItem {
    def: item::DefId,
    group: usize,
    family: String,
    name: String,
    /// How many one click gives.
    count: u32,
}

/// The free shop's groups: the four worn slots, then everything else. Families inside a group
/// are whatever the items say they are (`Item::kind_name`), so a new family, tier, Untiered
/// piece, resource, food or plan shows up here without anyone listing it.
const SHOP_GROUPS: [&str; 5] = ["Weapons", "Abilities", "Armour", "Rings", "Supplies"];

/// Every design the game can make, in list order.
fn shop_list(g: &Game) -> Vec<ShopItem> {
    let mut defs = item::all_defs();
    defs.sort_unstable_by_key(|&d| item::list_order(item::def_gear(d)));
    defs.dedup();
    defs.into_iter()
        .filter_map(|def| {
            let it = item::item(item::def_gear(def))?;
            if it.slot == item::COIN || it.slot == item::KEY && it.kind as usize >= g.content.dungeons.len() {
                return None;
            }
            let name = if it.slot == item::KEY { format!("{} Key", g.content.dungeon(it.kind).name) } else if it.slot <= item::RING { format!("{} ({})", it.name(), it.tier_label()) } else { it.name() };
            let count = match it.slot {
                item::MATERIAL | item::RESOURCE | item::FOOD => 50,
                item::POTION => 6,
                _ => 1,
            };
            Some(ShopItem { def, group: (it.slot as usize).min(4), family: it.kind_name().to_string(), name, count })
        })
        .collect()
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
    let codes = item::other_items().into_iter().chain(item::all_gear());
    codes
        .filter_map(|code| {
            let it = item::item(code)?;
            if it.slot == item::POTION || it.slot == item::MATERIAL {
                return None;
            }
            let name = if it.slot == item::KEY { format!("{} Key", g.content.dungeon(it.kind).name) } else if it.slot <= item::RING { format!("{} ({})", it.name(), it.tier_label()) } else { it.name() };
            let arg = item::short_code(code);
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
    /// A text field of the panel has the keyboard.
    pub fn typing(&self) -> bool {
        self.open && self.focus.is_some()
    }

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
            Focus::Rename => &mut self.rename,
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
            Focus::Rename if !self.rename.trim().is_empty() => Some(AdminReq { op: AD_RENAME, target: self.picked?, arg: 0, text: std::mem::take(&mut self.rename) }),
            _ => None,
        }
    }

    /// Headless: show tab `name` and pick the first other player.
    pub fn show_tab(&mut self, name: &str, g: &Game) {
        // `tuning:N` opens page N of the Tuning tab (the last is Boosts).
        let (name, page) = name.split_once(':').map_or((name, None), |(a, b)| (a, b.parse().ok()));
        if let Some(n) = page {
            self.tune_page = n;
            // `items:N` opens group N of the free shop.
            self.shop_group = n.min(SHOP_GROUPS.len() - 1);
        }
        self.tab = match name {
            "reports" => Tab::Reports,
            "items" => Tab::Items,
            "bots" => Tab::Bots,
            "tuning" => Tab::Tuning,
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
            self.open |= !self.hold;
        }
        let Some(panel) = g.admin.as_ref().filter(|_| self.open) else { return (out, false) };
        let (small, body) = (&art.small, &art.body);
        let (w, h) = (680.min(view_w - 16), 440.min(c.h as i32 - 60));
        let (x, y) = ((view_w - w) / 2, ((c.h as i32 - h) / 2 - 30).max(8));
        let over = inside(ev, x, y, w, h);
        self.rect = (x, y, w, h);
        let closed = crate::ui::window(c, art, ev, x, y, w, h, "Admin", EMBER);
        let req = |op: u8, target: u16, arg: u32, text: &str| AdminReq { op, target, arg, text: text.to_string() };
        // Tabs, refresh, close.
        let mut tx = x + 74;
        for (t, name) in [(Tab::Players, "Players"), (Tab::Items, "Items"), (Tab::Bots, "Bots"), (Tab::Tuning, "Tuning"), (Tab::Reports, "Reports"), (Tab::Mutes, "Mutes"), (Tab::Server, "Server")] {
            if crate::ui::toggle(c, small, ev, tx, y + 10, 66, 24, name, t == self.tab, true) {
                self.tab = t;
                self.scroll = 0;
                self.focus = None;
            }
            tx += 70;
        }
        if button(c, small, ev, x + w - 104, y + 10, 64, 24, "Refresh", true) {
            out.push(req(AD_REFRESH, panel.me, 0, ""));
        }
        if closed {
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
                    c.text(small, lx + 8, ry + 2, &clip_text(small, &name, 120), CLASS_COLOR[p.class as usize % CLASS_COLOR.len()]);
                    c.text(small, lx + 130, ry + 2, &format!("L{}", p.level), SOFT);
                    c.text(small, lx + 166, ry + 2, &clip_text(small, &p.place, if p.muted != 0 || p.admin { 68 } else { 82 }), MUTE);
                    if p.muted != 0 {
                        c.text(small, lx + lw - 12, ry + 2, "M", EMBER);
                    } else if p.admin {
                        c.text(small, lx + lw - 12, ry + 2, "A", ACCENT);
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
                c.text(body, rx, top - 2, &clip_text(body, &p.name, rw - 30), CLASS_COLOR[p.class as usize % CLASS_COLOR.len()]);
                if p.admin {
                    c.text(small, rx + rw - 22, top + 2, "A", ACCENT);
                }
                c.text(small, rx, top + 22, &format!("{} L{}, {}", lw_shared::class::class(p.class).name, p.level, p.place), SOFT);
                let bw = (rw - 12) / 3;
                let mut by = top + 48;
                let qw = (rw - 18) / 4;
                for (k, (label, op)) in [("Go to", AD_GOTO), ("Bring", AD_BRING), ("Heal", AD_HEAL)].into_iter().enumerate() {
                    if button(c, small, ev, rx + k as i32 * (qw + 6), by, qw, 26, label, p.ch != panel.me || op == AD_HEAL) {
                        out.push(req(op, p.ch, 0, ""));
                    }
                }
                // God mode: nothing hurts them, health and mana stay full.
                if button(c, small, ev, rx + 3 * (qw + 6), by, qw, 26, if p.god { "[God]" } else { "God" }, true) {
                    out.push(req(AD_GOD, p.ch, !p.god as u32, ""));
                }
                by += 34;
                let mine = p.ch == panel.me;
                if button(c, small, ev, rx, by, bw, 26, "Kick", !mine) {
                    out.push(req(AD_KICK, p.ch, 0, ""));
                }
                if button(c, small, ev, rx + bw + 6, by, bw, 26, "Ban", !mine) {
                    out.push(req(AD_BAN, p.ch, 0, ""));
                }
                let (label, give) = if p.admin { ("Remove admin", 0) } else { ("Make admin", 1) };
                if button(c, small, ev, rx + 2 * (bw + 6), by, bw, 26, label, !mine) {
                    out.push(req(AD_SET_ADMIN, p.ch, give, ""));
                }
                // Rename: Enter or the button.
                by += 34;
                if field(c, rx, by, 2 * bw + 6, &self.rename, "New name...", self.focus == Some(Focus::Rename)) {
                    self.focus = Some(Focus::Rename);
                }
                if button(c, small, ev, rx + 2 * (bw + 6), by, bw, 26, "Rename", !self.rename.trim().is_empty()) {
                    out.push(req(AD_RENAME, p.ch, 0, self.rename.trim()));
                    self.rename.clear();
                    self.focus = None;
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
                for (k, (label, n)) in [("+100", 100), ("+1K", 1_000), ("+10K", 10_000), ("+100K", 100_000)].into_iter().enumerate() {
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
                // Copies held back as duplicates (same row as Give): see them, give the first
                // back, or remove it.
                if found.is_empty() {
                    by += 32;
                }
                let qx = rx + bw + 6;
                let qw = (rw - bw - 18) / 3;
                for (k, (label, op)) in [("Quarantine", AD_QUARANTINE), ("Release", AD_RELEASE), ("Discard", AD_DISCARD)].into_iter().enumerate() {
                    if button(c, small, ev, qx + k as i32 * (qw + 6), by, qw, 26, label, true) {
                        out.push(req(op, p.ch, 0, ""));
                    }
                }
            }
            Tab::Items => {
                // The free shop: every item there is, by group and family; a click gives it.
                if self.shop.is_empty() {
                    self.shop = shop_list(g);
                }
                let to = self.picked.and_then(|ch| panel.players.iter().find(|p| p.ch == ch)).or(panel.players.iter().find(|p| p.ch == panel.me));
                let gw = 84;
                for (k, name) in SHOP_GROUPS.iter().enumerate() {
                    if crate::ui::toggle(c, small, ev, x + 12 + k as i32 * (gw + 4), top, gw, 24, name, k == self.shop_group, true) {
                        (self.shop_group, self.shop_family, self.scroll) = (k, 0, 0);
                    }
                }
                let sx = x + 12 + SHOP_GROUPS.len() as i32 * (gw + 4) + 4;
                if field(c, sx, top - 1, x + w - 12 - sx, &self.item_search, "Search...", self.focus == Some(Focus::Item)) {
                    self.focus = Some(Focus::Item);
                }
                // Families of the group, as the items name them.
                let mut families: Vec<&str> = Vec::new();
                for it in self.shop.iter().filter(|it| it.group == self.shop_group) {
                    if !families.contains(&it.family.as_str()) {
                        families.push(&it.family);
                    }
                }
                let (fy, fw, fh) = (top + 32, 112, 17);
                let room = ((y + h - 34 - fy) / fh) as usize;
                self.shop_family = self.shop_family.min(families.len());
                for (k, name) in ["All"].into_iter().chain(families.iter().copied()).take(room).enumerate() {
                    let on = k == self.shop_family;
                    let hot = inside(ev, x + 12, fy + k as i32 * fh, fw, fh);
                    if on || hot {
                        c.fill(x + 12, fy + k as i32 * fh, fw, fh, if on { PANEL_2 } else { 0x0D1720 });
                    }
                    c.text(small, x + 18, fy + k as i32 * fh, &clip_text(small, name, fw - 10), if on { FROST } else { SOFT });
                    if ev.click && hot {
                        (self.shop_family, self.scroll) = (k, 0);
                    }
                }
                let family = (self.shop_family > 0).then(|| families[self.shop_family - 1].to_string());
                let search = self.item_search.trim().to_ascii_lowercase();
                let shown: Vec<&ShopItem> = self.shop.iter().filter(|it| if search.is_empty() { it.group == self.shop_group && family.as_ref().is_none_or(|f| *f == it.family) } else { it.name.to_ascii_lowercase().contains(&search) }).collect();
                let (gx, gy, cell) = (x + 12 + fw + 10, top + 32, 40);
                let cols = ((x + w - 12 - gx) / cell).max(1) as usize;
                let rows = ((y + h - 34 - gy) / cell).max(1) as usize;
                self.scroll = self.scroll.min(shown.len().div_ceil(cols).saturating_sub(rows));
                let mut hover = None;
                for (k, it) in shown.iter().skip(self.scroll * cols).take(cols * rows).enumerate() {
                    let (cx, cy) = (gx + (k % cols) as i32 * cell, gy + (k / cols) as i32 * cell);
                    let hot = inside(ev, cx, cy, cell - 4, cell - 4);
                    crate::skin::slot(c, cx, cy, cell - 4, cell - 4, hot);
                    if let Some(sprite) = art.icon(item::def_gear(it.def)) {
                        c.blit_scaled(sprite, cx + 18, cy + 18, 28.0 / crate::assets::ICON_FIT as f32, &lw_draw::gfx::Look::PLAIN);
                    }
                    if hot {
                        hover = Some(*it);
                        if let (true, Some(p)) = (ev.click, to) {
                            out.push(req(AD_GIVE, p.ch, it.def | (it.count - 1) << 20, ""));
                        }
                    }
                }
                // The foot: what the mouse is on, who gets it, how far down the list is.
                let fy = y + h - 26;
                match (hover, to) {
                    (Some(it), Some(p)) => {
                        let t = if it.count > 1 { format!("{} x{} to {}", it.name, it.count, p.name) } else { format!("{} to {}", it.name, p.name) };
                        c.text(small, x + crate::ui::PAD, fy, &clip_text(small, &t, w - 150), RESIN);
                    }
                    (None, Some(p)) => {
                        c.text(small, x + crate::ui::PAD, fy, &clip_text(small, &format!("Click an item to give it to {}", p.name), w - 150), MUTE);
                    }
                    _ => {}
                }
                let pages = shown.len().div_ceil(cols).saturating_sub(rows) + 1;
                let t = format!("{} items  {} / {pages}", shown.len(), self.scroll + 1);
                c.text(small, x + w - crate::ui::PAD - small.width(&t), fy, &t, SOFT);
            }
            Tab::Bots => {
                let (sx, sw) = (x + crate::ui::PAD, w - 2 * crate::ui::PAD);
                let mut sy = top;
                let can = panel.here_cap > 0;
                c.text(body, sx, sy - 2, &clip_text(body, &panel.here, sw - 160), FROST);
                let count = if can { format!("{}/{}", panel.here_count, panel.here_cap) } else { "-".into() };
                c.text(small, sx + sw - 150, sy + 2, &format!("{count}   {} bots on", panel.bots), SOFT);
                sy += 30;
                let room = panel.here_cap.saturating_sub(panel.here_count) as u32;
                let bw = (sw - 24) / 5;
                for (k, (label, n)) in [("+5", 5), ("+10", 10), ("+25", 25), ("Fill", room)].into_iter().enumerate() {
                    if button(c, small, ev, sx + k as i32 * (bw + 6), sy, bw, 26, label, can && room > 0) {
                        out.push(req(AD_SUMMON, panel.me, n.min(room), ""));
                    }
                }
                if button(c, small, ev, sx + 4 * (bw + 6), sy, bw, 26, "Send home", can) {
                    out.push(req(AD_SEND_HOME, panel.me, 0, ""));
                }
                if !can {
                    c.text(small, sx, sy + 34, "Stand in a dungeon or an open realm.", MUTE);
                }
                sy += 64;
                c.text(small, sx, sy, "Dungeon portal beside you", MUTE);
                sy += 20;
                let dens = &g.content.dungeons;
                if !dens.is_empty() {
                    self.dungeon_kind %= dens.len();
                    if button(c, small, ev, sx, sy, 26, 26, "<", true) {
                        self.dungeon_kind = (self.dungeon_kind + dens.len() - 1) % dens.len();
                    }
                    c.text(small, sx + 34, sy + 4, &clip_text(small, &dens[self.dungeon_kind].name, 230), FROST);
                    if button(c, small, ev, sx + 270, sy, 26, 26, ">", true) {
                        self.dungeon_kind = (self.dungeon_kind + 1) % dens.len();
                    }
                    if button(c, small, ev, sx + sw - 80, sy, 80, 26, "Open", true) {
                        out.push(req(AD_DUNGEON, panel.me, self.dungeon_kind as u32, ""));
                    }
                }
            }
            Tab::Tuning => {
                use lw_shared::tune::{self, BOOSTS, KNOBS, TABS};
                // Pages on the left, the page's knobs on the right.
                let (px, pw) = (x + 12, 96);
                for (i, name) in TABS.iter().chain(["Boosts"].iter()).enumerate() {
                    if crate::ui::toggle(c, small, ev, px, top + i as i32 * 30, pw, 26, name, i == self.tune_page, true) {
                        self.tune_page = i;
                        self.scroll = 0;
                    }
                }
                let (rx, rw) = (px + pw + 16, w - pw - 40);
                c.fill(rx - 8, top, 1, h - 60, LINE);
                let t = &g.tune;
                let show = |i: usize, v: i32| -> String {
                    let k = &KNOBS[i];
                    match k.unit {
                        tune::Unit::Flag => (if v != 0 { "On" } else { "Off" }).to_string(),
                        tune::Unit::Gold => item::short_gold(v as i64),
                        _ if v < 0 => "All".to_string(),
                        u => format!("{v}{}", u.suffix()),
                    }
                };
                if self.tune_page < TABS.len() {
                    let ids: Vec<usize> = (0..KNOBS.len()).filter(|&i| KNOBS[i].tab == self.tune_page).collect();
                    let rows = ((h - 96) / 28).max(1) as usize;
                    self.scroll = self.scroll.min(ids.len().saturating_sub(rows));
                    for (r, &i) in ids.iter().skip(self.scroll).take(rows).enumerate() {
                        let k = &KNOBS[i];
                        let ry = top + r as i32 * 28;
                        let v = t.get(i);
                        let changed = v != k.def;
                        if changed {
                            c.fill(rx, ry + 9, 5, 5, ACCENT);
                        }
                        c.text(small, rx + 10, ry + 4, &clip_text(small, k.label, rw - 270), SOFT);
                        let vx = rx + rw - 250;
                        if button(c, small, ev, vx, ry, 26, 24, "-", v > k.min) {
                            out.push(req(AD_KNOB, i as u16, (v - k.step).max(k.min) as u32, ""));
                        }
                        let shown = show(i, v);
                        let tw = small.width(&shown);
                        c.text(small, vx + 30 + (70 - tw) / 2, ry + 4, &shown, if changed { ACCENT } else { FROST });
                        if button(c, small, ev, vx + 104, ry, 26, 24, "+", v < k.max) {
                            out.push(req(AD_KNOB, i as u16, (v + k.step).min(k.max) as u32, ""));
                        }
                        if changed && button(c, small, ev, vx + 136, ry, 110, 24, &show(i, k.def), true) {
                            out.push(req(AD_KNOB, i as u16, k.def as u32, ""));
                        }
                    }
                    let any = ids.iter().any(|&i| t.get(i) != KNOBS[i].def);
                    if button(c, small, ev, rx + rw - 110, y + h - 34, 110, 24, "Reset page", any) {
                        out.push(req(AD_RESET, panel.me, 0, &format!("tab.{}", self.tune_page)));
                    }
                } else {
                    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
                    for (j, name) in BOOSTS.iter().enumerate() {
                        let ry = top + j as i32 * 34;
                        let (pct, until) = t.boost[j];
                        let on = until > unix && pct != 100;
                        c.text(small, rx + 10, ry + 4, name, SOFT);
                        let x = if pct % 100 == 0 { format!("x{}", pct / 100) } else { format!("x{}.{}", pct / 100, pct % 100 / 10) };
                        let state = if on { format!("{x}  {}m", (until - unix).div_ceil(60)) } else { "Off".into() };
                        c.text(small, rx + 110, ry + 4, &state, if on { HAZE } else { MUTE });
                        let bx = rx + rw - 4 * 62;
                        for (k, (label, p)) in [("x1.5", 150), ("x2", 200), ("x3", 300)].into_iter().enumerate() {
                            if button(c, small, ev, bx + k as i32 * 62, ry, 56, 26, label, true) {
                                out.push(req(AD_BOOST, j as u16, p, "60"));
                            }
                        }
                        if button(c, small, ev, bx + 3 * 62, ry, 56, 26, "Stop", on) {
                            out.push(req(AD_BOOST, j as u16, 100, "0"));
                        }
                    }
                }
            }
            Tab::Reports => {
                if panel.reports.is_empty() {
                    c.text(small, x + crate::ui::PAD, top, "No bug reports yet.", MUTE);
                    return (out, over);
                }
                c.text(small, x + crate::ui::PAD, top, "Newest first. Every report is also in reports.log on the server.", MUTE);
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
                    c.text(small, x + crate::ui::PAD + if *first { 0 } else { 12 }, top + 22 + i as i32 * 17, l, if *first { FROST } else { SOFT });
                }
            }
            Tab::Mutes => {
                let (sx, sw) = (x + crate::ui::PAD, w - 2 * crate::ui::PAD);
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
                let (sx, sw) = (x + crate::ui::PAD, w - 2 * crate::ui::PAD);
                let mut sy = top;
                // The live layout editor: inside a dungeon or the Abyss (EDIT-008), or in a
                // place out in a realm (EDIT-009). Never the hideout.
                let here = g.dungeon.filter(|_| g.carved().is_some()).filter(|_| !g.map.in_hideout(g.pos));
                let place = g.place_here().map(|i| g.places[g.map.pois[i].def as usize].name.clone());
                let label = match (here, &place) {
                    (Some(k), _) => format!("Layout: {}", g.content.dungeon(k).name),
                    (None, Some(name)) => format!("Layout: {name}"),
                    (None, None) => "Layout (stand in a dungeon or a realm place)".to_string(),
                };
                c.text(small, sx, sy + 4, &clip_text(small, &label, sw - 100), MUTE);
                if button(c, small, ev, sx + sw - 90, sy, 90, 26, "Edit layout", here.is_some() || place.is_some()) {
                    self.layout_start = true;
                    self.open = false;
                }
                sy += 42;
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
                        out.push(req(AD_SPAWN, panel.me, self.spawn_kind as u32 | (self.spawn_tier as u32) << 16, ""));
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
