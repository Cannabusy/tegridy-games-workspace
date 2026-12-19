//! Screens and panels: the class cards of the new-character screen (the rest of the way in is
//! `front.rs`), and the in-game sidebar.
//! Immediate mode: each is drawn, and reacts to the mouse, in one call per frame.
//! Colours follow the Blue Dream palette of the house UI kit.

use crate::assets::{Art, CLASS_COLOR, TILE_COLOR};
use crate::game::{Game, Here};
use crate::skin::{self, Frame};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Font, Look};
use lw_draw::platform::*;
use lw_shared::content::{IDLE, RUN};
use crate::render::{View, CLAN_TAG};
use lw_protocol::{EntityRec, LAIR_MARK, MONSTER_BIT, SELF_PVP};
use lw_shared::class::*;
use lw_shared::dungeon;
use lw_shared::fx::ONE;
use lw_shared::item::{self, Gear, AT_BAG, AT_PACK, AT_QUICK, PACK_SLOTS};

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
/// Disabled and placeholder text: dim, but at least 3:1 on every panel (checklist 5.1).
pub const DIM: u32 = 0x617385;
/// Spacing steps (UI_DESIGN_SYSTEM.md): new layout uses these names, not bare numbers.
pub const SP_XS: i32 = 4;
pub const SP_S: i32 = 6;
pub const SP_M: i32 = 8;
/// A window's inner side margin, and the gap between a label and its control.
pub const PAD: i32 = 14;
pub const SP_L: i32 = 24;
pub const SP_XL: i32 = 48;
/// The window panel's fill colour (contrast was measured against it).
pub const WINDOW_FILL: u32 = 0x1A212A;
/// Reward and highlight gold (prestige, pass tiers). Never used as a ring round windows.
pub const REWARD: u32 = 0xFFD36A;
/// Premium pass marks.
pub const PREMIUM: u32 = 0xFFB347;
/// Station window accents (title bar strip only), one per hideout station.
pub const FORGE: u32 = 0xFF9A3A;
pub const BENCH: u32 = 0xD8A060;
pub const ENCHANT: u32 = 0xB57CFF;
pub const ALCHEMY: u32 = 0x6FE0C0;
pub const PETS: u32 = 0xFF8FC8;
/// Station accents by workshop station index.
pub const STATION_ACCENTS: [u32; 4] = [FORGE, BENCH, ENCHANT, ALCHEMY];

/// Width of the sidebar. The world is drawn in what is left of the window.
pub const SIDEBAR: i32 = 290;

/// A coin stack's amount in the slot's top-left corner, as Old School RuneScape shows it:
/// yellow under 100K, white "K" to 10M, green "M" from there (`item::coin_label`).
/// A danger level's colour (1-20): soft at first, yellow to red to 10, the reds deepen, then
/// purple from 15 like the minimap's last line.
pub fn danger_col(danger: u8) -> u32 {
    const DANGER: [u32; 21] = [SOFT, SOFT, SOFT, 0xFFE27A, 0xFFD24A, 0xFFB43A, 0xFF9A3A, 0xFF7A4A, 0xFF5A3A, 0xFF3B30, 0xE0202A, 0xE0202A, 0xD81A3A, 0xD0164A, 0xC8125A, 0xB45CFF, 0xB050FF, 0xA844F8, 0xA038F0, 0x982CE8, 0x9020E0];
    DANGER[(danger as usize).min(20)]
}

/// NPE-08: a dungeon portal's prompt (without the "Space" key) and its danger token, which is
/// drawn after it in `danger_col`.
pub fn dungeon_prompt(d: &lw_shared::dungeon::DungeonDef, secs: u8, players: u8) -> (String, String) {
    let cap = dungeon::cap(d);
    let text = if players as usize >= cap {
        format!("{} is full ({} inside)", d.name, players)
    } else if d.overgrown() {
        format!("Space   Enter {}   (tier {}, {}/{} inside)", d.name, d.tier, players, cap)
    } else {
        format!("Space   Enter {}   ({} s left, {}/{} inside)", d.name, secs, players, cap)
    };
    (text, format!("Danger {}", d.danger))
}

pub fn coin_amount(c: &mut Canvas, font: &Font, x: i32, y: i32, g: Gear) {
    if let Some(n) = item::coins_of(g) {
        let (text, color) = item::coin_label(n);
        c.outlined(font, x + 3, y + 1, &text, color);
    }
}

/// `s` broken into lines no wider than `w` (UX-005: the one word-wrap every window uses).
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
    hard_break(font, lines, w)
}

/// Rows still wider than `w` (one word longer than the row: a pasted link, "WWWW...") cut
/// between letters, so wrapped text never crosses its box (PRR-005 UIA-09: a long chat word
/// ran across the view and over the sidebar).
pub fn hard_break(font: &Font, rows: Vec<String>, w: i32) -> Vec<String> {
    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        if font.width(&row) <= w {
            out.push(row);
            continue;
        }
        let mut cur = String::new();
        for ch in row.chars() {
            cur.push(ch);
            if font.width(&cur) > w && cur.chars().count() > 1 {
                cur.pop();
                out.push(std::mem::take(&mut cur));
                cur.push(ch);
            }
        }
        out.push(cur);
    }
    out
}

/// A time left as a clock (UX-005: one format everywhere): "m:ss", or "h:mm:ss" from an hour.
pub fn clock(secs: f64) -> String {
    let s = secs.max(0.0) as u64;
    if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) }
}

pub fn inside(ev: &Events, x: i32, y: i32, w: i32, h: i32) -> bool {
    ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h
}

// ---- Keyboard focus (checklist 4.3) ---------------------------------------------------------
// Tab / Shift+Tab walk the buttons and toggles drawn this frame, in drawing order; Enter or
// Space presses the focused one; Esc or any mouse click drops focus. While nothing has focus,
// Enter and Space keep their game meaning (chat, interact).

