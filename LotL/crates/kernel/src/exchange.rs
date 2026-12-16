//! The Market: the players' own market, after Old School RuneScape's.
//!
//! - Every player has `OFFER_SLOTS` offer slots. An offer is "buy N of this at up to P each"
//!   or "sell N of this at P or more each". What it promises is taken when it is placed (the
//!   gold for a buy, the goods for a sell), so an offer can never be filled with what its
//!   owner no longer has.
//! - Offers match the moment they can, best price first and oldest first within a price, and
//!   always at the price of the offer that was there first: a buyer who bids above the asking
//!   price pays the asking price and gets the difference back.
//! - Offers keep working while their owners are away. What they bring in (coins, goods, and
//!   any change) waits in the offer's slot until its owner collects it at the Market stall.
//! - The seller pays a 2% tax on every sale (`town::tax`), and that gold is destroyed: the
//!   exchange is the economy's sink. Your own offers match each other too.
//! - Every thing has a **guide price** (`guides`): it starts at its default worth and drifts:
//!   each trade pulls it a tenth of the way toward the price paid (at most 5% a trade), and
//!   `drift` (every few minutes) nudges it up to 2% toward whichever side has more waiting
//!   (demand against stock) and a little back toward the default, so it never wanders far.
//! - **Buy limits**: each character may buy at most `town::buy_limit` of a thing in any
//!   `window` (four hours of ticks), counted when the buy offer is placed.
//! - **Paused offers**: the offers of a player who has been away for days stay in the book
//!   but do not trade until they come back (`set_paused`).
//! - Gear trades plain: enchantments are wiped when an item is listed (the world's job), so
//!   every listing of a thing is the same thing.
//!
//! This module only does the bookkeeping of offers. Taking escrow from a character and giving
//! collected goods back is the world's job, so that every coin still passes through its ledger.

use crate::town::*;
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Offer {
    /// What is traded (see `town::STACKABLE`); 0 is an empty slot.
    pub code: u64,
    pub buy: bool,
    /// How many were asked for, and how many have traded.
    pub qty: u32,
    pub done: u32,
    /// The limit per item: the most a buyer pays, the least a seller takes.
    pub price: i64,
    /// Coins that changed hands so far, before tax: `value / done` is the average price.
    pub value: i64,
    /// Waiting to be collected: coins (a sale's takings, or a buyer's change) and goods (what
    /// was bought, or what an aborted sale hands back).
    pub gold: i64,
    pub items: u32,
    pub aborted: bool,
    /// The tick it was placed (MKT-003, the order's creation time in `market-trades.tsv`); -1
    /// for an offer restored from a save, whose tick belonged to an earlier run. Not saved.
    pub placed: i64,
}

impl Offer {
    /// Still in the book, waiting to trade.
    pub fn live(&self) -> bool {
        self.code != 0 && !self.aborted && self.done < self.qty
    }

    /// Gold the exchange holds for this offer: the unspent part of a buy, and what waits.
    pub fn held_gold(&self) -> i64 {
        self.gold + if self.buy && self.live() { (self.qty - self.done) as i64 * self.price } else { 0 }
    }

    /// Goods the exchange holds for this offer: the unsold part of a sale, and what waits.
    pub fn held_items(&self) -> u32 {
        self.items + if !self.buy && self.live() { self.qty - self.done } else { 0 }
    }
}

#[derive(Clone, Copy, Debug)]
struct Resting {
    who: u32,
    slot: u8,
    price: i64,
}

#[derive(Default, Clone, Debug)]
pub struct Book {
    /// Highest price first, oldest first within a price.
    bids: Vec<Resting>,
    /// Lowest price first, oldest first within a price.
    asks: Vec<Resting>,
    /// The price of the last trade, and how many have traded in all.
    pub last: i64,
    pub volume: u64,
}

/// A summary of one thing's market, for the price guide and the board.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Quote {
    pub code: u64,
    pub bid: i64,
    pub bid_qty: u32,
    pub ask: i64,
    pub ask_qty: u32,
    pub last: i64,
    pub volume: u64,
}

/// One completed trade, for the Market's history (stability pass, 2026-12-14): the server
/// takes these from `Exchange::trades` and appends them to `market-trades.tsv`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Trade {
    pub tick: i64,
    pub code: u64,
    pub qty: u32,
    /// Gold each, and the tax the seller paid on the whole trade.
    pub price: i64,
    pub tax: i64,
    pub buyer: u32,
    pub seller: u32,
    /// MKT-003 (P121 §29): the trade's number in this run (from 1), each side's offer (slot and
    /// the tick it was placed, -1 if restored from a save), whether this trade completed it, and
    /// which side arrived and took the other's resting offer.
    pub id: u64,
    pub buy_slot: u8,
    pub sell_slot: u8,
    pub buy_placed: i64,
    pub sell_placed: i64,
    pub buy_complete: bool,
    pub sell_complete: bool,
    pub taker_buy: bool,
}

/// One of a character's own fills, for their Market history (`S_MARKET_HISTORY`, the protocol
/// 127 bundle): the code as the book keys it (with `--market-rarity`, the listing code with its
/// rarity), how many, gold each, which side they were on, and the tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Fill {
    pub tick: i64,
    pub code: u64,
    pub qty: u32,
    pub price: i64,
    pub buy: bool,
}

