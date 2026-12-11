//! The kernel thread: the only writer of world state.
//!
//! Each tick it drains what the network workers queued (logins, logouts, inputs), steps the
//! world, lets resident brains think, applies the seat rule, builds the replication frame and
//! publishes it. It never touches a socket and never waits for one.

use crate::frame::{TickFrame, Tracker, VOLLEY_TICKS};
use crate::characters::Owners;
use crate::persist;
use lw_protocol::auth::*;
use lw_kernel::config::*;
use lw_kernel::fx::FX_SHIFT;
use lw_kernel::harness::Harness;
use lw_kernel::rng::mix;
use lw_kernel::class::CLASS_COUNT;
use lw_kernel::terrain::walk_step;
use lw_kernel::world::{Command, Input, Kind, Volley, V_EVENT};
use lw_protocol::*;
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub enum Cmd {
    /// A signed-in player asks for their characters on this world.
    Roster { account: String, display: String, worker: usize, conn: u64 },
    /// Enter the world as a character of `account` (creating it first, by `mode`).
    Join { account: String, name: String, class: u8, mode: u8, worker: usize, conn: u64 },
    Delete { account: String, name: String, class: u8, worker: usize, conn: u64 },
    Leave { ch: u32 },
    /// Every input a network worker read in one pass over its sockets: one channel send
    /// for the lot instead of one each.
    Inputs(Vec<(u32, InputMsg)>),
    Action { ch: u32, kind: u8, item: u8, qty: u16 },
    /// A bank, shop or Market request.
    Trade { ch: u32, req: TradeReq },
    /// A line of chat, already cleaned and rate-limited by the network worker.
    Chat { ch: u32, text: String },
}

pub enum Reply {
    Joined { conn: u64, ch: u32, welcome: Vec<u8> },
    Refused { conn: u64, reason: u8 },
    /// `S_ACCOUNT`: signed in (with the account's key), or an answer about characters.
    Account { conn: u64, account: Option<String>, payload: Vec<u8> },
}

#[derive(Default)]
pub struct NetStats {
    pub conns: AtomicI64,
    pub bytes_out: AtomicU64,
    pub bytes_in: AtomicU64,
    pub snaps: AtomicU64,
    pub skipped: AtomicU64,
    pub kicked: AtomicU64,
    pub trimmed: AtomicU64,
}

pub struct Shared {
    pub frame: Mutex<Arc<TickFrame>>,
    pub fresh: Condvar,
    pub status: Mutex<String>,
    pub net: NetStats,
    pub chat: Mutex<ChatLog>,
}

/// The world's recent chat, numbered, ready to send. Network workers send each connection
/// the lines it has not had yet, so none are lost between ticks.
#[derive(Default)]
pub struct ChatLog {
    /// The number of the newest line (0: none yet).
    pub seq: u64,
    /// Each line, and the one character it is for (whispers, friends lists), if not everyone.
    pub lines: std::collections::VecDeque<(u64, Option<u32>, Arc<Vec<u8>>)>,
}

impl ChatLog {
    /// Lines kept for players who join later or whose worker fell behind.
    pub const KEEP: usize = 64;

    pub fn push(&mut self, msg: Vec<u8>) {
        self.push_to(None, msg);
    }

    pub fn push_to(&mut self, to: Option<u32>, msg: Vec<u8>) {
        self.seq += 1;
        self.lines.push_back((self.seq, to, Arc::new(msg)));
        while self.lines.len() > Self::KEEP {
            self.lines.pop_front();
        }
    }
}

pub struct Config {
    pub world: WorldConfig,
    pub content: Arc<lw_kernel::content::Content>,
    pub mature: bool,
    /// `--free-gold`: the Shop's gold packs are granted for nothing (there is no payment
    /// backend yet). Off by default, so a public server's economy cannot be flooded by a
    /// client that just asks for gold.
    pub free_gold: bool,
    pub data: std::path::PathBuf,
    /// The world list players are shown, and which entry this server is.
    pub worlds: Vec<WorldEntry>,
    pub here: u8,
    /// The accounts folder every world on this machine shares (friends, who is on where).
    pub accounts_dir: std::path::PathBuf,
}

