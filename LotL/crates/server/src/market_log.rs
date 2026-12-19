//! The Market's history on disk (stability pass, Austin 2026-12-14: "persistent completed
//! Market transaction history and historical item price data"). Every completed trade is
//! appended to `market-trades.tsv` in the world's data folder within a second of happening;
//! every hour, each thing that traded gets one line in `market-prices.tsv` with its trades,
//! units, lowest, highest and average price and the guide price at the end of the hour.
//! Both files only grow: nothing here is read back by the game.

use lw_kernel::exchange::Trade;
use std::collections::BTreeMap;

pub const TRADES_HEADER: &str = "unix_time\tworld_secs\tcode\titem\tqty\tprice_each\ttotal\ttax\tbuyer\tseller\ttrade_id\tdef\tnet_to_seller\tbuy_order\tsell_order\tbuy_placed_secs\tsell_placed_secs\tbuy_completed_secs\tsell_completed_secs\ttaker\tbuyer_kind\tseller_kind\tworld\tbuild\tecon\trarity\n";

/// What `trade_lines` needs besides the trades (MKT-003, P121 §29): this run's start (with a
/// trade's number, a unique transaction id), the world's name, the build and the economy
/// configuration it runs.
pub struct LogCtx {
    pub run: u64,
    pub world: String,
    pub build: String,
    pub econ: String,
}
/// `trades.tsv` (OPS-08): one line per finished player-to-player trade. Each side's goods are
/// `name xN [id]` separated by `; ` (coins as `N coins`, no id for stackables), `-` for none.
pub const BARTER_HEADER: &str = "unix_time\tworld_secs\tworld\taccount_a\taccount_b\ta_gave\tb_gave\n";

/// `trades.tsv` lines for finished trades. `who`: a character's account.
pub fn barter_lines(done: &[lw_kernel::world::barter::Done], unix: i64, tick_hz: u32, world: &str, who: impl Fn(u32) -> String) -> String {
    let side = |v: &[(u64, u64)]| if v.is_empty() { "-".to_string() } else { v.iter().map(|&(g, id)| crate::opstools::gear_label(g, id).replace(['\t', ';'], " ")).collect::<Vec<_>>().join("; ") };
    done.iter()
        .map(|d| format!("{unix}\t{}\t{}\t{}\t{}\t{}\t{}\n", d.tick / tick_hz, world.replace('\t', " "), who(d.who[0]), who(d.who[1]), side(&d.gave[0]), side(&d.gave[1])))
        .collect()
}

pub const PRICES_HEADER: &str = "unix_time\tcode\titem\ttrades\tqty\tlow\thigh\tavg\tguide\n";

/// DR-02: the rarity a Market code carries, for the last column of `market-trades.tsv` and
/// `market-stats.tsv`: a word for equipment (Common for a plain listing), blank for anything
/// else. A row from before the column has none; readers take that as Common.
pub fn rarity_word(code: u64) -> &'static str {
    let gear = code & lw_kernel::town::STACKABLE == 0 && lw_kernel::item::resource_of(code).is_none() && lw_kernel::item::item(code).is_some_and(|it| it.slot <= lw_kernel::item::RING);
    if gear { lw_kernel::item::RARITY_NAMES[(lw_kernel::town::listing_rarity(code) as usize).min(4)] } else { "" }
}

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
            "{unix}\t{}\t{:x}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}-{}\t{}\t{}\t{}:{}\t{}:{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\n",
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
            rarity_word(t.code),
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

// ---- Market statistics and aggregates (MKT-005/006, P121 §30-§31) ----------------------------

pub const STATS_HEADER: &str = "unix_time\twindow\tcode\titem\ttrades\tqty\tgross\tvwap\tmedian\tlow\thigh\tvolatility_pct\tlast_buy_taker\tlast_sell_taker\thuman_qty\tresident_qty\tadmin_qty\tfill_secs_avg\tbid\task\tspread\tbid_depth\task_depth\tdata\trarity\n";

/// The windows written to `market-stats.tsv`: name and length in seconds.
pub const WINDOWS: [(&str, u32); 3] = [("5m", 300), ("1h", 3_600), ("1d", 86_400)];

/// Fewer completed trades than this in a window: the line says `thin` (P121 §30: an
/// insufficient-data indicator), none at all says `none`.
pub const THIN_TRADES: u64 = 5;

