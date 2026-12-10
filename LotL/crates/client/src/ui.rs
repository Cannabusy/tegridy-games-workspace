//! Screens and panels: the login and class screen, and the in-game sidebar.
//! Immediate mode: each is drawn, and reacts to the mouse, in one call per frame.
//! Colours follow the Blue Dream palette of the house UI kit.

use crate::assets::{Art, CLASS_COLOR, TILE_COLOR};
use crate::game::{Game, Here};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Font, Look};
use lw_draw::platform::*;
use lw_shared::content::{IDLE, RUN};
use crate::render::{View, TIER_COLOR};
use lw_protocol::{EntityRec, MONSTER_BIT, SELF_COMBAT, SELF_PVP};
use lw_shared::class::*;
use lw_shared::dungeon;
use lw_shared::fx::ONE;
use lw_shared::item::{self, AT_BAG, AT_PACK};
use lw_shared::terrain::TILE_NAMES;

pub const BG: u32 = 0x04080D;
pub const PANEL: u32 = 0x0A121A;
pub const PANEL_2: u32 = 0x101B26;
pub const LINE: u32 = 0x1C2D3D;
pub const ACCENT: u32 = 0x5FD4FF;
pub const HAZE: u32 = 0x9DFF7A;
pub const RESIN: u32 = 0xFFE066;
pub const EMBER: u32 = 0xFF5A2A;
pub const FROST: u32 = 0xE8F4FC;
pub const MUTE: u32 = 0x7F97AA;
pub const SOFT: u32 = 0xB6CAD8;

/// Width of the sidebar. The world is drawn in what is left of the window.
pub const SIDEBAR: i32 = 250;

fn inside(ev: &Events, x: i32, y: i32, w: i32, h: i32) -> bool {
    ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h
}

/// A button. Returns true on the frame it is clicked.
pub fn button(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) -> bool {
    let hot = enabled && inside(ev, x, y, w, h);
    c.fill(x, y, w, h, if hot { 0x163247 } else { PANEL_2 });
    c.outline(x, y, w, h, if hot { ACCENT } else { LINE });
    c.text(font, x + (w - font.width(label)) / 2, y + (h - font.line) / 2, label, if !enabled { 0x3D4E5E } else if hot { FROST } else { SOFT });
    hot && ev.click
}

fn bar(c: &mut Canvas, font: &Font, x: i32, y: i32, w: i32, h: i32, value: u32, max: u32, color: u32, label: &str) {
    c.fill(x, y, w, h, 0x060B11);
    c.fill(x, y, (w as i64 * value.min(max) as i64 / max.max(1) as i64) as i32, h, color);
    c.outline(x, y, w, h, LINE);
    if !label.is_empty() {
        c.label(font, x + (w - font.width(label)) / 2, y + (h - font.line) / 2, label, FROST);
    }
}

// ---- Login -----------------------------------------------------------------------------------

pub struct Login {
    pub name: String,
    pub server: String,
    pub class: u8,
    /// 0: the name field has the keyboard. 1: the server field.
    pub focus: u8,
    pub error: String,
}

fn field(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, label: &str, value: &str, focused: bool, now: f64) -> bool {
    c.text(&art.small, x, y, label, MUTE);
    c.fill(x, y + 20, w, 34, 0x060B11);
    c.outline(x, y + 20, w, 34, if focused { ACCENT } else { LINE });
    let tw = c.text(&art.body, x + 10, y + 26, value, FROST);
    if focused && (now * 2.0) as i64 % 2 == 0 {
        c.fill(x + 12 + tw, y + 27, 2, 20, ACCENT);
    }
    ev.click && inside(ev, x, y + 20, w, 34)
}

