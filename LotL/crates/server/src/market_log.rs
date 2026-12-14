//! The Market's history on disk (stability pass, Austin 2026-12-14: "persistent completed
//! Market transaction history and historical item price data"). Every completed trade is
//! appended to `market-trades.tsv` in the world's data folder within a second of happening;
//! every hour, each thing that traded gets one line in `market-prices.tsv` with its trades,
//! units, lowest, highest and average price and the guide price at the end of the hour.
//! Both files only grow: nothing here is read back by the game.

use lw_kernel::exchange::Trade;
use std::collections::BTreeMap;

pub const TRADES_HEADER: &str = "unix_time\tworld_secs\tcode\titem\tqty\tprice_each\ttotal\ttax\tbuyer\tseller\n";
pub const PRICES_HEADER: &str = "unix_time\tcode\titem\ttrades\tqty\tlow\thigh\tavg\tguide\n";

/// A thing's name for the logs (blank if the code is not an item).
pub fn item_name(code: u64) -> String {
    lw_kernel::item::item(code).map_or(String::new(), |it| it.name().replace('\t', " "))
}

/// One line per trade. `world_secs` comes from the trade's tick; `who` names a character's
/// account.
pub fn trade_lines(trades: &[Trade], unix: i64, tick_hz: u32, who: impl Fn(u32) -> String) -> String {
    let mut out = String::new();
    for t in trades {
        out += &format!(
            "{unix}\t{}\t{:x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            t.tick / tick_hz as i64,
            t.code,
            item_name(t.code),
            t.qty,
            t.price,
            t.price.saturating_mul(t.qty as i64),
            t.tax,
            who(t.buyer),
            who(t.seller)
        );
    }
    out
}

/// One hour's trades by thing: (trades, units, gold, lowest, highest).
#[derive(Default)]
pub struct Prices {
    hour: BTreeMap<u64, (u64, u64, i64, i64, i64)>,
}

impl Prices {
    pub fn add(&mut self, t: &Trade) {
        let e = self.hour.entry(t.code).or_insert((0, 0, 0, i64::MAX, 0));
        e.0 += 1;
        e.1 += t.qty as u64;
        e.2 = e.2.saturating_add(t.price.saturating_mul(t.qty as i64));
        e.3 = e.3.min(t.price);
        e.4 = e.4.max(t.price);
    }

    /// The hour's lines, one per thing that traded, and a fresh hour. `guide` is a thing's
    /// guide price now.
    pub fn take_lines(&mut self, unix: i64, guide: impl Fn(u64) -> i64) -> String {
        let mut out = String::new();
        for (code, (n, qty, gold, low, high)) in std::mem::take(&mut self.hour) {
            let avg = if qty > 0 { gold / qty as i64 } else { 0 };
            out += &format!("{unix}\t{code:x}\t{}\t{n}\t{qty}\t{low}\t{high}\t{avg}\t{}\n", item_name(code), guide(code));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trades_and_hourly_prices_are_written_as_lines() {
        let sword = lw_kernel::item::weapon(lw_kernel::class::KNIGHT, 2);
        let t = |price: i64, qty: u32| Trade { tick: 300, code: sword, qty, price, tax: 10, buyer: 1, seller: 2 };
        let trades = [t(1_000, 1), t(3_000, 3)];
        let text = trade_lines(&trades, 1_800_000_000, 30, |c| format!("acct{c}"));
        let first: Vec<&str> = text.lines().next().unwrap().split('\t').collect();
        assert_eq!(first.len(), TRADES_HEADER.trim_end().split('\t').count());
        assert_eq!((first[1], first[4], first[5], first[6], first[8], first[9]), ("10", "1", "1000", "1000", "acct1", "acct2"));
        assert!(!first[3].is_empty(), "the item is named");
        // A price past 32 bits is written whole.
        let big = trade_lines(&[t(3_000_000_000, 2)], 0, 30, |_| String::new());
        assert!(big.contains("\t3000000000\t6000000000\t"));
        let mut p = Prices::default();
        for x in &trades {
            p.add(x);
        }
        let hour = p.take_lines(7, |_| 2_500);
        let f: Vec<&str> = hour.trim_end().split('\t').collect();
        assert_eq!(f.len(), PRICES_HEADER.trim_end().split('\t').count());
        assert_eq!(&f[3..], ["2", "4", "1000", "3000", "2500", "2500"]);
        assert!(p.take_lines(8, |_| 0).is_empty(), "a new hour starts empty");
    }
}
