//! Daily missions, the battle pass, the login calendar and world events, on the client.
//!
//! - The Wayfinder stands in Pocket Dim: walk up and press Space for the day's three missions.
//! - The battle pass and the login calendar open from the Esc menu (or the Pass button by
//!   the gold counter), anywhere.
//! - A world event shows as a banner at the top of the view and a mark on the minimap.
//!
//! The rules and rewards are the server's (`lw_shared::journey`, `kernel::world::journeys`);
//! this draws them and asks.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, clip_text, inside, FROST, HAZE, LINE, MUTE, PANEL_2, RESIN, SOFT};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::content::{Content, IDLE};
use lw_shared::fx::{sq, ONE};
use lw_shared::item;
use lw_shared::journey::{self as jn, EventView, Journey, Mission};
use lw_shared::town;

const SKIN: &str = "sand-nomad";
pub const NAME: &str = "The Wayfinder";
const GOLD: u32 = crate::ui::REWARD;
const PREMIUM: u32 = crate::ui::PREMIUM;
/// Why a mission button is off away from the Wayfinder.
const AT_WAYFINDER: &str = "Do this at the Wayfinder in Pocket Dim";
/// A reward's items wait in the reward chest in your hideout; a full chest takes no more.
const CHEST_FULL: &str = "Your reward chest is full: empty it in your hideout";

/// What the client knows: the account's journey and the world event, and when it arrived.
#[derive(Default)]
pub struct Journal {
    /// The rarest egg a guaranteed reward gives in this world (from the pet book, REV-011).
    pub egg_top: Option<u8>,
    pub state: Journey,
    pub event: EventView,
    pub got_at: f64,
    pub have: bool,
}

impl Journal {
    /// `S_JOURNEY`. Returns a line to float over the player (a login reward taken).
    pub fn on_message(&mut self, b: &[u8], now: f64) -> Option<String> {
        let (j, used) = Journey::decode(b.get(1..)?)?;
        let event = EventView::decode(b.get(1 + used..)?).unwrap_or_default();
        let note = (self.have && j.cal_last != self.state.cal_last && j.cal_days > 0).then(|| format!("Login reward, day {}: {}", j.cal_days, jn::describe(&jn::cap_egg(jn::calendar_reward(j.cal_days as usize), self.egg_top.unwrap_or(4)))));
        let first = !self.have && j.cal_last == today() && j.cal_days > 0;
        (self.state, self.event, self.got_at, self.have) = (j, event, now, true);
        note.or_else(|| first.then(|| format!("Login reward, day {} taken", j.cal_days)))
    }

    /// Seconds the event has left, counting down between messages.
    pub fn event_left(&self, now: f64) -> f64 {
        (self.event.secs_left as f64 - (now - self.got_at)).max(0.0)
    }
}

/// Today, UTC days since 1970, by this computer's clock.
fn today() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as u32)
}

/// "5h 12m" until the next UTC midnight.
fn until_midnight() -> String {
    let s = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let left = 86_400 - s % 86_400;
    format!("{}h {:02}m", left / 3600, left / 60 % 60)
}

fn clock(secs: f64) -> String {
    crate::ui::clock(secs)
}

pub fn skin(content: &Content) -> Option<usize> {
    content.skins.iter().position(|s| s.id == SKIN)
}

/// Where the Wayfinder stands, in tiles.
pub fn place(g: &Game) -> (f32, f32) {
    let at = town::station_at(g.map.lobby(), town::WAYFINDER);
    (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32)
}

pub fn near(g: &Game) -> bool {
    g.alive() && g.in_lobby() && g.pos.dist2(town::station_at(g.map.lobby(), town::WAYFINDER)) <= sq(town::STATION_REACH)
}

/// Standing at the reward chest in your hideout (`journey::at_reward_chest`).
pub fn near_chest(g: &Game) -> bool {
    g.alive() && jn::at_reward_chest(&g.map, g.pos)
}

/// Headless (`--station rewards`): the way to walk to the reward chest once in the hideout.
/// `look` stands a tile and a half south of it instead, to see it.
pub fn visit_chest(g: &Game, look: bool) -> Option<u16> {
    let mut at = jn::reward_chest(&g.map);
    if look {
        at.y += ONE * 3 / 2;
    }
    if g.pos.dist2(at) <= sq(ONE / 2) {
        return None;
    }
    let (x, y) = (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32);
    let me = g.me_at(1.0);
    Some(crate::game::angle_of(y - me.1, x - me.0))
}

/// The name of what sits in a reward chest slot.
fn chest_name(s: &jn::ChestSlot) -> String {
    let name = match item::material_of(s.item) {
        Some(m) => item::MATERIAL_NAMES[m as usize].to_string(),
        None => item::item(s.item).map_or("Item".to_string(), |i| i.name()),
    };
    if s.count > 1 { format!("{name} x{}", s.count) } else { name }
}

