//! Player profiles for automated gameplay QA (PRR-003, 2026-12-19): `bots --profile NAME`.
//!
//! Each profile plays the way one kind of player does, through the same client messages a
//! real client sends (nothing here reaches into the server), and every request it makes is
//! judged by what the server sends back: success, a refusal with its reason (the Market's
//! `refused` code, the gathering state, a chat notice), or no visible effect. The run ends
//! with a report (`--report PATH` writes PATH.json and PATH.md): actions by kind, refusals by
//! reason, deaths by place and nearest enemy, levels per hour, items gained by slot, tier and
//! rarity, resources gathered and spent, stations used, dungeons entered and cleared,
//! places a bot could not reach, and the adversarial checks.
//!
//! Profiles (`mix` gives each bot the profile `n % 8`):
//! - beginner: tier 1 camps only, drinks late, visits the Wayfinder now and then.
//! - casual: short sessions (signs out and back in every few minutes), tier 1-2 camps, the shop.
//! - experienced: camps of its level, dungeons, banks loot, uses every hideout station.
//! - hardcore: a permadeath character, the hardest camps its level allows, dungeons; a fall
//!   for good is recorded and play goes on from level 1 (the server's own rule).
//! - gatherer: fights for the first tool's materials, makes a pickaxe and a rod, then works
//!   veins and fishing spots it finds on the generated map, smelts at the forge.
//! - merchant: loots a little, then the Market (quote, list, bid, collect, abort, history),
//!   the bank, and player-to-player trades with its merchant partner.
//! - completionist: every lobby and hideout station in turn, the record, waystones, dungeons.
//! - adversarial: malformed, oversized, out-of-range, replayed, unauthorized and rapid-fire
//!   messages; the run fails on a server that stops answering, gold or items that appear
//!   from nowhere, or a speed beyond walking.
//!
//! Isolated servers only: never point this at the live server (`docs/testing-and-tools.md`).

use super::*;
use lw_shared::fx::{V2, ONE};
use lw_shared::terrain::Terrain;
use lw_shared::{gather as ga, item, town, workshop as ws};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};

#[derive(Clone, Copy, PartialEq, Eq, Debug, PartialOrd, Ord)]
pub enum Profile {
    Beginner,
    Casual,
    Experienced,
    Hardcore,
    Gatherer,
    Merchant,
    Completionist,
    Adversarial,
}

pub const PROFILES: [Profile; 8] = [Profile::Beginner, Profile::Casual, Profile::Experienced, Profile::Hardcore, Profile::Gatherer, Profile::Merchant, Profile::Completionist, Profile::Adversarial];

impl Profile {
    pub fn name(self) -> &'static str {
        ["beginner", "casual", "experienced", "hardcore", "gatherer", "merchant", "completionist", "adversarial"][self as usize]
    }

    /// The profiles `--profile` names: one, a comma list, or `mix` (all eight).
    pub fn parse(s: &str) -> Option<Vec<Profile>> {
        if s == "mix" {
            return Some(PROFILES.to_vec());
        }
        s.split(',').map(|p| PROFILES.iter().copied().find(|q| q.name() == p.trim())).collect()
    }

    /// Softcore, except the hardcore profile (and adversarial clients, who never die).
    pub fn soft(self) -> bool {
        self != Profile::Hardcore
    }
}

/// The map every bot plays on, made once from the welcome (as the client makes it).
static MAP: Mutex<Option<((u64, [u64; 5], i32), Arc<Terrain>)>> = Mutex::new(None);
static CONTENT: OnceLock<lw_shared::content::Content> = OnceLock::new();
/// Each bot's character id, so merchants can ask their partner to trade.
pub static IDS: Mutex<BTreeMap<usize, u16>> = Mutex::new(BTreeMap::new());

pub fn content() -> &'static lw_shared::content::Content {
    CONTENT.get_or_init(lw_shared::content::Content::shipped)
}

fn map_for(seed: u64, seeds: [u64; 5], island: i32) -> Arc<Terrain> {
    let mut m = MAP.lock().unwrap();
    if let Some((k, t)) = m.as_ref() {
        if *k == (seed, seeds, island) {
            return t.clone();
        }
    }
    let t = Arc::new(Terrain::generate_with(seed, seeds, island, &content().pois));
    *m = Some(((seed, seeds, island), t.clone()));
    t
}

/// How a request is judged: which answer from the server shows it went through.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Judge {
    /// `S_TRADE`: its refusal counter says refused (with the reason), else done.
    Trade,
    /// `S_INV` changed.
    Inv,
    /// `S_WORKSHOP` or `S_INV` changed (stations send no reason when they refuse).
    Workshop,
    /// `S_GATHER`: working or done is success, any other state the reason.
    Gather,
    /// The character moved more than five tiles (portals, recall, waystones).
    Moved,
    Journey,
    Legacy,
    History,
}

/// Requests a profile makes at a station. Built when sent, from what the bot holds then.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Op {
    ShopQuote,
    ShopBuyPotion,
    MarketQuote,
    MarketSell,
    MarketBid,
    MarketCollect,
    MarketAbort,
    MarketHistory,
    BankDeposit,
    BankWithdraw,
    BankSort,
    Insure,
    Prestige,
    JourneyBonus,
    JourneyClaim,
    JourneyChest,
    Record,
    Craft,
    Forge,
    Enchant,
    Smelt,
    Pickaxe,
    Rod,
    Brew,
    Cook,
    Scrap,
    Upgrade(u8),
    Waystone(u8),
}

impl Op {
    fn label(self) -> &'static str {
        use Op::*;
        match self {
            ShopQuote => "shop quote",
            ShopBuyPotion => "shop buy potion",
            MarketQuote => "market quote",
            MarketSell => "market list for sale",
            MarketBid => "market buy offer",
            MarketCollect => "market collect",
            MarketAbort => "market abort",
            MarketHistory => "market history",
            BankDeposit => "bank deposit",
            BankWithdraw => "bank withdraw",
            BankSort => "bank sort",
            Insure => "insure item",
            Prestige => "prestige",
            JourneyBonus => "missions bonus",
            JourneyClaim => "mission claim",
            JourneyChest => "reward chest take",
            Record => "record",
            Craft => "workbench craft",
            Forge => "forge rarity",
            Enchant => "enchant reroll",
            Smelt => "forge smelt",
            Pickaxe => "workbench pickaxe",
            Rod => "workbench rod",
            Brew => "alchemy brew",
            Cook => "alchemy cook",
            Scrap => "forge scrap",
            Upgrade(_) => "station upgrade",
            Waystone(_) => "waystone teleport",
        }
    }
}

/// Where a station task is done.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Spot {
    /// Pocket Dim, `town` offsets from its centre.
    Lobby((i32, i32), &'static str),
    /// The hideout: a station (`ws::FORGE..`), the anvil (4) or the bank chest (5).
    Hideout(u8),
    /// Wherever the bot stands.
    Here,
}

#[derive(Clone, Debug)]
pub enum Task {
    Fight { secs: u64 },
    Delve { secs: u64 },
    Gather { secs: u64 },
    At { spot: Spot, ops: Vec<Op> },
    Barter { secs: u64 },
    Reconnect,
    Hostile { n: u32 },
}

/// A request waiting for the server's answer.
struct Pending {
    label: &'static str,
    judge: Judge,
    at: Instant,
    base: Counters,
    pos: (i32, i32),
}

#[derive(Clone, Copy, Default)]
struct Counters {
    inv: u64,
    ws: u64,
    trade: u64,
    refused: (u8, u8),
    gather: u64,
    journey: u64,
    legacy: u64,
    history: u64,
}

/// Counts for one kind of request.
#[derive(Default, Clone)]
pub struct Tally {
    pub tried: u64,
    pub ok: u64,
    pub refused: u64,
    pub why: BTreeMap<String, u64>,
}

