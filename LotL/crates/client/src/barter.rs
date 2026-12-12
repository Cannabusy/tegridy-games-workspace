//! Player-to-player trades in Pocket Dim, as RuneScape does them.
//!
//! Right-click a player (or their name in the open chat) and pick "Trade <name>" from the
//! list of everyone under the mouse. They see a purple line in chat and a small card; when
//! they answer, the trade window opens for both. Click pack items to put them on the trade
//! (again to take them back), type an amount of banked gold, and accept. Anything taken back
//! or swapped pulses red for the rest of the trade, and any change clears both accepts, so
//! nobody can slip a worse item in at the last moment. Walking more than three tiles apart
//! closes it. The server decides everything; this only draws it and sends requests.

use crate::assets::{Art, ICON_FIT};
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, inside, Tip, ACCENT, EMBER, FROST, HAZE, LINE, MUTE, PANEL, PANEL_2, RESIN, SOFT};
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::*;
use lw_protocol::chat::{KIND_TRADE, NOBODY};
use lw_protocol::*;
use lw_shared::item;

/// How long a trade request card stays up.
const ASK_SECS: f64 = 30.0;
/// After the other side's offer changes, Accept waits this long, so a swap is seen first.
const ACCEPT_WAIT: f64 = 1.5;
const S: i32 = 44;
const PITCH: i32 = 48;
const COLS: i32 = 4;

#[derive(Default)]
pub struct Barter {
    /// The right-click menu: where, and who is in it (character, name).
    menu: Option<(i32, i32, Vec<(u16, String)>)>,
    rmb_was: bool,
    /// The mouse is over a trade window, card or menu: a click there is not an attack.
    pub busy: bool,
    /// The gold box: being typed in, and what is typed.
    typing: bool,
    gold: String,
    /// The offer revision last seen, when the other side's offer last changed, and their
    /// offer then (to tell their change from yours).
    seen_rev: u32,
    theirs_at: f64,
    theirs_seen: Option<BarterOffer>,
    /// Requests already answered or dismissed (character, when it was asked).
    dismissed: Vec<(u16, f64)>,
    /// The tooltip of the item under the mouse, drawn last in the frame.
    pub tip: Option<Tip>,
    /// Esc pressed with a trade open: decline it this frame.
    cancel: bool,
}

/// A request to send.
fn req(op: u8, a: u8, code: u64, qty: u32, price: u32) -> TradeReq {
    TradeReq { op, a, b: 0, code, qty, price }
}

/// Characters (not you, not monsters) under the mouse in the world, nearest the mouse first.
fn under_mouse(g: &Game, v: &View, now: f64, mouse: (i32, i32)) -> Vec<(u16, String)> {
    let past = g.past_tick(now);
    let mut hits: Vec<(f32, u16, String)> = g
        .ents
        .iter()
        .filter(|(&id, _)| id & MONSTER_BIT == 0 && id != g.id)
        .filter_map(|(&id, e)| {
            let (x, y) = e.at(past);
            let (sx, sy) = v.at(x, y);
            let (dx, dy) = (mouse.0 as f32 - sx, mouse.1 as f32 - sy);
            // The body stands up from its feet: a box about a tile wide and two tall.
            (dx.abs() < 0.6 * v.tile && dy > -2.1 * v.tile && dy < 0.5 * v.tile).then(|| (dx.hypot(dy + v.tile * 0.8), id, g.names.get(&id).cloned()))
        })
        .filter_map(|(d, id, name)| name.map(|n| (d, id, n)))
        .collect();
    hits.sort_by(|a, b| a.0.total_cmp(&b.0));
    hits.into_iter().take(6).map(|(_, id, n)| (id, n)).collect()
}

impl Barter {
    /// Esc: closes the menu, stops typing gold, or declines the open trade. True if it took it.
    pub fn esc(&mut self, g: &Game) -> bool {
        if self.menu.take().is_some() {
            return true;
        }
        if self.typing {
            self.typing = false;
            return true;
        }
        if g.barter.is_some() {
            self.cancel = true;
            return true;
        }
        false
    }