thread_local! {
    /// The focused control's index in drawing order, if any.
    static FOCUS: std::cell::Cell<Option<usize>> = const { std::cell::Cell::new(None) };
    /// Controls drawn so far this frame, and in the last frame.
    static DRAWN: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// Enter or Space went down this frame with something focused.
    static PRESS: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Starts a frame's keyboard focus. Call once per frame before any window is drawn.
/// `allowed`: off while a text field or the chat has the keyboard.
pub fn focus_begin(ev: &mut Events, allowed: bool) {
    let (now, last) = DRAWN.with(|d| d.get());
    // A different set of controls (a window opened or closed): focus starts over.
    if now != last {
        FOCUS.with(|f| f.set(None));
    }
    DRAWN.with(|d| d.set((0, now)));
    PRESS.with(|p| p.set(false));
    if !allowed || ev.click || ev.hit(lw_draw::platform::KEY_ESC) {
        FOCUS.with(|f| f.set(None));
        return;
    }
    if ev.hit(lw_draw::platform::KEY_TAB) && now > 0 {
        let back = ev.down(0x10);
        FOCUS.with(|f| {
            f.set(Some(match (f.get(), back) {
                (None, false) => 0,
                (None, true) => now - 1,
                (Some(i), false) => (i + 1) % now,
                (Some(i), true) => (i + now - 1) % now,
            }))
        });
        ev.pressed.retain(|&k| k != lw_draw::platform::KEY_TAB);
    }
    if FOCUS.with(|f| f.get()).is_some() && (ev.hit(lw_draw::platform::KEY_ENTER) || ev.hit(lw_draw::platform::KEY_SPACE)) {
        PRESS.with(|p| p.set(true));
        ev.pressed.retain(|&k| k != lw_draw::platform::KEY_ENTER && k != lw_draw::platform::KEY_SPACE);
        ev.text.retain(|&ch| ch != ' ');
    }
}

/// Counts one focusable (enabled) control; true if it has the focus.
fn focus_take(enabled: bool) -> bool {
    // Disabled controls are skipped: Tab never lands on something that cannot be pressed.
    if !enabled {
        return false;
    }
    let i = DRAWN.with(|d| {
        let (n, l) = d.get();
        d.set((n + 1, l));
        n
    });
    FOCUS.with(|f| f.get()) == Some(i)
}

/// The focus ring: a 2 px accent outline just outside the control.
fn focus_ring(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    c.outline(x - 2, y - 2, w + 4, h + 4, ACCENT);
    c.outline(x - 3, y - 3, w + 6, h + 6, ACCENT);
}

/// A button. Returns true on the frame it is clicked (or pressed from the keyboard).
pub fn button(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) -> bool {
    button_as(c, font, ev, x, y, w, h, label, enabled, false)
}

/// A window's main action (UI-007): one per window, in the footer, right-most. Same sizes and
/// states as `button`, in the accent's deep tone so the likely next step stands out.
#[allow(clippy::too_many_arguments)]
pub fn button_primary(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool) -> bool {
    button_as(c, font, ev, x, y, w, h, label, enabled, true)
}

#[allow(clippy::too_many_arguments)]
fn button_as(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, enabled: bool, primary: bool) -> bool {
    let focused = focus_take(enabled);
    let hot = enabled && (inside(ev, x, y, w, h) || focused);
    let f = match (enabled, hot, primary) {
        (false, _, _) => Frame::ButtonOff,
        (true, true, true) => Frame::ButtonPrimaryHot,
        (true, false, true) => Frame::ButtonPrimary,
        (true, true, false) => Frame::ButtonHot,
        (true, false, false) => Frame::Button,
    };
    skin::get().frame(c, f, x, y, w, h);
    // Pressed (held down on it): a darker face and the label a pixel lower (checklist 4.1).
    let down = hot && ev.lmb;
    if down {
        c.shade(x + 1, y + 1, w - 2, h - 2, 0x000000, 70);
    }
    c.text(font, x + (w - font.width(label)) / 2, y + (h - font.line) / 2 + down as i32, label, if !enabled { DIM } else if hot || primary { FROST } else { SOFT });
    if focused {
        focus_ring(c, x, y, w, h);
    }
    let hit = (hot && ev.click) || (focused && PRESS.with(|p| p.get()));
    if hit {
        crate::audio::ui("click");
    }
    hit
}

/// A button that may be off for a reason: `why` None is on; Some(reason) is off, and the
/// reason shows on hover (checklist 4.1), drawn last in the frame by `draw_why`.
#[allow(clippy::too_many_arguments)]
pub fn button_why(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, why: Option<&str>) -> bool {
    if let Some(r) = why.filter(|r| !r.is_empty() && inside(ev, x, y, w, h)) {
        HOVER_WHY.with(|t| *t.borrow_mut() = Some((ev.mouse.0 + 14, ev.mouse.1 + 16, r.to_string())));
    }
    button(c, font, ev, x, y, w, h, label, why.is_none())
}

/// `button_why` for a window's main action (`button_primary` look).
#[allow(clippy::too_many_arguments)]
pub fn button_why_primary(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, why: Option<&str>) -> bool {
    if let Some(r) = why.filter(|r| !r.is_empty() && inside(ev, x, y, w, h)) {
        HOVER_WHY.with(|t| *t.borrow_mut() = Some((ev.mouse.0 + 14, ev.mouse.1 + 16, r.to_string())));
    }
    button_primary(c, font, ev, x, y, w, h, label, why.is_none())
}

thread_local! {
    /// The reason of the disabled button under the mouse, this frame.
    static HOVER_WHY: std::cell::RefCell<Option<(i32, i32, String)>> = const { std::cell::RefCell::new(None) };
}

/// Draws the hovered disabled button's reason over everything, and clears it for the next frame.
pub fn draw_why(c: &mut Canvas, art: &Art) {
    if let Some((x, y, t)) = HOVER_WHY.with(|t| t.borrow_mut().take()) {
        text_tip(c, art, x, y, &t);
    }
}

/// One of a set of choices (a segmented button): the chosen one is drawn raised (the lit
/// frame) with bright text, the others flat with muted text. No underline (Austin
/// 2026-12-18, UX-123). Returns true on click.
#[allow(clippy::too_many_arguments)]
pub fn toggle(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, on: bool, enabled: bool) -> bool {
    toggle_pip(c, font, ev, x, y, w, h, label, None, on, enabled)
}

/// `toggle` with a small colour pip before its label (rarity chips, UX-123); pip and label are
/// centred together, so a long label never runs over the pip (PRR-005 UIA-08).
#[allow(clippy::too_many_arguments)]
pub fn toggle_pip(c: &mut Canvas, font: &Font, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, pip: Option<u32>, on: bool, enabled: bool) -> bool {
    let focused = focus_take(enabled);
    let hot = enabled && (inside(ev, x, y, w, h) || focused);
    // Chosen: lit and raised; others sit flat in the bar until hovered (UI-007), so the
    // chosen one reads at a glance without an underline.
    let f = if on { Frame::ButtonHot } else if hot { Frame::Button } else { Frame::ButtonOff };
    skin::get().frame(c, f, x, y, w, h);
    let down = hot && ev.lmb;
    if down {
        c.shade(x + 1, y + 1, w - 2, h - 2, 0x000000, 70);
    }
    let col = if !enabled { DIM } else if on || hot { FROST } else { MUTE };
    const PIP: i32 = 5;
    let lead = if pip.is_some() { PIP + SP_XS } else { 0 };
    let tx = x + (w - font.width(label) - lead) / 2 + lead;
    if let Some(col) = pip {
        c.fill(tx - lead, y + (h - PIP) / 2 + down as i32, PIP, PIP, col);
    }
    c.text(font, tx, y + (h - font.line) / 2 - 1 + down as i32, label, col);
    if focused {
        focus_ring(c, x, y, w, h);
    }
    let hit = (hot && ev.click) || (focused && PRESS.with(|p| p.get()));
    if hit {
        crate::audio::ui("click");
    }
    hit
}

// ---- Scroll bars (UX-122) ---------------------------------------------------------------------

thread_local! {
    /// The scroll bar being dragged (its id) and where on its thumb it was grabbed.
    static BAR_GRAB: std::cell::Cell<Option<(u64, i32)>> = const { std::cell::Cell::new(None) };
}

/// A list's vertical scroll bar in (x, y, w, h): a track and a thumb `shown` / `total` of its
/// length at `top` of `max` steps. The thumb can be dragged (grabbed where it was pressed); a
/// press on the track jumps there and keeps dragging. Lit while hovered or held. Returns the
/// new top. `id` tells bars apart; `allow` false (something carried) ignores a new press.
#[allow(clippy::too_many_arguments)]
pub fn scroll_bar(c: &mut Canvas, ev: &Events, id: u64, x: i32, y: i32, w: i32, h: i32, top: i32, max: i32, shown: i32, total: i32, allow: bool) -> i32 {
    if max <= 0 || h <= 0 {
        if BAR_GRAB.with(|g| g.get()).is_some_and(|(i, _)| i == id) {
            BAR_GRAB.with(|g| g.set(None));
        }
        return 0;
    }
    let th = (h * shown / total.max(1)).clamp(16.min(h), h);
    let span = (h - th).max(1);
    let mut top = top.clamp(0, max);
    let ty = y + span * top / max;
    // A little wider than drawn, so it is easy to hit.
    let hot = inside(ev, x - 4, y, w + 8, h);
    if ev.click && hot && allow {
        let grab = if ev.mouse.1 >= ty && ev.mouse.1 < ty + th { ev.mouse.1 - ty } else { th / 2 };
        BAR_GRAB.with(|g| g.set(Some((id, grab))));
    }
    let held = match BAR_GRAB.with(|g| g.get()) {
        Some((i, grab)) if i == id => {
            if ev.lmb {
                top = (((ev.mouse.1 - grab - y) * max + span / 2) / span).clamp(0, max);
                true
            } else {
                BAR_GRAB.with(|g| g.set(None));
                false
            }
        }
        _ => false,
    };
    let ty = y + span * top / max;
    c.fill(x, y, w, h, 0x0A1016);
    c.fill(x, ty, w, th, if held { ACCENT } else if hot { 0x8FA6C0 } else { 0x4A5A6E });
    top
}

// ---- Windows (UX-006) -------------------------------------------------------------------------

/// Height of a window's title bar; content starts below it.
pub const TITLE_H: i32 = 40;

/// Where a window of (w, h) goes in the view: centred, a little above the middle, never past
/// any edge (it shrinks to fit first). Returns (x, y, w, h).
pub fn window_at(view_w: i32, view_h: i32, w: i32, h: i32) -> (i32, i32, i32, i32) {
    let (w, h) = (w.min(view_w - 16).max(120), h.min(view_h - 16).max(80));
    let x = ((view_w - w) / 2).max(8);
    let y = ((view_h - h) / 2 - 30).clamp(8, (view_h - h - 8).max(8));
    (x, y, w, h)
}

/// The close button every window has: 24x22 at a window's top right, a drawn cross.
pub fn close_button(c: &mut Canvas, ev: &Events, x: i32, y: i32) -> bool {
    let hot = inside(ev, x, y, 24, 22);
    skin::get().frame(c, if hot { Frame::ButtonHot } else { Frame::Button }, x, y, 24, 22);
    let col = if hot { FROST } else { SOFT };
    for k in 0..8 {
        c.fill(x + 8 + k, y + 7 + k, 1, 1, col);
        c.fill(x + 15 - k, y + 7 + k, 1, 1, col);
        c.fill(x + 9 + k, y + 7 + k, 1, 1, col);
        c.fill(x + 14 - k, y + 7 + k, 1, 1, col);
    }
    if hot && ev.click {
        crate::audio::ui("click");
    }
    hot && ev.click
}

/// One window look for the whole client: the rounded panel frame, the title on the left, a divider under the
/// title bar and the close button. Returns true when the close button is clicked. Content
/// goes from `y + TITLE_H`; anything on the title bar's right (a balance, a count) goes left of
/// `x + w - 44`.
#[allow(clippy::too_many_arguments)]
pub fn window(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, h: i32, title: &str, accent: u32) -> bool {
    // An opaque base under the panel art, whose fill is slightly see-through: world name tags
    // behind a window showed through it as ghost text (REV-040). Kept inside the panel's
    // rounded corners, and no square shadow or accent strip round it (Austin 2026-12-16: they
    // made the rounded windows look like a prototype).
    let _ = accent;
    window_motion(title, x, y, w, h);
    drop_shadow(c, x, y, w, h);
    c.fill(x + 8, y + 3, w - 16, h - 6, WINDOW_FILL);
    c.fill(x + 3, y + 8, w - 6, h - 16, WINDOW_FILL);
    skin::panel(c, x, y, w, h);
    c.text(&art.body, x + PAD, y + 10, &clip_text(&art.body, title, w - 120), FROST);
    c.fill(x + 10, y + TITLE_H - 4, w - 20, 1, LINE);
    close_button(c, ev, x + w - 34, y + 9)
}

/// A section heading inside a window (UI-007 type role): the label in `SOFT`, an optional
/// count in `MUTE`, then a 1 px rule to `x + w`, so a group reads as one region.
pub fn section_head(c: &mut Canvas, font: &Font, x: i32, y: i32, w: i32, label: &str, note: &str) {
    c.text(font, x, y, label, SOFT);
    let mut after = x + font.width(label) + 8;
    if !note.is_empty() {
        c.text(font, after, y, note, MUTE);
        after += font.width(note) + 8;
    }
    if after < x + w - 8 {
        c.fill(after, y + font.line / 2, x + w - after, 1, LINE);
    }
}

/// A small padlock (9 x 11): marks a locked row or cell by shape, so the state never rests on
/// colour or a repeated word (UI-007 SYS-6).
pub fn lock_icon(c: &mut Canvas, x: i32, y: i32, col: u32) {
    c.fill(x + 2, y, 5, 1, col);
    c.fill(x + 1, y + 1, 1, 4, col);
    c.fill(x + 7, y + 1, 1, 4, col);
    c.fill(x, y + 5, 9, 6, col);
    c.fill(x + 4, y + 7, 1, 2, 0x0A0F14);
}

// ---- Motion (UI-007 SYS-8) ------------------------------------------------------------------

/// Settings > Accessibility > Reduce motion: windows appear at once.
pub static REDUCE_MOTION: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// How long a window takes to settle in when it opens, in seconds (directive: 120-220 ms).
const WINDOW_IN: f32 = 0.16;

thread_local! {
    /// Windows drawn: title, the frame it was last drawn, when it opened.
    static WINDOWS_SEEN: std::cell::RefCell<Vec<(String, u64, std::time::Instant)>> = const { std::cell::RefCell::new(Vec::new()) };
    /// This frame's count, and the windows still settling in (rect, how far in, 0..1).
    static MOTION_FRAME: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
    static SETTLING: std::cell::RefCell<Vec<(i32, i32, i32, i32, f32)>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// Notes a window drawn this frame; a window not drawn last frame has just opened, and its
/// content fades up from the bare window over `WINDOW_IN` (input is never held back).
fn window_motion(title: &str, x: i32, y: i32, w: i32, h: i32) {
    let frame = MOTION_FRAME.with(|f| f.get());
    let now = std::time::Instant::now();
    let opened = WINDOWS_SEEN.with(|s| {
        let mut s = s.borrow_mut();
        s.retain(|e| e.1 + 2 >= frame);
        match s.iter_mut().find(|e| e.0 == title) {
            Some(e) => {
                if e.1 + 1 < frame {
                    e.2 = now;
                }
                e.1 = frame;
                e.2
            }
            None => {
                s.push((title.to_string(), frame, now));
                now
            }
        }
    });
    if REDUCE_MOTION.load(std::sync::atomic::Ordering::Relaxed) {
        return;
    }
    let t = now.duration_since(opened).as_secs_f32() / WINDOW_IN;
    if t < 1.0 {
        SETTLING.with(|s| s.borrow_mut().push((x, y, w, h, t)));
    }
}

/// Once a frame, after every window and before tooltips: covers the content of windows that
/// are still settling in with their own fill, fading out (ease-out), and starts the next frame.
pub fn motion_flush(c: &mut Canvas) {
    for (x, y, w, h, t) in SETTLING.with(|s| std::mem::take(&mut *s.borrow_mut())) {
        let a = ((1.0 - t).powi(2) * 230.0) as u32;
        if a > 0 {
            c.shade(x + 6, y + TITLE_H, w - 12, h - TITLE_H - 6, WINDOW_FILL, a);
        }
    }
    MOTION_FRAME.with(|f| f.set(f.get() + 1));
}

/// A soft shadow under a raised surface (UI-007 surface hierarchy): it lifts a window or a
/// tooltip off the world without an outline or glow. Five see-through steps down and right
/// that follow the frame's rounded corners (Austin 2026-12-19: square strips showed past the
/// rounded corners of Settings).
pub fn drop_shadow(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) {
    drop_shadow_r(c, x, y, w, h, 6);
}

/// `drop_shadow` for a frame whose corners round with radius `r` (windows 6, boxes 3).
pub fn drop_shadow_r(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32, r: i32) {
    for (k, a) in [160u32, 110, 70, 40, 18].into_iter().enumerate() {
        let i = k as i32 + 1;
        let mut put = |px: i32, py: i32| {
            if round_in(px, py, x + i, y + i, w, h, r) && !round_in(px, py, x + i - 1, y + i - 1, w, h, r) && !round_in(px, py, x, y, w, h, r) {
                c.shade(px, py, 1, 1, 0x000000, a);
            }
        };
        for py in y + h - r - 1..y + h + i {
            for px in x..x + w + i {
                put(px, py);
            }
        }
        for py in y..y + h - r - 1 {
            for px in x + w - r - 1..x + w + i {
                put(px, py);
            }
        }
    }
}

/// Is (px, py) inside the w x h frame at (x, y) whose corners round with radius `r` (the same
/// shape `tools/make_ui_skin.py` draws)?
fn round_in(px: i32, py: i32, x: i32, y: i32, w: i32, h: i32, r: i32) -> bool {
    if px < x || py < y || px >= x + w || py >= y + h {
        return false;
    }
    let cx = px.clamp(x + r, x + w - 1 - r);
    let cy = py.clamp(y + r, y + h - 1 - r);
    let (dx, dy) = ((px - cx) as f32, (py - cy) as f32);
    dx * dx + dy * dy <= (r as f32 + 0.35).powi(2)
}

/// A right-aligned note on a window's title bar (a balance, "3 / 20"), left of the close button.
pub fn title_note(c: &mut Canvas, art: &Art, x: i32, y: i32, w: i32, text: &str, color: u32) {
    c.text(&art.small, x + w - 44 - art.small.width(text), y + 14, text, color);
}

/// The widest a tooltip's text runs before it wraps (UX-024): a tooltip is a compact card,
/// never a band across the window, whatever the text.
pub const TIP_TEXT_W: i32 = 320;

/// `lines` wrapped to `w` for a tooltip: each source line becomes one or more rows of
/// (text, colour, indent). A line led by a short label (a set bonus's "4: ") keeps its
/// continuation rows under the text after the label, so a wrapped set bonus still reads as one
/// entry. `TIP_RULE` rows pass through.
pub fn tip_rows(font: &Font, lines: &[(String, u32)], w: i32) -> Vec<(String, u32, i32)> {
    let mut rows = Vec::new();
    for (l, col) in lines {
        if l == TIP_RULE || font.width(l) <= w {
            rows.push((l.clone(), *col, 0));
            continue;
        }
        // A hanging indent after a short leading label, if there is one.
        let indent = l.find(": ").filter(|&i| i <= 3).map_or(0, |i| font.width(&l[..i + 2]));
        let wrapped = wrap(font, l, w);
        let first = wrapped.first().cloned().unwrap_or_default();
        let rest = wrap(font, l[first.len()..].trim_start(), w - indent);
        rows.push((first.trim_end().to_string(), *col, 0));
        rows.extend(rest.into_iter().map(|r| r.trim().to_string()).filter(|r| !r.is_empty()).map(|r| (r, *col, indent)));
    }
    rows
}

/// A tooltip box of `lines` at (x, y), wrapped at `TIP_TEXT_W` and kept inside the canvas
/// (UX-024: every hover box but the item card goes through here).
pub fn lines_tip(c: &mut Canvas, art: &Art, x: i32, y: i32, lines: &[(String, u32)]) {
    let font = &art.small;
    let rows = tip_rows(font, lines, TIP_TEXT_W);
    let tw = rows.iter().map(|(l, _, i)| i + font.width(l)).max().unwrap_or(0) + 2 * SP_M;
    let th = rows.len() as i32 * font.line + SP_M;
    let x = x.min(c.w as i32 - tw - SP_XS).max(SP_XS);
    let y = y.min(c.h as i32 - th - SP_XS).max(SP_XS);
    drop_shadow_r(c, x, y, tw, th, 3);
    skin::boxed(c, x, y, tw, th);
    for (k, (l, col, i)) in rows.iter().enumerate() {
        c.text(font, x + SP_M + i, y + SP_XS + k as i32 * font.line, l, *col);
    }
}

/// A one-line tooltip box at (x, y), kept inside the canvas; long text wraps (`lines_tip`).
pub fn text_tip(c: &mut Canvas, art: &Art, x: i32, y: i32, text: &str) {
    lines_tip(c, art, x, y, &[(text.to_string(), FROST)]);
}

/// The "Space   Do this" prompt at a station or NPC, bottom middle. True when clicked.
pub fn space_prompt(c: &mut Canvas, art: &Art, ev: &Events, view_w: i32, text: &str) -> bool {
    let tw = art.body.width(text) + 2 * PAD;
    let (x, y) = crate::chat::prompt_at(view_w, c.h as i32, tw, 36);
    let hot = inside(ev, x, y, tw, 36);
    c.panel(x, y, tw, 36, if hot { PANEL_2 } else { PANEL }, ACCENT);
    c.text(&art.body, x + PAD, y + SP_S, text, FROST);
    hot && ev.click
}

// ---- Requirements (UX-002) -------------------------------------------------------------------

/// Met and missing colours for requirement rows. Never the only cue: each row also carries a
/// drawn tick or cross and its owned/required count.
pub const MET: u32 = 0x7EE08A;
pub const MISSING: u32 = 0xFF6A5A;

/// One thing an action needs: a material, ingots, gold, pack room, a station tier. `have` and
/// `need` come from the same data the server checks (recipes in `lw_shared::workshop`, the
/// pack); the interface never invents a cost.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Need {
    /// The item whose icon stands for it (a material, an ingot, coins); none for room or tiers.
    pub icon: Option<item::Gear>,
    pub name: String,
    pub have: u64,
    pub need: u64,
    /// Gold shows short labels (50K) instead of plain counts.
    pub gold: bool,
}

impl Need {
    pub fn new(icon: Option<item::Gear>, name: impl Into<String>, have: u64, need: u64) -> Need {
        Need { icon, name: name.into(), have, need, gold: false }
    }
    pub fn gold(have: i64, need: i64) -> Need {
        Need { icon: Some(item::coins(1)), name: "Gold".into(), have: have.max(0) as u64, need: need.max(0) as u64, gold: true }
    }
    /// A yes/no prerequisite (pack room, a station tier): shown as 1/1 or 0/1 without numbers.
    pub fn flag(name: impl Into<String>, ok: bool) -> Need {
        Need { icon: None, name: name.into(), have: ok as u64, need: 1, gold: false }
    }
    pub fn ok(&self) -> bool {
        self.have >= self.need
    }
    /// "12/40", "1.2M/500K"; a yes/no prerequisite has no count.
    pub fn count(&self) -> String {
        if self.icon.is_none() && self.need == 1 && self.have <= 1 {
            String::new()
        } else if self.gold {
            format!("{}/{}", item::short_gold_u(self.have), item::short_gold_u(self.need))
        } else {
            format!("{}/{}", short_count(self.have), short_count(self.need))
        }
    }
}

/// Every requirement met (an empty list is).
pub fn all_met(needs: &[Need]) -> bool {
    needs.iter().all(Need::ok)
}

/// The first unmet requirement, for a disabled action's reason ("Missing: Ore").
pub fn missing_reason(needs: &[Need]) -> Option<String> {
    let miss: Vec<&str> = needs.iter().filter(|n| !n.ok()).map(|n| n.name.as_str()).collect();
    match miss.len() {
        0 => None,
        1 => Some(format!("Missing: {}", miss[0])),
        n => Some(format!("Missing {n} requirements")),
    }
}

fn short_count(n: u64) -> String {
    match n {
        0..=99_999 => n.to_string(),
        100_000..=9_999_999 => format!("{}K", n / 1000),
        _ => format!("{}M", n / 1_000_000),
    }
}

/// A small tick (met) or cross (missing), 9 px, drawn so it reads without colour.
pub fn need_mark(c: &mut Canvas, x: i32, y: i32, ok: bool) {
    if ok {
        for (dx, dy) in [(0, 4), (1, 5), (2, 6), (3, 5), (4, 4), (5, 3), (6, 2), (7, 1), (8, 0)] {
            c.fill(x + dx, y + dy, 1, 2, MET);
        }
    } else {
        for k in 0..8 {
            c.fill(x + k, y + k, 2, 1, MISSING);
            c.fill(x + 7 - k, y + k, 2, 1, MISSING);
        }
    }
}

/// Fixed control sizes (design rule 2): buttons never grow with the text around them.
pub const ACTION_W: i32 = 150;
pub const ACTION_H: i32 = 28;
pub const ROW_W: i32 = 64;
pub const ROW_H: i32 = 24;

/// Size of one requirement cell and the gap between cells. 36 (was 40): requirements
/// take less room so the item's description can have it (Austin 2026-12-18, UX-131).
pub const NEED_CELL: i32 = 36;
pub const NEED_GAP: i32 = SP_S;

/// The text under a requirement cell: owned/required, or Yes/No for a plain condition.
fn need_label(n: &Need) -> String {
    let count = n.count();
    if count.is_empty() { if n.ok() { "Yes".to_string() } else { "No".to_string() } } else { count }
}

/// A requirement grid's column pitch: a cell, or wider where a count needs it, so
/// "499/600" or "258M/480K" is never cut (UX-131).
fn need_pitch(font: &Font, needs: &[Need]) -> i32 {
    needs.iter().map(|n| font.width(&need_label(n)) + 4).max().unwrap_or(0).max(NEED_CELL) + NEED_GAP
}

/// Height a requirement grid takes in `w` pixels (cells wrap to new rows).
pub fn need_grid_h(font: &Font, needs: &[Need], w: i32) -> i32 {
    if needs.is_empty() {
        return 0;
    }
    let cols = ((w + NEED_GAP) / need_pitch(font, needs)).max(1) as usize;
    let rows = needs.len().div_ceil(cols) as i32;
    rows * (NEED_CELL + font.line + 2) + (rows - 1) * 4
}

/// The requirements as a wrapping grid of slot cells (design rule 4): the icon in a slot
/// whose edge is green or red, a tick or cross in its corner, owned/required under it in
/// full, and the full name with the count in a tooltip on hover. Wraps to more rows instead
/// of growing sideways, so six or more entries never move the buttons. Each row is centred
/// in `w` when `center`. Returns the height used.
#[allow(clippy::too_many_arguments)]
pub fn need_grid(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, needs: &[Need], center: bool) -> i32 {
    let font = &art.small;
    let pitch = need_pitch(font, needs);
    let cols = ((w + NEED_GAP) / pitch).max(1);
    let row_h = NEED_CELL + font.line + 2 + 4;
    let mut tip = None;
    for (k, n) in needs.iter().enumerate() {
        let (col, row) = (k as i32 % cols, k as i32 / cols);
        let in_row = (needs.len() as i32 - row * cols).min(cols);
        let x0 = if center { x + (w - (in_row * pitch - NEED_GAP)) / 2 } else { x };
        // Each cell centred in its column.
        let (cx, cy) = (x0 + col * pitch + (pitch - NEED_GAP - NEED_CELL) / 2, y + row * row_h);
        let ok = n.ok();
        skin::slot(c, cx, cy, NEED_CELL, NEED_CELL, false);
        c.outline(cx, cy, NEED_CELL, NEED_CELL, if ok { 0x2F6B3A } else { 0x7A2A24 });
        match n.icon.and_then(|g| art.icon(g)) {
            Some(sp) => c.blit_scaled(sp, cx + NEED_CELL / 2, cy + NEED_CELL / 2, (NEED_CELL - 8) as f32 / sp.w.max(sp.h).max(1) as f32, &Look::PLAIN),
            None => {
                // No icon (pack space, a station tier): the name's first letters.
                let t: String = n.name.chars().take(4).collect();
                c.text(font, cx + (NEED_CELL - font.width(&t)) / 2, cy + (NEED_CELL - font.line) / 2, &t, SOFT);
            }
        }
        need_mark(c, cx + NEED_CELL - 12, cy + 3, ok);
        let count = need_label(n);
        c.text(font, cx + (NEED_CELL - font.width(&count)) / 2, cy + NEED_CELL + 2, &count, if ok { SOFT } else { MISSING });
        if inside(ev, cx, cy, NEED_CELL, NEED_CELL + font.line) {
            tip = Some(format!("{}  {}", n.name, n.count()));
        }
    }
    if let Some(t) = tip {
        HOVER_WHY.with(|w| *w.borrow_mut() = Some((ev.mouse.0 + 14, ev.mouse.1 + 14, t)));
    }
    need_grid_h(font, needs, w)
}

/// The same needs on one line for list rows ("Herb 12/40 x  Essence 3/2 v"), cut to `w`.
pub fn needs_inline(c: &mut Canvas, font: &Font, x: i32, y: i32, w: i32, needs: &[Need]) {
    let mut cx = x;
    for n in needs {
        let t = if n.count().is_empty() { n.name.clone() } else { format!("{} {}", n.name, n.count()) };
        let tw = font.width(&t);
        if cx + tw + 14 > x + w {
            c.text(font, cx, y, "...", MUTE);
            return;
        }
        c.text(font, cx, y, &t, if n.ok() { SOFT } else { MISSING });
        need_mark(c, cx + tw + 3, y + (font.line - 9) / 2, n.ok());
        cx += tw + 22;
    }
}

/// A 0..=100 slider: click or drag along it. Returns the value after this frame.
pub fn slider(c: &mut Canvas, ev: &Events, x: i32, y: i32, w: i32, value: u32) -> u32 {
    const H: i32 = 14;
    let grab = ev.lmb && inside(ev, x - 8, y - 8, w + 16, H + 16);
    let value = if grab { (((ev.mouse.0 - x) as f32 / w as f32).clamp(0.0, 1.0) * 100.0).round() as u32 } else { value.min(100) };
    let fill = w * value as i32 / 100;
    skin::slot(c, x, y, w, H, grab);
    c.fill(x + 2, y + 3, (fill - 4).max(0), H - 6, ACCENT);
    let knob = x + fill;
    c.fill(knob - 4, y - 4, 8, H + 8, if grab || inside(ev, x - 8, y - 8, w + 16, H + 16) { FROST } else { SOFT });
    value
}

fn bar(c: &mut Canvas, font: &Font, x: i32, y: i32, w: i32, h: i32, value: u32, max: u32, color: u32, label: &str) {
    skin::get().bar(c, font, x, y, w, h, value, max, color, label);
}

// ---- Login -----------------------------------------------------------------------------------

pub fn field(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, label: &str, value: &str, focused: bool, now: f64) -> bool {
    c.text(&art.small, x, y, label, MUTE);
    skin::slot(c, x, y + 20, w, 34, focused);
    let tw = c.text(&art.body, x + 10, y + 26, value, FROST);
    if focused && (now * 2.0) as i64 % 2 == 0 {
        c.fill(x + 12 + tw, y + 27, 2, 20, ACCENT);
    }
    ev.click && inside(ev, x, y + 20, w, 34)
}

/// A soft shadow under the feet of a character drawn standing at `(x, y)`.
/// A class portrait fitted inside (x, y, w, h): scaled so its whole drawn box (weapon
/// included) fits, then centred on that box, never on the anchor (UX-125, Austin 2026-12-18:
/// previews ran out of their slots). `max_tile` caps the scale; `shadow` adds the ground
/// shadow under its feet.
#[allow(clippy::too_many_arguments)]
pub fn portrait(c: &mut Canvas, art: &Art, skin: usize, role: usize, at: At, x: i32, y: i32, w: i32, h: i32, max_tile: i32, shadow_too: bool) {
    match art.atlas.bounds(skin, IDLE, 16384, 44) {
        Some((l, t, r, b)) if r > l && b > t => {
            let k = (w as f32 / (r - l)).min(h as f32 / (b - t));
            let tile = ((44.0 * k).floor() as i32).clamp(8, max_tile);
            let k = tile as f32 / 44.0;
            let (ax, ay) = (x as f32 + w as f32 * 0.5 - (l + r) * 0.5 * k, y as f32 + h as f32 * 0.5 - (t + b) * 0.5 * k);
            if shadow_too {
                shadow(c, art, ax.round() as i32, (ay + b * k).round() as i32 - 2);
            }
            art.atlas.draw_sized(c, skin, role, 16384, at, ax.round() as i32, ay.round() as i32, &Look::PLAIN, tile);
        }
        _ => {
            art.atlas.draw(c, skin, role, 16384, at, x + w / 2, y + h, &Look::PLAIN);
        }
    }
}

pub fn shadow(c: &mut Canvas, art: &Art, x: i32, y: i32) {
    let t = art.tile_px as f32;
    let (cy, rx, ry) = (y as f32, t * 0.42, t * 0.13);
    for row in -(ry as i32)..=ry as i32 {
        let k = 1.0 - (row as f32 / ry.max(1.0)).powi(2);
        let half = (rx * k.max(0.0).sqrt()) as i32;
        c.shade(x - half, cy as i32 + row, half * 2, 1, 0x000000, 90);
    }
}

/// Where the class grid starts, a card's width and the detail panel's width, for a window
/// `w` pixels wide (7 columns, 8 px gaps, 16 px between grid and panel).
pub fn class_layout(w: i32) -> (i32, i32, i32) {
    let (cols, gap) = (7, 8);
    let dw = (w / 3).clamp(300, 400).min(w - 80 - 16 - cols * 76 - (cols - 1) * gap).max(260);
    let cw = ((w - 80 - dw - 16 - (cols - 1) * gap) / cols).clamp(76, 140);
    let gw = cols * cw + (cols - 1) * gap;
    ((w / 2 - (gw + 16 + dw) / 2).max(8), cw, dw)
}

/// The classes to choose from (the new-character screen): a grid of portraits, each class
/// standing (the chosen one walks), and beside it the chosen class in full: what it is,
/// what it wields, what its ability does, and its stats as bars against the best class.
/// Fits in about 400 pixels of height from `top`.
pub fn class_cards(c: &mut Canvas, art: &Art, ev: &Events, chosen_class: &mut u8, top: i32, now: f64) {
    let (w, cx) = (c.w as i32, c.w as i32 / 2);
    let cols = 7;
    let rows = (PLAYABLE.len() as i32 + cols - 1) / cols;
    // The detail panel gives up width first (down to 300), then the cards (down to 76), so the
    // whole row fits the window from 1024 pixels up (UX-001).
    let gap = 8;
    let (x0, cw, dw) = class_layout(w);
    let ch = (400 - (rows - 1) * gap) / rows;
    let gw = cols * cw + (cols - 1) * gap;
    let _ = cx;
    let best: [u16; STAT_COUNT] = std::array::from_fn(|k| CLASSES.iter().map(|d| d.base[k]).max().unwrap_or(1));
    for (card, &id) in PLAYABLE.iter().enumerate() {
        let (i, def) = (id as usize, &CLASSES[id as usize]);
        let (x, y) = (x0 + (card as i32 % cols) * (cw + gap), top + (card as i32 / cols) * (ch + gap));
        let chosen = *chosen_class as usize == i;
        let hot = inside(ev, x, y, cw, ch);
        skin::get().frame(c, if chosen || hot { Frame::SlotHot } else { Frame::Slot }, x, y, cw, ch);
        if chosen {
            c.shade(x + 4, y + 4, cw - 8, ch - 8, CLASS_COLOR[i], 30);
        }
        // The preview fits inside the card above its name, centred (UX-125).
        portrait(c, art, art.class_skin(i as u8), if chosen { RUN } else { IDLE }, At::Time(now + card as f64 * 0.3), x + 8, y + 8, cw - 16, ch - 46, 66, true);
        // The whole name, never cut (UX-008): the small font, else the tag font, else two lines.
        let col = if chosen { CLASS_COLOR[i] } else { SOFT };
        if art.small.width(def.name) <= cw - 6 {
            c.label(&art.small, x + (cw - art.small.width(def.name)) / 2, y + ch - 26, def.name, col);
        } else if art.tag.width(def.name) <= cw - 6 || !def.name.contains(' ') {
            c.label(&art.tag, x + (cw - art.tag.width(def.name)) / 2, y + ch - 24, def.name, col);
        } else {
            let (a, b) = def.name.split_once(' ').unwrap_or((def.name, ""));
            c.label(&art.tag, x + (cw - art.tag.width(a)) / 2, y + ch - 30, a, col);
            c.label(&art.tag, x + (cw - art.tag.width(b)) / 2, y + ch - 30 + art.tag.line, b, col);
        }
        if hot && ev.click {
            *chosen_class = i as u8;
        }
    }

    // The chosen class in full: name, then the description in its own scrolling box (three
    // lines; longer text scrolls there and never runs into the rows below), then weapon and
    // ability, armour and stats at fixed places.
    let i = (*chosen_class as usize).min(CLASSES.len() - 1);
    let def = &CLASSES[i];
    let (x, y, dh) = (x0 + gw + 16, top, rows * ch + (rows - 1) * gap);
    skin::panel(c, x, y, dw, dh);
    c.text(&art.title, x + 18, y + 12, &clip_text(&art.title, def.name, dw - 36), CLASS_COLOR[i]);
    crate::textbox::draw(c, &art.body, 0xC1A5_0000 + i as u64, x + 18, y + 54, dw - 28, 66, 22, &[(def.blurb.to_string(), SOFT)]);
    for (row, (icon, head, sub)) in [
        (item::weapon(i as u8, 0), def.weapon.name.to_string(), format!("{} shot{}, reach {:.1} tiles", def.weapon.shots, if def.weapon.shots > 1 { "s" } else { "" }, def.weapon.range(&art.content) as f32 / ONE as f32)),
        (item::ability(i as u8, 0), format!("{}: {}", def.ability.item, def.ability.name), format!("{}. {} MP", def.ability.what, def.ability.cost)),
    ]
    .into_iter()
    .enumerate()
    {
        let ry = y + 126 + row as i32 * 58;
        skin::slot(c, x + 18, ry, 42, 42, false);
        if let Some(sprite) = art.icon(icon) {
            c.blit_scaled(sprite, x + 39, ry + 21, 34.0 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
        }
        // The name on one line; what it does wraps to two lines and scrolls past that.
        c.text(&art.small, x + 70, ry + 2, &clip_text(&art.small, &head, dw - 84), FROST);
        crate::textbox::draw(c, &art.small, 0xC1A5_1000 + i as u64 * 2 + row as u64, x + 70, ry + 20, dw - 80, 34, 17, &[(sub, MUTE)]);
    }
    let armor = item::item(item::armor(i as u8, 0)).map_or("", |a| a.kind_name());
    c.text(&art.small, x + 18, y + 252, &format!("Wears {armor}"), MUTE);
    for (k, name) in STAT_NAMES.iter().enumerate() {
        let (sx, sy) = (x + 18 + (k as i32 % 2) * (dw / 2 - 10), y + 280 + (k as i32 / 2) * 24);
        c.text(&art.small, sx, sy, name, MUTE);
        let bw = dw / 2 - 74;
        skin::get().bar(c, &art.small, sx + 36, sy + 4, bw, 10, def.base[k] as u32, best[k].max(1) as u32, CLASS_COLOR[i], "");
    }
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

/// How far the pointer moves, in pixels either way, or how long the button is held, in
/// seconds, before a press on an item becomes a drag; and how soon a second press on the same
/// slot is a double-click.
pub const DRAG_PIXELS: i32 = 5;
pub const DRAG_HOLD: f64 = 0.25;
pub const DOUBLE_CLICK: f64 = 0.35;

/// A press on an item slot, before it is a drag. Live fix 2026-12-15 (Austin): the press
/// itself picked the item up, so the first click of a double-click already dragged it and a
/// slight move put it somewhere else. Now the item lifts only once the pointer moves
/// `DRAG_PIXELS` or the button is held `DRAG_HOLD`; a second press on the same slot within
/// `DOUBLE_CLICK` uses or equips it instead.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Grab {
    /// The slot pressed, where, and when; until it becomes a drag or the button comes up.
    pending: Option<(u8, (i32, i32), f64)>,
    /// The slot last pressed and when, for a double-click.
    last: Option<(u8, f64)>,
}

impl Grab {
    /// A press on slot `at`, which holds an item: true if it is the second of a double-click
    /// (then nothing is pending).
    pub fn press(&mut self, at: u8, mouse: (i32, i32), now: f64) -> bool {
        if self.last.is_some_and(|(s, t)| s == at && now - t < DOUBLE_CLICK) {
            *self = Grab::default();
            return true;
        }
        (self.pending, self.last) = (Some((at, mouse, now)), Some((at, now)));
        false
    }

    /// A press that may become a drag but is never half of a double-click (a quick slot,
    /// which acts on the press itself).
    pub fn press_once(&mut self, at: u8, mouse: (i32, i32), now: f64) {
        (self.pending, self.last) = (Some((at, mouse, now)), None);
    }

    /// Each frame after the presses: the slot whose drag starts now, if any. A button that
    /// came up first was a click, not a drag.
    pub fn hold(&mut self, down: bool, mouse: (i32, i32), now: f64) -> Option<u8> {
        let (at, (x, y), t) = self.pending?;
        if !down {
            self.pending = None;
            return None;
        }
        if (mouse.0 - x).abs().max((mouse.1 - y).abs()) >= DRAG_PIXELS || now - t >= DRAG_HOLD {
            self.pending = None;
            return Some(at);
        }
        None
    }

    /// A press is waiting to become a drag.
    pub fn pending(&self) -> bool {
        self.pending.is_some()
    }
}

/// What the sidebar remembers between frames.
#[derive(Default)]
pub struct Hud {
    /// The minimap's zoom, in steps from the default (wheel over the map): -2 farthest out.
    pub map_zoom: i8,
    /// The slot an item is being dragged from.
    drag: Option<u8>,
    /// An item is being carried from a window (the bank): tabs open under it.
    pub carrying: bool,
    /// The slot under the mouse this frame, if any.
    pub hover: Option<u8>,
    /// The open bank window: a pack item let go over it goes into the bank.
    pub drop_zone: Option<(i32, i32, i32, i32)>,
    /// The Market window is open: clicking a pack item offers it for sale.
    pub market_open: bool,
    /// A player trade is open: clicking a pack item puts it on the trade (or takes it off).
    pub barter_open: bool,
    /// A centred window is open: the loot panel hides so nothing draws under it (REV-067).
    pub window_open: bool,
    /// Pack slots on the open trade (a bit each): drawn dimmed.
    pub offered: u32,
    was_down: bool,
    /// A press on an item slot that has not yet become a drag, and the last press (for a
    /// double-click): see `Grab`.
    grab: Grab,
    /// The performance panel is showing.
    pub detail: bool,
    /// The mouse is over the sidebar or carrying an item: a click is not an attack.
    pub busy: bool,
    /// When R was last pressed while the combat timer still ran.
    pub denied_at: f64,
    /// The danger band (`terrain::danger_band`) you were in last frame, and the note shown
    /// when you crossed into another: (text, colour, when).
    band_was: Option<(u8, u32)>,
    band_note: Option<(String, u32, f64)>,
    /// The side panel's open tab.
    pub tab: Tab,
    /// Standing on a loot bag last frame (stepping onto one opens the inventory).
    on_bag: bool,
    /// A short tip to show by the mouse this frame.
    tip: Option<&'static str>,
    /// The tooltip of the item under the mouse this frame, drawn last (`draw_tips`).
    pub item_tip: Option<Tip>,
    /// The right button was down last frame (a right-click is its press).
    rmb_was: bool,
    /// The menu open on a friend: their entry, and where it was opened.
    friend_menu: Option<(lw_protocol::chat::Friend, i32, i32)>,
    /// The menu open on a coin stack in the pack: its slot, and where it was opened.
    coin_menu: Option<(u8, i32, i32)>,
    /// The Social tab's page: 0 friends, 1 clan, 2 ignored.
    pub social_page: u8,
    /// When Leave clan was first clicked: a second click within a few seconds leaves.
    leave_armed: f64,
    /// The first row shown of each Social page's list (friends, clan, ignored), and the wheel
    /// turned over the sidebar this frame (main takes it from the camera before the HUD draws).
    social_top: [usize; 3],
    pub side_wheel: i32,
    /// The key bindings, to label the slots with.
    pub keys: Keys,
}

/// The rebindable keys (Esc > Settings > Controls), as Windows virtual key codes (0: none).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Keys {
    /// Drink from each quick slot.
    pub quick: [u8; item::QUICK_SLOTS],
    /// Use each pack slot, in order: equip gear, drink a consumable, open a key's dungeon.
    pub pack: [u8; PACK_SLOTS],
    /// Interact with the item under the mouse: pick loot up, move it between the inventory
    /// and the bank, equip or use it (what a double-click does).
    pub interact: u8,
}

impl Default for Keys {
    fn default() -> Keys {
        // The number row is the inventory, 1 to 9, 0, then - and =. F interacts with the item
        // under the mouse, so health is on C beside mana on V.
        Keys { quick: [b'C', b'V', b'G'], pack: [b'1', b'2', b'3', b'4', b'5', b'6', b'7', b'8', b'9', b'0', 0xBD, 0xBB, 0, 0, 0, 0, 0, 0, 0, 0], interact: b'F' }
    }
}

impl Keys {
    /// Every binding in order: the quick slots, the pack slots, then interact.
    pub fn all(&self) -> impl Iterator<Item = u8> + '_ {
        self.quick.iter().chain(&self.pack).chain(std::iter::once(&self.interact)).copied()
    }

    /// How many bindings there are; the last is interact.
    pub const COUNT: usize = item::QUICK_SLOTS + PACK_SLOTS + 1;

    pub fn get_mut(&mut self, i: usize) -> &mut u8 {
        let (q, p) = (self.quick.len(), self.pack.len());
        if i < q { &mut self.quick[i] } else if i < q + p { &mut self.pack[i - q] } else { &mut self.interact }
    }

    /// Bind binding `i` to `key`. A key does one thing: whatever had it before gets this
    /// binding's old key instead.
    pub fn bind(&mut self, i: usize, key: u8) {
        let old = *self.get_mut(i);
        for j in 0..Keys::COUNT {
            if j != i && *self.get_mut(j) == key {
                *self.get_mut(j) = old;
            }
        }
        *self.get_mut(i) = key;
    }

    /// Keys the game already uses for something else, which cannot be bound.
    pub fn reserved(key: u8) -> bool {
        matches!(key, b'W' | b'A' | b'S' | b'D' | b'Q' | b'E' | b'Z' | b'R' | b'T' | KEY_SPACE | KEY_ESC | KEY_ENTER | KEY_F3)
    }
}