/// The reward chest: what missions, the pass and the calendar gave, waiting to be taken out.
/// Click a slot to take it, or take all. Returns whether the mouse is over the window.
#[allow(clippy::too_many_arguments)]
fn chest_window(w: &mut Windows, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, note: Option<&str>, out: &mut Vec<(u8, u8, u8)>) -> bool {
    let small = &art.small;
    let chest = &g.journal.state.chest;
    let (cols, s, gap) = (6, 52, 6);
    let rows = (jn::CHEST_SLOTS as i32 + cols - 1) / cols;
    let ww = 2 * crate::ui::PAD + cols * s + (cols - 1) * gap;
    let wh = crate::ui::TITLE_H + rows * (s + gap) + 12 + crate::ui::ROW_H + 18;
    let (x, y, ww, wh) = crate::ui::window_at(view_w, c.h as i32, ww, wh);
    if crate::ui::window(c, art, ev, x, y, ww, wh, "Reward chest", GOLD) {
        w.chest = false;
    }
    let held = chest.iter().filter(|s| s.count > 0).count();
    crate::ui::title_note(c, art, x, y, ww, &format!("{held} / {}", jn::CHEST_SLOTS), MUTE);
    let top = y + crate::ui::TITLE_H;
    let mut tip = None;
    for (k, slot) in chest.iter().enumerate() {
        let (cx, cy) = (x + crate::ui::PAD + (k as i32 % cols) * (s + gap), top + (k as i32 / cols) * (s + gap));
        let hover = inside(ev, cx, cy, s, s) && slot.count > 0;
        c.fill(cx, cy, s, s, if hover { 0x162230 } else { 0x060B11 });
        c.outline(cx, cy, s, s, if hover { GOLD } else { LINE });
        if slot.count == 0 {
            continue;
        }
        if let Some(sp) = art.icon(slot.item) {
            c.blit_scaled(sp, cx + s / 2, cy + s / 2, (s - 8) as f32 / sp.w.max(sp.h).clamp(1, crate::assets::ICON_FIT as i32) as f32, &Look::PLAIN);
        }
        if slot.count > 1 {
            let t = slot.count.to_string();
            c.outlined(small, cx + s - 3 - small.width(&t), cy + s - small.line, &t, FROST);
        }
        if hover {
            tip = Some(format!("{}  (click to take)", chest_name(slot)));
            if ev.click {
                out.push((jn::OP_CHEST_TAKE, k as u8, 0));
            }
        }
    }
    let by = top + rows * (s + gap) + 6;
    let bw = 120;
    let ty = by + (crate::ui::ROW_H - small.line) / 2;
    if let Some(n) = note {
        c.text(small, x + crate::ui::PAD, ty, &clip_text(small, n, ww - 3 * crate::ui::PAD - bw), crate::ui::EMBER);
    } else if held == 0 {
        c.text(small, x + crate::ui::PAD, ty, "Empty", MUTE);
    }
    if button(c, small, ev, x + ww - crate::ui::PAD - bw, by, bw, crate::ui::ROW_H, "Take all", held > 0) {
        out.push((jn::OP_CHEST_TAKE, 255, 0));
    }
    if let Some(t) = tip {
        crate::ui::text_tip(c, art, ev.mouse.0 + 14, ev.mouse.1 + 14, &t);
    }
    inside(ev, x, y, ww, wh)
}

/// The reward chest in the hideout: the bank chest's art tinted gold. Called by the world
/// renderer over the ground, under the characters.
pub fn draw_chest(c: &mut Canvas, art: &Art, g: &Game, v: &View) {
    if !g.map.in_hideout(g.pos) {
        return;
    }
    let at = jn::reward_chest(&g.map);
    let (x, y) = (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32);
    if !v.sees(x, y) {
        return;
    }
    let (sx, sy) = v.at(x, y);
    let open = near_chest(g);
    let gold = Look { tint: [440, 360, 120], ..Look::PLAIN };
    match &art.props.chest {
        Some(p) => p.draw(c, open as usize, sx as i32, sy as i32, v.tile, 1.0, &gold),
        None => {
            let (bx, by, bw, bh) = ((sx - 0.45 * v.tile) as i32, (sy - 0.6 * v.tile) as i32, (0.9 * v.tile) as i32, (0.6 * v.tile) as i32);
            c.fill(bx, by, bw, bh, 0xB08A2A);
            c.outline(bx, by, bw, bh, 0xFFE27A);
        }
    }
    let waiting = g.journal.state.chest.iter().any(|s| s.count > 0);
    let label_y = (sy - 1.3 * v.tile) as i32;
    art.tag(c, sx as i32, label_y, "Rewards", if waiting { GOLD } else { 0xFFFFFF });
}

/// Headless: the way to walk to the Wayfinder, or None once there.
pub fn visit(g: &Game) -> Option<u16> {
    if near(g) {
        return None;
    }
    let (x, y) = place(g);
    let me = g.me_at(1.0);
    Some(crate::game::angle_of(y - me.1, x - me.0))
}

