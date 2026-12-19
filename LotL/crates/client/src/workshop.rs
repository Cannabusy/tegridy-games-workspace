//! The hideout's crafting stations on the client: Austin's art standing in the room, idle or
//! working, and each station's window (walk up and press Space). The rules are the server's
//! (`lw_shared::workshop`, `kernel::world::stations`); this draws and asks.
//!
//! A station plays its working animation for `JOB_SECS` after you use it, and all the time it
//! is being upgraded. The workbench's hammer and saw and its dust are separate layers: the
//! item you made appears behind the dust cloud, on the bench, as if made right there.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{all_met, button, inside, missing_reason, needs_inline, Need, ACCENT, FROST, HAZE, LINE, MUTE, SOFT};
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::Events;
use lw_shared::fx::ONE;
use lw_shared::item::{self, Gear};
use lw_shared::workshop::{self as ws, ALCHEMY, BENCH, ENCHANT, FORGE, STATIONS};

/// When the dust is thick enough to hide the bench, the made item is there (frame of 29).
const ITEM_FRAME: usize = 13;
/// How long the made item stays on the bench after the work ends, in seconds.
const ITEM_STAYS: f64 = 4.0;

pub struct Shop {
    pub state: ws::Workshop,
    secs: u32,
    got_at: f64,
    have: bool,
    /// The window open, by station.
    pub open: Option<u8>,
    /// When each station last started a job (client time).
    working: [f64; STATIONS],
    /// What the workbench made last and when, to show on the bench.
    made: Option<(Gear, f64)>,
    /// The worn slot picked at the forge and the enchanting table.
    slot: u8,
    bench_slot: u8,
    bench_tier: u8,
    /// The pack slots picked to scrap at the forge, one bit each (several at once, Austin
    /// 2026-12-18), and whether Scrap was pressed once (the second press confirms: scrapping
    /// destroys the items).
    scrap: u32,
    scrap_armed: bool,
    /// Scrap requests still to send, one a frame (`ws::OP_SCRAP_MANY`, eight slots each).
    scrap_queue: Vec<(u8, u8, u8)>,
    /// The window shows the station's own upgrade instead of its jobs (the title bar's
    /// Upgrade toggle, REV-011).
    upgrade_view: bool,
    /// The tier picked on the workbench's Tools tab.
    tool_tier: u8,
    /// The alchemy table's tab: brewing (false) or cooking.
    cooking: bool,
    /// The forge's Blueprints tab: the page shown, and frames until the record is asked for again.
    plan_page: u8,
    plan_wait: u16,
    /// Set when the Blueprints tab wants the account's record from the server.
    pub want_record: bool,
    /// What the world charges (`S_WORKSHOP`'s last byte, `EconConfig::craft_bits`; live when a
    /// server sends none): every cost shown goes through it, like the server's (REV-002).
    pub econ: lw_shared::progression::EconConfig,
    /// What the world's Pet Sitter sells and its rarest guaranteed egg (`S_WORKSHOP`'s byte
    /// after the craft byte, `EggConfig::client_byte`, protocol 123; live when none is sent).
    pub eggs: lw_shared::pet::EggConfig,
}

impl Default for Shop {
    fn default() -> Self {
        Shop { state: ws::Workshop::default(), secs: 0, got_at: 0.0, have: false, open: None, working: [-99.0; STATIONS], made: None, slot: 0, bench_slot: 0, bench_tier: 0, scrap: 0, scrap_armed: false, scrap_queue: Vec::new(), upgrade_view: false, tool_tier: 0, cooking: false, plan_page: 0, plan_wait: 0, want_record: false, econ: lw_shared::progression::EconConfig::LIVE, eggs: lw_shared::pet::EGG_LIVE }
    }
}

impl Shop {
    /// `S_WORKSHOP`: the stations and the time left on an upgrade. Returns a line to float
    /// when an upgrade has just finished.
    pub fn on_message(&mut self, b: &[u8], now: f64) -> Option<String> {
        let (w, secs) = ws::Workshop::decode(b.get(1..)?)?;
        self.econ = lw_shared::progression::EconConfig::from_craft_bytes(b.get(1 + STATIONS + 5).copied().unwrap_or(0), b.get(1 + STATIONS + 7).copied());
        self.eggs = lw_shared::pet::EggConfig::from_client_byte(b.get(1 + STATIONS + 6).copied());
        let done = (0..STATIONS).find(|&s| self.have && w.tiers[s] > self.state.tiers[s]);
        (self.state, self.secs, self.got_at, self.have) = (w, secs, now, true);
        done.map(|s| format!("{} is now tier {}", ws::NAMES[s], w.tiers[s]))
    }

    /// Seconds left on the upgrade under way, counting down between messages.
    pub fn upgrade_left(&self, now: f64) -> f32 {
        (self.secs as f64 - (now - self.got_at)).max(0.0) as f32
    }

    fn busy(&self, st: u8, now: f64) -> bool {
        self.state.upgrading == Some(st) || now - self.working[st as usize] < ws::JOB_SECS as f64
    }

    /// Esc closes the window. True if it did.
    pub fn esc(&mut self) -> bool {
        self.scrap_armed = false;
        self.open.take().is_some()
    }
}

/// The station you stand at, alive.
pub fn near(g: &Game) -> Option<u8> {
    if !g.alive() {
        return None;
    }
    ws::near(&g.map, g.pos)
}

fn to_tiles(p: lw_shared::fx::V2) -> (f32, f32) {
    (p.x as f32 / ONE as f32, p.y as f32 / ONE as f32)
}

/// Where each station stands (and the anvil, as `STATIONS`), in tiles: for the renderer's
/// back-to-front order.
pub fn places(g: &Game) -> Vec<(u8, f32, f32)> {
    if !g.map.in_hideout(g.pos) {
        return Vec::new();
    }
    let mut v: Vec<(u8, f32, f32)> = (0..STATIONS as u8).map(|s| (s, to_tiles(ws::spot(&g.map, s)).0, to_tiles(ws::spot(&g.map, s)).1)).collect();
    let a = to_tiles(ws::anvil(&g.map));
    v.push((STATIONS as u8, a.0, a.1));
    v
}