/// A key's name, for labels: its letter or digit, or a short word.
pub fn key_name(key: u8) -> String {
    match key {
        0 => "-".into(),
        b'0'..=b'9' | b'A'..=b'Z' => (key as char).to_string(),
        0x70..=0x7B => format!("F{}", key - 0x6F),
        0x60..=0x69 => format!("Num{}", key - 0x60),
        KEY_TAB => "Tab".into(),
        KEY_BACK => "Back".into(),
        0x10 => "Shift".into(),
        0x11 => "Ctrl".into(),
        0x12 => "Alt".into(),
        0x14 => "Caps".into(),
        0xBA => ";".into(),
        0xBB => "=".into(),
        0xBC => ",".into(),
        0xBD => "-".into(),
        0xBE => ".".into(),
        0xBF => "/".into(),
        0xC0 => "`".into(),
        0xDB => "[".into(),
        0xDC => "\\".into(),
        0xDD => "]".into(),
        0xDE => "'".into(),
        k => format!("#{k:02X}"),
    }
}

/// The side panel's pages, picked with the icon buttons under the health bars.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Tab {
    /// What you wear and what you carry, together (and loot underfoot).
    #[default]
    Inventory,
    /// What you wear, round your character.
    Gear,
    Stats,
    Social,
}

impl Tab {
    pub const ALL: [Tab; 4] = [Tab::Inventory, Tab::Gear, Tab::Stats, Tab::Social];

    pub fn name(self) -> &'static str {
        match self {
            Tab::Inventory => "Inventory",
            Tab::Gear => "Gear",
            Tab::Stats => "Stats",
            Tab::Social => "Friends and clan",
        }
    }

    /// Its icon in `ui/tabs.png` (backpack, chestplate, bars, people).
    fn icon(self) -> usize {
        match self {
            Tab::Inventory => 0,
            Tab::Gear => 1,
            Tab::Stats => 2,
            Tab::Social => 3,
        }
    }
}

/// A Social list's scrolling (PRR-005 UIA-06/07: past one screen the friends, clan and ignored
/// lists said "and 42 more" or stopped, with no way to reach the rest). With more than `rows`
/// entries the wheel over the list and the shared bar at its right edge move `top`; returns
/// the width left for the rows.
#[allow(clippy::too_many_arguments)]
fn side_list(c: &mut Canvas, ev: &Events, top: &mut usize, wheel: i32, id: u64, x: i32, y: i32, w: i32, rows: usize, row_h: i32, total: usize) -> i32 {
    let max = total.saturating_sub(rows);
    if max == 0 {
        *top = 0;
        return w;
    }
    let h = rows as i32 * row_h;
    if wheel != 0 && inside(ev, x - 4, y - 2, w + 8, h) {
        *top = (*top as i32 - wheel.signum()).clamp(0, max as i32) as usize;
    }
    *top = scroll_bar(c, ev, id, x + w - 4, y - 2, 4, h, (*top).min(max) as i32, max as i32, rows as i32, total as i32, true) as usize;
    w - 12
}

/// `s` cut to fit `w` pixels, with an ellipsis if it had to be cut.
pub fn clip_text(font: &Font, s: &str, w: i32) -> String {
    if font.width(s) <= w {
        return s.to_string();
    }
    let mut out = s.to_string();
    while !out.is_empty() && font.width(&out) + font.width("...") > w {
        out.pop();
    }
    out + "..."
}

pub enum Act {
    Move(u8, u8),
    /// Put pack slot n into the open bank.
    ToBank(u8),
    /// Put worn slot n into the open bank (swapping with the bank slot under the mouse).
    WornToBank(u8),
    /// Sell what is in this pack slot at the open Market.
    Sell(u8),
    /// Put this pack slot on the open player trade, or take it back off.
    Offer(u8),
    Use(u8),
    /// Split coins off the stack in this pack slot (`SPLIT_AMOUNTS` index; 0 half).
    Split(u8, u8),
    /// Drink from a quick slot: 0 health, 1 mana, 2 Fury, 3 Warding.
    Drink(u8),
    /// Open the chat line with this already typed (a whisper to a friend, `/add `).
    Prompt(String),
    /// Send this chat line (a command such as `/del name`).
    Say(String),
    /// Hop to this world (the first name) and teleport to this friend (the second) there.
    HopTo(String, String),
    /// Teleport to this waystone of the realm you are in.
    Waystone(u8),
}

/// What is in a slot. A quick slot shows its potion while it holds any.
fn held(g: &Game, at: u8) -> Gear {
    match at {
        0..AT_PACK => g.equip[at as usize],
        AT_PACK..AT_BAG => g.pack[(at - AT_PACK) as usize],
        AT_BAG..AT_QUICK => g.bag_here().map_or(0, |b| b.items[(at - AT_BAG) as usize]),
        _ => {
            let (kind, n) = g.quick[(at - AT_QUICK) as usize & 3];
            if n > 0 { item::consumable(kind) } else { 0 }
        }
    }
}

/// A slot's border: the rarity of what is in it.
fn rarity_edge(g: Gear) -> Option<u32> {
    item::item(g).filter(|i| i.mods.rarity > 0).map(|i| i.rarity_color())
}