/// One bot's QA record and plan.
#[derive(Default)]
pub struct Qa {
    pub map: Option<Arc<Terrain>>,
    pub ch: u16,
    tasks: VecDeque<Task>,
    task_until: Option<Instant>,
    task_started: bool,
    ops_done: usize,
    pending: Option<Pending>,
    c: Counters,
    /// Walking: the best distance so far and when it last got better.
    walk_best: i64,
    walk_since: Option<Instant>,
    detour_until: Option<Instant>,
    detour_left: bool,
    pub actions: BTreeMap<&'static str, Tally>,
    pub unreachable: BTreeMap<String, u64>,
    pub deaths_at: BTreeMap<String, u64>,
    pub deaths_by: BTreeMap<String, u64>,
    pub falls_for_good: u64,
    pub notices: BTreeMap<String, u64>,
    pub level_first: u8,
    pub level_last: u8,
    pub level_max: u8,
    pub levels: Vec<(f32, u8)>,
    pub started: Option<Instant>,
    pub gained: BTreeMap<String, u64>,
    pub spent: BTreeMap<String, u64>,
    pub gathered: BTreeMap<String, u64>,
    pub stations: BTreeMap<&'static str, u64>,
    pub dungeons_entered: BTreeMap<String, u64>,
    pub dungeons_cleared: BTreeMap<String, u64>,
    pub bosses: u64,
    last_inv: Option<(Vec<u64>, BTreeMap<String, u64>)>,
    gather_state: u8,
    gather_left_node: Option<(i32, i32)>,
    spent_nodes: Vec<(i32, i32)>,
    trade: lw_protocol::trade::TradeState,
    barter: Option<lw_protocol::trade::BarterState>,
    barter_next: Option<Instant>,
    barter_offered: bool,
    barter_accepted_rev: u32,
    pub barters_done: u64,
    pub barter_ends: BTreeMap<String, u64>,
    portal_dungeon: Vec<(f64, f64, u8)>,
    /// Loot bags in view (x, y in kernel units; items) and bags given up on.
    bags: Vec<(i32, i32, [u64; 8])>,
    bags_skipped: Vec<(i32, i32)>,
    last_step: Option<(i32, i32)>,
    entered: Option<u8>,
    pub gold_first: Option<u64>,
    pub gold_max_rise: u64,
    pub gold_rises: Vec<(f32, u64)>,
    pub pack_first: Option<usize>,
    pub pack_max_rise: usize,
    pub hostile_sent: BTreeMap<&'static str, u64>,
    /// The hostile message sent last before each time the server closed the connection.
    pub closed_after: BTreeMap<&'static str, u64>,
    last_hostile: Option<&'static str>,
    pub kicked: u64,
    speed_win: Option<(Instant, (i32, i32))>,
    pub max_speed: f64,
    pub logins: u64,
    pub sessions: u64,
    hostile_seq: u32,
    replay: Vec<Vec<u8>>,
    pub death_to_play_s: Vec<f32>,
    died_at: Option<Instant>,
    cycle: u32,
}

fn bump<K: Ord>(m: &mut BTreeMap<K, u64>, k: K, n: u64) {
    *m.entry(k).or_default() += n;
}

fn v2(x: i32, y: i32) -> V2 {
    V2::new(x, y)
}

/// The place a position is in, as a report names it.
pub fn place(t: &Terrain, p: V2) -> String {
    if t.in_lobby(p) {
        "Pocket Dim".into()
    } else if t.in_hideout(p) {
        "hideout".into()
    } else if t.realm_of(p).is_some() {
        format!("realm ring {:02}", t.ring(p))
    } else if t.pocket_at(p).is_some() {
        "dungeon".into()
    } else {
        "elsewhere".into()
    }
}

fn refuse_name(code: u8) -> String {
    let names = ["", "not at the station", "not enough gold", "pack full", "bank at its largest", "not sold", "no free offer slot", "bad offer", "buy limit", "too few held", "nothing to collect", "does not fit", "bank full", "chest full"];
    names.get(code as usize).map_or_else(|| format!("code {code}"), |s| s.to_string())
}

fn gather_name(state: u8) -> &'static str {
    match state {
        ga::NOTHING_HERE => "nothing here",
        ga::NEED_TOOL => "needs a better tool",
        ga::SPENT => "node spent",
        ga::PACK_FULL => "pack full",
        ga::MOVED_AWAY => "moved away",
        _ => "other",
    }
}

/// Slot, tier and rarity of a piece of gear, or the name of anything else.
fn describe(g: u64) -> Option<(bool, String)> {
    let it = item::item(g)?;
    if it.slot <= item::RING {
        let tier = if it.untiered() { "UT".to_string() } else { format!("T{}", it.tier) };
        Some((true, format!("{} {tier} {}", item::SLOT_NAMES[it.slot as usize], item::RARITY_NAMES[(it.mods.rarity as usize).min(4)])))
    } else {
        Some((false, it.name()))
    }
}

impl Bot {
    /// The connection was closed under the bot: note which hostile message came last.
    pub(crate) fn qa_closed(&mut self) {
        self.qa.kicked += 1;
        if let Some(k) = self.qa.last_hostile.take() {
            bump(&mut self.qa.closed_after, k, 1);
        }
    }

    /// A sign-in turned away because the server is busy (its login gate).
    pub(crate) fn qa_busy(&mut self) {
        self.tally("sign in", None, "");
        self.tally("sign in", Some(false), "server busy (login gate)");
    }

    fn pos(&self) -> V2 {
        v2(self.me.x, self.me.y)
    }

    fn tally(&mut self, label: &'static str, ok: Option<bool>, why: &str) {
        let t = self.qa.actions.entry(label).or_default();
        match ok {
            None => t.tried += 1,
            Some(true) => t.ok += 1,
            Some(false) => {
                t.refused += 1;
                *t.why.entry(why.to_string()).or_default() += 1;
            }
        }
    }

    /// Every message from the server, before the ordinary handling.
    pub(crate) fn qa_observe(&mut self, b: &[u8], now: Instant) {
        match b[0] {
            S_WELCOME if b.len() >= WELCOME_HEAD + WELCOME_SEEDS => {
                let u16at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
                let u64at = |i: usize| u64::from_le_bytes(b[i..i + 8].try_into().unwrap());
                self.qa.ch = u16at(2);
                IDS.lock().unwrap().insert(self.n, self.qa.ch);
                let seeds = std::array::from_fn(|k| u64at(WELCOME_HEAD + 8 * k));
                self.qa.map = Some(map_for(u64at(10), seeds, u16at(5) as i32));
                self.qa.logins += 1;
                if self.qa.logins > 1 {
                    self.tally("sign in again", None, "");
                    self.tally("sign in again", Some(true), "");
                }
                self.qa.speed_win = None;
                self.qa.last_step = None;
                self.qa.sessions += 1;
                self.qa.started.get_or_insert(now);
                self.all_camps = b[(WELCOME_HEAD + WELCOME_SEEDS)..]
                    .chunks_exact(CAMP_BYTES)
                    .map(|c| (u16::from_le_bytes([c[0], c[1]]) as f64, u16::from_le_bytes([c[2], c[3]]) as f64, c[4]))
                    .collect();
                self.camp_cap = 0;
                self.qa.pending = None;
                self.qa.task_started = false;
            }
            S_INV if b.len() >= 1 + 8 * 24 => {
                self.qa.c.inv += 1;
                let items: Vec<u64> = (0..24).map(|k| u64::from_le_bytes(b[1 + 8 * k..9 + 8 * k].try_into().unwrap())).collect();
                let mut stacks: BTreeMap<String, u64> = BTreeMap::new();
                for &g in items.iter().filter(|&&g| g != 0) {
                    if let Some((false, name)) = describe(g) {
                        bump(&mut stacks, name, item::stack_count(g).max(1) as u64);
                    }
                }
                let held = items.iter().filter(|&&g| g != 0).count();
                if self.profile == Some(Profile::Adversarial) {
                    let first = *self.qa.pack_first.get_or_insert(held);
                    self.qa.pack_max_rise = self.qa.pack_max_rise.max(held.saturating_sub(first));
                }
                if let Some((old, old_stacks)) = self.qa.last_inv.take() {
                    for &g in items.iter().filter(|&&g| g != 0 && !old.contains(&g)) {
                        if let Some((true, d)) = describe(g) {
                            bump(&mut self.qa.gained, d, 1);
                        }
                    }
                    for (name, &n) in &stacks {
                        let was = old_stacks.get(name).copied().unwrap_or(0);
                        if n > was {
                            bump(&mut self.qa.gained, name.clone(), n - was);
                        }
                    }
                    for (name, &was) in &old_stacks {
                        let n = stacks.get(name).copied().unwrap_or(0);
                        if was > n {
                            bump(&mut self.qa.spent, name.clone(), was - n);
                        }
                    }
                }
                self.qa.last_inv = Some((items, stacks));
                self.qa.bags.clear();
                if let Some(&n) = b.get(INV_HEAD) {
                    for k in 0..n as usize {
                        let at = INV_HEAD + 1 + k * BAG_BYTES;
                        let Some(r) = b.get(at..at + BAG_BYTES) else { break };
                        let u32at = |i: usize| u32::from_le_bytes(r[i..i + 4].try_into().unwrap()) as i32;
                        let items: [u64; 8] = std::array::from_fn(|j| u64::from_le_bytes(r[8 + 8 * j..16 + 8 * j].try_into().unwrap()));
                        self.qa.bags.push((u32at(0) << 8, u32at(4) << 8, items));
                    }
                }
            }
            S_WORKSHOP => self.qa.c.ws += 1,
            lw_protocol::trade::S_TRADE => {
                if let Some(t) = lw_protocol::trade::TradeState::decode(b) {
                    self.qa.c.refused = t.refused;
                    self.qa.trade = t;
                }
                self.qa.c.trade += 1;
            }
            lw_protocol::trade::S_BARTER => {
                if let Some(s) = lw_protocol::trade::BarterState::decode(b) {
                    if !s.open && s.ended != 0 && self.qa.barter.is_some_and(|o| o.open) {
                        let why = ["open", "done", "they cancelled", "we cancelled", "too far apart", "someone left"].get(s.ended as usize).copied().unwrap_or("other");
                        bump(&mut self.qa.barter_ends, why.to_string(), 1);
                        if s.ended == lw_protocol::trade::BARTER_DONE {
                            self.qa.barters_done += 1;
                        }
                    }
                    self.qa.barter = Some(s);
                }
            }
            S_GATHER if b.len() > 1 => {
                self.qa.c.gather += 1;
                if let Some(v) = ga::View::decode(&b[1..]) {
                    if v.state == ga::DONE && self.qa.gather_state != ga::DONE && v.count > 0 {
                        let name = item::item(v.item as u64).map_or_else(|| format!("item {}", v.item), |i| i.name());
                        bump(&mut self.qa.gathered, name, v.count as u64);
                    }
                    if v.state == ga::SPENT {
                        self.qa.spent_nodes.push((v.x, v.y));
                    }
                    self.qa.gather_state = v.state;
                }
            }
            S_JOURNEY => self.qa.c.journey += 1,
            S_LEGACY => {
                self.qa.c.legacy += 1;
                if let Some(l) = lw_shared::legacy::Legacy::decode(b) {
                    self.qa.dungeons_cleared.clear();
                    for (&d, &n) in &l.dungeons {
                        let name = content().dungeons.get(d as usize).map_or_else(|| format!("dungeon {d}"), |d| d.name.clone());
                        self.qa.dungeons_cleared.insert(name, n as u64);
                    }
                    self.qa.bosses = l.bosses.values().map(|&n| n as u64).sum();
                }
            }
            S_MARKET_HISTORY => self.qa.c.history += 1,
            S_PORTALS if b.len() >= 2 => {
                let n = b[1] as usize;
                let u32at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as f64 / 16.0;
                self.qa.portal_dungeon = (0..n).filter(|k| 2 + k * PORTAL_BYTES + 9 <= b.len()).map(|k| (u32at(2 + k * PORTAL_BYTES), u32at(6 + k * PORTAL_BYTES), b[2 + k * PORTAL_BYTES + 8])).collect();
            }
            lw_protocol::chat::S_CHAT => {
                if let Some(said) = lw_protocol::chat::decode_line(b) {
                    if said.kind == lw_protocol::chat::KIND_NOTICE {
                        if said.text.contains("fell for good") {
                            self.qa.falls_for_good += 1;
                        }
                        // Numbers out, so the same notice counts as one line.
                        let text: String = said.text.chars().map(|c| if c.is_ascii_digit() { '#' } else { c }).collect();
                        bump(&mut self.qa.notices, text.chars().take(80).collect(), 1);
                    }
                }
            }
            S_REFUSED if self.phase == Phase::Playing => self.qa_closed(),
            _ => {}
        }
        let _ = now;
    }