/// One station (or the anvil: `STATIONS`) with its foot at (sx, sy).
pub fn draw_station(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, st: u8, sx: i32, sy: i32) {
    let shop = &g.workshop;
    let t = v.tile;
    let px = t / crate::props::STATION_PX;
    let props = &art.props;
    let draw = |c: &mut Canvas, name: &str, f: Option<usize>, dy: f32| {
        if let Some(p) = props.station(name) {
            let f = f.unwrap_or_else(|| p.frame_at(now));
            p.draw(c, f, sx, sy - (dy * px).round() as i32, t, 1.0, &Look::PLAIN);
        }
    };
    if st as usize == STATIONS {
        // The anvil works when the forge does.
        c.disc(sx as f32, sy as f32 - 2.0 * px, 0.55 * t, 0x000000, 50);
        draw(c, if shop.busy(FORGE, now) { "anvil-work" } else { "anvil-idle" }, None, 0.0);
        return;
    }
    let tier = shop.state.tier(st);
    let busy = shop.busy(st, now);
    let wide = !(st == ALCHEMY && tier == 1 || st == BENCH && tier == 1);
    c.disc(sx as f32, sy as f32 - 2.0 * px, if wide { 0.9 } else { 0.5 } * t, 0x000000, 35);
    let name = match st {
        FORGE => format!("forge{tier}-{}", if busy { "work" } else { "idle" }),
        ENCHANT => format!("enchant{tier}-{}", if busy { "work" } else { "idle" }),
        ALCHEMY => {
            // Tiers 2 and 3 light up when you come near; tier 1 has no lamp.
            let (mx, my) = g.me_at(1.0);
            let (ax, ay) = to_tiles(ws::spot(&g.map, ALCHEMY));
            let lit = (mx - ax).powi(2) + (my - ay).powi(2) < 25.0;
            let state = if busy { "work" } else if tier > 1 && !lit { "off" } else { "idle" };
            format!("alchemy{tier}-{state}")
        }
        _ => format!("bench{tier}"),
    };
    draw(c, &name, None, 0.0);
    let rise = props.station(&name).map_or(2.0, |p| p.rise());
    if st == BENCH {
        // The work: hammer and saw, and the dust in front; what was made appears behind the
        // dust once it hides the bench, and stays a while.
        let since = now - shop.working[BENCH as usize];
        let top = 13.0;
        let tools = props.station("bench-tools");
        let frames = tools.map_or(1, |p| p.frames());
        let f = (since * tools.map_or(12.0, |p| p.fps as f64)).max(0.0) as usize;
        let upgrading = shop.state.upgrading == Some(BENCH);
        let shown = match shop.made {
            Some((made, at)) if at == shop.working[BENCH as usize] && f >= ITEM_FRAME && since < ws::JOB_SECS as f64 + ITEM_STAYS => Some(made),
            _ => None,
        };
        if let Some(icon) = shown.and_then(|m| art.icon(m)) {
            let k = 0.6 * t / icon.w.max(icon.h).max(1) as f32;
            c.blit_scaled(icon, sx, sy - ((top + 9.0) * px) as i32, k, &Look::PLAIN);
        }
        if upgrading || f < frames {
            let f = if f >= frames { (now * 12.0) as usize % frames } else { f };
            draw(c, "bench-tools", Some(f), top);
            draw(c, "bench-dust", Some(f), top);
        }
    }
    let label = match shop.state.upgrading.filter(|&u| u == st) {
        Some(_) => format!("{}  upgrading {}", ws::NAMES[st as usize], clock(shop.upgrade_left(now))),
        None => format!("{}  T{tier}", ws::NAMES[st as usize]),
    };
    art.tag(c, sx, sy - ((rise + 0.45) * t) as i32, &label, 0xFFFFFF);
}

fn clock(secs: f32) -> String {
    crate::ui::clock(secs.ceil() as f64)
}

/// Herb, ore and essence in the pack.
fn carried(g: &Game) -> [u32; 3] {
    [0, 1, 2].map(|k| item::stack_total(&g.pack, k))
}

fn cost_text(cost: ws::Cost) -> String {
    let parts: Vec<String> = cost.iter().enumerate().filter(|(_, &n)| n > 0).map(|(k, n)| format!("{n} {}", ws::MATERIALS[k])).collect();
    if parts.is_empty() { "free".into() } else { parts.join(", ") }
}

/// A recipe's herb/ore/essence (the non-zero ones) and ingots as requirement rows, counted in
/// the pack as the server counts them (`carried`, `has_ingots`).
fn mat_needs(g: &Game, have: [u32; 3], cost: ws::Cost, ingots: Option<(u8, u32)>) -> Vec<Need> {
    let mut out: Vec<Need> = (0..3).filter(|&k| cost[k] > 0).map(|k| Need::new(Some((item::MATERIAL_ITEM as Gear) + k as Gear), ws::MATERIALS[k], have[k] as u64, cost[k] as u64)).collect();
    if let Some((m, n)) = ingots {
        let code = item::ingot(m, 1);
        out.push(Need::new(Some(code), item::RESOURCE_NAMES[(item::RES_INGOT + m) as usize], item::id_total(&g.pack, item::base(code)) as u64, n as u64));
    }
    out
}

/// The window footer's primary action (REV-011): a fixed button at the right, and on its left
/// why it is off ("Missing: Iron Ore"), or `note` when it is on. True when clicked.
#[allow(clippy::too_many_arguments)]
fn footer_action(c: &mut Canvas, art: &Art, ev: &Events, x: i32, fy: i32, w: i32, label: &str, needs: &[Need], also: Option<&str>, note: &str) -> bool {
    use crate::ui::{ACTION_H, ACTION_W, MISSING};
    let small = &art.small;
    let ok = also.is_none() && all_met(needs);
    let (t, col) = match (also, missing_reason(needs)) {
        (Some(why), _) => (why.to_string(), MUTE),
        (None, Some(why)) => (why, MISSING),
        (None, None) => (note.to_string(), MUTE),
    };
    let t = crate::ui::clip_text(small, &t, w - 2 * crate::ui::PAD - ACTION_W - 12);
    c.text(small, x + w - crate::ui::PAD - ACTION_W - 12 - small.width(&t), fy + (ACTION_H - small.line) / 2, &t, col);
    let why = (!ok).then_some(t.as_str());
    crate::ui::button_why_primary(c, small, ev, x + w - crate::ui::PAD - ACTION_W, fy, ACTION_W, ACTION_H, label, why)
}

/// "Requires" and the requirement grid, centred and sitting just above the footer rule at
/// `fy` (UX-131, Austin 2026-12-18: requirements compact and centred at the bottom, the
/// description taking the room above). Returns the block's top.
fn requires(c: &mut Canvas, art: &Art, ev: &Events, x: i32, fy: i32, w: i32, needs: &[Need]) -> i32 {
    // Headless `--fixture needsN` (e.g. needs6, needs10): pad the list to N entries (display only) to check how a long
    // requirement list wraps and stays inside the window. No recipe has that many yet.
    let padded;
    let needs = match FIXTURE_NEEDS.with(|n| n.get()) {
        n if n > needs.len() && !needs.is_empty() => {
            const MORE: [&str; 6] = ["Silver Ingot", "Gold Ingot", "Cobalt Ingot", "Essence", "Crimsonite Ingot", "Riftsteel Ingot"];
            let mut v = needs.to_vec();
            let pictured: Vec<&Need> = needs.iter().filter(|n| n.icon.is_some()).collect();
            for k in 0..n - needs.len() {
                let name = MORE[k % MORE.len()];
                let base = pictured.get(k % pictured.len().max(1)).copied().unwrap_or(&needs[0]);
                v.push(Need { name: name.to_string(), have: (k as u64 * 7) % 11, need: 10 + 5 * k as u64, ..base.clone() });
            }
            padded = v;
            &padded[..]
        }
        _ => needs,
    };
    let top = fy - 18 - crate::ui::need_grid_h(&art.small, needs, w) - 18;
    let t = "Requires";
    c.text(&art.small, x + (w - art.small.width(t)) / 2, top, t, MUTE);
    crate::ui::need_grid(c, art, ev, x, top + 18, w, needs, true);
    top
}