/// The Wayfinder, turned to face you.
pub fn draw_world(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, sx: i32, sy: i32) {
    let Some(skin) = skin(&g.content) else { return };
    let mid = art.atlas.body_mid(skin);
    c.disc(sx as f32, (sy + mid) as f32, 0.3 * v.tile, 0x000000, 60);
    let (px, py) = place(g);
    let (mx, my) = g.me_at(1.0);
    let face = crate::game::angle_of(my - py, mx - px);
    let top = art.atlas.draw(c, skin, IDLE, face.wrapping_sub(v.angle), At::Time(now), sx, sy + mid, &Look::PLAIN);
    // A gold "!" over the head while a reward waits.
    let j = &g.journal.state;
    let waiting = j.missions.iter().any(|m| m.ready()) || j.bonus_ready();
    art.tag(c, sx, sy + mid - top - art.tag.line - 2, NAME, 0xFFFFFF);
    if waiting {
        c.outlined(&art.body, sx - art.body.width("!") / 2, sy + mid - top - art.tag.line - 4 - art.body.line, "!", GOLD);
    }
}

/// What a mission asks, in a line.
pub fn mission_text(m: &Mission, content: &Content) -> String {
    match m.kind {
        jn::M_KILL => format!("Slay {} x{}", content.monster(m.target).name, m.need),
        jn::M_ELITE => format!("Slay {} realm elite{}", m.need, if m.need == 1 { "" } else { "s" }),
        jn::M_BRING => format!("Bring {} {}", m.need, lw_shared::item::MATERIAL_NAMES[m.target as usize % 3]),
        jn::M_GEAR => format!("Bring a tier {}+ weapon, ability, armour or ring", m.target),
        jn::M_CLEAR => format!("Clear {} x{}", content.dungeon(m.target as u8).name, m.need),
        _ => "No mission".to_string(),
    }
}


pub fn bar(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, have: u32, need: u32, color: u32) {
    c.fill(x, y, w, h, 0x07111A);
    let k = if need == 0 { 0 } else { (have.min(need) as i64 * (w - 2) as i64 / need as i64) as i32 };
    c.fill(x + 1, y + 1, k, h - 2, color);
    c.outline(x, y, w, h, LINE);
}

pub fn frame(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, h: i32, title: &str, accent: u32) -> bool {
    crate::ui::window(c, art, ev, x, y, w, h, title, accent)
}

/// The hub (UX-017, Austin 2026-12-16 07:09 UTC): one tabbed window for daily Missions, the
/// Battle Pass, the Login Calendar and the Shop, opened by the star button under the gold
/// counter (or Space at the Wayfinder, on Missions). The Record stays its own window.
pub const TAB_MISSIONS: u8 = 0;
pub const TAB_PASS: u8 = 1;
pub const TAB_CALENDAR: u8 = 2;
pub const TAB_SHOP: u8 = 3;
const TABS: [&str; 4] = ["Missions", "Battle Pass", "Calendar", "Shop"];

/// A reward as icon cells (REV-011): (icon, amount badge, name on hover). Gold is a coin
/// pile, materials and items their own icons; experience has no icon and shows "XP".
fn reward_cells(r: &jn::Reward) -> Vec<(Option<item::Gear>, String, String)> {
    let mut v = Vec::new();
    if r.gold > 0 {
        v.push((Some(item::coins(r.gold)), item::short_gold(r.gold), format!("{} gold", item::short_gold(r.gold))));
    }
    for (k, &n) in r.mats.iter().enumerate() {
        if n > 0 {
            v.push((Some(item::MATERIAL_ITEM as item::Gear + k as item::Gear), n.to_string(), format!("{n} {}", item::MATERIAL_NAMES[k])));
        }
    }
    if r.item != 0 {
        let key = r.item == jn::KEY_FOR_LEVEL;
        let code = if key { item::key(0) } else { r.item };
        let name = if key { "Dungeon Key".to_string() } else { item::item(r.item).map_or("Item".to_string(), |i| i.name()) };
        let badge = if r.count > 1 { format!("x{}", r.count) } else { String::new() };
        v.push((Some(code), badge, if r.count > 1 { format!("{name} x{}", r.count) } else { name }));
    }
    if r.xp_pct > 0 {
        v.push((None, format!("{}%", r.xp_pct), format!("{}% XP", r.xp_pct)));
    }
    v
}

/// Where a reward cell's count badge goes: right-aligned inside the border and its 1 px text
/// outline, its digits' foot just above the bottom edge (the line's last 3 px are descender room).
fn badge_at(w: i32, line: i32, cx: i32, cy: i32, s: i32) -> (i32, i32) {
    ((cx + s - 2 - w).max(cx + 2), cy + s - line + 1)
}