/// A player's inputs waiting their turn. The server applies one a tick, in order, so every
/// input moves the character exactly once and the client can replay them and agree.
#[derive(Default)]
struct Pilot {
    queue: VecDeque<InputMsg>,
    /// What the character is doing when no input has arrived for a tick: aiming and firing
    /// carry on, walking does not (the late input will walk when it lands).
    held: Input,
    /// Smallest queue depth seen this second. Two or more means lag has piled inputs up.
    low: usize,
    /// Steps the clock owes this player, in ticks: it grows with real time (a hair faster,
    /// for clock drift) and every applied input spends one. A catch-up step needs a whole one
    /// left over, so lag can be shed but a client that sends inputs faster than real time
    /// (a speed hack) never walks faster than everyone else. Two numbers, no extra work.
    credit: f32,
}

/// How much faster than the server's clock a client may run before its extra inputs are
/// dropped instead of walked: 1%, far above any real clock's drift.
const CLOCK_SLACK: f32 = 1.01;

/// More waiting inputs than this and the oldest are dropped: the player has lagged badly,
/// and replaying a quarter-second of stale movement would be worse than a correction.
const QUEUE_MAX: usize = 6;

/// Logins are refused once the tick uses this share of its budget, so players already
/// online never feel the newcomers.
const LOGIN_LOAD_PCT: f64 = 90.0;

/// How often a player may teleport to a friend.
const TP_COOLDOWN: Duration = Duration::from_secs(10);
/// A tick that takes longer than this, or starts this long after the last one, is logged.
const SLOW_TICK_MS: f64 = 100.0;
const SLOW_GAP_MS: f64 = 250.0;
/// At most this many slow-tick lines a run, so a server that is just overloaded does not fill the disk.
const SLOW_LOG_MAX: u32 = 500;

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        0.0
    } else {
        sorted[((sorted.len() - 1) as f64 * p).round() as usize]
    }
}