/// The login and class screen. Returns true when the player asks to enter.
pub fn login(c: &mut Canvas, art: &Art, ev: &Events, st: &mut Login, now: f64) -> bool {
    c.fill(0, 0, c.w as i32, c.h as i32, BG);
    let (w, h) = (c.w as i32, c.h as i32);
    let cx = w / 2;
    let top = (h - 640).max(0) / 2;
    let title = "LIVINGWORLD";
    c.text(&art.title, cx - art.title.width(title) / 2, top + 8, title, ACCENT);

    if ev.hit(KEY_TAB) {
        st.focus ^= 1;
    }
    let target = if st.focus == 0 { &mut st.name } else { &mut st.server };
    for &ch in &ev.text {
        let ok = if st.focus == 0 { ch.is_ascii_alphanumeric() || ch == '_' || ch == '-' } else { ch.is_ascii_graphic() };
        if ok && target.len() < if st.focus == 0 { 16 } else { 48 } {
            target.push(ch);
        }
    }
    if ev.hit(KEY_BACK) {
        target.pop();
    }
    let fw = 300;
    if field(c, art, ev, cx - fw - 10, top + 66, fw, "NAME", &st.name, st.focus == 0, now) {
        st.focus = 0;
    }
    if field(c, art, ev, cx + 10, top + 66, fw, "SERVER", &st.server, st.focus == 1, now) {
        st.focus = 1;
    }

    // One card per class: the character itself, what it wields, what its ability does, and
    // its stats as bars against the best of the four.
    let cards = PLAYABLE.len() as i32;
    let (cw, ch, gap) = (236.min((w - 60) / 4), 396, 12);
    let x0 = cx - (cards * cw + (cards - 1) * gap) / 2;
    let best: [u16; STAT_COUNT] = std::array::from_fn(|k| CLASSES.iter().map(|d| d.base[k]).max().unwrap_or(1));
    for (card, &id) in PLAYABLE.iter().enumerate() {
        let (i, def) = (id as usize, &CLASSES[id as usize]);
        let (x, y) = (x0 + card as i32 * (cw + gap), top + 138);
        let chosen = st.class as usize == i;
        let hot = inside(ev, x, y, cw, ch);
        c.fill(x, y, cw, ch, if chosen { 0x10202E } else { PANEL });
        c.outline(x, y, cw, ch, if chosen { CLASS_COLOR[i] } else if hot { MUTE } else { LINE });
        if chosen {
            c.fill(x, y, cw, 3, CLASS_COLOR[i]);
        }
        // The chosen class walks on the spot; the others stand.
        c.disc((x + cw / 2) as f32, (y + 118) as f32, 34.0, 0x000000, 70);
        art.atlas.draw(c, art.class_skin(i as u8), if chosen { RUN } else { IDLE }, 16384, At::Time(now), x + cw / 2, y + 112, &Look::PLAIN);
        c.text(&art.body, x + (cw - art.body.width(def.name)) / 2, y + 138, def.name, CLASS_COLOR[i]);
        let mut line = String::new();
        let mut ty = y + 164;
        for word in def.blurb.split(' ') {
            if art.small.width(&line) + art.small.width(word) > cw - 30 {
                c.text(&art.small, x + (cw - art.small.width(line.trim_end())) / 2, ty, line.trim_end(), SOFT);
                ty += 17;
                line.clear();
            }
            line += word;
            line.push(' ');
        }
        c.text(&art.small, x + (cw - art.small.width(line.trim_end())) / 2, ty, line.trim_end(), SOFT);
        for (row, (icon, head, sub)) in [
            (item::weapon(i as u8, 0), def.weapon.name.to_string(), format!("{} shot{}, reach {:.1}", def.weapon.shots, if def.weapon.shots > 1 { "s" } else { "" }, def.weapon.range(&art.content) as f32 / ONE as f32)),
            (item::ability(i as u8, 0), format!("{}: {}", def.ability.item, def.ability.name), def.ability.what.to_string()),
        ]
        .into_iter()
        .enumerate()
        {
            let ry = y + 206 + row as i32 * 44;
            c.fill(x + 12, ry, 38, 38, 0x060B11);
            c.outline(x + 12, ry, 38, 38, LINE);
            if let Some(sprite) = art.icon(icon) {
                c.blit(sprite, x + 31, ry + 19, &Look::PLAIN);
            }
            c.text(&art.small, x + 58, ry + 2, &head, FROST);
            c.text(&art.small, x + 58, ry + 19, &sub, MUTE);
        }
        for (k, name) in STAT_NAMES.iter().enumerate() {
            let (sx, sy) = (x + 14 + (k as i32 % 2) * (cw / 2 - 8), y + 300 + (k as i32 / 2) * 22);
            c.text(&art.small, sx, sy, name, MUTE);
            let bw = cw / 2 - 62;
            c.fill(sx + 34, sy + 6, bw, 6, 0x060B11);
            c.fill(sx + 34, sy + 6, (bw * def.base[k] as i32 / best[k].max(1) as i32).max(if def.base[k] > 0 { 2 } else { 0 }), 6, CLASS_COLOR[i]);
        }
        if hot && ev.click {
            st.class = i as u8;
        }
    }

    let (bw, by) = (260, top + 552);
    let ready = !st.name.is_empty() && !st.server.is_empty();
    let go = button(c, &art.body, ev, cx - bw / 2, by, bw, 44, "Enter the lobby", ready) || (ready && ev.hit(KEY_ENTER));
    if !st.error.is_empty() {
        c.text(&art.body, cx - art.body.width(&st.error) / 2, by + 54, &st.error, EMBER);
    }
    let hint = "WASD move   Q E turn the camera   Mouse aim   Click attack   Space ability, or portal when at one   R recall   F potion   Esc menu";
    c.text(&art.small, cx - art.small.width(hint) / 2, h - 28, hint, MUTE);
    go
}

