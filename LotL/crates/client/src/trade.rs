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
use crate::ui::{button, ACCENT, PAD, EMBER, FROST, HAZE, LINE, MUTE, PANEL_2, RESIN, SOFT};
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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
enum Mode {
    /// The eight offer slots and the market board.
    #[default]
    Slots,
    /// An empty slot was picked: buy or sell? (REV-011: one action per empty slot.)
    Kind,
    /// Choosing what to buy or sell for a slot.
    Pick { buy: bool },
    /// Setting quantity and price.
    Setup { buy: bool },
    /// One offer: progress, collect, abort.
    Detail,
    /// DR-02: the player's own latest fills (`S_MARKET_HISTORY`), newest first.
    History,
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
    /// DR-02: the player has seen "Enchantments will be removed" for this offer and clicked
    /// Place offer again to confirm.
    confirm: bool,
    /// DR-02, the pick screen's rarity filter: buying, the rarity whose books show (0 Common
    /// .. 4 Divine); selling, 0 every rarity held, 1-5 one rarity (Common .. Divine).
    rfilter: u8,
}

/// The Market book a pack item or code belongs to: plain, or with the world's
/// `--market-rarity` switch (DR-02, sent on joining with the crafting switches) with its rarity
/// kept. The server decides; this only groups what the player sees the same way.
fn mkey(g: &Game, code: u64) -> u64 {
    if g.workshop.econ.market_rarity { town::listing(code) } else { town::plain(code) }
}

/// DR-02: the rarity a Market code keeps, when the world keeps rarity on listings and the
/// code is a piece of worn gear; None otherwise (rarity wiped, or not gear).
fn kept_rarity(g: &Game, code: u64) -> Option<u8> {
    let gear = code != 0 && code & STACKABLE == 0 && item::resource_of(code).is_none() && item::item(code).is_some_and(|it| it.slot <= item::RING);
    (g.workshop.econ.market_rarity && gear).then(|| town::listing_rarity(code).min(4))
}

/// The same design at rarity `r`: the book next to `code` in the rarity table.
fn at_rarity(code: u64, r: u8) -> u64 {
    town::plain(code) | item::Mods { rarity: r, ..item::Mods::default() }.pack() & town::RARITY_BITS
}

/// The name of a Market code without the rarity in brackets (cards show rarity on its own).
fn bare_name(g: &Game, code: u64) -> String {
    match kept_rarity(g, code) {
        Some(_) => item::item(code).map_or_else(|| code_name(g, code), |it| it.name()),
        None => code_name(g, code),
    }
}

/// Pack items that would list as `code` and carry enchantments (or are otherwise not the bare
/// listing), and how many list as `code` in all.
fn enchanted_of(g: &Game, code: u64) -> (u32, u32) {
    let same = g.pack.iter().filter(|&&i| i != 0 && mkey(g, i) == code);
    let (mut n, mut all) = (0, 0);
    for &i in same {
        all += 1;
        if i != code {
            n += 1;
        }
    }
    (n, all)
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
        g.pack.iter().filter(|&&i| i != 0 && mkey(g, i) == code).count() as u32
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
    /// A request that spends or moves something, sent and not yet answered (UX-013): when it
    /// went, and what the trade state, gold and pack were then. Any change answers it; none
    /// within `PENDING_SECS` means the server refused it, and the player is told.
    pending: Option<(f64, Option<TradeState>, u64, Vec<item::Gear>)>,
    /// The server's refusal count last seen (`TradeState::refused`); None until the first state.
    refused_seen: Option<u8>,
    /// The bank: the first row showing, the slot being dragged, the mouse last frame, the
    /// last click (slot, when) for double-clicks, and where the window was drawn.
    bank_top: usize,
    bank_drag: Option<usize>,
    bank_down: bool,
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
    /// UX-121: the bank's "X" take-out amount being typed (OSRS style: digits, then an
    /// optional K or M), while Some.
    coin_x: Option<String>,
    /// Enter was pressed in the X field; the bank takes the coins out on its next draw.
    coin_x_enter: bool,
    bank_tab: u8,
    now: f64,
    /// DR-02: Market quotes seen, one per book (the rarity table reads them), the books
    /// still to ask about, and the one asked last (and when).
    quotes: Vec<QuoteRec>,
    sweep: Vec<u64>,
    asked: (u64, f64),
    /// The book the rarity table last asked about by itself.
    swept: u64,
    /// DR-02: the Market just opened (or History was clicked); main asks the server for the
    /// player's fills (`ACT_MARKET_HISTORY`).
    pub want_history: bool,
}

/// How long a sent request may go unanswered before the window says it did not go through.
const PENDING_SECS: f64 = 3.0;

/// Requests that spend gold or move things: one at a time, with a pending state.
fn commits(op: u8) -> bool {
    matches!(op, TR_SHOP_BUY | TR_OFFER | TR_ABORT | TR_COLLECT | TR_VAULT_UPGRADE | TR_COINS)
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
    item::short_gold_u(n)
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
        // DR-02: a listing that keeps its rarity says which book it is.
        Some(it) if g.workshop.econ.market_rarity && it.slot <= item::RING && it.mods.rarity > 0 && code == town::listing(code) => format!("{} ({})", it.name(), item::RARITY_NAMES[it.mods.rarity.min(4) as usize]),
        Some(it) => it.name(),
        None => "?".into(),
    }
}

/// The scale that draws an item icon (`assets::ICON_FIT` px of art) `px` across, never larger.
fn fit_k(px: i32) -> f32 {
    (px as f32 / crate::assets::ICON_FIT as f32).min(1.0)
}