/// The in-game display: the sidebar (map, vitals, stats, what you wear and carry, loot), and
/// over the world only what the moment needs: a portal prompt, a boss's health, death.
pub fn hud(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, m: &Meter, st: &mut Hud, view: &View, now: f64, autofire: bool) -> Vec<Act> {
    st.hover = None;
    let rclick = ev.rmb && !st.rmb_was;
    let mut acts = Vec::new();
    st.tip = None;
    let (small, body) = (&art.small, &art.body);
    let me = &g.me;
    let def = class(g.class);
    let (x0, h) = (c.w as i32 - SIDEBAR, c.h as i32);
    let (x, w) = (x0 + 12, SIDEBAR - 24);
    c.fill(x0, 0, SIDEBAR, h, PANEL);
    skin::panel(c, x0, 0, SIDEBAR, h);

    // The map around you, turned with the camera so up on the map is up on the screen:
    // ground, boss lairs, portals, who is near. A small N on its rim points north.
    // A framed block: a header strip with the place's name and the realm's elite count, then
    // the map (no footer: Austin wanted the room for a bigger map, no coordinates).
    let mut map_tip: Option<Tip> = None;
    // A short window gets a shorter map, so the pack and the quick row still fit below.
    let (mw, mh, my) = (w, (h - 524).clamp(110, 186), 34);
    let p = g.me_at(1.0);
    let (cos, sin) = (view.cos, view.sin);
    skin::boxed(c, x - 6, 8, mw + 12, 26 + mh + 6);
    c.shade(x - 2, 12, mw + 4, 20, 0x1A2A3C, 200);
    c.fill(x - 2, 32, mw + 4, 1, 0x2C3440);
    skin::slot(c, x - 2, my - 1, mw + 4, mh + 2, false);
    // Pixels a tile on the map, by zoom step.
    let zoom = [0.5f32, 1.0, 2.0, 3.0, 4.0][(st.map_zoom + 2).clamp(0, 4) as usize];
    // Every pixel samples the ground under it (it was a 2x2 block each; Austin wanted the map
    // sharper), written straight into the canvas.
    {
        let inside_now = g.space();
        // Danger edges (green, yellow, orange, red, purple lines round the realm) only out in
        // a realm.
        let edges = g.inside().is_none() && !g.in_lobby();
        let edge_w = (1.0 / zoom).ceil() as i32;
        let (cw, ch) = (c.w as i32, c.h as i32);
        let (step_c, step_s) = (cos / zoom, sin / zoom);
        for py in 0..mh {
            let yy = my + py;
            if yy < 0 || yy >= ch {
                continue;
            }
            let sy = (py - mh / 2) as f32 + 0.5;
            let sx0 = (-(mw / 2)) as f32 + 0.5;
            // World position of this row's first pixel, then a fixed step per pixel.
            let (mut wx, mut wy) = (p.0 + (sx0 * cos - sy * sin) / zoom, p.1 + (sx0 * sin + sy * cos) / zoom);
            let row = (yy * cw) as usize;
            let mut last = (i32::MIN, i32::MIN, 0u32);
            for px in 0..mw {
                let xx = x + px;
                let (tx, ty) = (wx.floor() as i32, wy.floor() as i32);
                if (tx, ty) != (last.0, last.1) {
                    let edge = if edges { g.map.danger_edge(tx, ty, edge_w) } else { None };
                    last = (tx, ty, edge.unwrap_or(TILE_COLOR[g.map.seen(tx, ty, inside_now) as usize % TILE_COLOR.len()]));
                }
                if xx >= 0 && xx < cw {
                    c.px[row + xx as usize] = last.2;
                }
                wx += step_c;
                wy += step_s;
            }
        }
    }
    let to_map = |wx: f32, wy: f32| {
        let (dx, dy) = (wx - p.0, wy - p.1);
        (x + mw / 2 + ((dx * cos + dy * sin) * zoom) as i32, my + mh / 2 + ((-dx * sin + dy * cos) * zoom) as i32)
    };
    let dot = |c: &mut Canvas, wx: f32, wy: f32, s: i32, col: u32| {
        let (px, py) = to_map(wx, wy);
        if px > x + 2 && px < x + mw - 2 && py > my + 2 && py < my + mh - 2 {
            c.fill(px - s / 2, py - s / 2, s, s, col);
        }
    };
    // Who is near: tiny dots, under the map's icons.
    let past = g.past_tick(now);
    for (&id, e) in &g.ents {
        let at = e.at(past);
        dot(c, at.0, at.1, 2, if id & MONSTER_BIT != 0 { 0xE0483C } else { CLASS_COLOR[EntityRec { id, x: 0, y: 0, bits: e.bits, ext: e.ext }.class() as usize % CLASS_COLOR.len()] });
    }
    // Your people, over everyone else: friends as small green figures, clan members as light
    // blue dots, each named when the mouse is on it. Out in a realm the server also says where
    // the ones out of view are (S_MATES), so the whole realm's are shown; a click on one
    // teleports you there, then the 10 s cooldown runs (Austin, 2026-12-14).
    let out_in_realm = g.inside().is_none() && !g.in_lobby();
    let mut people: Vec<(u16, f32, f32, bool, bool)> = Vec::new();
    for (&id, e) in &g.ents {
        if id & MONSTER_BIT != 0 || id == g.id {
            continue;
        }
        let (friend, clan) = (g.friend(id), g.clanmate(id));
        if friend || clan {
            let at = e.at(past);
            people.push((id, at.0, at.1, friend, clan));
        }
    }
    if out_in_realm {
        use lw_protocol::chat::{MATE_CLAN, MATE_FRIEND};
        for &(id, mx, mly, flags) in g.mates.iter().filter(|m| m.0 != g.id && !g.ents.contains_key(&m.0)) {
            people.push((id, mx, mly, flags & MATE_FRIEND != 0, flags & MATE_CLAN != 0));
        }
    }
    for (id, wx, wy, friend, clan) in people {
        let (px, py) = to_map(wx, wy);
        if px <= x + 3 || px >= x + mw - 3 || py <= my + 3 || py >= my + mh - 3 {
            continue;
        }
        if friend {
            mini_icon(c, px, py, &MINI_FRIEND, 0x6FF07A);
        } else {
            c.fill(px - 2, py - 2, 5, 5, 0x05080C);
            c.fill(px - 1, py - 1, 3, 3, 0x7FD0FF);
        }
        if (ev.mouse.0 - px).abs() <= 4 && (ev.mouse.1 - py).abs() <= 4 && st.drag.is_none() {
            let name = g.names.get(&id).cloned().unwrap_or_default();
            let what = if friend && clan { "Friend, in your clan" } else if friend { "Friend" } else { "Clan member" };
            let mut lines = vec![(what.to_string(), SOFT)];
            if out_in_realm && !name.is_empty() {
                let wait = (g.tp_ready_at - now).ceil();
                lines.push(if wait > 0.0 { (format!("Teleport in {wait} s"), SOFT) } else { ("Click to teleport".to_string(), 0x9DFF7A) });
                if ev.click {
                    acts.push(Act::Say(format!("/tp {name}")));
                }
            }
            map_tip = Some(Tip { name, name_col: if friend { 0x9DFF7A } else { CLAN_TAG }, band: None, lines , ..Tip::default() });
        }
    }
    // Waystones (Austin, 2026-12-14): a tiny crystal each, bright once you have reached it in
    // this realm. The mouse on one names it and its danger; a click on a reached one teleports
    // there, then the 10 s cooldown runs.
    if out_in_realm {
        if let Some(k) = g.map.realm_of(g.pos) {
            for (i, w) in g.map.realm_waystones(k).enumerate().take(lw_shared::terrain::MAX_WAYSTONES) {
                let reached = g.waystones & (1u64 << i) != 0;
                let (px, py) = to_map(w.at.0 as f32 + 0.5, w.at.1 as f32 + 0.5);
                if px <= x + 4 || px >= x + mw - 4 || py <= my + 4 || py >= my + mh - 4 {
                    continue;
                }
                let col = if reached { WAYSTONE_LIT } else { 0x56707E };
                mini_icon(c, px, py, &MINI_CRYSTAL, col);
                if (ev.mouse.0 - px).abs() <= 4 && (ev.mouse.1 - py).abs() <= 5 && st.drag.is_none() {
                    let mut lines = vec![(format!("Danger {}", w.ring), SOFT)];
                    if reached {
                        let wait = (g.tp_ready_at - now).ceil();
                        lines.push(if wait > 0.0 { (format!("Teleport in {wait} s"), SOFT) } else { ("Click to teleport".to_string(), 0x9DFF7A) });
                        if ev.click && wait <= 0.0 {
                            acts.push(Act::Waystone(i as u8));
                        }
                    } else {
                        lines.push(("Not reached yet".to_string(), SOFT));
                    }
                    map_tip = Some(Tip { name: w.name().to_string(), name_col: col, band: None, lines , ..Tip::default() });
                }
            }
        }
    }
    // Tiny icons for what you can go to (elite lairs, portals, Pocket Dim's stations), each
    // named in a tooltip when the mouse is on it.
    let mut marks: Vec<(f32, f32, &[&str], u32, String, &str)> = Vec::new();
    if g.inside().is_none() {
        // Only lairs whose elite is alive right now.
        for (_, &(cx, cy, _)) in g.camps.iter().enumerate().filter(|(k, c)| c.2 == LAIR_MARK && g.lair_alive(*k)) {
            marks.push((cx + 0.5, cy + 0.5, &MINI_SKULL, 0xFF3B30, "Elite lair".to_string(), "Elite"));
        }
        // The world event's boss, in the realm you are in.
        let e = &g.journal.event;
        if e.active && g.map.realm_of(g.pos) == Some(e.realm as usize) {
            // A blue skull, like the elites' red ones (Austin, 2026-12-13).
            marks.push((e.x as f32 + 0.5, e.y as f32 + 0.5, &MINI_SKULL, EVENT_SKULL, g.content.monster(e.boss).name.clone(), "Event boss"));
        }
        for portal in &g.portals {
            let d = g.content.dungeon(portal.dungeon);
            marks.push((portal.x, portal.y, &MINI_PORTAL, d.color, d.name.clone(), "Dungeon portal"));
        }
    }
    if g.in_lobby() {
        let l = g.map.lobby();
        let at = |k: (i32, i32)| {
            let v = lw_shared::town::station_at(l, k);
            (v.x as f32 / ONE as f32, v.y as f32 / ONE as f32)
        };
        use lw_shared::town as t;
        for (k, pat, col, name, what) in [
            (t::EXCHANGE, &MINI_COIN[..], 0xFFD24A, "Market", "Trade with other players"),
            (t::SHOP, &MINI_COIN, 0x6FF05A, "Shop", "Buy keys and supplies"),
            (t::HIDEOUT_PORTAL, &MINI_CAVE, 0xB57CFF, "Hideout", "Your bank, pets and crafting stations"),
            (t::PRESTIGE, &MINI_STAR, 0xFFD36A, "The Ascendant", "Prestige at the highest level"),
            (t::WAYFINDER, &MINI_STAR, 0x7FD8FF, "The Wayfinder", "Daily missions"),
        ] {
            let (wx, wy) = at(k);
            marks.push((wx, wy, pat, col, name.to_string(), what));
        }
    }
    if g.map.in_hideout(g.pos) {
        use lw_shared::workshop as ws;
        for st in 0..ws::STATIONS as u8 {
            let v = ws::spot(&g.map, st);
            let (pat, col, what): (&[&str], u32, &str) = match st {
                ws::FORGE => (&MINI_ANVIL, FORGE, "Raise an item's rarity with ore"),
                ws::BENCH => (&MINI_BENCH, BENCH, "Make gear from materials"),
                ws::ENCHANT => (&MINI_STAR, ENCHANT, "Reroll enchantments"),
                _ => (&MINI_FLASK, ALCHEMY, "Brew potions from herbs"),
            };
            marks.push((v.x as f32 / ONE as f32, v.y as f32 / ONE as f32, pat, col, ws::NAMES[st as usize].to_string(), what));
        }
    }
    let gate = g.inside().map_or(g.map.portal(), |slot| g.map.pockets[slot].entrance);
    let gate_name = if g.in_lobby() { "Realm portal" } else if g.inside().is_some() { "Way out" } else { "Pocket Dim portal" };
    marks.push((gate.x as f32 / ONE as f32, gate.y as f32 / ONE as f32, &MINI_PORTAL, ACCENT, gate_name.to_string(), ""));
    for (wx, wy, pat, col, name, what) in marks {
        let (px, py) = to_map(wx, wy);
        if px > x + 4 && px < x + mw - 4 && py > my + 4 && py < my + mh - 4 {
            mini_icon(c, px, py, pat, col);
            if (ev.mouse.0 - px).abs() <= 5 && (ev.mouse.1 - py).abs() <= 5 && st.drag.is_none() {
                let lines = if what.is_empty() { Vec::new() } else { vec![(what.to_string(), SOFT)] };
                map_tip = Some(Tip { name, name_col: col, band: None, lines , ..Tip::default() });
            }
        }
    }
    // You: an arrow pointing where you face.
    {
        let a = g.heading as f32 / 65536.0 * std::f32::consts::TAU;
        let (fx, fy) = (a.cos(), a.sin());
        let (u, v) = (fx * cos + fy * sin, -fx * sin + fy * cos);
        let (cx, cy) = ((x + mw / 2) as f32, (my + mh / 2) as f32);
        for k in 0..6 {
            let t = k as f32;
            c.fill((cx + u * (t - 2.0)) as i32 - 1, (cy + v * (t - 2.0)) as i32 - 1, 3, 3, if k == 5 { 0xFFE066 } else { 0xFFFFFF });
        }
        c.fill(cx as i32 - 2, cy as i32 - 2, 4, 4, 0x05080C);
        c.fill(cx as i32 - 1, cy as i32 - 1, 2, 2, 0xFFFFFF);
    }
    // Pocket Dim shows how full it is against its cap (Austin: counted, never enforced).
    let place = if g.in_lobby() { format!("Pocket Dim  {}/{}", g.pocket_dim_count(), lw_shared::town::POCKET_DIM_CAP) } else if g.map.in_hideout(g.pos) { "Hideout".to_string() } else if g.in_dungeon() { g.dungeon.map(|k| abyss_stage(g, k)).map_or("Dungeon", |k| g.content.dungeon(k).name.as_str()).to_string() } else { g.realm_here().to_string() };
    c.text(small, x + 2, 13, &clip_text(small, &place, mw - 90), FROST);
    // Over the map's bottom-left corner: where you are in the realm and its danger ring.
    if !g.in_lobby() && !g.in_dungeon() {
        let here = g.map.poi_at(g.pos, &g.content.pois).map_or(lw_shared::zones::THEME_NAMES[g.map.zone(g.pos) as usize % lw_shared::zones::THEMES], |p| p.name.as_str());
        let ring = g.map.ring(g.pos);
        let mut ly = my + mh - small.line - 3;
        if ring > 0 {
            let danger = format!("Danger {ring}/{}", lw_shared::terrain::RINGS);
            c.label(small, x + 4, ly, &danger, danger_col(ring));
            ly -= small.line;
        }
        c.label(small, x + 4, ly, &clip_text(small, here, mw - 12), SOFT);
    }
    // The realm's state in the header's right corner: elites slain toward its collapse, then
    // the countdown.
    if let Some([_, _, slain, needed, secs, _]) = g.map.realm_of(g.pos).filter(|_| !g.in_dungeon()).map(|k| g.realm_state(k)).filter(|s| s[3] > 0) {
        let (text, color) = if secs > 0 { (format!("Collapsing {secs} s"), EMBER) } else { (format!("Elites {slain}/{needed}"), SOFT) };
        c.text(small, x + mw - small.width(&text) - 2, 13, &text, color);
    }

    {
        // North: straight up the world (-y), turned like everything else, pinned to the rim.
        let (nx, ny) = (-sin, -cos);
        let k = ((mw / 2 - 9) as f32 / nx.abs().max(1e-3)).min((mh / 2 - 9) as f32 / ny.abs().max(1e-3));
        let (px, py) = (x + mw / 2 + (nx * k) as i32, my + mh / 2 + (ny * k) as i32);
        c.shade(px - 6, py - 7, 12, 14, 0x000000, 150);
        c.label(small, px - small.width("N") / 2, py - 7, "N", 0xFFD24A);
    }

    // Crossing a danger edge (`terrain::DANGER_EDGES`): a short note near the top of the view
    // in the band's colour, then nothing (Austin, 2026-12-13: no standing banner).
    {
        let ring = if g.in_lobby() || g.in_dungeon() || g.inside().is_some() { 0 } else { g.map.ring(g.pos) };
        let band = lw_shared::terrain::danger_band(ring);
        if band.map(|b| b.0) != st.band_was.map(|b| b.0) {
            if st.band_was.is_some() || band.is_some() {
                let text = format!("Danger {ring}");
                st.band_note = Some((text, band.map_or(SOFT, |b| b.1), now));
            }
            st.band_was = band;
        }
        if let Some((text, col, at)) = &st.band_note {
            let age = now - at;
            if age < 2.6 && ring > 0 {
                let alpha = if age > 2.0 { ((2.6 - age) / 0.6 * 256.0) as i32 } else { 256 };
                let (tw, cx) = (small.width(text), x0 / 2);
                // Under where a boss's health bar sits, so the two never overlap.
                c.shade(cx - tw / 2 - 10, 74, tw + 20, small.line + 8, 0x05080C, (150 * alpha / 256) as u32);
                c.label(small, cx - tw / 2, 78, text, *col);
            } else {
                st.band_note = None;
            }
        }
    }

    // The teleport cooldown: after any teleport (R home, a friend on the minimap) the next waits
    // TELEPORT_COOLDOWN (10 s). Only while it runs: a small box in the view's top-right corner
    // with a draining bar, red for a moment when R is pressed too early. (No PvP: see
    // `PVP_ENABLED`.)
    if !g.in_lobby() {
        let wait = g.teleport_wait();
        let locked = PVP_ENABLED && me.flags & SELF_PVP != 0;
        if wait > 0 || locked {
            let denied = now - st.denied_at < 1.6;
            let text = if locked { "1v1 fight".to_string() } else { format!("Teleport  {wait} s") };
            let bw = small.width(&text).max(78) + 16;
            // Left of the bug-report button in the view's top-right corner.
            let bx = x0 - bw - 44;
            c.shade(bx, 10, bw, small.line + 12, if denied { 0x5A0000 } else { 0x1A0A0A }, 170);
            c.label(small, bx + 8, 13, &text, if denied { 0xFF6A4A } else { 0xFFC9B8 });
            let full = (lw_shared::class::TELEPORT_COOLDOWN_SECS as i32).max(1);
            c.fill(bx + 4, 10 + small.line + 7, bw - 8, 2, 0x200000);
            c.fill(bx + 4, 10 + small.line + 7, (bw - 8) * (wait as i32).min(full) / full, 2, 0xFF6A4A);
        }
    }

    // Who you are, and the three bars.
    let mut y = my + mh + 12;
    let who = format!("Lv {}  {}", me.level, def.name);
    // The name gives way to the level and class (PRR-005 UIA-05: a 16-letter name ran under them).
    c.text(body, x, y, &clip_text(body, &g.name, w - small.width(&who) - 8), FROST);
    c.text(small, x + w - small.width(&who), y + 4, &who, CLASS_COLOR[g.class as usize % CLASS_COLOR.len()]);
    y += 26;
    bar(c, small, x, y, w, 18, me.hp as u32, me.max_hp as u32, 0xC8382E, &format!("{} / {}", me.hp, me.max_hp));
    bar(c, small, x, y + 21, w, 18, me.mp as u32, me.max_mp as u32, 0x2E6FC8, &format!("{} / {}", me.mp, me.max_mp));
    bar(c, small, x, y + 42, w, 7, me.xp_pct as u32, 100, 0x6FCF4A, "");
    y += 56;

    // The tabs: inventory, equipment, stats, social, like a backpack page or a side panel.
    // Stepping onto loot opens the inventory; carrying an item over a tab opens it.
    let bag = g.bag_here().is_some();
    if bag && !st.on_bag {
        st.tab = Tab::Inventory;
    }
    st.on_bag = bag;
    // The loot panel sits beside the sidebar, where a centred window can reach: hide it while
    // one is open (windows never overlap). Close the window to pick up loot.
    let bag = bag && !st.window_open;
    // Tabs across the panel's width, each an icon; the open one is raised (no underline,
    // UX-123).
    let (tw, th) = (w / Tab::ALL.len() as i32, 34);
    for (k, tab) in Tab::ALL.iter().enumerate() {
        let tx = x + k as i32 * tw;
        let on = st.tab == *tab;
        let over = inside(ev, tx, y, tw - 2, th);
        skin::get().frame(c, if on || over { Frame::ButtonHot } else { Frame::Button }, tx, y, tw - 2, th);
        if let Some(icon) = art.tab_icons.get(tab.icon()) {
            c.blit(icon, tx + (tw - 2) / 2, y + th / 2, &Look { alpha: if on || over { 256 } else { 170 }, ..Look::PLAIN });
        }
        // A pip on the inventory tab when loot lies underfoot and another tab is open.
        if *tab == Tab::Inventory && bag && !on {
            c.fill(tx + tw - 9, y + 3, 5, 5, RESIN);
        }
        if over && (ev.click || st.drag.is_some() || st.carrying) {
            st.tab = *tab;
        }
        if over && st.drag.is_none() {
            st.tip = Some(tab.name());
        }
    }
    y += th + 6;
    y += 4;
    let top = y;

    // Slots are 56 px on a 62 px pitch, four across, centred in the panel: what you wear on
    // top, then your pack (four rows). Loot underfoot opens in a panel beside the sidebar, and
    // the consumable quick slots sit on an action bar at the bottom middle of the view.
    let quick_n = item::QUICK_SLOTS.min(g.quick.len()) as i32;
    // The consumable quick slots: a small row at the bottom of the sidebar, each the size
    // of a tab button.
    let (qw, qh) = (w / Tab::ALL.len() as i32 - 2, 34);
    let (quick_x, quick_y) = (x + (w - (quick_n * (qw + 2) - 2)) / 2, h - qh - 12);
    // Slots shrink when the window is short, so five pack rows always end above the quick row.
    let pitch = ((quick_y - 8 - top + 6) / 5).clamp(40, 62);
    #[allow(non_snake_case)]
    let (S, PITCH) = (pitch - 6, pitch);
    let icon_k = S as f32 / 56.0;
    let tab = st.tab;
    let grid_x = x + (w - (4 * PITCH - (PITCH - S))) / 2;
    let dims = |at: u8| if at >= AT_QUICK { (qw, qh) } else { (S, S) };
    let pack_y = top;
    // The Gear tab: weapon and ability on the left of your character, armour and ring on the
    // right.
    let gear_at = |k: i32| -> (i32, i32) { (if k < 2 { x } else { x + w - S }, top + 8 + (k % 2) * (PITCH + 14)) };
    let (loot_x, loot_y) = (x0 - (4 * PITCH - (PITCH - S)) - 22, h - 2 * PITCH - 22);
    let slot_at = |at: u8| -> (i32, i32) {
        match at {
            0..AT_PACK => gear_at(at as i32),
            AT_PACK..AT_BAG => (grid_x + (at - AT_PACK) as i32 % 4 * PITCH, pack_y + (at - AT_PACK) as i32 / 4 * PITCH),
            AT_BAG..AT_QUICK => (loot_x + (at - AT_BAG) as i32 % 4 * PITCH, loot_y + (at - AT_BAG) as i32 / 4 * PITCH),
            _ => (quick_x + (at - AT_QUICK) as i32 * (qw + 2), quick_y),
        }
    };
    // The action bar's and the loot panel's backs.
    let loot_rect = (loot_x - 10, loot_y - 28, 4 * PITCH - (PITCH - S) + 20, 2 * PITCH + 28);
    if bag {
        skin::boxed(c, loot_rect.0, loot_rect.1, loot_rect.2, loot_rect.3 + 2);
        c.text(small, loot_x, loot_y - 22, "Loot", FROST);
    }
    let over_view_ui = bag && inside(ev, loot_rect.0, loot_rect.1, loot_rect.2, loot_rect.3);
    let quick = AT_QUICK..AT_QUICK + quick_n as u8;
    let slots: Vec<u8> = match tab {
        Tab::Inventory => (AT_PACK..AT_PACK + PACK_SLOTS as u8).chain(if bag { AT_BAG..AT_BAG + 8 } else { 0..0 }).chain(quick).collect(),
        Tab::Gear => (0..4).chain(if bag { AT_BAG..AT_BAG + 8 } else { 0..0 }).chain(quick).collect(),
        _ => (if bag { AT_BAG..AT_BAG + 8 } else { 0..0 }).chain(quick).collect(),
    };
    match tab {
        Tab::Inventory => {}
        Tab::Gear => {
            // Your character, centred between the two columns of slots.
            let (cx, cy) = (x + w / 2, top + 8 + (2 * PITCH + 14) / 2 + 44);
            art.atlas.draw_sized(c, art.class_skin(g.class), IDLE, 16384, At::Time(now), cx, cy, &Look::PLAIN, 56);
            // What each slot holds, by name, under the figure.
            let mut ly = top + 2 * PITCH + 46;
            for k in 0..4usize {
                let (name, col) = match item::item(g.equip[k]) {
                    Some(it) => (it.name(), if it.mods.rarity > 0 { it.rarity_color() } else { FROST }),
                    None => ("empty".to_string(), MUTE),
                };
                if ly + 16 > quick_y - 4 {
                    break;
                }
                c.text(small, x, ly, item::SLOT_NAMES[k], MUTE);
                c.text(small, x + 70, ly, &clip_text(small, &name, w - 70), col);
                ly += 20;
            }
            let worn: [i32; 8] = std::array::from_fn(|k| g.equip.iter().filter_map(|&e| item::item(e)).map(|it| it.bonus()[k] as i32).sum());
            let names = ["HP", "MP", "ATT", "DEF", "SPD", "DEX", "VIT", "WIS"];
            let bonus: Vec<String> = (0..8).filter(|&k| worn[k] != 0).map(|k| format!("{:+} {}", worn[k], names[k])).collect();
            // Every bonus, wrapped onto as many lines as it takes (no label: Austin).
            ly += 6;
            let mut line = String::new();
            for b in &bonus {
                let next = if line.is_empty() { b.clone() } else { format!("{line}   {b}") };
                if small.width(&next) > w && !line.is_empty() {
                    if ly + 16 > quick_y - 4 {
                        break;
                    }
                    c.text(small, x, ly, &line, HAZE);
                    ly += 18;
                    line = b.clone();
                } else {
                    line = next;
                }
            }
            if !line.is_empty() && ly + 16 <= quick_y - 4 {
                c.text(small, x, ly, &line, HAZE);
            }
        }
        Tab::Stats => {
            let worn: [i32; 8] = std::array::from_fn(|k| g.equip.iter().filter_map(|&e| item::item(e)).map(|it| it.bonus()[k] as i32).sum());
            let full = ["Health", "Magic", "Attack", "Defense", "Speed", "Dexterity", "Vitality", "Wisdom"];
            let what = ["", "", "Damage you deal", "Damage taken off each hit", "How fast you move", "How fast you attack", "Health you regain", "Magic you regain"];
            // Each stat's mark: a small gem in its colour.
            let tint = [0, 0, 0xFF6A4A, 0x8FB4D8, 0x7CFF6A, 0xFFD24A, 0xFF5A7A, 0x7AD7FF];
            let mut ly = top;
            // Who you are: your character on a glowing pad, then name, level and progress.
            let col = CLASS_COLOR[g.class as usize % CLASS_COLOR.len()];
            skin::slot(c, x, ly, 92, 104, false);
            // Centred in its square and scaled to fill it (Austin, 2026-12-13).
            portrait(c, art, art.class_skin(g.class), IDLE, At::Time(now), x + 6, ly + 6, 80, 92, 200, false);
            let tx = x + 104;
            c.text(body, tx, ly + 4, &clip_text(body, &g.name, w - 104), FROST);
            c.text(small, tx, ly + 30, &format!("Lv {}", me.level), RESIN);
            c.text(small, tx + small.width(&format!("Lv {}", me.level)) + 8, ly + 30, def.name, col);
            bar(c, small, tx, ly + 54, w - 104, 16, me.xp_pct as u32, 100, 0x4FA83A, &format!("XP {}%", me.xp_pct));
            let pr = lw_shared::class::prestiges(&g.prestige);
            // Prestige, and the mode the character plays in.
            {
                let pre = if pr > 0 { format!("Prestige {pr}/{}  ", lw_shared::class::PRESTIGE_MAX) } else { String::new() };
                c.text(small, tx, ly + 78, &pre, 0xC89AFF);
                // The character's real mode (Austin 2026-12-18: a converted character still read
                // Permadeath here; the label was fixed text).
                let (mode, col, tip) = mode_label(g.soft);
                c.text(small, tx + small.width(&pre), ly + 78, mode, col);
                if inside(ev, tx, ly + 76, w - 104, 18) {
                    st.tip = Some(tip);
                }
            }
            ly += 108;
            // Stat rows close up in a short window, to leave the quick row its room.
            let rh = ((quick_y - 6 - ly - 40) / 6).clamp(17, 22);
            for k in 2..8 {
                let v = me.stats[k - 2] as i32;
                let over = inside(ev, x - 4, ly - 3, w + 8, rh);
                if over {
                    c.shade(x - 4, ly - 3, w + 8, rh, 0x2C4458, 160);
                    st.tip = Some(what[k]);
                }
                // A diamond gem.
                let (gx, gy) = (x + 8, ly + 8);
                for d in 0..5 {
                    c.fill(gx - d, gy - 4 + d, 2 * d + 1, 1, tint[k]);
                    c.fill(gx - d, gy + 4 - d, 2 * d + 1, 1, lw_draw::paint::darken(tint[k], 60));
                }
                c.text(small, x + 22, ly, full[k], FROST);
                // Prestige picks in this stat, in the prestige colour beside its name (Austin
                // took the gear bonus on the right for them).
                let picks = g.prestige.get(k).copied().unwrap_or(0);
                let mut after = x + 26 + small.width(full[k]);
                if picks > 0 {
                    let pp = format!("+{}", picks as u16 * lw_shared::class::PRESTIGE_GAIN[k]);
                    c.text(small, after, ly, &pp, 0xC89AFF);
                    after += small.width(&pp) + 6;
                }
                // Elixirs drunk of this stat, out of the class's cap, in teal.
                let drunk = g.elixirs.get(k).copied().unwrap_or(0);
                if drunk > 0 {
                    let cap = lw_shared::class::elixir_cap(g.class, k);
                    let ee = format!("{drunk}/{cap}");
                    c.text(small, after, ly, &ee, if drunk >= cap { 0xFFD24A } else { 0x7FE0C8 });
                }
                let bonus = if worn[k] != 0 { format!("({:+})", worn[k]) } else { String::new() };
                c.text(small, x + w - small.width(&bonus), ly, &bonus, if worn[k] > 0 { HAZE } else { EMBER });
                let num = v.to_string();
                c.text(small, x + w - 48 - small.width(&num), ly, &num, FROST);
                c.fill(x, ly + rh - 3, w, 1, LINE);
                ly += rh;
            }
            ly += 4;
            // The weapon and ability in numbers.
            let spec = item::fire_spec(g.class, g.equip[0]);
            for line in [
                format!("{} shot{} a pull, reach {:.1} tiles", spec.shots, if spec.shots == 1 { "" } else { "s" }, item::weapon_reach(&g.content, g.class, g.equip[0]) as f32 * spec.life_pct as f32 / 100.0 / ONE as f32),
                format!("Ability: {} ({} MP)", item::worn_ability(g.class, g.equip[1]).name, g.tune.ability_cost(item::ability_cost(g.class, g.equip[1])).0),
            ] {
                if ly + 16 > quick_y - 4 {
                    break;
                }
                c.text(small, x, ly, &clip_text(small, &line, w), SOFT);
                ly += 18;
            }
        }
        Tab::Social => {
            use lw_protocol::chat::{Friend, CLAN_MAX, FRIENDS_MAX, FRIEND_AWAY, FRIEND_HERE, FRIEND_OFF, RANK_LEADER, RANK_MEMBER, RANK_NAMES, RANK_OFFICER};
            let right_click = ev.rmb && !st.rmb_was;
            let menu_open = st.friend_menu.is_some();
            let mut ly = top;
            // Three small pages: Friends, Clan, Ignored.
            let pw = (w - 8) / 3;
            for (k, label) in ["Friends", "Clan", "Ignored"].into_iter().enumerate() {
                let (px, on) = (x + k as i32 * (pw + 4), st.social_page == k as u8);
                // The shared toggle (UX-123): rounded frame, no square fill, no underline.
                if toggle(c, small, ev, px, ly, pw, 24, label, on, true) && !menu_open {
                    st.social_page = k as u8;
                }
            }
            ly += 34;
            // Where someone is: a dot, the words and their colour.
            let place_of = |f: &Friend| match f.state {
                FRIEND_HERE => (0x58D36E, "Here".to_string(), HAZE),
                // Another world's name, cut to two fifths of the row (PRR-005 UIA-17: a long one
                // ran left over the friend's name and out across the world view).
                FRIEND_AWAY => (0xFFB648, clip_text(small, &f.world, w * 2 / 5), RESIN),
                _ => (0x4A5866, "Offline".to_string(), MUTE),
            };
            let order = |f: &Friend| match f.state {
                FRIEND_HERE => 0,
                FRIEND_AWAY => 1,
                _ => 2,
            };
            match st.social_page {
                1 => {
                    let clan = &g.clan;
                    if clan.name.is_empty() {
                        c.text(body, x, ly, "Clan", FROST);
                        if button(c, small, ev, x + w - 64, ly - 2, 64, 24, "Create", !menu_open) {
                            acts.push(Act::Prompt("/clan create ".into()));
                        }
                        ly += 30;
                        c.text(small, x, ly, "Not in a clan", MUTE);
                        ly += 18;
                        if !clan.invites.is_empty() {
                            ly += 10;
                            c.fill(x, ly - 6, w, 1, 0x2C4458);
                            c.text(small, x, ly, "Invites", SOFT);
                            ly += 22;
                        }
                        for inv in &clan.invites {
                            if ly + 24 > quick_y - 8 {
                                break;
                            }
                            c.text(small, x + 2, ly + 3, &clip_text(small, inv, w - 120), CLAN_TAG);
                            if button(c, small, ev, x + w - 112, ly, 56, 22, "Join", !menu_open) {
                                acts.push(Act::Say(format!("/clan join {inv}")));
                            }
                            if button(c, small, ev, x + w - 52, ly, 52, 22, "No", !menu_open) {
                                acts.push(Act::Say(format!("/clan decline {inv}")));
                            }
                            ly += 26;
                        }
                    } else {
                        c.text(body, x, ly, &clip_text(body, &clan.name, w - 80), CLAN_TAG);
                        let officer = clan.rank >= RANK_OFFICER;
                        if officer && button(c, small, ev, x + w - 64, ly - 2, 64, 24, "Invite", !menu_open && clan.members.len() < CLAN_MAX) {
                            acts.push(Act::Prompt("/clan invite ".into()));
                        }
                        ly += 22;
                        let on = clan.members.iter().filter(|(f, _)| f.state != FRIEND_OFF).count();
                        c.text(small, x, ly, &format!("{} members, {on} online. You are {}.", clan.members.len(), RANK_NAMES[clan.rank as usize % 3].to_ascii_lowercase()), MUTE);
                        ly += 24;
                        let mut list: Vec<&(Friend, u8)> = clan.members.iter().collect();
                        list.sort_by_key(|(f, r)| (order(f), std::cmp::Reverse(*r), f.name.to_ascii_lowercase()));
                        let rows = ((quick_y - 64 - ly) / 22).max(1) as usize;
                        let w = side_list(c, ev, &mut st.social_top[1], st.side_wheel, 0x50C1, x, ly, w, rows, 22, list.len());
                        for (f, rank) in list.iter().skip(st.social_top[1]).take(rows) {
                            let me = g.names.get(&g.id).is_some_and(|n| f.name.eq_ignore_ascii_case(n));
                            let over = !menu_open && inside(ev, x - 4, ly - 2, w + 8, 22);
                            if over {
                                c.shade(x - 4, ly - 2, w + 8, 22, 0x2C4458, 200);
                            }
                            let (dot, place, place_col) = place_of(f);
                            c.disc((x + 5) as f32, (ly + 9) as f32, 4.0, dot, 256);
                            let tag = match *rank {
                                RANK_LEADER => "Leader",
                                RANK_OFFICER => "Officer",
                                _ => "",
                            };
                            let name_w = w - 20 - small.width(&place) - 6 - if tag.is_empty() { 0 } else { small.width(tag) + 6 };
                            let shown = clip_text(small, &f.name, name_w);
                            let nw = c.text(small, x + 16, ly + 1, &shown, if f.state == FRIEND_OFF { MUTE } else if me { CLAN_TAG } else { FROST });
                            if !tag.is_empty() {
                                c.text(small, x + 22 + nw, ly + 1, tag, if *rank == RANK_LEADER { 0xE8C060 } else { ACCENT });
                            }
                            c.text(small, x + w - small.width(&place), ly + 1, &place, place_col);
                            if over && ev.click && !me {
                                acts.push(Act::Prompt(format!("/w {} ", f.name)));
                            }
                            if over && right_click && !me {
                                st.friend_menu = Some((Friend { name: f.name.clone(), state: f.state, world: f.world.clone() }, ev.mouse.0, ev.mouse.1));
                            }
                            ly += 22;
                        }
                        // At the bottom: how to talk to the clan, and leaving (a second click).
                        let by = quick_y - 58;
                        let armed = now - st.leave_armed < 3.0;
                        let label = if armed { "Click again to leave" } else { "Leave clan" };
                        if button(c, small, ev, x, by + 22, w, 24, label, !menu_open) {
                            if armed {
                                acts.push(Act::Say("/clan leave".into()));
                                st.leave_armed = 0.0;
                            } else {
                                st.leave_armed = now;
                            }
                        }
                    }
                }
                2 => {
                    // The ignore list: their chat and whispers never reach you.
                    c.text(body, x, ly, "Ignored", FROST);
                    c.text(small, x + body.width("Ignored") + 8, ly + 4, &format!("{}", g.ignored.len()), MUTE);
                    if button(c, small, ev, x + w - 64, ly - 2, 64, 24, "Add", !menu_open) {
                        acts.push(Act::Prompt("/ignore ".into()));
                    }
                    ly += 30;
                    if g.ignored.is_empty() {
                        c.text(small, x, ly, "Nobody ignored", MUTE);
                    }
                    let room = ((quick_y - 20 - ly) / 24).max(1) as usize;
                    let w = side_list(c, ev, &mut st.social_top[2], st.side_wheel, 0x50C2, x, ly, w, room, 24, g.ignored.len());
                    for name in g.ignored.iter().skip(st.social_top[2]).take(room) {
                        c.text(small, x + 4, ly + 1, &clip_text(small, name, w - 90), SOFT);
                        if button(c, small, ev, x + w - 80, ly - 2, 80, 22, "Unignore", !menu_open) {
                            acts.push(Act::Say(format!("/unignore {name}")));
                        }
                        ly += 24;
                    }
                }
                _ => {
                    c.text(body, x, ly, "Friends", FROST);
                    let count = format!("{}/{}", g.friends.len(), FRIENDS_MAX);
                    c.text(small, x + body.width("Friends") + 8, ly + 4, &count, MUTE);
                    if button(c, small, ev, x + w - 64, ly - 2, 64, 24, "Add", !menu_open) {
                        acts.push(Act::Prompt("/add ".into()));
                    }
                    ly += 30;
                    // Online first (here, then elsewhere), then offline, each by name.
                    let mut list: Vec<&Friend> = g.friends.iter().collect();
                    list.sort_by_key(|f| (order(f), f.name.to_ascii_lowercase()));
                    let rows = ((quick_y - 16 - ly) / 22).max(1) as usize;
                    if list.is_empty() {
                        c.text(small, x, ly, "No friends yet", MUTE);
                        ly += 18;
                    }
                    let w = side_list(c, ev, &mut st.social_top[0], st.side_wheel, 0x50C0, x, ly, w, rows, 22, list.len());
                    for f in list.iter().skip(st.social_top[0]).take(rows) {
                        let over = !menu_open && inside(ev, x - 4, ly - 2, w + 8, 22);
                        if over {
                            c.shade(x - 4, ly - 2, w + 8, 22, 0x2C4458, 200);
                        }
                        let (dot, place, place_col) = place_of(f);
                        c.disc((x + 5) as f32, (ly + 9) as f32, 4.0, dot, 256);
                        let name_w = w - 20 - small.width(&place) - 6;
                        c.text(small, x + 16, ly + 1, &clip_text(small, &f.name, name_w), if f.state == FRIEND_OFF { MUTE } else { FROST });
                        c.text(small, x + w - small.width(&place), ly + 1, &place, place_col);
                        if over && ev.click {
                            acts.push(Act::Prompt(format!("/w {} ", f.name)));
                        }
                        if over && right_click {
                            st.friend_menu = Some(((*f).clone(), ev.mouse.0, ev.mouse.1));
                        }
                        ly += 22;
                    }

                }
            }
            // The menu on a friend or clan member: message, teleport, join their world, and
            // what you may do to them.
            if let Some((f, mx, my)) = st.friend_menu.clone() {
                let mut items: Vec<(String, Act)> = vec![(format!("Message {}", f.name), Act::Prompt(format!("/w {} ", f.name)))];
                if f.state == FRIEND_HERE {
                    items.push((format!("Teleport to {}", f.name), Act::Say(format!("/tp {}", f.name))));
                }
                if f.state == FRIEND_AWAY {
                    items.push((format!("Hop to {} ({})", f.name, f.world), Act::HopTo(f.world.clone(), f.name.clone())));
                }
                let is_friend = g.friends.iter().any(|q| q.name.eq_ignore_ascii_case(&f.name));
                if st.social_page == 1 {
                    let mine = g.clan.rank;
                    let theirs = g.clan.members.iter().find(|(m, _)| m.name.eq_ignore_ascii_case(&f.name)).map_or(RANK_MEMBER, |m| m.1);
                    if mine == RANK_LEADER && theirs == RANK_MEMBER {
                        items.push((format!("Make {} an officer", f.name), Act::Say(format!("/clan promote {}", f.name))));
                    }
                    if mine == RANK_LEADER && theirs == RANK_OFFICER {
                        items.push((format!("Make {} a member", f.name), Act::Say(format!("/clan demote {}", f.name))));
                    }
                    if mine == RANK_LEADER {
                        items.push((format!("Make {} leader", f.name), Act::Say(format!("/clan leader {}", f.name))));
                    }
                    if mine >= RANK_OFFICER && theirs < mine {
                        items.push((format!("Remove {} from the clan", f.name), Act::Say(format!("/clan kick {}", f.name))));
                    }
                    if !is_friend {
                        items.push((format!("Add {} as a friend", f.name), Act::Say(format!("/add {}", f.name))));
                    }
                } else {
                    items.push((format!("Remove {}", f.name), Act::Say(format!("/del {}", f.name))));
                    if g.clan.rank >= RANK_OFFICER && !g.clan.name.is_empty() && !g.clan.members.iter().any(|(m, _)| m.name.eq_ignore_ascii_case(&f.name)) {
                        items.push((format!("Invite {} to the clan", f.name), Act::Say(format!("/clan invite {}", f.name))));
                    }
                }
                items.push((format!("Ignore {}", f.name), Act::Say(format!("/ignore {}", f.name))));
                let mw = items.iter().map(|(t, _)| small.width(t)).max().unwrap_or(0) + 20;
                let mh = items.len() as i32 * 22 + 6;
                let mx = mx.min(c.w as i32 - mw - 4);
                skin::get().frame(c, Frame::Button, mx, my, mw, mh);
                let mut picked = None;
                for (i, (label, _)) in items.iter().enumerate() {
                    let iy = my + 3 + i as i32 * 22;
                    let over = inside(ev, mx, iy, mw, 22);
                    if over {
                        c.shade(mx + 3, iy, mw - 6, 22, 0x2C4458, 230);
                    }
                    c.text(small, mx + 10, iy + 3, label, if over { FROST } else { SOFT });
                    if over && ev.click {
                        picked = Some(i);
                    }
                }
                if let Some(i) = picked {
                    acts.push(items.swap_remove(i).1);
                    st.friend_menu = None;
                } else if (ev.click || right_click) && !inside(ev, mx, my, mw, mh) {
                    st.friend_menu = None;
                }
            }
            let _ = ly;
        }
    }
    st.rmb_was = ev.rmb;
    let hover = slots.iter().copied().find(|&at| {
        let (sx, sy) = slot_at(at);
        let (sw, sh) = dims(at);
        inside(ev, sx, sy, sw, sh)
    });
    st.hover = hover;
    for &at in &slots {
        let (sx, sy) = slot_at(at);
        let id = held(g, at);
        let quick = at >= AT_QUICK;
        let frame = if hover == Some(at) { Frame::SlotHot } else if at >= AT_BAG && !quick { Frame::SlotLoot } else { Frame::Slot };
        let (sw, sh) = dims(at);
        skin::get().frame(c, frame, sx, sy, sw, sh);
        // Rarer gear glows in its rarity's colour inside the slot's rim.
        if let Some(edge) = rarity_edge(id).filter(|_| hover != Some(at)) {
            c.outline(sx + 3, sy + 3, S - 6, S - 6, edge);
            c.shade(sx + 4, sy + 4, S - 8, S - 8, edge, 28);
        }
        if at < AT_PACK && id == 0 {
            let name = item::SLOT_NAMES[at as usize];
            c.text(small, sx + (S - small.width(name)) / 2, sy + 15, name, 0x2C3E50);
        }
        if quick {
            let k = (at - AT_QUICK) as usize;
            let key = st.keys.quick.get(k).map_or(String::new(), |&k| key_name(k));
            let (_, n) = g.quick[k];
            if st.drag != Some(at) && n > 0 {
                if let Some(sprite) = art.icon(id) {
                    c.blit_scaled(sprite, sx + sw / 2, sy + sh / 2, 28.0 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
                }
            }
            c.label(small, sx + 4, sy + (sh - small.line) / 2, &key, MUTE);
            if n > 0 {
                let n = n.to_string();
                c.label(small, sx + sw - small.width(&n) - 4, sy + (sh - small.line) / 2, &n, FROST);
            }
            continue;
        }
        // A pack slot shows the key that uses it.
        if (AT_PACK..AT_BAG).contains(&at) {
            if let Some(&k) = st.keys.pack.get((at - AT_PACK) as usize).filter(|&&k| k != 0) {
                c.text(small, sx + 3, sy + 1, &key_name(k), 0x3A4F63);
            }
        }
        if st.drag == Some(at) {
            continue;
        }
        if let (Some(sprite), Some(it)) = (art.icon(id), item::item(id)) {
            c.blit_scaled(sprite, sx + S / 2, sy + S / 2, icon_k, &Look::PLAIN);
            coin_amount(c, small, sx, sy, id);
            // A stack shows how many: materials, and ore, ingots, coal, fish and food too.
            if matches!(it.slot, item::MATERIAL | item::RESOURCE | item::FOOD) {
                let n = item::stack_count(id).to_string();
                c.label(small, sx + S - small.width(&n) - 3, sy + S - 17, &n, FROST);
            }
            if it.slot <= item::RING {
                c.label(small, sx + 3, sy + S - 17, &it.tier_label(), SOFT);
                // One pip a filled enchantment slot, in the rarity's colour.
                for k in 0..it.mods.rarity as i32 {
                    c.fill(sx + S - 7 - k * 6, sy + 4, 4, 4, it.rarity_color());
                }
            }
            // On the open trade: dimmed, so what is left to offer stands out.
            if (AT_PACK..AT_BAG).contains(&at) && st.offered >> (at - AT_PACK) & 1 != 0 {
                c.shade(sx + 2, sy + 2, S - 4, S - 4, 0x000000, 150);
            }
        }
    }

    // The coin stack menu: split some off (to trade an exact amount), or offer it whole.
    let mut menu_click = false;
    if let Some((slot, mx, my)) = st.coin_menu {
        let have = item::coins_of(g.pack.get(slot as usize).copied().unwrap_or(0));
        match have {
            None => st.coin_menu = None,
            Some(n) => {
                let mut items: Vec<(String, Act)> = Vec::new();
                if st.barter_open {
                    items.push(("Offer all on the trade".to_string(), Act::Offer(slot)));
                }
                for (k, &amount) in lw_protocol::SPLIT_AMOUNTS.iter().enumerate() {
                    if k == 0 && n >= 2 {
                        items.push((format!("Split off half ({})", item::short_gold((n / 2) as i64)), Act::Split(slot, 0)));
                    } else if k > 0 && amount < n {
                        items.push((format!("Split off {}", item::coin_label(amount).0), Act::Split(slot, k as u8)));
                    }
                }
                let free = g.pack.iter().any(|&p| p == 0);
                let mw = items.iter().map(|(t, _)| small.width(t)).max().unwrap_or(0).max(small.width("No free slot to split into")) + 20;
                let rows = items.len().max(1) as i32;
                let mh = rows * 22 + 6;
                let mx = mx.min(c.w as i32 - mw - 4);
                let my = my.min(c.h as i32 - mh - 4);
                skin::get().frame(c, Frame::Button, mx, my, mw, mh);
                let mut picked = None;
                for (i, (label, act)) in items.iter().enumerate() {
                    let iy = my + 3 + i as i32 * 22;
                    let ok = free || matches!(act, Act::Offer(_));
                    let over = ok && inside(ev, mx, iy, mw, 22);
                    if over {
                        c.shade(mx + 3, iy, mw - 6, 22, 0x2C4458, 230);
                    }
                    c.text(small, mx + 10, iy + 3, label, if !ok { MUTE } else if over { FROST } else { SOFT });
                    if over && ev.click {
                        picked = Some(i);
                    }
                }
                if items.is_empty() || !free && !st.barter_open {
                    c.text(small, mx + 10, my + 3 + (rows - 1) * 22, if items.is_empty() { "Too few to split" } else { "No free slot to split into" }, EMBER);
                }
                if let Some(i) = picked {
                    acts.push(items.swap_remove(i).1);
                    st.coin_menu = None;
                    menu_click = true;
                } else if (ev.click || rclick) && !inside(ev, mx, my, mw, mh) {
                    st.coin_menu = None;
                    menu_click = ev.click;
                } else if inside(ev, mx, my, mw, mh) {
                    menu_click = ev.click;
                }
            }
        }
    }
    // A right-click on carried coins opens their menu (split, or offer on a trade).
    if rclick && st.drag.is_none() {
        if let Some(at) = hover.filter(|&at| (AT_PACK..AT_BAG).contains(&at) && item::coins_of(held(g, at)).is_some()) {
            st.coin_menu = Some((at - AT_PACK, ev.mouse.0 + 4, ev.mouse.1 + 4));
        }
    }
    // A right-click equips, swaps or takes off (what a double-click does).
    if rclick && st.drag.is_none() && st.coin_menu.map_or(true, |(s, _, _)| hover != Some(AT_PACK + s)) {
        if let Some(at) = hover.filter(|&at| held(g, at) != 0 && at < AT_QUICK) {
            if st.barter_open && (AT_PACK..AT_BAG).contains(&at) {
                acts.push(Act::Offer(at - AT_PACK));
            } else {
                acts.extend(quick_move(g, at));
            }
        }
    }
    // Mouse: a press picks an item up, a release puts it down, a quick second click acts.
    let released = st.was_down && !ev.lmb;
    st.was_down = ev.lmb;
    if ev.click && !menu_click {
        if let Some(at) = hover.filter(|&at| at >= AT_QUICK) {
            // A click on a quick slot drinks; dragging still takes one out.
            if held(g, at) != 0 {
                acts.push(Act::Drink(at - AT_QUICK));
                st.grab.press_once(at, ev.mouse, now);
            }
        } else if let Some(at) = hover.filter(|&at| st.barter_open && (AT_PACK..AT_BAG).contains(&at) && held(g, at) != 0) {
            // A player trade is open: click what to put on it (again to take it back).
            acts.push(Act::Offer(at - AT_PACK));
        } else if let Some(at) = hover.filter(|&at| st.market_open && (AT_PACK..AT_BAG).contains(&at) && held(g, at) != 0) {
            // At the Market, as in RuneScape: click what you want to sell.
            acts.push(Act::Sell(at - AT_PACK));
        } else if let Some(at) = hover.filter(|&at| held(g, at) != 0) {
            // The second press of a double-click uses or equips; a first press only waits to
            // see whether it becomes a drag (`Grab`).
            if st.grab.press(at, ev.mouse, now) {
                acts.extend(quick_move(g, at));
            }
        }
    }
    if let Some(at) = st.grab.hold(ev.lmb, ev.mouse, now) {
        st.drag = Some(at);
    }
    if released {
        if let Some(from) = st.drag.take() {
            match hover {
                // A consumable dropped on a quick slot joins it (if empty or of its kind).
                Some(to) if to >= AT_QUICK && from < AT_QUICK => {
                    if item::quick_kind_of(held(g, from)).is_some() {
                        acts.push(Act::Move(from, to));
                    }
                }
                // From one quick slot to another: the stack moves over, or the two swap.
                Some(to) if from >= AT_QUICK && to >= AT_QUICK && to != from => acts.push(Act::Move(from, to)),
                // Out of a quick slot: one potion, into an empty pack or bag slot.
                Some(to) if from >= AT_QUICK && to < AT_QUICK => {
                    if held(g, to) == 0 && to >= AT_PACK {
                        acts.push(Act::Move(from, to));
                    }
                }
                Some(to) if to != from && to < AT_QUICK => acts.push(Act::Move(from, to)),
                // Let go over the open bank: into it.
                None if from >= AT_PACK && from < AT_BAG && st.drop_zone.is_some_and(|(zx, zy, zw, zh)| ev.mouse.0 >= zx && ev.mouse.0 < zx + zw && ev.mouse.1 >= zy && ev.mouse.1 < zy + zh) => {
                    acts.push(Act::ToBank(from - AT_PACK));
                }
                None if from < AT_PACK && st.drop_zone.is_some_and(|(zx, zy, zw, zh)| ev.mouse.0 >= zx && ev.mouse.0 < zx + zw && ev.mouse.1 >= zy && ev.mouse.1 < zy + zh) => {
                    acts.push(Act::WornToBank(from));
                }
                None if st.drop_zone.is_some_and(|(zx, zy, zw, zh)| ev.mouse.0 >= zx && ev.mouse.0 < zx + zw && ev.mouse.1 >= zy && ev.mouse.1 < zy + zh) => {}
                // Let go over the world: onto the ground, into the bag here or a new one.
                None if ev.mouse.0 < x0 && !over_view_ui && from < AT_BAG => {
                    let spot = g.bag_here().and_then(|b| b.items.iter().position(|&i| i == 0)).unwrap_or(0);
                    acts.push(Act::Move(from, AT_BAG + spot as u8));
                }
                _ => {}
            }
        }
    }
    st.busy = ev.mouse.0 >= x0 || over_view_ui || st.drag.is_some() || st.grab.pending();

    // The ability has no bar here (it hid the loot bag's slots; Austin): its key is listed in
    // Esc > Settings > Controls. Auto-attack shows over the world, bottom left.
    // A status chip, not a key hint (Austin: no on-screen control hints); the key shows on hover.
    if autofire {
        let t = "Auto-fire";
        let (cx, cy, cw, ch) = (10, h - 74, small.width(t) + 20, small.line + 6);
        crate::skin::boxed(c, cx, cy, cw, ch);
        c.disc((cx + 8) as f32, (cy + ch / 2) as f32, 2.5, HAZE, 256);
        c.text(small, cx + 14, cy + 3, t, HAZE);
        if inside(ev, cx, cy, cw, ch) {
            text_tip(c, art, cx, cy - ch - 8, "Auto-fire is on (T)");
        }
    }

    // Over the world: only what the moment needs.
    let (vw, vh) = (x0, h);
    if !g.alive() {
        crate::chat::set_buff_row(0);
        c.shade(0, 0, vw, vh, 0x200404, 110);
        let (head, lines) = death_text(g.fell_for_good);
        c.label(&art.title, (vw - art.title.width(head)) / 2, vh / 2 - 60, head, EMBER);
        for (k, msg) in lines.iter().enumerate() {
            c.label(body, (vw - body.width(msg)) / 2, vh / 2 + 30 * k as i32, msg, FROST);
        }
    } else {
        let mut tail: Option<(String, u32)> = None;
        let prompt = match g.portal_here() {
            Some(Here::Realm(k)) if g.realm_state(k)[0] & 2 != 0 => Some(format!("{} has collapsed. Its portal is closed", g.realm_names[k])),
            Some(Here::Realm(k)) if g.realm_state(k)[4] != 0 => Some(format!("{} is collapsing. Its portal is closed ({} s)", g.realm_names[k], g.realm_state(k)[4])),
            Some(Here::Realm(k)) if g.realm_state(k)[1] as usize >= lw_protocol::REALM_CAP => Some(format!("{} is full ({}/{})", g.realm_names[k], g.realm_state(k)[1], lw_protocol::REALM_CAP)),
            Some(Here::Realm(k)) => Some(format!("Space   Enter {}", g.realm_names[k])),
            Some(Here::Dungeon { kind, secs, players }) => {
                let (text, danger) = dungeon_prompt(g.content.dungeon(kind), secs, players);
                tail = Some((danger, danger_col(g.content.dungeon(kind).danger)));
                Some(text)
            }
            Some(Here::Exit) => Some("Space   Leave, back to where you came in".to_string()),
            None => None,
        };
        if let Some(text) = prompt {
            // NPE-08: a dungeon's danger follows its name, in the danger edge's colour.
            let gap = body.width("   ");
            let tail_w = tail.as_ref().map_or(0, |(t, _)| gap + body.width(t));
            let tw = body.width(&text) + tail_w + 28;
            let (px, py) = crate::chat::prompt_at(vw, vh, tw, 36);
            skin::boxed(c, px, py, tw, 36);
            c.text(body, px + 14, py + 6, &text, FROST);
            if let Some((t, col)) = &tail {
                c.text(body, px + 14 + body.width(&text) + gap, py + 6, t, *col);
            }
        }
        // Status effects on you (UX-019, Austin 07:11 UTC): icons only, on the chat box's
        // bottom line in the middle so they never sit in the play area; the name and what it
        // does (`status::ABOUT`, GPL-07) show on hover. Timers are not on the wire. Good ones first, debuffs red-edged.
        // Each: (icon item or none, name, detail, colour, debuff).
        let m = g.smask();
        // The status id rides along for its icon (`Art::status_icons`).
        let mut on: Vec<(Option<Gear>, Option<u8>, String, String, u32, bool)> = (0..lw_shared::status::COUNT as u8)
            .filter(|&s| lw_shared::status::has(m, s) && s != lw_shared::status::INVINCIBLE)
            .map(|s| {
                let bad = !lw_shared::status::positive(s);
                (None, Some(s), lw_shared::status::NAMES[s as usize].to_string(), status_about(s, g.inspired_pct()), lw_shared::status::COLORS[s as usize], bad)
            })
            .collect();
        let luck = g.luck_left(now);
        if luck > 0 {
            on.insert(0, (Some(item::FORTUNE_ELIXIR as Gear), None, "Elixir of Fortune".to_string(), format!("{} min left", luck.div_ceil(60)), 0x22C08A, false));
        }
        if let Some((f, left)) = g.fed(now) {
            let what: Vec<String> = f.stats.iter().filter(|s| s.1 != 0).map(|&(st, v)| format!("+{v} {}", lw_shared::class::STAT_NAMES[st])).collect();
            let code = item::FOODS.iter().position(|x| std::ptr::eq(x, f)).map(|k| item::food(k as u8, 1));
            on.insert(0, (code, None, f.name.to_string(), format!("{}, {} min left", what.join(" "), left.div_ceil(60)), 0xE0A050, false));
        }
        let (cell, gap) = (28, 4);
        let total = on.len() as i32 * (cell + gap) - gap;
        let (mut sx, sy) = ((vw - total) / 2, vh - crate::chat::MARGIN - cell);
        crate::chat::set_buff_row(if on.is_empty() { 0 } else { cell + gap });
        let mut tip = None;
        for (icon, sid, name, detail, col, bad) in &on {
            c.shade(sx, sy, cell, cell, 0x0A0E14, 200);
            c.outline(sx, sy, cell, cell, if *bad { 0xC83A2E } else { 0x3A6A4A });
            let sprite = icon.and_then(|g| art.icon(g)).or_else(|| sid.and_then(|s| art.status_icons.get(s as usize)).filter(|sp| sp.bounds().is_some()));
            match sprite {
                Some(sp) => c.blit_scaled(sp, sx + cell / 2, sy + cell / 2, (cell - 4) as f32 / sp.w.max(sp.h).max(1) as f32, &Look::PLAIN),
                None => {
                    // No status art yet (UX-104): the status colour and its first two letters.
                    c.fill(sx + 3, sy + 3, cell - 6, cell - 6, lw_draw::paint::darken(*col, 120));
                    let ab: String = name.chars().filter(|ch| ch.is_alphanumeric()).take(2).collect();
                    c.label(small, sx + (cell - small.width(&ab)) / 2, sy + (cell - small.line) / 2, &ab, *col);
                }
            }
            if inside(ev, sx, sy, cell, cell) {
                tip = Some((name.clone(), detail.clone(), *col));
            }
            sx += cell + gap;
        }
        if let Some((name, detail, col)) = tip {
            // Above the chip, wrapped like every other tooltip (UX-024).
            let lines = [(name, col), (detail, MUTE)];
            let rows = tip_rows(small, &lines, TIP_TEXT_W);
            let tw = rows.iter().map(|(l, _, i)| i + small.width(l)).max().unwrap_or(0) + 2 * SP_M;
            let th = rows.len() as i32 * small.line + SP_M;
            lines_tip(c, art, (ev.mouse.0 - tw / 2).clamp(4, (vw - tw - 4).max(4)), sy - 8 - th, &lines);
        }
        // R is listed under Esc > Settings > Controls; the view only says so while it waits.
        if now - st.denied_at < 1.6 && g.teleport_wait() > 0 {
            let msg = format!("R - Teleport to Safety in {} s", g.teleport_wait());
            c.label(body, (vw - body.width(&msg)) / 2, vh / 2 - 120, &msg, EMBER);
        }
    }
    // A boss in sight shows its name, health and phase across the top (unless a server
    // announcement or the restart countdown has the top just now).
    if let Some(r) = g.boss_bar().filter(|_| !crate::restart::taken(g, now)) {
        let d = g.content.monster(r.kind());
        let (bw, bx) = (420.min(vw - 40), (vw - 420.min(vw - 40)) / 2);
        let phase = d.phase_at(r.hp31() as i32 * 100 / 31) + 1;
        skin::boxed(c, bx - 8, 8, bw + 16, 54);
        c.text(body, bx, 13, &d.name, FROST);
        // The world event's boss also shows the time it has left.
        let ev = &g.journal.event;
        let tag = if ev.active && r.kind() == ev.boss { format!("{}   Phase {} of {}", crate::missions::event_clock(g, now), phase, d.phases.len()) } else { format!("Phase {} of {}", phase, d.phases.len()) };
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
            crate::audio::status(),
        ];
        let lw = lines.iter().map(|l| small.width(l)).max().unwrap_or(0) + 20;
        skin::boxed(c, 12, 70, lw, lines.len() as i32 * 18 + 12);
        for (i, l) in lines.iter().enumerate() {
            c.text(small, 22, 76 + i as i32 * 18, l, SOFT);
        }
    }

    // The item under the mouse explains itself; the tooltip is drawn last in the frame
    // (`draw_tips`), over every window.
    st.item_tip = hover.filter(|_| st.drag.is_none()).and_then(|at| {
        // No "Right-click to ..." line: Austin's no-hint rule (PRR-005 UIA-13); the Controls
        // page lists the mouse actions.
        let tip = item_tip(g, held(g, at))?;
        // No "Item no." line: Austin 2026-12-18 (UX-120). Instance ids stay in
        // the save and the ledger (PERSIST-008).
        Some(tip)
    });
    if st.item_tip.is_none() {
        st.item_tip = map_tip;
    }
    if let Some(tip) = st.tip {
        let tw = small.width(tip).min(TIP_TEXT_W) + 2 * SP_M;
        text_tip(c, art, ev.mouse.0 - tw / 2, ev.mouse.1 + 22, tip);
    }
    acts
}