/// How many of a character's latest fills are kept (in memory only; a restart starts afresh).
pub const RECENT_FILLS: usize = 20;

/// Trades kept waiting for the server to take them; past this the newest are counted in
/// `trades_dropped` instead (only if nothing ever takes them, as in tests).
pub const TRADES_KEPT: usize = 100_000;

#[derive(Default)]
pub struct Exchange {
    /// Every character's offer slots, by character id.
    pub offers: Vec<[Offer; OFFER_SLOTS]>,
    books: BTreeMap<u64, Book>,
    /// Goes up whenever a character's offers change: what they are sent follows it.
    pub rev: Vec<u32>,
    /// Goes up whenever any book changes.
    pub board_rev: u32,
    /// All the tax ever taken.
    pub taxed: i64,
    /// Everything ever traded: units and gold (for the economy's statistics).
    pub traded: (u64, i64),
    /// The tax on sales in percent (`town::EXCHANGE_TAX_PCT`; the live "Market tax" knob).
    pub tax_pct: i64,
    /// Each thing's guide price (see the module notes). Missing: its default worth.
    pub guides: BTreeMap<u64, i64>,
    /// What each character has bought of each thing in its current window: (who, code) to
    /// (window start tick, how many).
    pub bought: BTreeMap<(u32, u64), (i64, u32)>,
    /// Characters whose offers are paused (away for days), by character id.
    pub paused: Vec<bool>,
    /// REV-046: whose purse each trader's offers belong to (a character's own number until
    /// `link_owner` joins it to another character of the same account). Offers of one owner
    /// never fill each other, so nobody can move a guide by trading with themselves.
    pub owner: Vec<u32>,
    /// The world's tick, set every step, to stamp trades with.
    pub clock: i64,
    /// Completed trades not yet taken by the server, and how many did not fit.
    pub trades: Vec<Trade>,
    pub trades_dropped: u64,
    /// Trades made in this run: the last `Trade::id` handed out.
    pub trade_serial: u64,
    /// Egg trades not yet counted by the world's egg telemetry (`pet_econ.rs`, S46): buyer,
    /// seller, code, quantity, gold before tax. The world empties it every tick.
    pub egg_fills: Vec<(u32, u32, u64, u32, i64)>,
    /// Completed trades of each thing since the world started (`pricing::TradeStats`): the
    /// historical layer of its price, apart from the guide and the book (S48).
    pub history: BTreeMap<u64, crate::pricing::TradeStats>,
    /// Candidate, **off** by default (`--guide-unbounded`, S48): the guide follows trades and
    /// demand without the band of a quarter to four times its initial guide price, so it can
    /// show what a thing really sells for (a megarare far above its stock worth). Live: the
    /// band holds, as before. Neither way limits any player's price.
    pub guide_unbounded: bool,
    /// Each character's latest fills, newest last (at most `RECENT_FILLS`), and a revision that
    /// goes up with each one and each time they ask for them (`ask_recent`).
    pub recent: Vec<std::collections::VecDeque<Fill>>,
    pub recent_rev: Vec<u32>,
}

/// The guide moves a tenth of the way to each trade's price, at most 5% (and at least 1).
fn nudge(guide: i64, price: i64) -> i64 {
    let most = (guide / 20).max(1);
    let step = ((price - guide) / 10).clamp(-most, most);
    guide + if step == 0 { (price - guide).signum() } else { step }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    SlotInUse,
    BadOffer,
}

impl Exchange {
    /// An empty Market taxing at the standard rate.
    pub fn new() -> Exchange {
        Exchange { tax_pct: crate::town::EXCHANGE_TAX_PCT, ..Exchange::default() }
    }

    pub fn add_trader(&mut self) {
        self.offers.push([Offer::default(); OFFER_SLOTS]);
        self.rev.push(0);
        self.paused.push(false);
        self.owner.push(self.owner.len() as u32);
        self.recent.push(Default::default());
        self.recent_rev.push(0);
    }

    /// `to` is a character of the same account as `from` (the purse moved between them):
    /// from now on their offers count as one owner's.
    pub fn link_owner(&mut self, from: u32, to: u32) {
        let (Some(&a), Some(&b)) = (self.owner.get(from as usize), self.owner.get(to as usize)) else { return };
        for o in self.owner.iter_mut().filter(|o| **o == b) {
            *o = a;
        }
    }

    fn same_owner(&self, a: u32, b: u32) -> bool {
        a == b || self.owner.get(a as usize).is_some_and(|x| self.owner.get(b as usize) == Some(x))
    }

    /// Keep a fill in `who`'s history (bounded: the oldest goes past `RECENT_FILLS`).
    fn record_fill(&mut self, who: u32, f: Fill) {
        if let (Some(q), Some(r)) = (self.recent.get_mut(who as usize), self.recent_rev.get_mut(who as usize)) {
            q.push_back(f);
            while q.len() > RECENT_FILLS {
                q.pop_front();
            }
            *r = r.wrapping_add(1).max(1);
        }
    }

    /// `who` opened the Market: send their history again.
    pub fn ask_recent(&mut self, who: u32) {
        if let Some(r) = self.recent_rev.get_mut(who as usize) {
            *r = r.wrapping_add(1).max(1);
        }
    }