thread_local! {
    /// Headless fixture: show requirement lists padded to this many entries.
    pub static FIXTURE_NEEDS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

fn affords(have: [u32; 3], cost: ws::Cost) -> bool {
    (0..3).all(|k| have[k] >= cost[k])
}

/// The "Space" prompt at a station. True when clicked.
pub fn prompt(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32) -> bool {
    let Some(st) = near(g).filter(|_| g.workshop.open.is_none()) else { return false };
    let p = format!("Space   Use the {}", ws::NAMES[st as usize]);
    crate::ui::space_prompt(c, art, ev, view_w, &p)
}

/// Space at a station: open or close its window.
pub fn space(g: &mut Game) {
    let at = near(g);
    g.workshop.open = if g.workshop.open.is_some() { None } else { at };
}

/// The open station's window. Returns a request (`ws::OP_*`, a, b) and whether the mouse is
/// over the window.
pub fn window(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, view_w: i32, now: f64) -> (Option<(u8, u8, u8)>, bool) {
    let Some(st) = g.workshop.open else { return (None, false) };
    if near(g) != Some(st) {
        g.workshop.open = None;
        return (None, false);
    }
    let small = &art.small;
    // One size for every station and tab: content, then the shared footer (rule + action).
    let (x, y, w, h) = crate::ui::window_at(view_w, c.h as i32, 560, crate::ui::TITLE_H + 330 + 52);
    let over = inside(ev, x, y, w, h);
    let tier = g.workshop.state.tier(st);
    let have = carried(g);
    let gold = g.me.gold as i64;
    let accent = crate::ui::STATION_ACCENTS[st as usize];
    let closed = crate::ui::window(c, art, ev, x, y, w, h, ws::NAMES[st as usize], accent);
    // Title bar: the tier, and the toggle that shows the station's own upgrade.
    let tier_t = format!("Tier {tier}");
    crate::ui::title_note(c, art, x, y, w, &tier_t, SOFT);
    let (uw, ux) = (80, x + w - 44 - small.width(&tier_t) - 12 - 80);
    if crate::ui::toggle(c, small, ev, ux, y + 9, uw, 22, "Upgrade", g.workshop.upgrade_view, true) {
        g.workshop.upgrade_view = !g.workshop.upgrade_view;
    }
    if closed {
        g.workshop.open = None;
    }
    // No herb/ore/essence/gold line (Austin): materials live in the bank, gold shows top left.
    let upgrading = g.workshop.state.upgrading == Some(st);
    let top = y + 40;
    let fy = y + h - 14 - crate::ui::ACTION_H;
    c.fill(x + 10, fy - 10, w - 20, 1, LINE);
    let mut req = None;
    if g.workshop.upgrade_view {
        if upgrade_view(c, art, g, ev, x, top, w, fy, st, tier, now) {
            req = Some((ws::OP_UPGRADE, st, 0));
        }
    } else if upgrading {
        hint(c, small, x + crate::ui::PAD, top + 8, w - 2 * crate::ui::PAD, "This station is being upgraded. It can be used again once it is done.", MUTE);
    } else {
        req = match st {
            FORGE | ENCHANT => gear_job(c, art, g, ev, x, top, w, fy, st, tier, have, gold),
            BENCH => bench_job(c, art, g, ev, x, top, w, fy, tier, have),
            _ => brew_job(c, art, g, ev, x, top, w, fy, tier, have),
        };
    }
    // A multi-slot scrap goes out over the next frames, eight slots a request.
    if req.is_none() && !g.workshop.scrap_queue.is_empty() {
        req = Some(g.workshop.scrap_queue.remove(0));
    }
    if let Some((op, _, _)) = req.filter(|r| r.0 != ws::OP_UPGRADE) {
        g.workshop.working[st as usize] = now;
        if op == ws::OP_CRAFT && g.workshop.bench_slot != TOOLS_TAB {
            g.workshop.made = ws::bench_item(g.class, g.workshop.bench_slot, g.workshop.bench_tier).map(|m| (m, now));
        }
    }
    (req, over)
}

/// The station's own upgrade (the title bar's Upgrade toggle): what the next tier gives, how
/// long it takes, what it needs, and the action in the footer. True when Upgrade is pressed.
#[allow(clippy::too_many_arguments)]
fn upgrade_view(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, top: i32, w: i32, fy: i32, st: u8, tier: u8, now: f64) -> bool {
    let small = &art.small;
    if g.workshop.state.upgrading == Some(st) {
        let left = g.workshop.upgrade_left(now);
        let total = ws::upgrade_secs(tier + 1) as f32;
        let done = (1.0 - left / total).clamp(0.0, 1.0);
        c.text(&art.body, x + crate::ui::PAD, top + 4, &format!("Upgrading to tier {}", tier + 1), FROST);
        c.text(small, x + crate::ui::PAD, top + 32, &format!("{} left", clock(left)), SOFT);
        c.fill(x + crate::ui::PAD, top + 54, w - 2 * crate::ui::PAD, 12, 0x060B11);
        c.fill(x + crate::ui::PAD, top + 54, ((w - 2 * crate::ui::PAD) as f32 * done) as i32, 12, HAZE);
        return false;
    }
    if tier >= ws::MAX_TIER {
        c.text(&art.body, x + crate::ui::PAD, top + 4, "Highest tier", FROST);
        c.text(small, x + crate::ui::PAD, top + 32, "This station can't be upgraded further.", MUTE);
        return false;
    }
    let to = tier + 1;
    c.text(&art.body, x + crate::ui::PAD, top + 4, &format!("Tier {tier}  >  Tier {to}"), FROST);
    let (cost, bars) = g.workshop.econ.station(st, to);
    let needs = mat_needs(g, carried(g), cost, bars);
    let rtop = requires(c, art, ev, x + crate::ui::PAD, fy, w - 2 * crate::ui::PAD, &needs);
    // What it gives and how long it takes, as label/value rows in the same well the item
    // views use, reaching down to the requirements (UX-131).
    let (wx, wy, ww) = (x + crate::ui::PAD, top + 34, w - 2 * crate::ui::PAD);
    let wh = (rtop - 10 - wy).max(56);
    c.fill(wx, wy, ww, wh, 0x0A1219);
    c.outline(wx, wy, ww, wh, LINE);
    for (i, (label, value)) in [("Unlocks", upgrade_gain(st, to).to_string()), ("Time", clock(ws::upgrade_secs(to) as f32))].into_iter().enumerate() {
        let ry = wy + 10 + i as i32 * 22;
        c.text(small, wx + 8, ry, label, MUTE);
        c.text(small, wx + 86, ry, &crate::ui::clip_text(small, &value, ww - 96), SOFT);
    }
    let other = g.workshop.state.upgrading.filter(|&u| u != st).map(|u| format!("Busy: {} upgrading", ws::NAMES[u as usize]));
    footer_action(c, art, ev, x, fy, w, &format!("Upgrade to tier {to}"), &needs, other.as_deref(), "")
}

fn upgrade_gain(st: u8, to: u8) -> &'static str {
    match (st, to) {
        (FORGE, 2) => "Tier 2: up to Legendary, silver and gold ingots",
        (FORGE, _) => "Tier 3: up to Divine, the three best ingots",
        (BENCH, 2) => "Tier 2 makes gear up to tier 4",
        (BENCH, _) => "Tier 3 makes gear up to tier 10",
        (ENCHANT, 2) => "Tier 2 rolls better grades",
        (ENCHANT, _) => "Tier 3 rolls the best grades",
        (_, 2) => "Tier 2 brews Tinctures of Fury",
        _ => "Tier 3 brews Tinctures of Warding",
    }
}

