//! Trading messages: the bank, the shop and the Market.
//!
//! Requests are one fixed-size message (`C_TRADE`). The state comes back in one message
//! (`S_TRADE`), sent only to its owner, only while they are in a safe place, and only when it
//! has changed: banked gold, the bank chests, the offer slots, the price of the thing the
//! player is looking at, and the board of the busiest things on the market.

/// `C_TRADE, op, a, b, code (u64), quantity (u32), price (u32)`.
pub const C_TRADE: u8 = 4;
pub const TRADE_BYTES: usize = 24;
/// Move between bank slot `a` and pack slot `b` (255: the first free one); `qty` 1 means into
/// the bank, 0 out of it. Materials join stacks of the same; anything else swaps.
pub const TR_VAULT: u8 = 1;
/// Buy `qty` of `code` from the shop (`town::shop_catalogue`).
pub const TR_SHOP_BUY: u8 = 2;
/// Sell the item in pack slot `a` to the shop.
// 3 was selling to the shop, which no longer buys anything.
/// Place an offer in slot `a`: `b` is 1 to buy, 0 to sell; `code`, `qty`, `price` each.
pub const TR_OFFER: u8 = 4;
/// Abort the offer in slot `a`.
pub const TR_ABORT: u8 = 5;
/// Collect what waits in slot `a` (255: every slot).
pub const TR_COLLECT: u8 = 6;
/// Look up the market for `code`: its quote comes back in the state.
pub const TR_QUOTE: u8 = 7;
/// Buy gold package `a` (`town::GOLD_PACKS`); a placeholder that grants it, anywhere.
pub const TR_BUY_GOLD: u8 = 8;
/// Swap bank slots `a` and `b`.
pub const TR_VAULT_SWAP: u8 = 9;
/// Buy eight more bank slots.
pub const TR_VAULT_UPGRADE: u8 = 10;
/// Sort the bank: materials merged into full stacks, then by kind, best first.
pub const TR_VAULT_SORT: u8 = 11;
/// Swap bank slot `a` with worn slot `b` (weapon, ability, armour, ring): wear gear straight
/// from the bank, or bank what you wear. What goes on must fit the slot and the class.
pub const TR_VAULT_WEAR: u8 = 12;
/// Player-to-player trades, in Pocket Dim (see `BarterState`). Ask the character `code` (an
/// entity id) to trade; if they asked first, the trade opens.
pub const TR_P_ASK: u8 = 13;
/// Put pack slot `a` on the open trade, or take it back off.
pub const TR_P_OFFER: u8 = 14;
// 15 was offering gold: gold is not traded between players (Austin, 2026-12-12).
/// Accept the open trade as it stands at offer revision `qty`.
pub const TR_P_ACCEPT: u8 = 16;
/// Close the open trade (or withdraw an ask).
pub const TR_P_CANCEL: u8 = 17;
/// Take `code` coins out of the bank into the pack (0: all of them, up to a stack's cap).
pub const TR_COINS: u8 = 18;

