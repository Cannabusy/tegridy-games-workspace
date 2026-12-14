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
use crate::ui::{button, clip_text, inside, ACCENT, FROST, HAZE, LINE, MUTE, PANEL, PANEL_2, RESIN, SOFT};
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
const GOLD: u32 = 0xFFD36A;
const PREMIUM: u32 = 0xFFB347;

/// What the client knows: the account's journey and the world event, and when it arrived.
#[derive(Default)]
pub struct Journal {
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
        let note = (self.have && j.cal_last != self.state.cal_last && j.cal_days > 0).then(|| format!("Login reward, day {}: {}", j.cal_days, jn::describe(&jn::calendar_reward(j.cal_days as usize))));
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
    let s = secs.max(0.0) as u32;
    format!("{}:{:02}", s / 60, s % 60)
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
        jn::M_BRING => format!("Bring {} {}", m.need, lw_shared::item::MATERIAL_NAMES[m.target as usize % 3].to_lowercase()),
        jn::M_GEAR => format!("Bring a tier {}+ weapon, ability, armour or ring", m.target),
        jn::M_CLEAR => format!("Clear {} x{}", content.dungeon(m.target as u8).name, m.need),
        _ => "No mission".to_string(),
    }
}

/// Words in lines no wider than `w`.
fn wrap(font: &lw_draw::gfx::Font, s: &str, w: i32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in s.split_whitespace() {
        match lines.last_mut() {
            Some(l) if font.width(&format!("{l} {word}")) <= w => {
                l.push(' ');
                l.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

pub fn bar(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, have: u32, need: u32, color: u32) {
    c.fill(x, y, w, h, 0x07111A);
    let k = if need == 0 { 0 } else { (have.min(need) as i64 * (w - 2) as i64 / need as i64) as i32 };
    c.fill(x + 1, y + 1, k, h - 2, color);
    c.outline(x, y, w, h, LINE);
}

pub fn frame(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, h: i32, title: &str, accent: u32) -> bool {
    c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 120);
    c.fill(x, y, w, h, PANEL);
    c.outline(x, y, w, h, LINE);
    c.fill(x, y, w, 3, accent);
    c.text(&art.body, x + 14, y + 12, title, FROST);
    button(c, &art.small, ev, x + w - 36, y + 10, 24, 22, "X", true)
}

/// The windows: the Wayfinder's missions, and the pass with its calendar.
#[derive(Default)]
pub struct Windows {
    pub missions: bool,
    pub pass: bool,
    /// The pass window's tab: false the pass, true the calendar; and its page of ten tiers.
    calendar: bool,
    page: usize,
    /// The account's record (Esc menu).
    pub record: crate::record::Window,
}

impl Windows {
    pub fn any(&self) -> bool {
        self.missions || self.pass || self.record.open
    }

    pub fn space(&mut self) {
        self.missions = !self.missions;
        self.record.open = false;
    }

    pub fn open_pass(&mut self, calendar: bool) {
        self.pass = true;
        self.calendar = calendar;
        self.missions = false;
        self.record.open = false;
    }

    pub fn open_record(&mut self) {
        (self.missions, self.pass) = (false, false);
        self.record.open = true;
    }

    /// Esc closes a window. True if it did.
    pub fn esc(&mut self) -> bool {
        let was = self.any();
        self.missions = false;
        self.pass = false;
        self.record.open = false;
        was
    }

    /// The Wayfinder's prompt and windows. Returns actions to send (`ACT_JOURNEY + op`, a, b)
    /// and whether the mouse is over a window.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, now: f64) -> (Vec<(u8, u8, u8)>, bool) {
        let mut out = Vec::new();
        let mut over = false;
        let vh = c.h as i32;
        if !near(g) {
            self.missions = false;
        } else if !self.any() {
            let p = "Space   Speak to the Wayfinder";
            let tw = art.body.width(p) + 28;
            let (x, y) = crate::chat::prompt_at(view_w, vh, tw, 36);
            c.panel(x, y, tw, 36, PANEL, ACCENT);
            c.text(&art.body, x + 14, y + 6, p, FROST);
        }
        if self.missions {
            over |= self.missions_window(c, art, g, ev, view_w, &mut out);
        }
        if self.pass {
            over |= self.pass_window(c, art, g, ev, view_w, now, &mut out);
        }
        if self.record.open {
            over |= self.record.frame(c, art, g, ev, view_w, now);
        }
        (out, over)
    }

    fn missions_window(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, out: &mut Vec<(u8, u8, u8)>) -> bool {
        let (small, body) = (&art.small, &art.body);
        let j = &g.journal.state;
        let (w, h) = (560, 392);
        let (x, y) = ((view_w - w) / 2, (c.h as i32 - h) / 2 - 30);
        if frame(c, art, ev, x, y, w, h, "Daily Missions", ACCENT) {
            self.missions = false;
        }
        let reset = format!("New missions in {}", until_midnight());
        c.text(small, x + w - 48 - small.width(&reset), y + 16, &reset, MUTE);
        let mut ly = y + 44;
        for (k, m) in j.missions.iter().enumerate() {
            let rh = 74;
            c.fill(x + 12, ly, w - 24, rh, PANEL_2);
            c.outline(x + 12, ly, w - 24, rh, if m.ready() { GOLD } else { LINE });
            let done_color = if m.claimed { MUTE } else { FROST };
            c.text(body, x + 24, ly + 6, &clip_text(body, &mission_text(m, &g.content), w - 190), done_color);
            let prog = format!("{} / {}", m.have.min(m.need), m.need);
            bar(c, x + 24, ly + 32, w - 290, 12, m.have as u32, m.need as u32, if m.claimed { 0x3A5566 } else { HAZE });
            c.text(small, x + w - 258, ly + 29, &prog, SOFT);
            let reward = format!("Reward: {}", jn::describe(&jn::mission_reward(m, j.band)));
            c.text(small, x + 24, ly + 50, &clip_text(small, &reward, w - 190), RESIN);
            // Buttons on the right.
            let bx = x + w - 150;
            if m.claimed {
                c.text(small, bx + 30, ly + 28, "Done", HAZE);
            } else if m.ready() {
                if button(c, small, ev, bx, ly + 22, 124, 28, "Claim", true) {
                    out.push((jn::OP_CLAIM, k as u8, 0));
                }
            } else {
                if m.handed_in() && button(c, small, ev, bx, ly + 8, 124, 26, "Turn in", true) {
                    out.push((jn::OP_TURN_IN, k as u8, 255));
                }
                let can_swap = j.rerolls < jn::REROLLS && m.have == 0;
                if button(c, small, ev, bx, ly + 40, 124, 26, "Swap mission", can_swap) {
                    out.push((jn::OP_REROLL, k as u8, 0));
                }
            }
            ly += rh + 8;
        }
        // The bonus for all three.
        let ready = j.bonus_ready();
        c.fill(x + 12, ly, w - 24, 44, PANEL_2);
        c.outline(x + 12, ly, w - 24, 44, if ready { GOLD } else { LINE });
        let line = format!("All three: {}", jn::describe(&jn::BONUS));
        c.text(small, x + 24, ly + 6, &clip_text(small, &line, w - 190), if j.bonus { MUTE } else { RESIN });
        let swaps = format!("Swaps left today: {}", jn::REROLLS.saturating_sub(j.rerolls));
        c.text(small, x + 24, ly + 24, &swaps, MUTE);
        if j.bonus {
            c.text(small, x + w - 120, ly + 14, "Done", HAZE);
        } else if button(c, small, ev, x + w - 150, ly + 8, 124, 28, "Claim bonus", ready) {
            out.push((jn::OP_BONUS, 0, 0));
        }
        // To the pass.
        let tier = jn::pass_tier(j.points);
        let pass = format!("Battle pass: tier {tier} / {}", jn::PASS_TIERS);
        c.text(small, x + 14, y + h - 32, &pass, SOFT);
        if button(c, small, ev, x + w - 160, y + h - 38, 146, 28, "Open battle pass", true) {
            self.open_pass(false);
        }
        inside(ev, x, y, w, h)
    }

    #[allow(clippy::too_many_arguments)]
    fn pass_window(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, now: f64, out: &mut Vec<(u8, u8, u8)>) -> bool {
        let (small, body) = (&art.small, &art.body);
        let j = &g.journal.state;
        let (w, h) = (640, 476);
        let (x, y) = ((view_w - w) / 2, (c.h as i32 - h) / 2 - 10);
        let month = if j.season != 0 { jn::month_name(j.season) } else { jn::month_name(jn::month_index(today())) };
        if frame(c, art, ev, x, y, w, h, &format!("{month}"), GOLD) {
            self.pass = false;
        }
        // Tabs.
        let tw = 140;
        for (k, name) in ["Battle Pass", "Login Calendar"].iter().enumerate() {
            let tx = x + w - 60 - (2 - k as i32) * (tw + 6);
            let on = self.calendar == (k == 1);
            c.fill(tx, y + 10, tw, 24, if on { 0x1A2A38 } else { PANEL_2 });
            c.outline(tx, y + 10, tw, 24, if on { GOLD } else { LINE });
            c.text(small, tx + (tw - small.width(name)) / 2, y + 14, name, if on { FROST } else { MUTE });
            if ev.click && inside(ev, tx, y + 10, tw, 24) {
                self.calendar = k == 1;
            }
        }
        let top = y + 46;
        if self.calendar {
            let days = if j.cal_month == jn::month_index(today()) { j.cal_days as usize } else { 0 };
            let note = format!("{days} / {} taken", jn::CALENDAR_DAYS);
            c.text(small, x + 14, top, &clip_text(small, &note, w - 28), SOFT);
            let (cols, cw, ch) = (7, (w - 28 - 6 * 6) / 7, 88);
            for d in 1..=jn::CALENDAR_DAYS {
                let k = d as i32 - 1;
                let (cx, cy) = (x + 14 + (k % cols) * (cw + 6), top + 24 + (k / cols) * (ch + 6));
                let taken = d <= days;
                let next = d == days + 1;
                c.fill(cx, cy, cw, ch, if taken { 0x14261A } else { PANEL_2 });
                c.outline(cx, cy, cw, ch, if next { GOLD } else if taken { 0x3E7A4A } else { LINE });
                c.text(small, cx + 6, cy + 4, &format!("Day {d}"), if taken { HAZE } else { FROST });
                let r = jn::calendar_reward(d);
                let mut ly = cy + 22;
                c.text(small, cx + 6, ly, &format!("{} gold", item::short_gold(r.gold)), RESIN);
                ly += 16;
                if r.item != 0 || r.mats.iter().any(|&n| n > 0) {
                    let extra = jn::describe(&jn::Reward { gold: 0, points: 0, ..r });
                    for part in wrap(small, &extra.replace(", ", " "), cw - 10).iter().take(3) {
                        c.text(small, cx + 6, ly, part, SOFT);
                        ly += 16;
                    }
                }
                if taken {
                    c.text(small, cx + cw - 16, cy + 4, "v", HAZE);
                }
            }
            return inside(ev, x, y, w, h);
        }
        // The pass: progress, premium, then ten tiers a page.
        let tier = jn::pass_tier(j.points);
        let into = if tier >= jn::PASS_TIERS { jn::PASS_STEP } else { j.points % jn::PASS_STEP };
        c.text(body, x + 14, top, &format!("Tier {tier} / {}", jn::PASS_TIERS), FROST);
        bar(c, x + 140, top + 6, 220, 12, into, jn::PASS_STEP, GOLD);
        c.text(small, x + 368, top + 3, &format!("{} / {} pts", into, jn::PASS_STEP), SOFT);
        let ends = jn::days_left_in_month(today());
        c.text(small, x + 14, top + 26, &format!("Ends in {ends} day{}", if ends == 1 { "" } else { "s" }), MUTE);
        if j.premium {
            c.text(small, x + w - 170, top + 3, "Premium pass active", PREMIUM);
        } else {
            let label = format!("Premium: {} gold", item::short_gold(jn::PASS_PRICE));
            if button(c, small, ev, x + w - 190, top - 2, 176, 28, &label, g.me.gold as i64 >= jn::PASS_PRICE && j.season != 0) {
                out.push((jn::OP_PASS_BUY, 0, 0));
            }
        }
        let ly0 = top + 50;
        let (col_free, col_prem) = (x + 70, x + 70 + (w - 84) / 2);
        let colw = (w - 84) / 2 - 8;
        c.text(small, col_free, ly0, "Free", SOFT);
        c.text(small, col_prem, ly0, "Premium", PREMIUM);
        let per = 10;
        let pages = jn::PASS_TIERS.div_ceil(per);
        self.page = self.page.min(pages - 1);
        for row in 0..per {
            let t = self.page * per + row + 1;
            if t > jn::PASS_TIERS {
                break;
            }
            let ry = ly0 + 20 + row as i32 * 28;
            let reached = tier >= t;
            c.text(small, x + 16, ry + 5, &format!("{t:>2}"), if reached { GOLD } else { MUTE });
            for (premium, cx, bits) in [(false, col_free, j.free), (true, col_prem, j.prem)] {
                let taken = bits & (1 << (t - 1)) != 0;
                let r = jn::pass_reward(t, premium);
                c.fill(cx, ry, colw, 24, if taken { 0x14261A } else { PANEL_2 });
                c.outline(cx, ry, colw, 24, LINE);
                let text = jn::describe(&jn::Reward { points: 0, ..r });
                c.text(small, cx + 6, ry + 4, &clip_text(small, &text, colw - 84), if premium && !j.premium { MUTE } else { SOFT });
                if taken {
                    c.text(small, cx + colw - 52, ry + 4, "Taken", HAZE);
                } else if button(c, small, ev, cx + colw - 72, ry + 2, 68, 20, "Claim", reached && (!premium || j.premium)) {
                    out.push((jn::OP_PASS_CLAIM, t as u8, premium as u8));
                }
            }
        }
        let fy = y + h - 36;
        if button(c, small, ev, x + 14, fy, 90, 26, "< Tiers", self.page > 0) {
            self.page -= 1;
        }
        let label = format!("Tiers {}-{}", self.page * per + 1, ((self.page + 1) * per).min(jn::PASS_TIERS));
        c.text(small, x + (w - small.width(&label)) / 2, fy + 5, &label, SOFT);
        if button(c, small, ev, x + w - 104, fy, 90, 26, "Tiers >", self.page + 1 < pages) {
            self.page += 1;
        }
        let _ = now;
        inside(ev, x, y, w, h)
    }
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
    let line = format!("{name}   {}%   {}", e.hp_pct, clock(g.journal.event_left(now)));
    let color = jn::SEASON_COLORS[e.season as usize % jn::SEASON_COLORS.len()];
    let tw = art.small.width(&line) + 24;
    let x = (view_w - tw) / 2;
    let y = 30;
    c.shade(x, y, tw, 22, 0x000000, 140);
    c.fill(x, y, tw, 2, color);
    c.text(&art.small, x + 12, y + 3, &line, color);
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

/// The small Pass button under the gold counter. True when clicked.
pub fn pass_button(c: &mut Canvas, art: &Art, g: &Game, ev: &Events) -> bool {
    let j = &g.journal.state;
    let waiting = (1..=jn::pass_tier(j.points)).any(|t| j.free & (1 << (t - 1)) == 0 || j.premium && j.prem & (1 << (t - 1)) == 0);
    let label = if waiting { "Pass !" } else { "Pass" };
    button(c, &art.small, ev, 8, 26, 64, 20, label, g.journal.have)
}