    /// Snapshot bookkeeping: level, gold, deaths, speed, dungeons.
    fn qa_snapshot(&mut self, now: Instant) {
        let Some(map) = self.qa.map.clone() else { return };
        let me = self.me;
        let started = *self.qa.started.get_or_insert(now);
        if self.qa.level_first == 0 {
            self.qa.level_first = me.level;
        }
        if me.level != self.qa.level_last {
            self.qa.levels.push(((now - started).as_secs_f32(), me.level));
        }
        self.qa.level_last = me.level;
        self.qa.level_max = self.qa.level_max.max(me.level);
        // Gold: every profile's rises are kept with when they came (seconds into the run).
        let first = *self.qa.gold_first.get_or_insert(me.gold);
        if me.gold.saturating_sub(first) > self.qa.gold_max_rise {
            self.qa.gold_rises.push(((now - started).as_secs_f32(), me.gold - first));
            self.qa.gold_max_rise = me.gold - first;
        }
        let dead = me.flags & SELF_DEAD != 0;
        if dead && self.qa.died_at.is_none() {
            self.qa.died_at = Some(now);
            let at = place(&map, self.pos());
            bump(&mut self.qa.deaths_at, at, 1);
            let (mx, my) = (me.x as f64 / UNITS, me.y as f64 / UNITS);
            let by = self.known_kinds.iter().filter(|(id, _)| self.known.contains_key(id)).map(|(id, k)| (self.known[id], *k)).min_by(|a, b| (a.0 .0 - mx).hypot(a.0 .1 - my).total_cmp(&(b.0 .0 - mx).hypot(b.0 .1 - my)));
            let name = by.and_then(|(_, k)| content().monsters.get(k as usize)).map_or_else(|| "no enemy in view".to_string(), |m| m.name.clone());
            bump(&mut self.qa.deaths_by, name, 1);
        }
        if !dead && me.flags & SELF_SAFE == 0 {
            if let Some(at) = self.qa.died_at.take() {
                self.qa.death_to_play_s.push((now - at).as_secs_f32());
            }
        }
        // Fastest straight-line speed over whole seconds, teleports (5+ tiles a second) aside.
        let p = (me.x, me.y);
        // A jump of over two tiles between two snapshots is a teleport (portal, recall,
        // respawn, waystone), not walking: the window starts again after it.
        if self.qa.last_step.is_some_and(|l| ((p.0 - l.0) as f64).hypot((p.1 - l.1) as f64) / UNITS > 2.0) || dead {
            self.qa.speed_win = None;
        }
        self.qa.last_step = Some(p);
        match self.qa.speed_win {
            Some((at, from)) if now - at >= Duration::from_secs(1) => {
                let d = ((p.0 - from.0) as f64).hypot((p.1 - from.1) as f64) / UNITS / (now - at).as_secs_f64();
                if !dead {
                    self.qa.max_speed = self.qa.max_speed.max(d);
                }
                self.qa.speed_win = Some((now, p));
            }
            None => self.qa.speed_win = Some((now, p)),
            _ => {}
        }
        // Into a dungeon: which one, by the portal it stood at.
        let inside = map.pocket_at(self.pos()).filter(|_| !map.in_lobby(self.pos()) && !map.in_hideout(self.pos()) && map.realm_of(self.pos()).is_none());
        if inside.is_some() && self.qa.entered.is_none() {
            let (x, y) = (me.x as f64 / UNITS, me.y as f64 / UNITS);
            let _ = (x, y);
            let d = self.qa.portal_dungeon.iter().min_by(|a, b| (a.0 - self.last_out.0).hypot(a.1 - self.last_out.1).total_cmp(&(b.0 - self.last_out.0).hypot(b.1 - self.last_out.1))).map(|p| p.2);
            let name = d.and_then(|d| content().dungeons.get(d as usize)).map_or_else(|| "unknown".to_string(), |d| d.name.clone());
            bump(&mut self.qa.dungeons_entered, name, 1);
            self.qa.entered = Some(d.unwrap_or(255));
        } else if inside.is_none() {
            self.qa.entered = None;
            self.last_out = (me.x as f64 / UNITS, me.y as f64 / UNITS);
        }
    }

    /// Judge the request in flight, if its answer is in (or it timed out).
    fn qa_judge(&mut self, now: Instant) {
        let Some(p) = self.qa.pending.as_ref() else { return };
        let c = self.qa.c;
        let moved = ((self.me.x - p.pos.0) as f64).hypot((self.me.y - p.pos.1) as f64) / UNITS > 5.0;
        let verdict: Option<(bool, String)> = match p.judge {
            Judge::Trade if c.trade > p.base.trade => Some(if c.refused.1 != p.base.refused.1 { (false, refuse_name(c.refused.0)) } else { (true, String::new()) }),
            Judge::Inv if c.inv > p.base.inv => Some((true, String::new())),
            Judge::Workshop if c.ws > p.base.ws || c.inv > p.base.inv => Some((true, String::new())),
            Judge::Gather if c.gather > p.base.gather => Some(if matches!(self.qa.gather_state, ga::WORKING | ga::DONE) { (true, String::new()) } else { (false, gather_name(self.qa.gather_state).to_string()) }),
            Judge::Moved if moved => Some((true, String::new())),
            Judge::Journey if c.journey > p.base.journey => Some((true, String::new())),
            Judge::Legacy if c.legacy > p.base.legacy => Some((true, String::new())),
            Judge::History if c.history > p.base.history => Some((true, String::new())),
            _ if now - p.at > Duration::from_secs(4) => Some((false, "no visible effect (no reason sent)".into())),
            _ => None,
        };
        if let Some((ok, why)) = verdict {
            let label = p.label;
            self.qa.pending = None;
            self.tally(label, Some(ok), &why);
            if ok && matches!(label, "workbench craft" | "forge rarity" | "enchant reroll" | "forge smelt" | "workbench pickaxe" | "workbench rod" | "alchemy brew" | "alchemy cook" | "forge scrap" | "station upgrade") {
                bump(&mut self.qa.stations, label, 1);
            }
        }
    }