/// What a double-click (or the interact key, F) does with the item in slot `at`: equip gear
/// that fits, drink or open a consumable or key, take loot into the pack (a potion into a
/// quick slot of its kind, a material onto its stack), take worn gear off.
pub fn quick_move(g: &Game, at: u8) -> Option<Act> {
    if held(g, at) == 0 {
        return None;
    }
    let it = item::item(held(g, at));
    let free = g.pack.iter().position(|&i| i == 0).map(|i| AT_PACK + i as u8);
    match (at, it) {
        // Used where it is (the server says what each does): a Potion of Recall, food and a
        // forge plan too (live fix 2026-12-15: a double-click on them did nothing).
        (AT_PACK..AT_BAG, Some(it)) if matches!(it.slot, item::KEY | item::POTION | item::TOKEN | item::ELIXIR | item::RECALL | item::FOOD | item::PLAN) => Some(Act::Use(at - AT_PACK)),
        (AT_BAG..AT_QUICK, Some(_)) if item::quick_kind_of(held(g, at)).is_some() => {
            // Onto a stack of its kind with room, else an empty quick slot, else the pack.
            let kind = item::quick_kind_of(held(g, at));
            let fits = |q: &(u8, u8)| q.1 > 0 && Some(q.0) == kind && (q.1 as u32) < item::QUICK_MAX;
            let to = g.quick.iter().position(fits).or_else(|| g.quick.iter().position(|q| q.1 == 0));
            to.map(|q| AT_QUICK + q as u8).or(free).map(|to| Act::Move(at, to))
        }
        (AT_PACK..AT_BAG, Some(it)) if it.fits(g.class, it.slot) => Some(Act::Move(at, it.slot)),
        (AT_BAG..AT_QUICK, Some(it)) if it.slot == item::MATERIAL => {
            // Onto a stack of it in the pack with room, else an empty slot.
            let stack = g.pack.iter().position(|&p| item::material_of(p) == Some(it.kind) && item::stack_count(p) < item::STACK_MAX);
            stack.map(|i| AT_PACK + i as u8).or(free).map(|to| Act::Move(at, to))
        }
        (AT_BAG..AT_QUICK, Some(it)) if matches!(it.slot, item::RESOURCE | item::FOOD) => {
            // The same for ore, ingots, coal, fish and food: onto its stack first.
            let sid = item::bank_stack(it.gear());
            let stack = g.pack.iter().position(|&p| p != 0 && sid.is_some() && item::bank_stack(p) == sid && item::stack_count(p) < item::STACK_MAX);
            stack.map(|i| AT_PACK + i as u8).or(free).map(|to| Act::Move(at, to))
        }
        (0..AT_PACK, _) | (AT_BAG..AT_QUICK, _) => free.map(|to| Act::Move(at, to)),
        _ => None,
    }
}