pub fn run(cfg: Config, rx: Receiver<Cmd>, replies: Vec<Sender<Reply>>, shared: Arc<Shared>) {
    let mut h = Harness::new(cfg.world, cfg.content.clone(), 0);
    // A testing aid: drop everyone who enters the realm at one spot, to look at it.
    // Another: `LOTL_CLOSE_REALM=N` closes the realm N seconds after the server starts.
    let close_at = std::env::var("LOTL_CLOSE_REALM").ok().and_then(|v| v.trim().parse::<u32>().ok()).map(|s| s * TICK_HZ);
    h.world.landing_at = std::env::var("LOTL_LANDING").ok().and_then(|v| {
        let (x, y) = v.split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    });
    if cfg.mature {
        h.mature();
    }
    let mut accounts: HashMap<String, u32> = HashMap::new();
    let mut acks: Vec<(u16, u8)> = vec![(0, 0); h.world.chars.len()];
    let mut pilots: HashMap<u32, Pilot> = HashMap::new();

    // Visitors saved by an earlier run come back as they were.
    let save_path = cfg.data.join("accounts.tsv");
    // Fields of a saved character that this version does not know, kept to be written back.
    let mut extras: HashMap<u32, String> = HashMap::new();
    let mut social = crate::social::Social::new(cfg.accounts_dir.clone(), &cfg.worlds.get(cfg.here as usize).map_or_else(|| "World".to_string(), |w| w.name.clone()));
    let mut social_due = false;
    // When each character may next teleport to a friend.
    let mut tp_ready: HashMap<u32, Instant> = HashMap::new();
    let mut owners = Owners { worlds: cfg.worlds.clone(), here: cfg.here, graveyard: cfg.data.join("deleted.tsv"), ..Owners::default() };
    owners.load_daily(cfg.data.join("daily.tsv"));
    // Set when characters are made or deleted, so the change is on disk at once.
    let mut save_now = false;
    for s in persist::load(&save_path) {
        let ch = new_visitor(&mut h, &mut accounts, &mut acks, &s.name, s.class);
        owners.of.insert(ch, s.account.clone());
        h.world.restore_character(ch, s.level, s.xp, s.gold, s.bank, s.inv, s.equip, s.pack, s.quick_slots());
        let mut s = s;
        if let Some(saved) = persist::take_field(&mut s.extra, "pets") {
            let (book, secs_left) = lw_kernel::pet::Book::load(&saved);
            h.world.restore_pets(ch, book, secs_left);
        }
        h.world.restore_trade(ch, &s.vault, &s.offers);
        if !s.extra.is_empty() {
            extras.insert(ch, s.extra);
        }
    }
    if !accounts.is_empty() {
        println!("  loaded {} saved characters from {}", accounts.len(), save_path.display());
    }
    let saver = persist::saver(save_path);
    let mut recent: [Vec<Volley>; VOLLEY_TICKS] = Default::default();
    let mut tracker = Tracker::default();

    let tick_len = Duration::from_nanos(1_000_000_000 / TICK_HZ as u64);
    let budget_ms = tick_len.as_secs_f64() * 1000.0;
    let mut next = Instant::now() + tick_len;
    // Rolling ten seconds of tick timings, in milliseconds.
    let mut window: Vec<[f64; 4]> = Vec::with_capacity(TICK_HZ as usize * 10);
    let (mut late, mut worst_p99, mut load_pct) = (0u64, 0.0f64, 0.0f64);
    let (mut last_out, mut last_in, mut last_snaps) = (0u64, 0u64, 0u64);
    // Slow ticks go to the console and data/slow.log, so a freeze on someone's machine says
    // where the time went: in our own work (a phase is big) or outside it (a long gap).
    let slow_log = cfg.data.join("slow.log");
    let mut prev_t0: Option<Instant> = None;
    let mut slow_logged = 0u32;

    loop {
        let t0 = Instant::now();
        let gap_ms = prev_t0.map_or(0.0, |p| (t0 - p).as_secs_f64() * 1000.0);
        prev_t0 = Some(t0);

        // 1. Everything the network queued since the last tick, in arrival order.
        while let Ok(cmd) = rx.try_recv() {
            match cmd {
                Cmd::Roster { account, display, worker, conn } => {
                    owners.display.insert(account.clone(), display);
                    let payload = owners.roster(&h, &accounts, &account, ACC_OK);
                    let _ = replies[worker].send(Reply::Account { conn, account: Some(account), payload });
                }
                Cmd::Join { account, name, class, mode, worker, conn } => {
                    let made = accounts.len();
                    let reply = join(&mut h, &mut accounts, &mut acks, &mut owners, &account, &name, class, mode, load_pct, conn);
                    save_now |= accounts.len() != made;
                    if let Reply::Joined { ch, .. } = reply {
                        pilots.insert(ch, Pilot::default());
                        social.joined(ch);
                        social_due = true;
                    }
                    let _ = replies[worker].send(reply);
                }
                Cmd::Delete { account, name, class, worker, conn } => {
                    let key = account_key(&name, class);
                    let code = match accounts.get(&key) {
                        Some(ch) if owners.of.get(ch) != Some(&account) => ACC_NO_CHAR,
                        None => ACC_NO_CHAR,
                        Some(&ch) if h.world.chars[ch as usize].online => ACC_ONLINE,
                        Some(&ch) => {
                            // The character's last state goes to deleted.tsv, then it is gone
                            // from the roster and the saves. Its seat in the world stays empty.
                            // The account's purse goes to another of its characters, if it has
                            // one. Otherwise its Market offers stop and what they hold is kept with it.
                            if let Some(&(heir, _)) = owners.mine(&accounts, &account).iter().find(|(o, _)| *o != ch) {
                                h.world.move_purse(ch, heir);
                            }
                            for slot in 0..lw_kernel::town::OFFER_SLOTS {
                                h.world.exchange.abort(ch, slot);
                            }
                            let c = &h.world.chars[ch as usize];
                            let offers = h.world.exchange.offers[ch as usize].iter().enumerate().filter(|(_, o)| o.code != 0).map(|(i, o)| (i, *o)).collect();
                            owners.bury(&persist::line(&persist::Saved { name: name.clone(), account: account.clone(), class: c.class, level: c.level, xp: c.xp, gold: c.gold, bank: c.bank, inv: c.inv, equip: c.equip, pack: c.pack, quick: c.quick.to_vec(), mana: 0, tinct: [0; 2], vault: h.world.vaults[ch as usize].to_vec(), offers, extra: extras.remove(&ch).unwrap_or_default() }));
                            accounts.remove(&key);
                            owners.of.remove(&ch);
                            save_now = true;
                            ACC_DELETED
                        }
                    };
                    let _ = replies[worker].send(Reply::Account { conn, account: None, payload: owners.roster(&h, &accounts, &account, code) });
                }
                Cmd::Leave { ch } => {
                    pilots.remove(&ch);
                    if h.world.chars[ch as usize].online {
                        h.seats.visitor_logout(&mut h.world, &mut h.director, ch);
                    }
                }
                Cmd::Action { ch, kind, item, qty } => act(&mut h, ch, kind, item, qty as u8),
                Cmd::Trade { ch, req } if req.op == TR_BUY_GOLD && !cfg.free_gold => {
                    let note = lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", "Gold purchases are not open yet.");
                    shared.chat.lock().unwrap().push_to(Some(ch), note);
                }
                Cmd::Trade { ch, req } => trade(&mut h, ch, req),
                Cmd::Chat { ch, text } => {
                    // Said under the character's name (its account's username), or a command:
                    // a whisper, or a change to the friends list.
                    use lw_protocol::chat::{command, encode_line, Command, KIND_NOTICE, KIND_WORLD, NOBODY};
                    let online = online_players(&h, &accounts, &owners);
                    if let Some(who) = online.iter().find(|o| o.ch == ch) {
                        let out = match command(&text) {
                            None => {
                                shared.chat.lock().unwrap().push(encode_line(KIND_WORLD, who.class, ch as u16, &who.name, &text));
                                Vec::new()
                            }
                            Some(Command::Whisper(name, said)) => social.whisper(who, name, said, &online),
                            Some(Command::Add(name)) => social.change(who, name, true, &online),
                            Some(Command::Remove(name)) => social.change(who, name, false, &online),
                            Some(Command::Teleport(name)) => {
                                // To a friend out in a realm of this world, once every TP_COOLDOWN.
                                let say = |t: String| vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &t))];
                                let here = online.iter().find(|o| o.account.eq_ignore_ascii_case(name) || o.name.eq_ignore_ascii_case(name));
                                let wait = tp_ready.get(&ch).map_or(0, |t: &Instant| t.saturating_duration_since(Instant::now()).as_secs());
                                match here {
                                    _ if !social.is_friend(&who.account, name) => say(format!("You can only teleport to friends. Add {name} first.")),
                                    _ if wait > 0 => say(format!("You can teleport again in {} s.", wait + 1)),
                                    Some(to) => match h.world.teleport_check(ch, to.ch) {
                                        Ok(_) => {
                                            h.world.command(ch, lw_kernel::world::Command::TeleportTo { target: to.ch });
                                            tp_ready.insert(ch, Instant::now() + TP_COOLDOWN);
                                            say(format!("Teleporting to {}.", to.name))
                                        }
                                        Err(why) => say(format!("Can't teleport to {}: {why}", to.name)),
                                    },
                                    None => match social.world_of(name) {
                                        Some(world) => say(format!("{name} is on {world}. Use Hop to in your friends list.")),
                                        None => say(format!("{name} is not online.")),
                                    },
                                }
                            }
                            Some(Command::Unknown) => vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", "Commands: /w name message, /add name, /del name, /tp friend."))],
                        };
                        let mut log = shared.chat.lock().unwrap();
                        for (to, msg) in out {
                            log.push_to(Some(to), msg);
                        }
                    }
                }
                Cmd::Inputs(batch) => {
                    for (ch, msg) in batch {
                        if let Some(p) = pilots.get_mut(&ch) {
                            p.queue.push_back(msg);
                            if p.queue.len() > QUEUE_MAX {
                                p.queue.pop_front();
                            }
                        }
                    }
                }
            }
        }

        // One input per player per tick. With none waiting the character stands for a tick
        // and the input walks when it arrives, so the path is the same, only later. Once a
        // second, a queue that never emptied gives up one input early to shed built-up lag.
        // Real time since the last tick, in ticks (a late tick owes everyone more than one).
        let tick = h.world.tick;
        let owed = (gap_ms as f32 * TICK_HZ as f32 / 1000.0).clamp(1.0, QUEUE_MAX as f32) * CLOCK_SLACK;
        for (&ch, p) in pilots.iter_mut() {
            p.low = p.low.min(p.queue.len());
            p.credit = (p.credit + owed).min(QUEUE_MAX as f32);
            let mut take = 1;
            if tick % TICK_HZ == ch % TICK_HZ {
                if p.low >= 2 && p.credit >= 2.0 {
                    take = 2;
                }
                p.low = usize::MAX;
            }
            let mut applied = false;
            for k in 0..take {
                let Some(msg) = p.queue.pop_front() else { break };
                let input = Input {
                    mv: (msg.flags & IN_MOVE != 0).then_some(msg.mv),
                    aim: msg.aim,
                    fire: msg.flags & IN_FIRE != 0,
                    ability: msg.flags & IN_ABILITY != 0,
                    reach: msg.reach,
                };
                // The four quick-slot keys: drink whatever each slot holds.
                for (q, bit) in [IN_POTION, IN_MANA, IN_FURY, IN_WARD].into_iter().enumerate() {
                    if msg.flags & bit != 0 {
                        h.world.command(ch, Command::UseQuick(q as u8));
                    }
                }
                let (c, map) = (&mut h.world.chars[ch as usize], &h.world.terrain);
                if k + 1 < take && !p.queue.is_empty() && c.alive() {
                    // The extra input of a catch-up tick walks here; the tick walks the next.
                    c.pos = walk_step(c.pos, input.mv, c.speed(), map);
                }
                h.world.set_input(ch, input);
                p.held = Input { mv: None, ability: false, ..input };
                acks[ch as usize].0 = msg.seq;
                applied = true;
                p.credit -= 1.0;
            }
            if !applied {
                h.world.set_input(ch, p.held);
            }
            acks[ch as usize].1 = p.queue.len() as u8;
        }

        // 2. The world, then the residents, then the seat rule.
        let t1 = Instant::now();
        if close_at == Some(h.world.tick) {
            for k in (0..lw_kernel::terrain::REALMS).filter(|&k| h.world.realm_up[k]) {
                h.world.closing_at[k] = h.world.tick + 2;
            }
        }
        h.world.step();
        let t2 = Instant::now();
        h.director.run(&mut h.world);
        h.seats.update(&mut h.world, &mut h.director);
        let t3 = Instant::now();

        // 3. One frame for everyone, published to the network workers.
        let slot = h.world.tick as usize % VOLLEY_TICKS;
        recent[slot].clear();
        // Only what a client cannot work out for itself is an event: monsters' volleys and
        // abilities. A character's ordinary attacks ride on its record's attack counter.
        recent[slot].extend(h.world.new_volleys.iter().filter(|v| v.hostile || v.flags & V_EVENT != 0));
        let frame: Arc<TickFrame> = Arc::new(tracker.build(&h.world, &acks, &recent));
        *shared.frame.lock().unwrap() = frame;
        shared.fresh.notify_all();
        let t4 = Instant::now();

        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
        if window.len() == window.capacity() {
            window.remove(0);
        }
        window.push([ms(t0, t4), ms(t1, t2), ms(t2, t3), ms(t3, t4)]);

        // 4. Once a second: the status document.
        if h.world.tick % TICK_HZ == 0 {
            let mut totals: Vec<f64> = window.iter().map(|w| w[0]).collect();
            totals.sort_by(|a, b| a.total_cmp(b));
            let n = window.len() as f64;
            let mean = |i: usize| window.iter().map(|w| w[i]).sum::<f64>() / n;
            let p99 = percentile(&totals, 0.99);
            worst_p99 = worst_p99.max(p99);
            load_pct = p99 / budget_ms * 100.0;
            let (out, inn, snaps) =
                (shared.net.bytes_out.load(Relaxed), shared.net.bytes_in.load(Relaxed), shared.net.snaps.load(Relaxed));
            let awake = h.world.chars.iter().filter(|c| c.kind == Kind::Resident && c.online).count();
            let status = format!(
                concat!(
                    "{{\"tick\":{},\"seats\":{},\"visitors\":{},\"visitorCap\":{},\"residentsAwake\":{},\"resting\":{},\"winding\":{},",
                    "\"tickMs\":{{\"mean\":{:.3},\"p50\":{:.3},\"p99\":{:.3},\"max\":{:.3},\"worstP99\":{:.3}}},",
                    "\"phaseMs\":{{\"sim\":{:.3},\"brains\":{:.3},\"frame\":{:.3}}},",
                    "\"budgetMs\":{:.2},\"loadPct\":{:.1},\"lateTicks\":{},",
                    "\"world\":{{\"monsters\":{},\"engaged\":{},\"bullets\":{},\"volleys\":{}}},",
                    "\"net\":{{\"conns\":{},\"outKBps\":{:.1},\"inKBps\":{:.1},\"snapsPerSec\":{},\"skipped\":{},\"kicked\":{},\"trimmed\":{}}}}}"
                ),
                h.world.tick,
                h.seats.cap,
                h.seats.visitors_online,
                h.seats.visitor_cap,
                awake,
                h.seats.resting(),
                h.seats.winding(),
                mean(0),
                percentile(&totals, 0.5),
                p99,
                totals.last().copied().unwrap_or(0.0),
                worst_p99,
                mean(1),
                mean(2),
                mean(3),
                budget_ms,
                load_pct,
                late,
                h.world.monsters.len(),
                h.world.stats.engaged,
                h.world.stats.bullets,
                h.world.stats.volleys,
                shared.net.conns.load(Relaxed),
                (out - last_out) as f64 / 1024.0,
                (inn - last_in) as f64 / 1024.0,
                snaps - last_snaps,
                shared.net.skipped.load(Relaxed),
                shared.net.kicked.load(Relaxed),
                shared.net.trimmed.load(Relaxed),
            );
            (last_out, last_in, last_snaps) = (out, inn, snaps);
            *shared.status.lock().unwrap() = status;
        }

        // Friends: every few seconds, who is on where; whispers from other worlds twice a second.
        let full = h.world.tick % (TICK_HZ * 3) == 0 || std::mem::take(&mut social_due);
        let half = h.world.tick % (TICK_HZ / 2) == 0;
        if full || half {
            let online = online_players(&h, &accounts, &owners);
            let mut out = if half { social.mail(&online) } else { Vec::new() };
            if full {
                out.extend(social.refresh(&online));
            }
            if !out.is_empty() {
                let mut log = shared.chat.lock().unwrap();
                for (to, msg) in out {
                    log.push_to(Some(to), msg);
                }
            }
        }

        let t5 = Instant::now();

        // Every 20 seconds, hand the saver thread a snapshot of every account. No disk here.
        if (h.world.tick % (TICK_HZ * 20) == 0 && !accounts.is_empty()) || std::mem::take(&mut save_now) {
            let mut rows: Vec<(u32, &str)> = accounts.iter().map(|(key, &ch)| (ch, crate::characters::name_of(key))).collect();
            rows.sort_unstable();
            let mut text = persist::header();
            for (ch, name) in rows {
                let c = &h.world.chars[ch as usize];
                // Goods and gold held in open market orders still belong to the player: the
                // world starts fresh next run, so they are saved as if the orders were cancelled.
                let (mut bank, mut inv) = (c.bank, c.inv);
                for (item, book) in h.world.market.books.iter().enumerate() {
                    bank += book.bids.iter().filter(|o| o.who == ch).map(|o| o.price * o.qty as i64).sum::<i64>();
                    inv[item] += book.asks.iter().filter(|o| o.who == ch).map(|o| o.qty).sum::<u32>();
                }
                text += &persist::line(&persist::Saved { name: name.to_string(), account: owners.of.get(&ch).cloned().unwrap_or_default(), class: c.class, level: c.level, xp: c.xp, gold: c.gold, bank, inv, equip: c.equip, pack: c.pack, quick: c.quick.to_vec(), mana: 0, tinct: [0; 2], vault: h.world.vaults[ch as usize].to_vec(), offers: h.world.exchange.offers[ch as usize].iter().enumerate().filter(|(_, o)| o.code != 0).map(|(i, o)| (i, *o)).collect(), extra: extras.get(&ch).cloned().unwrap_or_default() + &pets_field(&h.world, ch) });
            }
            let _ = saver.send(text);
        }
        let t6 = Instant::now();
        let total = ms(t0, t6);
        if (total > SLOW_TICK_MS || gap_ms > SLOW_GAP_MS) && slow_logged < SLOW_LOG_MAX {
            slow_logged += 1;
            let line = format!(
                "slow tick {}: {:.0} ms of work (input {:.0}, sim {:.0}, brains {:.0}, frame {:.0}, status+friends {:.0}, save {:.0}), {:.0} ms since the last tick began, {} players, {} monsters",
                h.world.tick, total, ms(t0, t1), ms(t1, t2), ms(t2, t3), ms(t3, t4), ms(t4, t5), ms(t5, t6), gap_ms, accounts.len(), h.world.monsters.len()
            );
            println!("  {line}");
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&slow_log) {
                let _ = writeln!(f, "{line}");
            }
        }

        // 5. Sleep until the next tick. An overrun slides the schedule instead of catching up,
        //    and there is always a gap, so sockets and logins get time even under overload.
        let now = Instant::now();
        if now + tick_len / 10 <= next {
            std::thread::sleep(next - now);
            next += tick_len;
        } else {
            late += 1;
            std::thread::sleep(tick_len / 10);
            next = Instant::now() + tick_len;
        }
    }
}

