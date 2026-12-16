//! Economy watch (Austin's directives of 2026-12-15: Protocol 107 completion review §6 and the
//! Economy Architecture clarification; Register 3 S48). Two things, both **logging only**:
//!
//! 1. **The resident economy, apart from the players'.** Residents (bots) are an intentional
//!    part of the game; what they make, spend, lose, use up and sell is counted here, in the
//!    same counters a character mode has (`econ::Counts`), never in a mode's. The world's
//!    existing counting sites already call `econ_of`; for a resident it now hands back
//!    `Watch::residents`. Their stock (gold, gear, live offers) and their Market sales to
//!    players are added when the line is written.
//! 2. **Abuse telemetry**: gold farming, botting, suspicious trading and payment abuse. Each
//!    signal is a `Flag` with the characters, the thing, the amount and the reference it was
//!    measured against. Flags are written to `abuse.tsv` and counted. **Nothing here punishes,
//!    blocks or changes anything**: Austin reads the log. Third-party trading is not in itself a
//!    defect (directive "Economic principles"); a flag is a lead to look at.
//!
//! Who is counted: players only for the rates (residents are bots by design; testers and
//! admin-touched characters are left out, as in `econ.rs`). Trades and barters are watched
//! whoever is on the other side. Counters run from when the world started, like `econ.rs`.
//! The server writes the resident line to `economy-residents.tsv` every ten minutes and the
//! flags to `abuse.tsv` within a second (docs/economy-config.md "Resident economy" and
//! "Abuse telemetry"). The thresholds are data (`THRESHOLDS`), provisional, Austin's to set.

use super::*;
use std::collections::BTreeMap;

/// What a flag means. Append only: the number is the TSV's `kind` column's order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Gold created for one player per hour online (missions, pass, pouches; not purchases)
    /// above `Thresholds::gold_per_hour`.
    GoldRate,
    /// Kills per hour online above `kills_per_hour` (botting).
    KillRate,
    /// Online without a break for `session_secs` (botting).
    LongSession,
    /// Gold received from other characters (Market sales and barters) per hour online above
    /// `received_per_hour` (a farming or selling account).
    Received,
    /// A barter where one side gave at most a tenth of what it got, repeated between the same
    /// two characters `one_sided_repeats` times or more since the last report.
    OneSided,
    /// Value worth `new_transfer` or more moved between two new characters (below
    /// `new_level`, never prestiged): a mule ring.
    NewTransfer,
    /// A Market trade at `guide_ratio` times its guide price or more, or a `guide_ratio`th or
    /// less, worth `guide_min_value` or more: a hidden transfer or a mistake. Market prices
    /// are free; this only notes it.
    PriceOutlier,
    /// A gold package bought (every one is logged; no payment backend exists yet, so today
    /// only `--free-gold` test servers can make one).
    Payment,
    /// More than `payments_per_day` packages by one character in a day.
    PaymentVelocity,
}

pub const SIGNAL_NAMES: [&str; 9] = ["gold_rate", "kill_rate", "long_session", "received", "one_sided_barter", "new_transfer", "price_outlier", "payment", "payment_velocity"];

/// When a signal is raised. Provisional numbers (Claude's first pass, S48), not rules.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub gold_per_hour: i64,
    pub kills_per_hour: u64,
    pub session_secs: u64,
    pub received_per_hour: i64,
    pub one_sided_repeats: u32,
    pub new_level: u16,
    pub new_transfer: i64,
    pub guide_ratio: i64,
    pub guide_min_value: i64,
    pub payments_per_day: u32,
    /// A rate is judged only on a window of at least this many seconds online.
    pub min_window_secs: u64,
}

pub const THRESHOLDS: Thresholds = Thresholds {
    // The top of Austin's proposed "exceptional farming" target (100K an hour).
    gold_per_hour: 100_000,
    kills_per_hour: 3_000,
    session_secs: 12 * 3600,
    received_per_hour: 50_000_000,
    one_sided_repeats: 3,
    new_level: 10,
    new_transfer: 1_000_000,
    guide_ratio: 10,
    guide_min_value: 1_000_000,
    payments_per_day: 3,
    min_window_secs: 600,
};