    fn request(&mut self, label: &'static str, judge: Judge, payload: &[u8], now: Instant) {
        self.tally(label, None, "");
        self.qa.pending = Some(Pending { label, judge, at: now, base: self.qa.c, pos: (self.me.x, self.me.y) });
        self.send(payload);
    }

    fn trade_req(&mut self, label: &'static str, r: TradeReq, now: Instant) {
        let mut out = Vec::with_capacity(TRADE_BYTES);
        r.encode(&mut out);
        self.request(label, Judge::Trade, &out, now);
    }

    /// Walk toward `to` (kernel units); true once within `reach`. Gives up (and says so) after
    /// 25 s without getting a tile closer, side-stepping on the way.
    fn walk(&mut self, to: V2, reach: i32, msg: &mut InputMsg, now: Instant, label: &str) -> Option<bool> {
        let d2 = self.pos().dist2(to);
        if d2 <= (reach as i64) * (reach as i64) {
            self.qa.walk_since = None;
            return Some(true);
        }
        let since = *self.qa.walk_since.get_or_insert_with(|| {
            self.qa.walk_best = i64::MAX;
            now
        });
        if d2 + (ONE as i64) * (ONE as i64) < self.qa.walk_best {
            self.qa.walk_best = d2;
            self.qa.walk_since = Some(now);
        } else if now - since > Duration::from_secs(25) {
            self.qa.walk_since = None;
            bump(&mut self.qa.unreachable, label.to_string(), 1);
            return None;
        } else if now - since > Duration::from_secs(3) && self.qa.detour_until.is_none_or(|u| now > u + Duration::from_secs(2)) {
            self.qa.detour_until = Some(now + Duration::from_millis(1200));
            self.qa.detour_left = !self.qa.detour_left;
        }
        let mut a = angle((to.y - self.me.y) as f64, (to.x - self.me.x) as f64);
        if self.qa.detour_until.is_some_and(|u| now < u) {
            a = if self.qa.detour_left { a.wrapping_add(16384) } else { a.wrapping_sub(16384) };
        }
        msg.mv = a;
        msg.flags |= IN_MOVE;
        Some(false)
    }

    /// The next things this profile does, when it has nothing planned.
    fn plan(&mut self) {
        use Op::*;
        use Task::*;
        let p = self.profile.unwrap();
        self.qa.cycle += 1;
        let cycle = self.qa.cycle;
        let lobby = |at: (i32, i32), name: &'static str, ops: Vec<Op>| At { spot: Spot::Lobby(at, name), ops };
        let hide = |s: u8, ops: Vec<Op>| At { spot: Spot::Hideout(s), ops };
        let t: Vec<Task> = match p {
            Profile::Beginner => {
                let mut v = vec![Fight { secs: 150 }];
                if cycle % 3 == 0 {
                    v.push(lobby(town::WAYFINDER, "Wayfinder", vec![JourneyBonus, JourneyClaim]));
                }
                v
            }
            Profile::Casual => vec![Fight { secs: 70 }, lobby(town::SHOP, "Shop", vec![ShopQuote, ShopBuyPotion]), Reconnect],
            Profile::Experienced => vec![
                Fight { secs: 90 },
                Delve { secs: 120 },
                hide(5, vec![BankDeposit, BankSort, BankWithdraw]),
                hide(ws::BENCH, vec![Craft]),
                hide(4, vec![Forge]),
                hide(ws::FORGE, vec![Scrap, Smelt]),
                hide(ws::ENCHANT, vec![Enchant]),
                At { spot: Spot::Here, ops: vec![Record] },
            ],
            Profile::Hardcore => vec![Fight { secs: 150 }, Delve { secs: 150 }, At { spot: Spot::Here, ops: vec![Record] }],
            Profile::Gatherer => {
                let tools = self.qa.last_inv.as_ref().map_or(0, |(items, _)| items.iter().filter(|&&g| item::item(g).is_some_and(|i| i.slot == item::TOOL)).count());
                if tools == 0 {
                    vec![Fight { secs: 120 }, hide(ws::BENCH, vec![Pickaxe, Rod])]
                } else {
                    vec![Gather { secs: 180 }, hide(ws::FORGE, vec![Smelt]), hide(ws::ALCHEMY, vec![Cook]), hide(5, vec![BankDeposit])]
                }
            }
            Profile::Merchant => vec![
                Fight { secs: 60 },
                lobby(town::EXCHANGE, "Exchange", vec![MarketQuote, MarketSell, MarketBid, MarketHistory, MarketCollect, MarketAbort]),
                Barter { secs: 40 },
                lobby(town::SHOP, "Shop", vec![ShopQuote, ShopBuyPotion]),
                hide(5, vec![BankDeposit, BankSort]),
            ],
            Profile::Completionist => vec![
                lobby(town::WAYFINDER, "Wayfinder", vec![JourneyBonus, JourneyClaim, JourneyChest]),
                lobby(town::INSURANCE, "Fatekeeper", vec![Insure]),
                lobby(town::PRESTIGE, "Ascendant", vec![Prestige]),
                lobby(town::SHOP, "Shop", vec![ShopQuote]),
                lobby(town::EXCHANGE, "Exchange", vec![MarketQuote, MarketHistory]),
                hide(5, vec![BankSort]),
                hide(ws::FORGE, vec![Smelt, Upgrade(ws::FORGE)]),
                hide(4, vec![Forge]),
                hide(ws::BENCH, vec![Craft, Upgrade(ws::BENCH)]),
                hide(ws::ENCHANT, vec![Enchant]),
                hide(ws::ALCHEMY, vec![Brew, Cook]),
                At { spot: Spot::Here, ops: vec![Record] },
                Fight { secs: 90 },
                At { spot: Spot::Here, ops: vec![Waystone((cycle % 4) as u8)] },
                Delve { secs: 120 },
            ],
            Profile::Adversarial => vec![Hostile { n: 40 }, lobby(town::SHOP, "Shop", vec![ShopQuote]), Hostile { n: 40 }, Reconnect],
        };
        self.qa.tasks.extend(t);
    }

    /// Get to the lobby, or the hideout: recall out of a realm, walk to the hideout portal.
    /// Returns true once there.
    fn go_safe(&mut self, hideout: bool, msg: &mut InputMsg, now: Instant) -> Option<bool> {
        let map = self.qa.map.clone()?;
        let p = self.pos();
        if self.qa.pending.is_some() {
            return Some(false);
        }
        if hideout && map.in_hideout(p) || !hideout && map.in_lobby(p) {
            return Some(true);
        }
        if map.in_hideout(p) || !map.in_lobby(p) {
            // Out in the world or in the hideout (when the lobby is wanted): home first.
            if self.me.flags >> SELF_TP_SHIFT == 0 {
                self.request("recall", Judge::Moved, &[C_ACTION, ACT_RECALL, 0, 0, 0], now);
            }
            return Some(false);
        }
        let door = town::station_at(map.lobby(), town::HIDEOUT_PORTAL);
        match self.walk(door, town::STATION_REACH * 3 / 4, msg, now, "hideout portal")? {
            true => {
                self.request("enter hideout", Judge::Moved, &[C_ACTION, ACT_ENTER, 0, 0, 0], now);
                Some(false)
            }
            false => Some(false),
        }
    }

    fn spot_pos(&self, s: Spot) -> Option<(V2, i32, String)> {
        let map = self.qa.map.as_ref()?;
        Some(match s {
            Spot::Lobby(at, name) => (town::station_at(map.lobby(), at), town::STATION_REACH * 3 / 4, name.to_string()),
            Spot::Hideout(4) => (ws::anvil(map), ws::REACH * 3 / 4, "anvil".into()),
            Spot::Hideout(5) => (map.chest(0), town::STATION_REACH * 3 / 4, "bank chest".into()),
            Spot::Hideout(s) => (ws::spot(map, s), ws::REACH * 3 / 4, ws::NAMES[s as usize % ws::STATIONS].to_string()),
            Spot::Here => (self.pos(), i32::MAX / 2, String::new()),
        })
    }

    fn pack(&self) -> Vec<u64> {
        self.qa.last_inv.as_ref().map_or_else(Vec::new, |(items, _)| items.clone())
    }

