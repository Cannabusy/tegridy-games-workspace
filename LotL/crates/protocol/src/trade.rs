//! Trading messages: the bank, the shop and the Market.
//!
//! Requests are one fixed-size message (`C_TRADE`). The state comes back in one message
//! (`S_TRADE`), sent only to its owner, only while they are in a safe place, and only when it
//! has changed: banked gold, the bank chests, the offer slots, the price of the thing the
//! player is looking at, and the board of the busiest things on the market.

/// `C_TRADE, op, a, b, code (u64), quantity (u32), price (u32)`.
pub const C_TRADE: u8 = 4;
pub const TRADE_BYTES: usize = 20;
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

pub const S_TRADE: u8 = 6;

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct TradeReq {
    pub op: u8,
    pub a: u8,
    pub b: u8,
    pub code: u64,
    pub qty: u32,
    pub price: u32,
}

impl TradeReq {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[C_TRADE, self.op, self.a, self.b]);
        out.extend_from_slice(&self.code.to_le_bytes());
        out.extend_from_slice(&self.qty.to_le_bytes());
        out.extend_from_slice(&self.price.to_le_bytes());
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let code = |i: usize| u(i) as u64 | (u(i + 4) as u64) << 32;
        (b.len() == TRADE_BYTES && b[0] == C_TRADE).then(|| Self { op: b[1], a: b[2], b: b[3], code: code(4), qty: u(12), price: u(16) })
    }
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct OfferRec {
    pub code: u64,
    pub buy: bool,
    pub aborted: bool,
    pub qty: u32,
    pub done: u32,
    pub price: u32,
    pub value: u64,
    pub gold: u64,
    pub items: u32,
}

#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct QuoteRec {
    pub code: u64,
    pub bid: u32,
    pub bid_qty: u32,
    pub ask: u32,
    pub ask_qty: u32,
    pub last: u32,
    pub volume: u32,
    /// The guide price, and how many more the player may buy in this four hours (0 on the
    /// board).
    pub guide: u32,
    pub limit: u32,
}

#[derive(Clone, Default, Debug, PartialEq, Eq)]
pub struct TradeState {
    pub bank: u64,
    pub vault: Vec<u64>,
    pub offers: Vec<OfferRec>,
    pub quote: QuoteRec,
    pub board: Vec<QuoteRec>,
}

fn put_quote(out: &mut Vec<u8>, q: &QuoteRec) {
    out.extend_from_slice(&q.code.to_le_bytes());
    for v in [q.bid, q.bid_qty, q.ask, q.ask_qty, q.last, q.volume, q.guide, q.limit] {
        out.extend_from_slice(&v.to_le_bytes());
    }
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
    fn u32(&mut self) -> Option<u32> {
        self.take::<4>().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take::<8>().map(u64::from_le_bytes)
    }
    fn quote(&mut self) -> Option<QuoteRec> {
        Some(QuoteRec { code: self.u64()?, bid: self.u32()?, bid_qty: self.u32()?, ask: self.u32()?, ask_qty: self.u32()?, last: self.u32()?, volume: self.u32()?, guide: self.u32()?, limit: self.u32()? })
    }
}

impl TradeState {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(S_TRADE);
        out.extend_from_slice(&self.bank.to_le_bytes());
        out.push(self.vault.len() as u8);
        for v in &self.vault {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out.push(self.offers.len() as u8);
        for o in &self.offers {
            out.extend_from_slice(&o.code.to_le_bytes());
            out.push(o.buy as u8 | (o.aborted as u8) << 1);
            for v in [o.qty, o.done, o.price] {
                out.extend_from_slice(&v.to_le_bytes());
            }
            out.extend_from_slice(&o.value.to_le_bytes());
            out.extend_from_slice(&o.gold.to_le_bytes());
            out.extend_from_slice(&o.items.to_le_bytes());
        }
        put_quote(out, &self.quote);
        out.push(self.board.len() as u8);
        for q in &self.board {
            put_quote(out, q);
        }
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        let mut r = Reader(b, 0);
        if r.u8()? != S_TRADE {
            return None;
        }
        let bank = r.u64()?;
        let n = r.u8()?;
        let vault = (0..n).map(|_| r.u64()).collect::<Option<_>>()?;
        let n = r.u8()?;
        let mut offers = Vec::new();
        for _ in 0..n {
            let code = r.u64()?;
            let flags = r.u8()?;
            offers.push(OfferRec { code, buy: flags & 1 != 0, aborted: flags & 2 != 0, qty: r.u32()?, done: r.u32()?, price: r.u32()?, value: r.u64()?, gold: r.u64()?, items: r.u32()? });
        }
        let quote = r.quote()?;
        let n = r.u8()?;
        let board = (0..n).map(|_| r.quote()).collect::<Option<_>>()?;
        Some(TradeState { bank, vault, offers, quote, board })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trade_messages_round_trip() {
        let req = TradeReq { op: TR_OFFER, a: 3, b: 1, code: 0x8000_0003, qty: 40, price: 27 };
        let mut out = Vec::new();
        req.encode(&mut out);
        assert_eq!(out.len(), TRADE_BYTES);
        assert_eq!(TradeReq::decode(&out), Some(req));
        let st = TradeState {
            bank: 12345,
            vault: (0..48).collect(),
            offers: vec![OfferRec { code: 9, buy: true, aborted: true, qty: 5, done: 2, price: 100, value: 200, gold: 300, items: 2 }; 8],
            quote: QuoteRec { code: 9, bid: 90, bid_qty: 1, ask: 110, ask_qty: 2, last: 100, volume: 7, guide: 105, limit: 8 },
            board: vec![QuoteRec::default(); 3],
        };
        let mut out = Vec::new();
        st.encode(&mut out);
        assert_eq!(TradeState::decode(&out), Some(st));
        assert_eq!(TradeState::decode(&out[..out.len() - 1]), None);
    }
}
