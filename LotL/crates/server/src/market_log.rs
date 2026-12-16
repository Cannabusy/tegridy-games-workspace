//! The Market's history on disk (stability pass, Austin 2026-12-14: "persistent completed
//! Market transaction history and historical item price data"). Every completed trade is
//! appended to `market-trades.tsv` in the world's data folder within a second of happening;
//! every hour, each thing that traded gets one line in `market-prices.tsv` with its trades,
//! units, lowest, highest and average price and the guide price at the end of the hour.
//! Both files only grow: nothing here is read back by the game.

use lw_kernel::exchange::Trade;
use std::collections::BTreeMap;

pub const TRADES_HEADER: &str = "unix_time\tworld_secs\tcode\titem\tqty\tprice_each\ttotal\ttax\tbuyer\tseller\ttrade_id\tdef\tnet_to_seller\tbuy_order\tsell_order\tbuy_placed_secs\tsell_placed_secs\tbuy_completed_secs\tsell_completed_secs\ttaker\tbuyer_kind\tseller_kind\tworld\tbuild\tecon\n";

/// What `trade_lines` needs besides the trades (MKT-003, P121 §29): this run's start (with a
/// trade's number, a unique transaction id), the world's name, the build and the economy
/// configuration it runs.
pub struct LogCtx {
    pub run: u64,
    pub world: String,
    pub build: String,
    pub econ: String,
}
pub const PRICES_HEADER: &str = "unix_time\tcode\titem\ttrades\tqty\tlow\thigh\tavg\tguide\n";

/// A thing's name for the logs (blank if the code is not an item).
pub fn item_name(code: u64) -> String {
    lw_kernel::item::item(code).map_or(String::new(), |it| it.name().replace('\t', " "))
}

/// One line per trade. `world_secs` comes from the trade's tick; `who` names a character's
/// account and `kind` says whether it is a human, a resident or an admin-touched (tester)
/// character. The trade id is `<run start>-<number>`: unique across restarts, and the same
/// trade is never taken from the kernel twice, so no line is written twice. An offer restored
/// from a save has no placing time in this run (blank); an offer the trade did not complete has
/// no completion time (blank).
pub fn trade_lines(trades: &[Trade], unix: i64, tick_hz: u32, ctx: &LogCtx, who: impl Fn(u32) -> String, kind: impl Fn(u32) -> &'static str) -> String {
    let mut out = String::new();
    let secs = |tick: i64| if tick < 0 { String::new() } else { (tick / tick_hz as i64).to_string() };
    for t in trades {
        let total = t.price.saturating_mul(t.qty as i64);
        let def = lw_kernel::item::item(t.code).filter(|_| t.code & lw_kernel::town::STACKABLE == 0).and_then(|it| lw_kernel::item::def_key(it.design())).unwrap_or_default();
        out += &format!(
            "{unix}\t{}\t{:x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}-{}\t{}\t{}\t{}:{}\t{}:{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
            t.tick / tick_hz as i64,
            t.code,
            item_name(t.code),
            t.qty,
            t.price,
            total,
            t.tax,
            who(t.buyer),
            who(t.seller),
            ctx.run,
            t.id,
            def,
            total - t.tax,
            t.buyer,
            t.buy_slot,
            t.seller,
            t.sell_slot,
            secs(t.buy_placed),
            secs(t.sell_placed),
            if t.buy_complete { secs(t.tick) } else { String::new() },
            if t.sell_complete { secs(t.tick) } else { String::new() },
            if t.taker_buy { "buy" } else { "sell" },
            kind(t.buyer),
            kind(t.seller),
            ctx.world.replace('\t', " "),
            ctx.build,
            ctx.econ,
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
        let t = |price: i64, qty: u32| Trade { tick: 300, code: sword, qty, price, tax: 10, buyer: 1, seller: 2, id: 7, buy_slot: 0, sell_slot: 3, buy_placed: 60, sell_placed: -1, buy_complete: true, sell_complete: false, taker_buy: true };
        let trades = [t(1_000, 1), t(3_000, 3)];
        let ctx = LogCtx { run: 1_799_999_000, world: "Elder".into(), build: "b1".into(), econ: "live".into() };
        let kind = |c: u32| if c == 1 { "human" } else { "resident" };
        let text = trade_lines(&trades, 1_800_000_000, 30, &ctx, |c| format!("acct{c}"), kind);
        let first: Vec<&str> = text.lines().next().unwrap().split('\t').collect();
        assert_eq!(first.len(), TRADES_HEADER.trim_end().split('\t').count());
        assert_eq!((first[1], first[4], first[5], first[6], first[8], first[9]), ("10", "1", "1000", "1000", "acct1", "acct2"));
        assert!(!first[3].is_empty(), "the item is named");
        // MKT-003: id, stable identity, net, orders, their times, taker, who, where, build, config.
        assert_eq!(&first[10..], ["1799999000-7", first[11], "990", "1:0", "2:3", "2", "", "10", "", "buy", "human", "resident", "Elder", "b1", "live"]);
        assert!(!first[11].is_empty(), "the design's stable key");
        // A price past 32 bits is written whole.
        let big = trade_lines(&[t(3_000_000_000, 2)], 0, 30, &ctx, |_| String::new(), kind);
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