    /// Send one op. False if there was nothing to do it with (counted as skipped).
    fn do_op(&mut self, op: Op, now: Instant) -> bool {
        use Op::*;
        let items = self.pack();
        let pack_slot = |want: &dyn Fn(u64) -> bool| items.iter().skip(4).position(|&g| g != 0 && want(g)).map(|k| k as u8);
        let gear = |g: u64| item::item(g).is_some_and(|i| i.slot <= item::RING);
        let tr = |op: u8, a: u8, b: u8, code: u64, qty: u32, price: u64| TradeReq { op, a, b, code, qty, price };
        let ws_op = |o: u8| ACT_WORKSHOP + o;
        match op {
            ShopQuote | MarketQuote => {
                let code = self.shop[rand(&mut self.rng) as usize % self.shop.len().max(1)];
                self.trade_req(op.label(), tr(TR_QUOTE, 0, 0, code, 0, 0), now)
            }
            ShopBuyPotion => self.trade_req(op.label(), tr(TR_SHOP_BUY, 0, 0, town::stackable(3), 1, 0), now),
            MarketSell => {
                let Some(k) = pack_slot(&gear) else { return false };
                let code = items[4 + k as usize];
                let slot = (0..town::OFFER_SLOTS as u8).find(|&s| self.qa.trade.offers.get(s as usize).is_none_or(|o| o.code == 0)).unwrap_or(0);
                self.trade_req(op.label(), tr(TR_OFFER, slot, 0, code, 1, 5_000), now)
            }
            MarketBid => {
                let slot = (0..town::OFFER_SLOTS as u8).find(|&s| self.qa.trade.offers.get(s as usize).is_none_or(|o| o.code == 0)).unwrap_or(0);
                self.trade_req(op.label(), tr(TR_OFFER, slot, 1, town::stackable(3), 1, 10), now)
            }
            MarketCollect => self.trade_req(op.label(), tr(TR_COLLECT, 255, 0, 0, 0, 0), now),
            MarketAbort => {
                let Some(slot) = self.qa.trade.offers.iter().position(|o| o.code != 0 && !o.aborted) else { return false };
                self.trade_req(op.label(), tr(TR_ABORT, slot as u8, 0, 0, 0, 0), now)
            }
            MarketHistory => self.request(op.label(), Judge::History, &[C_ACTION, ACT_MARKET_HISTORY, 0, 0, 0], now),
            BankDeposit => {
                let Some(k) = pack_slot(&|g| item::item(g).is_some_and(|i| i.slot <= item::RING || i.slot == item::RESOURCE || i.slot == item::MATERIAL)) else { return false };
                self.trade_req(op.label(), TradeReq { qty: 1, ..TradeReq::bank(TR_VAULT, town::BANK_FREE, k as u16) }, now)
            }
            BankWithdraw => {
                if self.qa.trade.vault.iter().all(|&g| g == 0) {
                    return false;
                }
                let slot = self.qa.trade.vault.iter().position(|&g| g != 0).unwrap_or(0);
                self.trade_req(op.label(), TradeReq { qty: 0, ..TradeReq::bank(TR_VAULT, slot as u16, 255) }, now)
            }
            BankSort => self.trade_req(op.label(), tr(TR_VAULT_SORT, 0, 0, 0, 0, 0), now),
            Insure => self.request(op.label(), Judge::Trade, &[C_ACTION, ACT_INSURE, 0, 0, 0], now),
            Prestige => self.request(op.label(), Judge::Inv, &[C_ACTION, ACT_PRESTIGE, 0, 0, 0], now),
            JourneyBonus => self.request(op.label(), Judge::Journey, &[C_ACTION, ACT_JOURNEY + lw_shared::journey::OP_BONUS, 0, 0, 0], now),
            JourneyClaim => self.request(op.label(), Judge::Journey, &[C_ACTION, ACT_JOURNEY + lw_shared::journey::OP_CLAIM, (self.qa.cycle % 3) as u8, 0, 0], now),
            JourneyChest => self.request(op.label(), Judge::Journey, &[C_ACTION, ACT_JOURNEY + lw_shared::journey::OP_CHEST_TAKE, 255, 0, 0], now),
            Record => self.request(op.label(), Judge::Legacy, &[C_ACTION, ACT_RECORD, 0, 0, 0], now),
            Craft => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_CRAFT), item::WEAPON, 1, 0], now),
            Forge => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_FORGE), 0, 0, 0], now),
            Enchant => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_ENCHANT), 0, 1, 0], now),
            Smelt => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_SMELT), 0, 255, 0], now),
            Pickaxe => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_TOOL), item::PICKAXE, 0, 0], now),
            Rod => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_TOOL), item::ROD, 0, 0], now),
            Brew => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_BREW), 0, 1, 0], now),
            Cook => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_COOK), 0, 1, 0], now),
            Scrap => {
                let Some(k) = pack_slot(&gear) else { return false };
                self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_SCRAP), k, 0, 0], now)
            }
            Upgrade(s) => self.request(op.label(), Judge::Workshop, &[C_ACTION, ws_op(ws::OP_UPGRADE), s, 0, 0], now),
            Waystone(k) => {
                if self.me.flags & SELF_SAFE != 0 {
                    return false;
                }
                self.request(op.label(), Judge::Moved, &[C_ACTION, ACT_WAYSTONE, k, 0, 0], now)
            }
        }
        true
    }

    /// The profile's turn: fills `msg` (movement) and sends requests. Returns true when it
    /// has handled the tick itself; false lets the ordinary fight code steer toward `camp`.
    pub(crate) fn profile_step(&mut self, now: Instant, msg: &mut InputMsg) -> bool {
        self.qa_snapshot(now);
        self.qa_judge(now);
        let Some(map) = self.qa.map.clone() else { return true };
        let dead = self.me.flags & SELF_DEAD != 0;
        // Camps by profile: the tiers this player would choose at its level.
        let cap = match self.profile.unwrap() {
            Profile::Beginner | Profile::Gatherer | Profile::Merchant | Profile::Adversarial => 1,
            Profile::Casual => 2,
            Profile::Completionist => (self.me.level / 5 + 1).min(4),
            Profile::Experienced => (self.me.level / 4 + 1).min(8),
            Profile::Hardcore => (self.me.level / 3 + 2).min(10),
        };
        if cap != self.camp_cap {
            self.camp_cap = cap;
            let lo = if cap > 2 { cap - 1 } else { 1 };
            let town = (map.realm().x as f64 / UNITS, map.realm().y as f64 / UNITS);
            let mut camps: Vec<(f64, f64, f64)> = self.all_camps.iter().filter(|c| c.2 >= lo && c.2 <= cap).map(|c| (c.0, c.1, (c.0 - town.0).hypot(c.1 - town.1))).collect();
            camps.sort_by(|a, b| a.2.total_cmp(&b.2));
            if !camps.is_empty() {
                self.camps = camps.into_iter().map(|c| (c.0, c.1)).collect();
                self.camp = self.pick_camp();
            }
        }
        if dead {
            return true;
        }
        if self.me.potions > 0 && (self.me.hp as u32) * 100 < self.me.max_hp as u32 * if self.profile == Some(Profile::Beginner) { 25 } else { 45 } {
            msg.flags |= IN_POTION;
        }
        if self.qa.tasks.is_empty() {
            self.plan();
        }
        let Some(task) = self.qa.tasks.front().cloned() else { return true };
        if !self.qa.task_started {
            self.qa.task_started = true;
            self.qa.ops_done = 0;
            self.qa.walk_since = None;
            self.qa.task_until = match task {
                Task::Fight { secs } | Task::Delve { secs } | Task::Gather { secs } | Task::Barter { secs } => Some(now + Duration::from_secs(secs)),
                _ => Some(now + Duration::from_secs(90)),
            };
            if matches!(task, Task::Delve { .. }) {
                self.delve_until = None;
            }
        }
        let done = |b: &mut Bot| {
            b.qa.tasks.pop_front();
            b.qa.task_started = false;
        };
        if self.qa.task_until.is_some_and(|u| now >= u) && self.qa.pending.is_none() {
            if let Task::At { spot, .. } = &task {
                let name = self.spot_pos(*spot).map_or_else(String::new, |s| s.2);
                bump(&mut self.qa.unreachable, format!("{name} (task timed out)"), 1);
            }
            done(self);
            return true;
        }
        let safe = self.me.flags & SELF_SAFE != 0;
        match task {
            Task::Fight { .. } | Task::Delve { .. } => {
                if safe {
                    // Out to a realm: walk to the portal and through it.
                    if map.in_hideout(self.pos()) {
                        let _ = self.go_safe(false, msg, now);
                        return true;
                    }
                    if self.qa.pending.is_none() && self.walk(map.portal(), ONE, msg, now, "realm portal") == Some(true) {
                        self.request("enter realm", Judge::Moved, &[C_ACTION, ACT_ENTER, 0, 0, 0], now);
                    }
                    return true;
                }
                if self.pick_up(now, msg) {
                    return true;
                }
                if matches!(task, Task::Delve { .. }) {
                    self.role = Role::Delver;
                } else {
                    self.role = Role::Fighter;
                }
                false
            }
            Task::Gather { .. } => {
                if safe {
                    if self.qa.pending.is_none() && self.walk(map.portal(), ONE, msg, now, "realm portal") == Some(true) {
                        self.request("enter realm", Judge::Moved, &[C_ACTION, ACT_ENTER, 0, 0, 0], now);
                    }
                    return true;
                }
                if self.qa.pending.is_some() || self.qa.gather_state == ga::WORKING {
                    return true;
                }
                // The nearest node within 30 tiles that is not known spent.
                let (tx, ty) = (self.me.x.div_euclid(ONE), self.me.y.div_euclid(ONE));
                let mut best: Option<(i64, ga::Node)> = None;
                for y in ty - 30..=ty + 30 {
                    for x in tx - 30..=tx + 30 {
                        if let Some(n) = ga::node_at(&map, x, y) {
                            if self.qa.spent_nodes.contains(&(n.x, n.y)) || self.qa.gather_left_node == Some((n.x, n.y)) {
                                continue;
                            }
                            let d = self.pos().dist2(n.pos());
                            if best.is_none_or(|(b, _)| d < b) {
                                best = Some((d, n));
                            }
                        }
                    }
                }
                let Some((_, node)) = best else {
                    // Nothing near: fight on toward a camp, the map has more elsewhere.
                    return false;
                };
                match self.walk(node.pos(), ga::REACH * 3 / 4, msg, now, "ore vein or fishing spot") {
                    Some(true) => {
                        self.request("gather", Judge::Gather, &[C_ACTION, ACT_GATHER, 0, 0, 0], now);
                        if !matches!(self.qa.gather_state, ga::WORKING | ga::DONE | ga::IDLE) {
                            self.qa.gather_left_node = Some((node.x, node.y));
                        }
                    }
                    None => self.qa.gather_left_node = Some((node.x, node.y)),
                    _ => {}
                }
                true
            }
            Task::At { spot, ops } => {
                if self.qa.pending.is_some() {
                    return true;
                }
                let there = match spot {
                    Spot::Lobby(..) => self.go_safe(false, msg, now),
                    Spot::Hideout(_) => self.go_safe(true, msg, now),
                    Spot::Here => Some(true),
                };
                match there {
                    None => {
                        done(self);
                        return true;
                    }
                    Some(false) => return true,
                    Some(true) => {}
                }
                let Some((to, reach, name)) = self.spot_pos(spot) else { return true };
                match self.walk(to, reach, msg, now, &name) {
                    None => done(self),
                    Some(false) => {}
                    Some(true) => {
                        while self.qa.ops_done < ops.len() {
                            let op = ops[self.qa.ops_done];
                            self.qa.ops_done += 1;
                            if self.do_op(op, now) {
                                return true;
                            }
                            bump(&mut self.qa.notices, format!("skipped {} (nothing to use)", op.label()), 1);
                        }
                        done(self);
                    }
                }
                true
            }
            Task::Barter { .. } => {
                // Both partners at the Exchange, asking each other until the trade opens.
                if self.go_safe(false, msg, now) != Some(true) {
                    return true;
                }
                let to = town::station_at(map.lobby(), (town::EXCHANGE.0 - 1, town::EXCHANGE.1 + 1 + (self.n / 8 % 2) as i32));
                if self.walk(to, ONE / 2, msg, now, "Exchange (trade)") != Some(true) {
                    return true;
                }
                let partner = if self.n / 8 % 2 == 0 { self.n + 8 } else { self.n.wrapping_sub(8) };
                let Some(&them) = IDS.lock().unwrap().get(&partner) else { return true };
                let open = self.qa.barter.is_some_and(|b| b.open);
                if !open {
                    self.qa.barter_offered = false;
                    if self.qa.barter_next.is_none_or(|t| now >= t) {
                        self.qa.barter_next = Some(now + Duration::from_secs(3));
                        self.tally("trade ask", None, "");
                        self.trade(TR_P_ASK, 0, 0, them as u64, 0, 0);
                    }
                    return true;
                }
                let s = self.qa.barter.unwrap();
                if !self.qa.barter_offered {
                    self.qa.barter_offered = true;
                    self.tally("trade ask", Some(true), "");
                    let items = self.pack();
                    if let Some(k) = items.iter().skip(4 + item::KEYED_PACK_SLOTS).position(|&g| g != 0) {
                        self.tally("trade offer item", None, "");
                        self.trade(TR_P_OFFER, (k + item::KEYED_PACK_SLOTS) as u8, 0, 0, 0, 0);
                    }
                    return true;
                }
                if !s.mine.accepted && self.qa.barter_accepted_rev != s.offer_rev + 1 && self.qa.barter_next.is_none_or(|t| now >= t) {
                    self.qa.barter_accepted_rev = s.offer_rev + 1;
                    self.qa.barter_next = Some(now + Duration::from_secs(2));
                    self.tally("trade accept", None, "");
                    self.trade(TR_P_ACCEPT, 0, 0, 0, s.offer_rev, 0);
                }
                true
            }
            Task::Reconnect => {
                done(self);
                // Sign out as a player does (the connection closed), back in a few seconds.
                self.tally("sign out and in", None, "");
                let mut close = Vec::new();
                lw_protocol::ws::write_frame(&mut close, lw_protocol::ws::OP_CLOSE, &[], Some([1, 2, 3, 4]));
                if let Some(s) = self.sock.as_mut() {
                    let _ = s.write_all(&close);
                }
                self.cut(now);
                self.cuts -= 1;
                self.start_at = now + Duration::from_secs(3 + rand(&mut self.rng) % 5);
                true
            }
            Task::Hostile { n } => {
                if self.qa.hostile_seq >= n {
                    self.qa.hostile_seq = 0;
                    done(self);
                } else if self.seq % 5 == 0 {
                    self.qa.hostile_seq += 1;
                    self.hostile(now);
                }
                // Inputs that try to walk faster than a character can: five a tick, all moving.
                if self.seq % 3 == 0 {
                    for k in 0..4 {
                        let mut b = Vec::with_capacity(INPUT_BYTES);
                        InputMsg { seq: self.seq.wrapping_add(k), mv: 0, flags: IN_MOVE, ..Default::default() }.encode(&mut b);
                        self.send(&b);
                    }
                    *self.hostile_count("input flood (4 extra a tick)") += 1;
                }
                msg.mv = 0;
                msg.flags |= IN_MOVE;
                true
            }
        }
    }

    /// Out of a fight, with a bag of ours (or anyone's) in reach: walk onto it and take what
    /// it holds into free pack slots, as a player does. True while busy with it.
    fn pick_up(&mut self, now: Instant, msg: &mut InputMsg) -> bool {
        if self.qa.pending.is_some() {
            return true;
        }
        let (mx, my) = (self.me.x as f64 / UNITS, self.me.y as f64 / UNITS);
        if self.nearest.is_some_and(|m| (m.0 - mx).hypot(m.1 - my) < 7.0) {
            return false;
        }
        let pos = self.pos();
        let Some(&(x, y, items)) = self
            .qa
            .bags
            .iter()
            .filter(|b| b.2.iter().any(|&g| g != 0) && !self.qa.bags_skipped.contains(&(b.0, b.1)) && pos.dist2(v2(b.0, b.1)) < (ONE as i64 * 12).pow(2))
            .min_by_key(|b| pos.dist2(v2(b.0, b.1)))
        else {
            return false;
        };
        match self.walk(v2(x, y), ONE, msg, now, "loot bag") {
            None => {
                self.qa.bags_skipped.push((x, y));
                false
            }
            Some(false) => true,
            Some(true) => {
                let pack = self.pack();
                let free = pack.iter().skip(4).position(|&g| g == 0);
                let k = items.iter().position(|&g| g != 0).unwrap();
                match free {
                    None => {
                        bump(&mut self.qa.notices, "pack full: loot left behind".into(), 1);
                        self.qa.bags_skipped.push((x, y));
                        false
                    }
                    Some(i) => {
                        // One try per bag slot: a bag that will not give it up is left.
                        if self.qa.bags_skipped.len() > 64 {
                            self.qa.bags_skipped.clear();
                        }
                        self.request("loot pickup", Judge::Inv, &[C_ACTION, ACT_MOVE, item::AT_BAG + k as u8, item::AT_PACK + i as u8, 0], now);
                        if items.iter().filter(|&&g| g != 0).count() == 1 {
                            self.qa.bags_skipped.push((x, y));
                        }
                        true
                    }
                }
            }
        }
    }

    fn hostile_count(&mut self, k: &'static str) -> &mut u64 {
        self.qa.hostile_sent.entry(k).or_default()
    }

    /// One hostile message, in turn through the kinds a broken or malicious client sends.
    fn hostile(&mut self, now: Instant) {
        use lw_protocol::{admin, dev};
        let k = rand(&mut self.rng) % 22;
        let r = rand(&mut self.rng);
        let tr = |op: u8, a: u8, b: u8, code: u64, qty: u32, price: u64| {
            let mut out = Vec::new();
            TradeReq { op, a, b, code, qty, price }.encode(&mut out);
            out
        };
        let (name, payload): (&'static str, Vec<u8>) = match k {
            0 => ("truncated input", vec![C_INPUT, 1, 2]),
            1 => ("truncated action", vec![C_ACTION, ACT_MOVE]),
            2 => ("action too long", vec![C_ACTION; 300]),
            3 => ("unknown opcode", vec![0xEE, r as u8, (r >> 8) as u8, 7, 7, 7]),
            4 => ("empty message", vec![]),
            5 => ("slots out of range", vec![C_ACTION, ACT_MOVE, 200 + (r % 56) as u8, 255, 0]),
            6 => ("use slot out of range", vec![C_ACTION, ACT_USE, 255, 255, 255]),
            7 => ("workshop op out of range", vec![C_ACTION, ACT_WORKSHOP + 1 + (r % 11) as u8, 255, 255, 255]),
            8 => ("journey op out of range", vec![C_ACTION, ACT_JOURNEY + 1 + (r % 7) as u8, 255, 255, 255]),
            9 => ("offer of u32::MAX at u64::MAX", tr(TR_OFFER, 0, (r & 1) as u8, town::stackable(3), u32::MAX, u64::MAX)),
            10 => ("offer for nothing held", tr(TR_OFFER, 3, 0, r | 1, 999_999, 1)),
            11 => ("bank slot past the end", { let mut o = Vec::new(); TradeReq { qty: (r & 1) as u32, ..TradeReq::bank(TR_VAULT, 65_535, 255) }.encode(&mut o); o }),
            12 => ("coins u64::MAX", tr(TR_COINS, 0, 0, u64::MAX, 0, 0)),
            13 => ("shop buy u32::MAX", tr(TR_SHOP_BUY, 0, 0, town::stackable(3), u32::MAX, 0)),
            14 => ("gold purchase (not open)", tr(TR_BUY_GOLD, (r % 6) as u8, 0, 0, 0, 0)),
            15 => ("trade ask self or nobody", tr(TR_P_ASK, 0, 0, if r & 1 == 0 { self.qa.ch as u64 } else { 0xFFFF }, 0, 0)),
            16 => ("admin request (not an admin)", admin::AdminReq { op: [admin::AD_GOLD, admin::AD_GIVE, admin::AD_KICK, admin::AD_BAN][(r % 4) as usize], target: self.qa.ch, arg: u32::MAX, text: "qa".into() }.encode()),
            17 => ("dev request (not an admin)", dev::DevReq::new(dev::DV_KNOB, (r % 64) as u16, i32::MAX, "qa").encode()),
            18 => ("replayed request", self.qa.replay.get((r % self.qa.replay.len().max(1) as u64) as usize).cloned().unwrap_or_else(|| tr(TR_COLLECT, 255, 0, 0, 0, 0))),
            19 => ("chat burst and oversize", {
                for _ in 0..30 {
                    let mut line = vec![lw_protocol::chat::C_CHAT];
                    line.extend(std::iter::repeat_n(b'x', 4000));
                    self.send(&line);
                }
                lw_protocol::chat::encode_say("/clan join \u{0}\u{7f}")
            }),
            20 => ("login and play mid-game", {
                let mut b = Vec::new();
                lw_protocol::auth::encode_play(&mut b, lw_protocol::auth::PLAY_NEW, 255, "x");
                b
            }),
            _ => ("rapid fire 300 actions", {
                for _ in 0..300 {
                    self.send(&[C_ACTION, ACT_MOVE, 4, 5, 0]);
                }
                vec![C_ACTION, ACT_RECALL, 0, 0, 0]
            }),
        };
        if k == 9 || k == 12 || k == 13 {
            self.qa.replay.push(payload.clone());
            self.qa.replay.truncate(8);
        }
        *self.hostile_count(name) += 1;
        self.qa.last_hostile = Some(name);
        self.send(&payload);
        let _ = now;
    }
}