/// Reward cells `s` square in rows of `per` from (x, y), 3 px apart; faded when `dim`
/// (locked). Shows at most `max` cells (the last as "+N" when there are more). Returns the
/// hovered cell's name.
#[allow(clippy::too_many_arguments)]
fn reward_icons(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, s: i32, per: usize, max: usize, cells: &[(Option<item::Gear>, String, String)], dim: bool) -> Option<String> {
    let small = &art.small;
    let mut hover = None;
    let more = cells.len() > max;
    for (i, (icon, badge, name)) in cells.iter().enumerate().take(max) {
        let (cx, cy) = (x + (i % per) as i32 * (s + 3), y + (i / per) as i32 * (s + 3));
        c.fill(cx, cy, s, s, 0x060B11);
        c.outline(cx, cy, s, s, LINE);
        if more && i == max - 1 {
            let t = format!("+{}", cells.len() - max + 1);
            c.text(small, cx + (s - small.width(&t)) / 2, cy + (s - small.line) / 2, &t, SOFT);
            if inside(ev, cx, cy, s, s) {
                hover = Some(cells[i..].iter().map(|c| c.2.clone()).collect::<Vec<_>>().join(", "));
            }
            continue;
        }
        let look = if dim { Look { alpha: 90, ..Look::PLAIN } } else { Look::PLAIN };
        match icon.and_then(|g| art.icon(g)) {
            // Fit the picture itself, not the 41 px icon box: a tall thin bottle would otherwise
            // shrink to a sliver in a 26 px cell.
            Some(sp) => c.blit_scaled(sp, cx + s / 2, cy + s / 2, (s - 4) as f32 / sp.w.max(sp.h).clamp(1, crate::assets::ICON_FIT as i32) as f32, &look),
            None => {
                c.text(small, cx + (s - small.width("XP")) / 2, cy + (s - small.line) / 2, "XP", if dim { MUTE } else { HAZE });
            }
        }
        if !badge.is_empty() && icon.is_some() {
            // Inside the cell's border, outline included (UIA-14: it overhung by a few pixels).
            let (bx, by) = badge_at(small.width(badge), small.line, cx, cy, s);
            c.outlined(small, bx, by, badge, if dim { MUTE } else { FROST });
        }
        if inside(ev, cx, cy, s, s) {
            hover = Some(name.clone());
        }
    }
    hover
}


#[derive(Default)]
pub struct Windows {
    /// The hub is open, on `tab`.
    pub hub: bool,
    pub tab: u8,
    /// The pass's page of ten tiers.
    page: usize,
    /// The Shop tab's content area this frame: the gold packs are drawn there by `trade`.
    pub shop_rect: Option<(i32, i32, i32, i32)>,
    /// The account's record (Esc menu).
    pub record: crate::record::Window,
    /// The reward chest in the hideout is open.
    pub chest: bool,
    /// The server's last refusal seen (`TradeState::refused` count), and the words of a new
    /// one with when it came, shown in the chest window.
    refused_seen: Option<u8>,
    note: Option<(String, f64)>,
}

impl Windows {
    pub fn any(&self) -> bool {
        self.hub || self.record.open || self.chest
    }

    /// Space at the reward chest: open it, or close it again.
    pub fn chest_space(&mut self) {
        self.chest = !self.chest;
        self.hub = false;
        self.record.open = false;
    }

    /// Space at the Wayfinder: the hub on Missions, or closed again.
    pub fn space(&mut self) {
        if self.hub && self.tab == TAB_MISSIONS {
            self.hub = false;
        } else {
            self.open(TAB_MISSIONS);
        }
    }

    pub fn open(&mut self, tab: u8) {
        (self.hub, self.tab) = (true, tab.min(TAB_SHOP));
        self.record.open = false;
    }

    /// The star button: open the hub on the pass, or close it.
    pub fn toggle(&mut self) {
        if self.hub {
            self.hub = false;
        } else {
            self.open(TAB_PASS);
        }
    }

    pub fn open_pass(&mut self, calendar: bool) {
        self.open(if calendar { TAB_CALENDAR } else { TAB_PASS });
    }

    pub fn open_record(&mut self) {
        self.hub = false;
        self.record.open = true;
    }

    /// Esc closes a window. True if it did.
    pub fn esc(&mut self) -> bool {
        let was = self.any();
        self.hub = false;
        self.record.open = false;
        self.chest = false;
        was
    }