/// One signal raised.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flag {
    pub tick: u32,
    pub signal: Signal,
    pub who: u32,
    /// The other character, or `NONE`.
    pub other: u32,
    pub code: u64,
    pub qty: u64,
    /// What was measured (gold, kills, seconds, as the signal says) and what it was judged
    /// against (the threshold, the guide price or the other side's value).
    pub value: i64,
    pub reference: i64,
}

/// Flags kept waiting for the server to take them; past this the rest are only counted.
pub const FLAGS_KEPT: usize = 10_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PerChar {
    /// Since the last report: gold created for it (by its commands), gold it bought, gold and
    /// goods' worth received from others, seconds online, and its kill count at the start.
    pub made: i64,
    pub bought: i64,
    pub received: i64,
    pub online_secs: u64,
    pub kills_at: u32,
    /// Seconds online without a break, and whether that was flagged.
    pub streak: u64,
    pub streak_flagged: bool,
    /// The world day of its last package, and how many that day.
    pub pay_day: u64,
    pub pays: u32,
    /// Loot from kills since the last report: its plain worth (what the Market would list it
    /// as), its own worth (rarity and enchantments on), and Gold Pouches. Player-market income
    /// potential, never gold creation.
    pub loot_plain: i64,
    pub loot_own: i64,
    pub pouches: u32,
}

/// Resident Market activity: sales to players and to residents (the kernel refuses resident
/// buys, so the second should stay 0), the tax they paid, and their purchases.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResidentMarket {
    pub sold_units: u64,
    pub sold_gold: i64,
    pub sold_to_residents: u64,
    pub tax: i64,
    pub bought_units: u64,
    pub bought_gold: i64,
    /// RES-004 (P121 §14): units residents put up for sale, units and gold human players paid
    /// them (human-to-resident purchases), and gold their own commands created (Gold Pouches:
    /// residents get no grants since S60, so all of it is loot gold).
    pub listed_units: u64,
    pub sold_human_units: u64,
    pub sold_human_gold: i64,
    pub loot_gold: i64,
    /// Start gold minted for residents (`RESIDENT_GOLD`, 0 since S60; residents are not saved,
    /// so no gold granted by an earlier build survives a restart).
    pub granted_gold: i64,
}

#[derive(Clone, Debug, Default)]
pub struct Watch {
    /// The residents' counters (what `econ_of` hands back for a resident).
    pub residents: econ::Counts,
    pub resident_market: ResidentMarket,
    pub per: Vec<PerChar>,
    /// One-sided barters since the last report, by (giver, receiver).
    pub one_sided: BTreeMap<(u32, u32), u32>,
    pub flags: Vec<Flag>,
    pub flags_dropped: u64,
    /// Every flag ever raised, by signal.
    pub totals: [u64; SIGNAL_NAMES.len()],
    /// Gold packages: how many and how much gold (all characters, testers included).
    pub payments: (u64, i64),
    pub thresholds: Option<Thresholds>,
}

/// The resident line's columns: the mode columns of `econ::COLUMNS` the counters fill, then
/// the residents' own.
pub const RESIDENT_COLUMNS: [&str; 32] = [
    "who", "played_secs", "levels", "kills", "gold_made", "gold_removed", "gear_dropped", "rare_dropped", "lost_to_death", "used_in_crafting", "deaths", "clears", "clear_secs", "market_units", "market_gold", "gathered",
    "online", "gold_held", "gear_held", "offers_live", "sold_units", "sold_gold", "sold_tax", "bought_units",
    // RES-004 (appended): gold by origin (loot, Market sales after tax, granted at spawn),
    // listings, human-to-resident purchases, unsold units waiting in sell offers, and gold held
    // as sequestered (= gold_held: residents never buy, so it is out of circulation but not
    // destroyed).
    "gold_from_loot", "gold_from_sales", "gold_granted", "listed_units", "sold_to_humans_units", "sold_to_humans_gold", "unsold_units", "sequestered_gold",
];

/// The abuse log's columns (`abuse.tsv`), after `unix_time` and `world_secs`.
pub const FLAG_COLUMNS: [&str; 7] = ["signal", "who", "other", "code", "qty", "value", "reference"];

impl Watch {
    pub fn limits(&self) -> Thresholds {
        self.thresholds.unwrap_or(THRESHOLDS)
    }

    fn at(&mut self, id: u32) -> &mut PerChar {
        if self.per.len() <= id as usize {
            self.per.resize(id as usize + 1, PerChar::default());
        }
        &mut self.per[id as usize]
    }