pub const S_TRADE: u8 = 6;
/// A player-to-player trade: the player's own and the other side's offer. Sent when it
/// changes, and once more when it ends (`partner` then says with whom, `ended` why).
pub const S_BARTER: u8 = 7;
/// Items each side may offer.
pub const BARTER_SLOTS: usize = 12;
pub const BARTER_BYTES: usize = 1 + 4 + 4 + 2 + 1 + 1 + 1 + 2 * BARTER_SIDE_BYTES;
pub const BARTER_SIDE_BYTES: usize = 1 + 2 + BARTER_SLOTS * 9;
/// Why a trade ended (`BarterState::ended`): still open, done, the other side closed it, you
/// did, too far apart, someone left Pocket Dim.
pub const BARTER_OPEN: u8 = 0;
pub const BARTER_DONE: u8 = 1;
pub const BARTER_THEY_CANCELLED: u8 = 2;
pub const BARTER_YOU_CANCELLED: u8 = 3;
pub const BARTER_FAR: u8 = 4;
pub const BARTER_LEFT: u8 = 5;
/// A note on an open trade: you have no room, they have no room.
pub const BARTER_NOTE_YOUR_ROOM: u8 = 1;
pub const BARTER_NOTE_THEIR_ROOM: u8 = 2;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BarterOffer {
    pub accepted: bool,
    /// Positions whose item was taken back or swapped (a bit each): they pulse red.
    pub changed: u16,
    /// The pack slot at each position (255: empty; only meaningful for your own side).
    pub slots: [u8; BARTER_SLOTS],
    pub items: [u64; BARTER_SLOTS],
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct BarterState {
    /// Goes up with every change the player can see.
    pub rev: u32,
    /// The offer revision: an accept names it.
    pub offer_rev: u32,
    /// The other character (entity id).
    pub partner: u16,
    pub ended: u8,
    pub note: u8,
    pub open: bool,
    pub mine: BarterOffer,
    pub theirs: BarterOffer,
}

impl BarterState {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(S_BARTER);
        out.extend_from_slice(&self.rev.to_le_bytes());
        out.extend_from_slice(&self.offer_rev.to_le_bytes());
        out.extend_from_slice(&self.partner.to_le_bytes());
        out.extend_from_slice(&[self.ended, self.note, self.open as u8]);
        for o in [&self.mine, &self.theirs] {
            out.push(o.accepted as u8);
            out.extend_from_slice(&o.changed.to_le_bytes());
            out.extend_from_slice(&o.slots);
            for i in &o.items {
                out.extend_from_slice(&i.to_le_bytes());
            }
        }
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        if b.len() != BARTER_BYTES || b[0] != S_BARTER {
            return None;
        }
        let mut r = Reader(b, 1);
        let (rev, offer_rev) = (r.u32()?, r.u32()?);
        let partner = u16::from_le_bytes(r.take::<2>()?);
        let (ended, note, open) = (r.u8()?, r.u8()?, r.u8()? != 0);
        let mut side = || -> Option<BarterOffer> {
            let flags = r.u8()?;
            let changed = u16::from_le_bytes(r.take::<2>()?);
            let slots = r.take::<BARTER_SLOTS>()?;
            let mut items = [0; BARTER_SLOTS];
            for i in &mut items {
                *i = r.u64()?;
            }
            Some(BarterOffer { accepted: flags & 1 != 0, changed, slots, items })
        };
        let mine = side()?;
        let theirs = side()?;
        Some(BarterState { rev, offer_rev, partner, ended, note, open, mine, theirs })
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TradeReq {
    pub op: u8,
    pub a: u8,
    pub b: u8,
    pub code: u64,
    pub qty: u32,
    /// Gold each: 64 bits on the wire since protocol 107 (stability pass), so a price past
    /// 4.29 billion needs no new format. The game's own cap is `town::MAX_PRICE`.
    pub price: u64,
}

impl TradeReq {
    /// A bank request (`TR_VAULT`, `TR_VAULT_SWAP`, `TR_VAULT_WEAR`) whose slots may pass 255
    /// (protocol 144, banks up to 420): `a` and `b` carry the low bytes, `price` (unused by
    /// these ops) the high bytes, `a`'s in bits 0-7 and `b`'s in bits 8-15.
    pub fn bank(op: u8, a: u16, b: u16) -> Self {
        Self { op, a: a as u8, b: b as u8, price: (a >> 8) as u64 | ((b >> 8) as u64) << 8, ..Self::default() }
    }

    /// A bank request's first slot (see `bank`).
    pub fn bank_a(&self) -> u16 {
        self.a as u16 | ((self.price & 0xFF) as u16) << 8
    }

    /// A bank request's second slot (see `bank`).
    pub fn bank_b(&self) -> u16 {
        self.b as u16 | (((self.price >> 8) & 0xFF) as u16) << 8
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[C_TRADE, self.op, self.a, self.b]);
        out.extend_from_slice(&self.code.to_le_bytes());
        out.extend_from_slice(&self.qty.to_le_bytes());
        out.extend_from_slice(&self.price.to_le_bytes());
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let code = |i: usize| u(i) as u64 | (u(i + 4) as u64) << 32;
        (b.len() == TRADE_BYTES && b[0] == C_TRADE).then(|| Self { op: b[1], a: b[2], b: b[3], code: code(4), qty: u(12), price: code(16) })
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct OfferRec {
    pub code: u64,
    pub buy: bool,
    pub aborted: bool,
    pub qty: u32,
    pub done: u32,
    pub price: u64,
    pub value: u64,
    pub gold: u64,
    pub items: u32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct QuoteRec {
    pub code: u64,
    /// Prices are 64 bits since protocol 107; counts stay 32.
    pub bid: u64,
    pub bid_qty: u32,
    pub ask: u64,
    pub ask_qty: u32,
    pub last: u64,
    pub volume: u32,
    /// The guide price, and how many more the player may buy in this four hours (0 on the
    /// board; `NO_LIMIT` when the thing has no buy limit).
    pub guide: u64,
    pub limit: u32,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct TradeState {
    pub bank: u64,
    pub vault: Vec<u64>,
    pub offers: Vec<OfferRec>,
    pub quote: QuoteRec,
    pub board: Vec<QuoteRec>,
    /// The last refused request: why (`town::REFUSE_*` in lw-shared; 0 none) and a count that
    /// changes with every refusal (protocol 125, REV-016).
    pub refused: (u8, u8),
    /// The instance id of each bank slot, as `vault` (0: none), for the owner only
    /// (PERSIST-008, 2026-12-16). Last in the message: an older server sends none (empty), an
    /// older client reads past them.
    pub vault_ids: Vec<u64>,
}

/// `QuoteRec::limit` for a thing with no buy limit (equipment since 2026-12-14).
pub const NO_LIMIT: u32 = u32::MAX;

fn put_quote(out: &mut Vec<u8>, q: &QuoteRec) {
    out.extend_from_slice(&q.code.to_le_bytes());
    out.extend_from_slice(&q.bid.to_le_bytes());
    out.extend_from_slice(&q.bid_qty.to_le_bytes());
    out.extend_from_slice(&q.ask.to_le_bytes());
    out.extend_from_slice(&q.ask_qty.to_le_bytes());
    out.extend_from_slice(&q.last.to_le_bytes());
    out.extend_from_slice(&q.volume.to_le_bytes());
    out.extend_from_slice(&q.guide.to_le_bytes());
    out.extend_from_slice(&q.limit.to_le_bytes());
}

struct Reader<'a>(&'a [u8], usize);

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let v = self.0.get(self.1..self.1 + N)?.try_into().ok()?;
        self.1 += N;
        Some(v)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take::<2>().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take::<4>().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take::<8>().map(u64::from_le_bytes)
    }
    fn quote(&mut self) -> Option<QuoteRec> {
        Some(QuoteRec { code: self.u64()?, bid: self.u64()?, bid_qty: self.u32()?, ask: self.u64()?, ask_qty: self.u32()?, last: self.u64()?, volume: self.u32()?, guide: self.u64()?, limit: self.u32()? })
    }
}

impl TradeState {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(S_TRADE);
        out.extend_from_slice(&self.bank.to_le_bytes());
        // Protocol 144: bank sizes go past 255 slots (`town::VAULT_MAX` 420), so the counts are u16.
        out.extend_from_slice(&(self.vault.len().min(u16::MAX as usize) as u16).to_le_bytes());
        for v in &self.vault {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(self.offers.len() as u8);
        for o in &self.offers {
            out.extend_from_slice(&o.code.to_le_bytes());
            out.push(o.buy as u8 | (o.aborted as u8) << 1);
            out.extend_from_slice(&o.qty.to_le_bytes());
            out.extend_from_slice(&o.done.to_le_bytes());
            out.extend_from_slice(&o.price.to_le_bytes());
            out.extend_from_slice(&o.value.to_le_bytes());
            out.extend_from_slice(&o.gold.to_le_bytes());
            out.extend_from_slice(&o.items.to_le_bytes());
        }
        put_quote(out, &self.quote);
        out.push(self.board.len() as u8);
        for q in &self.board {
            put_quote(out, q);
        }
        out.push(self.refused.0);
        out.push(self.refused.1);
        out.extend_from_slice(&(self.vault_ids.len().min(u16::MAX as usize) as u16).to_le_bytes());
        for v in self.vault_ids.iter().take(u16::MAX as usize) {
            out.extend_from_slice(&v.to_le_bytes());
        }
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let mut r = Reader(b, 0);
        if r.u8()? != S_TRADE {
            return None;
        }
        let bank = r.u64()?;
        let n = r.u16()?;
        let vault = (0..n).map(|_| r.u64()).collect::<Option<_>>()?;
        let n = r.u8()?;
        let mut offers = Vec::new();
        for _ in 0..n {
            let code = r.u64()?;
            let flags = r.u8()?;
            offers.push(OfferRec { code, buy: flags & 1 != 0, aborted: flags & 2 != 0, qty: r.u32()?, done: r.u32()?, price: r.u64()?, value: r.u64()?, gold: r.u64()?, items: r.u32()? });
        }
        let quote = r.quote()?;
        let n = r.u8()?;
        let board = (0..n).map(|_| r.quote()).collect::<Option<_>>()?;
        let refused = (r.u8()?, r.u8()?);
        let vault_ids = match r.u16() {
            Some(n) => (0..n).map(|_| r.u64()).collect::<Option<_>>().unwrap_or_default(),
            None => Vec::new(),
        };
        Some(TradeState { bank, vault, offers, quote, board, refused, vault_ids })
    }
}

/// One of the player's own Market fills (`S_MARKET_HISTORY`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarketFill {
    /// The code as the Market's book keys it: a plain listing code, or with `--market-rarity`
    /// one that keeps the rarity (`lw_shared::town`).
    pub code: u64,
    pub qty: u32,
    /// Gold each.
    pub price: u64,
    /// The player's side: bought (true) or sold.
    pub buy: bool,
    /// When, in unix seconds (the server's clock).
    pub unix: u32,
}

/// `MARKET_FILL_BYTES` per fill: code u64, qty u32, price u64, flags u8 (bit 0 bought), unix u32.
pub const MARKET_FILL_BYTES: usize = 25;

/// The player's latest fills, oldest first (at most 255; the server keeps 20).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MarketHistory {
    pub fills: Vec<MarketFill>,
}