fn code_icon(art: &Art, code: u64) -> Option<&Sprite> {
    // An egg as the inventory draws it: the egg item's icon, made to fill an item cell and
    // centred (the pet sheet's egg is a small sprite anchored at its foot, so in the Shop and
    // Market it came out tiny and low; Austin 2026-12-18, UX-129).
    if let Some(r) = town::egg_of(code) {
        return art.icon(item::egg_item(r));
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

pub(crate) fn coin(c: &mut Canvas, art: &Art, x: i32, y: i32) {
    match art.named_icon("coin") {
        Some(s) => c.blit_scaled(s, x, y, COIN_K, &Look::PLAIN),
        None => {
            c.disc(x as f32, y as f32, 7.0, 0x8A5A10, 256);
            c.disc(x as f32, y as f32, 5.0, 0xFFD24A, 256);
        }
    }
}

/// What a sensible price is when nothing has traded yet: where the server's guide starts
/// (`pricing::initial_guide`, the day-zero baseline table).
fn fallback_price(g: &Game, code: u64) -> u64 {
    lw_shared::pricing::initial_guide(code, &g.content.dungeons).max(1) as u64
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
        // DR-02 `market@buy=R`: once the Market is open, the buy screen for the first weapon in
        // the catalogue at rarity R (the rarity chips show under `--market-rarity`).
        let (want, buy_at) = want.split_once("@buy=").map_or((want, None), |(w, r)| (w, r.parse::<u8>().ok()));
        if let (Some(r), true) = (buy_at, self.market_open() && g.trade.is_some()) {
            if self.ex.mode == Mode::Slots {
                let code = town::catalogue().into_iter().find(|&c| c & STACKABLE == 0 && item::item(c).is_some_and(|it| it.slot == item::WEAPON)).unwrap_or(0);
                let code = town::listing(code | item::Mods { rarity: r.min(4), ..item::Mods::default() }.pack());
                self.ex = Ex { mode: Mode::Setup { buy: true }, slot: 0, code, qty: 1, ..Ex::default() };
            }
            return (None, None);
        }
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
        // DR-02: Esc closes the enchantment confirmation first, not the Market.
        if self.ex.confirm {
            self.ex.confirm = false;
            return true;
        }
        if self.bank_typing || self.coin_x.is_some() {
            self.bank_typing = false;
            self.coin_x = None;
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

    /// The bank's search box has the keyboard.
    pub fn typing(&self) -> bool {
        self.bank_typing || self.coin_x.is_some()
    }

    /// While the bank's search box has the keyboard, typing goes there and the game sees no
    /// keys (no walking, no hotkeys), as with chat. Enter or Esc lets go.
    pub fn keys(&mut self, ev: &mut Events) {
        if !self.bank_open() {
            self.bank_typing = false;
            self.coin_x = None;
            return;
        }
        if let Some(x) = self.coin_x.as_mut() {
            for &ch in &ev.text {
                let ch = ch.to_ascii_uppercase();
                let has_unit = x.ends_with('K') || x.ends_with('M');
                if ch.is_ascii_digit() && !has_unit && x.len() < 10 {
                    x.push(ch);
                } else if (ch == 'K' || ch == 'M') && !has_unit && !x.is_empty() {
                    x.push(ch);
                }
            }
            if ev.hit(KEY_BACK) {
                x.pop();
            }
            if ev.hit(KEY_ENTER) {
                self.coin_x_enter = true;
            }
            if ev.hit(KEY_ESC) {
                self.coin_x = None;
            }
            ev.keys = [false; 256];
            ev.pressed.clear();
            ev.text.clear();
            return;
        }
        if !self.bank_typing {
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
        Some(TradeReq::bank(TR_VAULT, k as u16, 255))
    }

    /// Is the Market window open?
    pub fn market_open(&self) -> bool {
        matches!(self.open, Some(Window::Exchange))
    }

    /// A pack item clicked at the Market: straight to a sell offer for it (and every other one
    /// like it), in the first free offer slot.
    pub fn sell_from_pack(&mut self, g: &Game, pack: u8) -> Option<TradeReq> {
        let it = *g.pack.get(pack as usize).filter(|&&v| v != 0)?;
        let code = mkey(g, it);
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
        Some(TradeReq::bank(TR_VAULT_WEAR, slot as u16, worn as u16))
    }

    /// Draw what is carried out of the bank (called last in the frame).
    pub fn carried(&self, c: &mut Canvas, art: &Art, ev: &Events) {
        if let Some((code, ok)) = self.carry {
            crate::ui::drag_ghost(c, code_icon(art, code), ev.mouse, ok);
        }
    }

    pub fn drop_into_bank(&self, pack: u8) -> TradeReq {
        let slot = self.bank_hover.map_or(lw_shared::town::BANK_FREE, |k| k as u16);
        TradeReq { qty: 1, ..TradeReq::bank(TR_VAULT, slot, pack as u16) }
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
        // Austin (2026-12-13): gold always as a short label (15K, 500K, 10M), never a long number.
        let (_, color) = item::coin_label(gold.min(i64::MAX as u64) as i64);
        let text = item::short_gold_u(gold);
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
                crate::ui::space_prompt(c, art, ev, view_w, p);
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
            Some(Window::Exchange) => {
                if !was_bank && g.workshop.econ.market_rarity {
                    self.want_history = true;
                }
                self.exchange(c, art, g, ev, view_w, &mut out)
            }
            None => {}
        }
        self.settle(c, art, g, view_w, now, &mut out);
        out
    }

    /// The pending request (UX-013): answered when anything it could change has changed;
    /// while it waits, a second spend is held back (no double buys) and "Sending..." shows;
    /// past `PENDING_SECS` the player is told it did not go through.
    fn settle(&mut self, c: &mut Canvas, art: &Art, g: &Game, view_w: i32, now: f64, out: &mut Vec<TradeReq>) {
        // The server says why it refused something (REV-016): that is the answer.
        if let Some(t) = &g.trade {
            let (why, seq) = t.refused;
            if self.refused_seen.is_some_and(|s| s != seq) && why != 0 {
                self.note = Some((town::refusal_text(why), now));
                self.pending = None;
            }
            self.refused_seen = Some(seq);
        }
        if let Some((at, trade, gold, pack)) = &self.pending {
            if *trade != g.trade || *gold != g.me.gold || pack[..] != g.pack[..] {
                self.pending = None;
            } else if now - at > PENDING_SECS || self.open.is_none() {
                if self.open.is_some() {
                    self.note = Some(("No answer from the server. Try again.".into(), now));
                }
                self.pending = None;
            }
        }
        if self.pending.is_some() {
            out.retain(|r| !commits(r.op));
        } else if out.iter().any(|r| commits(r.op)) {
            self.pending = Some((now, g.trade.clone(), g.me.gold, g.pack.to_vec()));
        }
        // The answer, over every window: "Sending..." while waiting, then why it was refused.
        let shown = if self.pending.is_some() { Some(("Sending...".to_string(), SOFT)) } else { self.note.as_ref().filter(|(_, at)| now - at < 3.0).map(|(m, _)| (m.clone(), EMBER)) };
        if let Some((msg, col)) = shown {
            let tw = art.body.width(&msg) + 32;
            let (x, y) = ((view_w - tw) / 2, 54);
            crate::skin::boxed(c, x, y, tw, 34);
            c.text(&art.body, x + PAD, y + 5, &msg, col);
        }
    }

    fn frame_box(&mut self, c: &mut Canvas, art: &Art, ev: &Events, view_w: i32, w: i32, h: i32, title: &str) -> (i32, i32, bool) {
        let (x, y) = ((view_w - w) / 2, ((c.h as i32 - h) / 2 - 20).max(50));
        let close = crate::ui::window(c, art, ev, x, y, w, h, title, ACCENT);
        self.busy |= inside(ev, x, y, w, h);
        (x, y, close)
    }

    fn tooltip(c: &mut Canvas, art: &Art, ev: &Events, lines: &[(String, u32)]) {
        crate::ui::lines_tip(c, art, ev.mouse.0 + 16, ev.mouse.1 + 12, lines);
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
        let (w, h) = (COLS as i32 * pitch + 2 * PAD + 14, 44 + BAR + shown as i32 * pitch + 4 + COIN_ROW + 8 + crate::ui::ACTION_H + 14);
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Bank");
        self.bank_rect = Some((x, y, w, h));
        if close {
            self.esc();
            return;
        }
        let Some(st) = &g.trade else {
            c.text(&art.small, x + PAD, y + 52, "Opening...", MUTE);
            return;
        };
        let size = st.vault.len();
        let used = st.vault.iter().filter(|&&v| v != 0).count();
        let t = format!("{used} / {size}");

        // Search, how full it is, sort, and the category filters.
        let (tx, ty) = (x + PAD, y + 40);
        c.text(&art.small, x + w - PAD - crate::ui::ROW_W - 12 - art.small.width(&t), ty + (28 - art.small.line) / 2, &t, if used == size { EMBER } else { SOFT });
        let sw = 230;
        skin_slot(c, tx, ty, sw, 28, self.bank_typing);
        let shown_text = if self.bank_search.is_empty() && !self.bank_typing { "Search..." } else { self.bank_search.as_str() };
        let tw = c.text(&art.small, tx + 8, ty + (28 - art.small.line) / 2, shown_text, if self.bank_search.is_empty() { MUTE } else { FROST });
        if self.bank_typing && (self.now * 2.0) as i64 % 2 == 0 {
            c.fill(tx + 10 + if self.bank_search.is_empty() { 0 } else { tw }, ty + 7, 2, 16, ACCENT);
        }
        if ev.click {
            self.bank_typing = inside(ev, tx, ty, sw, 28);
        }
        if !self.bank_search.is_empty() && button(c, &art.small, ev, tx + sw - 26, ty + 3, 22, 24, "x", true) {
            self.bank_search.clear();
            self.bank_typing = false;
        }
        if crate::ui::button_why(c, &art.small, ev, x + w - PAD - crate::ui::ROW_W, ty, crate::ui::ROW_W, 28, "Sort", (!st.vault.iter().any(|&v| v != 0)).then_some("The bank is empty")) {
            out.push(TradeReq { op: TR_VAULT_SORT, ..TradeReq::default() });
        }
        // Category tabs: equal widths across the window.
        let n = BANK_TABS.len() as i32;
        let tbw = (w - 2 * PAD - (n - 1) * 6) / n;
        for (i, name) in BANK_TABS.iter().enumerate() {
            let on = self.bank_tab == i as u8;
            if crate::ui::toggle(c, &art.small, ev, tx + i as i32 * (tbw + 6), ty + 38, tbw, 28, name, on, true) && !on {
                self.bank_tab = i as u8;
                self.bank_top = 0;
            }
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
        let (gx, gy) = (x + PAD, y + 44 + BAR);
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
                // The next row of slots, each sunk, faded and padlocked: "more room here, once
                // bought" without a bar of text (UI-007).
                for col in 0..COLS {
                    let sx = gx + col as i32 * pitch;
                    crate::skin::slot(c, sx, sy, s, s, false);
                    c.shade(sx + 2, sy + 2, s - 4, s - 4, 0x000000, 90);
                    crate::ui::lock_icon(c, sx + (s - 9) / 2, sy + (s - 11) / 2, crate::ui::DIM);
                }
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
        // The scroll bar, when there is more than one screen of rows: wheel or drag (UX-122).
        // Only a press that begins on the bar scrolls: an item carried over it (from the bank
        // or the inventory, the button already down) leaves it alone.
        let (bx, by, bh) = (x + w - 22, gy, ROWS as i32 * pitch - 6);
        self.bank_top = crate::ui::scroll_bar(c, ev, 0xBA4C, bx, by, 8, bh, self.bank_top as i32, top_max as i32, ROWS as i32, rows as i32, self.bank_drag.is_none()) as usize;
        self.bank_hover = hover;

        // Mouse: drag within the bank to rearrange, onto your inventory to take out;
        // double-click takes out to the first free pack slot.
        let released = self.bank_down && !ev.lmb;
        self.bank_down = ev.lmb;
        if ev.click {
            if let Some(k) = hover.filter(|&k| st.vault[k] != 0) {
                if self.bank_click.0 == k && self.now - self.bank_click.1 < 0.35 {
                    out.push(TradeReq::bank(TR_VAULT, k as u16, 255));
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
                    (Some(to), _) if to != from => out.push(TradeReq::bank(TR_VAULT_SWAP, from as u16, to as u16)),
                    (None, Some(p)) => out.push(TradeReq::bank(TR_VAULT, from as u16, p as u16)),
                    // Onto a worn slot: wear it, and what was worn goes into the bank.
                    (None, None) if self.worn_hover.is_some() => out.push(TradeReq::bank(TR_VAULT_WEAR, from as u16, self.worn_hover.unwrap_or(0) as u16)),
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
        c.text(&art.body, gx + s + 12, cy + 6, &format!("{} gold", gold_text(st.bank as u64)), RESIN);
        c.text(&art.small, gx + s + 12, cy + 30, "Take out", MUTE);
        // Take out (UX-121, Austin 2026-12-18): All, or X to type an amount. Fixed chips,
        // right-aligned; while typing, the field sits left of them and X becomes Take.
        const CHIP: i32 = 52;
        let empty = (st.bank == 0).then_some("No coins in the bank");
        let mut bx = x + w - PAD - CHIP;
        if crate::ui::button_why(c, &art.small, ev, bx, cy + 14, CHIP, crate::ui::ROW_H, "All", empty) {
            out.push(TradeReq { op: TR_COINS, code: 0, ..TradeReq::default() });
            self.coin_x = None;
        }
        bx -= CHIP + 6;
        let typed = self.coin_x.as_deref().and_then(parse_amount);
        let take_now = std::mem::take(&mut self.coin_x_enter);
        if self.coin_x.is_some() {
            if crate::ui::button_why(c, &art.small, ev, bx, cy + 14, CHIP, crate::ui::ROW_H, "Take", typed.is_none().then_some("Type an amount")) || take_now {
                if let Some(n) = typed {
                    out.push(TradeReq { op: TR_COINS, code: n, ..TradeReq::default() });
                    self.coin_x = None;
                }
            }
            const FW: i32 = 96;
            let fx = bx - 6 - FW;
            skin_slot(c, fx, cy + 14, FW, crate::ui::ROW_H, true);
            let t = self.coin_x.as_deref().unwrap_or("");
            let ty = cy + 14 + (crate::ui::ROW_H - art.small.line) / 2;
            c.text(&art.small, fx + 8, ty, t, RESIN);
            if (self.now * 2.0) as i64 % 2 == 0 {
                c.fill(fx + 8 + art.small.width(t) + 1, ty, 1, art.small.line, RESIN);
            }
            if ev.click && !inside(ev, fx, cy + 14, bx + CHIP - fx, crate::ui::ROW_H) && !inside(ev, x + w - PAD - CHIP, cy + 14, CHIP, crate::ui::ROW_H) {
                self.coin_x = None;
            }
        } else if crate::ui::button_why(c, &art.small, ev, bx, cy + 14, CHIP, crate::ui::ROW_H, "X", empty) {
            self.coin_x = Some(String::new());
            self.bank_typing = false;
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
        // Footer: growing the bank. What it gives and costs on the left, a fixed button right.
        let fy = cy + COIN_ROW + 8;
        c.fill(x + 10, fy - 10, w - 20, 1, LINE);
        let (aw, ah) = (crate::ui::ACTION_W, crate::ui::ACTION_H);
        let mid = fy + (ah - art.small.line) / 2;
        if size < town::VAULT_MAX {
            let afford = g.gold() >= town::VAULT_UPGRADE_PRICE;
            let what = format!("+{} slots for {} gold", (town::VAULT_MAX - size).min(town::VAULT_STEP), gold_text(town::VAULT_UPGRADE_PRICE as u64));
            c.text(&art.small, x + PAD, mid, &what, SOFT);
            if !afford {
                let t = "Not enough gold";
                c.text(&art.small, x + w - PAD - aw - 12 - art.small.width(t), mid, t, EMBER);
            }
            if crate::ui::button_why_primary(c, &art.small, ev, x + w - PAD - aw, fy, aw, ah, "Upgrade bank", (!afford).then_some("Not enough gold")) {
                out.push(TradeReq { op: TR_VAULT_UPGRADE, ..TradeReq::default() });
            }
        } else {
            c.text(&art.small, x + PAD, mid, "Your bank is as big as it gets.", SOFT);
        }
        if let Some(k) = hover.filter(|&k| st.vault[k] != 0 && self.bank_drag.is_none()) {
            self.tip = crate::ui::item_tip(g, st.vault[k]);
        }
    }

    // ---- Buying gold ------------------------------------------------------------------------

    /// The gold packs in a given area (the Rewards hub's Shop tab): three cards a row, fixed
    /// card size, the price as each card's button. Returns purchase requests.
    pub fn gold_panel(&mut self, c: &mut Canvas, art: &Art, ev: &Events, (x, y, w, h): (i32, i32, i32, i32)) -> Vec<TradeReq> {
        let mut out = Vec::new();
        let (cw, ch, gap) = (196, 188, 14);
        let x0 = x + (w - (cw * 3 + gap * 2)) / 2;
        for (i, p) in town::GOLD_PACKS.iter().enumerate() {
            let (bx, by) = (x0 + (i as i32 % 3) * (cw + gap), y + (i as i32 / 3) * (ch + gap));
            let hot = inside(ev, bx, by, cw, ch);
            crate::skin::slot(c, bx, by, cw, ch, hot);
            c.text(&art.body, bx + (cw - art.body.width(p.name)) / 2, by + 12, p.name, 0xFFD24A);
            // One family of coin art for every pack (Austin 2026-12-16: mixed pouch, chest and
            // prop styles looked odd): the coin-stack pictures, a bigger pile for a bigger pack.
            const STACKS: [i64; 6] = [1, 100, 10_000, 100_000, 1_000_000, 1_000_000];
            const SIZE: [i32; 6] = [40, 46, 50, 54, 58, 62];
            let (cx, cy) = (bx + cw / 2, by + 66);
            match art.icon(lw_shared::item::coins(STACKS[i.min(5)])) {
                Some(sp) => c.blit_scaled(sp, cx, cy, SIZE[i.min(5)] as f32 / sp.w.max(sp.h).max(1) as f32, &Look::PLAIN),
                None => coin_at(c, art, cx, cy, 1.9 + 0.2 * i as f32),
            }
            let amount = gold_text(p.gold as u64);
            c.text(&art.body, bx + (cw - art.body.width(&amount)) / 2, by + 98, &amount, FROST);
            c.text(&art.small, bx + (cw - art.small.width("Gold")) / 2, by + 120, "Gold", MUTE);
            let price = format!("${}.{:02}", p.cents / 100, p.cents % 100);
            if button(c, &art.body, ev, bx + (cw - crate::ui::ACTION_W) / 2, by + ch - 42, crate::ui::ACTION_W, 32, &price, true) {
                out.push(TradeReq { op: TR_BUY_GOLD, a: i as u8, ..TradeReq::default() });
            }
        }
        let _ = h;
        out
    }

    // ---- The shop ---------------------------------------------------------------------------

    fn shop(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, out: &mut Vec<TradeReq>) {
        use crate::ui::{clip_text, toggle, ACTION_H, ACTION_W, TITLE_H};
        const TABS: [&str; 7] = ["Potions", "Weapons", "Abilities", "Armour", "Rings", "Keys", "Other"];
        // A store: category tabs, a card grid on the left, the chosen item on the right.
        const COLS: usize = 6;
        const ROWS: usize = 3;
        const CARD: (i32, i32) = (64, 80);
        const GAP: i32 = crate::ui::SP_S;
        const SIDE: i32 = 220;
        let small = &art.small;
        let (w, h) = (700, 392);
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Shop");
        self.shop_rect = Some((x, y, w, h));
        if close {
            self.open = None;
            return;
        }
        let gold = format!("{} gold", gold_text(g.me.gold));
        coin(c, art, x + w - 44 - small.width(&gold) - 14, y + 14 + small.line / 2);
        crate::ui::title_note(c, art, x, y, w, &gold, RESIN);
        let bank = g.gold();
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
        let ty = y + TITLE_H + 8;
        let tw = (w - 2 * PAD - 6 * GAP) / 7;
        for (i, t) in TABS.iter().enumerate() {
            if toggle(c, small, ev, x + PAD + i as i32 * (tw + GAP), ty, tw, 28, t, self.shop_tab == i as u8, true) && self.shop_tab != i as u8 {
                self.shop_tab = i as u8;
                self.shop_top = 0;
            }
        }
        let gear_tab = (1..=3).contains(&self.shop_tab);
        let list: Vec<u64> = town::shop_catalogue(&g.content.dungeons)
            .into_iter()
            .filter(|&code| tab_of(code) == self.shop_tab)
            .filter(|&code| !gear_tab || self.shop_all || item::item(code).is_some_and(|it| it.fits(g.class, it.slot)))
            .collect();
        // The list's header row: how many, and the class filter on gear tabs.
        let (gx, gw) = (x + PAD, COLS as i32 * (CARD.0 + GAP) - GAP);
        let hy = ty + 38;
        if gear_tab && toggle(c, small, ev, gx + gw - 110, hy, 110, 24, "All classes", self.shop_all, true) {
            self.shop_all = !self.shop_all;
            self.shop_top = 0;
        }
        let rows = list.len().div_ceil(COLS);
        let top_max = rows.saturating_sub(ROWS);
        self.shop_top = self.shop_top.min(top_max);
        let gy = hy + 32;
        let mut hover = None;
        for (n, &code) in list.iter().enumerate().skip(self.shop_top * COLS).take(ROWS * COLS) {
            let k = n - self.shop_top * COLS;
            let (bx, by) = (gx + (k % COLS) as i32 * (CARD.0 + GAP), gy + (k / COLS) as i32 * (CARD.1 + GAP));
            let Some(each) = town::shop_cost(code, &g.content.dungeons) else { continue };
            let picked = self.shop_pick == code;
            let hot = inside(ev, bx, by, CARD.0, CARD.1);
            c.fill(bx, by, CARD.0, CARD.1, if picked { 0x163247 } else if hot { PANEL_2 } else { 0x0C151F });
            c.outline(bx, by, CARD.0, CARD.1, if picked || hot { ACCENT } else { LINE });
            if let Some(sprite) = code_icon(art, code) {
                c.blit_scaled(sprite, bx + CARD.0 / 2, by + 30, fit_k(40), &Look::PLAIN);
            }
            // Price on a dark foot; red when you can't afford it, with no other change.
            c.fill(bx + 1, by + CARD.1 - 22, CARD.0 - 2, 21, 0x070D14);
            let p = gold_text(each as u64);
            c.text(small, bx + (CARD.0 - small.width(&p)) / 2, by + CARD.1 - 22 + (21 - small.line) / 2, &p, if bank >= each { RESIN } else { EMBER });
            if hot {
                hover = Some(code);
                if ev.click {
                    self.shop_pick = code;
                }
            }
        }
        if list.is_empty() {
            let t = "Nothing in this category";
            c.text(small, gx + (gw - small.width(t)) / 2, gy + 100, t, MUTE);
        }
        // The scroll bar: wheel or drag (UX-122, Austin 2026-12-18: only the wheel worked).
        let (bx, by, bh) = (gx + gw + 6, gy, ROWS as i32 * (CARD.1 + GAP) - GAP);
        self.shop_top = crate::ui::scroll_bar(c, ev, 0x5409, bx, by, 6, bh, self.shop_top as i32, top_max as i32, ROWS as i32, rows as i32, true) as usize;
        // The chosen item.
        let (sx, sy, sh) = (x + w - PAD - SIDE, hy, y + h - PAD - hy);
        c.fill(sx, sy, SIDE, sh, 0x0C151F);
        c.outline(sx, sy, SIDE, sh, LINE);
        match town::shop_cost(self.shop_pick, &g.content.dungeons).filter(|_| list.contains(&self.shop_pick)) {
            Some(each) => {
                let code = self.shop_pick;
                // The item as its tooltip describes it (Austin 2026-12-16: the pane showed only
                // a name and a price): picture, name, kind line, price, then what it does.
                skin_slot(c, sx + (SIDE - 64) / 2, sy + 12, 64, 64, false);
                if let Some(sprite) = code_icon(art, code) {
                    c.blit_scaled(sprite, sx + SIDE / 2, sy + 44, fit_k(52), &Look::PLAIN);
                }
                let tip = crate::ui::item_tip(g, code);
                let name = clip_text(&art.body, &tip.as_ref().map_or_else(|| code_name(g, code), |t| t.name.clone()), SIDE - 20);
                c.text(&art.body, sx + (SIDE - art.body.width(&name)) / 2, sy + 84, &name, tip.as_ref().map_or(FROST, |t| t.name_col));
                let mut ly = sy + 108;
                if let Some(sub) = tip.as_ref().map(|t| t.sub.clone()).filter(|t| !t.is_empty()) {
                    let sub = clip_text(small, &sub, SIDE - 20);
                    c.text(small, sx + (SIDE - small.width(&sub)) / 2, ly, &sub, MUTE);
                    ly += small.line + 2;
                }
                let price = format!("{} gold", gold_text(each as u64));
                let pw = small.width(&price) + 16;
                coin(c, art, sx + (SIDE - pw) / 2 + 6, ly + small.line / 2);
                c.text(small, sx + (SIDE - pw) / 2 + 16, ly, &price, if bank >= each { RESIN } else { EMBER });
                ly += small.line + 8;
                let consumable_rows = if code & STACKABLE != 0 || item::consumable_of(code).is_some() { 2 } else { 1 };
                let bottom = sy + sh - 12 - consumable_rows * (ACTION_H + 8);
                c.fill(sx + 12, ly - 4, SIDE - 24, 1, LINE);
                'lines: for (t, col) in tip.map(|t| t.lines).unwrap_or_default() {
                    if t == crate::ui::TIP_RULE {
                        ly += 4;
                        continue;
                    }
                    for l in crate::ui::wrap(small, &t, SIDE - 24) {
                        if ly + small.line > bottom {
                            break 'lines;
                        }
                        c.text(small, sx + 12, ly, &l, col);
                        ly += small.line;
                    }
                }
                let consumable = code & STACKABLE != 0 || item::consumable_of(code).is_some();
                let bx = sx + (SIDE - ACTION_W) / 2;
                let mut by = sy + sh - 12 - ACTION_H;
                if consumable {
                    if crate::ui::button_why(c, small, ev, bx, by, ACTION_W, ACTION_H, &format!("Buy 10 ({})", gold_text(each as u64 * 10)), (bank < each * 10).then_some("Not enough gold")) {
                        out.push(TradeReq { op: TR_SHOP_BUY, code, qty: 10, ..TradeReq::default() });
                    }
                    by -= ACTION_H + 8;
                }
                if crate::ui::button_why_primary(c, small, ev, bx, by, ACTION_W, ACTION_H, "Buy", (bank < each).then_some("Not enough gold")) {
                    out.push(TradeReq { op: TR_SHOP_BUY, code, qty: 1, ..TradeReq::default() });
                }
            }
            None => {
                let t = "Choose an item";
                c.text(small, sx + (SIDE - small.width(t)) / 2, sy + sh / 2 - small.line / 2, t, MUTE);
            }
        }
        if let Some(code) = hover {
            self.tip = crate::ui::item_tip(g, code);
        }
    }

    // ---- The Market -----------------------------------------------------------------------

    fn exchange(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32, out: &mut Vec<TradeReq>) {
        // DR-02: the rarity table needs a little more height (flag on only).
        let (w, h) = (700, if g.workshop.econ.market_rarity { 488 } else { 456 });
        let (x, y, close) = self.frame_box(c, art, ev, view_w, w, h, "Market");
        if close {
            self.open = None;
            return;
        }
        // Gold to spend (bank and carried) as a short label beside the close button.
        let gold = format!("{} gold", gold_text(g.me.gold));
        coin(c, art, x + w - 44 - art.small.width(&gold) - 14, y + 14 + art.small.line / 2);
        crate::ui::title_note(c, art, x, y, w, &gold, RESIN);
        let Some(st) = g.trade.clone() else {
            c.text(&art.small, x + PAD, y + crate::ui::TITLE_H + 12, "Opening...", MUTE);
            return;
        };
        match self.ex.mode {
            Mode::Slots => self.ex_slots(c, art, g, ev, x, y, w, h, &st, out),
            Mode::Kind => self.ex_kind(c, art, ev, x, y, w, h),
            Mode::Pick { buy } => self.ex_pick(c, art, g, ev, x, y, w, h, buy, out),
            Mode::Setup { buy } => self.ex_setup(c, art, g, ev, x, y, w, h, buy, &st, out),
            Mode::Detail => self.ex_detail(c, art, g, ev, x, y, w, h, &st, out),
            Mode::History => self.ex_history(c, art, g, ev, x, y, w, h),
        }
        self.sweep_quotes(&st, out);
    }

    /// DR-02: keep every quote seen (one per book), and ask about the books queued in
    /// `sweep` one at a time: the server watches one book per player, so each answer comes
    /// before the next question (or after a second, if none comes).
    fn sweep_quotes(&mut self, st: &TradeState, out: &mut Vec<TradeReq>) {
        if st.quote.code != 0 {
            match self.quotes.iter_mut().find(|q| q.code == st.quote.code) {
                Some(q) => *q = st.quote,
                None => {
                    if self.quotes.len() >= 64 {
                        self.quotes.remove(0);
                    }
                    self.quotes.push(st.quote);
                }
            }
        }
        let answered = self.asked.0 == 0 || st.quote.code == self.asked.0 || self.now - self.asked.1 > 1.0;
        if answered && !self.sweep.is_empty() {
            let next = self.sweep.remove(0);
            self.asked = (next, self.now);
            out.push(TradeReq { op: TR_QUOTE, code: next, ..TradeReq::default() });
        }
    }

    /// The quote last seen for a book.
    fn quote_of(&self, code: u64) -> Option<QuoteRec> {
        self.quotes.iter().find(|q| q.code == code).copied()
    }

    /// Ask about `code`: under DR-02 gear, every rarity of it too (the table), ending on
    /// `code` so the server keeps watching the one being set up.
    fn ask_quotes(&mut self, g: &Game, code: u64, out: &mut Vec<TradeReq>) {
        match kept_rarity(g, code) {
            Some(r) => {
                self.sweep = std::iter::once(code).chain((0..5u8).filter(|&k| k != r).map(|k| at_rarity(code, k))).chain(std::iter::once(code)).collect();
                self.asked = (0, self.now);
            }
            None => {
                self.sweep.clear();
                out.push(TradeReq { op: TR_QUOTE, code, ..TradeReq::default() });
            }
        }
    }

    /// The Market window's footer: a rule, then a fixed button at the left and/or right.
    fn ex_footer(c: &mut Canvas, x: i32, y: i32, w: i32, h: i32) -> i32 {
        c.fill(x + 10, y + h - 52, w - 20, 1, LINE);
        y + h - 42
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_slots(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, st: &TradeState, out: &mut Vec<TradeReq>) {
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let small = &art.small;
        let (bw, bh) = ((w - 2 * PAD - 3 * 10) / 4, 112);
        let mut tip = None;
        for slot in 0..OFFER_SLOTS {
            let (bx, by) = (x + PAD + (slot as i32 % 4) * (bw + 10), y + TITLE_H + 8 + (slot as i32 / 4) * (bh + 8));
            let o = st.offers.get(slot).copied().unwrap_or_default();
            let hot = inside(ev, bx, by, bw, bh);
            if o.code == 0 {
                // Empty: a recessed well that invites one action, "+ New offer" (UI-007: empty
                // slots sink, offers stand up as cards; no "Slot N" noise).
                crate::skin::slot(c, bx, by, bw, bh, hot);
                let (px, py) = (bx + bw / 2, by + 46);
                let col = if hot { FROST } else { MUTE };
                c.fill(px - 9, py - 1, 18, 2, col);
                c.fill(px - 1, py - 9, 2, 18, col);
                let t = "New offer";
                c.text(small, bx + (bw - small.width(t)) / 2, by + 66, t, if hot { FROST } else { MUTE });
                if hot && ev.click {
                    crate::audio::ui("click");
                    self.ex = Ex { mode: Mode::Kind, slot: slot as u8, ..Ex::default() };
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
            // An offer is a raised card with its state's colour down the left edge (the word
            // says it too, so colour is never the only cue).
            crate::skin::get().frame(c, if hot { crate::skin::Frame::ButtonHot } else { crate::skin::Frame::Button }, bx, by, bw, bh);
            c.fill(bx + 3, by + 8, 2, bh - 16, col);
            c.text(small, bx + 10, by + 8, state, col);
            let collect = o.gold > 0 || o.items > 0;
            if collect {
                // A dot and the word: something waits here.
                // DR-02 cards carry the rarity at the top right: the dot follows the state.
                let dx = if kept_rarity(g, o.code).is_some() { bx + 10 + small.width(state) + 10 } else { bx + bw - 12 };
                c.disc(dx as f32, (by + 8 + small.line / 2) as f32, 3.5, HAZE, 256);
            }
            skin_slot(c, bx + 10, by + 30, 40, 40, false);
            // DR-02: a listing that keeps its rarity says so on its card: a rim in the rarity's
            // colour round the picture and the rarity's name under the price.
            let kept = kept_rarity(g, o.code);
            if let Some(r) = kept.filter(|&r| r > 0) {
                c.outline(bx + 11, by + 31, 38, 38, item::RARITY_COLORS[r as usize]);
            }
            if let Some(sprite) = code_icon(art, o.code) {
                c.blit_scaled(sprite, bx + 30, by + 50, fit_k(34), &Look::PLAIN);
            }
            let name = code_name(g, o.code);
            c.text(small, bx + 58, by + 32, &crate::ui::clip_text(small, &bare_name(g, o.code), bw - 66), FROST);
            c.text(small, bx + 58, by + 50, &format!("{} ea", gold_text(o.price as u64)), RESIN);
            if let Some(r) = kept {
                let label = item::RARITY_NAMES[r as usize];
                c.text(small, bx + bw - 10 - small.width(label), by + 8, label, item::RARITY_COLORS[r as usize]);
            }
            let (py, pw) = (by + 80, bw - 20);
            crate::skin::get().bar(c, small, bx + 10, py, pw, 6, o.done, o.qty.max(1), if o.aborted { 0x8A2A1C } else if done { 0x3E8A2E } else { 0xC8A030 }, "");
            c.text(small, bx + 10, py + 10, &format!("{}/{}", count_label(o.done), count_label(o.qty)), SOFT);
            if collect {
                c.text(small, bx + bw - 10 - small.width("Collect"), py + 10, "Collect", HAZE);
            }
            if hot {
                tip = Some(name);
                if ev.click {
                    self.ex.mode = Mode::Detail;
                    self.ex.slot = slot as u8;
                }
            }
        }
        let fy = Self::ex_footer(c, x, y, w, h);
        let waiting = st.offers.iter().any(|o| o.gold > 0 || o.items > 0);
        if crate::ui::button_why_primary(c, small, ev, x + w - PAD - ACTION_W, fy, ACTION_W, ACTION_H, "Collect all", (!waiting).then_some("Nothing to collect")) {
            out.push(TradeReq { op: TR_COLLECT, a: 255, ..TradeReq::default() });
        }
        // DR-02: History (the player's own fills) at the footer's left, the hint after it.
        let mut hx = x + PAD;
        if g.workshop.econ.market_rarity {
            if button(c, small, ev, hx, fy, ACTION_W, ACTION_H, "History", true) {
                self.ex.mode = Mode::History;
                self.want_history = true;
            }
            hx += ACTION_W + crate::ui::SP_L;
        }
        let _ = hx;
        if let Some(t) = tip {
            Self::tooltip(c, art, ev, &[(t, FROST)]);
        }
    }

    /// Buy or sell, for the empty slot picked: two large choices, Back in the footer.
    #[allow(clippy::too_many_arguments)]
    fn ex_kind(&mut self, c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, h: i32) {
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let small = &art.small;
        c.text(small, x + PAD, y + TITLE_H + 8, &format!("Slot {}  -  new offer", self.ex.slot + 1), SOFT);
        let (cw, ch) = (240, 150);
        let cy = y + TITLE_H + 40 + (h - TITLE_H - 40 - 60 - ch) / 2;
        for (i, (title, line, buy, col)) in [("Buy", "Offer gold for an item", true, ACCENT), ("Sell", "List an item from your pack", false, RESIN)].into_iter().enumerate() {
            let cx = x + w / 2 - cw - 8 + i as i32 * (cw + 16);
            let hot = inside(ev, cx, cy, cw, ch);
            c.fill(cx, cy, cw, ch, if hot { PANEL_2 } else { 0x0C151F });
            c.outline(cx, cy, cw, ch, if hot { col } else { LINE });
            let _ = line;
            c.text(&art.body, cx + (cw - art.body.width(title)) / 2, cy + (ch - art.body.line) / 2, title, if hot { FROST } else { SOFT });
            if hot && ev.click {
                crate::audio::ui("click");
                self.ex = Ex { mode: Mode::Pick { buy }, slot: self.ex.slot, ..Ex::default() };
            }
        }
        let fy = Self::ex_footer(c, x, y, w, h);
        if button(c, small, ev, x + PAD, fy, ACTION_W, ACTION_H, "Back", true) {
            self.ex.mode = Mode::Slots;
        }
    }

    /// DR-02: a row of rarity chips, each with a pip in its rarity's colour. With `all`, the
    /// first chip is "All" (0) and the rarities are 1-5; without, the rarities are 0-4.
    /// Returns the chip clicked.
    #[allow(clippy::too_many_arguments)]
    fn rarity_chips(c: &mut Canvas, small: &lw_draw::gfx::Font, ev: &Events, x: i32, y: i32, w: i32, all: bool, on: u8) -> Option<u8> {
        let n = 5 + all as i32;
        let cw = (w - (n - 1) * 6) / n;
        let mut hit = None;
        for i in 0..n {
            let (label, col) = match (all, i) {
                (true, 0) => ("All", SOFT),
                (true, k) => (item::RARITY_NAMES[k as usize - 1], item::RARITY_COLORS[k as usize - 1]),
                (false, k) => (item::RARITY_NAMES[k as usize], item::RARITY_COLORS[k as usize]),
            };
            let cx = x + i * (cw + 6);
            // The rarity's colour as a small pip before the label (no underline, UX-123).
            if crate::ui::toggle_pip(c, small, ev, cx, y, cw, 26, label, Some(col), on == i as u8, true) {
                hit = Some(i as u8);
            }
        }
        hit
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_pick(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, buy: bool, out: &mut Vec<TradeReq>) {
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let small = &art.small;
        c.text(small, x + PAD, y + TITLE_H + 8, &format!("Slot {}  -  {}", self.ex.slot + 1, if buy { "choose what to buy" } else { "choose what to sell" }), SOFT);
        let mut choices: Vec<(u64, u32)> = Vec::new();
        let mut top = y + TITLE_H + 32;
        if buy {
            const TABS: [&str; 7] = ["Goods", "Weapons", "Abilities", "Armour", "Rings", "Keys", "Eggs"];
            let tw = (w - 2 * PAD - 6 * 6) / 7;
            for (i, t) in TABS.iter().enumerate() {
                if crate::ui::toggle(c, small, ev, x + PAD + i as i32 * (tw + 6), top, tw, 28, t, self.ex.tab == i as u8, true) {
                    self.ex.tab = i as u8;
                }
            }
            top += 40;
            // DR-02: each rarity of a piece of gear is its own book; the chips pick which.
            if g.workshop.econ.market_rarity && (1..=4).contains(&self.ex.tab) {
                self.ex.rfilter = self.ex.rfilter.min(4);
                if let Some(k) = Self::rarity_chips(c, small, ev, x + PAD, top, w - 2 * PAD, false, self.ex.rfilter) {
                    self.ex.rfilter = k;
                }
                top += 34;
            }
            for code in town::catalogue() {
                let tab = if town::egg_of(code).is_some() { 6 } else if code & STACKABLE != 0 { 0 } else { item::item(code).map_or(9, |it| if matches!(it.slot, item::TOKEN | item::ELIXIR) { 0 } else { it.slot + 1 }) };
                let keyed = code & STACKABLE == 0 && item::item(code).is_some_and(|it| it.slot == item::KEY && it.kind as usize >= g.content.dungeons.len());
                // The plan of a candidate's blueprint (`--older-dungeon-loot`) is listed only when
                // the server runs it.
                let off_plan = code & STACKABLE == 0 && item::item(code).is_some_and(|it| it.slot == item::PLAN && g.content.blueprints.get(it.kind as usize).is_some_and(|b| !g.workshop.econ.blueprint_on(b)));
                if tab == self.ex.tab && !keyed && !off_plan {
                    let code = if kept_rarity(g, town::listing(code)).is_some() { at_rarity(code, self.ex.rfilter.min(4)) } else { code };
                    choices.push((code, 0));
                }
            }
        } else {
            for &id in g.pack.iter().filter(|&&i| i != 0) {
                // Material stacks sell as the stackable good, all stacks of it together.
                // Gear lists plain: every one of a kind together, enchanted or not.
                let (id, n) = match item::material_of(id) {
                    Some(k) => (town::stackable(k as usize), item::stack_count(id)),
                    None => (mkey(g, id), 1),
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
            // DR-02: with gear in the pack, chips narrow the list to one rarity.
            if choices.iter().any(|&(code, _)| kept_rarity(g, code).is_some()) {
                if let Some(k) = Self::rarity_chips(c, small, ev, x + PAD, top, w - 2 * PAD, true, self.ex.rfilter) {
                    self.ex.rfilter = k;
                }
                top += 34;
                if self.ex.rfilter > 0 {
                    let want = self.ex.rfilter - 1;
                    choices.retain(|&(code, _)| kept_rarity(g, code) == Some(want));
                }
            }
        }
        if choices.is_empty() {
            // Empty state: centred in the list area, short.
            let (a, b) = if buy { ("Nothing here yet", "") } else { ("Nothing to sell", "") };
            let my = (top + y + h - 52) / 2 - 18;
            c.text(&art.body, x + (w - art.body.width(a)) / 2, my, a, SOFT);
            c.text(small, x + (w - small.width(b)) / 2, my + 26, b, MUTE);
        }
        let (s, pitch) = (48, 54);
        let per = ((w - 2 * PAD + 6) / pitch) as usize;
        let left = x + (w - (per as i32 * pitch - 6)) / 2;
        let mut tip = None;
        for (i, &(code, n)) in choices.iter().enumerate() {
            let (sx, sy) = (left + (i % per) as i32 * pitch, top + (i / per) as i32 * pitch);
            if sy + s > y + h - 60 {
                break;
            }
            if slot_box(c, art, ev, sx, sy, s, code, n, ACCENT) {
                let held = if buy { 0 } else { n };
                self.ex = Ex { mode: Mode::Setup { buy }, slot: self.ex.slot, code, qty: if buy { 1 } else { held.max(1) }, tab: self.ex.tab, rfilter: self.ex.rfilter, ..Ex::default() };
                self.swept = code;
                self.ask_quotes(g, code, out);
            }
            if inside(ev, sx, sy, s, s) {
                tip = Some(code_name(g, code));
            }
        }
        let fy = Self::ex_footer(c, x, y, w, h);
        if button(c, small, ev, x + PAD, fy, ACTION_W, ACTION_H, "Back", true) {
            self.ex.mode = Mode::Kind;
        }
        if let Some(t) = tip {
            Self::tooltip(c, art, ev, &[(t, FROST)]);
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_setup(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, buy: bool, st: &TradeState, out: &mut Vec<TradeReq>) {
        use crate::ui::{ACTION_H, ACTION_W, ROW_H, TITLE_H};
        let small = &art.small;
        let code = self.ex.code;
        // DR-02: while the enchantment confirmation is up, the screen under it takes no input.
        let live = ev;
        let mut dead = Events::new(ev.size.0, ev.size.1);
        dead.mouse = (-10_000, -10_000);
        let ev = if self.ex.confirm { &dead } else { live };
        let kept = kept_rarity(g, code);
        if kept.is_some() && self.swept != code {
            // Opened without a quote asked for (a pack item clicked to sell, a headless shot).
            self.swept = code;
            self.ask_quotes(g, code, out);
        }
        let q = if st.quote.code == code { Some(st.quote) } else if kept.is_some() { self.quote_of(code) } else { None };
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
        // Header: the item and what kind of offer.
        let top = y + TITLE_H + 10;
        skin_slot(c, x + PAD, top, 56, 56, false);
        if let Some(sprite) = code_icon(art, code) {
            c.blit_scaled(sprite, x + 44, top + 28, fit_k(48), &Look::PLAIN);
        }
        c.text(&art.body, x + 86, top + 6, &crate::ui::clip_text(&art.body, &code_name(g, code), w - 102), FROST);
        c.text(small, x + 86, top + 34, if buy { "Buy offer" } else { "Sell offer" }, if buy { ACCENT } else { RESIN });
        // DR-02: with rarity kept on listings, each rarity of a piece of gear is its own book.
        // Buying picks the rarity to buy; selling picks among the rarities held.
        let pick_rarity = |this: &mut Self, k: u8, out: &mut Vec<TradeReq>| {
            let next = at_rarity(code, k);
            this.ex.code = next;
            this.ex.price = 0;
            this.ex.priced = 0;
            this.ex.picked = 0;
            if !buy {
                this.ex.qty = held_of(g, next).max(1);
            }
            this.swept = next;
            this.ask_quotes(g, next, out);
        };
        if let Some(r) = kept {
            for k in 0..5u8 {
                let cx = x + w - PAD - (5 - k as i32) * 92 + 4;
                let label = item::RARITY_NAMES[k as usize];
                let col = item::RARITY_COLORS[k as usize];
                let can = buy || held_of(g, at_rarity(code, k)) > 0;
                // The shared toggle with a rarity pip (UX-123: no square outline, no underline).
                let clicked = crate::ui::toggle_pip(c, small, ev, cx, top + 28, 88, 24, label, Some(col), k == r, can || k == r);
                if clicked && k != r {
                    pick_rarity(self, k, out);
                    return;
                }
            }
        }
        // Market facts: label column and value column.
        let mut ly = top + 70;
        let line = |c: &mut Canvas, ly: &mut i32, label: &str, v: String, col: u32| {
            c.text(small, x + PAD, *ly, label, MUTE);
            c.text(small, x + 180, *ly, &v, col);
            *ly += 20;
        };
        let pq = |v: u64, n: u32| if v == 0 { "none".to_string() } else { format!("{} gold  ({} waiting)", gold_text(v), n) };
        if let Some(r) = kept {
            // DR-02: the Market's numbers for every rarity of the design, side by side: each
            // rarity is valued on its own. The row being set up is lit; a row picks it.
            const COLS: [(&str, i32); 6] = [("Rarity", 0), ("Guide", 120), ("Last sold", 230), ("Cheapest sell", 340), ("Best buy", 470), ("Traded", 600)];
            for (t, cx) in COLS {
                c.text(small, x + PAD + cx, ly, t, MUTE);
            }
            ly += 22;
            let cell = |v: u64, n: u32| if v == 0 { "-".to_string() } else if n > 0 { format!("{}  ({n})", gold_text(v)) } else { gold_text(v) };
            for k in 0..5u8 {
                let book = at_rarity(code, k);
                let rq = if k == r { q } else { self.quote_of(book) };
                let col = item::RARITY_COLORS[k as usize];
                let can = k != r && (buy || held_of(g, book) > 0);
                let hot = can && inside(ev, x + PAD, ly - 2, w - 2 * PAD, 20);
                if k == r || hot {
                    c.fill(x + PAD, ly - 2, w - 2 * PAD, 20, if k == r { 0x0B141D } else { PANEL_2 });
                    c.fill(x + PAD, ly - 2, 3, 20, col);
                }
                c.text(small, x + PAD + 8, ly, item::RARITY_NAMES[k as usize], col);
                let vals: [String; 5] = match rq {
                    Some(q) => [gold_text(q.guide), cell(q.last, 0), cell(q.ask, q.ask_qty), cell(q.bid, q.bid_qty), q.volume.to_string()],
                    None => ["...".into(), String::new(), String::new(), String::new(), String::new()],
                };
                for (i, v) in vals.iter().enumerate() {
                    c.text(small, x + PAD + COLS[i + 1].1, ly, v, if k == r { FROST } else { SOFT });
                }
                if hot && ev.click {
                    pick_rarity(self, k, out);
                    return;
                }
                ly += 20;
            }
        } else {
        match q {
            Some(q) => {
                line(c, &mut ly, "Guide price", format!("{} gold", gold_text(q.guide as u64)), FROST);
                line(c, &mut ly, "Last sold for", if q.last == 0 { "never sold yet".into() } else { format!("{} gold", gold_text(q.last as u64)) }, SOFT);
                line(c, &mut ly, "Cheapest sell offer", pq(q.ask, q.ask_qty), RESIN);
                line(c, &mut ly, "Best buy offer", pq(q.bid, q.bid_qty), ACCENT);
            }
            None => line(c, &mut ly, "Market", "asking...".into(), MUTE),
        }
        }

        // Quantity and price: a box to type in, fixed step buttons under it.
        const FW: i32 = 200;
        let field = |c: &mut Canvas, fx: i32, fy: i32, label: &str, v: u64, focused: bool| -> bool {
            c.text(small, fx, fy, label, MUTE);
            let hot = inside(ev, fx, fy + 18, FW, 30);
            c.fill(fx, fy + 18, FW, 30, 0x060B11);
            c.outline(fx, fy + 18, FW, 30, if focused { ACCENT } else if hot { SOFT } else { LINE });
            // The number being typed stays exact.
            c.text(&art.body, fx + 10, fy + 18 + (30 - art.body.line) / 2, &item::group(v.min(i64::MAX as u64) as i64), FROST);
            ev.click && hot
        };
        let fy = if kept.is_some() { top + 196 } else { top + 160 };
        let (qx, px) = (x + PAD, x + w / 2 + 8);
        if field(c, qx, fy, "Quantity", self.ex.qty as u64, self.ex.focus == 1) {
            self.ex.focus = 1;
        }
        if field(c, px, fy, "Price each", self.ex.price, self.ex.focus == 2) {
            self.ex.focus = 2;
        }
        let mut qty = self.ex.qty as i64;
        let steps: &[(&str, i64)] = &[("-1", -1), ("+1", 1), ("+10", 10), ("+100", 100)];
        for (i, &(t, d)) in steps.iter().enumerate() {
            if button(c, small, ev, qx + i as i32 * 50, fy + 54, 46, ROW_H, t, true) {
                qty += d;
                self.ex.focus = 0;
            }
        }
        if !buy && button(c, small, ev, qx + 4 * 50, fy + 54, 46, ROW_H, "All", true) {
            qty = held as i64;
        }
        let mut price = self.ex.price as i64;
        for (i, t) in ["-5%", "Guide", "+5%"].into_iter().enumerate() {
            if button(c, small, ev, px + i as i32 * 62, fy + 54, 58, ROW_H, t, true) {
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

        // The sum: label column and value column, like the facts above.
        let total = self.ex.qty as i64 * self.ex.price as i64;
        let mut ty = fy + 92;
        c.fill(x + PAD, ty - 8, w - 2 * PAD, 1, LINE);
        if buy {
            line(c, &mut ty, "Total", format!("{} gold, held until it trades", gold_text(total as u64)), RESIN);
            let note = if held >= NO_LIMIT / 2 { "none".to_string() } else { format!("{held} more in the next {} hours", g.tune.get(lw_shared::tune::BUY_HOURS)) };
            line(c, &mut ty, "Buy limit", note, SOFT);
        } else {
            let tax = town::tax_at(self.ex.price as i64, self.ex.qty, g.tune.get(lw_shared::tune::TAX) as i64);
            line(c, &mut ty, "Total", format!("{} gold", gold_text(total as u64)), FROST);
            line(c, &mut ty, "Tax", format!("{} gold", gold_text(tax as u64)), SOFT);
            line(c, &mut ty, "You get", format!("{} gold", gold_text((total - tax) as u64)), RESIN);
            line(c, &mut ty, "You hold", format!("{held}"), SOFT);
        }
        let ok = self.ex.qty > 0 && self.ex.price > 0 && (!buy || total <= g.gold());
        // Why the primary action is off, or a warning, in the footer beside it.
        let why = if buy && total > g.gold() {
            Some(("Not enough gold", EMBER))
        } else if self.ex.qty == 0 {
            Some(("Set a quantity", MUTE))
        } else if self.ex.price == 0 {
            Some(("Set a price", MUTE))
        } else if !buy && code & STACKABLE == 0 && g.pack.iter().any(|&i| i != 0 && mkey(g, i) == code && i != code) {
            if !g.workshop.econ.market_rarity {
                Some(("Enchantments are wiped when listed", EMBER))
            } else {
                Some(("Enchantments will be removed. Rarity is kept.", EMBER))
            }
        } else {
            None
        };
        let fy = Self::ex_footer(c, x, y, w, h);
        if let Some((t, col)) = why {
            c.text(small, x + w - PAD - ACTION_W - 12 - small.width(t), fy + (ACTION_H - small.line) / 2, t, col);
        }
        if crate::ui::button_why_primary(c, small, ev, x + w - PAD - ACTION_W, fy, ACTION_W, ACTION_H, "Place offer", (!ok).then(|| why.map_or("Not ready", |w| w.0))) || (ok && ev.hit(KEY_ENTER)) {
            // DR-02: listing an enchanted piece asks first, in its own dialog (below).
            let wipes = !buy && code & STACKABLE == 0 && g.pack.iter().any(|&i| i != 0 && mkey(g, i) == code && i != code);
            if g.workshop.econ.market_rarity && wipes {
                self.ex.confirm = true;
                return;
            }
            let code = if !buy && self.ex.picked != 0 && mkey(g, self.ex.picked) == code { self.ex.picked } else { code };
            out.push(TradeReq { op: TR_OFFER, a: self.ex.slot, b: buy as u8, code, qty: self.ex.qty, price: self.ex.price });
            self.ex = Ex::default();
            return;
        }
        if button(c, small, ev, x + PAD, fy, ACTION_W, ACTION_H, "Back", true) {
            self.ex.mode = Mode::Pick { buy };
        }
        if self.ex.confirm {
            self.confirm_wipe(c, art, g, live, (x, y, w, h), out);
        }
    }

    /// DR-02: "Enchantments will be removed", a dialog over the sell screen. Listing takes
    /// the enchantments off; the rarity stays (Austin's directive §2). Cancel goes back to
    /// the offer as it was.
    fn confirm_wipe(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, (x, y, w, h): (i32, i32, i32, i32), out: &mut Vec<TradeReq>) {
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let small = &art.small;
        let code = self.ex.code;
        c.shade(x + 2, y + TITLE_H, w - 4, h - TITLE_H - 2, 0x000000, 150);
        let (dw, dh) = (460, 196);
        let (dx, dy) = (x + (w - dw) / 2, y + TITLE_H + (h - TITLE_H - dh) / 2);
        c.fill(dx, dy, dw, dh, crate::ui::WINDOW_FILL);
        c.outline(dx, dy, dw, dh, EMBER);
        let title = "Remove enchantments?";
        c.text(&art.body, dx + PAD, dy + 14, title, FROST);
        let (n, all) = enchanted_of(g, code);
        let r = kept_rarity(g, code).unwrap_or(0);
        let name = bare_name(g, code);
        let mut ly = dy + 52;
        let mut say = |t: &str, col: u32| {
            c.text(small, dx + PAD, ly, &crate::ui::clip_text(small, t, dw - 2 * PAD), col);
            ly += 20;
        };
        say(&name, FROST);
        say(&format!("{n} of the {all} you hold carr{} enchantments.", if n == 1 { "ies" } else { "y" }), SOFT);
        say("Listing removes them for good.", EMBER);
        c.text(small, dx + PAD, ly, "Rarity is kept:", SOFT);
        c.text(small, dx + PAD + small.width("Rarity is kept: "), ly, item::RARITY_NAMES[r as usize], item::RARITY_COLORS[r as usize]);
        let by = dy + dh - ACTION_H - PAD;
        if button(c, small, ev, dx + PAD, by, ACTION_W, ACTION_H, "Cancel", true) || ev.hit(KEY_ESC) {
            self.ex.confirm = false;
            return;
        }
        if button(c, small, ev, dx + dw - PAD - ACTION_W, by, ACTION_W, ACTION_H, "List anyway", true) || ev.hit(KEY_ENTER) {
            let code = if self.ex.picked != 0 && mkey(g, self.ex.picked) == code { self.ex.picked } else { code };
            out.push(TradeReq { op: TR_OFFER, a: self.ex.slot, b: 0, code, qty: self.ex.qty, price: self.ex.price });
            self.ex = Ex::default();
        }
    }

    /// DR-02: the player's latest Market fills, newest first: when, bought or sold, the item
    /// and its rarity, how many, the price each and the total.
    #[allow(clippy::too_many_arguments)]
    fn ex_history(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32) {
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let small = &art.small;
        let top = y + TITLE_H + 8;
        c.text(small, x + PAD, top, "History", SOFT);
        const COLS: [(&str, i32); 7] = [("When", 0), ("", 96), ("Item", 166), ("Rarity", 396), ("Qty", 486), ("Each", 536), ("Total", 606)];
        let hy = top + 26;
        for (t, cx) in COLS {
            c.text(small, x + PAD + cx, hy, t, MUTE);
        }
        c.fill(x + PAD, hy + 20, w - 2 * PAD, 1, LINE);
        let rows = ((y + h - 60 - (hy + 26)) / 18).max(0) as usize;
        if g.market_history.is_empty() {
            let (a, b) = ("No trades yet", "");
            let my = (hy + y + h - 52) / 2 - 18;
            c.text(&art.body, x + (w - art.body.width(a)) / 2, my, a, SOFT);
            c.text(small, x + (w - small.width(b)) / 2, my + 26, b, MUTE);
        }
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
        let ago = |unix: u32| {
            let s = (now - unix as i64).max(0);
            match s {
                0..=59 => "just now".to_string(),
                60..=3599 => format!("{}m ago", s / 60),
                3600..=86_399 => format!("{}h ago", s / 3600),
                _ => format!("{}d ago", s / 86_400),
            }
        };
        let mut ly = hy + 26;
        for f in g.market_history.iter().rev().take(rows) {
            let col = |i: usize| x + PAD + COLS[i].1;
            c.text(small, col(0), ly, &ago(f.unix), SOFT);
            c.text(small, col(1), ly, if f.buy { "Bought" } else { "Sold" }, if f.buy { ACCENT } else { RESIN });
            c.text(small, col(2), ly, &crate::ui::clip_text(small, &bare_name(g, f.code), COLS[3].1 - COLS[2].1 - 10), FROST);
            if let Some(r) = kept_rarity(g, f.code) {
                c.text(small, col(3), ly, item::RARITY_NAMES[r as usize], item::RARITY_COLORS[r as usize]);
            } else {
                c.text(small, col(3), ly, "-", MUTE);
            }
            c.text(small, col(4), ly, &f.qty.to_string(), SOFT);
            c.text(small, col(5), ly, &gold_text(f.price), RESIN);
            c.text(small, col(6), ly, &gold_text(f.price.saturating_mul(f.qty as u64)), FROST);
            ly += 18;
        }
        let fy = Self::ex_footer(c, x, y, w, h);
        let note = "Your last 20 trades";
        c.text(small, x + w - PAD - small.width(note), fy + (ACTION_H - small.line) / 2, note, MUTE);
        if button(c, small, ev, x + PAD, fy, ACTION_W, ACTION_H, "Back", true) {
            self.ex.mode = Mode::Slots;
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn ex_detail(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, x: i32, y: i32, w: i32, h: i32, st: &TradeState, out: &mut Vec<TradeReq>) {
        use crate::ui::{ACTION_H, ACTION_W, TITLE_H};
        let small = &art.small;
        let o = st.offers.get(self.ex.slot as usize).copied().unwrap_or_default();
        if o.code == 0 {
            self.ex.mode = Mode::Slots;
            return;
        }
        let top = y + TITLE_H + 10;
        skin_slot(c, x + PAD, top, 56, 56, false);
        if let Some(sprite) = code_icon(art, o.code) {
            c.blit_scaled(sprite, x + 44, top + 28, fit_k(48), &Look::PLAIN);
        }
        c.text(&art.body, x + 86, top + 6, &crate::ui::clip_text(&art.body, &code_name(g, o.code), w - 102), FROST);
        let (state, col) = if o.aborted {
            ("Aborted", EMBER)
        } else if o.done >= o.qty {
            ("Complete", HAZE)
        } else if o.buy {
            ("Buying", ACCENT)
        } else {
            ("Selling", RESIN)
        };
        c.text(small, x + 86, top + 34, &format!("{state}  -  slot {}", self.ex.slot + 1), col);
        let by = top + 72;
        c.fill(x + PAD, by, w - 2 * PAD, 10, 0x060B11);
        c.fill(x + PAD, by, ((w - 2 * PAD) as u64 * o.done as u64 / o.qty.max(1) as u64) as i32, 10, if o.aborted { 0x8A2A1C } else { 0x3E8A2E });
        let mut ly = by + 24;
        let mut row = |label: &str, t: String, col: u32| {
            c.text(small, x + PAD, ly, label, MUTE);
            c.text(small, x + 180, ly, &t, col);
            ly += 22;
        };
        if let Some(r) = kept_rarity(g, o.code) {
            row("Rarity", item::RARITY_NAMES[r as usize].to_string(), item::RARITY_COLORS[r as usize]);
        }
        row("Price each", format!("{} gold", gold_text(o.price as u64)), RESIN);
        row("Traded", format!("{} of {}", item::group(o.done as i64), item::group(o.qty as i64)), FROST);
        if o.done > 0 {
            row("Average price", format!("{} gold ({} gold in all)", gold_text(o.value / o.done as u64), gold_text(o.value)), SOFT);
        }
        row("To collect", format!("{} gold, {} item{}", gold_text(o.gold), o.items, if o.items == 1 { "" } else { "s" }), if o.gold > 0 || o.items > 0 { HAZE } else { SOFT });
        let live = !o.aborted && o.done < o.qty;
        let full = o.items > 0 && o.code & STACKABLE == 0 && g.pack.iter().all(|&i| i != 0) && (item::resource_of(o.code).is_none() || item::id_room(&g.pack, item::base(o.code)) == 0);
        let fy = Self::ex_footer(c, x, y, w, h);
        if full {
            let t = "Pack full: make room to collect";
            c.text(small, x + w - PAD - ACTION_W - 12 - small.width(t), fy + (ACTION_H - small.line) / 2, t, EMBER);
        }
        if crate::ui::button_why(c, small, ev, x + w - PAD - ACTION_W, fy, ACTION_W, ACTION_H, "Collect", (o.gold == 0 && o.items == 0).then_some("Nothing to collect yet")) {
            out.push(TradeReq { op: TR_COLLECT, a: self.ex.slot, ..TradeReq::default() });
        }
        if crate::ui::button_why(c, small, ev, x + PAD + ACTION_W + crate::ui::SP_M, fy, ACTION_W, ACTION_H, "Abort offer", (!live).then_some("This offer is finished")) {
            out.push(TradeReq { op: TR_ABORT, a: self.ex.slot, ..TradeReq::default() });
        }
        if button(c, small, ev, x + PAD, fy, ACTION_W, ACTION_H, "Back", true) {
            self.ex.mode = Mode::Slots;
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

/// UX-121: an amount typed in the bank's X field: digits, then an optional K (thousand) or
/// M (million). None when empty or zero.
fn parse_amount(t: &str) -> Option<u64> {
    let (digits, mul) = match t.as_bytes().last() {
        Some(b'K') => (&t[..t.len() - 1], 1_000u64),
        Some(b'M') => (&t[..t.len() - 1], 1_000_000u64),
        _ => (t, 1),
    };
    digits.parse::<u64>().ok()?.checked_mul(mul).filter(|&n| n > 0)
}

#[cfg(test)]
mod amount_tests {
    /// UIA-16: offer counts on a card stay short; exact below 10,000.
    #[test]
    fn offer_counts_are_short_on_cards() {
        use super::count_label;
        assert_eq!(count_label(9_999), "9999");
        assert_eq!(count_label(583_331), "583K");
        assert_eq!(count_label(999_999), "999K");
        assert_eq!(count_label(u32::MAX), "4.29B");
        assert!(count_label(u32::MAX).len() <= 6);
    }

    #[test]
    fn x_amounts() {
        assert_eq!(super::parse_amount(""), None);
        assert_eq!(super::parse_amount("0"), None);
        assert_eq!(super::parse_amount("250"), Some(250));
        assert_eq!(super::parse_amount("15K"), Some(15_000));
        assert_eq!(super::parse_amount("3M"), Some(3_000_000));
        assert_eq!(super::parse_amount("K"), None);
    }
}

/// A count on a card (UIA-16): exact under 10,000, then the shared short labels ("583K"),
/// so "583331/999999" reads "583K/999K". Detail views keep the exact number.
pub fn count_label(n: u32) -> String {
    if n < 10_000 { n.to_string() } else { item::short_gold_u(n as u64) }
}
