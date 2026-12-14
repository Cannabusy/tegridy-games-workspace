//! The safe places' stations and their windows: the bank chests in your hideout, the shop,
//! and the Market, plus the gold counter.
//!
//! Stations are drawn by the client from the shared layout (`lw_shared::town`): nothing about
//! them is sent. Walk up to one and press Space (a bank chest opens by itself, like a loot
//! bag). Every button sends a request; the server checks it and answers with the trade state
//! (`S_TRADE`), which is what these windows show.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::skin::slot as skin_slot;
use crate::ui::{button, ACCENT, EMBER, FROST, HAZE, LINE, MUTE, PANEL, PANEL_2, RESIN, SOFT};
use lw_draw::gfx::{Canvas, Look, Sprite};
use lw_draw::atlas::At;
use lw_shared::content::IDLE;
use lw_draw::platform::*;
use lw_protocol::*;
use lw_shared::fx::ONE;
use lw_shared::item;
use lw_shared::town::{self, Station, OFFER_SLOTS, STACKABLE, STACK_NAMES};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Window {
    Bank(u8),
    Shop,
    Exchange,
    /// Buying gold with real money (a placeholder: no payment backend yet).
    Gold,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mode {
    /// The eight offer slots and the market board.
    #[default]
    Slots,
    /// Choosing what to buy or sell for a slot.
    Pick { buy: bool },
    /// Setting quantity and price.
    Setup { buy: bool },
    /// One offer: progress, collect, abort.
    Detail,
}

#[derive(Default)]
struct Ex {
    mode: Mode,
    slot: u8,
    code: u64,
    qty: u32,
    price: u64,
    /// 1: typing the quantity, 2: typing the price.
    focus: u8,
    tab: u8,
    /// The quote last asked for, so the guide price is filled in once when it arrives.
    priced: u64,
    /// The pack item clicked to sell, sent so the server takes that one first.
    picked: u64,
}

/// How many of a Market thing the player has to sell: pack items that list as it (any
/// enchantments), material stacks, potions, eggs.
fn held_of(g: &Game, code: u64) -> u32 {
    if let Some(r) = town::egg_of(code) {
        g.pets.book.eggs.iter().filter(|e| e.rarity == r).count() as u32
    } else if code & STACKABLE != 0 && (code & !STACKABLE) < 3 {
        item::stack_total(&g.pack, (code & !STACKABLE) as u8)
    } else if code & STACKABLE != 0 {
        g.me.potions as u32
    } else if item::resource_of(code).is_some() {
        item::id_total(&g.pack, item::base(code))
    } else {
        g.pack.iter().filter(|&&i| i != 0 && town::plain(i) == code).count() as u32
    }
}

#[derive(Default)]
pub struct Trade {
    pub open: Option<Window>,
    /// The mouse is over a window: a click there is not an attack.
    pub busy: bool,
    ex: Ex,
    /// A chest closed with Esc stays closed until you step away from it.
    shut: Option<u8>,
    last_gold: Option<u64>,
    /// The tooltip of the bank item under the mouse, drawn last in the frame.
    pub tip: Option<crate::ui::Tip>,
    /// Coins picked up: when, and how many, for the "+N" that floats up.
    pops: Vec<(f64, i64)>,
    note: Option<(String, f64)>,
    /// The bank: the first row showing, the slot being dragged, the mouse last frame, the
    /// last click (slot, when) for double-clicks, and where the window was drawn.
    bank_top: usize,
    bank_drag: Option<usize>,
    bank_down: bool,
    /// The scroll bar is being dragged (the press began on it, not on an item carried over).
    bank_scroll: bool,
    bank_click: (usize, f64),
    pub bank_rect: Option<(i32, i32, i32, i32)>,
    /// The bank slot under the mouse, for an item dropped there from the inventory.
    bank_hover: Option<usize>,
    /// The inventory pack slot under the mouse (from the sidebar), for an item dragged out.
    pub pack_hover: Option<u8>,
    /// The worn slot under the mouse (Gear tab), for gear dragged out of the bank.
    pub worn_hover: Option<u8>,
    /// Carried out of the bank this frame: the item and whether the slot under it takes it.
    pub carry: Option<(u64, Option<bool>)>,
    /// The bank window just opened: the sidebar shows the inventory.
    pub bank_opened: bool,
    /// The shop: its tab, first row shown, the thing chosen, whether gear for every class
    /// shows, and where it was drawn (for the mouse wheel).
    shop_tab: u8,
    shop_top: usize,
    shop_pick: u64,
    shop_all: bool,
    shop_rect: Option<(i32, i32, i32, i32)>,
    /// The bank's search text, whether it has the keyboard, and the category shown
    /// (`BANK_TABS`; 0 is everything).
    bank_search: String,
    /// The bank's coin stack: when it was last clicked (a second click soon after takes it
    /// all out), and whether it is being dragged.
    coin_click: f64,
    coin_drag: bool,
    bank_typing: bool,
    bank_tab: u8,
    now: f64,
}

/// The bank's category filters.
const BANK_TABS: [&str; 5] = ["All", "Gear", "Keys", "Materials", "Other"];

/// Which bank category an item is in (1..=4, see `BANK_TABS`).
fn bank_tab_of(code: u64) -> u8 {
    if item::material_of(code).is_some() {
        return 3;
    }
    match item::item(code).map(|it| it.slot) {
        Some(item::WEAPON | item::ABILITY | item::ARMOR | item::RING) => 1,
        Some(item::KEY) => 2,
        _ => 4,
    }
}


/// The station within reach of the player, if any.
pub fn station(g: &Game) -> Option<Station> {
    g.alive().then(|| g.map.station_near(g.pos)).flatten()
}

/// Gold as a short label (2.5K, 160K, 1.25M): Austin wants no long numbers on show.
pub fn gold_text(n: u64) -> String {
    item::short_gold(n.min(i64::MAX as u64) as i64)
}

/// What a trade code is called.
pub fn code_name(g: &Game, code: u64) -> String {
    if let Some(r) = town::egg_of(code) {
        return format!("{} Egg", lw_shared::pet::RARITY_NAMES[r as usize]);
    }
    if item::coins_of(code).is_some() {
        return "Coins".to_string();
    }
    if code & STACKABLE != 0 {
        return STACK_NAMES.get((code & !STACKABLE) as usize).unwrap_or(&"?").to_string();
    }
    match item::item(code) {
        Some(it) if it.slot == item::KEY => format!("{} Key", g.content.dungeon(it.kind).name),
        Some(it) => it.name(),
        None => "?".into(),
    }
}

/// The scale that draws an item icon (`assets::ICON_FIT` px of art) `px` across, never larger.
fn fit_k(px: i32) -> f32 {
    (px as f32 / crate::assets::ICON_FIT as f32).min(1.0)
}

fn code_icon(art: &Art, code: u64) -> Option<&Sprite> {
    if let Some(r) = town::egg_of(code) {
        return art.pets.egg(lw_shared::pet::egg_look(r, 0), 0);
    }
    // Coins first: a big stack's amount reaches the `STACKABLE` bit (687M showed as a flask).
    if item::coins_of(code).is_some() {
        return art.icon(code);
    }
    if code & STACKABLE != 0 {
        return match code & !STACKABLE {
            k @ 0..=2 => art.icon(item::material(k as u8, 1)),
            // The Healing Draught as the same icon as the item, so every flask matches.
            3 => art.icon(item::consumable(0)),
            _ => art.named_icon("potion-green"),
        };
    }
    art.icon(code)
}

/// A slot box with an icon (or nothing), and a count in the corner.
fn slot_box(c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, s: i32, code: u64, count: u32, hot_border: u32) -> bool {
    let hot = inside(ev, x, y, s, s);
    c.fill(x, y, s, s, 0x060B11);
    c.outline(x, y, s, s, if hot { hot_border } else { LINE });
    if code != 0 {
        match code_icon(art, code) {
            Some(sprite) => c.blit_scaled(sprite, x + s / 2, y + s / 2, fit_k(s - 12), &Look::PLAIN),
            None => {
                let n = code_name_short(code);
                c.text(&art.small, x + (s - art.small.width(&n)) / 2, y + s / 2 - 8, &n, SOFT);
            }
        }
        if count > 1 {
            let t = count.to_string();
            c.label(&art.small, x + s - art.small.width(&t) - 3, y + s - 17, &t, RESIN);
        }
        // Gear shows its tier, a rarity-coloured rim and one pip a filled enchantment slot,
        // as in the inventory, so it is easy to find in a full bank.
        if let Some(it) = item::item(code).filter(|it| it.slot <= item::RING && code & STACKABLE == 0) {
            if it.mods.rarity > 0 && !hot {
                c.outline(x + 2, y + 2, s - 4, s - 4, it.rarity_color());
                c.shade(x + 3, y + 3, s - 6, s - 6, it.rarity_color(), 28);
            }
            c.label(&art.small, x + 3, y + s - 17, &it.tier_label(), SOFT);
            for k in 0..it.mods.rarity as i32 {
                c.fill(x + s - 7 - k * 6, y + 4, 4, 4, it.rarity_color());
            }
        }
    }
    hot && ev.click
}

fn code_name_short(code: u64) -> String {
    if town::egg_of(code).is_some() {
        return "Egg".into();
    }
    STACK_NAMES.get((code & !STACKABLE) as usize).map_or("?".into(), |n| n[..n.len().min(4)].to_string())
}

fn inside(ev: &Events, x: i32, y: i32, w: i32, h: i32) -> bool {
    ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h
}

/// The coin icon, centred on (x, y), `k` times its size.
/// The new coin art fills more of its cell than the old one: drawn at this much of its size,
/// it matches what windows were laid out for.
const COIN_K: f32 = 0.62;

fn coin_at(c: &mut Canvas, art: &Art, x: i32, y: i32, k: f32) {
    match art.named_icon("coin") {
        Some(s) => c.blit_scaled(s, x, y, k * COIN_K, &Look::PLAIN),
        None => {
            c.disc(x as f32, y as f32, 7.0 * k, 0x8A5A10, 256);
            c.disc(x as f32, y as f32, 5.0 * k, 0xFFD24A, 256);
        }
    }
}

fn coin(c: &mut Canvas, art: &Art, x: i32, y: i32) {
    match art.named_icon("coin") {
        Some(s) => c.blit_scaled(s, x, y, COIN_K, &Look::PLAIN),
        None => {
            c.disc(x as f32, y as f32, 7.0, 0x8A5A10, 256);
            c.disc(x as f32, y as f32, 5.0, 0xFFD24A, 256);
        }
    }
}

/// What a sensible price is when nothing has traded yet: the default worth (`town::default_price`).
fn fallback_price(g: &Game, code: u64) -> u64 {
    town::price_in(code, &g.content.dungeons).max(1) as u64
}

impl Trade {
    /// Space at a station. Returns an action to send (stepping into the hideout).
    pub fn space(&mut self, g: &Game) -> Option<u8> {
        match station(g)? {
            Station::HideoutPortal => return Some(ACT_ENTER),
            Station::Shop => self.toggle(Window::Shop),
            Station::Exchange => self.toggle(Window::Exchange),
            Station::Chest(k) => {
                self.shut = None;
                self.toggle(Window::Bank(k));
            }
        }
        None
    }

    /// For headless tests (`--station shop|exchange|bank`): walk to a station and open it.
    /// Returns where to walk, and an action to send.
    pub fn visit(&mut self, g: &Game, want: &str) -> (Option<u16>, Option<u8>) {
        // `shop:look` etc.: walk up and stand there without opening it (to see the prompt).
        let (want, look) = want.split_once(':').map_or((want, false), |(w, l)| (w, l == "look"));
        let l = g.map.lobby();
        let target = match want {
            "bank" if g.map.in_hideout(g.pos) => g.map.chest(0),
            "bank" => town::station_at(l, town::HIDEOUT_PORTAL),
            "shop" => town::station_at(l, town::SHOP),
            "exchange" | "market" => town::station_at(l, town::EXCHANGE),
            // Stand back from the stalls without opening anything, to look at them.
            "stalls" => town::station_at(l, (1, 6)),
            // Stand south of the hideout entrance, to look at it.
            "hideout" => {
                let h = town::station_at(l, town::HIDEOUT_PORTAL);
                lw_shared::fx::V2::new(h.x, h.y + ONE * 3)
            }
            // Stand south of the realm gate, to look at it.
            "gate" => lw_shared::fx::V2::new(g.map.portal().x, g.map.portal().y + ONE * 3),
            _ => return (None, None),
        };
        if g.pos.dist2(target) <= lw_shared::fx::sq(ONE) {
            if look {
                return (None, None);
            }
            match station(g) {
                Some(Station::HideoutPortal) => return (None, Some(ACT_ENTER)),
                Some(Station::Chest(_)) => {}
                Some(_) if self.open.is_none() => {
                    self.space(g);
                }
                _ => {}
            }
            return (None, None);
        }
        let me = g.me_at(1.0);
        let (x, y) = (target.x as f32 / ONE as f32, target.y as f32 / ONE as f32);
        (Some(crate::game::angle_of(y - me.1, x - me.0)), None)
    }

    fn toggle(&mut self, w: Window) {
        if self.open == Some(w) {
            self.open = None;
        } else {
            self.open = Some(w);
            self.ex = Ex::default();
        }
    }

    /// Esc: closes an open window. True if it did.
    pub fn esc(&mut self) -> bool {
        if self.bank_typing {
            self.bank_typing = false;
            return true;
        }
        match self.open.take() {
            Some(Window::Bank(k)) => {
                self.shut = Some(k);
                true
            }
            Some(_) => true,
            None => false,
        }
    }

    /// While the bank's search box has the keyboard, typing goes there and the game sees no
    /// keys (no walking, no hotkeys), as with chat. Enter or Esc lets go.
    pub fn keys(&mut self, ev: &mut Events) {
        if !self.bank_typing || !self.bank_open() {
            self.bank_typing = false;
            return;
        }
        for &ch in &ev.text {
            if !ch.is_control() && self.bank_search.chars().count() < 24 {
                self.bank_search.push(ch);
            }
        }
        if ev.hit(KEY_BACK) {
            self.bank_search.pop();
        }
        if ev.hit(KEY_ENTER) || ev.hit(KEY_ESC) {
            self.bank_typing = false;
        }
        ev.keys = [false; 256];
        ev.pressed.clear();
        ev.text.clear();
    }

    /// The mouse wheel over the bank scrolls it. True if it took the wheel.
    pub fn wheel(&mut self, ev: &Events) -> bool {
        if let Some((x, y, w, h)) = self.shop_rect.filter(|_| matches!(self.open, Some(Window::Shop))) {
            if ev.wheel != 0 && inside(ev, x, y, w, h) {
                self.shop_top = (self.shop_top as i32 - ev.wheel.signum()).max(0) as usize;
                return true;
            }
        }
        match self.bank_rect {
            Some((x, y, w, h)) if ev.wheel != 0 && inside(ev, x, y, w, h) => {
                self.bank_top = (self.bank_top as i32 - ev.wheel.signum()).max(0) as usize;
                true
            }
            _ => false,
        }
    }

    /// An item from inventory pack slot `pack` was let go over the bank window: into the
    /// bank slot under the mouse, or the first free one.
    /// Is the bank window open?
    pub fn bank_open(&self) -> bool {
        matches!(self.open, Some(Window::Bank(_)))
    }

    /// The interact key over a bank slot: take what is in it out to the first free pack slot.
    pub fn take_hovered(&self, g: &Game) -> Option<TradeReq> {
        let k = self.bank_hover.filter(|_| self.bank_open())?;
        g.trade.as_ref().filter(|t| t.vault.get(k).is_some_and(|&v| v != 0))?;
        Some(TradeReq { op: TR_VAULT, a: k as u8, b: 255, ..TradeReq::default() })
    }

    /// Is the Market window open?
    pub fn market_open(&self) -> bool {
        matches!(self.open, Some(Window::Exchange))
    }

    /// A pack item clicked at the Market: straight to a sell offer for it (and every other one
    /// like it), in the first free offer slot.
    pub fn sell_from_pack(&mut self, g: &Game, pack: u8) -> Option<TradeReq> {
        let it = *g.pack.get(pack as usize).filter(|&&v| v != 0)?;
        let code = town::plain(it);
        let free = g.trade.as_ref().and_then(|t| t.offers.iter().position(|o| o.code == 0)).unwrap_or(OFFER_SLOTS);
        if free >= OFFER_SLOTS {
            self.note = Some(("All your offer slots are in use.".into(), self.now));
            return None;
        }
        let held = held_of(g, code);
        self.ex = Ex { mode: Mode::Setup { buy: false }, slot: free as u8, code, qty: held.max(1), picked: it, ..Ex::default() };
        Some(TradeReq { op: TR_QUOTE, code, ..TradeReq::default() })
    }

    /// Worn gear dropped on the open bank: into the slot under the mouse (swapping with what
    /// is there, if it fits), else the first free one.
    pub fn worn_into_bank(&self, g: &Game, worn: u8) -> Option<TradeReq> {
        let vault = &g.trade.as_ref()?.vault;
        let slot = self.bank_hover.or_else(|| vault.iter().position(|&v| v == 0))?;
        Some(TradeReq { op: TR_VAULT_WEAR, a: slot as u8, b: worn, ..TradeReq::default() })
    }

    /// Draw what is carried out of the bank (called last in the frame).
    pub fn carried(&self, c: &mut Canvas, art: &Art, ev: &Events) {
        if let Some((code, ok)) = self.carry {
            crate::ui::drag_ghost(c, code_icon(art, code), ev.mouse, ok);
        }
    }

    pub fn drop_into_bank(&self, pack: u8) -> TradeReq {
        let slot = self.bank_hover.map_or(255, |k| k as u8);
        TradeReq { op: TR_VAULT, a: slot, b: pack, qty: 1, ..TradeReq::default() }
    }

    /// The Esc menu's Shop: gold packages, from anywhere.
    pub fn open_gold(&mut self) {
        self.open = Some(Window::Gold);
    }

    /// Draw the gold counter, any open window, and return what the player asked for.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, now: f64) -> Vec<TradeReq> {
        let mut out = Vec::new();
        self.busy = false;
        self.carry = None;
        self.now = now;
        let was_bank = matches!(self.open, Some(Window::Bank(_)| Window::Exchange));
        self.bank_rect = None;
        self.tip = None;

        // Windows follow where you stand: walking away closes them; a chest opens by itself.
        let here = station(g);
        match (self.open, here) {
            (Some(Window::Bank(k)), Some(Station::Chest(j))) if k != j => self.open = Some(Window::Bank(j)),
            (Some(Window::Bank(_)), Some(Station::Chest(_))) => {}
            (Some(Window::Shop), Some(Station::Shop)) => {}
            (Some(Window::Exchange), Some(Station::Exchange)) => {}
            (Some(Window::Gold), _) => {}
            (_, Some(Station::Chest(k))) if self.shut != Some(k) => self.open = Some(Window::Bank(k)),
            (Some(_), _) => self.open = None,
            _ => {}
        }
        if !matches!(here, Some(Station::Chest(_))) {
            self.shut = None;
        }

        // Gold: the counter, and coins coming in.
        let gold = g.me.gold;
        if let Some(before) = self.last_gold {
            if gold > before {
                self.pops.push((now, (gold - before) as i64));
            }
        }
        self.last_gold = Some(gold);
        // The account's gold, short and coloured as a coin stack is (Austin): 99,999 yellow,
        // 250K white, 12M green.
        let (text, color) = item::coin_label(gold as i64);
        // The number's middle level with the coin's (Austin).
        coin_at(c, art, 14, 12, 0.55);
        c.outlined(&art.small, 26, 12 - art.small.line / 2, &text, color);
        self.pops.retain(|&(t, _)| now - t < 1.4);
        let (cx, cy) = (view_w / 2, c.h as i32 / 2);
        for &(t, n) in &self.pops {
            let k = ((now - t) / 1.4) as f32;
            let label = format!("+{}", gold_text(n as u64));
            let y = cy - 60 - (k * 40.0) as i32;
            coin(c, art, cx - art.body.width(&label) / 2 - 12, y + 10);
            c.label(&art.body, cx - art.body.width(&label) / 2, y, &label, RESIN);
        }
        if let Some((msg, at)) = &self.note {
            if now - at < 3.0 {
                c.label(&art.body, (view_w - art.body.width(msg)) / 2, c.h as i32 / 2 - 140, msg, EMBER);
            }
        }

        // The prompt at a station with nothing open.
        if self.open.is_none() {
            let prompt = match here {
                Some(Station::HideoutPortal) => Some("Space   Enter your hideout"),
                Some(Station::Shop) => Some("Space   Open the shop"),
                Some(Station::Exchange) => Some("Space   Open the Market"),
                Some(Station::Chest(_)) => Some("Space   Open the bank chest"),
                None => None,
            };
            if let Some(p) = prompt {
                let tw = art.body.width(p) + 28;
                let vh = c.h as i32;
                let (x, y) = crate::chat::prompt_at(view_w, vh, tw, 36);
                c.panel(x, y, tw, 36, PANEL, ACCENT);
                c.text(&art.body, x + 14, y + 6, p, FROST);
            }
        }

        self.bank_opened = !was_bank && matches!(self.open, Some(Window::Bank(_) | Window::Exchange));
        if !matches!(self.open, Some(Window::Bank(_))) {
            self.bank_drag = None;
            self.bank_hover = None;
        }
        match self.open {
            Some(Window::Bank(_)) => self.bank(c, art, g, ev, view_w, &mut out),
            Some(Window::Shop) => self.shop(c, art, g, ev, view_w, &mut out),
            Some(Window::Exchange) => self.exchange(c, art, g, ev, view_w, &mut out),
            Some(Window::Gold) => self.gold(c, art, ev, view_w, &mut out),
            None => {}
        }
        out
    }

    fn frame_box(&mut self, c: &mut Canvas, art: &Art, ev: &Events, view_w: i32, w: i32, h: i32, title: &str) -> (i32, i32, bool) {
        let (x, y) = ((view_w - w) / 2, ((c.h as i32 - h) / 2 - 20).max(50));
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 90);
        c.panel(x, y, w, h, PANEL, ACCENT);
        c.text(&art.body, x + 16, y + 10, title, ACCENT);
        let close = button(c, &art.body, ev, x + w - 40, y + 8, 30, 28, "x", true);
        self.busy |= inside(ev, x, y, w, h);
        (x, y, close)
    }

    fn gold_line(c: &mut Canvas, art: &Art, g: &Game, x: i32, y: i32) {
        coin(c, art, x + 8, y + 9);
        // What can be spent: the bank's coins and the carried ones.
        c.text(&art.small, x + 22, y + 1, &format!("{} gold (bank and carried)", gold_text(g.me.gold)), RESIN);
    }

    fn tooltip(c: &mut Canvas, art: &Art, ev: &Events, lines: &[(String, u32)]) {
        let w = lines.iter().map(|(l, _)| art.small.width(l)).max().unwrap_or(0) + 20;
        let (x, y) = ((ev.mouse.0 + 16).min(c.w as i32 - w - 4), (ev.mouse.1 + 12).min(c.h as i32 - 20 * lines.len() as i32 - 12));
        c.panel(x, y, w, 18 * lines.len() as i32 + 10, PANEL_2, ACCENT);
        for (i, (l, col)) in lines.iter().enumerate() {
            c.text(&art.small, x + 10, y + 5 + 18 * i as i32, l, *col);
        }
    }

    // ---- The bank ---------------------------------------------------------------------------

    fn bank(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, out: &mut Vec<TradeReq>) {
        const COLS: usize = 8;
        const ROWS: usize = 5;
        let s = 52;
        let pitch = s + 6;
        // As tall as the rows it shows (the bank's, plus a locked one), up to ROWS.
        let size_now = g.trade.as_ref().map_or(town::VAULT_START, |t| t.vault.len());
        let shown = (size_now.div_ceil(COLS) + (size_now < town::VAULT_MAX) as usize).clamp(1, ROWS);
        const BAR: i32 = 76;
        // No gold line (Austin: gold shows top left already): the search row sits under the title.
        const COIN_ROW: i32 = 62;
        let (w, h) = (COLS as i32 * pitch + 46, 44 + BAR + shown as i32 * pitch + 96 + COIN_ROW);
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Bank");
        self.bank_rect = Some((x, y, w, h));
        if close {
            self.esc();
            return;
        }
        let Some(st) = &g.trade else {
            c.text(&art.small, x + 16, y + 52, "Opening...", MUTE);
            return;
        };
        let size = st.vault.len();
        let used = st.vault.iter().filter(|&&v| v != 0).count();
        let t = format!("{used} / {size}");

        // Search, how full it is, sort, and the category filters.
        let (tx, ty) = (x + 16, y + 40);
        c.text(&art.small, x + w - 16 - 120 - 12 - art.small.width(&t), ty + 7, &t, if used == size { EMBER } else { SOFT });
        let sw = 230;
        skin_slot(c, tx, ty, sw, 30, self.bank_typing);
        let shown_text = if self.bank_search.is_empty() && !self.bank_typing { "Search..." } else { self.bank_search.as_str() };
        let tw = c.text(&art.small, tx + 8, ty + 7, shown_text, if self.bank_search.is_empty() { MUTE } else { FROST });
        if self.bank_typing && (self.now * 2.0) as i64 % 2 == 0 {
            c.fill(tx + 10 + if self.bank_search.is_empty() { 0 } else { tw }, ty + 7, 2, 16, ACCENT);
        }
        if ev.click {
            self.bank_typing = inside(ev, tx, ty, sw, 30);
        }
        if !self.bank_search.is_empty() && button(c, &art.small, ev, tx + sw - 26, ty + 3, 22, 24, "x", true) {
            self.bank_search.clear();
            self.bank_typing = false;
        }
        if button(c, &art.small, ev, x + w - 16 - 120, ty, 120, 30, "Sort", st.vault.iter().any(|&v| v != 0)) {
            out.push(TradeReq { op: TR_VAULT_SORT, ..TradeReq::default() });
        }
        let mut cx = tx;
        for (i, name) in BANK_TABS.iter().enumerate() {
            let bw = art.small.width(name) + 22;
            let on = self.bank_tab == i as u8;
            if button(c, &art.small, ev, cx, ty + 38, bw, 28, name, true) {
                self.bank_tab = i as u8;
                self.bank_top = 0;
            }
            if on {
                c.fill(cx + 4, ty + 38 + 25, bw - 8, 3, ACCENT);
            }
            cx += bw + 6;
        }

        // Which slots show: all of them, or the ones that match the filter, packed together.
        let needle = self.bank_search.trim().to_lowercase();
        let filtered = self.bank_tab != 0 || !needle.is_empty();
        let slots: Vec<usize> = (0..size)
            .filter(|&k| !filtered || {
                let v = st.vault[k];
                v != 0 && (self.bank_tab == 0 || bank_tab_of(v) == self.bank_tab) && (needle.is_empty() || code_name(g, v).to_lowercase().contains(&needle))
            })
            .collect();

        // The slots, eight a row, scrolled a row at a time. One locked row shows past the end
        // while there is room to grow, as a reminder that the bank can be expanded.
        let rows = if filtered { slots.len().div_ceil(COLS).max(1) } else { size.div_ceil(COLS) + (size < town::VAULT_MAX) as usize };
        let top_max = rows.saturating_sub(ROWS);
        self.bank_top = self.bank_top.min(top_max);
        let (gx, gy) = (x + 16, y + 44 + BAR);
        let mut hover = None;
        if filtered && slots.is_empty() {
            let t = "Nothing in your bank matches.";
            c.text(&art.small, gx + (COLS as i32 * pitch - 6 - art.small.width(t)) / 2, gy + s / 2 - 8, t, MUTE);
        }
        for r in 0..shown {
            let row = self.bank_top + r;
            if row >= rows || filtered && row * COLS >= slots.len() {
                break;
            }
            let sy = gy + r as i32 * pitch;
            if !filtered && row * COLS >= size {
                c.fill(gx, sy, COLS as i32 * pitch - 6, s, 0x0A1016);
                c.outline(gx, sy, COLS as i32 * pitch - 6, s, LINE);
                let lt = "Locked";
                c.text(&art.small, gx + (COLS as i32 * pitch - 6 - art.small.width(lt)) / 2, sy + s / 2 - 8, lt, MUTE);
                continue;
            }
            for col in 0..COLS {
                let Some(&k) = slots.get(row * COLS + col) else { break };
                let sx = gx + col as i32 * pitch;
                let v = if self.bank_drag == Some(k) { 0 } else { st.vault[k] };
                slot_box(c, art, ev, sx, sy, s, v, item::stack_count(v), ACCENT);
                if inside(ev, sx, sy, s, s) {
                    hover = Some(k);
                }
            }
        }
        // The scroll bar, when there is more than one screen of rows.
        if top_max > 0 {
            let (bx, by, bh) = (x + w - 22, gy, ROWS as i32 * pitch - 6);
            c.fill(bx, by, 8, bh, 0x0A1016);
            let thumb = (bh * ROWS as i32 / rows as i32).max(16);
            let ty = by + (bh - thumb) * self.bank_top as i32 / top_max as i32;
            c.fill(bx, ty, 8, thumb, if inside(ev, bx - 4, by, 16, bh) { ACCENT } else { LINE });
            // Only a press that begins on the bar scrolls: an item carried over it (from the
            // bank or the inventory, the button already down) leaves it alone.
            if ev.click && inside(ev, bx - 4, by, 16, bh) && self.bank_drag.is_none() {
                self.bank_scroll = true;
            }
            if !ev.lmb {
                self.bank_scroll = false;
            }
            if self.bank_scroll {
                self.bank_top = (((ev.mouse.1 - by) * rows as i32 / bh.max(1)) as usize).saturating_sub(ROWS / 2).min(top_max);
            }
        }
        self.bank_hover = hover;

        // Mouse: drag within the bank to rearrange, onto your inventory to take out;
        // double-click takes out to the first free pack slot.
        let released = self.bank_down && !ev.lmb;
        self.bank_down = ev.lmb;
        if ev.click {
            if let Some(k) = hover.filter(|&k| st.vault[k] != 0) {
                if self.bank_click.0 == k && self.now - self.bank_click.1 < 0.35 {
                    out.push(TradeReq { op: TR_VAULT, a: k as u8, b: 255, ..TradeReq::default() });
                    self.bank_click = (usize::MAX, 0.0);
                } else {
                    self.bank_drag = Some(k);
                    self.bank_click = (k, self.now);
                }
            }
        }
        if released {
            if let Some(from) = self.bank_drag.take() {
                match (hover, self.pack_hover) {
                    (Some(to), _) if to != from => out.push(TradeReq { op: TR_VAULT_SWAP, a: from as u8, b: to as u8, ..TradeReq::default() }),
                    (None, Some(p)) => out.push(TradeReq { op: TR_VAULT, a: from as u8, b: p, ..TradeReq::default() }),
                    // Onto a worn slot: wear it, and what was worn goes into the bank.
                    (None, None) if self.worn_hover.is_some() => out.push(TradeReq { op: TR_VAULT_WEAR, a: from as u8, b: self.worn_hover.unwrap_or(0), ..TradeReq::default() }),
                    _ => {}
                }
            }
        }
        self.busy |= self.bank_drag.is_some();
        // What is carried is drawn last in the frame (`carried`), over every window.
        self.carry = self.bank_drag.map(|k| {
            let code = st.vault[k];
            let ok = match (hover, self.pack_hover, self.worn_hover) {
                (Some(to), _, _) => Some(to != k),
                (None, Some(_), _) => Some(true),
                (None, None, Some(w)) => Some(item::item(code).is_some_and(|i| i.fits(g.class, w))),
                _ => None,
            };
            (code, ok)
        });

        // The bank's coins: one stack that takes no slot. Drag it to your inventory (or
        // double-click it) to take it all; the buttons take part of it. Coins dragged from the
        // inventory onto the bank go onto it.
        let cy = gy + shown as i32 * pitch + 4;
        let coin_code = item::coins(st.bank as i64);
        let coin_hot = slot_box(c, art, ev, gx, cy, s, coin_code, 1, ACCENT);
        crate::ui::coin_amount(c, &art.small, gx, cy, coin_code);
        c.text(&art.body, gx + s + 12, cy + 4, &format!("{} gold", gold_text(st.bank as u64)), RESIN);
        c.text(&art.small, gx + s + 12, cy + 30, "Take out: buttons, or drag it", MUTE);
        let mut bx = x + w - 16;
        for (label, amount) in [("All", 0u64), ("1M", 1_000_000), ("100K", 100_000), ("10K", 10_000), ("1K", 1_000)].iter() {
            let bw = art.small.width(label) + 20;
            bx -= bw;
            if button(c, &art.small, ev, bx, cy + 12, bw, 28, label, st.bank > 0) {
                out.push(TradeReq { op: TR_COINS, code: *amount, ..TradeReq::default() });
            }
            bx -= 6;
        }
        if inside(ev, gx, cy, s, s) && st.bank > 0 {
            self.tip = crate::ui::item_tip(g, coin_code);
            if coin_hot {
                if self.coin_click > 0.0 && self.now - self.coin_click < 0.35 {
                    out.push(TradeReq { op: TR_COINS, code: 0, ..TradeReq::default() });
                    self.coin_click = 0.0;
                } else {
                    self.coin_click = self.now;
                    self.coin_drag = true;
                }
            }
        }
        if self.coin_drag {
            if !ev.lmb {
                self.coin_drag = false;
                if self.pack_hover.is_some() {
                    out.push(TradeReq { op: TR_COINS, code: 0, ..TradeReq::default() });
                }
            } else {
                self.busy = true;
                self.carry = Some((coin_code, self.pack_hover.map(|_| true)));
            }
        }

        // Growing the bank.
        let fy = cy + COIN_ROW;
        if size < town::VAULT_MAX {
            let label = format!("Upgrade: {} more slots for {} gold", town::VAULT_STEP, gold_text(town::VAULT_UPGRADE_PRICE as u64));
            if button(c, &art.body, ev, x + 16, fy, w - 32, 36, &label, g.me.gold as i64 >= town::VAULT_UPGRADE_PRICE) {
                out.push(TradeReq { op: TR_VAULT_UPGRADE, ..TradeReq::default() });
            }
        } else {
            c.text(&art.small, x + 16, fy + 10, "Your bank is as big as it gets.", SOFT);
        }
        if let Some(code) = hover.map(|k| st.vault[k]).filter(|&v| v != 0 && self.bank_drag.is_none()) {
            self.tip = crate::ui::item_tip(g, code);
        }
    }

    // ---- Buying gold ------------------------------------------------------------------------

    fn gold(&mut self, c: &mut Canvas, art: &Art, ev: &Events, view_w: i32, out: &mut Vec<TradeReq>) {
        let (cw, ch, gap) = (196, 196, 14);
        let (w, h) = (cw * 3 + gap * 4, 56 + (ch + gap + 14) * 2 + 30);
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Purchase Gold");
        if close {
            self.open = None;
            return;
        }
        for (i, p) in town::GOLD_PACKS.iter().enumerate() {
            let (bx, by) = (x + gap + (i as i32 % 3) * (cw + gap), y + 62 + (i as i32 / 3) * (ch + gap + 14));
            let hot = inside(ev, bx, by, cw, ch);
            c.panel(bx, by, cw, ch, if hot { 0x16283A } else { PANEL_2 }, if p.badge.is_empty() { LINE } else { RESIN });
            if !p.badge.is_empty() {
                let bw = art.small.width(p.badge) + 20;
                c.panel(bx + (cw - bw) / 2, by - 12, bw, 22, 0x2A1E08, RESIN);
                c.text(&art.small, bx + (cw - art.small.width(p.badge)) / 2, by - 9, p.badge, RESIN);
            }
            c.text(&art.body, bx + (cw - art.body.width(p.name)) / 2, by + 16, p.name, 0xFFD24A);
            // Bigger packages, bigger coins.
            coin_at(c, art, bx + cw / 2, by + 72, 1.9 + 0.2 * i as f32);
            let amount = gold_text(p.gold as u64);
            c.text(&art.body, bx + (cw - art.body.width(&amount)) / 2, by + 106, &amount, FROST);
            c.text(&art.small, bx + (cw - art.small.width("Gold")) / 2, by + 128, "Gold", MUTE);
            let price = format!("${}.{:02}", p.cents / 100, p.cents % 100);
            if button(c, &art.body, ev, bx + 30, by + ch - 44, cw - 60, 34, &price, true) {
                out.push(TradeReq { op: TR_BUY_GOLD, a: i as u8, ..TradeReq::default() });
            }
        }
        c.text(&art.small, x + 16, y + h - 26, "Test build: no payment is taken, the gold is simply added to your account.", MUTE);
    }

    // ---- The shop ---------------------------------------------------------------------------

    fn shop(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, out: &mut Vec<TradeReq>) {
        const TABS: [&str; 7] = ["Potions", "Weapons", "Abilities", "Armour", "Rings", "Keys", "Other"];
        const COLS: usize = 10;
        const ROWS: usize = 4;
        let (cw, chh) = (60, 78);
        let (w, h) = (COLS as i32 * cw + 32, 150 + ROWS as i32 * chh + 70);
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Shop");
        self.shop_rect = Some((x, y, w, h));
        if close {
            self.open = None;
            return;
        }
        Self::gold_line(c, art, g, x + 16, y + 40);
        let bank = g.me.gold as i64;
        let tab_of = |code: u64| -> u8 {
            match item::item(code).map(|it| it.slot) {
                _ if code & STACKABLE != 0 => 0,
                Some(item::POTION) => 0,
                Some(item::WEAPON) => 1,
                Some(item::ABILITY) => 2,
                Some(item::ARMOR) => 3,
                Some(item::RING) => 4,
                Some(item::KEY) => 5,
                _ => 6,
            }
        };
        let mut tx = x + 16;
        for (i, t) in TABS.iter().enumerate() {
            let bw = art.small.width(t) + 22;
            if button(c, &art.small, ev, tx, y + 68, bw, 28, t, true) {
                self.shop_tab = i as u8;
                self.shop_top = 0;
            }
            if self.shop_tab == i as u8 {
                c.fill(tx + 4, y + 93, bw - 8, 3, ACCENT);
            }
            tx += bw + 6;
        }
        let gear_tab = (1..=3).contains(&self.shop_tab);
        if gear_tab {
            let label = if self.shop_all { "All classes" } else { "My class" };
            if button(c, &art.small, ev, x + w - 16 - 110, y + 68, 110, 28, label, true) {
                self.shop_all = !self.shop_all;
                self.shop_top = 0;
            }
        }
        let list: Vec<u64> = town::shop_catalogue(&g.content.dungeons)
            .into_iter()
            .filter(|&code| tab_of(code) == self.shop_tab)
            .filter(|&code| !gear_tab || self.shop_all || item::item(code).is_some_and(|it| it.fits(g.class, it.slot)))
            .collect();
        let rows = list.len().div_ceil(COLS);
        let top_max = rows.saturating_sub(ROWS);
        self.shop_top = self.shop_top.min(top_max);
        let (gx, gy) = (x + 16, y + 108);
        let mut hover = None;
        for (n, &code) in list.iter().enumerate().skip(self.shop_top * COLS).take(ROWS * COLS) {
            let k = n - self.shop_top * COLS;
            let (bx, by) = (gx + (k % COLS) as i32 * cw, gy + (k / COLS) as i32 * chh);
            let Some(each) = town::shop_cost(code, &g.content.dungeons) else { continue };
            let picked = self.shop_pick == code;
            let hot = inside(ev, bx, by, cw - 6, chh - 6);
            c.fill(bx, by, cw - 6, chh - 6, if picked { 0x163247 } else { 0x0C151F });
            c.outline(bx, by, cw - 6, chh - 6, if picked || hot { ACCENT } else { LINE });
            if let Some(sprite) = code_icon(art, code) {
                c.blit_scaled(sprite, bx + (cw - 6) / 2, by + 24, fit_k(40), &Look::PLAIN);
            }
            let p = gold_text(each as u64);
            c.text(&art.small, bx + (cw - 6 - art.small.width(&p)) / 2, by + chh - 28, &p, if bank >= each { RESIN } else { EMBER });
            if hot {
                hover = Some(code);
                if ev.click {
                    self.shop_pick = code;
                }
            }
        }
        if list.is_empty() {
            c.text(&art.small, gx, gy + 10, "Nothing here.", MUTE);
        }
        if top_max > 0 {
            let (bx, by, bh) = (x + w - 12, gy, ROWS as i32 * chh - 6);
            c.fill(bx, by, 6, bh, 0x0A1016);
            let thumb = (bh * ROWS as i32 / rows as i32).max(16);
            c.fill(bx, by + (bh - thumb) * self.shop_top as i32 / top_max as i32, 6, thumb, LINE);
        }
        // The chosen thing: its name and price, and the buy buttons.
        let fy = gy + ROWS as i32 * chh + 4;
        c.fill(x + 12, fy, w - 24, 44, 0x0C151F);
        match town::shop_cost(self.shop_pick, &g.content.dungeons).filter(|_| list.contains(&self.shop_pick)) {
            Some(each) => {
                let code = self.shop_pick;
                c.text(&art.body, x + 22, fy + 10, &code_name(g, code), FROST);
                let consumable = code & STACKABLE != 0 || item::consumable_of(code).is_some();
                let (bx, n10) = (x + w - 16 - 80, consumable);
                if button(c, &art.small, ev, bx, fy + 7, 72, 30, "Buy", bank >= each) {
                    out.push(TradeReq { op: TR_SHOP_BUY, code, qty: 1, ..TradeReq::default() });
                }
                if n10 && button(c, &art.small, ev, bx - 80, fy + 7, 72, 30, "Buy 10", bank >= each * 10) {
                    out.push(TradeReq { op: TR_SHOP_BUY, code, qty: 10, ..TradeReq::default() });
                }
            }
            None => {
                c.text(&art.small, x + 22, fy + 14, "Click an item to choose it.", MUTE);
            }
        }
        c.text(&art.small, x + 16, y + h - 24, "The shop doesn't buy. Sell to other players at the Market.", MUTE);
        if let Some(code) = hover {
            self.tip = crate::ui::item_tip(g, code);
        }
    }

    // ---- The Market -----------------------------------------------------------------------

    fn exchange(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, out: &mut Vec<TradeReq>) {
        let (w, h) = (700, 456);
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Market");
        if close {
            self.open = None;
            return;
        }
        Self::gold_line(c, art, g, x + 200, y + 14);
        let Some(st) = g.trade.clone() else {
            c.text(&art.small, x + 16, y + 60, "Opening...", MUTE);
            return;
        };
        match self.ex.mode {
            Mode::Slots => self.ex_slots(c, art, g, ev, x, y, w, h, &st, out),
            Mode::Pick { buy } => self.ex_pick(c, art, g, ev, x, y, w, h, buy, out),
            Mode::Setup { buy } => self.ex_setup(c, art, g, ev, x, y, w, h, buy, &st, out),
            Mode::Detail => self.ex_detail(c, art, g, ev, x, y, w, &st, out),
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_slots(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, st: &TradeState, out: &mut Vec<TradeReq>) {
        let (bw, bh) = ((w - 32 - 3 * 10) / 4, 104);
        let mut tip = None;
        for slot in 0..OFFER_SLOTS {
            let (bx, by) = (x + 16 + (slot as i32 % 4) * (bw + 10), y + 48 + (slot as i32 / 4) * (bh + 10));
            let o = st.offers.get(slot).copied().unwrap_or_default();
            c.fill(bx, by, bw, bh, 0x0C151F);
            c.outline(bx, by, bw, bh, if inside(ev, bx, by, bw, bh) { ACCENT } else { LINE });
            if o.code == 0 {
                c.text(&art.small, bx + 8, by + 6, &format!("Slot {}: empty", slot + 1), MUTE);
                if button(c, &art.body, ev, bx + 10, by + 30, bw - 20, 30, "Buy", true) {
                    self.ex = Ex { mode: Mode::Pick { buy: true }, slot: slot as u8, ..Ex::default() };
                }
                if button(c, &art.body, ev, bx + 10, by + 66, bw - 20, 30, "Sell", true) {
                    self.ex = Ex { mode: Mode::Pick { buy: false }, slot: slot as u8, ..Ex::default() };
                }
                continue;
            }
            let done = o.done >= o.qty;
            let (state, col) = if o.aborted {
                ("Aborted", EMBER)
            } else if done {
                ("Complete", HAZE)
            } else if o.buy {
                ("Buying", ACCENT)
            } else {
                ("Selling", RESIN)
            };
            c.text(&art.small, bx + 8, by + 6, state, col);
            if let Some(sprite) = code_icon(art, o.code) {
                c.blit_scaled(sprite, bx + 26, by + 46, fit_k(34), &Look::PLAIN);
            }
            let name = code_name(g, o.code);
            let short: String = name.chars().take(14).collect();
            c.text(&art.small, bx + 48, by + 28, &short, FROST);
            c.text(&art.small, bx + 48, by + 46, &format!("{} ea", gold_text(o.price as u64)), RESIN);
            c.fill(bx + 8, by + 72, bw - 16, 8, 0x060B11);
            c.fill(bx + 8, by + 72, ((bw - 16) as u64 * o.done as u64 / o.qty.max(1) as u64) as i32, 8, if o.aborted { 0x8A2A1C } else if done { 0x3E8A2E } else { 0xC8A030 });
            c.text(&art.small, bx + 8, by + 84, &format!("{}/{}", o.done, o.qty), SOFT);
            if o.gold > 0 || o.items > 0 {
                c.label(&art.small, bx + bw - 64, by + 84, "Collect", HAZE);
            }
            if inside(ev, bx, by, bw, bh) {
                tip = Some(name);
                if ev.click {
                    self.ex.mode = Mode::Detail;
                    self.ex.slot = slot as u8;
                }
            }
        }
        let waiting = st.offers.iter().any(|o| o.gold > 0 || o.items > 0);
        if button(c, &art.body, ev, x + w - 186, y + h - 50, 170, 34, "Collect all", waiting) {
            out.push(TradeReq { op: TR_COLLECT, a: 255, ..TradeReq::default() });
        }
        c.text(&art.small, x + 16, y + h - 40, &format!("Click an inventory item to sell it. {}% tax on sales (burned).", g.tune.get(lw_shared::tune::TAX)), MUTE);
        if let Some(t) = tip {
            Self::tooltip(c, art, ev, &[(t, FROST)]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_pick(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, buy: bool, out: &mut Vec<TradeReq>) {
        c.text(&art.body, x + 16, y + 44, if buy { "What do you want to buy?" } else { "What do you want to sell?" }, FROST);
        let mut choices: Vec<(u64, u32)> = Vec::new();
        if buy {
            const TABS: [&str; 7] = ["Goods", "Weapons", "Abilities", "Armour", "Rings", "Keys", "Eggs"];
            for (i, t) in TABS.iter().enumerate() {
                if button(c, &art.small, ev, x + 16 + i as i32 * 94, y + 72, 88, 28, t, self.ex.tab != i as u8) {
                    self.ex.tab = i as u8;
                }
            }
            for code in town::catalogue() {
                let tab = if town::egg_of(code).is_some() { 6 } else if code & STACKABLE != 0 { 0 } else { item::item(code).map_or(9, |it| if matches!(it.slot, item::TOKEN | item::ELIXIR) { 0 } else { it.slot + 1 }) };
                let keyed = code & STACKABLE == 0 && item::item(code).is_some_and(|it| it.slot == item::KEY && it.kind as usize >= g.content.dungeons.len());
                if tab == self.ex.tab && !keyed {
                    choices.push((code, 0));
                }
            }
        } else {
            for &id in g.pack.iter().filter(|&&i| i != 0) {
                // Material stacks sell as the stackable good, all stacks of it together.
                // Gear lists plain: every one of a kind together, enchanted or not.
                let (id, n) = match item::material_of(id) {
                    Some(k) => (town::stackable(k as usize), item::stack_count(id)),
                    None => (town::plain(id), 1),
                };
                match choices.iter_mut().find(|(c, _)| *c == id) {
                    Some(e) => e.1 += n,
                    None => choices.push((id, n)),
                }
            }
            if g.me.potions > 0 {
                choices.push((town::stackable(3), g.me.potions as u32));
            }
            for r in 0..lw_shared::pet::RARITIES as u8 {
                let n = g.pets.book.eggs.iter().filter(|e| e.rarity == r).count() as u32;
                if n > 0 {
                    choices.push((town::egg_code(r), n));
                }
            }
            if choices.is_empty() {
                c.text(&art.small, x + 16, y + 110, "Nothing to sell. Gear you carry, materials, potions and pet eggs can be sold here.", SOFT);
            }
        }
        let (s, per) = (48, ((w - 32) / 54) as usize);
        let mut tip = None;
        for (i, &(code, n)) in choices.iter().enumerate() {
            let (sx, sy) = (x + 16 + (i % per) as i32 * 54, y + 112 + (i / per) as i32 * 54);
            if sy + s > y + h - 56 {
                break;
            }
            if slot_box(c, art, ev, sx, sy, s, code, n, ACCENT) {
                let held = if buy { 0 } else { n };
                self.ex = Ex { mode: Mode::Setup { buy }, slot: self.ex.slot, code, qty: if buy { 1 } else { held.max(1) }, tab: self.ex.tab, ..Ex::default() };
                out.push(TradeReq { op: TR_QUOTE, code, ..TradeReq::default() });
            }
            if inside(ev, sx, sy, s, s) {
                tip = Some(code_name(g, code));
            }
        }
        if button(c, &art.body, ev, x + 16, y + h - 48, 120, 34, "Back", true) {
            self.ex.mode = Mode::Slots;
        }
        if let Some(t) = tip {
            Self::tooltip(c, art, ev, &[(t, FROST)]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_setup(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, buy: bool, st: &TradeState, out: &mut Vec<TradeReq>) {
        let code = self.ex.code;
        let q = (st.quote.code == code).then_some(st.quote);
        // The guide price: the Market's own, which drifts with what sells and what waits.
        // Filled in once, when the quote arrives; after that the price is the player's.
        let guide = q.map_or(0, |q| q.guide);
        let guide = if guide > 0 { guide } else { fallback_price(g, code) };
        if self.ex.priced != code && (q.is_some() || self.ex.price == 0) {
            self.ex.price = guide;
            if q.is_some() {
                self.ex.priced = code;
            }
        }
        // Buying: at most the four-hour buy limit left. Selling: what you hold.
        let held = if buy { q.map_or(town::buy_limit(code), |q| q.limit) } else { held_of(g, code) };
        c.fill(x + 16, y + 44, 64, 64, 0x060B11);
        c.outline(x + 16, y + 44, 64, 64, LINE);
        if let Some(sprite) = code_icon(art, code) {
            c.blit(sprite, x + 48, y + 76, &Look::PLAIN);
        }
        c.text(&art.title, x + 96, y + 44, &code_name(g, code), FROST);
        c.text(&art.body, x + 96, y + 82, if buy { "Buy offer" } else { "Sell offer" }, if buy { ACCENT } else { RESIN });
        let mut ly = y + 124;
        let line = |c: &mut Canvas, ly: &mut i32, label: &str, v: String, col: u32| {
            c.text(&art.small, x + 16, *ly, label, MUTE);
            c.text(&art.small, x + 200, *ly, &v, col);
            *ly += 20;
        };
        let pq = |v: u64, n: u32| if v == 0 { "none".to_string() } else { format!("{} gold  ({} waiting)", gold_text(v), n) };
        match q {
            Some(q) => {
                line(c, &mut ly, "Guide price", format!("{} gold", gold_text(q.guide as u64)), FROST);
                line(c, &mut ly, "Last sold for", if q.last == 0 { "never sold yet".into() } else { format!("{} gold", gold_text(q.last as u64)) }, SOFT);
                line(c, &mut ly, "Cheapest sell offer", pq(q.ask, q.ask_qty), RESIN);
                line(c, &mut ly, "Best buy offer", pq(q.bid, q.bid_qty), ACCENT);
            }
            None => line(c, &mut ly, "Market", "asking...".into(), MUTE),
        }

        // Quantity and price: buttons, or click the box and type.
        let field = |c: &mut Canvas, fx: i32, fy: i32, label: &str, v: u64, focused: bool| -> bool {
            c.text(&art.small, fx, fy, label, MUTE);
            c.fill(fx, fy + 18, 180, 34, 0x060B11);
            c.outline(fx, fy + 18, 180, 34, if focused { ACCENT } else { LINE });
            // The number being typed stays exact.
            c.text(&art.body, fx + 10, fy + 24, &item::group(v.min(i64::MAX as u64) as i64), FROST);
            ev.click && inside(ev, fx, fy + 18, 180, 34)
        };
        let fy = y + 200;
        if field(c, x + 16, fy, "QUANTITY", self.ex.qty as u64, self.ex.focus == 1) {
            self.ex.focus = 1;
        }
        if field(c, x + 360, fy, "PRICE EACH", self.ex.price, self.ex.focus == 2) {
            self.ex.focus = 2;
        }
        let mut qty = self.ex.qty as i64;
        for (i, (t, d)) in [("-1", -1i64), ("+1", 1), ("+10", 10), ("+100", 100)].into_iter().enumerate() {
            if button(c, &art.small, ev, x + 16 + i as i32 * 46, fy + 58, 42, 28, t, true) {
                qty += d;
                self.ex.focus = 0;
            }
        }
        if !buy && button(c, &art.small, ev, x + 200, fy + 18, 60, 34, "All", true) {
            qty = held as i64;
        }
        let mut price = self.ex.price as i64;
        for (i, t) in ["-5%", "Guide", "+5%"].into_iter().enumerate() {
            if button(c, &art.small, ev, x + 360 + i as i32 * 62, fy + 58, 58, 28, t, true) {
                price = match i {
                    0 => (price * 95 / 100).min(price - 1),
                    1 => guide as i64,
                    _ => (price * 105 / 100).max(price + 1),
                };
                self.ex.focus = 0;
            }
        }
        // Typing into the focused box.
        let typed = if self.ex.focus == 1 { Some(&mut qty) } else if self.ex.focus == 2 { Some(&mut price) } else { None };
        if let Some(v) = typed {
            for &ch in &ev.text {
                if let Some(d) = ch.to_digit(10) {
                    *v = (*v * 10 + d as i64).min(town::MAX_PRICE);
                }
            }
            if ev.hit(KEY_BACK) {
                *v /= 10;
            }
        }
        self.ex.qty = qty.clamp(0, (town::MAX_QTY as i64).min(held as i64)) as u32;
        self.ex.price = price.clamp(0, town::MAX_PRICE) as u64;

        let total = self.ex.qty as i64 * self.ex.price as i64;
        let ty = fy + 100;
        if buy {
            c.text(&art.body, x + 16, ty, &format!("Total: {} gold, held until it trades", gold_text(total as u64)), RESIN);
            let note = if held == u32::MAX { "No buy limit on equipment.".to_string() } else { format!("Buy limit: {held} more in the next {} hours.", g.tune.get(lw_shared::tune::BUY_HOURS)) };
            c.text(&art.small, x + 16, ty + 46, &note, MUTE);
        } else {
            let tax = town::tax_at(self.ex.price as i64, self.ex.qty, g.tune.get(lw_shared::tune::TAX) as i64);
            c.text(&art.body, x + 16, ty, &format!("Total: {} gold. Tax {} gold. You get {} gold.", gold_text(total as u64), gold_text(tax as u64), gold_text((total - tax) as u64)), RESIN);
            c.text(&art.small, x + 16, ty + 26, &format!("You hold {held}."), MUTE);
            if code & STACKABLE == 0 && g.pack.iter().any(|&i| i != 0 && town::plain(i) == code && i != code) {
                c.text(&art.small, x + 200, ty + 26, "Enchantments are wiped when listed.", EMBER);
            }
        }
        let ok = self.ex.qty > 0 && self.ex.price > 0 && (!buy || total <= g.me.gold as i64);
        if buy && total > g.me.gold as i64 {
            c.text(&art.small, x + 16, ty + 26, "Not enough gold.", EMBER);
        }
        if button(c, &art.body, ev, x + w - 216, y + h - 52, 200, 38, "Place offer", ok) || (ok && ev.hit(KEY_ENTER)) {
            let code = if !buy && self.ex.picked != 0 && town::plain(self.ex.picked) == code { self.ex.picked } else { code };
            out.push(TradeReq { op: TR_OFFER, a: self.ex.slot, b: buy as u8, code, qty: self.ex.qty, price: self.ex.price });
            self.ex = Ex::default();
            return;
        }
        if button(c, &art.body, ev, x + 16, y + h - 52, 120, 38, "Back", true) {
            self.ex.mode = Mode::Pick { buy };
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_detail(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, st: &TradeState, out: &mut Vec<TradeReq>) {
        let o = st.offers.get(self.ex.slot as usize).copied().unwrap_or_default();
        if o.code == 0 {
            self.ex.mode = Mode::Slots;
            return;
        }
        c.fill(x + 16, y + 44, 64, 64, 0x060B11);
        c.outline(x + 16, y + 44, 64, 64, LINE);
        if let Some(sprite) = code_icon(art, o.code) {
            c.blit(sprite, x + 48, y + 76, &Look::PLAIN);
        }
        c.text(&art.title, x + 96, y + 44, &code_name(g, o.code), FROST);
        let what = format!("{} {} at {} gold each", if o.buy { "Buying" } else { "Selling" }, o.qty, gold_text(o.price as u64));
        c.text(&art.body, x + 96, y + 82, &what, if o.buy { ACCENT } else { RESIN });
        c.fill(x + 16, y + 130, w - 32, 14, 0x060B11);
        c.fill(x + 16, y + 130, ((w - 32) as u64 * o.done as u64 / o.qty.max(1) as u64) as i32, 14, if o.aborted { 0x8A2A1C } else { 0x3E8A2E });
        let mut ly = y + 156;
        let mut row = |t: String, col: u32| {
            c.text(&art.body, x + 16, ly, &t, col);
            ly += 26;
        };
        row(format!("Traded {} of {}{}", o.done, o.qty, if o.aborted { "  (aborted)" } else { "" }), FROST);
        if o.done > 0 {
            row(format!("Average price {} gold, {} gold in all", gold_text(o.value / o.done as u64), gold_text(o.value)), SOFT);
        }
        row(format!("Waiting to collect: {} gold, {} item{}", gold_text(o.gold), o.items, if o.items == 1 { "" } else { "s" }), HAZE);
        let live = !o.aborted && o.done < o.qty;
        if button(c, &art.body, ev, x + 16, y + 290, 160, 38, "Collect", o.gold > 0 || o.items > 0) {
            out.push(TradeReq { op: TR_COLLECT, a: self.ex.slot, ..TradeReq::default() });
        }
        if button(c, &art.body, ev, x + 190, y + 290, 160, 38, "Abort offer", live) {
            out.push(TradeReq { op: TR_ABORT, a: self.ex.slot, ..TradeReq::default() });
        }
        if button(c, &art.body, ev, x + w - 136, y + 290, 120, 38, "Back", true) {
            self.ex.mode = Mode::Slots;
        }
        if o.items > 0 && o.code & STACKABLE == 0 && g.pack.iter().all(|&i| i != 0) && (item::resource_of(o.code).is_none() || item::id_room(&g.pack, item::base(o.code)) == 0) {
            c.text(&art.small, x + 16, y + 340, "Your pack is full: make room to collect the items.", EMBER);
        }
    }
}

// ---- In the world ----------------------------------------------------------------------------

/// A name over something in the world: small white text with a black outline, centred.
fn tag(c: &mut Canvas, art: &Art, sx: f32, y: i32, text: &str) {
    art.tag(c, sx as i32, y, text, 0xFFFFFF);
}

/// A market stall at a station (0 the Market's, 1 the Shop's), and its name above.
/// Who keeps the Market and the Shop: placeholder characters until Austin draws keeper
/// presets for them (2026-12-11: he preferred keepers to the stall art).
const KEEPERS: [&str; 2] = ["sand-nomad", "class-priest"];

/// The keepers' skin indices, for warming the atlas.
pub fn keeper_skins(content: &lw_shared::content::Content) -> Vec<usize> {
    KEEPERS.iter().filter_map(|id| content.skins.iter().position(|s| s.id == *id)).collect()
}

/// A trader at `at`, turned to face you, with a sign over the head; the Shop's keeper has a
/// green money sign bobbing above.
fn stall(c: &mut Canvas, art: &Art, g: &Game, v: &View, (x, y): (f32, f32), frame: usize, sign: &str, now: f64) {
    let (sx, sy) = v.at(x, y);
    let t = v.tile;
    let skin = g.content.skins.iter().position(|s| s.id == KEEPERS[frame]);
    let head = match (&art.props.keepers[frame], skin) {
        // Austin's stall art: drawn standing on the spot, its top for the sign.
        (Some(p), _) => {
            p.draw(c, 0, sx as i32, (sy + 0.5 * t) as i32, t, 1.0, &Look::PLAIN);
            (sy + 0.5 * t - p.rise() * t) as i32
        }
        (None, skin) => match skin {
        Some(skin) => {
            let mid = art.atlas.body_mid(skin);
            let (mx, my) = g.me_at(1.0);
            let face = crate::game::angle_of(my - y, mx - x);
            c.disc(sx, sy + 0.1 * t, 0.42 * t, 0x000000, 70);
            let top = art.atlas.draw(c, skin, IDLE, face.wrapping_sub(v.angle), At::Time(now), sx as i32, sy as i32 + mid, &Look::PLAIN);
            sy as i32 + mid - top
        }
        None => {
            c.disc(sx, sy, 0.4 * t, if frame == 0 { 0xC42C30 } else { 0x2E8C46 }, 200);
            (sy - 0.6 * t) as i32
        }
        },
    };
    tag(c, art, sx, head - art.tag.line - 2, sign);
}

/// The lobby's stations and the hideout's chests. Called by the world renderer, over the
/// ground and under the characters.
pub fn draw_world(c: &mut Canvas, art: &Art, g: &Game, v: &View) {
    if g.map.in_hideout(g.pos) {
        for k in 0..town::VAULT_CHESTS {
            let at = g.map.chest(k);
            let (x, y) = (at.x as f32 / ONE as f32, at.y as f32 / ONE as f32);
            if !v.sees(x, y) {
                continue;
            }
            let (sx, sy) = v.at(x, y);
            let open = g.map.station_near(g.pos) == Some(Station::Chest(k as u8));
            match &art.props.chest {
                Some(p) => p.draw(c, open as usize, sx as i32, sy as i32, v.tile, 1.0, &Look::PLAIN),
                None => {
                    c.fill((sx - 0.45 * v.tile) as i32, (sy - 0.6 * v.tile) as i32, (0.9 * v.tile) as i32, (0.6 * v.tile) as i32, 0x7A4E26);
                    c.outline((sx - 0.45 * v.tile) as i32, (sy - 0.6 * v.tile) as i32, (0.9 * v.tile) as i32, (0.6 * v.tile) as i32, 0xFFD24A);
                }
            }
            tag(c, art, sx, (sy - 1.3 * v.tile) as i32, "Bank");
        }
        return;
    }
}

/// Pocket Dim's buildings in view (0 the hideout entrance, 1 the Market, 2 the Shop) and
/// where each stands, in tiles. The world renderer sorts them with the characters, so
/// someone behind a stall is drawn behind it.
pub fn lobby_places(g: &Game, v: &View) -> Vec<(u8, f32, f32)> {
    if !g.in_lobby() {
        return Vec::new();
    }
    let l = g.map.lobby();
    [town::HIDEOUT_PORTAL, town::EXCHANGE, town::SHOP]
        .iter()
        .enumerate()
        .map(|(k, &at)| {
            let p = town::station_at(l, at);
            (k as u8, p.x as f32 / ONE as f32, p.y as f32 / ONE as f32)
        })
        .filter(|p| v.sees(p.1, p.2))
        .collect()
}

/// Where a Pocket Dim building meets the ground, below its spot, in pixels (for sorting).
pub fn lobby_base(v: &View) -> f32 {
    0.5 * v.tile
}

/// One of Pocket Dim's buildings (see `lobby_places`) at screen point (`sx`, `sy`).
pub fn draw_lobby(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, k: u8, sx: f32, sy: f32) {
    match k {
        // The way to your hideout: Austin's bunker entrance, else the old violet cave portal.
        0 => {
            if let Some(p) = &art.props.hideout {
                let foot = sy + lobby_base(v);
                p.draw(c, 0, sx as i32, foot as i32, v.tile, 1.0, &Look::PLAIN);
                tag(c, art, sx, (foot - p.rise() * v.tile) as i32 - art.tag.line - 2, "Hideout");
            } else {
                if !art.props.portal(c, sx, sy, v.tile, crate::props::Portal::Hideout, now, None) {
                    c.disc(sx, sy, 0.9 * v.tile, 0x05080C, 150);
                    c.ring(sx, sy, 0.9 * v.tile, 3.0, 0xB57CFF, 256);
                }
                tag(c, art, sx, (sy - 2.8 * v.tile) as i32, "Hideout");
            }
        }
        _ => {
            let p = town::station_at(g.map.lobby(), if k == 1 { town::EXCHANGE } else { town::SHOP });
            let at = (p.x as f32 / ONE as f32, p.y as f32 / ONE as f32);
            stall(c, art, g, v, at, k as usize - 1, if k == 1 { "Market" } else { "Shop" }, now);
        }
    }
}