// ---- In the world ----------------------------------------------------------------------------

pub struct Meter {
    pub fps: f32,
    pub frame_ms: f32,
    pub worst_ms: f32,
    pub kbps: f32,
    pub sprites: usize,
    pub bullets: usize,
}

/// What the sidebar remembers between frames.
#[derive(Default)]
pub struct Hud {
    /// The slot an item is being dragged from.
    drag: Option<u8>,
    was_down: bool,
    last_click: (u8, f64),
    /// The performance panel is showing.
    pub detail: bool,
    /// The mouse is over the sidebar or carrying an item: a click is not an attack.
    pub busy: bool,
    /// When R was last pressed while the combat timer still ran.
    pub denied_at: f64,
}

pub enum Act {
    Move(u8, u8),
    Use(u8),
}

fn held(g: &Game, at: u8) -> u8 {
    match at {
        0..AT_PACK => g.equip[at as usize],
        AT_PACK..AT_BAG => g.pack[(at - AT_PACK) as usize],
        _ => g.bag_here().map_or(0, |b| b.items[(at - AT_BAG) as usize]),
    }
}

/// The in-game display: the sidebar (map, vitals, stats, what you wear and carry, loot), and
/// over the world only what the moment needs: a portal prompt, a boss's health, death.
pub fn hud(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, m: &Meter, st: &mut Hud, view: &View, now: f64, autofire: bool) -> Vec<Act> {
    let mut acts = Vec::new();
    let (small, body) = (&art.small, &art.body);
    let me = &g.me;
    let def = class(g.class);
    let (x0, h) = (c.w as i32 - SIDEBAR, c.h as i32);
    let (x, w) = (x0 + 12, SIDEBAR - 24);
    c.fill(x0, 0, SIDEBAR, h, PANEL);
    c.fill(x0, 0, 1, h, LINE);

    // The map around you, north up: ground, camps and lairs, portals, who is near.
    let (mw, mh, my) = (w, 168, 12);
    let p = g.me_at(1.0);
    for by in 0..mh / 2 {
        for bx in 0..mw / 2 {
            let (tx, ty) = ((p.0 as i32) + bx - mw / 4, (p.1 as i32) + by - mh / 4);
            c.fill(x + bx * 2, my + by * 2, 2, 2, TILE_COLOR[g.map.seen(tx, ty, g.inside()) as usize % TILE_COLOR.len()]);
        }
    }
    let dot = |c: &mut Canvas, wx: f32, wy: f32, s: i32, col: u32| {
        let (px, py) = (x + mw / 2 + ((wx - p.0) * 2.0) as i32, my + mh / 2 + ((wy - p.1) * 2.0) as i32);
        if px > x + 2 && px < x + mw - 2 && py > my + 2 && py < my + mh - 2 {
            c.fill(px - s / 2, py - s / 2, s, s, col);
        }
    };
    for &(cx, cy, tier) in g.camps.iter().filter(|_| g.inside().is_none()) {
        dot(c, cx, cy, if tier == 6 { 6 } else { 3 }, TIER_COLOR[(tier as usize).clamp(1, 6) - 1]);
    }
    let past = g.past_tick(now);
    for (&id, e) in &g.ents {
        let at = e.at(past);
        dot(c, at.0, at.1, 2, if id & MONSTER_BIT != 0 { 0xE0483C } else { CLASS_COLOR[(e.bits >> 5 & 3) as usize] });
    }
    for portal in g.portals.iter().filter(|_| g.inside().is_none()) {
        dot(c, portal.x, portal.y, 6, g.content.dungeon(portal.dungeon).color);
    }
    let gate = g.inside().map_or(g.map.portal(), |slot| g.map.pockets[slot].entrance);
    dot(c, gate.x as f32 / ONE as f32, gate.y as f32 / ONE as f32, 6, ACCENT);
    c.fill(x + mw / 2 - 2, my + mh / 2 - 2, 4, 4, 0xFFFFFF);
    c.outline(x, my, mw, mh, LINE);
    let place = if g.in_lobby() { "Lobby".to_string() } else if g.in_dungeon() { g.dungeon.map_or("Dungeon", |k| g.content.dungeon(k).name.as_str()).to_string() } else { g.realm_name.clone() };
    c.label(small, x + 6, my + 4, &place, FROST);
    if !g.in_lobby() && !g.in_dungeon() {
        let here = g.map.poi_at(g.pos, &g.content.pois).map_or(TILE_NAMES[g.map.at(g.pos) as usize % TILE_NAMES.len()], |p| p.name.as_str());
        c.label(small, x + 6, my + mh - 20, here, SOFT);
        let ring = g.map.ring(g.pos);
        if ring > 0 {
            let danger = format!("Danger {ring}/5");
            c.label(small, x + mw - small.width(&danger) - 6, my + mh - 20, &danger, [SOFT, SOFT, 0xFFD24A, 0xFF9A3A, 0xFF6A4A, 0xFF3B30][ring as usize]);
        }
    }

    // The Wilderness: a banner across the top of the view, and the teleport countdown. There
    // is no PvP (see `PVP_ENABLED`); what the Wilderness keeps is the rule that you cannot
    // teleport home until TELEPORT_CALM (10 s) after your last fight.
    if !g.in_lobby() && !g.in_dungeon() && g.map.in_wilderness(g.pos) {
        let cx = x0 / 2;
        let wait = g.teleport_wait();
        let title = if PVP_ENABLED { "WILDERNESS - PvP" } else { "WILDERNESS" };
        let denied = now - st.denied_at < 1.6 && wait > 0;
        c.shade(cx - 170, 10, 340, 52, if denied { 0x5A0000 } else { 0x3A0000 }, 170);
        c.label(body, cx - body.width(title) / 2, 14, title, 0xFF4A3A);
        let note = if PVP_ENABLED && me.flags & SELF_PVP != 0 {
            "Locked in a 1v1 fight. Nobody else can join.".to_string()
        } else if wait > 0 && me.flags & SELF_COMBAT != 0 {
            format!("In combat. Teleport (R) ready in {wait} s")
        } else {
            "Out of combat. R teleports you home.".to_string()
        };
        c.label(small, cx - small.width(&note) / 2, 40, &note, if wait > 0 { 0xFFC9B8 } else { HAZE });
        if wait > 0 {
            // A draining bar under the banner: the countdown at a glance.
            let full = (lw_shared::class::TELEPORT_CALM_SECS as i32).max(1);
            c.fill(cx - 150, 58, 300, 3, 0x200000);
            c.fill(cx - 150, 58, 300 * wait as i32 / full, 3, 0xFF6A4A);
        }
    }

    // Who you are, and the three bars.
    let mut y = my + mh + 12;
    c.text(body, x, y, &g.name, FROST);
    let who = format!("{}  Lv {}", def.name, me.level);
    c.text(small, x + w - small.width(&who), y + 4, &who, CLASS_COLOR[g.class as usize & 3]);
    y += 26;
    bar(c, small, x, y, w, 6, me.xp_pct as u32, 100, RESIN, "");
    bar(c, small, x, y + 10, w, 18, me.hp as u32, me.max_hp as u32, 0xC8382E, &format!("{} / {}", me.hp, me.max_hp));
    bar(c, small, x, y + 32, w, 18, me.mp as u32, me.max_mp as u32, 0x2E6FC8, &format!("{} / {}", me.mp, me.max_mp));
    y += 60;
    for (k, name) in STAT_NAMES[2..].iter().enumerate() {
        let (sx, sy) = (x + (k as i32 % 3) * 78, y + (k as i32 / 3) * 20);
        c.text(small, sx, sy, name, MUTE);
        c.text(small, sx + 34, sy, &me.stats[k].to_string(), FROST);
    }
    y += 50;

    // What you wear, what you carry, and the loot bag underfoot. Drag between slots, drag
    // out onto the world to drop, double-click to wear, take or use.
    let bag = g.bag_here().is_some();
    let slot_at = |at: u8| -> (i32, i32) {
        let (col, row, base) = match at {
            0..AT_PACK => (at as i32, 0, y),
            AT_PACK..AT_BAG => ((at - AT_PACK) as i32 % 4, (at - AT_PACK) as i32 / 4, y + 66),
            _ => ((at - AT_BAG) as i32 % 4, (at - AT_BAG) as i32 / 4, y + 208),
        };
        (x + col * 58, base + row * 58)
    };
    let slots: Vec<u8> = (0..4).chain(AT_PACK..AT_PACK + 8).chain(if bag { AT_BAG..AT_BAG + 8 } else { 0..0 }).collect();
    if bag {
        c.text(small, x, y + 188, "LOOT", RESIN);
    }
    let hover = slots.iter().copied().find(|&at| {
        let (sx, sy) = slot_at(at);
        inside(ev, sx, sy, 52, 52)
    });
    for &at in &slots {
        let (sx, sy) = slot_at(at);
        let id = held(g, at);
        c.fill(sx, sy, 52, 52, if at >= AT_BAG { 0x1A1608 } else { 0x060B11 });
        c.outline(sx, sy, 52, 52, if hover == Some(at) { ACCENT } else if at >= AT_BAG { 0x5A4A1C } else { LINE });
        if at < AT_PACK && id == 0 {
            let name = item::SLOT_NAMES[at as usize];
            c.text(small, sx + (52 - small.width(name)) / 2, sy + 18, name, 0x2C3E50);
        }
        if st.drag == Some(at) {
            continue;
        }
        if let (Some(sprite), Some(it)) = (art.icon(id), item::item(id)) {
            c.blit(sprite, sx + 26, sy + 26, &Look::PLAIN);
            if it.slot != item::KEY {
                c.text(small, sx + 4, sy + 34, &format!("T{}", it.tier), SOFT);
            }
        }
    }

    // Mouse: a press picks an item up, a release puts it down, a quick second click acts.
    let released = st.was_down && !ev.lmb;
    st.was_down = ev.lmb;
    if ev.click {
        if let Some(at) = hover.filter(|&at| held(g, at) != 0) {
            if st.last_click.0 == at && now - st.last_click.1 < 0.35 {
                let it = item::item(held(g, at));
                let free = g.pack.iter().position(|&i| i == 0).map(|i| AT_PACK + i as u8);
                match (at, it) {
                    (AT_PACK..AT_BAG, Some(it)) if it.slot == item::KEY => acts.push(Act::Use(at - AT_PACK)),
                    (AT_PACK..AT_BAG, Some(it)) if it.fits(g.class, it.slot) => acts.push(Act::Move(at, it.slot)),
                    (0..AT_PACK, _) | (AT_BAG.., _) => acts.extend(free.map(|to| Act::Move(at, to))),
                    _ => {}
                }
                st.last_click = (255, 0.0);
            } else {
                st.drag = Some(at);
                st.last_click = (at, now);
            }
        }
    }
    if released {
        if let Some(from) = st.drag.take() {
            match hover {
                Some(to) if to != from => acts.push(Act::Move(from, to)),
                // Let go over the world: onto the ground, into the bag here or a new one.
                None if ev.mouse.0 < x0 && from < AT_BAG => {
                    let spot = g.bag_here().and_then(|b| b.items.iter().position(|&i| i == 0)).unwrap_or(0);
                    acts.push(Act::Move(from, AT_BAG + spot as u8));
                }
                _ => {}
            }
        }
    }
    st.busy = ev.mouse.0 >= x0 || st.drag.is_some();

    // Potions and the ability, at the foot of the sidebar.
    let a = &def.ability;
    let ready = g.ability_cd == 0 && me.mp >= a.cost && g.equip[1] != 0;
    bar(c, small, x, h - 62, w, 22, (a.cooldown - g.ability_cd.min(a.cooldown)) as u32, a.cooldown as u32, if ready { 0x1F5F86 } else { 0x1A2733 }, &format!("Space  {}  {} MP", a.name, a.cost));
    c.text(small, x, h - 30, &format!("F  Potion x{}", me.potions), SOFT);
    let tag = if autofire { "T  auto-attack on" } else { "" };
    c.text(small, x + w - small.width(tag), h - 30, tag, HAZE);

    // Over the world: only what the moment needs.
    let (vw, vh) = (x0, h);
    if !g.alive() {
        c.shade(0, 0, vw, vh, 0x200404, 110);
        c.label(&art.title, (vw - art.title.width("YOU FELL")) / 2, vh / 2 - 60, "YOU FELL", EMBER);
        let msg = "Waking in the lobby...";
        c.label(body, (vw - body.width(msg)) / 2, vh / 2, msg, FROST);
    } else {
        let prompt = match g.portal_here() {
            Some(Here::Realm) => Some(format!("Space   Enter the realm of {}", g.realm_name)),
            Some(Here::Dungeon { kind, players, .. }) if players as usize >= dungeon::PLAYER_CAP => Some(format!("{} is full ({} inside)", g.content.dungeon(kind).name, players)),
            Some(Here::Dungeon { kind, secs, players }) => Some(format!("Space   Enter {}   ({} s left, {}/{} inside)", g.content.dungeon(kind).name, secs, players, dungeon::PLAYER_CAP)),
            Some(Here::Exit) => Some("Space   Leave, back to where you came in".to_string()),
            None if bag => Some("Loot: drag it to your pack, or double-click".to_string()),
            None => None,
        };
        if let Some(text) = prompt {
            let tw = body.width(&text) + 28;
            c.panel((vw - tw) / 2, vh - 96, tw, 36, PANEL, ACCENT);
            c.text(body, (vw - tw) / 2 + 14, vh - 90, &text, FROST);
        }
        if !g.in_lobby() {
            let wait = g.teleport_wait();
            let (text, color) = if wait > 0 { (format!("R  return to the lobby: in {wait} s"), 0xFF9A7A) } else { ("R  return to the lobby".to_string(), MUTE) };
            c.label(small, 12, vh - 26, &text, color);
        }
        if now - st.denied_at < 1.6 && g.teleport_wait() > 0 {
            let msg = format!("You can't teleport during combat: {} s", g.teleport_wait());
            c.label(body, (vw - body.width(&msg)) / 2, vh / 2 - 120, &msg, EMBER);
        }
    }
    // A boss in sight shows its name, health and phase across the top.
    let boss = g.ents.iter().filter(|(id, _)| **id & MONSTER_BIT != 0).map(|(id, e)| EntityRec { id: *id, x: 0, y: 0, bits: e.bits }).find(|r| g.content.monster(r.kind()).boss);
    if let Some(r) = boss {
        let d = g.content.monster(r.kind());
        let (bw, bx) = (420.min(vw - 40), (vw - 420.min(vw - 40)) / 2);
        let phase = d.phase_at(r.hp31() as i32 * 100 / 31) + 1;
        c.panel(bx - 8, 10, bw + 16, 50, PANEL, LINE);
        c.text(body, bx, 13, &d.name, FROST);
        let tag = format!("Phase {} of {}", phase, d.phases.len());
        c.text(small, bx + bw - small.width(&tag), 17, &tag, RESIN);
        bar(c, small, bx, 38, bw, 14, r.hp31() as u32, 31, 0xC8382E, "");
        for ph in &d.phases[1..] {
            c.fill(bx + bw * ph.below_pct as i32 / 100, 38, 2, 14, FROST);
        }
    }
    if st.detail {
        let lines = [
            format!("{:.0} fps   frame {:.1} ms   worst {:.1} ms", m.fps, m.frame_ms, m.worst_ms),
            format!("drawn: {} sprites, {} bullets", m.sprites, m.bullets),
            format!("net: {:.1} KB/s down, gap {:.0} ms (worst {:.0})", m.kbps, g.stats.last_gap_ms, g.stats.worst_gap_ms),
            format!("server holds {} input{} of yours", me.queue, if me.queue == 1 { "" } else { "s" }),
            format!("prediction: {} corrections, worst {:.3} tiles", g.stats.corrections, g.stats.worst_error),
            format!("world: {} seats, {} known nearby, camera {:.0} deg", g.seats, g.ents.len(), view.angle as f32 * 360.0 / 65536.0),
        ];
        let lw = lines.iter().map(|l| small.width(l)).max().unwrap_or(0) + 20;
        c.panel(12, 70, lw, lines.len() as i32 * 18 + 12, PANEL, LINE);
        for (i, l) in lines.iter().enumerate() {
            c.text(small, 22, 76 + i as i32 * 18, l, SOFT);
        }
    }

    // The item under the mouse explains itself; the item being carried follows the mouse.
    if let Some(it) = hover.filter(|_| st.drag.is_none()).and_then(|at| item::item(held(g, at))) {
        // A key is named for the dungeon it opens, which is content.
        let name = if it.slot == item::KEY { format!("{} Key", g.content.dungeon(it.kind).name) } else { it.name() };
        let what = it.describe();
        let wrong = it.slot != item::KEY && !it.fits(g.class, it.slot);
        let tw = body.width(&name).max(small.width(&what)).max(if wrong { small.width("Another class wears this") } else { 0 }) + 24;
        let (tx, ty) = ((ev.mouse.0 - tw - 14).max(4), (ev.mouse.1 - 20).clamp(4, h - 80));
        c.panel(tx, ty, tw, if wrong { 70 } else { 52 }, PANEL_2, ACCENT);
        c.text(body, tx + 12, ty + 6, &name, FROST);
        c.text(small, tx + 12, ty + 28, &what, SOFT);
        if wrong {
            c.text(small, tx + 12, ty + 46, "Another class wears this", EMBER);
        }
    }
    if let Some(sprite) = st.drag.and_then(|at| art.icon(held(g, at))) {
        c.blit(sprite, ev.mouse.0, ev.mouse.1, &Look::PLAIN);
    }
    acts
}