/// An item's tooltip: its name, then lines.
#[derive(Clone, Debug, Default)]
pub struct Tip {
    pub name: String,
    pub name_col: u32,
    /// The rarity colour band along the top, if any.
    pub band: Option<u32>,
    pub lines: Vec<(String, u32)>,
    /// The item shown in a framed cell left of the name (0: none), and the short line under
    /// the name (rarity, kind, tier).
    pub icon: Gear,
    pub sub: String,
}

/// A tooltip line that is a divider between sections, not text.
pub const TIP_RULE: &str = "\u{1}";

/// The tooltip for an item code (gear, or a bank stack or egg): what it is, what it does,
/// who can use it and what it is worth.
/// The world event boss's minimap skull.
const EVENT_SKULL: u32 = 0x3FA9FF;
const MINI_SKULL: [&str; 6] = [".#####.", "#######", "#..#..#", "#######", ".##.##.", ".#.#.#."];
const MINI_PORTAL: [&str; 7] = [".###.", "#...#", "#.#.#", "#.#.#", "#.#.#", "#...#", ".###."];
const MINI_COIN: [&str; 7] = ["..#..", ".####", "#.#..", ".###.", "..#.#", "####.", "..#.."];
const MINI_ANVIL: [&str; 5] = ["#######", "######.", "..###..", "..###..", ".#####."];
const MINI_BENCH: [&str; 4] = ["#######", "#######", ".#...#.", ".#...#."];
const MINI_FLASK: [&str; 6] = ["..#..", "..#..", ".###.", "#####", "#####", ".###."];
const MINI_CAVE: [&str; 5] = [".###.", "#####", "##.##", "#...#", "#...#"];
const MINI_STAR: [&str; 5] = ["..#..", ".###.", "#####", ".###.", "..#.."];
/// A waystone: a little crystal.
const MINI_CRYSTAL: [&str; 6] = ["..#..", ".###.", ".###.", "#####", ".###.", "..#.."];
/// A reached waystone's colour, on the minimap and over its crystal.
pub const WAYSTONE_LIT: u32 = 0x7FE8FF;
/// A friend: a tiny figure (head and shoulders).
const MINI_FRIEND: [&str; 4] = [".#.", "###", ".#.", "#.#"];

/// A tiny minimap icon centred on (cx, cy): its pixels in `col` over a black rim.
fn mini_icon(c: &mut Canvas, cx: i32, cy: i32, pat: &[&str], col: u32) {
    let (h, w) = (pat.len() as i32, pat[0].len() as i32);
    let (x0, y0) = (cx - w / 2, cy - h / 2);
    for pass in 0..2 {
        for (r, row) in pat.iter().enumerate() {
            for (k, ch) in row.bytes().enumerate() {
                if ch != b'#' {
                    continue;
                }
                let (px, py) = (x0 + k as i32, y0 + r as i32);
                if pass == 0 {
                    c.fill(px - 1, py - 1, 3, 3, 0x05080C);
                } else {
                    c.fill(px, py, 1, 1, col);
                }
            }
        }
    }
}

/// What an item tooltip reads about the one looking at it: their class, what they wear (for the
/// comparison and set lines), their elixirs, and the content pack. In the world that is the
/// game; on the character screen, the card's own character (UX-124).
pub struct TipCtx<'a> {
    pub game: Option<&'a Game>,
    pub content: &'a lw_shared::content::Content,
    pub class: u8,
    pub equip: [Gear; item::EQUIP_SLOTS],
    pub elixirs: Option<&'a lw_shared::class::Elixirs>,
}

impl<'a> TipCtx<'a> {
    pub fn of(g: &'a Game) -> TipCtx<'a> {
        TipCtx { game: Some(g), content: &g.content, class: g.class, equip: g.equip, elixirs: Some(&g.elixirs) }
    }
}

pub fn item_tip(g: &Game, code: u64) -> Option<Tip> {
    item_tip_in(&TipCtx::of(g), code)
}

pub fn item_tip_in(g: &TipCtx, code: u64) -> Option<Tip> {
    use lw_shared::{class, town};
    if code == 0 {
        return None;
    }
    // Coins: the exact amount.
    if let Some(n) = item::coins_of(code) {
        let lines = vec![(format!("{} gold", item::short_gold(n as i64)), 0xE8C060), (item::item(code).map(|it| it.describe()).unwrap_or_default(), SOFT)];
        return Some(Tip { name: "Coins".to_string(), name_col: 0xFFD24A, band: None, lines , ..Tip::default() });
    }
    // No "Base price" line: an internal guide number that matched no price the player sees
    // (the shop said 1K beside "Base price: 800"; Austin 2026-12-16).
    // The Market's and the shop's stack codes describe the item they stand for: the Health
    // Potion stack as the potion (Austin 2026-12-16: it said "Crafting material").
    if code == town::stackable(3) {
        return item_tip_in(g, item::HEALTH_POTION as item::Gear);
    }
    let Some(it) = item::item(code).filter(|_| code & town::STACKABLE == 0 && town::egg_of(code).is_none()) else {
        // Bank stacks and eggs: a name and what it is.
        let what = if town::egg_of(code).is_some() { "Pet egg. Hatches any pet" } else { "Crafting material" };
        let name = g.game.map_or_else(|| item::item(code).map_or("?".to_string(), |i| i.name()), |gm| crate::trade::code_name(gm, code));
        return Some(Tip { name, name_col: FROST, band: None, lines: vec![(what.to_string(), SOFT)], ..Tip::default() });
    };
    let name = if it.slot == item::KEY { format!("{} Key", g.content.dungeon(it.kind).name) } else { it.name() };
    let gear_slot = it.slot <= item::RING;
    let rarity = (it.mods.rarity as usize).min(item::RARITY_NAMES.len() - 1);
    // Under the name: rarity, kind and tier ("Rare Sword, Tier 2"), for gear.
    let sub = if gear_slot {
        let tier = if it.untiered() { "Untiered".to_string() } else { format!("Tier {}", it.tier) };
        format!("{} {}, {tier}", item::RARITY_NAMES[rarity], it.kind_name())
    } else {
        String::new()
    };
    // Sections, each a list of lines; a rule goes between the ones that are not empty.
    let mut attack: Vec<(String, u32)> = Vec::new();
    let mut stats: Vec<(String, u32)> = Vec::new();
    let mut enchants: Vec<(String, u32)> = Vec::new();
    let mut who_lines: Vec<(String, u32)> = Vec::new();
    let mut compare: Vec<(String, u32)> = Vec::new();
    let who = if matches!(it.slot, item::WEAPON | item::ABILITY | item::ARMOR) { it.wearers() } else { Vec::new() };
    let device_name = |id: &str| g.content.devices.iter().find(|d| d.id == id).map_or(id.to_string(), |d| d.name.clone());
    // A pet egg: what its picture hints at (Austin 2026-12-18).
    if it.egg_rarity().is_some() {
        stats.push((lw_shared::pet::FAMILY_HATCHES[item::egg_family(code) as usize].to_string(), SOFT));
    }
    // What it does, from the class that uses it.
    let mut tier_line = None;
    if let Some(&c0) = who.first() {
        match it.slot {
            item::WEAPON => {
                // In the hands of whoever is looking, where they can wield it; with the
                // weapon's own pattern where its row has one.
                let c0 = if it.fits(g.class, item::WEAPON) { g.class } else { c0 };
                let (w, spec) = (class::wielded(c0, code), item::fire_spec(c0, item::plain_gear(code)));
                let shots = if spec.shots == 1 { "1 shot".to_string() } else { format!("{} shots", spec.shots) };
                let k = spec.dmg_pct as i32;
                attack.push((format!("{shots} of {}-{} damage", w.dmg.0 * k / 100, w.dmg.1 * k / 100), FROST));
                if let Some(p) = lw_shared::itemdef::pattern_of(code) {
                    let mut own = Vec::new();
                    if let Some(s) = p.shot {
                        own.push(g.content.shot(s).name.clone());
                    }
                    if p.rate_pct != 100 {
                        own.push(format!("rate {}%", p.rate_pct));
                    }
                    if p.pierce || p.shot.is_some_and(|s| g.content.shot(s).pierce) {
                        own.push("pierces".to_string());
                    }
                    if !own.is_empty() {
                        attack.push((own.join(", "), item::UNIQUE_COLOR));
                    }
                }
            }
            item::ABILITY => {
                // The viewer's own row where they can wear it (GPL-01: the Skull is the Death
                // Knight's and the Necromancer's, with different abilities): what the kernel
                // casts, `item::worn_ability(class, ..)`.
                let c0 = if it.fits(g.class, item::ABILITY) { g.class } else { c0 };
                let a = class::ability_style(c0, it.mods.variant);
                let inspired = g.game.map_or(0, |gm| gm.inspired_pct());
                attack.push((format!("{}: {}", a.name, class::ability_text(a, inspired)), FROST));
                attack.push((format!("Costs {} mana", a.cost), SOFT));
                tier_line = Some(ability_tier_line(a, it.power()));
            }
            _ => {}
        }
    }
    // The base: the tier bonus (its tier is under the name already) or the stats it adds.
    let base = it.describe();
    let base = if matches!(it.slot, item::WEAPON | item::ABILITY) { base.split_once(". ").map_or(String::new(), |(_, rest)| rest.to_string()) } else { base };
    // An ability's tier adds 20% a tier to damage but 15% to healing (GPL-06).
    let base = tier_line.unwrap_or(base);
    if !base.is_empty() {
        stats.push((base, if gear_slot { FROST } else { SOFT }));
    }
    // A set piece: its set, and how many of it are worn.
    if let Some((set, set_name, of)) = lw_shared::set::of(item::def_id(code)) {
        let worn = lw_shared::set::bonus(&g.equip).worn.iter().find(|w| w.0 == set).map_or(0, |w| w.1);
        stats.push((format!("{set_name} {worn}/{of}"), item::UNIQUE_COLOR));
        for (n, text) in lw_shared::set::set_lines(set, &device_name) {
            stats.push((format!("{n}: {text}"), if worn >= n { FROST } else { MUTE }));
        }
    }
    // Its own effect (an Untiered piece's, a ring's), in a line or two.
    if gear_slot {
        stats.extend(lw_shared::set::effect_lines(it.design(), &device_name).into_iter().map(|l| (l, item::UNIQUE_COLOR)));
    }
    if let Some(elixirs) = g.elixirs.filter(|_| it.slot == item::ELIXIR && it.kind != item::FORTUNE_KIND) {
        let k = it.kind as usize % class::STAT_COUNT;
        let (n, cap) = (elixirs[k], class::elixir_cap(g.class, k));
        let (line, col) = if n >= cap { (format!("Your {} has drunk all {cap} it can", class::class(g.class).name), EMBER) } else { (format!("Drunk {n} / {cap} for your {}", class::class(g.class).name), 0x7FE0C8) };
        stats.push((line, col));
    }
    // Enchantments, under their own rule; empty slots say so.
    if gear_slot && rarity > 0 {
        let uniques: Vec<bool> = it.mods.iter().map(|e| e.def().unique()).collect();
        for (i, l) in it.enchant_lines().into_iter().skip(1).enumerate() {
            enchants.push((l, if uniques.get(i) == Some(&true) { item::UNIQUE_COLOR } else { 0xB8E0FF }));
        }
        let free = rarity.saturating_sub(enchants.len());
        if free > 0 {
            enchants.push((format!("{free} empty enchant slot{}", if free == 1 { "" } else { "s" }), MUTE));
        }
    }
    // Who can use it: gear families are shared (all plate wearers share plate).
    if !who.is_empty() {
        let names = who.iter().map(|&c| class::class(c).name).collect::<Vec<_>>().join(", ");
        let col = if it.fits(g.class, it.slot) { 0x9DFF7A } else { EMBER };
        who_lines.push((names, col));
    } else if it.slot == item::RING {
        who_lines.push(("Any class".to_string(), 0x9DFF7A));
    }
    // Against what is worn in that slot: what changes if it goes on (green better, red worse).
    let worn = g.equip.get(it.slot as usize).copied().unwrap_or(0);
    if gear_slot && worn == 0 && it.fits(g.class, it.slot) {
        compare.push(("Nothing worn there".to_string(), MUTE));
    }
    if gear_slot && worn != 0 && worn != code && it.fits(g.class, it.slot) {
        if let Some(w) = item::item(worn) {
            let mut diffs: Vec<(String, u32)> = Vec::new();
            if matches!(it.slot, item::WEAPON | item::ABILITY) {
                let pcts = if it.slot == item::WEAPON { vec![("damage", 35)] } else { class::ability_tier_pcts(class::ability_style(g.class, it.mods.variant)) };
                for (what, per) in pcts {
                    let d = per * (it.power() as i32 - w.power() as i32);
                    if d != 0 {
                        diffs.push((format!("{d:+}% {what}"), if d > 0 { 0x9DFF7A } else { EMBER }));
                    }
                }
            }
            let (a, b) = (it.bonus(), w.bonus());
            for k in 0..class::STAT_COUNT {
                let d = a[k] as i32 - b[k] as i32;
                if d != 0 {
                    diffs.push((format!("{d:+} {}", class::STAT_NAMES[k]), if d > 0 { 0x9DFF7A } else { EMBER }));
                }
            }
            compare.push((format!("Against your {}", w.name()), MUTE));
            if diffs.is_empty() {
                compare.push(("No change".to_string(), SOFT));
            }
            compare.extend(diffs);
        }
    }
    let mut lines: Vec<(String, u32)> = Vec::new();
    for sec in [attack, stats, enchants, who_lines, compare] {
        if sec.is_empty() {
            continue;
        }
        if !lines.is_empty() {
            lines.push((TIP_RULE.to_string(), 0));
        }
        lines.extend(sec);
    }
    let band = (it.mods.rarity > 0).then(|| it.rarity_color());
    Some(Tip { name, name_col: if gear_slot { it.rarity_color() } else { FROST }, band, lines, icon: code, sub })
}

/// The tooltips of this frame (the sidebar's, or a window's), over everything else. Called
/// last in the frame, with `draw_drag`.
pub fn draw_tips(c: &mut Canvas, art: &Art, ev: &Events, tips: &[Option<&Tip>]) {
    let Some(t) = tips.iter().flatten().next() else { return };
    draw_tip_at(c, art, t, ev.mouse);
}

/// One tooltip, as if the mouse were at `mouse`.
pub fn draw_tip_at(c: &mut Canvas, art: &Art, t: &Tip, mouse: (i32, i32)) {
    let (small, body) = (&art.small, &art.body);
    const CELL: i32 = 40;
    let icon = if t.icon != 0 { art.icon(t.icon) } else { None };
    // The head: an icon cell when there is an item, the name, and the line under it.
    let lead = if icon.is_some() { CELL + 10 } else { 0 };
    let head_h = if icon.is_some() { CELL + 10 } else if t.sub.is_empty() { 28 } else { 46 };
    let line_h = |l: &str| if l == TIP_RULE { 11 } else { 18 };
    // UX-024: the body wraps at a fixed width (it ran across the whole window on a long set
    // bonus); the card is as wide as its widest row, the name or the line under it.
    let rows = tip_rows(small, &t.lines, TIP_TEXT_W);
    let tw = rows.iter().filter(|(l, _, _)| l != TIP_RULE).map(|(l, _, i)| i + small.width(l)).max().unwrap_or(0).max(lead + body.width(&t.name)).max(lead + small.width(&t.sub)) + SP_L;
    let th = 6 + head_h + rows.iter().map(|(l, _, _)| line_h(l)).sum::<i32>() + 6;
    let (w, h) = (c.w as i32, c.h as i32);
    // Left of the mouse when there is room (the sidebar is on the right), else right of it;
    // always inside the window.
    let tx = if mouse.0 - tw - 14 >= 4 { mouse.0 - tw - 14 } else { (mouse.0 + 18).min(w - tw - 4) }.max(4);
    let ty = (mouse.1 - 20).clamp(4, (h - th - 4).max(4));
    drop_shadow_r(c, tx, ty, tw, th, 3);
    skin::boxed(c, tx, ty, tw, th);
    if let Some(col) = t.band {
        c.fill(tx + 5, ty + 3, tw - 10, 2, col);
    }
    if let Some(sprite) = icon {
        let (ix, iy) = (tx + 10, ty + 8);
        skin::slot(c, ix, iy, CELL, CELL, false);
        if let Some(col) = t.band {
            c.outline(ix, iy, CELL, CELL, col);
        }
        c.blit_scaled(sprite, ix + CELL / 2, iy + CELL / 2, 32.0 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
    }
    let nx = tx + 12 + lead;
    if t.sub.is_empty() {
        let ny = if icon.is_some() { ty + 8 + (CELL - body.line) / 2 } else { ty + 6 };
        c.text(body, nx, ny, &t.name, t.name_col);
    } else {
        c.text(body, nx, ty + 6, &t.name, t.name_col);
        c.text(small, nx, ty + 30, &t.sub, MUTE);
    }
    let mut y = ty + 6 + head_h;
    for (l, col, indent) in &rows {
        if l == TIP_RULE {
            c.fill(tx + 10, y + 4, tw - 20, 1, LINE);
        } else {
            c.text(small, tx + 12 + indent, y, l, *col);
        }
        y += line_h(l);
    }
}

/// Can what is in slot `from` be put into slot `to` (and what is there come back)?
fn accepts(g: &Game, from: u8, to: u8) -> bool {
    let (a, b) = (held(g, from), held(g, to));
    let wear = |at: u8, what: Gear| at >= AT_PACK || what == 0 || item::item(what).is_some_and(|i| i.fits(g.class, at));
    match (from >= AT_QUICK, to >= AT_QUICK) {
        (false, true) => item::item(a).is_some_and(|i| i.slot == item::POTION),
        (true, false) => to >= AT_PACK && b == 0,
        _ => from != to && wear(to, a) && wear(from, b),
    }
}

/// The item being carried: a see-through slot-sized square at the mouse with the item in it,
/// its rim green over a slot that takes it, red over one that does not (`ok` None: neither).
pub fn drag_ghost(c: &mut Canvas, icon: Option<&lw_draw::gfx::Sprite>, mouse: (i32, i32), ok: Option<bool>) {
    const G: i32 = 46;
    let (x, y) = (mouse.0 - G / 2, mouse.1 - G / 2);
    c.shade(x, y, G, G, 0x0C151F, 150);
    let rim = match ok {
        Some(true) => 0x4FE05A,
        Some(false) => 0xFF4A3A,
        None => ACCENT,
    };
    c.outline(x, y, G, G, rim);
    if ok.is_some() {
        c.shade(x + 1, y + 1, G - 2, G - 2, rim, 40);
    }
    if let Some(s) = icon {
        c.blit_scaled(s, mouse.0, mouse.1, (G - 8) as f32 / crate::assets::ICON_FIT as f32, &Look { alpha: 200, ..Look::PLAIN });
    }
}

/// The item being dragged, drawn at the mouse. Called last in the frame, so it shows over
/// every window.
pub fn draw_drag(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, st: &Hud) {
    let Some(from) = st.drag else { return };
    let in_zone = st.drop_zone.is_some_and(|(zx, zy, zw, zh)| ev.mouse.0 >= zx && ev.mouse.0 < zx + zw && ev.mouse.1 >= zy && ev.mouse.1 < zy + zh);
    let ok = match st.hover {
        Some(to) => Some(accepts(g, from, to)),
        None if in_zone => Some(from < AT_BAG),
        None => None,
    };
    drag_ghost(c, art.icon(held(g, from)), ev.mouse, ok);
}

// ---- Settings and the Esc menu ---------------------------------------------------------------

/// What the player chose in Settings. Saved beside the game as `settings.cfg`, one
/// `key=value` a line; a missing or unknown line is left at its default.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Settings {
    /// How solid other players are drawn, in percent. 55 = 45% transparent. You (and, once
    /// there is a social system, your friends and clan) are always drawn solid.
    pub player_opacity: u32,
    /// How solid pets are drawn (everyone's), in percent; 0 hides them. 40 = 60% transparent.
    pub pet_opacity: u32,
    /// How solid other players' projectiles are drawn, in percent; 0 hides them. Enemy
    /// projectiles and your own are always solid.
    pub shot_opacity: u32,
    /// Show the ring around you that is your hit circle.
    pub hit_ring: bool,
    /// Aim at the enemy nearest the cursor, when one is within `AIM_ASSIST_TILES` of it.
    pub aim_assist: bool,
    /// The camera sits ahead of you (you stand low on the screen, more to see up the screen),
    /// instead of centred on you.
    pub offset_cam: bool,
    /// The F3 performance panel.
    pub perf: bool,
    /// Camera turn speed for Q and E, in percent of normal.
    pub turn_speed: u32,
    /// Tiles across the view: smaller is closer.
    pub zoom: u32,
    /// Which mouse cursor: 0 the system's, 1 and up the game's own (see `cursor.rs`).
    pub cursor: u32,
    /// The drawn cursor's size, in percent (Settings > Cursor size).
    pub cursor_size: u32,
    /// Whose health bars show (`render::BARS_*`): yours, yours and friends' (default), all.
    pub health_bars: u8,
    /// Mask rude words in chat.
    pub chat_filter: bool,
    /// What players say shows in a bubble over their heads.
    pub chat_bubbles: bool,
    /// Accessibility: no view sway (Drunk) and no swapped enemy looks (Hallucinating). The
    /// effects still apply and still show their chip; nothing that changes the rules is hidden.
    pub reduce_fx: bool,
    /// Accessibility: windows appear at once instead of fading in (UI-007).
    pub reduce_motion: bool,
    /// The rebindable keys.
    pub keys: Keys,
    /// Volumes, in percent: master, music, effects, interface, voice (Settings > Sound).
    pub sound: crate::audio::Volumes,
    /// The binding waiting for a key press on the Controls page (not saved).
    pub binding: Option<u8>,
}

impl Default for Settings {
    /// Austin's own settings (2026-12-12) are every new player's defaults. Cursor 5 is the
    /// "Red dot" in `cursors.json`.
    fn default() -> Settings {
        Settings { player_opacity: 60, pet_opacity: 100, shot_opacity: 20, hit_ring: false, aim_assist: false, offset_cam: false, perf: false, turn_speed: 150, zoom: 36, cursor: 5, cursor_size: 50, health_bars: crate::render::BARS_FRIENDS, chat_filter: true, chat_bubbles: true, reduce_fx: false, reduce_motion: false, keys: Keys::default(), sound: Default::default(), binding: None }
    }
}

impl Settings {
    pub fn load(path: &std::path::Path) -> Settings {
        let mut s = Settings::default();
        let mut volumes_current = false;
        // STAB-011: aim assist is off by default. Files saved before `aim_set=1` always wrote the
        // old default (on), so their value is not a player's choice and is ignored.
        let mut aim_saved = None;
        let mut aim_current = false;
        for line in std::fs::read_to_string(path).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            let num = v.parse::<u32>().ok();
            match k {
                "player_opacity" => s.player_opacity = num.unwrap_or(s.player_opacity).clamp(20, 100),
                "pet_opacity" => s.pet_opacity = num.unwrap_or(s.pet_opacity).min(100),
                "shot_opacity" => s.shot_opacity = num.unwrap_or(s.shot_opacity).min(100),
                "hit_ring" => s.hit_ring = v == "1" || v == "true",
                "aim_assist" => aim_saved = Some(v == "1" || v == "true"),
                "aim_set" => aim_current = v == "1",
                "offset_cam" => s.offset_cam = v == "1" || v == "true",
                "perf" => s.perf = v == "1" || v == "true",
                "turn_speed" => s.turn_speed = num.unwrap_or(s.turn_speed).clamp(25, 300),
                "zoom" => s.zoom = num.unwrap_or(s.zoom).clamp(16, 36),
                "cursor" => s.cursor = num.unwrap_or(s.cursor).min(32),
                "cursor_size" => s.cursor_size = num.unwrap_or(s.cursor_size).clamp(50, 250),
                "health_bars" => s.health_bars = num.unwrap_or(s.health_bars as u32).min(2) as u8,
                "chat_filter" => s.chat_filter = v == "1" || v == "true",
                "chat_bubbles" => s.chat_bubbles = v == "1" || v == "true",
                "reduce_fx" => s.reduce_fx = v == "1" || v == "true",
                "reduce_motion" => s.reduce_motion = v == "1" || v == "true",
                "quick_keys" | "pack_keys" => {
                    let keys: Vec<u8> = v.split(',').map(|k| k.trim().parse().unwrap_or(0)).collect();
                    let into: &mut [u8] = if k == "quick_keys" { &mut s.keys.quick } else { &mut s.keys.pack };
                    if keys.len() == into.len() {
                        into.copy_from_slice(&keys);
                    }
                }
                "interact_key" => s.keys.interact = v.parse().unwrap_or(b'F'),
                // Volumes saved before `volume_set=3` were older defaults (too quiet, then a bit loud).
                "volume_set" => volumes_current = v == "3",
                "volume_master" => s.sound.master = num.unwrap_or(s.sound.master).min(100),
                "volume_music" => s.sound.music = num.unwrap_or(s.sound.music).min(100),
                "volume_effects" => s.sound.effects = num.unwrap_or(s.sound.effects).min(100),
                "volume_ui" => s.sound.ui = num.unwrap_or(s.sound.ui).min(100),
                "volume_voice" => s.sound.voice = num.unwrap_or(s.sound.voice).min(100),
                _ => {}
            }
        }
        if !volumes_current {
            s.sound = Default::default();
        }
        if let (true, Some(on)) = (aim_current, aim_saved) {
            s.aim_assist = on;
        }
        // Saved before interact existed, health was on F: move it to interact's old place.
        let interact = s.keys.interact;
        for k in s.keys.quick.iter_mut().chain(s.keys.pack.iter_mut()) {
            if *k == interact {
                *k = if interact == b'F' { b'C' } else { 0 };
            }
        }
        s
    }