    /// The account's purse moves to another of its characters: the history goes with it.
    pub fn move_recent(&mut self, from: u32, to: u32) {
        if from == to || from as usize >= self.recent.len() || to as usize >= self.recent.len() {
            return;
        }
        let moved = std::mem::take(&mut self.recent[from as usize]);
        let q = &mut self.recent[to as usize];
        q.extend(moved);
        q.make_contiguous().sort_by_key(|f| f.tick);
        while q.len() > RECENT_FILLS {
            q.pop_front();
        }
        for k in [from, to] {
            self.recent_rev[k as usize] = self.recent_rev[k as usize].wrapping_add(1).max(1);
        }
    }

    /// The guide price of a thing, or `default` if it has none yet.
    pub fn guide(&self, code: u64, default: i64) -> i64 {
        self.guides.get(&code).copied().unwrap_or(default).max(1)
    }

    /// Demand, stock and the default pull the guide (see the module notes): open buy
    /// quantity against open sell quantity, up to 2% a call, and a fiftieth of the way back
    /// toward `default`. Kept within a quarter to four times the default.
    pub fn drift(&mut self, code: u64, default: i64) {
        let default = default.max(1);
        let (bids, asks) = match self.books.get(&code) {
            Some(b) => (b.bids.iter().map(|r| self.left(r) as i64).sum::<i64>(), b.asks.iter().map(|r| self.left(r) as i64).sum::<i64>()),
            None => (0, 0),
        };
        let g = self.guide(code, default);
        let mut n = g + (default - g) / 50;
        if bids + asks > 0 {
            // 128-bit: a guide near the technical limit times a deep book would overflow.
            n = n.saturating_add((g as i128 * 2 * (bids - asks) as i128 / (100 * (bids + asks)) as i128) as i64);
        }
        let n = if self.guide_unbounded { n.clamp(1, MAX_PRICE) } else { n.clamp((default / 4).max(1), default.saturating_mul(4)) };
        if n != g || !self.guides.contains_key(&code) {
            self.guides.insert(code, n);
            self.board_rev += 1;
        }
    }

    /// How many more of `code` this character may buy now (`limit` per `window` ticks).
    pub fn buy_room(&self, who: u32, code: u64, now: i64, window: i64, limit: u32) -> u32 {
        match self.bought.get(&(who, code)) {
            // No limit stays no limit (it read u32::MAX minus what was bought, 4294967293).
            _ if limit == u32::MAX => u32::MAX,
            Some(&(start, n)) if now < start + window => limit.saturating_sub(n),
            _ => limit,
        }
    }

    /// Count `qty` against this character's limit for `code`.
    pub fn count_bought(&mut self, who: u32, code: u64, now: i64, window: i64, qty: u32) {
        let e = self.bought.entry((who, code)).or_insert((now, 0));
        if now >= e.0 + window {
            *e = (now, 0);
        }
        e.1 = e.1.saturating_add(qty);
    }

    /// Hand `from`'s buy-limit counts to `to` (another character of the same account): the
    /// counts add up, and the later of the two windows holds, so switching characters never
    /// frees room.
    pub fn move_limits(&mut self, from: u32, to: u32, now: i64, window: i64) {
        if from == to {
            return;
        }
        let theirs: Vec<(u64, (i64, u32))> = self.bought.range((from, 0)..=(from, u64::MAX)).map(|(&(_, code), &v)| (code, v)).collect();
        for (code, (start, n)) in theirs {
            self.bought.remove(&(from, code));
            if now >= start + window || n == 0 {
                continue;
            }
            let e = self.bought.entry((to, code)).or_insert((start, 0));
            if now >= e.0 + window {
                *e = (start, 0);
            }
            *e = (e.0.max(start), e.1.saturating_add(n));
        }
    }

    /// Pause or resume a character's offers. Resumed offers trade at once with whatever
    /// they can.
    pub fn set_paused(&mut self, who: u32, paused: bool) {
        let Some(p) = self.paused.get_mut(who as usize) else { return };
        if *p == paused {
            return;
        }
        *p = paused;
        self.rev[who as usize] += 1;
        if paused {
            return;
        }
        for slot in 0..OFFER_SLOTS {
            let o = self.offers[who as usize][slot];
            if !o.live() {
                continue;
            }
            if let Some(book) = self.books.get_mut(&o.code) {
                let side = if o.buy { &mut book.bids } else { &mut book.asks };
                side.retain(|r| !(r.who == who && r.slot as usize == slot));
            }
            self.fill(who, slot);
        }
    }

    /// Give one character's offer to another (two characters of one account share a
    /// purse). It keeps its place in the book. False if `to` has no free slot.
    pub fn hand_over(&mut self, from: u32, slot: usize, to: u32) -> bool {
        let o = self.offers[from as usize][slot];
        let Some(free) = (0..OFFER_SLOTS).find(|&k| self.offers[to as usize][k].code == 0) else { return false };
        if o.code == 0 {
            return true;
        }
        self.offers[to as usize][free] = o;
        self.offers[from as usize][slot] = Offer::default();
        if let Some(book) = self.books.get_mut(&o.code) {
            for r in book.bids.iter_mut().chain(book.asks.iter_mut()) {
                if r.who == from && r.slot as usize == slot {
                    (r.who, r.slot) = (to, free as u8);
                }
            }
        }
        self.rev[from as usize] += 1;
        self.rev[to as usize] += 1;
        // A paused offer handed to someone who is here trades again.
        let paused = |who: u32| self.paused.get(who as usize).copied().unwrap_or(false);
        if o.live() && paused(from) && !paused(to) {
            if let Some(book) = self.books.get_mut(&o.code) {
                let side = if o.buy { &mut book.bids } else { &mut book.asks };
                side.retain(|r| !(r.who == to && r.slot as usize == free));
            }
            self.fill(to, free);
        }
        true
    }