/// One thing's completed trades in one window.
#[derive(Default, Clone)]
struct Cell {
    trades: u64,
    qty: u64,
    gross: i128,
    /// (price, units) of every trade: the median and the volatility, unit-weighted.
    prices: Vec<(i64, u32)>,
    low: i64,
    high: i64,
    last_buy: i64,
    last_sell: i64,
    /// Units by the trade's kind: human, resident, admin-touched (tester).
    by: [u64; 3],
    fill_secs: u64,
    fills: u64,
}

/// Running aggregates for every window (kept in memory, a window's cells dropped once
/// written, so nothing ever rescans the trade file).
#[derive(Default)]
pub struct Stats {
    open: [BTreeMap<u64, Cell>; 3],
}

impl Stats {
    /// One trade into every window. `kind` is the trade's: "admin" with an admin-touched side,
    /// "resident" with a resident side, else "human" (the server decides).
    pub fn add(&mut self, t: &Trade, tick_hz: u32, kind: &str) {
        let k = match kind {
            "resident" => 1,
            "admin" => 2,
            _ => 0,
        };
        for w in self.open.iter_mut() {
            let c = w.entry(t.code).or_insert_with(|| Cell { low: i64::MAX, ..Cell::default() });
            c.trades += 1;
            c.qty += t.qty as u64;
            c.gross += t.price as i128 * t.qty as i128;
            c.prices.push((t.price, t.qty));
            c.low = c.low.min(t.price);
            c.high = c.high.max(t.price);
            if t.taker_buy { c.last_buy = t.price } else { c.last_sell = t.price }
            c.by[k] += t.qty as u64;
            for (done, placed) in [(t.buy_complete, t.buy_placed), (t.sell_complete, t.sell_placed)] {
                if done && placed >= 0 && t.tick >= placed {
                    c.fill_secs += ((t.tick - placed) / tick_hz as i64) as u64;
                    c.fills += 1;
                }
            }
        }
    }

    /// Window `w`'s lines and a fresh window: one line per thing that traded in it, and (for
    /// the hourly and daily windows) one per thing with offers waiting but no trade, marked
    /// `none`. `book` gives a thing's best bid and ask (`exchange::Quote`) and its depth.
    /// Waiting offers are only ever in the bid, ask, spread and depth columns: no price
    /// column comes from an unfilled offer.
    pub fn take_lines(&mut self, w: usize, unix: i64, listed: &[u64], book: impl Fn(u64) -> (lw_kernel::exchange::Quote, (u64, u64))) -> String {
        let cells = std::mem::take(&mut self.open[w]);
        let mut codes: Vec<u64> = cells.keys().copied().collect();
        if w > 0 {
            codes.extend(listed.iter().filter(|c| !cells.contains_key(c)));
        }
        let mut out = String::new();
        for code in codes {
            let c = cells.get(&code).cloned().unwrap_or_default();
            let (q, (bd, ad)) = book(code);
            let spread = if q.bid > 0 && q.ask > 0 { (q.ask - q.bid).to_string() } else { String::new() };
            let data = if c.trades == 0 { "none" } else if c.trades < THIN_TRADES { "thin" } else { "ok" };
            let (vwap, median, vol) = if c.qty > 0 {
                let vwap = (c.gross / c.qty as i128) as i64;
                let mut p = c.prices.clone();
                p.sort_unstable();
                let half = c.qty.div_ceil(2);
                let mut seen = 0u64;
                let median = p.iter().find(|&&(_, n)| { seen += n as u64; seen >= half }).map_or(0, |&(x, _)| x);
                let var = p.iter().map(|&(x, n)| (x as f64 - vwap as f64).powi(2) * n as f64).sum::<f64>() / c.qty as f64;
                (vwap.to_string(), median.to_string(), format!("{:.1}", if vwap > 0 { var.sqrt() / vwap as f64 * 100.0 } else { 0.0 }))
            } else {
                (String::new(), String::new(), String::new())
            };
            let opt = |v: i64| if v > 0 && v != i64::MAX { v.to_string() } else { String::new() };
            out += &format!(
                "{unix}\t{}\t{code:x}\t{}\t{}\t{}\t{}\t{vwap}\t{median}\t{}\t{}\t{vol}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{spread}\t{bd}\t{ad}\t{data}\t{}\n",
                WINDOWS[w].0,
                item_name(code),
                c.trades,
                c.qty,
                c.gross,
                opt(c.low),
                opt(c.high),
                opt(c.last_buy),
                opt(c.last_sell),
                c.by[0],
                c.by[1],
                c.by[2],
                if c.fills > 0 { (c.fill_secs / c.fills).to_string() } else { String::new() },
                opt(q.bid),
                opt(q.ask),
                rarity_word(code),
            );
        }
        out
    }
}