/// Everything the bots of one profile saw, summed.
#[derive(Default)]
pub struct Sum {
    pub bots: u64,
    pub playing: u64,
    pub secs: f64,
    pub logins: u64,
    pub levels_gained: u64,
    pub level_max: u8,
    pub level_end: Vec<u8>,
    pub actions: BTreeMap<&'static str, Tally>,
    pub deaths_at: BTreeMap<String, u64>,
    pub deaths_by: BTreeMap<String, u64>,
    pub falls: u64,
    pub recover: Vec<f32>,
    pub gained: BTreeMap<String, u64>,
    pub spent: BTreeMap<String, u64>,
    pub gathered: BTreeMap<String, u64>,
    pub stations: BTreeMap<&'static str, u64>,
    pub entered: BTreeMap<String, u64>,
    pub cleared: BTreeMap<String, u64>,
    pub bosses: u64,
    pub unreachable: BTreeMap<String, u64>,
    pub notices: BTreeMap<String, u64>,
    pub barters_done: u64,
    pub barter_ends: BTreeMap<String, u64>,
    pub hostile: BTreeMap<&'static str, u64>,
    pub closed_after: BTreeMap<&'static str, u64>,
    pub gold_rise: u64,
    pub gold_rises: Vec<(f32, u64)>,
    pub pack_rise: usize,
    pub max_speed: f64,
    pub kicked: u64,
    pub first_level: Vec<(f32, u8)>,
}