    fn left(&self, r: &Resting) -> u32 {
        let o = &self.offers[r.who as usize][r.slot as usize];
        o.qty - o.done
    }

    /// Place an offer in an empty slot. Its escrow must already have been taken. Matches at
    /// once as far as it can; the rest rests in the book.
    pub fn place(&mut self, who: u32, slot: usize, code: u64, buy: bool, qty: u32, price: i64) -> Result<(), Refusal> {
        if slot >= OFFER_SLOTS || self.offers[who as usize][slot].code != 0 {
            return Err(Refusal::SlotInUse);
        }
        if !tradeable(code) || qty == 0 || qty > MAX_QTY || price <= 0 || price > MAX_PRICE {
            return Err(Refusal::BadOffer);
        }
        self.offers[who as usize][slot] = Offer { code, buy, qty, price, placed: self.clock, ..Offer::default() };
        self.fill(who, slot);
        Ok(())
    }

    /// Match a live offer that is not in the book against the book, then rest what is left.
    fn fill(&mut self, who: u32, slot: usize) {
        let Offer { code, buy, price, .. } = self.offers[who as usize][slot];
        self.rev[who as usize] += 1;
        self.board_rev += 1;
        let mut book = self.books.remove(&code).unwrap_or_default();
        let mut i = 0;
        loop {
            let me = self.offers[who as usize][slot];
            if me.done >= me.qty {
                break;
            }
            let side = if buy { &book.asks } else { &book.bids };
            let Some(&other) = side.get(i) else { break };
            if if buy { other.price > price } else { other.price < price } {
                break;
            }
            // Away for days: their offer waits, and the next one is tried. REV-046: so does
            // an offer of the same owner (no self-trades: they would move the guide).
            if self.paused.get(other.who as usize).copied().unwrap_or(false) || self.same_owner(other.who, who) {
                i += 1;
                continue;
            }
            let q = (me.qty - me.done).min(self.left(&other));
            let p = other.price;
            let (b, s) = if buy { ((who, slot), (other.who, other.slot as usize)) } else { ((other.who, other.slot as usize), (who, slot)) };
            let bo = &mut self.offers[b.0 as usize][b.1];
            bo.done += q;
            bo.value += p * q as i64;
            bo.items += q;
            // A buyer whose limit was above the trade price gets the difference back.
            bo.gold += (bo.price - p) * q as i64;
            let tax = crate::town::tax_at(p, q, self.tax_pct);
            let so = &mut self.offers[s.0 as usize][s.1];
            so.done += q;
            so.value += p * q as i64;
            so.gold += p * q as i64 - tax;
            self.taxed = self.taxed.saturating_add(tax);
            self.traded = (self.traded.0 + q as u64, self.traded.1.saturating_add(p * q as i64));
            self.history.entry(code).or_default().add(p, q);
            if egg_of(code).is_some() || code & STACKABLE == 0 && crate::item::item(code).is_some_and(|it| it.egg_rarity().is_some()) {
                self.egg_fills.push((b.0, s.0, code, q, p * q as i64));
            }
            self.trade_serial += 1;
            if self.trades.len() < TRADES_KEPT {
                let (bo, so) = (self.offers[b.0 as usize][b.1], self.offers[s.0 as usize][s.1]);
                self.trades.push(Trade {
                    tick: self.clock,
                    code,
                    qty: q,
                    price: p,
                    tax,
                    buyer: b.0,
                    seller: s.0,
                    id: self.trade_serial,
                    buy_slot: b.1 as u8,
                    sell_slot: s.1 as u8,
                    buy_placed: bo.placed,
                    sell_placed: so.placed,
                    buy_complete: bo.done >= bo.qty,
                    sell_complete: so.done >= so.qty,
                    taker_buy: buy,
                });
            } else {
                self.trades_dropped += 1;
            }
            let fill = Fill { tick: self.clock, code, qty: q, price: p, buy: true };
            self.record_fill(b.0, fill);
            self.record_fill(s.0, Fill { buy: false, ..fill });
            self.rev[other.who as usize] += 1;
            book.last = p;
            book.volume += q as u64;
            if let Some(g) = self.guides.get_mut(&code) {
                *g = nudge(*g, p);
            }
            if self.left(&other) == 0 {
                if buy { book.asks.remove(i) } else { book.bids.remove(i) };
            }
        }
        if self.offers[who as usize][slot].live() {
            let r = Resting { who, slot: slot as u8, price };
            Self::rest(&mut book, buy, r);
        }
        self.books.insert(code, book);
    }

    fn rest(book: &mut Book, buy: bool, r: Resting) {
        if buy {
            let at = book.bids.partition_point(|b| b.price >= r.price);
            book.bids.insert(at, r);
        } else {
            let at = book.asks.partition_point(|a| a.price <= r.price);
            book.asks.insert(at, r);
        }
    }

