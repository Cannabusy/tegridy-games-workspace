//! Per-item order books: a continuous double auction with price-time priority.
//!
//! The market only matches orders. Escrow and settlement are the world's job, so every coin
//! and item still passes through the ledger.

use crate::config::ITEM_COUNT;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Side {
    Buy,
    Sell,
}

#[derive(Clone, Copy, Debug)]
pub struct Order {
    pub who: u32,
    pub qty: u32,
    pub price: i64,
    pub placed: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Fill {
    pub buyer: u32,
    pub seller: u32,
    pub qty: u32,
    pub price: i64,
}

/// An unfilled order handed back to its owner on cancel or expiry.
#[derive(Clone, Copy, Debug)]
pub struct Refund {
    pub who: u32,
    pub item: usize,
    pub side: Side,
    pub qty: u32,
    pub price: i64,
}

#[derive(Default, Clone)]
pub struct Book {
    /// Highest price first, oldest first within a price.
    pub bids: Vec<Order>,
    /// Lowest price first, oldest first within a price.
    pub asks: Vec<Order>,
    pub last: i64,
    pub volume: u64,
    pub trades: u64,
}

#[derive(Default)]
pub struct Market {
    pub books: [Book; ITEM_COUNT],
    /// Cumulative filled quantity per character: `[bought per item.., sold per item..]`.
    pub fills: Vec<[u32; ITEM_COUNT * 2]>,
}

impl Market {
    /// Matches `o` against the book at the resting order's price, then rests any remainder.
    /// New fills are appended to `out`.
    pub fn place(&mut self, item: usize, side: Side, mut o: Order, out: &mut Vec<Fill>) {
        let first = out.len();
        let book = &mut self.books[item];
        match side {
            Side::Buy => {
                while o.qty > 0 {
                    let Some(best) = book.asks.first_mut() else { break };
                    if best.price > o.price || best.who == o.who {
                        break;
                    }
                    let q = o.qty.min(best.qty);
                    out.push(Fill { buyer: o.who, seller: best.who, qty: q, price: best.price });
                    best.qty -= q;
                    o.qty -= q;
                    if best.qty == 0 {
                        book.asks.remove(0);
                    }
                }
                if o.qty > 0 {
                    let at = book.bids.partition_point(|b| b.price >= o.price);
                    book.bids.insert(at, o);
                }
            }
            Side::Sell => {
                while o.qty > 0 {
                    let Some(best) = book.bids.first_mut() else { break };
                    if best.price < o.price || best.who == o.who {
                        break;
                    }
                    let q = o.qty.min(best.qty);
                    out.push(Fill { buyer: best.who, seller: o.who, qty: q, price: best.price });
                    best.qty -= q;
                    o.qty -= q;
                    if best.qty == 0 {
                        book.bids.remove(0);
                    }
                }
                if o.qty > 0 {
                    let at = book.asks.partition_point(|a| a.price <= o.price);
                    book.asks.insert(at, o);
                }
            }
        }
        for f in &out[first..] {
            book.last = f.price;
            book.volume += f.qty as u64;
            book.trades += 1;
            self.fills[f.buyer as usize][item] += f.qty;
            self.fills[f.seller as usize][ITEM_COUNT + item] += f.qty;
        }
    }

    /// Removes every resting order for which `gone` returns true and reports it as a refund.
    fn sweep(&mut self, mut gone: impl FnMut(&Order) -> bool, out: &mut Vec<Refund>) {
        for (item, book) in self.books.iter_mut().enumerate() {
            for (side, orders) in [(Side::Buy, &mut book.bids), (Side::Sell, &mut book.asks)] {
                orders.retain(|o| {
                    if gone(o) {
                        out.push(Refund { who: o.who, item, side, qty: o.qty, price: o.price });
                        false
                    } else {
                        true
                    }
                });
            }
        }
    }

    pub fn cancel_all(&mut self, who: u32, out: &mut Vec<Refund>) {
        self.sweep(|o| o.who == who, out);
    }

    pub fn expire(&mut self, tick: u32, ttl: u32, out: &mut Vec<Refund>) {
        self.sweep(|o| tick.wrapping_sub(o.placed) >= ttl, out);
    }

    pub fn best_bid(&self, item: usize) -> i64 {
        self.books[item].bids.first().map_or(0, |o| o.price)
    }

    pub fn best_ask(&self, item: usize) -> i64 {
        self.books[item].asks.first().map_or(0, |o| o.price)
    }

    /// Gold locked in resting bids.
    pub fn escrow_gold(&self) -> i64 {
        self.books.iter().flat_map(|b| b.bids.iter()).map(|o| o.price * o.qty as i64).sum()
    }

    /// Gold locked in one character's resting bids (ECON-011).
    pub fn escrow_gold_of(&self, who: u32) -> i64 {
        self.books.iter().flat_map(|b| b.bids.iter()).filter(|o| o.who == who).map(|o| o.price * o.qty as i64).sum()
    }

    /// Items locked in resting asks.
    pub fn escrow_items(&self, item: usize) -> u64 {
        self.books[item].asks.iter().map(|o| o.qty as u64).sum()
    }
}