pub fn summarise(bots: &[Bot], wall_secs: f64) -> BTreeMap<Profile, Sum> {
    let mut out: BTreeMap<Profile, Sum> = BTreeMap::new();
    for b in bots {
        let Some(p) = b.profile else { continue };
        let s = out.entry(p).or_default();
        let q = &b.qa;
        s.bots += 1;
        s.playing += (b.phase == Phase::Playing) as u64;
        s.secs += wall_secs;
        s.logins += q.logins;
        s.levels_gained += q.level_max.saturating_sub(q.level_first.max(1)) as u64;
        s.level_max = s.level_max.max(q.level_max);
        s.level_end.push(q.level_last);
        for (k, t) in &q.actions {
            let e = s.actions.entry(k).or_default();
            e.tried += t.tried;
            e.ok += t.ok;
            e.refused += t.refused;
            for (w, n) in &t.why {
                *e.why.entry(w.clone()).or_default() += n;
            }
        }
        let add = |a: &mut BTreeMap<String, u64>, b: &BTreeMap<String, u64>| b.iter().for_each(|(k, v)| *a.entry(k.clone()).or_default() += v);
        add(&mut s.deaths_at, &q.deaths_at);
        add(&mut s.deaths_by, &q.deaths_by);
        add(&mut s.gained, &q.gained);
        add(&mut s.spent, &q.spent);
        add(&mut s.gathered, &q.gathered);
        add(&mut s.entered, &q.dungeons_entered);
        add(&mut s.cleared, &q.dungeons_cleared);
        add(&mut s.unreachable, &q.unreachable);
        add(&mut s.notices, &q.notices);
        add(&mut s.barter_ends, &q.barter_ends);
        q.stations.iter().for_each(|(k, v)| *s.stations.entry(k).or_default() += v);
        q.hostile_sent.iter().for_each(|(k, v)| *s.hostile.entry(k).or_default() += v);
        q.closed_after.iter().for_each(|(k, v)| *s.closed_after.entry(k).or_default() += v);
        s.falls += q.falls_for_good;
        s.recover.extend(&q.death_to_play_s);
        s.bosses += q.bosses;
        s.barters_done += q.barters_done;
        s.gold_rise = s.gold_rise.max(q.gold_max_rise);
        s.gold_rises.extend(q.gold_rises.iter().map(|&(t, g)| ((t * 10.0).round() / 10.0, g)));
        s.pack_rise = s.pack_rise.max(q.pack_max_rise);
        s.max_speed = s.max_speed.max(q.max_speed);
        s.kicked += q.kicked;
        s.first_level.extend(q.levels.iter().copied());
    }
    out
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn jmap<K: std::fmt::Display>(m: &BTreeMap<K, u64>) -> String {
    format!("{{{}}}", m.iter().map(|(k, v)| format!("\"{}\":{v}", esc(&k.to_string()))).collect::<Vec<_>>().join(","))
}

fn top<K: std::fmt::Display>(m: &BTreeMap<K, u64>, n: usize) -> String {
    let mut v: Vec<_> = m.iter().collect();
    v.sort_by(|a, b| b.1.cmp(a.1));
    if v.is_empty() {
        return "none".into();
    }
    v.iter().take(n).map(|(k, n)| format!("{k} {n}")).collect::<Vec<_>>().join(", ")
}

/// The adversarial verdict: problems found (empty: pass).
pub fn adversarial_problems(sums: &BTreeMap<Profile, Sum>, server_down: u64, legit_speed: f64) -> Vec<String> {
    let mut bad = Vec::new();
    if server_down > 0 {
        bad.push(format!("the server stopped answering /status {server_down} times in a row at worst"));
    }
    if let Some(a) = sums.get(&Profile::Adversarial) {
        // Signing in pays the login calendar's day (its gold comes a few seconds after the
        // first snapshot): the most any other profile gained in its first 30 s is allowed.
        let login_pay = sums.iter().filter(|(p, _)| **p != Profile::Adversarial).flat_map(|(_, s)| s.gold_rises.iter()).filter(|r| r.0 <= 30.0).map(|r| r.1).max().unwrap_or(0);
        if a.gold_rise > login_pay {
            bad.push(format!("an adversarial client's gold rose by {} (the login calendar pays {login_pay})", a.gold_rise));
        }
        if a.pack_rise > 0 {
            bad.push(format!("an adversarial client's worn and carried items rose by {}", a.pack_rise));
        }
        if legit_speed > 0.0 && a.max_speed > legit_speed * 1.25 + 0.5 {
            bad.push(format!("an adversarial client moved {:.1} tiles/s, players at most {legit_speed:.1}", a.max_speed));
        }
    }
    // A legitimate request that the server never lets through for anyone is a refused path.
    for (p, s) in sums.iter().filter(|(p, _)| **p != Profile::Adversarial) {
        for k in ["enter realm", "enter hideout", "recall"] {
            if let Some(t) = s.actions.get(k) {
                if t.tried >= 3 && t.ok == 0 {
                    bad.push(format!("{}: every '{k}' failed ({} tried)", p.name(), t.tried));
                }
            }
        }
    }
    bad
}

pub fn write_report(path: &str, sums: &BTreeMap<Profile, Sum>, header: &str, problems: &[String], server_down: u64) {
    let mut json = format!("{{\"run\":\"{}\",\"serverDown\":{server_down},\"problems\":[{}],\"profiles\":{{", esc(header), problems.iter().map(|p| format!("\"{}\"", esc(p))).collect::<Vec<_>>().join(","));
    let mut md = format!("# QA agents run\n\n{header}\n\n");
    md += if problems.is_empty() { "**Verdict: PASS** (no adversarial problem, no refused core path).\n\n".to_string() } else { format!("**Verdict: FAIL**\n\n{}\n\n", problems.iter().map(|p| format!("- {p}")).collect::<Vec<_>>().join("\n")) }.as_str();
    md += "| Profile | Bots | Playing at end | Logins | Levels gained / bot-hour | Highest level | Deaths | Falls for good | Dungeons entered | Dungeons cleared | Items gained (gear) | Unreachable |\n|---|---|---|---|---|---|---|---|---|---|---|---|\n";
    for (i, (p, s)) in sums.iter().enumerate() {
        let hours = s.secs / 3600.0;
        let deaths: u64 = s.deaths_at.values().sum();
        let gear: u64 = s.gained.iter().filter(|(k, _)| k.starts_with("Weapon") || k.starts_with("Ability") || k.starts_with("Armour") || k.starts_with("Ring")).map(|(_, v)| v).sum();
        md += &format!(
            "| {} | {} | {} | {} | {:.1} | {} | {deaths} | {} | {} | {} | {gear} | {} |\n",
            p.name(),
            s.bots,
            s.playing,
            s.logins,
            s.levels_gained as f64 / hours.max(1e-9),
            s.level_max,
            s.falls,
            s.entered.values().sum::<u64>(),
            s.cleared.values().sum::<u64>(),
            s.unreachable.values().sum::<u64>()
        );
        let actions = s.actions.iter().map(|(k, t)| format!("\"{}\":{{\"tried\":{},\"ok\":{},\"refused\":{},\"why\":{}}}", esc(k), t.tried, t.ok, t.refused, jmap(&t.why))).collect::<Vec<_>>().join(",");
        let mut sorted_ends = s.level_end.clone();
        sorted_ends.sort_unstable();
        json += &format!(
            "{}\"{}\":{{\"bots\":{},\"playing\":{},\"botSeconds\":{:.0},\"logins\":{},\"levelsGained\":{},\"levelMax\":{},\"levelEnd\":{:?},\"actions\":{{{actions}}},\"deathsAt\":{},\"deathsBy\":{},\"fallsForGood\":{},\"deathToPlayS\":{:?},\"gained\":{},\"spent\":{},\"gathered\":{},\"stations\":{},\"dungeonsEntered\":{},\"dungeonsCleared\":{},\"bosses\":{},\"unreachable\":{},\"notices\":{},\"barters\":{},\"barterEnds\":{},\"hostile\":{},\"closedAfter\":{},\"goldRise\":{},\"goldRises\":{:?},\"packRise\":{},\"maxSpeed\":{:.2},\"kicked\":{}}}",
            if i > 0 { "," } else { "" },
            p.name(),
            s.bots,
            s.playing,
            s.secs,
            s.logins,
            s.levels_gained,
            s.level_max,
            sorted_ends,
            jmap(&s.deaths_at),
            jmap(&s.deaths_by),
            s.falls,
            s.recover.iter().map(|v| (v * 10.0).round() / 10.0).collect::<Vec<_>>(),
            jmap(&s.gained),
            jmap(&s.spent),
            jmap(&s.gathered),
            jmap(&s.stations),
            jmap(&s.entered),
            jmap(&s.cleared),
            s.bosses,
            jmap(&s.unreachable),
            jmap(&s.notices),
            s.barters_done,
            jmap(&s.barter_ends),
            jmap(&s.hostile),
            jmap(&s.closed_after),
            s.gold_rise,
            s.gold_rises.iter().map(|&(t, g)| [t as f64, g as f64]).collect::<Vec<_>>(),
            s.pack_rise,
            s.max_speed,
            s.kicked
        );
    }
    json += "}}\n";
    md += "\n## Requests by kind (tried / went through / refused: reasons)\n\n| Profile | Request | Tried | OK | Refused | Reasons |\n|---|---|---|---|---|---|\n";
    for (p, s) in sums {
        for (k, t) in &s.actions {
            md += &format!("| {} | {k} | {} | {} | {} | {} |\n", p.name(), t.tried, t.ok, t.refused, top(&t.why, 4));
        }
    }
    md += "\n## Per profile\n\n";
    for (p, s) in sums {
        let mut rec = s.recover.clone();
        rec.sort_by(|a, b| a.total_cmp(b));
        let med = rec.get(rec.len() / 2).copied().unwrap_or(f32::NAN);
        md += &format!(
            "### {}\n\n- Deaths by place: {}\n- Deaths by nearest enemy: {}\n- Death to playing again: n {}, median {med:.0} s\n- Gained: {}\n- Spent: {}\n- Gathered: {}\n- Stations used: {}\n- Dungeons entered: {}; cleared (record): {}; bosses slain (record): {}\n- Unreachable or timed out: {}\n- Player trades done: {} (ends: {})\n- Notices: {}\n",
            p.name(),
            top(&s.deaths_at, 6),
            top(&s.deaths_by, 6),
            rec.len(),
            top(&s.gained, 12),
            top(&s.spent, 8),
            top(&s.gathered, 8),
            top(&s.stations, 10),
            top(&s.entered, 6),
            top(&s.cleared, 6),
            s.bosses,
            top(&s.unreachable, 8),
            s.barters_done,
            top(&s.barter_ends, 4),
            top(&s.notices, 6)
        );
        if *p == Profile::Adversarial {
            md += &format!("- Connection closed by the server right after: {}\n", top(&s.closed_after, 12));
            md += &format!("- Hostile messages sent: {}\n- Gold rise {}, item rise {}, fastest {:.1} tiles/s, refused or kicked in play {}\n", top(&s.hostile, 30), s.gold_rise, s.pack_rise, s.max_speed, s.kicked);
        } else {
            md += &format!("- Fastest walk seen: {:.1} tiles/s\n", s.max_speed);
        }
        md += "\n";
    }
    let _ = std::fs::write(format!("{path}.json"), json);
    let _ = std::fs::write(format!("{path}.md"), md);
}