/// The forge's last tab: scrap gear from the pack instead of working on a worn slot.
const SCRAP_TAB: u8 = 255;
/// And one for ingots: smelt ore from the pack.
const SMELT_TAB: u8 = 254;
/// The workbench's last tab: pickaxes and fishing rods.
const TOOLS_TAB: u8 = 253;
/// The alchemy table's two: potions from herbs, and from fish.
const BREW_TAB: u8 = 252;
const COOK_TAB: u8 = 251;
/// The forge's last tab: Untiered pieces made from blueprints.
const PLANS_TAB: u8 = 250;

/// A row of tabs (worn slots, and the forge's Scrap) across `w`; returns the one picked.
fn slot_tabs(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, picked: u8, slots: &[u8]) -> u8 {
    let mut out = picked;
    let n = slots.len() as i32;
    let tw = (w - 2 * crate::ui::PAD - 8 * (n - 1)) / n;
    for (k, &s) in slots.iter().enumerate() {
        let bx = x + crate::ui::PAD + k as i32 * (tw + 8);
        let label = match s {
            SCRAP_TAB => "Scrap",
            SMELT_TAB => "Smelt",
            TOOLS_TAB => "Tools",
            BREW_TAB => "Brew",
            COOK_TAB => "Cook",
            PLANS_TAB => "Plans",
            _ => item::SLOT_NAMES[s as usize],
        };
        if crate::ui::toggle(c, &art.small, ev, bx, y, tw, 24, label, s == picked, true) {
            out = s;
        }
    }
    out
}

/// The forge's Scrap tab: pick pieces of gear in the pack (click each; several at once), see
/// what they give back together, scrap them.
fn scrap_job(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    let (s, cols) = (40, 10);
    let gap = (w - 2 * crate::ui::PAD - cols * s) / (cols - 1);
    let content = g.content.clone();
    let scrap_back = |code: Gear| g.workshop.econ.scrap_back(code, &content.blueprints);
    // What can't be scrapped (it moved, or was scrapped) drops out of the pick.
    let mut sel = g.workshop.scrap;
    for k in 0..item::PACK_SLOTS {
        if sel & 1 << k != 0 && scrap_back(g.pack[k]).is_none() {
            sel &= !(1 << k);
        }
    }
    let scrappable: u32 = (0..item::PACK_SLOTS).filter(|&k| scrap_back(g.pack[k]).is_some()).fold(0, |m, k| m | 1 << k);
    for k in 0..item::PACK_SLOTS {
        let (bx, by) = (x + crate::ui::PAD + (k as i32 % cols) * (s + gap), y + (k as i32 / cols) * (s + 6));
        let code = g.pack[k];
        let gear = scrappable & 1 << k != 0;
        let picked = sel & 1 << k != 0;
        let hot = gear && inside(ev, bx, by, s, s);
        c.fill(bx, by, s, s, if picked { 0x10202E } else { 0x060B11 });
        let it = item::item(code);
        let rim = match it {
            _ if picked => ACCENT,
            _ if hot => SOFT,
            Some(it) if gear && it.mods.rarity > 0 => it.rarity_color(),
            _ => LINE,
        };
        c.outline(bx, by, s, s, rim);
        if let Some(sp) = art.icon(code) {
            let look = if gear { Look::PLAIN } else { Look { alpha: 70, ..Look::PLAIN } };
            c.blit_scaled(sp, bx + s / 2, by + s / 2, (s - 8) as f32 / crate::assets::ICON_FIT as f32, &look);
        }
        if gear {
            c.label(small, bx + 3, by + s - 17, &it.map_or("T0".to_string(), |i| i.tier_label()), SOFT);
        }
        if picked {
            c.fill(bx + s - 9, by + 3, 6, 6, ACCENT);
        }
        if hot && ev.click {
            sel ^= 1 << k;
            g.workshop.scrap_armed = false;
        }
    }
    if sel == 0 {
        g.workshop.scrap_armed = false;
    }
    g.workshop.scrap = sel;
    let ty = y + 2 * (s + 6) + 8;
    // Select all / clear, on the line under the pack.
    let (aw, ah) = (96, 22);
    let all = sel == scrappable;
    if scrappable != 0 && button(c, small, ev, x + w - crate::ui::PAD - aw, ty - 2, aw, ah, if all { "Clear" } else { "Select all" }, true) {
        g.workshop.scrap = if all { 0 } else { scrappable };
        g.workshop.scrap_armed = false;
        return None;
    }
    // What the pick gives back sits in a well down to the footer (Austin 2026-12-18).
    let (wy, wh) = (ty + 26, (fy - 16 - (ty + 26)).max(30));
    c.fill(x + crate::ui::PAD, wy, w - 2 * crate::ui::PAD, wh, 0x0A1219);
    c.outline(x + crate::ui::PAD, wy, w - 2 * crate::ui::PAD, wh, LINE);
    if sel == 0 {
        let t = "Pick gear from your pack.";
        c.text(small, x + (w - small.width(t)) / 2, wy + (wh - small.line) / 2, t, MUTE);
        return None;
    }
    // What the pick gives back, all together.
    let (mut back, mut metals): (ws::Cost, Vec<(u8, u32)>) = ([0; 3], Vec::new());
    let mut n = 0;
    let mut one = None;
    for k in (0..item::PACK_SLOTS).filter(|&k| sel & 1 << k != 0) {
        let Some((b, bars)) = scrap_back(g.pack[k]) else { continue };
        n += 1;
        one = item::item(g.pack[k]);
        for m in 0..3 {
            back[m] += b[m];
        }
        for (metal, q) in bars.into_iter().flatten() {
            match metals.iter_mut().find(|e| e.0 == metal) {
                Some(e) => e.1 += q,
                None => metals.push((metal, q)),
            }
        }
    }
    let title = match (n, one) {
        (1, Some(it)) => (it.name(), if it.mods.rarity > 0 { it.rarity_color() } else { FROST }),
        _ => (format!("{n} items"), FROST),
    };
    c.text(&art.body, x + crate::ui::PAD, ty, &crate::ui::clip_text(&art.body, &title.0, w - 2 * crate::ui::PAD - aw - 12), title.1);
    let mats = (back != [0, 0, 0] || metals.is_empty()).then(|| cost_text(back));
    let bars = metals.iter().map(|&(m, q)| format!("{q} {}", item::RESOURCE_NAMES[(item::RES_INGOT + m) as usize]));
    let gives = mats.into_iter().chain(bars).collect::<Vec<_>>().join(", ");
    // Scrapping destroys the items: the first press arms, the second confirms.
    let armed = g.workshop.scrap_armed;
    c.text(small, x + crate::ui::PAD + 12, wy + 10, "You get", MUTE);
    hint(c, small, x + 112, wy + 10, w - 112 - crate::ui::PAD - 12, &gives, SOFT);
    // The action in the footer, like every station job; the warning beside it.
    use crate::ui::{ACTION_H, ACTION_W};
    let (bx, note) = (x + w - crate::ui::PAD - ACTION_W, if armed { "Press again to destroy them" } else if n > 1 { "The items are destroyed" } else { "The item is destroyed" });
    c.text(small, bx - 12 - small.width(note), fy + (ACTION_H - small.line) / 2, note, if armed { crate::ui::MISSING } else { MUTE });
    let label = if armed { "Confirm scrap".to_string() } else if n > 1 { format!("Scrap {n}") } else { "Scrap".to_string() };
    let hit = button(c, small, ev, bx, fy, ACTION_W, ACTION_H, &label, g.workshop.scrap_queue.is_empty());
    if armed {
        c.outline(bx, fy, ACTION_W, ACTION_H, crate::ui::MISSING);
    }
    if hit && !armed {
        g.workshop.scrap_armed = true;
        return None;
    }
    if !hit {
        return None;
    }
    g.workshop.scrap = 0;
    g.workshop.scrap_armed = false;
    // Eight pack slots a request; the first goes now, the rest over the next frames.
    let mut reqs: Vec<(u8, u8, u8)> = (0..item::PACK_SLOTS.div_ceil(8)).map(|grp| (ws::OP_SCRAP_MANY, grp as u8, (sel >> (grp * 8)) as u8)).filter(|r| r.2 != 0).collect();
    let first = reqs.remove(0);
    g.workshop.scrap_queue = reqs;
    Some(first)
}