    /// Put back an offer saved by an earlier run, as it was, without matching: what rested
    /// together before rests together again.
    pub fn restore(&mut self, who: u32, slot: usize, o: Offer) {
        // DR-02: read through `listing`, whatever `--market-rarity` says, so an offer listed
        // with its rarity is never read back as Common.
        let o = Offer { code: listing(o.code), ..o };
        if slot >= OFFER_SLOTS || o.code == 0 || !tradeable(o.code) {
            return;
        }
        self.offers[who as usize][slot] = o;
        self.rev[who as usize] += 1;
        if o.live() {
            let book = self.books.entry(o.code).or_default();
            Self::rest(book, o.buy, Resting { who, slot: slot as u8, price: o.price });
        }
    }

    /// Put back a saved offer that can no longer trade (its thing cannot be listed any
    /// more): closed, with its unsold goods or unspent gold waiting in the slot to be
    /// collected, so nothing it held is lost. Never enters a book.
    pub fn restore_closed(&mut self, who: u32, slot: usize, o: Offer) {
        if slot >= OFFER_SLOTS || o.code == 0 {
            return;
        }
        let (gold, items) = (o.held_gold(), o.held_items());
        self.offers[who as usize][slot] = Offer { gold, items, aborted: true, ..o };
        self.rev[who as usize] += 1;
    }

    /// Take an offer out of the exchange altogether, as it stands: its character is going to
    /// another world, which restores it into its own books. Returns what the slot held.
    pub fn withdraw(&mut self, who: u32, slot: usize) -> Offer {
        let Some(o) = self.offers.get_mut(who as usize).and_then(|s| s.get_mut(slot)) else { return Offer::default() };
        let o = std::mem::take(o);
        if o.code == 0 {
            return o;
        }
        if let Some(book) = self.books.get_mut(&o.code) {
            book.bids.retain(|r| !(r.who == who && r.slot as usize == slot));
            book.asks.retain(|r| !(r.who == who && r.slot as usize == slot));
        }
        self.rev[who as usize] += 1;
        self.board_rev += 1;
        o
    }

    /// Stop an offer: what it has not traded comes back to its slot, to be collected.
    pub fn abort(&mut self, who: u32, slot: usize) {
        let Some(o) = self.offers.get_mut(who as usize).and_then(|s| s.get_mut(slot)) else { return };
        if !o.live() {
            return;
        }
        let left = o.qty - o.done;
        if o.buy {
            o.gold += left as i64 * o.price;
        } else {
            o.items += left;
        }
        o.aborted = true;
        let (code, buy) = (o.code, o.buy);
        // What a buy did not get does not count against the buy limit.
        if buy {
            if let Some(e) = self.bought.get_mut(&(who, code)) {
                e.1 = e.1.saturating_sub(left);
            }
        }
        if let Some(book) = self.books.get_mut(&code) {
            let side = if buy { &mut book.bids } else { &mut book.asks };
            side.retain(|r| !(r.who == who && r.slot as usize == slot));
        }
        self.rev[who as usize] += 1;
        self.board_rev += 1;
    }

    /// Take what waits in a slot: up to `room` goods, and all the coins. A finished offer with
    /// nothing left waiting frees its slot. Returns (code, coins, goods).
    pub fn collect(&mut self, who: u32, slot: usize, room: u32) -> (u64, i64, u32) {
        let Some(o) = self.offers.get_mut(who as usize).and_then(|s| s.get_mut(slot)) else { return (0, 0, 0) };
        let (gold, items) = (o.gold, o.items.min(room));
        o.gold = 0;
        o.items -= items;
        let code = o.code;
        if !o.live() && o.items == 0 {
            *o = Offer::default();
        }
        self.rev[who as usize] += 1;
        (code, gold, items)
    }

    pub fn quote(&self, code: u64) -> Quote {
        let Some(b) = self.books.get(&code) else { return Quote { code, ..Quote::default() } };
        let sum = |side: &[Resting], price: i64| side.iter().filter(|r| r.price == price).map(|r| self.left(r)).sum();
        let (bid, ask) = (b.bids.first().map_or(0, |r| r.price), b.asks.first().map_or(0, |r| r.price));
        Quote { code, bid, bid_qty: sum(&b.bids, bid), ask, ask_qty: sum(&b.asks, ask), last: b.last, volume: b.volume }
    }

    /// Units waiting on each side of a thing's book, at every price (MKT-005: order depth).
    pub fn depth(&self, code: u64) -> (u64, u64) {
        self.books.get(&code).map_or((0, 0), |b| (b.bids.iter().map(|r| self.left(r) as u64).sum(), b.asks.iter().map(|r| self.left(r) as u64).sum()))
    }

    /// Things with offers waiting in their book (MKT-005).
    pub fn listed_codes(&self) -> Vec<u64> {
        self.books.iter().filter(|(_, b)| !b.bids.is_empty() || !b.asks.is_empty()).map(|(&c, _)| c).collect()
    }

    /// What has sold, most traded first, for the board. Offers still waiting are not shown:
    /// the board is what things actually sell for.
    pub fn board(&self, n: usize) -> Vec<Quote> {
        let mut all: Vec<Quote> = self.books.iter().filter(|(_, b)| b.volume > 0).map(|(&code, _)| self.quote(code)).collect();
        all.sort_by_key(|q| (std::cmp::Reverse(q.volume), q.code));
        all.truncate(n);
        all
    }