/// A character's pets as a save field (`\tpets=...`), or nothing if it has never had any.
fn pets_field(world: &lw_kernel::world::World, ch: u32) -> String {
    world.pet_book(ch).filter(|b| !b.is_empty()).map_or(String::new(), |b| format!("\tpets={}", b.save(world.pet_hatch_secs(ch))))
}

/// A name and a class together are one character: the same name can play all four.
fn account_key(name: &str, class: u8) -> String {
    format!("{name}#{class}")
}

/// The real players on this world now, with their accounts and names.
fn online_players(h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners) -> Vec<crate::social::Online> {
    accounts
        .iter()
        .filter(|(_, &ch)| h.world.chars[ch as usize].online)
        .filter_map(|(key, &ch)| {
            let account = owners.of.get(&ch)?.clone();
            Some(crate::social::Online { name: crate::characters::name_of(key).to_string(), class: h.world.chars[ch as usize].class, ch, account })
        })
        .collect()
}

fn new_visitor(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, name: &str, class: u8) -> u32 {
    let key = account_key(name, class);
    let seed = key.bytes().fold(h.world.cfg.seed, |s, b| mix(s ^ b as u64));
    let ch = h.world.add_character(Kind::Visitor, seed, class);
    h.director.add(seed);
    h.director.manual[ch as usize] = true;
    acks.push((0, 0));
    accounts.insert(key, ch);
    ch
}