    /// Headless testing: right-click the player `name` where they stand on screen.
    pub fn right_click_on(&mut self, g: &Game, v: &View, now: f64, name: &str) -> bool {
        let Some((&id, _)) = g.names.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)) else { return false };
        let Some(e) = g.ents.get(&id) else { return false };
        let (x, y) = e.at(g.past_tick(now));
        let (sx, sy) = v.at(x, y);
        let at = (sx as i32, (sy - v.tile * 0.8) as i32);
        let who = under_mouse(g, v, now, at);
        let ok = who.iter().any(|w| w.0 == id);
        self.menu = ok.then_some((at.0, at.1, who));
        ok
    }

    /// While the gold box has the keyboard, the keys are its alone. Returns a request to send.
    pub fn keys(&mut self, ev: &mut Events, g: &Game) -> Option<TradeReq> {
        if !self.typing || g.barter.is_none() {
            self.typing = false;
            return None;
        }
        for &ch in &ev.text {
            if ch.is_ascii_digit() && self.gold.len() < 9 {
                self.gold.push(ch);
            }
            // RuneScape's shorthand: 10k, 2m.
            if (ch == 'k' || ch == 'K' || ch == 'm' || ch == 'M') && !self.gold.is_empty() && self.gold.len() < 7 {
                self.gold.push_str(if ch.eq_ignore_ascii_case(&'k') { "000" } else { "000000" });
            }
        }
        if ev.hit(KEY_BACK) {
            self.gold.pop();
        }
        let mut out = None;
        if ev.hit(KEY_ENTER) {
            out = Some(self.send_gold(g));
        }
        ev.keys = [false; 256];
        ev.pressed.retain(|&k| k == KEY_ESC);
        ev.text.clear();
        out
    }

    fn send_gold(&mut self, g: &Game) -> TradeReq {
        self.typing = false;
        let bank = g.trade.as_ref().map_or(g.me.gold as u64, |t| t.bank);
        let n = self.gold.parse::<u64>().unwrap_or(0).min(bank).min(u32::MAX as u64);
        self.gold = if n == 0 { String::new() } else { n.to_string() };
        req(TR_P_GOLD, 0, 0, 0, n as u32)
    }

    /// The right-click menu (in the world, or on a name in the open chat), the request card,
    /// and the trade window. `names`: speakers' names in the open chat.
    #[allow(clippy::too_many_arguments)]
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, v: &View, view_w: i32, now: f64, names: &[crate::chat::NameHit], other_busy: bool) -> Vec<TradeReq> {
        let mut out = Vec::new();
        self.busy = false;
        self.tip = None;
        let rclick = ev.rmb && !self.rmb_was;
        self.rmb_was = ev.rmb;
        if std::mem::take(&mut self.cancel) {
            out.push(req(TR_P_CANCEL, 0, 0, 0, 0));
        }
        let lobby = g.in_lobby();
        if !lobby {
            self.menu = None;
        }

        // A right-click opens the menu: a name in the chat, or everyone under the mouse.
        if rclick && lobby {
            let chat_hit = names.iter().find(|n| {
                let (x, y, w, h) = n.rect;
                n.id != NOBODY && n.id != g.id && inside(ev, x, y, w, h)
            });
            let who = match chat_hit {
                Some(n) => vec![(n.id, n.name.clone())],
                None if ev.mouse.0 < view_w && !other_busy => under_mouse(g, v, now, ev.mouse),
                None => Vec::new(),
            };
            self.menu = (!who.is_empty()).then_some((ev.mouse.0, ev.mouse.1, who));
        }
        // A left click on a trade request in the chat answers it.
        if ev.click && lobby {
            if let Some(n) = names.iter().find(|n| n.kind == KIND_TRADE && inside(ev, n.rect.0, n.rect.1, n.rect.2, n.rect.3)) {
                out.push(req(TR_P_ASK, 0, n.id as u64, 0, 0));
                self.dismissed.push((n.id, now));
            }
        }
        if let Some((mx, my, who)) = self.menu.clone() {
            let font = &art.small;
            let rows: Vec<String> = who.iter().map(|(_, n)| format!("Trade {n}")).collect();
            let w = rows.iter().map(|r| font.width(r)).max().unwrap_or(0) + 24;
            let h = rows.len() as i32 * 22 + 6;
            let (x, y) = (mx.min(view_w - w - 4).max(4), my.min(c.h as i32 - h - 4).max(4));
            c.shade(x - 2, y - 2, w + 4, h + 4, 0x000000, 90);
            c.panel(x, y, w, h, PANEL, LINE);
            let mut picked = None;
            for (i, r) in rows.iter().enumerate() {
                let ry = y + 3 + i as i32 * 22;
                let hot = inside(ev, x, ry, w, 22);
                if hot {
                    c.shade(x + 2, ry, w - 4, 22, 0x2C4458, 220);
                }
                let (verb, name) = r.split_at(6);
                c.text(font, x + 12, ry + 3, verb, if hot { FROST } else { SOFT });
                c.text(font, x + 12 + font.width(verb), ry + 3, name, HAZE);
                if hot && ev.click {
                    picked = Some(i);
                }
            }
            if inside(ev, x, y, w, h) {
                self.busy = true;
            }
            if let Some(i) = picked {
                out.push(req(TR_P_ASK, 0, who[i].0 as u64, 0, 0));
                self.menu = None;
            } else if (ev.click || (rclick && !inside(ev, mx - 1, my - 1, 3, 3))) && !inside(ev, x, y, w, h) {
                self.menu = None;
            }
        }

        // The request card: the newest ask still waiting, over the chat box.
        if g.barter.is_none() && lobby {
            let ask = g.barter_asks.iter().rev().find(|(id, _, at)| now - at < ASK_SECS && !self.dismissed.iter().any(|d| d.0 == *id && d.1 >= *at));
            if let Some((id, name, at)) = ask.cloned() {
                let (small, body) = (&art.small, &art.body);
                let text = format!("{name} wants to trade");
                let w = (body.width(&text) + 28).max(250);
                let (x, y) = (10, c.h as i32 - 34 - small.line - 6 - 84);
                c.shade(x - 2, y - 2, w + 4, 78 + 4, 0x000000, 90);
                c.panel(x, y, w, 78, PANEL, crate::chat::TRADE_ASK);
                c.text(body, x + 14, y + 8, &text, FROST);
                let left = (ASK_SECS - (now - at)).ceil() as i32;
                let secs = format!("{left}s");
                c.text(small, x + w - small.width(&secs) - 12, y + 12, &secs, MUTE);
                if button(c, small, ev, x + 14, y + 40, 110, 28, "Trade", true) {
                    out.push(req(TR_P_ASK, 0, id as u64, 0, 0));
                    self.dismissed.push((id, now));
                }
                if button(c, small, ev, x + 132, y + 40, 90, 28, "Decline", true) {
                    self.dismissed.push((id, now));
                }
                self.busy |= inside(ev, x, y, w, 78);
            }
        }
        self.dismissed.retain(|d| now - d.1 < ASK_SECS * 2.0);

        match g.barter {
            Some(st) => self.window(c, art, g, ev, &st, view_w, now, &mut out),
            None => {
                self.typing = false;
                self.gold.clear();
                self.theirs_seen = None;
                self.seen_rev = 0;
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn window(&mut self, c: &mut Canvas, art: &Art, g: &Game, ev: &Events, st: &BarterState, view_w: i32, now: f64, out: &mut Vec<TradeReq>) {
        let (small, body) = (&art.small, &art.body);
        let them = g.names.get(&st.partner).cloned().unwrap_or_else(|| "them".into());
        // When their offer changes, Accept waits a moment.
        if st.offer_rev != self.seen_rev {
            if self.theirs_seen.is_some_and(|t| t.items != st.theirs.items || t.gold != st.theirs.gold) {
                self.theirs_at = now;
            }
            self.seen_rev = st.offer_rev;
            self.theirs_seen = Some(st.theirs);
            if !self.typing {
                self.gold = if st.mine.gold == 0 { String::new() } else { st.mine.gold.to_string() };
            }
        }

        let grid_w = COLS * PITCH - (PITCH - S);
        let rows = (BARTER_SLOTS as i32 + COLS - 1) / COLS;
        let (w, h) = (16 + grid_w + 28 + grid_w + 16, 44 + 22 + rows * PITCH + 38 + 26 + 40);
        let (x, y) = ((view_w - w) / 2, ((c.h as i32 - h) / 2 - 30).max(40));
        c.shade(x - 4, y - 4, w + 8, h + 8, 0x000000, 90);
        c.panel(x, y, w, h, PANEL, ACCENT);
        c.text(body, x + 16, y + 10, &format!("Trading with {them}"), FROST);
        if button(c, body, ev, x + w - 40, y + 8, 30, 28, "x", true) {
            out.push(req(TR_P_CANCEL, 0, 0, 0, 0));
        }
        self.busy |= inside(ev, x, y, w, h);
        let pulse = 0.5 + 0.5 * (now * 6.0).sin() as f32;
        let red = |c: &mut Canvas, bx: i32, by: i32, bw: i32, bh: i32| {
            let a = 90 + (150.0 * pulse) as u32;
            c.shade(bx, by, bw, bh, 0xFF2A2A, 30 + (40.0 * pulse) as u32);
            for k in 0..2 {
                c.outline(bx - k, by - k, bw + 2 * k, bh + 2 * k, 0xFF3B3B);
            }
            c.outline(bx - 2, by - 2, bw + 4, bh + 4, 0xFF3B3B);
            c.shade(bx - 4, by - 4, bw + 8, bh + 8, 0xFF3B3B, a / 6);
        };

        let top = y + 44;
        let bank = g.trade.as_ref().map_or(g.me.gold as u64, |t| t.bank);
        for (k, (label, offer, mine)) in [("Your offer", &st.mine, true), (them.as_str(), &st.theirs, false)].into_iter().enumerate() {
            let gx = x + 16 + k as i32 * (grid_w + 28);
            let head = if mine { label.to_string() } else { format!("{label}'s offer") };
            c.text(small, gx, top, &crate::ui::clip_text(small, &head, grid_w - 70), if mine { SOFT } else { HAZE });
            if offer.accepted {
                c.text(small, gx + grid_w - small.width("Accepted"), top, "Accepted", 0x58E86E);
            }
            let gy = top + 22;
            for i in 0..BARTER_SLOTS {
                let (sx, sy) = (gx + (i as i32 % COLS) * PITCH, gy + (i as i32 / COLS) * PITCH);
                let code = offer.items[i];
                let hot = inside(ev, sx, sy, S, S);
                c.fill(sx, sy, S, S, 0x060B11);
                c.outline(sx, sy, S, S, if hot && code != 0 { ACCENT } else { LINE });
                if let (Some(sprite), Some(it)) = (art.icon(code), item::item(code)) {
                    c.blit_scaled(sprite, sx + S / 2, sy + S / 2, (S - 8) as f32 / ICON_FIT as f32, &Look::PLAIN);
                    if it.slot == item::MATERIAL {
                        let n = item::stack_count(code).to_string();
                        c.label(small, sx + S - small.width(&n) - 3, sy + S - 17, &n, FROST);
                    }
                    if it.slot <= item::RING {
                        c.label(small, sx + 3, sy + S - 17, &format!("T{}", it.tier), SOFT);
                        if it.mods.rarity > 0 {
                            c.outline(sx + 2, sy + 2, S - 4, S - 4, it.rarity_color());
                        }
                    }
                    if hot {
                        self.tip = crate::ui::item_tip(g, code);
                        // Your own: a click takes it back off.
                        if mine && ev.click && offer.slots[i] != 255 {
                            out.push(req(TR_P_OFFER, offer.slots[i], 0, 0, 0));
                        }
                    }
                }
                // Taken back or swapped: a red pulse, for the rest of the trade.
                if offer.changed >> i & 1 != 0 {
                    red(c, sx, sy, S, S);
                }
            }
            if mine && offer.items.iter().all(|&i| i == 0) {
                let hint = "Click items in your pack";
                c.text(small, gx + (grid_w - small.width(hint)) / 2, gy + rows * PITCH / 2 - 10, hint, 0x3D4E5E);
            }
            // Gold, from the bank.
            let gy = gy + rows * PITCH + 4;
            let bw = grid_w;
            let hot = mine && inside(ev, gx, gy, bw, 28);
            c.fill(gx, gy, bw, 28, 0x060B11);
            c.outline(gx, gy, bw, 28, if self.typing && mine { ACCENT } else if hot { SOFT } else { LINE });
            match art.named_icon("coin") {
                Some(s) => c.blit_scaled(s, gx + 14, gy + 14, 0.55, &Look::PLAIN),
                None => c.disc((gx + 14) as f32, (gy + 14) as f32, 6.0, 0xFFD24A, 256),
            }
            let shown = if mine && self.typing {
                format!("{}{}", self.gold, if (now * 2.0) as i64 % 2 == 0 { "|" } else { "" })
            } else {
                crate::trade::gold_text(offer.gold)
            };
            c.text(small, gx + 28, gy + 5, &shown, RESIN);
            if mine {
                let of = format!("of {}", crate::trade::gold_text(bank));
                c.text(small, gx + bw - small.width(&of) - 8, gy + 5, &of, MUTE);
                if ev.click {
                    if hot {
                        self.typing = true;
                        self.gold.clear();
                    } else if self.typing {
                        out.push(self.send_gold(g));
                    }
                }
            }
            if offer.gold_cut {
                red(c, gx, gy, bw, 28);
            }
        }

        // What is going on, then the buttons.
        let sy = top + 22 + rows * PITCH + 4 + 36;
        let wait = ACCEPT_WAIT - (now - self.theirs_at);
        let (line, col) = match st.note {
            BARTER_NOTE_YOUR_ROOM => ("You don't have enough pack space.".to_string(), EMBER),
            BARTER_NOTE_THEIR_ROOM => (format!("{them} doesn't have enough pack space."), EMBER),
            BARTER_NOTE_GOLD => ("Someone's bank no longer holds that gold.".to_string(), EMBER),
            _ if st.theirs.changed != 0 || st.theirs.gold_cut => (format!("{them} took something back. Check the red slots."), 0xFF6A5A),
            _ if st.theirs.accepted && !st.mine.accepted => (format!("{them} has accepted."), 0x58E86E),
            _ if st.mine.accepted => (format!("Waiting for {them}..."), SOFT),
            _ => (String::new(), MUTE),
        };
        c.text(small, x + (w - small.width(&line)) / 2, sy, &line, col);
        let by = sy + 26;
        let ready = wait <= 0.0 && !st.mine.accepted;
        let label = if wait > 0.0 && !st.mine.accepted { format!("Accept ({:.0})", wait.ceil()) } else { "Accept".to_string() };
        if button(c, body, ev, x + w / 2 - 136, by, 128, 32, &label, ready) {
            if self.typing {
                out.push(self.send_gold(g));
            } else {
                out.push(req(TR_P_ACCEPT, 0, 0, st.offer_rev, 0));
            }
        }
        if button(c, body, ev, x + w / 2 + 8, by, 128, 32, "Decline", true) {
            out.push(req(TR_P_CANCEL, 0, 0, 0, 0));
        }
        let _ = PANEL_2;
    }

    /// The note that says how the last trade ended, for a few seconds mid-screen.
    pub fn toast(c: &mut Canvas, art: &Art, g: &Game, view_w: i32, now: f64) {
        let (Some(text), Some((_, _, at))) = (Self::ended_text(g), g.barter_ended) else { return };
        if now - at < 3.0 {
            let col = if g.barter_ended.is_some_and(|e| e.0 == BARTER_DONE) { 0x58E86E } else { EMBER };
            c.label(&art.body, (view_w - art.body.width(&text)) / 2, c.h as i32 / 2 - 160, &text, col);
        }
    }

    /// Pack slots on the open trade (a bit each), to dim them in the inventory.
    pub fn offered(g: &Game) -> u32 {
        g.barter.map_or(0, |st| st.mine.slots.iter().filter(|&&s| (s as usize) < item::PACK_SLOTS).fold(0, |m, &s| m | 1 << s))
    }

    /// The line that says how a trade ended, once.
    pub fn ended_text(g: &Game) -> Option<String> {
        let (why, partner, _) = g.barter_ended?;
        let them = g.names.get(&partner).cloned().unwrap_or_else(|| "The other player".into());
        Some(match why {
            BARTER_DONE => format!("Trade with {them} complete."),
            BARTER_THEY_CANCELLED => format!("{them} declined the trade."),
            BARTER_YOU_CANCELLED => "You declined the trade.".to_string(),
            BARTER_FAR => format!("Trade cancelled: you and {them} walked too far apart."),
            _ => format!("Trade with {them} cancelled."),
        })
    }
}

/// Headless testing: walk up to the player `name`, ask them to trade, then run `steps`
/// (`offer:N`, `gold:N`, `accept`, `wait`; split by `;`), one about every 0.8 seconds.
#[derive(Default)]
pub struct Script {
    last: f64,
    done: usize,
}

impl Script {
    pub fn tick(&mut self, g: &Game, name: &str, steps: &str, now: f64) -> (Option<u16>, Option<TradeReq>) {
        let Some((&id, _)) = g.names.iter().find(|(_, n)| n.eq_ignore_ascii_case(name)) else { return (None, None) };
        let Some(e) = g.ents.get(&id) else { return (None, None) };
        let (x, y) = e.at(g.past_tick(now));
        let me = g.me_at(1.0);
        let (dx, dy) = (x - me.0, y - me.1);
        let mv = (dx.hypot(dy) > 1.2 && g.barter.is_none()).then(|| crate::game::angle_of(dy, dx));
        if now - self.last < 0.8 || mv.is_some() {
            return (mv, None);
        }
        self.last = now;
        let Some(st) = g.barter else {
            return (None, (self.done == 0).then(|| req(TR_P_ASK, 0, id as u64, 0, 0)));
        };
        let Some(step) = steps.split(';').nth(self.done) else { return (None, None) };
        self.done += 1;
        let (op, n) = step.split_once(':').unwrap_or((step, "0"));
        let n: u32 = n.parse().unwrap_or(0);
        (None, match op {
            "offer" => Some(req(TR_P_OFFER, n as u8, 0, 0, 0)),
            "gold" => Some(req(TR_P_GOLD, 0, 0, 0, n)),
            "accept" => Some(req(TR_P_ACCEPT, 0, 0, st.offer_rev, 0)),
            _ => None,
        })
    }
}