    /// All the gold the exchange holds: unspent buys and coins waiting to be collected.
    pub fn held_gold(&self) -> i64 {
        self.offers.iter().flatten().fold(0i64, |a, o| a.saturating_add(o.held_gold()))
    }

    /// How much of a stackable good the exchange holds.
    pub fn held_stack(&self, k: usize) -> u64 {
        self.offers.iter().flatten().filter(|o| o.code == stackable(k)).map(|o| o.held_items() as u64).sum()
    }

    /// Check the books against the offers: every live offer rests exactly once, on the right
    /// side, and both sides are in price order. For tests.
    pub fn check(&self) -> Result<(), String> {
        let mut count = 0usize;
        for (code, b) in &self.books {
            if b.bids.windows(2).any(|w| w[0].price < w[1].price) || b.asks.windows(2).any(|w| w[0].price > w[1].price) {
                return Err(format!("book {code} out of order"));
            }
            for (side, buy) in [(&b.bids, true), (&b.asks, false)] {
                for r in side.iter() {
                    let o = &self.offers[r.who as usize][r.slot as usize];
                    if !o.live() || o.buy != buy || o.code != *code || o.price != r.price {
                        return Err(format!("book {code} holds a stale offer of {}", r.who));
                    }
                    count += 1;
                }
            }
            let awake = |r: &&Resting| !self.paused.get(r.who as usize).copied().unwrap_or(false);
            if let (Some(bid), Some(ask)) = (b.bids.iter().find(awake), b.asks.iter().find(awake)) {
                if bid.price >= ask.price {
                    return Err(format!("book {code} is crossed"));
                }
            }
        }
        let live = self.offers.iter().flatten().filter(|o| o.live()).count();
        if live != count {
            return Err(format!("{live} live offers but {count} in the books"));
        }
        Ok(())
    }
}

/// An offer as saved: `code:buy:qty:done:price:value:gold:items:aborted`.
pub fn offer_text(o: &Offer) -> String {
    format!("{}:{}:{}:{}:{}:{}:{}:{}:{}", o.code, o.buy as u8, o.qty, o.done, o.price, o.value, o.gold, o.items, o.aborted as u8)
}