/// A visitor's request. Each becomes an ordinary kernel command, so the kernel's own checks
/// (in the lobby, may wear this, standing on the bag) apply exactly as they do to residents.
fn act(h: &mut Harness, ch: u32, kind: u8, a: u8, b: u8) {
    let c = &h.world.chars[ch as usize];
    if !c.online || c.kind != Kind::Visitor {
        return;
    }
    match kind {
        ACT_MOVE => h.world.command(ch, Command::MoveItem { from: a, to: b }),
        ACT_RECALL => h.world.command(ch, Command::Recall),
        ACT_ENTER => h.world.command(ch, Command::EnterRealm),
        ACT_USE => h.world.command(ch, Command::UseItem { slot: a }),
        ACT_FORGE => h.world.command(ch, Command::Forge { reroll: a != 0 }),
        ACT_PET => h.world.command(ch, Command::Pet { op: a, arg: b }),
        _ => {}
    }
}

/// A visitor's trade request, as a kernel command. The kernel checks where they stand and
/// what they hold.
fn trade(h: &mut Harness, ch: u32, r: TradeReq) {
    let c = &h.world.chars[ch as usize];
    if !c.online || c.kind != Kind::Visitor {
        return;
    }
    let cmd = match r.op {
        TR_VAULT => Command::Vault { slot: r.a, pack: r.b, into_bank: r.qty == 1 },
        TR_SHOP_BUY => Command::ShopBuy { line: r.a, qty: r.qty },
        TR_OFFER => Command::Offer { slot: r.a, code: r.code, buy: r.b == 1, qty: r.qty, price: r.price as i64 },
        TR_ABORT => Command::AbortOffer { slot: r.a },
        TR_COLLECT if r.a == 255 => {
            for slot in 0..lw_kernel::town::OFFER_SLOTS as u8 {
                h.world.command(ch, Command::Collect { slot });
            }
            return;
        }
        TR_COLLECT => Command::Collect { slot: r.a },
        TR_QUOTE => Command::Quote { code: r.code },
        TR_BUY_GOLD => Command::BuyGold { pack: r.a },
        TR_VAULT_SWAP => Command::VaultSwap { a: r.a, b: r.b },
        TR_VAULT_UPGRADE => Command::VaultUpgrade,
        TR_VAULT_SORT => Command::VaultSort,
        _ => return,
    };
    h.world.command(ch, cmd);
}