    /// The Wayfinder's prompt and the hub. Returns actions to send (`ACT_JOURNEY + op`, a, b)
    /// and whether the mouse is over a window.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, now: f64) -> (Vec<(u8, u8, u8)>, bool) {
        let mut out = Vec::new();
        let mut over = false;
        self.shop_rect = None;
        if near(g) && !self.any() {
            crate::ui::space_prompt(c, art, ev, view_w, "Space   Speak to the Wayfinder");
        }
        if let Some(t) = &g.trade {
            let (why, seq) = t.refused;
            if self.refused_seen.is_some_and(|s| s != seq) && why != 0 {
                self.note = Some((town::refusal_text(why), now));
            }
            self.refused_seen = Some(seq);
        }
        let note = self.note.as_ref().filter(|(_, at)| now - at < 3.0).map(|(m, _)| m.clone());
        if near_chest(g) && !self.any() {
            crate::ui::space_prompt(c, art, ev, view_w, "Space   Rewards");
        }
        // Walking away closes the chest, like the bank.
        self.chest &= near_chest(g);
        if self.chest {
            over |= chest_window(self, c, art, g, ev, view_w, note.as_deref(), &mut out);
        }
        if self.hub {
            over |= self.hub_window(c, art, g, ev, view_w, now, &mut out);
        }
        if self.record.open {
            over |= self.record.frame(c, art, g, ev, view_w, now);
        }
        (out, over)
    }

    #[allow(clippy::too_many_arguments)]
    fn hub_window(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, now: f64, out: &mut Vec<(u8, u8, u8)>) -> bool {
        let small = &art.small;
        let j = &g.journal.state;
        let (x, y, w, h) = crate::ui::window_at(view_w, c.h as i32, 680, 540);
        if crate::ui::window(c, art, ev, x, y, w, h, "Rewards", crate::ui::ACCENT) {
            self.hub = false;
        }
        let note = match self.tab {
            TAB_MISSIONS => format!("New missions in {}", until_midnight()),
            TAB_SHOP => format!("{} gold", item::short_gold_u(g.me.gold)),
            _ => (if j.season != 0 { jn::month_name(j.season) } else { jn::month_name(jn::month_index(today())) }).to_string(),
        };
        if self.tab == TAB_SHOP {
            // The same coin beside the balance as the Shop and Market windows.
            crate::trade::coin(c, art, x + w - 44 - small.width(&note) - 14, y + 14 + small.line / 2);
        }
        crate::ui::title_note(c, art, x, y, w, &note, if self.tab == TAB_SHOP { RESIN } else { MUTE });
        // Tabs, equal widths across the window.
        let ty = y + crate::ui::TITLE_H;
        let tw = (w - 2 * crate::ui::PAD - 6 * (TABS.len() as i32 - 1)) / TABS.len() as i32;
        for (k, name) in TABS.iter().enumerate() {
            let tx = x + crate::ui::PAD + k as i32 * (tw + 6);
            if crate::ui::toggle(c, small, ev, tx, ty, tw, crate::ui::ROW_H, name, self.tab == k as u8, true) {
                self.tab = k as u8;
            }
            // The same notification dot as the star button while a pass reward waits.
            if k as u8 == TAB_PASS && pass_waiting(g) {
                c.fill(tx + tw - 9, ty + 4, 5, 5, 0xFF5A2A);
            }
        }
        let top = ty + crate::ui::ROW_H + 12;
        let body = (x, top, w, y + h - top);
        match self.tab {
            TAB_MISSIONS => self.missions_tab(c, art, g, ev, body, out),
            TAB_CALENDAR => self.calendar_tab(c, art, g, ev, body),
            TAB_SHOP => self.shop_rect = Some((x + crate::ui::PAD, top, w - 2 * crate::ui::PAD, y + h - top - 14)),
            _ => self.pass_tab(c, art, g, ev, body, out),
        }
        let _ = now;
        inside(ev, x, y, w, h)
    }

    fn missions_tab(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, (x, top, w, h): (i32, i32, i32, i32), out: &mut Vec<(u8, u8, u8)>) {
        use crate::ui::{ACTION_H, ACTION_W};
        let (small, body) = (&art.small, &art.body);
        let j = &g.journal.state;
        // Claiming, turning in and swapping happen at the Wayfinder (the server checks).
        let here = near(g);
        let bx = x + w - 26 - ACTION_W;
        let mut tip = None;
        // A reward as icon cells (REV-011), with the pass points after them.
        let mut rewards = |c: &mut Canvas, r: &jn::Reward, rx: i32, ry: i32, dim: bool| {
            let cells = reward_cells(r);
            let per = cells.len().max(1);
            if let Some(t) = reward_icons(c, art, ev, rx, ry, 26, per, 8, &cells, dim) {
                tip = Some(t);
            }
            if r.points > 0 {
                let t = format!("+{} pts", r.points);
                c.text(small, rx + cells.len().min(8) as i32 * 29 + 6, ry + 5, &t, MUTE);
            }
        };
        // The bonus row sits at the bottom and the missions share the room above it (Austin
        // 2026-12-18: lists stopped halfway down their windows).
        let bonus_y = (top + h - 14 - 48).max(top + j.missions.len() as i32 * 88);
        let pitch = ((bonus_y - 8 - top) / j.missions.len().max(1) as i32).clamp(88, 140);
        for (k, m) in j.missions.iter().enumerate() {
            let rh = pitch - 8;
            let ly = top + k as i32 * pitch;
            c.fill(x + crate::ui::PAD, ly, w - 2 * crate::ui::PAD, rh, PANEL_2);
            c.outline(x + crate::ui::PAD, ly, w - 2 * crate::ui::PAD, rh, if m.ready() { crate::ui::ACCENT } else { LINE });
            let ly = ly + (rh - 80) / 2;
            let done_color = if m.claimed { MUTE } else { FROST };
            c.text(body, x + 26, ly + 6, &clip_text(body, &mission_text(m, &g.content), bx - x - 40), done_color);
            let prog = format!("{} / {}", m.have.min(m.need), m.need);
            bar(c, x + 26, ly + 32, bx - x - 110, 12, m.have as u32, m.need as u32, if m.claimed { 0x3A5566 } else { HAZE });
            c.text(small, bx - 76, ly + 29, &prog, SOFT);
            rewards(c, &jn::mission_reward(m, j.band), x + 26, ly + 48, m.claimed);
            if m.claimed {
                c.text(small, bx + (ACTION_W - small.width("Done")) / 2, ly + 28, "Done", HAZE);
            } else if m.ready() {
                let room = jn::chest_room(&j.chest, &jn::mission_reward(m, j.band));
                if crate::ui::button_why_primary(c, small, ev, bx, ly + 23, ACTION_W, ACTION_H, "Claim", if !here { Some(AT_WAYFINDER) } else if !room { Some(CHEST_FULL) } else { None }) {
                    out.push((jn::OP_CLAIM, k as u8, 0));
                }
            } else {
                if m.handed_in() && crate::ui::button_why(c, small, ev, bx, ly + 6, ACTION_W, ACTION_H, "Turn in", (!here).then_some(AT_WAYFINDER)) {
                    out.push((jn::OP_TURN_IN, k as u8, 255));
                }
                let can_swap = here && j.rerolls < jn::REROLLS && m.have == 0;
                let why = if !here { Some(AT_WAYFINDER) } else if j.rerolls >= jn::REROLLS { Some("No swaps left today") } else if m.have > 0 { Some("Already started") } else { None };
                if crate::ui::button_why(c, small, ev, bx, ly + 40, ACTION_W, ACTION_H, "Swap mission", why.filter(|_| !can_swap)) {
                    out.push((jn::OP_REROLL, k as u8, 0));
                }
            }
        }
        let ly = bonus_y;
        // The bonus for all three.
        let ready = j.bonus_ready();
        c.fill(x + crate::ui::PAD, ly, w - 2 * crate::ui::PAD, 48, PANEL_2);
        c.outline(x + crate::ui::PAD, ly, w - 2 * crate::ui::PAD, 48, if ready { crate::ui::ACCENT } else { LINE });
        c.text(small, x + 26, ly + 6, "All three", if j.bonus { MUTE } else { FROST });
        let swaps = format!("Swaps left today: {}", jn::REROLLS.saturating_sub(j.rerolls));
        c.text(small, x + 26, ly + 26, &swaps, MUTE);
        rewards(c, &jn::BONUS, x + 26 + small.width(&swaps).max(small.width("All three")) + 18, ly + 11, j.bonus);
        if j.bonus {
            c.text(small, bx + (ACTION_W - small.width("Done")) / 2, ly + 16, "Done", HAZE);
        } else if crate::ui::button_why_primary(c, small, ev, bx, ly + 10, ACTION_W, ACTION_H, "Claim bonus", if !ready { Some("Finish all three first") } else if !here { Some(AT_WAYFINDER) } else if !jn::chest_room(&j.chest, &jn::BONUS) { Some(CHEST_FULL) } else { None }) {
            out.push((jn::OP_BONUS, 0, 0));
        }
        if let Some(t) = tip {
            crate::ui::text_tip(c, art, ev.mouse.0 + 14, ev.mouse.1 + 14, &t);
        }
    }

    fn calendar_tab(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, (x, top, w, _h): (i32, i32, i32, i32)) {
        let small = &art.small;
        let j = &g.journal.state;
        let days = if j.cal_month == jn::month_index(today()) { j.cal_days as usize } else { 0 };
        let note = format!("{days} / {} taken", jn::CALENDAR_DAYS);
        c.text(small, x + crate::ui::PAD, top, &clip_text(small, &note, w - 2 * crate::ui::PAD), SOFT);
        let (cols, cw, ch) = (7, (w - 2 * crate::ui::PAD - 6 * 6) / 7, 88);
        let mut tip = None;
        for d in 1..=jn::CALENDAR_DAYS {
            let k = d as i32 - 1;
            let (cx, cy) = (x + crate::ui::PAD + (k % cols) * (cw + 6), top + 24 + (k / cols) * (ch + 6));
            let taken = d <= days;
            let next = d == days + 1;
            c.fill(cx, cy, cw, ch, if taken { 0x14261A } else { PANEL_2 });
            c.outline(cx, cy, cw, ch, if next { GOLD } else if taken { 0x3E7A4A } else { LINE });
            c.text(small, cx + 6, cy + 4, &format!("Day {d}"), if taken { HAZE } else { FROST });
            let r = jn::cap_egg(jn::calendar_reward(d), g.workshop.eggs.guaranteed_top);
            // The day's reward as icons with amounts, two a row, names on hover.
            let cells = reward_cells(&jn::Reward { points: 0, ..r });
            let per = ((cw - 8 + 3) / 29).max(1) as usize;
            if let Some(t) = reward_icons(c, art, ev, cx + 5, cy + 24, 26, per, per * 2, &cells, false) {
                tip = Some(t);
            }
            if next {
                c.text(small, cx + cw - 6 - small.width("Next"), cy + 4, "Next", GOLD);
            }
            if taken {
                crate::ui::need_mark(c, cx + cw - 14, cy + 6, true);
            }
        }
        if let Some(t) = tip {
            crate::ui::text_tip(c, art, ev.mouse.0 + 14, ev.mouse.1 + 14, &t);
        }
    }

    fn pass_tab(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, (x, top, w, h): (i32, i32, i32, i32), out: &mut Vec<(u8, u8, u8)>) {
        use crate::ui::{ROW_H, ROW_W};
        let (small, body) = (&art.small, &art.body);
        let j = &g.journal.state;
        let tier = jn::pass_tier(j.points);
        let into = if tier >= jn::PASS_TIERS { jn::PASS_STEP } else { j.points % jn::PASS_STEP };
        c.text(body, x + crate::ui::PAD, top, &format!("Tier {tier} / {}", jn::PASS_TIERS), FROST);
        bar(c, x + 140, top + 6, 220, 12, into, jn::PASS_STEP, GOLD);
        c.text(small, x + 368, top + 3, &format!("{} / {} pts", into, jn::PASS_STEP), SOFT);
        let ends = jn::days_left_in_month(today());
        c.text(small, x + crate::ui::PAD, top + 26, &format!("Ends in {ends} day{}", if ends == 1 { "" } else { "s" }), MUTE);
        if j.premium {
            c.text(small, x + w - crate::ui::PAD - small.width("Premium pass active"), top + 3, "Premium pass active", PREMIUM);
        } else {
            let label = format!("Premium {}", item::short_gold(jn::PASS_PRICE));
            if crate::ui::button_why(c, small, ev, x + w - crate::ui::PAD - crate::ui::ACTION_W, top - 2, crate::ui::ACTION_W, crate::ui::ACTION_H, &label, if j.season == 0 { Some("No pass this month yet") } else if g.gold() < jn::PASS_PRICE { Some("Not enough gold") } else { None }) {
                out.push((jn::OP_PASS_BUY, 0, 0));
            }
        }
        let ly0 = top + 48;
        let (col_free, col_prem) = (x + 50, x + 50 + (w - 64) / 2);
        let colw = (w - 64) / 2 - 8;
        c.text(small, col_free, ly0, "Free", SOFT);
        c.text(small, col_prem, ly0, "Premium", PREMIUM);
        // Eight tiers a page, rows tall enough for 32 px reward icons (REV-013).
        let (per, rh) = (8, 36);
        let mut tip = None;
        let pages = jn::PASS_TIERS.div_ceil(per);
        self.page = self.page.min(pages - 1);
        for row in 0..per {
            let t = self.page * per + row + 1;
            if t > jn::PASS_TIERS {
                break;
            }
            let ry = ly0 + 20 + row as i32 * (rh + 4);
            let reached = tier >= t;
            c.text(small, x + 16, ry + (rh - small.line) / 2, &format!("{t:>2}"), if reached { GOLD } else { MUTE });
            for (premium, cx, bits) in [(false, col_free, j.free), (true, col_prem, j.prem)] {
                let taken = bits & (1 << (t - 1)) != 0;
                let r = jn::cap_egg(jn::pass_reward(t, premium), g.workshop.eggs.guaranteed_top);
                // Three states, each with its own word or control, not colour alone (REV-011):
                // claimed (tick + "Claimed"), claimable (gold edge + Claim), locked (faded + why).
                let claimable = !taken && reached && (!premium || j.premium);
                let locked = !taken && !claimable;
                // Locked rows sink (a recessed well), reachable ones stand up (UI-007).
                if locked {
                    crate::skin::slot(c, cx, ry, colw, rh, false);
                } else {
                    c.fill(cx, ry, colw, rh, if taken { 0x14261A } else { 0x2A2410 });
                    c.outline(cx, ry, colw, rh, if claimable { GOLD } else { LINE });
                }
                let cells = reward_cells(&jn::Reward { points: 0, ..r });
                // The state's own area at the row's right, wide enough for its widest word
                // ("Claimed" with its tick) plus padding, so nothing runs past the row (Austin
                // 2026-12-16: "Claimed" clipped outside the boundary).
                let sw = (small.width("Claimed") + 18).max(ROW_W);
                let per = ((colw - sw - 2 * crate::ui::SP_M) / 35).max(1) as usize;
                if let Some(t) = reward_icons(c, art, ev, cx + 2, ry + 2, 32, per, per, &cells, locked) {
                    tip = Some(t);
                }
                let bx = cx + colw - sw - crate::ui::SP_M;
                if taken {
                    let tx = bx + (sw - small.width("Claimed") - 16) / 2;
                    crate::ui::need_mark(c, tx, ry + rh / 2 - 6, true);
                    c.text(small, tx + 16, ry + (rh - small.line) / 2, "Claimed", HAZE);
                } else if claimable {
                    let why = (!jn::chest_room(&j.chest, &r)).then_some(CHEST_FULL);
                    if crate::ui::button_why_primary(c, small, ev, bx + (sw - ROW_W) / 2, ry + (rh - ROW_H) / 2, ROW_W, ROW_H, "Claim", why) {
                        out.push((jn::OP_PASS_CLAIM, t as u8, premium as u8));
                    }
                } else {
                    // A padlock instead of "Locked" on every row; the reason on hover.
                    let why = if premium && !j.premium && reached { "Needs the premium pass".to_string() } else { format!("Reach tier {t}") };
                    let (lx, ly) = (bx + (sw - 9) / 2, ry + (rh - 11) / 2);
                    crate::ui::lock_icon(c, lx, ly, MUTE);
                    if crate::ui::inside(ev, bx, ry, sw, rh) {
                        tip = Some(why);
                    }
                }
            }
        }
        if let Some(t) = tip {
            crate::ui::text_tip(c, art, ev.mouse.0 + 14, ev.mouse.1 + 14, &t);
        }
        let fy = top + h - 40;
        use crate::ui::{ACTION_H, ACTION_W};
        if button(c, small, ev, x + crate::ui::PAD, fy, ACTION_W, ACTION_H, "< Tiers", self.page > 0) {
            self.page -= 1;
        }
        let label = format!("Tiers {}-{}", self.page * per + 1, ((self.page + 1) * per).min(jn::PASS_TIERS));
        c.text(small, x + (w - small.width(&label)) / 2, fy + (ACTION_H - small.line) / 2, &label, SOFT);
        if button(c, small, ev, x + w - crate::ui::PAD - ACTION_W, fy, ACTION_W, ACTION_H, "Tiers >", self.page + 1 < pages) {
            self.page += 1;
        }
    }
}