/// The room between a list row's edge and the buttons inside it (Austin 2026-12-18: the Brew
/// buttons touched their row's right edge).
const ROW_IN: i32 = 12;

/// The pitch of `n` list rows spread down from `top` to `bottom`, between `min` and `max`
/// (Austin 2026-12-18: a tab's list stopped halfway down the window). Rows keep a 4 px gap.
fn row_pitch(n: usize, top: i32, bottom: i32, min: i32, max: i32) -> i32 {
    ((bottom - top) / n.max(1) as i32).clamp(min, max)
}

/// A note wrapped to `w` (up to three lines), so it never runs past the window's edge.
fn hint(c: &mut Canvas, font: &lw_draw::gfx::Font, x: i32, y: i32, w: i32, text: &str, col: u32) {
    for (i, l) in crate::ui::wrap(font, text, w).iter().take(3).enumerate() {
        c.text(font, x, y + i as i32 * 16, l, col);
    }
}

/// An item's icon, name and enchantments, the enchantments in a framed well that reaches
/// down to `bottom` (UX-131: the description takes the window's spare room), with `note`
/// (what the job does) as its last line; returns the y below the well.
#[allow(clippy::too_many_arguments)]
fn show_item(c: &mut Canvas, art: &Art, game: &Game, x: i32, y: i32, w: i32, bottom: i32, g: Gear, note: &str) -> i32 {
    let Some(it) = item::item(g) else { return y };
    crate::skin::slot(c, x + crate::ui::PAD, y, 46, 46, false);
    if it.mods.rarity > 0 {
        c.outline(x + crate::ui::PAD + 1, y + 1, 44, 44, it.rarity_color());
    }
    if let Some(s) = art.icon(g) {
        c.blit_scaled(s, x + 37, y + 23, 38.0 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
    }
    c.text(&art.body, x + 70, y, &it.name(), if it.mods.rarity > 0 { it.rarity_color() } else { FROST });
    let tip = crate::ui::item_tip(game, g);
    // The sub line names the rarity in words ("Rare Rifle, Tier 0"), so rarity never rests on
    // the name's colour alone (REV-100).
    let sub = tip.as_ref().map(|t| t.sub.clone()).filter(|s| !s.is_empty()).unwrap_or_else(|| format!("{}  {}", item::RARITY_NAMES[it.mods.rarity as usize], it.describe()));
    c.text(&art.small, x + 70, y + 24, &sub, SOFT);
    // The item's full card in the well (UI-007 SYS-5, the reviewer's REV-098: a big well held
    // one line): the same lines its tooltip shows, then what this job does to it.
    let mut lines: Vec<(String, u32)> = match tip {
        Some(t) => t.lines.into_iter().map(|(l, col)| if l == crate::ui::TIP_RULE { (String::new(), col) } else { (l, col) }).collect(),
        None => it.enchant_lines().into_iter().map(|l| (l, 0xB8E0FF)).collect(),
    };
    while lines.first().is_some_and(|l| l.0.is_empty()) {
        lines.remove(0);
    }
    if !note.is_empty() {
        lines.push((String::new(), MUTE));
        lines.push((note.to_string(), SOFT));
    }
    let ly = y + 52;
    // Sized to what it holds (no tall empty box), at most down to `bottom`, scrolling past it.
    let want = lines.len() as i32 * 17 + 14;
    let h = want.min(bottom - ly).max(40);
    crate::skin::slot(c, x + crate::ui::PAD, ly, w - 2 * crate::ui::PAD, h, false);
    crate::textbox::draw(c, &art.small, 0x0A11, x + 22, ly + 7, w - 44, h - 12, 17, &lines);
    ly + h
}

#[allow(clippy::too_many_arguments)]
fn gear_job(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32, st: u8, tier: u8, have: [u32; 3], gold: i64) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    let tabs: &[u8] = if st == FORGE { &[item::WEAPON, item::ABILITY, item::ARMOR, item::RING, SCRAP_TAB, SMELT_TAB, PLANS_TAB] } else { &[item::WEAPON, item::ABILITY, item::ARMOR, item::RING] };
    if st != FORGE && g.workshop.slot >= PLANS_TAB {
        g.workshop.slot = item::WEAPON;
    }
    g.workshop.slot = slot_tabs(c, art, ev, x, y, w, g.workshop.slot, tabs);
    let slot = g.workshop.slot;
    if slot == PLANS_TAB {
        return plans_job(c, art, g, ev, x, y + 32, w, fy, tier, have);
    }
    g.workshop.plan_wait = 0;
    if slot == SMELT_TAB {
        return smelt_job(c, art, g, ev, x, y + 32, w, fy, tier);
    }
    if slot == SCRAP_TAB {
        return scrap_job(c, art, g, ev, x, y + 34, w, fy);
    }
    let worn = g.equip[slot as usize];
    if item::item(worn).is_none() {
        hint(c, small, x + crate::ui::PAD, y + 40, w - 2 * crate::ui::PAD, &format!("Wear something in your {} slot to work on it.", item::SLOT_NAMES[slot as usize].to_lowercase()), MUTE);
        return None;
    }
    // One block: the item and its description well, what the job needs centred under it,
    // the action in the footer (REV-011, UX-131).
    let it = item::item(worn)?;
    let (cx, cw) = (x + crate::ui::PAD, w - 2 * crate::ui::PAD);
    if st == FORGE {
        match g.workshop.econ.forge_cost(worn, tier) {
            Ok((to, cost, bars)) => {
                let mut needs = mat_needs(g, have, cost, bars);
                // REV-010 candidate: the Divine step takes a Divine Catalyst.
                let cats = g.workshop.econ.forge_catalysts(worn);
                if cats > 0 {
                    let code = item::resource(item::RES_CATALYST, 1);
                    needs.push(Need::new(Some(code), item::RESOURCE_NAMES[item::RES_CATALYST as usize], item::id_total(&g.pack, item::base(code)) as u64, cats as u64));
                }
                let top = requires(c, art, ev, cx, fy, cw, &needs);
                let note = format!("{} > {}: +1 enchantment slot, and one enchantment grows a grade.", item::RARITY_NAMES[it.mods.rarity as usize], item::RARITY_NAMES[to as usize]);
                show_item(c, art, g, x, y + 34, w, top - 10, worn, &note);
                footer_action(c, art, ev, x, fy, w, &format!("Raise to {}", item::RARITY_NAMES[to as usize]), &needs, None, "").then_some((ws::OP_FORGE, slot, 0))
            }
            Err(why) => {
                show_item(c, art, g, x, y + 34, w, fy - 18, worn, why);
                None
            }
        }
    } else {
        if it.mods.rarity == 0 {
            show_item(c, art, g, x, y + 34, w, fy - 18, worn, "Common items have no enchantment slots");
            return None;
        }
        let fee = ws::enchant_gold(it.tier);
        let ess = ws::enchant_essence(it.tier, it.mods.rarity);
        // Two ways to pay: each its requirements side by side, each its own footer button.
        let pay_gold = [Need::gold(gold, fee)];
        let pay_ess = mat_needs(g, have, [0, 0, ess], None);
        // Each way centred in its half, just above the footer (UX-131).
        let gw = (cw - 16) / 2;
        let gh = crate::ui::need_grid_h(small, &pay_gold, gw).max(crate::ui::need_grid_h(small, &pay_ess, gw));
        let top = fy - 18 - gh - 18;
        for (k, (label, needs)) in [("Pay with gold", &pay_gold[..]), ("Or with Essence", &pay_ess[..])].into_iter().enumerate() {
            let hx = cx + k as i32 * (gw + 16);
            c.text(small, hx + (gw - small.width(label)) / 2, top, label, MUTE);
            crate::ui::need_grid(c, art, ev, hx, top + 18, gw, needs, true);
        }
        show_item(c, art, g, x, y + 34, w, top - 10, worn, "Same rarity, new enchantments.");
        use crate::ui::{ACTION_H, ACTION_W};
        let mut out = None;
        if button(c, small, ev, x + w - crate::ui::PAD - 2 * ACTION_W - 8, fy, ACTION_W, ACTION_H, "Reroll: gold", all_met(&pay_gold)) {
            out = Some((ws::OP_ENCHANT, slot, 0));
        }
        if button(c, small, ev, x + w - crate::ui::PAD - ACTION_W, fy, ACTION_W, ACTION_H, "Reroll: Essence", all_met(&pay_ess)) {
            out = Some((ws::OP_ENCHANT, slot, 1));
        }
        out
    }
}