    fn raise(&mut self, f: Flag) {
        self.totals[f.signal as usize] += 1;
        if self.flags.len() < FLAGS_KEPT {
            self.flags.push(f);
        } else {
            self.flags_dropped += 1;
        }
    }
}

impl World {
    fn watched(&self, id: u32) -> bool {
        self.chars.get(id as usize).is_some_and(|c| c.kind == Kind::Visitor && !c.tester)
    }

    fn is_new(&self, id: u32) -> bool {
        let lim = self.watch.limits();
        self.chars.get(id as usize).is_some_and(|c| c.kind == Kind::Visitor && c.level < lim.new_level && c.prestige.iter().all(|&p| p == 0))
    }

    /// One item of kill loot for `who` (a resident's goes straight to it, a player's into a
    /// bag): residents' gear is counted in their own counters (a player's is counted where it
    /// drops), and everyone watched gets its worth.
    pub(super) fn watch_loot(&mut self, who: u32, id: Gear) {
        let resident = self.is_resident(who);
        if !resident && !self.watched(who) {
            return;
        }
        let Some(it) = item::item(id) else { return };
        if resident && it.slot <= item::RING {
            self.watch.residents.gear_dropped += 1;
            self.watch.residents.rare_dropped += matches!(loot_category(id, false), Some(tn::M_RARE | tn::M_UT | tn::M_SET)) as u64;
        }
        let pouch = id == item::GOLD_POUCH as Gear;
        let (plain, own) = if pouch || item::coins_of(id).is_some() { (0, 0) } else { (crate::pricing::base_value(id, &self.content.dungeons), crate::pricing::equipment_value(id, &self.content.dungeons)) };
        let p = self.watch.at(who);
        p.loot_plain = p.loot_plain.saturating_add(plain);
        p.loot_own = p.loot_own.saturating_add(own);
        p.pouches += pouch as u32;
    }

    /// After each command: the gold it created for its character (`made`, as `econ.rs` counts it).
    pub(super) fn watch_command(&mut self, id: u32, made: i64) {
        if made > 0 && self.watched(id) {
            let p = self.watch.at(id);
            p.made = p.made.saturating_add(made);
        }
    }

    /// A gold package bought: always logged, and flagged when one character buys too many in
    /// a day. Its gold is not "made by play" for the gold-rate signal.
    pub(super) fn watch_payment(&mut self, id: u32, pack: u8, gold: i64) {
        let day = self.tick as u64 / (TICK_HZ as u64 * 86_400);
        let lim = self.watch.limits();
        self.watch.payments = (self.watch.payments.0 + 1, self.watch.payments.1.saturating_add(gold));
        let p = self.watch.at(id);
        p.bought = p.bought.saturating_add(gold);
        if p.pay_day != day {
            (p.pay_day, p.pays) = (day, 0);
        }
        p.pays += 1;
        let pays = p.pays;
        let tick = self.tick;
        self.watch.raise(Flag { tick, signal: Signal::Payment, who: id, other: NONE, code: 0, qty: pack as u64, value: gold, reference: 0 });
        if pays > lim.payments_per_day {
            self.watch.raise(Flag { tick, signal: Signal::PaymentVelocity, who: id, other: NONE, code: 0, qty: pays as u64, value: gold, reference: lim.payments_per_day as i64 });
        }
    }

    /// What one item handed over is worth: coins their amount, anything else its own worth.
    fn handed_worth(&self, g: Gear) -> i64 {
        item::coins_of(g).unwrap_or_else(|| crate::pricing::equipment_value(g, &self.content.dungeons))
    }