/// A pass reward is waiting to be claimed.
pub fn pass_waiting(g: &Game) -> bool {
    let j = &g.journal.state;
    (1..=jn::pass_tier(j.points)).any(|t| j.free & (1 << (t - 1)) == 0 || j.premium && j.prem & (1 << (t - 1)) == 0)
}

/// The world event's banner at the top of the view: only in the boss's own realm, and only
/// until the boss itself is in sight (then its health bar takes over, with the time left), and
/// not while another boss's health bar is up (Austin: no UI over UI).
/// Just the name, health and time left (Austin, 2026-12-13).
/// A server announcement or the restart countdown hides it while it stands.
pub fn banner(c: &mut Canvas, art: &Art, g: &Game, view_w: i32, now: f64) {
    if !banner_wanted(g) || crate::restart::taken(g, now) {
        return;
    }
    let e = &g.journal.event;
    let name = &g.content.monster(e.boss).name;
    // A compact plate at the top: the boss's name and time left, its health as a bar in the
    // season's colour.
    let color = jn::SEASON_COLORS[e.season as usize % jn::SEASON_COLORS.len()];
    let left = clock(g.journal.event_left(now));
    let small = &art.small;
    let tw = (small.width(name) + small.width(&left) + 40).max(240);
    let (x, y, h) = ((view_w - tw) / 2, 30, 34);
    crate::skin::boxed(c, x, y, tw, h);
    c.text(small, x + 10, y + 4, name, FROST);
    c.text(small, x + tw - 10 - small.width(&left), y + 4, &left, MUTE);
    let (bx, by, bw) = (x + 10, y + h - 10, tw - 20);
    c.fill(bx, by, bw, 4, 0x1A222C);
    c.fill(bx, by, bw * e.hp_pct.min(100) as i32 / 100, 4, color);
}