// ---- Settings and the Esc menu ---------------------------------------------------------------

/// What the player chose in Settings. Saved beside the game as `settings.cfg`, one
/// `key=value` a line; a missing or unknown line is left at its default.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// How solid other players are drawn, in percent. 55 = 45% transparent. You (and, once
    /// there is a social system, your friends and clan) are always drawn solid.
    pub player_opacity: u32,
    /// Show the ring around you that is your hit circle.
    pub hit_ring: bool,
    /// The F3 performance panel.
    pub perf: bool,
    /// Camera turn speed for Q and E, in percent of normal.
    pub turn_speed: u32,
    /// Tiles across the view: smaller is closer.
    pub zoom: u32,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { player_opacity: 55, hit_ring: true, perf: false, turn_speed: 100, zoom: 26 }
    }
}

impl Settings {
    pub fn load(path: &std::path::Path) -> Settings {
        let mut s = Settings::default();
        for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let num = v.parse::<u32>().ok();
            match k {
                "player_opacity" => s.player_opacity = num.unwrap_or(s.player_opacity).clamp(20, 100),
                "hit_ring" => s.hit_ring = v == "1" || v == "true",
                "perf" => s.perf = v == "1" || v == "true",
                "turn_speed" => s.turn_speed = num.unwrap_or(s.turn_speed).clamp(25, 300),
                "zoom" => s.zoom = num.unwrap_or(s.zoom).clamp(16, 36),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self, path: &std::path::Path) {
        let text = format!(
            "player_opacity={}\nhit_ring={}\nperf={}\nturn_speed={}\nzoom={}\n",
            self.player_opacity, self.hit_ring as u8, self.perf as u8, self.turn_speed, self.zoom
        );
        let _ = std::fs::write(path, text);
    }

    /// Player opacity as a draw alpha, 0..=256.
    pub fn player_alpha(&self) -> u32 {
        self.player_opacity * 256 / 100
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Closed,
    Main,
    Settings,
    Shop,
}

/// What the Esc menu asks the game to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MenuAct {
    /// Leave the world and go back to the class screen, keeping the name.
    SwitchCharacter,
    /// Leave the world and go back to the login screen, forgetting the name.
    Logout,
    Quit,
}

/// The Esc menu: drawn over the world, which keeps running (it is an online game: nothing
/// pauses). While it is open your character stands still and does not attack.
pub fn menu(c: &mut Canvas, art: &Art, ev: &Events, page: &mut Page, s: &mut Settings, view_w: i32) -> Option<MenuAct> {
    if *page == Page::Closed {
        return None;
    }
    let (small, body) = (&art.small, &art.body);
    let h = c.h as i32;
    c.shade(0, 0, c.w as i32, h, 0x000000, 120);
    let (w, cx) = (360, view_w / 2);
    let x = cx - w / 2;
    let mut act = None;
    match *page {
        Page::Main => {
            let items = ["Resume", "Settings", "Shop", "Switch character", "Log out", "Quit game"];
            let ph = 70 + items.len() as i32 * 54;
            let y = (h - ph) / 2;
            c.panel(x, y, w, ph, PANEL, ACCENT);
            c.text(&art.title, cx - art.title.width("MENU") / 2, y + 12, "MENU", ACCENT);
            for (i, label) in items.iter().enumerate() {
                if button(c, body, ev, x + 30, y + 64 + i as i32 * 54, w - 60, 44, label, true) {
                    match i {
                        0 => *page = Page::Closed,
                        1 => *page = Page::Settings,
                        2 => *page = Page::Shop,
                        3 => act = Some(MenuAct::SwitchCharacter),
                        4 => act = Some(MenuAct::Logout),
                        _ => act = Some(MenuAct::Quit),
                    }
                }
            }
        }
        Page::Settings => {
            let (w, ph) = (440, 400);
            let (x, y) = (cx - w / 2, (h - ph) / 2);
            c.panel(x, y, w, ph, PANEL, ACCENT);
            c.text(&art.title, cx - art.title.width("SETTINGS") / 2, y + 12, "SETTINGS", ACCENT);
            let mut row = y + 74;
            // A row: name on the left, value in the middle, - and + (or a toggle) on the right.
            let stepper = |c: &mut Canvas, name: &str, value: String, row: i32| -> i32 {
                c.text(body, x + 24, row + 8, name, FROST);
                c.text(body, x + w - 190, row + 8, &value, RESIN);
                let minus = button(c, body, ev, x + w - 104, row, 38, 36, "-", true);
                let plus = button(c, body, ev, x + w - 60, row, 38, 36, "+", true);
                plus as i32 - minus as i32
            };
            let d = stepper(c, "Other players opacity", format!("{}%", s.player_opacity), row);
            s.player_opacity = (s.player_opacity as i32 + d * 5).clamp(20, 100) as u32;
            row += 50;
            let d = stepper(c, "Zoom", format!("{} tiles", s.zoom), row);
            s.zoom = (s.zoom as i32 - d * 2).clamp(16, 36) as u32;
            row += 50;
            let d = stepper(c, "Camera turn speed", format!("{}%", s.turn_speed), row);
            s.turn_speed = (s.turn_speed as i32 + d * 25).clamp(25, 300) as u32;
            row += 50;
            let d = stepper(c, "Show my hit circle", if s.hit_ring { "On" } else { "Off" }.into(), row);
            if d != 0 {
                s.hit_ring = d > 0;
            }
            row += 50;
            let d = stepper(c, "Performance panel (F3)", if s.perf { "On" } else { "Off" }.into(), row);
            if d != 0 {
                s.perf = d > 0;
            }
            c.text(small, x + 24, y + ph - 80, "Saved as you change them, in settings.cfg next to the game.", MUTE);
            if button(c, body, ev, cx - 90, y + ph - 56, 180, 40, "Back", true) {
                *page = Page::Main;
            }
        }
        Page::Shop => {
            let (w, ph) = (560, 420);
            let (x, y) = (cx - w / 2, (h - ph) / 2);
            c.panel(x, y, w, ph, PANEL, ACCENT);
            c.text(&art.title, cx - art.title.width("SHOP") / 2, y + 12, "SHOP", ACCENT);
            let note = "Coming soon: skins, pets and other cosmetics.";
            c.text(body, cx - body.width(note) / 2, y + 64, note, SOFT);
            let names = ["Class skin", "Weapon skin", "Pet", "Name colour", "Emote", "Pack slot"];
            for (i, name) in names.iter().enumerate() {
                let (bx, by) = (x + 24 + (i as i32 % 3) * 176, y + 104 + (i as i32 / 3) * 124);
                c.fill(bx, by, 160, 110, 0x060B11);
                c.outline(bx, by, 160, 110, LINE);
                c.disc((bx + 80) as f32, (by + 42) as f32, 24.0, 0x1C2D3D, 256);
                c.text(body, bx + 80 - body.width("?") / 2, by + 30, "?", MUTE);
                c.text(small, bx + 80 - small.width(name) / 2, by + 74, name, SOFT);
                c.text(small, bx + 80 - small.width("---") / 2, by + 90, "---", MUTE);
            }
            if button(c, body, ev, cx - 90, y + ph - 56, 180, 40, "Back", true) {
                *page = Page::Main;
            }
        }
        Page::Closed => {}
    }
    act
}