    /// A finished barter: `to_y` went from `x` to `y`, `to_x` from `y` to `x`.
    pub(super) fn watch_barter(&mut self, x: u32, to_y: &[Gear], y: u32, to_x: &[Gear]) {
        let lim = self.watch.limits();
        let worth = |w: &World, v: &[Gear]| v.iter().fold(0i64, |a, &g| a.saturating_add(w.handed_worth(g)));
        let (xy, yx) = (worth(self, to_y), worth(self, to_x));
        for (from, to, gave, got) in [(x, y, xy, yx), (y, x, yx, xy)] {
            if self.watched(to) {
                let p = self.watch.at(to);
                p.received = p.received.saturating_add(gave);
            }
            // One-sided: `from` gave something worth having for at most a tenth of it back.
            if gave >= lim.guide_min_value / 10 && got.saturating_mul(10) <= gave {
                let n = self.watch.one_sided.entry((from, to)).or_insert(0);
                *n += 1;
                let n = *n;
                if n >= lim.one_sided_repeats {
                    self.watch.raise(Flag { tick: self.tick, signal: Signal::OneSided, who: from, other: to, code: 0, qty: n as u64, value: gave, reference: got });
                }
            }
        }
        if xy.max(yx) >= lim.new_transfer && self.is_new(x) && self.is_new(y) {
            let (who, other, v, r) = if xy >= yx { (x, y, xy, yx) } else { (y, x, yx, xy) };
            self.watch.raise(Flag { tick: self.tick, signal: Signal::NewTransfer, who, other, code: 0, qty: 0, value: v, reference: r });
        }
    }

    /// End of every tick: this tick's Market trades, and once a second time online.
    pub(super) fn watch_step(&mut self) {
        let lim = self.watch.limits();
        let tick = self.tick;
        // This tick's trades are the last ones, stamped with this tick (the server takes the
        // list between ticks). A trade made between ticks (a purse handed over at login) is
        // stamped with the last tick and not seen here: rare, and noted in the docs.
        let n = self.exchange.trades.iter().rev().take_while(|t| t.tick == tick as i64).count();
        let from = self.exchange.trades.len() - n;
        for k in from..self.exchange.trades.len() {
            let t = self.exchange.trades[k];
            let (res_b, res_s) = (self.is_resident(t.buyer), self.is_resident(t.seller));
            let total = t.price.saturating_mul(t.qty as i64);
            if res_s {
                let m = &mut self.watch.resident_market;
                m.sold_units += t.qty as u64;
                m.sold_gold = m.sold_gold.saturating_add(total);
                m.tax = m.tax.saturating_add(t.tax);
                if res_b {
                    m.sold_to_residents += t.qty as u64;
                } else {
                    m.sold_human_units += t.qty as u64;
                    m.sold_human_gold = m.sold_human_gold.saturating_add(total);
                }
            }
            if res_b {
                let m = &mut self.watch.resident_market;
                m.bought_units += t.qty as u64;
                m.bought_gold = m.bought_gold.saturating_add(total);
            }
            if t.buyer == t.seller {
                continue;
            }
            if self.watched(t.seller) {
                let p = self.watch.at(t.seller);
                p.received = p.received.saturating_add(total - t.tax);
            }
            let guide = self.guide(t.code);
            let outlier = t.price >= guide.saturating_mul(lim.guide_ratio) || t.price.saturating_mul(lim.guide_ratio) <= guide;
            if outlier && total.max(guide.saturating_mul(t.qty as i64)) >= lim.guide_min_value && !(res_b && res_s) {
                self.watch.raise(Flag { tick, signal: Signal::PriceOutlier, who: t.seller, other: t.buyer, code: t.code, qty: t.qty as u64, value: t.price, reference: guide });
            }
            if total >= lim.new_transfer && self.is_new(t.buyer) && self.is_new(t.seller) {
                self.watch.raise(Flag { tick, signal: Signal::NewTransfer, who: t.buyer, other: t.seller, code: t.code, qty: t.qty as u64, value: total, reference: guide.saturating_mul(t.qty as i64) });
            }
        }
        if tick % TICK_HZ != 0 {
            return;
        }
        for i in 0..self.chars.len() {
            let c = &self.chars[i];
            if c.kind == Kind::Resident {
                if c.online {
                    self.watch.residents.played_secs += 1;
                }
                continue;
            }
            if !self.watched(i as u32) {
                continue;
            }
            let online = c.online;
            let p = self.watch.at(i as u32);
            if online {
                p.online_secs += 1;
                p.streak += 1;
            } else {
                (p.streak, p.streak_flagged) = (0, false);
            }
            if p.streak >= lim.session_secs && !p.streak_flagged {
                p.streak_flagged = true;
                let s = p.streak;
                self.watch.raise(Flag { tick, signal: Signal::LongSession, who: i as u32, other: NONE, code: 0, qty: 0, value: s as i64, reference: lim.session_secs as i64 });
            }
        }
    }

    fn is_resident(&self, id: u32) -> bool {
        self.chars.get(id as usize).is_some_and(|c| c.kind == Kind::Resident)
    }