fn bench_job(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32, tier: u8, have: [u32; 3]) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    g.workshop.bench_slot = slot_tabs(c, art, ev, x, y, w, g.workshop.bench_slot, &[item::WEAPON, item::ABILITY, item::ARMOR, TOOLS_TAB]);
    if g.workshop.bench_slot == TOOLS_TAB {
        return tools_job(c, art, g, ev, x, y + 32, w, fy, tier, have);
    }
    let cap = ws::bench_cap(tier);
    g.workshop.bench_tier = g.workshop.bench_tier.min(cap);
    let ty = y + 36;
    c.text(small, x + crate::ui::PAD, ty + 4, "Tier", SOFT);
    if button(c, small, ev, x + 60, ty, 28, 24, "-", g.workshop.bench_tier > 0) {
        g.workshop.bench_tier -= 1;
    }
    c.text(&art.body, x + 100, ty + 1, &g.workshop.bench_tier.to_string(), FROST);
    if button(c, small, ev, x + 124, ty, 28, 24, "+", g.workshop.bench_tier < cap) {
        g.workshop.bench_tier += 1;
    }
    c.text(small, x + 166, ty + 4, &format!("This bench makes up to tier {cap}"), MUTE);
    let made = ws::bench_item(g.class, g.workshop.bench_slot, g.workshop.bench_tier)?;
    let (cost, ingots) = g.workshop.econ.bench(g.workshop.bench_tier);
    let room = g.pack.contains(&0);
    let mut needs = mat_needs(g, have, cost, ingots);
    needs.push(Need::flag("Pack space", room));
    let top = requires(c, art, ev, x + crate::ui::PAD, fy, w - 2 * crate::ui::PAD, &needs);
    show_item(c, art, g, x, y + 70, w, top - 10, made, "");
    footer_action(c, art, ev, x, fy, w, "Craft", &needs, None, "").then_some((ws::OP_CRAFT, g.workshop.bench_slot, g.workshop.bench_tier))
}

fn has_ingots(g: &Game, ingots: Option<(u8, u32)>) -> bool {
    ingots.is_none_or(|(m, n)| item::id_total(&g.pack, item::base(item::ingot(m, 1))) >= n)
}

/// The forge's Smelt tab: a row a metal, two ore (and a coal for the best three) an ingot.
fn smelt_job(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32, tier: u8) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    let mut out = None;
    let pitch = row_pitch(item::METALS, y, fy - 16, 34, 52);
    for m in 0..item::METALS as u8 {
        let ry = y + m as i32 * pitch;
        c.fill(x + crate::ui::PAD, ry, w - 2 * crate::ui::PAD, pitch - 4, 0x0D1620);
        let ry = ry + (pitch - 34) / 2;
        let ingot = item::ingot(m, 1);
        if let Some(s) = art.icon(ingot) {
            c.blit_scaled(s, x + 30, ry + 15, 24.0 / s.w.max(s.h).max(1) as f32, &Look::PLAIN);
        }
        let known = ws::metal_tier(m) <= tier;
        let most = ws::smelt_most(&g.pack, m);
        let name = item::RESOURCE_NAMES[(item::RES_INGOT + m) as usize];
        c.text(small, x + 50, ry + 7, &crate::ui::clip_text(small, name, 118), if known { FROST } else { MUTE });
        if known {
            // Per ingot, with what the pack holds (`smelt_most` counts the same way).
            let ore = item::ore(m, 1);
            let mut needs = vec![Need::new(Some(ore), "Ore", item::bank_stack(ore).map_or(0, |id| item::id_total(&g.pack, id)) as u64, ws::SMELT_ORE as u64)];
            if ws::smelt_coal(m) > 0 {
                let coal = item::resource(item::RES_COAL, 1);
                needs.push(Need::new(Some(coal), "Coal", item::id_total(&g.pack, item::base(coal)) as u64, ws::smelt_coal(m) as u64));
            }
            needs_inline(c, small, x + 174, ry + 7, w - 174 - 2 * crate::ui::ROW_W - 30, &needs);
        } else {
            c.text(small, x + 174, ry + 7, &format!("Tier {} forge", ws::metal_tier(m)), MUTE);
        }
        for (j, (label, n)) in [("1", 1u8), ("All", 255)].into_iter().enumerate() {
            let bx = x + w - crate::ui::PAD - ROW_IN - 2 * crate::ui::ROW_W - 6 + j as i32 * (crate::ui::ROW_W + 6);
            if button(c, small, ev, bx, ry + 3, crate::ui::ROW_W, crate::ui::ROW_H, label, known && most > 0) {
                out = Some((ws::OP_SMELT, m, n));
            }
        }
    }
    out
}