#[allow(clippy::too_many_arguments)]
fn join(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, owners: &mut Owners, account: &str, name: &str, class: u8, mode: u8, load_pct: f64, conn: u64) -> Reply {
    let refuse = |owners: &Owners, h: &Harness, accounts: &HashMap<String, u32>, code: u8| Reply::Account { conn, account: None, payload: owners.roster(h, accounts, account, code) };
    if class as usize >= CLASS_COUNT {
        return Reply::Refused { conn, reason: REFUSED_VERSION };
    }
    if load_pct > LOGIN_LOAD_PCT {
        return Reply::Refused { conn, reason: REFUSED_BUSY };
    }
    if !h.seats.has_room() {
        return Reply::Refused { conn, reason: REFUSED_FULL };
    }
    // A new character is named after the account: the username is the player's name, so an
    // account has at most one character of each class on a world. (Characters saved before
    // this keep their names.)
    let display = owners.display.get(account).cloned().unwrap_or_else(|| account.to_string());
    let name = if mode == PLAY_EXISTING { name.to_string() } else { owners.mine(accounts, account).into_iter().map(|(_, n)| n).find(|n| accounts.get(&account_key(n, class)).is_some()).unwrap_or(display) };
    let name = name.as_str();
    let ch = match (accounts.get(&account_key(name, class)).copied(), mode) {
        (Some(ch), PLAY_EXISTING | PLAY_ANY) if owners.of.get(&ch).is_some_and(|a| a == account) => ch,
        (Some(ch), PLAY_EXISTING) if owners.of.get(&ch).is_some_and(|a| a != account) => return refuse(owners, h, accounts, ACC_NO_CHAR),
        (Some(_), _) => return refuse(owners, h, accounts, ACC_CHAR_TAKEN),
        (None, PLAY_EXISTING) => return refuse(owners, h, accounts, ACC_NO_CHAR),
        (None, _) => {
            // A new character: a fair name, not someone else's, a free slot, a class in play.
            if !valid_name(name) {
                return refuse(owners, h, accounts, ACC_CHAR_BAD_NAME);
            }
            if owners.name_taken(accounts, account, name) {
                return refuse(owners, h, accounts, ACC_CHAR_TAKEN);
            }
            if owners.mine(accounts, account).len() >= SLOTS {
                return refuse(owners, h, accounts, ACC_SLOTS);
            }
            if !lw_kernel::class::playable(class) {
                return Reply::Refused { conn, reason: REFUSED_VERSION };
            }
            let first = owners.mine(accounts, account).is_empty();
            let ch = new_visitor(h, accounts, acks, name, class);
            owners.of.insert(ch, account.to_string());
            // Starting gold is the account's, once: a second character does not bring more.
            if !first {
                h.world.forfeit_start_gold(ch);
            }
            ch
        }
    };
    let class = h.world.chars[ch as usize].class;
    acks[ch as usize] = (0, 0);
    if h.world.chars[ch as usize].online {
        return Reply::Refused { conn, reason: REFUSED_ONLINE };
    }
    // Gold, bank chests and Market offers are the account's: they go with whoever plays.
    for (other, _) in owners.mine(accounts, account) {
        if !h.world.chars[other as usize].online {
            h.world.move_purse(other, ch);
        }
    }
    h.seats.visitor_login(&mut h.world, &mut h.director, ch);
    // A testing aid: `LOTL_KEY=<dungeon id>` puts a key to that dungeon in the pack on login,
    // to look inside it (`livingworld --headless --dungeon`).
    if let Some(d) = std::env::var("LOTL_KEY").ok().and_then(|id| h.world.content.dungeons.iter().position(|d| d.id == id.trim())) {
        let c = &mut h.world.chars[ch as usize];
        let is_key = |g: lw_kernel::item::Gear| lw_kernel::item::item(g).is_some_and(|i| i.slot == lw_kernel::item::KEY);
        if let Some(free) = c.pack.iter().position(|&g| is_key(g)).or_else(|| c.pack.iter().position(|&g| g == 0)) {
            c.pack[free] = lw_kernel::item::key(d as u8);
        }
    }
    // Logging in pays the account its daily gold, once per calendar day (UTC) on this world.
    let today = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() / 86_400);
    if owners.claim_daily(account, today) {
        h.world.grant_daily(ch);
    }

    // The static map goes out once, at login. Nothing static is ever in a snapshot.
    // The seed, not the map: the client generates the same realm with the same code.
    let w = &h.world;
    let tile = |v: i32| ((v >> FX_SHIFT) as u16).to_le_bytes();
    let mut b = Vec::with_capacity(WELCOME_HEAD + w.camps.len() * CAMP_BYTES);
    b.extend_from_slice(&[S_WELCOME, PROTOCOL]);
    b.extend_from_slice(&(ch as u16).to_le_bytes());
    b.push(TICK_HZ as u8);
    b.extend_from_slice(&(w.cfg.side_tiles as u16).to_le_bytes());
    b.extend_from_slice(&(h.seats.cap as u16).to_le_bytes());
    b.push(class);
    b.extend_from_slice(&w.cfg.seed.to_le_bytes());
    b.extend_from_slice(&(w.camps.len() as u16).to_le_bytes());
    // Which content pack this server runs: a client simulating from another must not play.
    b.extend_from_slice(&w.content.hash.to_le_bytes());
    debug_assert_eq!(b.len(), WELCOME_HEAD);
    for c in &w.camps {
        b.extend_from_slice(&tile(c.pos.x));
        b.extend_from_slice(&tile(c.pos.y));
        b.push(if c.boss { LAIR_MARK } else { c.tier });
    }
    Reply::Joined { conn, ch, welcome: b }
}