/// True when the world event's banner would show (see `banner`).
pub fn banner_wanted(g: &Game) -> bool {
    let e = &g.journal.event;
    e.active && g.journal.have && g.inside().is_none() && g.map.realm_of(g.pos) == Some(e.realm as usize) && !event_boss_seen(g) && !g.boss_in_sight()
}

/// True when the world event's boss is among the things you can see.
pub fn event_boss_seen(g: &Game) -> bool {
    let e = &g.journal.event;
    e.active && g.ents.iter().any(|(id, en)| *id & lw_protocol::MONSTER_BIT != 0 && lw_protocol::EntityRec { id: *id, x: 0, y: 0, bits: en.bits, ext: en.ext }.kind() == e.boss)
}

/// The time the world event has left, as the boss bar shows it: "17:39".
pub fn event_clock(g: &Game, now: f64) -> String {
    clock(g.journal.event_left(now))
}

/// The star button under the gold counter that opens the hub (UX-017). A dot when a pass
/// reward waits; the name on hover. True when clicked.
pub fn star_button(c: &mut Canvas, art: &Art, g: &Game, ev: &Events) -> bool {
    const STAR: [&str; 9] = ["....#....", "....#....", "...###...", "#########", ".#######.", "..#####..", "..##.##..", ".##...##.", ".#.....#."];
    let (x, y, s) = (8, 26, 24);
    let on = g.journal.have;
    let hot = on && inside(ev, x, y, s, s);
    crate::skin::get().frame(c, if hot { crate::skin::Frame::ButtonHot } else { crate::skin::Frame::Button }, x, y, s, s);
    let col = if !on { 0x3D4E5E } else if hot { 0xFFE89A } else { GOLD };
    for (r, row) in STAR.iter().enumerate() {
        for (k, ch) in row.bytes().enumerate() {
            if ch == b'#' {
                c.fill(x + 3 + k as i32 * 2, y + 3 + r as i32 * 2, 2, 2, col);
            }
        }
    }
    if on && pass_waiting(g) {
        c.fill(x + s - 7, y + 2, 5, 5, 0xFF5A2A);
    }
    if hot {
        let t = "Rewards";
        crate::ui::text_tip(c, art, x + s + 6, y + 3, t);
    }
    hot && ev.click
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UIA-14: a count badge and its 1 px outline stay inside the cell's border.
    #[test]
    fn reward_badges_stay_inside_their_cell() {
        for s in [26, 32] {
            for w in [6, 12, 18, s - 4] {
                let (bx, by) = badge_at(w, 17, 100, 50, s);
                assert!(bx - 1 > 100 && bx + w + 1 < 100 + s, "s {s} w {w}: x {bx}");
                // The digits end 3 px above the line's bottom (descender room).
                assert!(by + 17 - 3 + 1 < 50 + s, "s {s}: y {by}");
            }
        }
    }
}