/// The forge's Plans tab: blueprints, four to a page. One is known once the account's record
/// holds enough kills of its boss; forging burns ingots, essence and a piece of gear.
#[allow(clippy::too_many_arguments)]
fn plans_job(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32, tier: u8, have: [u32; 3]) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    // As many rows as the window has room for, the pager on the last line (Austin 2026-12-18:
    // the page stopped halfway down).
    let pager_y = fy - 16 - 24;
    let rows: usize = ((pager_y - 6 - y) / 44).max(1) as usize;
    let pitch = ((pager_y - 6 - y) / rows as i32).max(44);
    // The record says which are known: ask when the tab opens, and again now and then.
    if g.workshop.plan_wait == 0 {
        g.workshop.plan_wait = 300;
        g.workshop.want_record = true;
    }
    g.workshop.plan_wait -= 1;
    let content = g.content.clone();
    // A candidate's blueprints (`--older-dungeon-loot`) are listed only when the server runs it.
    let econ = g.workshop.econ;
    let listed = || content.blueprints.iter().enumerate().filter(|(_, bp)| econ.blueprint_on(bp));
    let pages = listed().count().div_ceil(rows).max(1) as u8;
    g.workshop.plan_page = g.workshop.plan_page.min(pages - 1);
    let page = g.workshop.plan_page as usize;
    let room = g.pack.contains(&0);
    let mut out = None;
    for (row, (k, bp)) in listed().skip(page * rows).take(rows).enumerate() {
        let ry = y + row as i32 * pitch;
        c.fill(x + crate::ui::PAD, ry, w - 2 * crate::ui::PAD, pitch - 4, 0x0D1620);
        let ry = ry + (pitch - 44) / 2;
        let made = item::def_gear(bp.def);
        if let Some(s) = art.icon(made) {
            c.blit_scaled(s, x + 34, ry + 20, 32.0 / s.w.max(s.h).max(1) as f32, &Look::PLAIN);
        }
        let slain = g.record.bosses.get(&bp.boss).copied().unwrap_or(0);
        // REV-019 candidate (`--ut-rare`): each forging uses up a copy of the plan, and holding
        // one is as good as knowing the blueprint.
        let takes_plan = g.workshop.econ.blueprint_takes_plan();
        let plan_code = item::plan(k as u8).filter(|_| takes_plan);
        let plans_held = plan_code.map_or(0, |p| g.pack.iter().filter(|&&q| q != 0 && item::def_id(q) == item::def_id(p)).count());
        let known = g.records > 0 && bp.known(&g.record) || plans_held > 0;
        let name = item::item(made).map_or(String::new(), |it| it.name());
        c.text(small, x + 58, ry + 4, &crate::ui::clip_text(small, &name, w - 170), if known { FROST } else { MUTE });
        let part = bp.component.map(|d| item::item(item::def_gear(d)).map_or(String::new(), |it| it.name()));
        let (bp_ingots, bp_essence) = g.workshop.econ.blueprint(bp);
        let holds = bp.component.is_none_or(|d| g.pack.iter().any(|&p| p != 0 && item::stack_count(p) <= 1 && item::def_id(p) == d));
        let note = if bp.tier > tier {
            Some(format!("Tier {} forge", bp.tier))
        } else if !known && bp.plan_only() {
            Some("Needs its plan".to_string())
        } else if !known {
            Some(format!("{}: {}/{} slain", content.monster(bp.boss).name, slain.min(bp.kills as u32), bp.kills))
        } else {
            None
        };
        match note {
            Some(n) => {
                c.text(small, x + 58, ry + 21, &crate::ui::clip_text(small, &n, w - 170), MUTE);
            }
            None => {
                let mut needs = mat_needs(g, have, [0, 0, bp_essence], Some((bp.metal, bp_ingots)));
                if let Some(p) = &part {
                    needs.push(Need::flag(p.clone(), holds));
                }
                // First, so the row never clips it away.
                if let Some(p) = plan_code {
                    let name = item::item(p).map_or("Plan".to_string(), |it| it.name());
                    needs.insert(0, Need::new(Some(p), &name, plans_held as u64, 1));
                }
                needs_inline(c, small, x + 58, ry + 21, w - 170, &needs);
            }
        }
        let plan_ok = plan_code.is_none() || plans_held > 0;
        let ok = known && bp.tier <= tier && room && holds && plan_ok && affords(have, [0, 0, bp_essence]) && has_ingots(g, Some((bp.metal, bp_ingots)));
        if button(c, small, ev, x + w - crate::ui::PAD - ROW_IN - crate::ui::ROW_W, ry + 8, crate::ui::ROW_W, crate::ui::ROW_H, "Forge", ok) {
            out = Some((ws::OP_BLUEPRINT, k as u8, 0));
        }
    }
    if pages > 1 {
        let py = pager_y;
        if button(c, small, ev, x + w - 98, py, 34, 22, "<", page > 0) {
            g.workshop.plan_page -= 1;
        }
        if button(c, small, ev, x + w - 58, py, 34, 22, ">", page + 1 < pages as usize) {
            g.workshop.plan_page += 1;
        }
        c.text(small, x + crate::ui::PAD, py + 4, &format!("Page {} of {pages}", page + 1), MUTE);
    }
    out
}