    /// The report, every ten minutes (the server calls it): judges each player's rates over
    /// the window since the last report, starts a new window, and returns the resident line
    /// (`RESIDENT_COLUMNS` after `lead`).
    pub fn watch_report(&mut self, lead: &str) -> String {
        let lim = self.watch.limits();
        let tick = self.tick;
        for i in 0..self.chars.len() {
            if !self.watched(i as u32) {
                continue;
            }
            let kills = self.chars[i].kills;
            let p = self.watch.at(i as u32);
            let secs = p.online_secs;
            let per_hour = |v: i64| (v as i128 * 3600 / secs.max(1) as i128) as i64;
            let mut raised = Vec::new();
            if secs >= lim.min_window_secs {
                let made = per_hour(p.made.saturating_sub(p.bought));
                if made > lim.gold_per_hour {
                    raised.push((Signal::GoldRate, made, lim.gold_per_hour));
                }
                let k = per_hour(kills.saturating_sub(p.kills_at) as i64);
                if k > lim.kills_per_hour as i64 {
                    raised.push((Signal::KillRate, k, lim.kills_per_hour as i64));
                }
                let got = per_hour(p.received);
                if got > lim.received_per_hour {
                    raised.push((Signal::Received, got, lim.received_per_hour));
                }
            }
            *p = PerChar { kills_at: kills, streak: p.streak, streak_flagged: p.streak_flagged, pay_day: p.pay_day, pays: p.pays, ..PerChar::default() };
            for (signal, value, reference) in raised {
                self.watch.raise(Flag { tick, signal, who: i as u32, other: NONE, code: 0, qty: secs, value, reference });
            }
        }
        self.watch.one_sided.clear();
        // The residents' stock now.
        let (mut online, mut gold, mut gear, mut offers, mut unsold) = (0u64, 0i64, 0u64, 0u64, 0u64);
        let is_gear = |g: &Gear| item::item(*g).is_some_and(|it| it.slot <= item::RING);
        for c in self.chars.iter().filter(|c| c.kind == Kind::Resident) {
            online += c.online as u64;
            let slots = self.exchange.offers.get(c.id as usize);
            gold = gold.saturating_add(c.purse()).saturating_add(slots.map_or(0, |s| s.iter().fold(0i64, |a, o| a.saturating_add(o.held_gold()))));
            gear += (c.equip.iter().filter(|g| is_gear(g)).count() + c.pack.iter().filter(|g| is_gear(g)).count() + self.vaults.get(c.id as usize).map_or(0, |v| v.iter().filter(|g| is_gear(g)).count())) as u64;
            offers += slots.map_or(0, |s| s.iter().filter(|o| o.live()).count()) as u64;
            unsold += slots.map_or(0, |s| s.iter().filter(|o| !o.buy && o.live()).map(|o| (o.qty - o.done) as u64).sum());
        }
        let r = &self.watch.residents;
        let m = &self.watch.resident_market;
        format!(
            "{lead}residents\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{online}\t{gold}\t{gear}\t{offers}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{unsold}\t{gold}\n",
            r.played_secs, r.levels, r.kills, r.gold_made, r.gold_removed, r.gear_dropped, r.rare_dropped, r.lost_to_death, r.used_in_crafting, r.deaths, r.clears, r.clear_secs, r.market_units, r.market_gold, r.gathered, m.sold_units, m.sold_gold, m.tax, m.bought_units,
            m.loot_gold, m.sold_gold - m.tax, m.granted_gold, m.listed_units, m.sold_human_units, m.sold_human_gold
        )
    }

    /// The flags raised since the last call, for the server's `abuse.tsv`.
    pub fn take_flags(&mut self) -> Vec<Flag> {
        std::mem::take(&mut self.watch.flags)
    }
}

/// One flag as an `abuse.tsv` line: `unix_time, world_secs`, then `FLAG_COLUMNS`, with each
/// character named by `name` (the server gives account names).
pub fn flag_line(f: &Flag, unix: i64, name: impl Fn(u32) -> String) -> String {
    let other = if f.other == NONE { "-".to_string() } else { name(f.other) };
    format!("{unix}\t{}\t{}\t{}\t{other}\t{:x}\t{}\t{}\t{}\n", f.tick / TICK_HZ, SIGNAL_NAMES[f.signal as usize], name(f.who), f.code, f.qty, f.value, f.reference)
}