    pub fn save(&self, path: &std::path::Path) {
        let list = |keys: &[u8]| keys.iter().map(|k| k.to_string()).collect::<Vec<_>>().join(",");
        let text = format!(
            "player_opacity={}\npet_opacity={}\nshot_opacity={}\nhit_ring={}\naim_set=1\naim_assist={}\noffset_cam={}\nperf={}\nturn_speed={}\nzoom={}\ncursor={}\ncursor_size={}\nhealth_bars={}\nchat_filter={}\nchat_bubbles={}\nreduce_fx={}\nreduce_motion={}\nquick_keys={}\npack_keys={}\ninteract_key={}\nvolume_set=3\nvolume_master={}\nvolume_music={}\nvolume_effects={}\nvolume_ui={}\nvolume_voice={}\n",
            self.player_opacity, self.pet_opacity, self.shot_opacity, self.hit_ring as u8, self.aim_assist as u8, self.offset_cam as u8, self.perf as u8, self.turn_speed, self.zoom, self.cursor, self.cursor_size, self.health_bars, self.chat_filter as u8, self.chat_bubbles as u8, self.reduce_fx as u8, self.reduce_motion as u8, list(&self.keys.quick), list(&self.keys.pack), self.keys.interact, self.sound.master, self.sound.music, self.sound.effects, self.sound.ui, self.sound.voice
        );
        let _ = std::fs::write(path, text);
    }

    /// Player opacity as a draw alpha, 0..=256.
    pub fn player_alpha(&self) -> u32 {
        self.player_opacity * 256 / 100
    }

    /// Pet opacity as a draw alpha, 0..=256.
    pub fn pet_alpha(&self) -> u32 {
        self.pet_opacity * 256 / 100
    }