pub fn offer_parse(s: &str) -> Option<Offer> {
    let f: Vec<i64> = s.split(':').map(|x| x.parse().ok()).collect::<Option<_>>()?;
    if f.len() != 9 || f.iter().any(|&v| v < 0) {
        return None;
    }
    let o = Offer { code: f[0] as u64, buy: f[1] != 0, qty: f[2] as u32, done: f[3] as u32, price: f[4], value: f[5], gold: f[6], items: f[7] as u32, aborted: f[8] != 0, placed: -1 };
    if o.code == 0 || o.done > o.qty {
        return None;
    }
    // Past today's limits (a limit lowered since it was saved): it cannot trade again, but
    // what it holds still comes back, waiting in a closed offer (economy audit finding 10).
    if o.price > MAX_PRICE || o.qty > MAX_QTY {
        return Some(Offer { gold: o.held_gold(), items: o.held_items(), aborted: true, ..o });
    }
    Some(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ex(n: usize) -> Exchange {
        let mut e = Exchange { tax_pct: crate::town::EXCHANGE_TAX_PCT, ..Exchange::default() };
        for _ in 0..n {
            e.add_trader();
        }
        e
    }

    #[test]
    fn trades_at_the_resting_price_and_taxes_the_seller() {
        let mut e = ex(3);
        let sword = 10;
        e.place(0, 0, sword, false, 3, 1000).unwrap();
        e.place(1, 0, sword, true, 2, 1200).unwrap();
        let (s, b) = (e.offers[0][0], e.offers[1][0]);
        assert_eq!((b.done, b.items, b.gold), (2, 2, 400), "paid 1000 each, got 200 each back");
        assert_eq!((s.done, s.gold), (2, 2000 - 40), "2% of each 1000-coin sale is burned");
        assert_eq!(e.taxed, 40);
        assert!(!b.live() && s.live());
        // The remaining one rests; a lower bid rests beside it without trading.
        e.place(2, 3, sword, true, 1, 900).unwrap();
        assert_eq!(e.quote(sword), Quote { code: sword, bid: 900, bid_qty: 1, ask: 1000, ask_qty: 1, last: 1000, volume: 2 });
        e.check().unwrap();
        // Oldest first within a price: a second seller at the same price waits behind.
        e.place(1, 1, sword, false, 1, 900).unwrap();
        assert_eq!(e.offers[2][3].items, 1);
        assert_eq!(e.offers[1][1].gold, 900 - 18);
        e.check().unwrap();
    }

    #[test]
    fn abort_hands_back_and_collect_frees_the_slot() {
        let mut e = ex(2);
        e.place(0, 0, stackable(3), true, 10, 30).unwrap();
        assert_eq!(e.held_gold(), 300);
        e.place(1, 0, stackable(3), false, 4, 25).unwrap();
        assert_eq!(e.offers[0][0].items, 4);
        assert_eq!(e.held_stack(3), 4);
        e.abort(0, 0);
        assert_eq!(e.offers[0][0].gold, 6 * 30);
        e.check().unwrap();
        // Only room for three: one stays waiting, and so does the slot.
        assert_eq!(e.collect(0, 0, 3), (stackable(3), 180, 3));
        assert_eq!(e.offers[0][0].items, 1);
        assert_eq!(e.collect(0, 0, 9), (stackable(3), 0, 1));
        assert_eq!(e.offers[0][0], Offer::default());
        assert_eq!(e.place(1, 0, 10, true, 1, 5), Err(Refusal::SlotInUse));
        assert_eq!(e.place(1, 1, 0, true, 1, 5), Err(Refusal::BadOffer));
    }

    #[test]
    fn own_offers_never_match_and_saves_read_back() {
        // REV-046 (2026-12-16): a trader's own offers never fill each other (they used to: one
        // self-trade moved a guide), and neither do two characters of one account.
        let mut e = ex(3);
        e.place(0, 0, 10, false, 2, 100).unwrap();
        e.place(0, 1, 10, true, 1, 200).unwrap();
        assert_eq!(e.offers[0][1].done, 0, "no buying your own listing");
        assert!(e.books[&10].last == 0 && e.trades.is_empty() && !e.guides.contains_key(&10), "nothing traded, no guide moved");
        e.link_owner(0, 2);
        e.place(2, 0, 10, true, 1, 200).unwrap();
        assert_eq!(e.offers[2][0].done, 0, "nor from another character of the same account");
        e.place(1, 0, 10, true, 1, 150).unwrap();
        assert_eq!(e.offers[1][0].done, 1, "another player buys");
        assert_eq!(e.offers[0][0].gold, 98, "the seller pays the tax");
        assert_eq!(e.books[&10].last, 100);
        e.abort(0, 1);
        e.abort(2, 0);
        e.check().unwrap();
        for o in e.offers.iter().flatten().filter(|o| o.code != 0) {
            // The placing tick belongs to this run and is not saved (MKT-003).
            assert_eq!(offer_parse(&offer_text(o)), Some(Offer { placed: -1, ..*o }));
        }
        assert_eq!(offer_parse("1:2:3"), None);
    }

    /// MKT-003 (P121 §29): each trade carries its number in the run, both offers (slot, when
    /// placed, whether this trade completed them) and the side that took the resting offer.
    #[test]
    fn each_side_keeps_its_last_fills_and_they_move_with_the_purse() {
        let mut e = ex(3);
        e.clock = 30;
        e.place(0, 0, 10, false, 3, 1000).unwrap();
        e.place(1, 0, 10, true, 2, 1200).unwrap();
        assert_eq!(e.recent[0].iter().copied().collect::<Vec<_>>(), vec![Fill { tick: 30, code: 10, qty: 2, price: 1000, buy: false }]);
        assert_eq!(e.recent[1].iter().copied().collect::<Vec<_>>(), vec![Fill { tick: 30, code: 10, qty: 2, price: 1000, buy: true }]);
        assert!(e.recent[2].is_empty() && e.recent_rev[2] == 0, "nothing for a bystander");
        let rev = e.recent_rev[1];
        e.ask_recent(1);
        assert_ne!(e.recent_rev[1], rev, "asking sends it again");
        // Bounded: only the newest RECENT_FILLS stay.
        for k in 0..30 {
            e.clock = 100 + k;
            e.place(0, 1, 11, false, 1, 50).unwrap();
            e.place(1, 1, 11, true, 1, 50).unwrap();
            e.collect(0, 1, 99);
            e.collect(1, 1, 99);
        }
        assert_eq!(e.recent[1].len(), RECENT_FILLS);
        assert_eq!(e.recent[1].back().unwrap().tick, 129, "newest last");
        // The purse moves to another character of the account: so does the history.
        e.move_recent(1, 2);
        assert!(e.recent[1].is_empty());
        assert_eq!(e.recent[2].len(), RECENT_FILLS);
    }

    #[test]
    fn trades_carry_their_orders() {
        let mut e = ex(3);
        e.clock = 100;
        e.place(0, 2, 10, false, 3, 1000).unwrap();
        e.clock = 160;
        e.place(1, 5, 10, true, 2, 1200).unwrap();
        e.clock = 200;
        e.place(2, 0, 10, true, 1, 1000).unwrap();
        let t = &e.trades;
        assert_eq!(t.len(), 2);
        assert_eq!((t[0].id, t[0].buy_slot, t[0].sell_slot, t[0].buy_placed, t[0].sell_placed), (1, 5, 2, 160, 100));
        assert_eq!((t[0].buy_complete, t[0].sell_complete, t[0].taker_buy), (true, false, true));
        assert_eq!((t[1].id, t[1].buyer, t[1].sell_complete, t[1].tick), (2, 2, true, 200));
        assert_eq!(e.trade_serial, 2);
    }

    #[test]
    fn guide_prices_follow_trades_demand_and_drift_home() {
        let mut e = ex(2);
        let sword = 10;
        e.guides.insert(sword, 1000);
        e.place(0, 0, sword, false, 1, 2000).unwrap();
        e.place(1, 0, sword, true, 1, 2000).unwrap();
        assert_eq!(e.guide(sword, 1000), 1050, "a trade pulls the guide at most 5%");
        // Demand: buyers waiting and nobody selling push it up, up to 2% a step.
        e.place(1, 1, sword, true, 5, 900).unwrap();
        e.drift(sword, 1000);
        let up = e.guide(sword, 1000);
        assert!(up > 1050 && up <= 1050 + 21, "{up}");
        // With nothing waiting it drifts back toward the default, and never past 4x or 1/4.
        e.abort(1, 1);
        for _ in 0..2000 {
            e.drift(sword, 1000);
        }
        assert!((1000..1060).contains(&e.guide(sword, 1000)), "{}", e.guide(sword, 1000));
        e.check().unwrap();
    }

    /// S48 candidate (`--guide-unbounded`, off by default): trades far above the initial
    /// guide pull the guide past four times it only when the band is off. Live keeps the band.
    #[test]
    fn the_guide_band_is_live_and_the_unbounded_guide_a_candidate() {
        for unbounded in [false, true] {
            let mut e = ex(2);
            e.guide_unbounded = unbounded;
            let sword = 10;
            e.guides.insert(sword, 1000);
            for _ in 0..200 {
                e.place(0, 0, sword, false, 1, 50_000).unwrap();
                e.place(1, 0, sword, true, 1, 50_000).unwrap();
                e.collect(0, 0, 1);
                e.collect(1, 0, 1);
                e.drift(sword, 1000);
            }
            let g = e.guide(sword, 1000);
            if unbounded {
                assert!(g > 10_000, "follows what it sells for: {g}");
            } else {
                assert_eq!(g, 4000, "held at four times the initial guide");
            }
            assert_eq!(e.history[&sword].trades, 200);
            assert_eq!(e.history[&sword].mean(), 50_000);
            e.check().unwrap();
        }
    }

    #[test]
    fn buy_limits_follow_the_account_purse() {
        let mut e = ex(3);
        e.count_bought(0, 10, 5, 100, 6);
        e.move_limits(0, 1, 20, 100);
        assert_eq!(e.buy_room(0, 10, 20, 100, 8), 8, "the old character holds nothing now");
        assert_eq!(e.buy_room(1, 10, 20, 100, 8), 2, "a new character of the account gets no fresh room");
        e.count_bought(2, 10, 40, 100, 1);
        e.move_limits(1, 2, 50, 100);
        assert_eq!(e.buy_room(2, 10, 50, 100, 8), 1, "counts add up");
        assert_eq!(e.buy_room(2, 10, 139, 100, 8), 1, "the later window holds");
        assert_eq!(e.buy_room(2, 10, 140, 100, 8), 8);
    }

    #[test]
    fn buy_limits_count_over_a_window() {
        let mut e = ex(1);
        assert_eq!(e.buy_room(0, 10, 0, 100, 8), 8);
        e.count_bought(0, 10, 5, 100, 6);
        assert_eq!(e.buy_room(0, 10, 50, 100, 8), 2);
        assert_eq!(e.buy_room(0, 11, 50, 100, 8), 8, "per thing");
        assert_eq!(e.buy_room(0, 10, 105, 100, 8), 8, "a new window");
        // An aborted buy gives back what it did not get.
        e.place(0, 0, 10, true, 6, 50).unwrap();
        e.abort(0, 0);
        assert_eq!(e.buy_room(0, 10, 50, 100, 8), 8);
    }

    #[test]
    fn paused_offers_wait_and_trade_on_return() {
        let mut e = ex(3);
        e.place(0, 0, 10, false, 1, 100).unwrap();
        e.set_paused(0, true);
        e.place(1, 0, 10, true, 1, 150).unwrap();
        assert_eq!(e.offers[1][0].done, 0, "an away seller's offer does not trade");
        e.check().unwrap();
        // Another seller is found past the paused one.
        e.place(2, 0, 10, false, 1, 120).unwrap();
        assert_eq!(e.offers[1][0].done, 1);
        e.place(1, 1, 10, true, 1, 150).unwrap();
        assert_eq!(e.offers[1][1].done, 0);
        // Back again: it trades at once, at its own (resting) price for the waiting buyer.
        e.set_paused(0, false);
        assert_eq!((e.offers[0][0].done, e.offers[1][1].done), (1, 1));
        assert_eq!(e.offers[1][1].gold, 0, "the buyer's offer was there first: it pays its own price");
        e.check().unwrap();
    }

    /// Economy audit finding 10: a saved offer past today's price or quantity limit used to
    /// read back as nothing, and the gold or goods it held were gone.
    #[test]
    fn a_saved_offer_past_the_limits_keeps_what_it_holds() {
        let buy = Offer { code: stackable(0), buy: true, qty: 3, done: 1, price: MAX_PRICE + 1, value: 0, gold: 7, items: 1, aborted: false, placed: -1 };
        let back = offer_parse(&offer_text(&buy)).expect("it reads back");
        assert_eq!((back.held_gold(), back.held_items(), back.live()), (buy.held_gold(), buy.held_items(), false));
        let sell = Offer { code: stackable(0), buy: false, qty: MAX_QTY + 5, done: 2, price: 10, value: 20, gold: 19, items: 0, aborted: false, placed: -1 };
        let back = offer_parse(&offer_text(&sell)).expect("it reads back");
        assert_eq!((back.held_gold(), back.held_items(), back.live()), (sell.held_gold(), sell.held_items(), false));
    }
}