/// The workbench's Tools tab: the pickaxe and the rod of the tier picked.
fn tools_job(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32, tier: u8, have: [u32; 3]) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    let top = item::TOOL_TIERS - 1;
    g.workshop.tool_tier = g.workshop.tool_tier.min(top);
    c.text(small, x + crate::ui::PAD, y + 8, "Tier", SOFT);
    if button(c, small, ev, x + 60, y + 4, 28, 24, "-", g.workshop.tool_tier > 0) {
        g.workshop.tool_tier -= 1;
    }
    c.text(&art.body, x + 100, y + 5, &g.workshop.tool_tier.to_string(), FROST);
    if button(c, small, ev, x + 124, y + 4, 28, 24, "+", g.workshop.tool_tier < top) {
        g.workshop.tool_tier += 1;
    }
    let t = g.workshop.tool_tier;
    let known = ws::metal_tier(t) <= tier;
    if !known {
        c.text(small, x + 166, y + 8, &format!("Needs a tier {} bench", ws::metal_tier(t)), MUTE);
    }
    let room = g.pack.contains(&0);
    let mut out = None;
    let pitch = row_pitch(2, y + 40, fy - 16, 62, 140);
    for kind in [item::PICKAXE, item::ROD] {
        let ry = y + 40 + kind as i32 * pitch;
        c.fill(x + crate::ui::PAD, ry, w - 2 * crate::ui::PAD, pitch - 6, 0x0D1620);
        let ry = ry + (pitch - 62) / 2;
        let made = item::tool(kind, t);
        if let Some(s) = art.icon(made) {
            c.blit_scaled(s, x + 42, ry + 28, 40.0 / s.w.max(s.h).max(1) as f32, &Look::PLAIN);
        }
        let it = item::item(made)?;
        c.text(&art.body, x + 74, ry + 4, &it.name(), if known { FROST } else { MUTE });
        let (cost, ingots) = g.workshop.econ.tool(kind, t);
        let needs = mat_needs(g, have, cost, ingots);
        needs_inline(c, small, x + 74, ry + 32, w - 74 - 112, &needs);
        if button(c, small, ev, x + w - crate::ui::PAD - ROW_IN - crate::ui::ROW_W, ry + 16, crate::ui::ROW_W, crate::ui::ROW_H, "Craft", known && room && all_met(&needs)) {
            out = Some((ws::OP_TOOL, kind, t));
        }
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn brew_job(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, x: i32, y: i32, w: i32, fy: i32, tier: u8, have: [u32; 3]) -> Option<(u8, u8, u8)> {
    let small = &art.small;
    let mut out = None;
    // Two tabs, so the list never reaches the upgrade line below it.
    g.workshop.cooking = slot_tabs(c, art, ev, x, y, w, if g.workshop.cooking { COOK_TAB } else { BREW_TAB }, &[BREW_TAB, COOK_TAB]) == COOK_TAB;
    let cooking = g.workshop.cooking;
    let y = y + 32;
    if cooking {
        // Six foods in the room of four brews.
        let pitch = row_pitch(ws::COOKS.len(), y, fy - 16, 30, 52);
        for (k, r) in ws::COOKS.iter().enumerate() {
            let ry = y + k as i32 * pitch;
            c.fill(x + crate::ui::PAD, ry, w - 2 * crate::ui::PAD, pitch - 2, 0x0D1620);
            let ry = ry + (pitch - 30) / 2;
            if let Some(s) = art.icon(item::food(r.food, 1)) {
                let kf = 24.0 / s.w.max(s.h).max(1) as f32;
                c.blit_scaled(s, x + 30, ry + 14, kf, &Look::PLAIN);
            }
            let known = r.tier <= tier;
            let f = &item::FOODS[r.food as usize];
            c.text(small, x + 50, ry, &crate::ui::clip_text(small, &format!("{}   {}", f.name, f.label()), w - 210), if known { FROST } else { MUTE });
            if known {
                // Fish and coal counted as the server counts them (`Cook::held`), then herbs and essence.
                let mut needs: Vec<Need> = r.takes().map(|(k, n)| {
                    let code = item::resource(k, 1);
                    Need::new(Some(code), item::RESOURCE_NAMES[k as usize], item::id_total(&g.pack, item::base(code)) as u64, n as u64)
                }).collect();
                needs.extend(mat_needs(g, have, [r.herbs, 0, r.essence], None));
                needs_inline(c, small, x + 50, ry + 13, w - 210, &needs);
            } else {
                c.text(small, x + 50, ry + 13, &format!("Needs a tier {} table", r.tier), MUTE);
            }
            for (j, n) in [1u32, 5].into_iter().enumerate() {
                let bx = x + w - crate::ui::PAD - ROW_IN - 2 * crate::ui::ROW_W - 6 + j as i32 * (crate::ui::ROW_W + 6);
                if button(c, small, ev, bx, ry + 2, crate::ui::ROW_W, crate::ui::ROW_H, &format!("Cook {n}"), known && affords(have, [r.herbs * n, 0, r.essence * n]) && r.held(&g.pack, n)) {
                    out = Some((ws::OP_COOK, k as u8, n as u8));
                }
            }
        }
        return out;
    }
    let pitch = row_pitch(ws::BREWS.len(), y, fy - 16, 46, 80);
    for (k, b) in ws::BREWS.iter().enumerate() {
        let ry = y + k as i32 * pitch;
        c.fill(x + crate::ui::PAD, ry, w - 2 * crate::ui::PAD, pitch - 6, 0x0D1620);
        let ry = ry + (pitch - 46) / 2;
        let icon = item::consumable(b.kind);
        if let Some(s) = art.icon(icon) {
            let kf = 32.0 / s.w.max(s.h).max(1) as f32;
            c.blit_scaled(s, x + 34, ry + 20, kf, &Look::PLAIN);
        }
        let known = b.tier <= tier;
        c.text(&art.body, x + 58, ry + 2, item::POTION_NAMES[b.kind as usize], if known { FROST } else { MUTE });
        let cost = [b.herbs, 0, b.essence];
        if known {
            needs_inline(c, small, x + 58, ry + 22, w - 58 - 160, &mat_needs(g, have, cost, None));
        } else {
            c.text(small, x + 58, ry + 22, &format!("Needs a tier {} table", b.tier), MUTE);
        }
        for (j, n) in [1u32, 5].into_iter().enumerate() {
            let bx = x + w - crate::ui::PAD - ROW_IN - 2 * crate::ui::ROW_W - 6 + j as i32 * (crate::ui::ROW_W + 6);
            if button(c, small, ev, bx, ry + 8, crate::ui::ROW_W, crate::ui::ROW_H, &format!("Brew {n}"), known && affords(have, [b.herbs * n, 0, b.essence * n])) {
                out = Some((ws::OP_BREW, k as u8, n as u8));
            }
        }
    }
    out
}

/// Headless (`--station forge|scrap|bench|enchant|alchemy`; scrap opens the forge's Scrap tab), once in the hideout: walk to the
/// station and open its window (`forge:look` and so on: only walk there, to see it).
pub fn visit(g: &mut Game, which: &str) -> Option<u16> {
    let (which, look) = which.split_once(':').map_or((which, false), |(w, _)| (w, true));
    // `scrap@K` (or `scrap@K,L,...`): the Scrap tab with those pack slots picked, to show what
    // they give back.
    let (which, pick) = which.split_once('@').map_or((which, None), |(w, k)| (w, Some(k)));
    if let Some(ks) = pick {
        g.workshop.scrap = ks.split(',').filter_map(|k| k.trim().parse::<usize>().ok()).fold(0, |m, k| m | 1 << (k % item::PACK_SLOTS));
    }
    if which == "scrap" {
        g.workshop.slot = SCRAP_TAB;
    }
    if which == "smelt" {
        g.workshop.slot = SMELT_TAB;
    }
    if which == "plans" {
        g.workshop.slot = PLANS_TAB;
    }
    if which == "cook" {
        g.workshop.cooking = true;
    }
    if which == "tools" {
        g.workshop.bench_slot = TOOLS_TAB;
    }
    let st = match which {
        "forge" | "anvil" | "scrap" | "smelt" | "plans" => FORGE,
        "bench" | "workbench" | "tools" => BENCH,
        "enchant" | "enchanting" => ENCHANT,
        _ => ALCHEMY,
    };
    if near(g) == Some(st) {
        if !look {
            g.workshop.open = Some(st);
        }
        return None;
    }
    let at = to_tiles(ws::spot(&g.map, st));
    let me = g.me_at(1.0);
    Some(crate::game::angle_of(at.1 + 1.0 - me.1, at.0 - me.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_shared::progression::EconConfig;

    /// `S_WORKSHOP` without the crafting byte (an older server) reads as live; with it, the
    /// client takes the world's switches, the same ones the kernel charges by (REV-002).
    #[test]
    fn workshop_message_carries_the_worlds_costs() {
        let w = ws::Workshop::default();
        for cfg in [EconConfig::LIVE, EconConfig::B_ALL, EconConfig { recipes: true, ..EconConfig::LIVE }] {
            let mut b = Vec::new();
            w.encode(0x30, 12, &mut b);
            let mut shop = Shop::default();
            shop.on_message(&b, 0.0);
            assert_eq!(shop.econ, EconConfig::LIVE, "no byte: live");
            b.push(cfg.craft_bits());
            shop.on_message(&b, 0.0);
            assert_eq!(shop.econ.craft_bits(), cfg.craft_bits());
            assert_eq!(shop.econ.bench(6), cfg.bench(6));
            assert_eq!(shop.econ.station(ws::FORGE, 3), cfg.station(ws::FORGE, 3));
            let g = item::weapon(0, 6) | item::Mods { rarity: 2, ..item::Mods::default() }.pack();
            assert_eq!(shop.econ.forge_cost(g, 3), cfg.forge_cost(g, 3));
            assert_eq!(shop.econ.scrap_back(g, &[]), cfg.scrap_back(g, &[]));
        }
    }
}