impl MarketHistory {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(crate::S_MARKET_HISTORY);
        out.push(self.fills.len().min(255) as u8);
        for f in self.fills.iter().take(255) {
            out.extend_from_slice(&f.code.to_le_bytes());
            out.extend_from_slice(&f.qty.to_le_bytes());
            out.extend_from_slice(&f.price.to_le_bytes());
            out.push(f.buy as u8);
            out.extend_from_slice(&f.unix.to_le_bytes());
        }
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let mut r = Reader(b, 0);
        if r.u8()? != crate::S_MARKET_HISTORY {
            return None;
        }
        let n = r.u8()?;
        let fills = (0..n).map(|_| Some(MarketFill { code: r.u64()?, qty: r.u32()?, price: r.u64()?, buy: r.u8()? & 1 != 0, unix: r.u32()? })).collect::<Option<_>>()?;
        Some(MarketHistory { fills })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trade_messages_round_trip() {
        let req = TradeReq { op: TR_OFFER, a: 3, b: 1, code: 0x8000_0003, qty: 40, price: 6_000_000_027 };
        let mut out = Vec::new();
        req.encode(&mut out);
        assert_eq!(out.len(), TRADE_BYTES);
        assert_eq!(TradeReq::decode(&out), Some(req));
        // Bank slots past 255 ride in `price`'s low bytes.
        let r = TradeReq::bank(TR_VAULT_SWAP, 419, 3);
        assert_eq!((r.bank_a(), r.bank_b(), r.a), (419, 3, 419u16 as u8));
        let mut out = Vec::new();
        r.encode(&mut out);
        assert_eq!(TradeReq::decode(&out).map(|r| (r.bank_a(), r.bank_b())), Some((419, 3)));
        assert_eq!(TradeReq::bank(TR_VAULT, u16::MAX, 7).bank_a(), u16::MAX);
        let st = TradeState {
            bank: 12345,
            vault: (0..420).collect(),
            offers: vec![OfferRec { code: 9, buy: true, aborted: true, qty: 5, done: 2, price: 5_000_000_100, value: 200, gold: 300, items: 2 }; 8],
            quote: QuoteRec { code: 9, bid: 90, bid_qty: 1, ask: 4_300_000_110, ask_qty: 2, last: 100, volume: 7, guide: 9_000_000_105, limit: NO_LIMIT },
            board: vec![QuoteRec::default(); 3],
            refused: (3, 7),
            vault_ids: (100..520).collect(),
        };
        let mut out = Vec::new();
        st.encode(&mut out);
        assert_eq!(TradeState::decode(&out), Some(st.clone()));
        // An older server's message ends at the refusal: no ids.
        let old = out.len() - 2 - 8 * 420;
        assert_eq!(TradeState::decode(&out[..old]), Some(TradeState { vault_ids: Vec::new(), ..st }));
        assert_eq!(TradeState::decode(&out[..old - 1]), None);
        let h = MarketHistory { fills: vec![MarketFill { code: 0x8000_0003, qty: 40, price: 6_000_000_027, buy: true, unix: 1_797_000_000 }, MarketFill { code: 9, qty: 1, price: 5, buy: false, unix: 7 }] };
        let mut out = Vec::new();
        h.encode(&mut out);
        assert_eq!(out.len(), 2 + 2 * MARKET_FILL_BYTES);
        assert_eq!(MarketHistory::decode(&out), Some(h));
        assert_eq!(MarketHistory::decode(&out[..out.len() - 1]), None);
        let mut b = BarterState { rev: 9, offer_rev: 4, partner: 77, ended: 0, note: 2, open: true, ..Default::default() };
        b.mine.items[3] = 0xABCD;
        b.mine.slots = [255; BARTER_SLOTS];
        b.theirs = BarterOffer { accepted: true, changed: 5, slots: [1; BARTER_SLOTS], items: [42; BARTER_SLOTS] };
        let mut out = Vec::new();
        b.encode(&mut out);
        assert_eq!(out.len(), BARTER_BYTES);
        assert_eq!(BarterState::decode(&out), Some(b));
    }
}