/// `market-events.tsv`: what the Market's history should be read against (P121 §31: loot,
/// recipe, balance, resident and currency changes all arrive with a build or a change of
/// economy flags), one line each time the world starts.
pub const EVENTS_HEADER: &str = "unix_time\tevent\tbuild\tprotocol\tecon\n";

pub fn start_line(unix: i64, ctx: &LogCtx) -> String {
    format!("{unix}\tstart\t{}\t{}\t{}\n", ctx.build, lw_protocol::PROTOCOL, ctx.econ)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn player_trades_are_lines_with_both_sides_and_ids() {
        use lw_kernel::item;
        let sword = item::weapon(lw_kernel::class::KNIGHT, 4);
        let done = vec![lw_kernel::world::barter::Done { tick: 90, who: [3, 7], gave: [vec![(sword, 0xabc)], vec![(item::coins(40), 0)]] }];
        let text = barter_lines(&done, 1000, 30, "World 1", |c| if c == 3 { "ann".into() } else { "bob".into() });
        let f: Vec<&str> = text.trim_end().split('\t').collect();
        assert_eq!(f.len(), BARTER_HEADER.trim_end().split('\t').count(), "{text}");
        assert_eq!(&f[..5], &["1000", "3", "World 1", "ann", "bob"]);
        assert_eq!(f[5], format!("{} [abc]", item::item(sword).unwrap().name()));
        assert_eq!(f[6], "40 coins");
        let none = vec![lw_kernel::world::barter::Done { tick: 0, who: [3, 7], gave: [Vec::new(), vec![(sword, 1)]] }];
        assert!(barter_lines(&none, 0, 30, "w", |_| "x".into()).contains("\t-\t"));
    }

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
        assert_eq!(&first[10..], ["1799999000-7", first[11], "990", "1:0", "2:3", "2", "", "10", "", "buy", "human", "resident", "Elder", "b1", "live", "Common"]);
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

    /// MKT-005/006: windows aggregate completed trades only; waiting offers show only as bid,
    /// ask, spread and depth; few trades say `thin`, none say `none`.
    #[test]
    fn stats_windows_aggregate_trades_and_mark_thin_data() {
        let sword = lw_kernel::item::weapon(lw_kernel::class::KNIGHT, 2);
        let t = |price: i64, qty: u32, buy: bool| Trade { tick: 600, code: sword, qty, price, tax: 0, buyer: 1, seller: 2, id: 1, buy_slot: 0, sell_slot: 0, buy_placed: 300, sell_placed: -1, buy_complete: true, sell_complete: false, taker_buy: buy };
        let mut s = Stats::default();
        for x in [t(100, 1, true), t(200, 1, false), t(300, 2, true)] {
            s.add(&x, 30, "human");
        }
        s.add(&t(1_000, 1, true), 30, "resident");
        let quote = lw_kernel::exchange::Quote { code: sword, bid: 90, bid_qty: 1, ask: 5_000_000, ask_qty: 1, last: 1_000, volume: 5 };
        let five = s.take_lines(0, 9, &[sword, 77], |_| (quote, (3, 1)));
        let f: Vec<&str> = five.trim_end().split('\t').collect();
        assert_eq!(f.len(), STATS_HEADER.trim_end().split('\t').count());
        assert_eq!(f[1], "5m");
        assert_eq!(&f[4..9], ["4", "5", "1900", "380", "300"], "trades, units, gross, VWAP, unit median");
        assert_eq!((f[9], f[10], f[12], f[13]), ("100", "1000", "1000", "200"), "low, high, last buy- and sell-initiated");
        assert_eq!((f[14], f[15], f[16], f[17]), ("4", "1", "0", "10"), "units by who, fill seconds");
        assert_eq!(&f[18..], ["90", "5000000", "4999910", "3", "1", "thin", "Common"], "an outlying ask is only in the book columns");
        assert_eq!(five.lines().count(), 1, "the 5-minute window lists traded things only");
        let hour = s.take_lines(1, 9, &[sword, 77], |c| (lw_kernel::exchange::Quote { code: c, ..quote }, (0, 2)));
        assert_eq!(hour.lines().count(), 2, "the hour adds a listed thing with no trade");
        assert!(hour.lines().any(|l| l.contains("\tnone\t") || l.ends_with("\tnone")), "{hour}");
        assert!(s.take_lines(1, 10, &[], |_| (quote, (0, 0))).is_empty(), "a written window starts empty");
    }
}