    /// Other players' projectiles' opacity as a draw alpha, 0..=256.
    pub fn shot_alpha(&self) -> u32 {
        self.shot_opacity * 256 / 100
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Page {
    #[default]
    Closed,
    Main,
    Settings,
    Controls,
    Sound,
    Shop,
    /// Not pages: they open the battle pass window (or its calendar) and close the menu.
    Pass,
    Calendar,
    /// As those: opens the Record window.
    Record,
}

thread_local! {
    /// The open menu page and how far its list is scrolled, in pixels.
    static MENU_SCROLL: std::cell::Cell<(Page, i32)> = const { std::cell::Cell::new((Page::Closed, 0)) };
}

/// A menu page's scrolling list: content between `top` and `bottom` on screen, `total`
/// pixels of it. The wheel over the panel scrolls; a bar on the right shows where you are.
struct Scroll {
    top: i32,
    bottom: i32,
    off: i32,
}

impl Scroll {
    fn new(c: &mut Canvas, ev: &Events, page: Page, panel: (i32, i32, i32, i32), top: i32, bottom: i32, total: i32) -> Scroll {
        let (mut p, mut off) = MENU_SCROLL.with(|m| m.get());
        if p != page {
            (p, off) = (page, 0);
        }
        let room = bottom - top;
        let max = (total - room).max(0);
        let (px, py, pw, ph) = panel;
        if ev.wheel != 0 && ev.mouse.0 >= px && ev.mouse.0 < px + pw && ev.mouse.1 >= py && ev.mouse.1 < py + ph {
            off -= ev.wheel.signum() * 40;
        }
        off = off.clamp(0, max);
        // The bar can be dragged as well as wheeled (UX-122).
        off = if max > 0 { scroll_bar(c, ev, 0x5C_0000 + page as u64, px + pw - 10, top, 4, room, off, max, room, total, true) } else { off };
        MENU_SCROLL.with(|m| m.set((p, off)));
        Scroll { top, bottom, off }
    }

    /// Where content laid out at `y` (as if unscrolled) is now.
    fn y(&self, y: i32) -> i32 {
        y - self.off
    }

    /// Whether a thing `h` tall at screen `y` is wholly in view (drawn and clickable).
    fn shows(&self, y: i32, h: i32) -> bool {
        y >= self.top && y + h <= self.bottom
    }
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
    let small = &art.small;
    let h = c.h as i32;
    c.shade(0, 0, c.w as i32, h, 0x000000, 120);
    let mut act = None;
    match *page {
        Page::Main => {
            // Shop, Battle Pass and Calendar live in the Rewards hub (star button, UX-017).
            let items = ["Resume", "Settings", "Record", "Switch character", "Log out", "Quit game"];
            // Two groups: play (Resume, Settings, Record), then leaving, set apart by a rule.
            let ph = TITLE_H + 12 + items.len() as i32 * 36 + 12 + 8;
            let (x, y, w, _) = window_at(view_w, h, 300, ph);
            if window(c, art, ev, x, y, w, ph, "Menu", ACCENT) {
                *page = Page::Closed;
            }
            for (i, label) in items.iter().enumerate() {
                let by = y + TITLE_H + 12 + i as i32 * 36 + if i >= 3 { 12 } else { 0 };
                if i == 3 {
                    c.fill(x + 16, by - 10, w - 32, 1, LINE);
                }
                // Resume is the likely choice: the primary look (UI-007).
                if button_as(c, small, ev, x + 16, by, w - 32, ACTION_H, label, true, i == 0) {
                    match i {
                        0 => *page = Page::Closed,
                        1 => *page = Page::Settings,
                        2 => *page = Page::Record,
                        3 => act = Some(MenuAct::SwitchCharacter),
                        4 => act = Some(MenuAct::Logout),
                        _ => act = Some(MenuAct::Quit),
                    }
                }
            }
        }
        Page::Settings | Page::Controls | Page::Sound => {
            // The old Controls and Sound pages are categories of the one Settings window now.
            if *page != Page::Settings {
                SET_CAT.with(|k| k.set(if *page == Page::Controls { CAT_CONTROLS } else { CAT_SOUND }));
                *page = Page::Settings;
            }
            settings_window(c, art, ev, page, s, view_w, h);
        }
        // Page::Shop opens the Rewards hub's Shop tab (main.rs, after this call).
        Page::Shop => {}
        Page::Closed | Page::Pass | Page::Calendar | Page::Record => {}
    }
    act
}

/// Settings categories, in rail order (UX-018).
const CATS: [&str; 6] = ["General", "Interface", "Camera", "Controls", "Sound", "Accessibility"];
const CAT_CONTROLS: u8 = 3;
const CAT_SOUND: u8 = 4;
/// Settings window: rail width, row pitch, the control column's width.
const RAIL_W: i32 = 148;
const SET_ROW: i32 = 32;
const CTRL_W: i32 = 200;
/// A key cell on the Controls page.
const KEY_W: i32 = 84;

thread_local! {
    /// The open Settings category.
    static SET_CAT: std::cell::Cell<u8> = const { std::cell::Cell::new(0) };
}

/// Opens Settings at the category named (lower case), for `--menu general|interface|...`.
pub fn settings_category(name: &str) -> bool {
    let Some(i) = CATS.iter().position(|c| c.to_lowercase() == name) else { return false };
    SET_CAT.with(|k| k.set(i as u8));
    true
}

/// Where a Settings page lays out its rows: one label column, one control column, every
/// row the same pitch; `y` runs unscrolled and `Scroll` maps it to the screen.
struct Lay {
    sc: Scroll,
    x: i32,
    w: i32,
    col: i32,
    y: i32,
    hint: &'static str,
}

impl Lay {
    /// A section header: small muted caps with a rule after it.
    fn section(&mut self, c: &mut Canvas, small: &Font, t: &str) {
        let y = self.sc.y(self.y) + 6;
        if self.sc.shows(y, small.line) {
            c.text(small, self.x + 12, y, t, MUTE);
            let after = self.x + 12 + small.width(t) + 8;
            c.fill(after, y + small.line / 2, self.x + self.w - 22 - after, 1, LINE);
        }
        self.y += 26;
    }

    /// A setting row: hover band, label, the hint on hover. Gives the row's screen y when it
    /// is in view (so its control draws and takes clicks), and moves on a row.
    fn row(&mut self, c: &mut Canvas, small: &Font, ev: &Events, label: &str, hint: &'static str) -> Option<i32> {
        let y = self.sc.y(self.y);
        self.y += SET_ROW;
        if !self.sc.shows(y, SET_ROW - 4) {
            return None;
        }
        if inside(ev, self.x + 4, y, self.w - 18, SET_ROW - 4) {
            c.fill(self.x + 4, y, self.w - 18, SET_ROW - 4, PANEL_2);
            self.hint = hint;
        }
        c.text(small, self.x + 12, y + (SET_ROW - 4 - small.line) / 2, label, FROST);
        Some(y + 2)
    }
}

/// A choice: arrows either side of the value, the same width on every row. -1, 0 or +1.
fn stepper(c: &mut Canvas, small: &Font, ev: &Events, x: i32, y: i32, value: &str) -> i32 {
    let minus = button(c, small, ev, x, y, 24, 24, "<", true);
    let plus = button(c, small, ev, x + CTRL_W - 24, y, 24, 24, ">", true);
    let v = clip_text(small, value, CTRL_W - 56);
    c.text(small, x + (CTRL_W - small.width(&v)) / 2, y + (24 - small.line) / 2, &v, FROST);
    plus as i32 - minus as i32
}

/// An on/off switch: a pill with the knob at the side it stands for, and the word beside it
/// (the state never rests on colour alone). Clicking the switch or the word flips it.
fn switch(c: &mut Canvas, small: &Font, ev: &Events, x: i32, y: i32, on: bool) -> bool {
    let hot = inside(ev, x, y, CTRL_W, 24);
    let (tw, th, ty) = (40, 18, y + 3);
    let (track, edge) = if on { (0x1E5A72, ACCENT) } else { (0x1A2029, if hot { SOFT } else { LINE }) };
    c.disc((x + th / 2) as f32, (ty + th / 2) as f32, th as f32 / 2.0, edge, 256);
    c.disc((x + tw - th / 2) as f32, (ty + th / 2) as f32, th as f32 / 2.0, edge, 256);
    c.fill(x + th / 2, ty, tw - th, th, edge);
    c.disc((x + th / 2) as f32, (ty + th / 2) as f32, th as f32 / 2.0 - 1.0, track, 256);
    c.disc((x + tw - th / 2) as f32, (ty + th / 2) as f32, th as f32 / 2.0 - 1.0, track, 256);
    c.fill(x + th / 2, ty + 1, tw - th, th - 2, track);
    let kx = if on { x + tw - th / 2 } else { x + th / 2 };
    c.disc(kx as f32, (ty + th / 2) as f32, th as f32 / 2.0 - 3.0, if on { FROST } else { MUTE }, 256);
    c.text(small, x + tw + 10, y + (24 - small.line) / 2, if on { "On" } else { "Off" }, if on { FROST } else { SOFT });
    if hot && ev.click {
        crate::audio::ui("click");
    }
    hot && ev.click
}

/// A rebindable key: the slot's name muted on the left, its key on the right.
fn key_cell(c: &mut Canvas, small: &Font, ev: &Events, x: i32, y: i32, w: i32, name: &str, key: &str, waiting: bool) -> bool {
    let hot = inside(ev, x, y, w, 24);
    skin::get().frame(c, if hot || waiting { Frame::ButtonHot } else { Frame::Button }, x, y, w, 24);
    let ty = y + (24 - small.line) / 2;
    c.text(small, x + 8, ty, name, MUTE);
    c.text(small, x + w - 8 - small.width(key), ty, key, if waiting { RESIN } else { FROST });
    if hot && ev.click {
        crate::audio::ui("click");
    }
    hot && ev.click
}

/// A fixed key: the same cap, not clickable.
fn key_cap(c: &mut Canvas, small: &Font, x: i32, y: i32, key: &str) {
    let w = (small.width(key) + 16).max(28);
    skin::slot(c, x, y + 1, w, 22, false);
    c.text(small, x + (w - small.width(key)) / 2, y + (24 - small.line) / 2, key, SOFT);
}

/// Settings (UX-018): one window, a category rail on the left, rows of label and control on
/// the right, Defaults for the open category and Back in the footer. Changes apply and save
/// as they are made.
fn settings_window(c: &mut Canvas, art: &Art, ev: &Events, page: &mut Page, s: &mut Settings, view_w: i32, h: i32) {
    let small = &art.small;
    let (x, y, w, wh) = window_at(view_w, h, 680, 470);
    if window(c, art, ev, x, y, w, wh, "Settings", ACCENT) {
        *page = Page::Closed;
        s.binding = None;
        return;
    }
    let mut cat = SET_CAT.with(|k| k.get()).min(CATS.len() as u8 - 1);
    // The rail: the open category lit with a bar at its left edge.
    let (rx, ry) = (x + 12, y + TITLE_H + 8);
    c.fill(x + 12 + RAIL_W + 8, y + TITLE_H + 4, 1, wh - TITLE_H - 56, LINE);
    for (i, name) in CATS.iter().enumerate() {
        let by = ry + i as i32 * 34;
        let hot = inside(ev, rx, by, RAIL_W, 30);
        let open = i as u8 == cat;
        if open || hot {
            c.fill(rx, by, RAIL_W, 30, PANEL_2);
        }
        if open {
            c.fill(rx, by, 3, 30, ACCENT);
        }
        c.text(small, rx + 14, by + (30 - small.line) / 2, name, if open { FROST } else if hot { FROST } else { SOFT });
        if hot && ev.click && !open {
            crate::audio::ui("click");
            cat = i as u8;
            s.binding = None;
            MENU_SCROLL.with(|m| m.set((Page::Closed, 0)));
        }
    }
    SET_CAT.with(|k| k.set(cat));
    // The page: heading, then the rows between it and the footer.
    let (px, pw) = (x + 12 + RAIL_W + 16, w - RAIL_W - 40);
    c.text(&art.body, px + 12, y + TITLE_H + 10, CATS[cat as usize], FROST);
    let (top, bottom) = (y + TITLE_H + 40, y + wh - 56);
    let total = settings_height(cat);
    let sc = Scroll::new(c, ev, Page::Settings, (px, top, pw, bottom - top), top, bottom, total);
    let mut l = Lay { y: top + 4, sc, x: px, w: pw, col: px + pw - 22 - CTRL_W, hint: "" };
    let d = Settings::default();
    match cat {
        0 => {
            l.section(c, small, "Combat");
            if let Some(ry) = l.row(c, small, ev, "Aim assist", "Aims at the enemy nearest the cursor (3 tiles).") {
                if switch(c, small, ev, l.col, ry, s.aim_assist) {
                    s.aim_assist = !s.aim_assist;
                }
            }
            if let Some(ry) = l.row(c, small, ev, "Show my hit circle", "The ring around you that enemy shots must touch.") {
                if switch(c, small, ev, l.col, ry, s.hit_ring) {
                    s.hit_ring = !s.hit_ring;
                }
            }
            if let Some(ry) = l.row(c, small, ev, "Health bars", "Whose health bars show over their heads.") {
                let v = stepper(c, small, ev, l.col, ry, ["Mine", "Mine and friends", "Everyone"][s.health_bars as usize % 3]);
                s.health_bars = ((s.health_bars as i32 + v).rem_euclid(3)) as u8;
            }
            l.section(c, small, "Chat");
            if let Some(ry) = l.row(c, small, ev, "Profanity filter", "Masks rude words in chat.") {
                if switch(c, small, ev, l.col, ry, s.chat_filter) {
                    s.chat_filter = !s.chat_filter;
                }
            }
            if let Some(ry) = l.row(c, small, ev, "Chat bubbles", "What players say shows over their heads.") {
                if switch(c, small, ev, l.col, ry, s.chat_bubbles) {
                    s.chat_bubbles = !s.chat_bubbles;
                }
            }
        }
        1 => {
            l.section(c, small, "Visibility");
            if let Some(ry) = l.row(c, small, ev, "Other players", "How solid other players are drawn. You stay solid.") {
                let v = stepper(c, small, ev, l.col, ry, &format!("{}%", s.player_opacity));
                s.player_opacity = (s.player_opacity as i32 + v * 5).clamp(20, 100) as u32;
            }
            if let Some(ry) = l.row(c, small, ev, "Pets", "How solid everyone's pets are drawn.") {
                let v = stepper(c, small, ev, l.col, ry, &if s.pet_opacity == 0 { "Hidden".into() } else { format!("{}%", s.pet_opacity) });
                s.pet_opacity = (s.pet_opacity as i32 + v * 10).clamp(0, 100) as u32;
            }
            if let Some(ry) = l.row(c, small, ev, "Other players' shots", "Enemy shots and yours always stay solid.") {
                let v = stepper(c, small, ev, l.col, ry, &if s.shot_opacity == 0 { "Hidden".into() } else { format!("{}%", s.shot_opacity) });
                s.shot_opacity = (s.shot_opacity as i32 + v * 10).clamp(0, 100) as u32;
            }
            l.section(c, small, "Cursor");
            if let Some(ry) = l.row(c, small, ev, "Cursor", "The pointer's look. Size is under Accessibility.") {
                let n = art.cursors.count();
                let v = stepper(c, small, ev, l.col, ry, art.cursors.name(s.cursor));
                s.cursor = ((s.cursor + n) as i32 + v) as u32 % n;
                art.cursors.draw(c, s.cursor, l.col - 24, ry + 12, s.cursor_size.min(100));
            }
            l.section(c, small, "Overlay");
            if let Some(ry) = l.row(c, small, ev, "Performance panel", "Frame time and network. F3 also toggles it.") {
                if switch(c, small, ev, l.col, ry, s.perf) {
                    s.perf = !s.perf;
                }
            }
        }
        2 => {
            l.section(c, small, "View");
            if let Some(ry) = l.row(c, small, ev, "Zoom", "Tiles across the view. The mouse wheel zooms too.") {
                let v = stepper(c, small, ev, l.col, ry, &format!("{} tiles", s.zoom));
                s.zoom = (s.zoom as i32 - v * 2).clamp(16, 36) as u32;
            }
            if let Some(ry) = l.row(c, small, ev, "Camera position", "Offset ahead shows more of the screen above you.") {
                if stepper(c, small, ev, l.col, ry, if s.offset_cam { "Offset ahead" } else { "Centred" }) != 0 {
                    s.offset_cam = !s.offset_cam;
                }
            }
            l.section(c, small, "Rotation");
            if let Some(ry) = l.row(c, small, ev, "Turn speed", "How fast Q and E turn the camera. Z faces north.") {
                let v = stepper(c, small, ev, l.col, ry, &format!("{}%", s.turn_speed));
                s.turn_speed = (s.turn_speed as i32 + v * 25).clamp(25, 300) as u32;
            }
        }
        3 => controls_page(c, small, ev, &mut l, s),
        4 => {
            l.section(c, small, "Volume");
            let v = &mut s.sound;
            let rows: [(&str, &'static str, &mut u32); 5] = [
                ("Master", "Everything at once.", &mut v.master),
                ("Music", "Follows where you are and what you fight.", &mut v.music),
                ("Effects", "Combat and the world. Only your own attacks sound.", &mut v.effects),
                ("Interface", "Clicks and windows.", &mut v.ui),
                ("Voice", "Characters' voices.", &mut v.voice),
            ];
            for (name, hint, value) in rows {
                if let Some(ry) = l.row(c, small, ev, name, hint) {
                    *value = slider(c, ev, l.col, ry + 5, CTRL_W - 52, *value);
                    let t = if *value == 0 { "Off".to_string() } else { format!("{}%", *value) };
                    c.text(small, l.col + CTRL_W - small.width(&t), ry + (24 - small.line) / 2, &t, FROST);
                }
            }
        }
        _ => {
            l.section(c, small, "Visual");
            if let Some(ry) = l.row(c, small, ev, "Reduce screen effects", "No view sway or swapped looks. Effects still apply.") {
                if switch(c, small, ev, l.col, ry, s.reduce_fx) {
                    s.reduce_fx = !s.reduce_fx;
                }
            }
            if let Some(ry) = l.row(c, small, ev, "Reduce motion", "Windows appear at once.") {
                if switch(c, small, ev, l.col, ry, s.reduce_motion) {
                    s.reduce_motion = !s.reduce_motion;
                }
            }
            if let Some(ry) = l.row(c, small, ev, "Cursor size", "Makes the pointer easier to follow.") {
                let v = stepper(c, small, ev, l.col, ry, &format!("{}%", s.cursor_size));
                s.cursor_size = (s.cursor_size as i32 + v * 25).clamp(50, 250) as u32;
            }
        }
    }
    let hint = l.hint;
    // Footer: Defaults for this category under the rail, the hovered row's hint, Back.
    let fy = y + wh - 44;
    c.fill(x + 10, fy - 8, w - 20, 1, LINE);
    if button(c, small, ev, x + 12, fy, RAIL_W, ACTION_H, "Defaults", true) {
        match cat {
            0 => (s.aim_assist, s.hit_ring, s.health_bars, s.chat_filter, s.chat_bubbles) = (d.aim_assist, d.hit_ring, d.health_bars, d.chat_filter, d.chat_bubbles),
            1 => (s.player_opacity, s.pet_opacity, s.shot_opacity, s.cursor, s.perf) = (d.player_opacity, d.pet_opacity, d.shot_opacity, d.cursor, d.perf),
            2 => (s.zoom, s.offset_cam, s.turn_speed) = (d.zoom, d.offset_cam, d.turn_speed),
            3 => (s.keys, s.binding) = (d.keys, None),
            4 => s.sound = d.sound,
            _ => (s.reduce_fx, s.reduce_motion, s.cursor_size) = (d.reduce_fx, d.reduce_motion, d.cursor_size),
        }
    }
    let note = hint;
    c.text(small, px + 12, fy + (ACTION_H - small.line) / 2, &clip_text(small, note, x + w - 12 - ACTION_W - 12 - px - 12), if hint.is_empty() { MUTE } else { SOFT });
    if button(c, small, ev, x + w - 12 - ACTION_W, fy, ACTION_W, ACTION_H, "Back", true) {
        *page = Page::Main;
        s.binding = None;
    }
}

/// How tall a Settings category's rows are, unscrolled.
fn settings_height(cat: u8) -> i32 {
    let (sections, rows) = match cat {
        0 => (2, 5),
        1 => (3, 5),
        2 => (2, 3),
        4 => (1, 5),
        5 => (1, 2),
        _ => return controls_height(),
    };
    8 + sections * 26 + rows * SET_ROW
}

/// The fixed keys the Controls page lists after the rebindable ones.
/// Every key and mouse action the game handles that is not rebindable (NPE-07: Austin's
/// rule is that controls live only on this page, so it lists them all).
const FIXED_KEYS: [(&str, &str); 18] = [
    ("Move", "W A S D"),
    ("Attack", "Left mouse"),
    ("Ability", "Space / Right mouse"),
    ("Use or equip an item", "Double-click / Right-click"),
    ("Move an item", "Drag"),
    ("Split coins", "Right-click coins"),
    ("Trade with a player", "Right-click them"),
    ("Auto-fire", "T"),
    ("Teleport to safety", "R"),
    ("Turn the camera", "Q / E"),
    ("Camera to north", "Z"),
    ("Zoom", "Mouse wheel"),
    ("Use a portal or station", "Space"),
    ("Chat", "Enter"),
    ("Whisper / clan chat", "/w name  /c"),
    ("Damage meter at the dummies", "/dps"),
    ("Performance panel", "F3"),
    ("Menu", "Esc"),
];

fn controls_height() -> i32 {
    let cols = 5;
    8 + 26 + SET_ROW + 26 + PACK_SLOTS.div_ceil(cols) as i32 * 30 + 26 + SET_ROW + 26 + FIXED_KEYS.len() as i32 * 26
}

/// Settings > Controls: the quick slots, the pack slots and interact are rebindable (click a
/// key, press the new one; Esc keeps the old); the rest are listed as fixed keys.
fn controls_page(c: &mut Canvas, small: &Font, ev: &Events, l: &mut Lay, s: &mut Settings) {
    let waiting = s.binding;
    let key_of = |s: &Settings, i: usize| if waiting == Some(i as u8) { "...".to_string() } else { key_name(s.keys.all().nth(i).unwrap_or(0)) };
    let note = BIND_NOTE.with(|n| *n.borrow());
    let hint: &'static str = match (note, waiting.is_some()) {
        (Some(n), _) => n,
        (None, true) => "Press the new key. Esc keeps the old one.",
        (None, false) => "Click a key, then press the new one.",
    };
    l.section(c, small, "Quick slots");
    let ry = l.sc.y(l.y);
    l.y += SET_ROW;
    if l.sc.shows(ry, 24) {
        for q in 0..item::QUICK_SLOTS {
            let bx = l.x + 12 + q as i32 * (KEY_W + 6);
            if inside(ev, bx, ry, KEY_W, 24) {
                l.hint = hint;
            }
            let k = key_of(s, q);
            if key_cell(c, small, ev, bx, ry, KEY_W, &format!("{}", q + 1), &k, waiting == Some(q as u8)) {
                s.binding = Some(q as u8);
                BIND_NOTE.with(|n| *n.borrow_mut() = None);
            }
        }
    }
    l.section(c, small, "Inventory slots");
    for p in 0..PACK_SLOTS {
        let (col, row) = (p as i32 % 5, p as i32 / 5);
        let (bx, by) = (l.x + 12 + col * (KEY_W + 6), l.sc.y(l.y + row * 30));
        if !l.sc.shows(by, 24) {
            continue;
        }
        if inside(ev, bx, by, KEY_W, 24) {
            l.hint = hint;
        }
        let i = item::QUICK_SLOTS + p;
        let k = key_of(s, i);
        if key_cell(c, small, ev, bx, by, KEY_W, &format!("{}", p + 1), &k, waiting == Some(i as u8)) {
            s.binding = Some(i as u8);
                BIND_NOTE.with(|n| *n.borrow_mut() = None);
        }
    }
    l.y += PACK_SLOTS.div_ceil(5) as i32 * 30;
    l.section(c, small, "Actions");
    if let Some(ry) = l.row(c, small, ev, "Use item under the mouse", "Picks up, banks or equips the item under the mouse.") {
        let i = Keys::COUNT - 1;
        let k = key_of(s, i);
        if key_cell(c, small, ev, l.col, ry, KEY_W, "", &k, waiting == Some(i as u8)) {
            s.binding = Some(i as u8);
                BIND_NOTE.with(|n| *n.borrow_mut() = None);
        }
    }
    l.section(c, small, "Fixed keys");
    for (what, key) in FIXED_KEYS {
        let ry = l.sc.y(l.y);
        l.y += 26;
        if l.sc.shows(ry, 24) {
            c.text(small, l.x + 12, ry + (24 - small.line) / 2, what, SOFT);
            key_cap(c, small, l.col, ry, key);
        }
    }
    if let Some(i) = waiting {
        // The first key pressed takes the binding; Esc keeps the old one. A key in use
        // elsewhere swaps, and a fixed key is refused: both say so (checklist 5.4).
        if let Some(&key) = ev.pressed.first() {
            if key != KEY_ESC && !Keys::reserved(key) {
                let clash = s.keys.all().enumerate().any(|(j, k)| j != i as usize && k == key);
                s.keys.bind(i as usize, key);
                BIND_NOTE.with(|n| *n.borrow_mut() = clash.then_some("That key was in use: the two swapped"));
            } else if key != KEY_ESC {
                BIND_NOTE.with(|n| *n.borrow_mut() = Some("That key is fixed (see Fixed keys)"));
            }
            if key == KEY_ESC || !Keys::reserved(key) {
                s.binding = None;
            }
        }
    }
}

thread_local! {
    /// The last rebinding's note (a swap or a refused fixed key), shown as the Controls hint.
    static BIND_NOTE: std::cell::RefCell<Option<&'static str>> = const { std::cell::RefCell::new(None) };
}

/// In the Abyss, which of its stages (the legendary chain from `first`) you stand in: the
/// stage of the nearest place a monster lives. Anywhere else, the dungeon itself.
fn abyss_stage(g: &Game, first: u8) -> u8 {
    let Some(p) = g.map.pocket_at(g.pos).filter(|&s| s == lw_shared::terrain::ABYSS).map(|s| &g.map.pockets[s]) else { return first };
    let Some(near) = (0..p.homes.len()).min_by_key(|&k| p.homes[k].dist2(g.pos)) else { return first };
    let stage = p.stages.iter().position(|&(a, b)| near >= a && near <= b).unwrap_or(0);
    let mut d = first;
    for _ in 0..stage {
        d = g.content.dungeon(d).next.unwrap_or(d);
    }
    if p.boss.dist2(g.pos) < p.homes[near].dist2(g.pos) {
        while let Some(n) = g.content.dungeon(d).next {
            d = n;
        }
    }
    d
}

/// A status's one-line effect for its hover (GPL-07, `status::ABOUT`); Inspired adds its
/// damage where the world turns that on (GPL-05).
pub fn status_about(s: u8, inspired_pct: i32) -> String {
    let about = lw_shared::status::ABOUT[s as usize % lw_shared::status::COUNT];
    if s == lw_shared::status::INSPIRED && inspired_pct > 0 {
        format!("{about} and hit {inspired_pct}% harder")
    } else {
        about.to_string()
    }
}

/// An ability item's tier bonus in words (GPL-06): "Damage +40%", "Healing +30%", both, or
/// "Power +40%" for an ability that does neither; empty at tier 0.
pub fn ability_tier_line(a: &lw_shared::class::Ability, power: u8) -> String {
    if power == 0 {
        return String::new();
    }
    let parts: Vec<String> = lw_shared::class::ability_tier_pcts(a).into_iter().map(|(w, p)| format!("{w} +{}%", p * power as i32)).collect();
    let line = parts.join(", ");
    let mut c = line.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

/// The Stats tab's mode label, its colour and its tooltip (NPE-02: what a death really does,
/// `World::fall_soft` / `World::fall_for_good`; nothing is left on the ground).
pub fn mode_label(soft: bool) -> (&'static str, u32, &'static str) {
    if soft {
        ("Softcore", 0x9AD8FF, "Death keeps worn gear, level, elixirs and prestige; carried items are lost")
    } else {
        ("Permadeath", EMBER, "Death is for good: all gear is destroyed, prestige and elixirs are lost")
    }
}

/// The death screen's heading and lines (NPE-01): a Permadeath death is for good, a Softcore
/// one loses only what was carried (`World::fall_soft`).
pub fn death_text(for_good: bool) -> (&'static str, [&'static str; 2]) {
    if for_good {
        ("FALLEN FOR GOOD", ["Your gear is destroyed. Prestige and elixirs are lost", "Waking in Pocket Dim at level 1..."])
    } else {
        ("YOU FELL", ["Your pack is lost. Worn gear and level stay", "Waking in Pocket Dim..."])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// NPE-08: every dungeon's portal prompt names its danger level from the content row.
    #[test]
    fn a_dungeon_prompt_shows_its_danger() {
        let content = lw_shared::content::Content::shipped();
        assert!(!content.dungeons.is_empty());
        for d in content.dungeons.iter() {
            let (text, danger) = dungeon_prompt(d, 30, 0);
            assert!(text.contains(&d.name) && !text.contains("Danger"), "{text}");
            assert_eq!(danger, format!("Danger {}", d.danger));
            assert!((1..=20).contains(&d.danger), "{}: danger {}", d.id, d.danger);
            let (full, _) = dungeon_prompt(d, 30, dungeon::cap(d) as u8);
            assert!(full.contains("is full"));
        }
        assert_ne!(danger_col(1), danger_col(20));
    }

    /// GPL-01: an ability tooltip describes what the viewer's own class casts with it; the
    /// Skull shows the Necromancer's row to a Necromancer and the Death Knight's to a DK.
    #[test]
    fn a_skull_tooltip_follows_the_viewer_class() {
        use lw_shared::class::{ability_style, DEATH_KNIGHT, NECROMANCER, STYLES};
        let content = lw_shared::content::Content::shipped();
        let skull = item::starter(NECROMANCER).into_iter().filter_map(item::item).find(|i| i.slot == item::ABILITY).expect("a Skull");
        assert!(skull.fits(DEATH_KNIGHT, item::ABILITY), "the Skull is shared");
        let mut differ = false;
        for v in 0..STYLES as u8 {
            let mut it = skull;
            it.mods.variant = v;
            for class in [NECROMANCER, DEATH_KNIGHT] {
                let ctx = TipCtx { game: None, content: &content, class, equip: [0; item::EQUIP_SLOTS], elixirs: None };
                let tip = item_tip_in(&ctx, it.gear()).expect("a tip");
                let want = ability_style(class, v);
                assert!(tip.lines.iter().any(|l| l.0 == format!("{}: {}", want.name, want.what)), "class {class} style {v}: {:?}", tip.lines);
                assert!(tip.lines.iter().any(|l| l.0 == format!("Costs {} mana", want.cost)));
            }
            differ |= ability_style(NECROMANCER, v).what != ability_style(DEATH_KNIGHT, v).what;
        }
        assert!(differ);
    }

    /// GPL-05: the Ballad's tooltip says Inspired shots hit harder only when the world says
    /// so (`--inspired-dmg`, second crafting byte bit 2), with the kernel's number.
    #[test]
    fn the_ballad_tooltip_follows_the_world() {
        use lw_shared::class::BARD;
        let mut g = Game::for_test(BARD);
        let lute = item::starter(BARD).into_iter().filter_map(item::item).find(|i| i.slot == item::ABILITY).expect("a Lute");
        let line = |g: &Game| item_tip(g, lute.gear()).expect("a tip").lines.into_iter().find(|l| l.0.starts_with("Ballad")).expect("the Ballad").0;
        let off = line(&g);
        assert!(off.contains("fly farther") && !off.contains("harder") && !off.contains("enabled"), "{off}");
        g.workshop.econ = lw_shared::progression::EconConfig::from_craft_bytes(0, Some(lw_shared::progression::EconConfig { inspired_dmg: true, ..lw_shared::progression::EconConfig::LIVE }.craft_bits2()));
        let on = line(&g);
        assert!(on.ends_with(&format!("hit {}% harder", lw_shared::progression::INSPIRED_DMG_PCT)), "{on}");
    }

    /// GPL-06: a healing ability's tooltip shows the kernel's 15% a tier, not 20%.
    #[test]
    fn heal_tier_figures_match_the_kernel() {
        use lw_shared::class::{ability_heal, ability_damage, CLASSES, CLASS_COUNT, ABILITY_STYLES, STYLES};
        for c in 0..CLASS_COUNT {
            for a in std::iter::once(&CLASSES[c].ability).chain(ABILITY_STYLES[c][..STYLES].iter()) {
                let line = ability_tier_line(a, 10);
                if a.heal > 0 {
                    assert_eq!(ability_heal(a, 0, 10), a.heal * 250 / 100, "{}", a.name);
                    assert!(line.to_lowercase().contains("healing +150%"), "{}: {line}", a.name);
                }
                if a.dmg > 0 {
                    assert_eq!(ability_damage(a, 0, 0, 10), a.dmg * 3, "{}", a.name);
                    assert!(line.starts_with("Damage +200%"), "{}: {line}", a.name);
                }
            }
        }
        assert_eq!(ability_tier_line(&CLASSES[0].ability, 0), "");
    }

    /// GPL-07: every status on the hover row says what it does in one short line, not just
    /// "Helpful" or "Harmful"; Inspired names its damage only when it has some.
    #[test]
    fn status_hover_says_what_it_does() {
        use lw_shared::status::{ABOUT, COUNT, INSPIRED, SHOWN};
        let small = lw_draw::Fonts::load().small;
        for s in 0..COUNT as u8 {
            let t = status_about(s, 0);
            assert!(!t.is_empty() && t != "Helpful" && t != "Harmful", "{s}");
            assert!(small.width(&t) <= TIP_TEXT_W, "one line: {t}");
        }
        assert!(SHOWN.iter().all(|&s| !ABOUT[s as usize].is_empty()));
        assert!(!status_about(INSPIRED, 0).contains("harder"));
        assert!(status_about(INSPIRED, 20).ends_with("hit 20% harder"));
    }

    /// NPE-07: the Controls page lists every fixed key the game handles (`Keys::reserved`)
    /// and the mouse actions a new player needs.
    #[test]
    fn controls_page_lists_every_fixed_key() {
        let keys: Vec<&str> = FIXED_KEYS.iter().map(|k| k.1).collect();
        let has = |w: &str| keys.iter().any(|k| k.split([' ', '/']).any(|p| p == w));
        for k in (0..=255u8).filter(|&k| Keys::reserved(k)) {
            let name = match k {
                KEY_SPACE => "Space".to_string(),
                KEY_ESC => "Esc".to_string(),
                KEY_ENTER => "Enter".to_string(),
                KEY_F3 => "F3".to_string(),
                _ => (k as char).to_string(),
            };
            assert!(has(&name), "{name} is missing from Controls");
        }
        for w in ["Double-click", "Right-click", "Drag", "/dps"] {
            assert!(keys.iter().any(|k| k.contains(w)), "{w} is missing from Controls");
        }
    }

    /// NPE-01: the Softcore death screen never says the death is for good or that the level
    /// is lost; the Permadeath one says both.
    #[test]
    fn death_screen_matches_the_mode() {
        let (head, lines) = death_text(false);
        assert_eq!(head, "YOU FELL");
        assert!(lines.iter().all(|l| !l.contains("level 1") && !l.contains("Prestige")));
        let (head, lines) = death_text(true);
        assert_eq!(head, "FALLEN FOR GOOD");
        assert!(lines.iter().any(|l| l.contains("level 1")));
    }

    /// NPE-02: the kernel destroys a permadeath's gear (`World::fall_for_good`), so no death
    /// text says it is left on the ground.
    #[test]
    fn death_texts_say_gear_is_destroyed() {
        let (_, lines) = death_text(true);
        assert!(lines[0].contains("gear is destroyed"));
        let texts = [lines[0], lines[1], mode_label(false).2, mode_label(true).2, death_text(false).1[0]];
        for t in texts {
            assert!(!t.contains("where you fell") && !t.contains("drops for anyone"), "{t}");
        }
        assert!(mode_label(false).2.contains("destroyed"));
    }

    /// PRR-005 UIA-06/07: a Social list longer than its rows scrolls with the wheel over it,
    /// stops at both ends, and gives up width for the bar; a short list keeps its width.
    #[test]
    fn social_lists_scroll_to_every_entry() {
        let mut c = Canvas::new(300, 400);
        let ev = Events { mouse: (50, 60), ..Events::new(300, 400) };
        let mut top = 0;
        assert_eq!(side_list(&mut c, &ev, &mut top, -1, 1, 10, 50, 200, 8, 22, 5), 200, "fits: no bar");
        assert_eq!(top, 0);
        for _ in 0..60 {
            assert_eq!(side_list(&mut c, &ev, &mut top, -1, 1, 10, 50, 200, 8, 22, 50), 188);
        }
        assert_eq!(top, 42, "the last friend is reachable and the list stops there");
        side_list(&mut c, &ev, &mut top, 1, 1, 10, 50, 200, 8, 22, 50);
        assert_eq!(top, 41);
        let away = Events { mouse: (250, 390), ..Events::new(300, 400) };
        side_list(&mut c, &away, &mut top, 1, 1, 10, 50, 200, 8, 22, 50);
        assert_eq!(top, 41, "the wheel elsewhere leaves it");
    }

    /// UI-007: a window that was not drawn last frame fades in once; one drawn every frame
    /// does not; Reduce motion turns the fade off. The fade covers only the content.
    #[test]
    fn windows_fade_in_once_and_reduce_motion_skips_it() {
        let settling = || SETTLING.with(|s| s.borrow().len());
        let mut c = Canvas::new(64, 64);
        window_motion("Fade test", 0, 0, 60, 60);
        assert_eq!(settling(), 1, "a newly opened window settles in");
        motion_flush(&mut c);
        std::thread::sleep(std::time::Duration::from_secs_f32(WINDOW_IN + 0.02));
        window_motion("Fade test", 0, 0, 60, 60);
        assert_eq!(settling(), 0, "an open window drawn again is not faded");
        motion_flush(&mut c);
        REDUCE_MOTION.store(true, std::sync::atomic::Ordering::Relaxed);
        window_motion("Another window", 0, 0, 60, 60);
        REDUCE_MOTION.store(false, std::sync::atomic::Ordering::Relaxed);
        assert_eq!(settling(), 0, "reduce motion: no fade");
        motion_flush(&mut c);
    }

    /// STAB-011: aim assist is off by default for mouse and keyboard, a saved choice is kept,
    /// and files from before the fix (which always wrote the old "on" default) load as off.
    #[test]
    fn aim_assist_is_off_by_default_and_a_choice_is_kept() {
        assert!(!Settings::default().aim_assist);
        let dir = std::env::temp_dir().join(format!("lotl-aim-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("lotl.cfg");
        std::fs::write(&p, "hit_ring=0\naim_assist=1\n").unwrap();
        assert!(!Settings::load(&p).aim_assist, "an old file's forced default is ignored");
        let mut s = Settings::default();
        s.aim_assist = true;
        s.save(&p);
        assert!(Settings::load(&p).aim_assist, "turned on and saved: stays on");
        s.aim_assist = false;
        s.save(&p);
        assert!(!Settings::load(&p).aim_assist, "turned off and saved: stays off");
        assert!(!Settings::load(&dir.join("missing.cfg")).aim_assist, "no file: off");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Live fix 2026-12-15: the first press of a double-click no longer lifts the item; the
    /// second uses it. A drag starts only once the pointer moves or the button is held.
    #[test]
    fn a_double_click_uses_and_only_a_move_or_a_hold_drags() {
        let at = AT_PACK + 2;
        // Press, a pixel or two of jitter, release, press again: a double-click, no drag.
        let mut g = Grab::default();
        assert!(!g.press(at, (100, 100), 0.0));
        assert_eq!(g.hold(true, (102, 101), 0.05), None, "jitter is not a drag");
        assert_eq!(g.hold(false, (102, 101), 0.09), None, "let go: a click");
        assert!(g.press(at, (101, 100), 0.2), "the second press is a double-click");
        assert_eq!(g.hold(true, (101, 100), 0.25), None, "and lifts nothing");
        // Press and release in the same frame (a fast click): nothing lifts.
        let mut g = Grab::default();
        assert!(!g.press(at, (100, 100), 0.0));
        assert_eq!(g.hold(false, (100, 100), 0.0), None);
        assert!(!g.pending());
        // Too slow, or on another slot: not a double-click.
        let mut g = Grab::default();
        g.press(at, (100, 100), 0.0);
        g.hold(false, (100, 100), 0.05);
        assert!(!g.press(at, (100, 100), 0.5), "too slow");
        g.hold(false, (100, 100), 0.55);
        assert!(!g.press(at + 1, (140, 100), 0.6), "another slot");
        // Moving the pointer `DRAG_PIXELS` lifts it.
        let mut g = Grab::default();
        g.press(at, (100, 100), 0.0);
        assert_eq!(g.hold(true, (100 + DRAG_PIXELS - 1, 100), 0.02), None);
        assert_eq!(g.hold(true, (100 + DRAG_PIXELS, 100), 0.03), Some(at), "moved: a drag");
        assert_eq!(g.hold(true, (130, 100), 0.04), None, "once");
        // Holding still `DRAG_HOLD` lifts it too.
        let mut g = Grab::default();
        g.press(at, (100, 100), 0.0);
        assert_eq!(g.hold(true, (100, 100), DRAG_HOLD - 0.01), None);
        assert_eq!(g.hold(true, (100, 100), DRAG_HOLD), Some(at), "held: a drag");
        // A quick slot's press drinks on its own; a second one soon after is no double-click.
        let mut g = Grab::default();
        g.press_once(AT_QUICK, (10, 10), 0.0);
        g.hold(false, (10, 10), 0.02);
        assert!(!g.press(AT_QUICK, (10, 10), 0.1));
    }

    /// Live fix 2026-12-15: a double-click (or right-click) on a Potion of Recall, food or a
    /// forge plan in the pack did nothing; it uses them now. A Potion of Recall can be dropped
    /// on a quick slot, and one double-clicked in a loot bag goes to a quick slot.
    #[test]
    fn a_potion_of_recall_is_used_and_slotted_like_a_consumable() {
        let mut g = Game::for_test(lw_shared::class::KNIGHT);
        let recall = item::consumable(item::RECALL_KIND);
        let food = item::food(0, 3);
        assert_eq!(item::item(food).map(|i| i.slot), Some(item::FOOD));
        for (k, what) in [recall, food, item::consumable(0)].into_iter().enumerate() {
            g.pack[k] = what;
            assert!(matches!(quick_move(&g, AT_PACK + k as u8), Some(Act::Use(s)) if s == k as u8), "slot {k} is used");
        }
        assert_eq!(item::quick_kind_of(recall), Some(item::RECALL_KIND));
        assert_eq!(item::quick_kind_of(food), None, "food is no quick-slot item");
        // In a loot bag: into an empty quick slot.
        g.quick = [(0, 3), (1, 3), (0, 0)];
        let (x, y) = (g.pos.x as f32 / lw_shared::fx::ONE as f32, g.pos.y as f32 / lw_shared::fx::ONE as f32);
        g.bags.push(crate::game::Bag { x, y, items: [recall, 0, 0, 0, 0, 0, 0, 0] });
        assert!(g.bag_here().is_some());
        assert!(matches!(quick_move(&g, AT_BAG), Some(Act::Move(AT_BAG, to)) if to == AT_QUICK + 2));
        // Shown in its quick slot as itself.
        g.quick[2] = (item::RECALL_KIND, 1);
        assert_eq!(held(&g, AT_QUICK + 2), recall);
    }
}

#[cfg(test)]
mod layout_tests {
    /// UX-024: tooltip text wraps at `TIP_TEXT_W`, loses no words, and a set bonus's
    /// continuation rows hang under the text after "4: ".
    #[test]
    fn tooltip_rows_wrap_and_keep_every_word() {
        use super::{tip_rows, TIP_RULE, TIP_TEXT_W};
        let small = lw_draw::Fonts::load().small;
        let long = "4: +5% weapon damage. Every kill of a Poisoned enemy: Contamination, which spreads from each poisoned enemy it kills, 5 times at most, 4 new enemies each, 64 in all, 85% as strong each time".to_string();
        let lines = vec![("Power +120%".to_string(), 1), (TIP_RULE.to_string(), 0), (long.clone(), 2)];
        let rows = tip_rows(&small, &lines, TIP_TEXT_W);
        assert!(rows.len() >= 5, "{rows:?}");
        assert!(rows.iter().all(|(l, _, i)| l == TIP_RULE || i + small.width(l) <= TIP_TEXT_W), "{rows:?}");
        let indent = small.width("4: ");
        assert!(rows[3..].iter().all(|(_, c, i)| *c == 2 && *i == indent));
        let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
        let joined = rows[2..].iter().map(|r| r.0.clone()).collect::<Vec<_>>().join(" ");
        assert_eq!(words(&joined), words(&long));
        // A short line is left alone.
        assert_eq!(rows[0], ("Power +120%".to_string(), 1, 0));
    }

    /// PRR-005 UIA-09: a word longer than the row is cut between letters, in the shared wrap
    /// and the chat's, so no row is wider than its box and no letter is lost.
    #[test]
    fn long_words_break_inside_the_row() {
        let small = lw_draw::Fonts::load().small;
        let word = "W".repeat(140);
        for rows in [super::wrap(&small, &format!("ok {word} end"), 200), crate::chat::wrap(&small, "uiqa: ", &word, 200)] {
            assert!(rows.len() > 3 && rows.iter().all(|r| small.width(r) <= 200), "{rows:?}");
            assert_eq!(rows.concat().matches('W').count(), 140);
        }
        assert_eq!(super::wrap(&small, "short line", 200), vec!["short line".to_string()]);
    }

    /// UX-001: the class grid and its detail panel stay inside the window at every supported width.
    #[test]
    fn class_screen_fits_every_supported_width() {
        for w in [1024, 1280, 1366, 1600, 1920, 2048] {
            let (x0, cw, dw) = super::class_layout(w);
            let right = x0 + 7 * cw + 6 * 8 + 16 + dw;
            assert!(x0 >= 8 && right <= w - 8, "width {w}: grid from {x0} to {right}");
            assert!(dw >= 260 && cw >= 76, "width {w}: card {cw}, panel {dw}");
        }
    }

    /// UX-002: requirement rows count owned/required exactly, short-label gold, and name what is missing.
    #[test]
    fn requirement_rows() {
        use super::{all_met, missing_reason, Need};
        let ore = Need::new(None, "Iron Ore", 59, 60);
        assert!(!ore.ok());
        assert_eq!(ore.count(), "59/60");
        assert!(Need::new(None, "Iron Ore", 60, 60).ok());
        assert_eq!(Need::gold(1_500_000, 500_000).count(), "1.5M/500K".replace("1.5M", &lw_shared::item::short_gold(1_500_000)).replace("500K", &lw_shared::item::short_gold(500_000)));
        assert!(Need::gold(-5, 0).ok());
        assert_eq!(Need::flag("Pack space", false).count(), "");
        assert!(all_met(&[]));
        assert_eq!(missing_reason(&[ore.clone(), Need::flag("Pack space", true)]).as_deref(), Some("Missing: Iron Ore"));
        assert_eq!(missing_reason(&[ore.clone(), Need::flag("Pack space", false)]).as_deref(), Some("Missing 2 requirements"));
    }
}
