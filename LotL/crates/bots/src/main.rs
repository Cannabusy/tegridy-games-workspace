//! Load test: a swarm of bot players that are real clients speaking the real protocol.
//!
//!   bots [--count 200] [--host 127.0.0.1:7777] [--seconds 60] [--ramp 50] [--threads 2] [--pack]
//!        [--json FILE] [--rtt MS] [--jitter MS] [--loss PCT] [--drops PER_HOUR]
//!
//! A bad network, made inside the tool (S51, 2026-12-15): `--rtt` adds a round trip (half
//! each way), `--jitter` up to that much more per message each way, `--loss` the share of
//! 1,460-byte segments lost (over TCP a loss is a retransmission: that segment and everything
//! behind it waits max(200 ms, rtt + 4 x jitter) more), `--drops` how often a bot's connection
//! is cut without a goodbye (it reconnects 2 s later). With any of them, the tool also
//! measures what a player would feel: input to the server's acknowledgement (what the client
//! replays to reconcile), ability to mana spent, pack move to the new inventory, portal to
//! being inside, and a cut connection to playing again.
//!
//! Each bot logs in, walks to a low-tier camp, fights what it finds (abilities too) and drinks
//! potions when hurt, sending input every tick. Besides fighting (performance pass,
//! 2026-12-15): every bot rearranges its pack now and then and goes back to the lobby every
//! few minutes (out and in again); one in ten stays in the lobby trading (market quotes, buy
//! offers placed and aborted, shop purchases); two in ten go through dungeon portals they come
//! across and fight inside before recalling. Deaths happen as they happen. The tool reports what the bots saw (snapshot rate,
//! gaps, bytes) next to what the server measured (tick time, load), then gives a verdict
//! against the budgets below. Exit code 1 means a budget was missed.
//!
//! Run it on a second machine for numbers you can trust: on one machine the bots compete with
//! the server for CPU.

mod profiles;

use lw_protocol::ws::{self, Parsed};
use lw_protocol::*;
use lw_protocol::auth;
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Budgets for the verdict (Austin, 2026-12-14: 1,000 players a world at 30 Hz with the tick
/// averaging at most 20 ms, P95 at most 25 ms and P99 at most 30 ms).
const TICK_MEAN_MS: f64 = 20.0;
const TICK_P95_MS: f64 = 25.0;
const TICK_P99_MS: f64 = 30.0;
const GAP_P99_MS: f64 = 150.0;

#[derive(PartialEq, Clone, Copy)]
enum Role {
    Fighter,
    Trader,
    Delver,
}

/// Counted actions, by kind.
const A_ABILITY: usize = 0;
const A_SWAP: usize = 1;
const A_RECALL: usize = 2;
const A_DUNGEON: usize = 3;
const A_TRADE: usize = 4;
const A_NAMES: [&str; 5] = ["abilities", "pack moves", "recalls", "dungeon entries", "trade requests"];

const UNITS: f64 = 4096.0; // kernel units per tile

/// The bad network a bot sees (`--rtt`, `--jitter`, `--loss`, `--drops`).
#[derive(Clone, Copy, Default)]
struct Link {
    rtt_ms: u64,
    jitter_ms: u64,
    /// Lost segments per million.
    loss_ppm: u64,
    /// Connection cuts per bot per hour.
    drops_per_hour: u64,
}

impl Link {
    fn on(&self) -> bool {
        self.rtt_ms + self.jitter_ms + self.loss_ppm + self.drops_per_hour > 0
    }

    /// When `len` bytes sent now arrive at the other end, behind `after` (TCP keeps order).
    fn arrive(&self, rng: &mut u64, now: Instant, len: usize, after: Option<Instant>) -> Instant {
        let mut ms = self.rtt_ms as f64 / 2.0;
        if self.jitter_ms > 0 {
            ms += (rand(rng) % (self.jitter_ms * 1000)) as f64 / 1000.0;
        }
        let segments = len.div_ceil(1460).max(1);
        for _ in 0..segments {
            if self.loss_ppm > 0 && rand(rng) % 1_000_000 < self.loss_ppm {
                ms += (self.rtt_ms + 4 * self.jitter_ms).max(200) as f64;
                break;
            }
        }
        let at = now + Duration::from_micros((ms * 1000.0) as u64);
        after.map_or(at, |a| at.max(a))
    }
}

/// What a player feels on a bad network, in ms, by kind.
const F_ACK: usize = 0;
const F_ABILITY: usize = 1;
const F_INV: usize = 2;
const F_PORTAL: usize = 3;
const F_RECONNECT: usize = 4;
const F_REPLAY: usize = 5;
const F_NAMES: [&str; 6] = ["input to acknowledgement", "ability to mana spent", "pack move to new inventory", "portal to inside", "cut to playing again", "inputs replayed at each acknowledgement"];

#[derive(PartialEq)]
enum Phase {
    Waiting,
    Handshake,
    Joining,
    Playing,
    Refused,
    Dropped,
}

struct Bot {
    n: usize,
    /// Why the server turned this bot away: `REFUSED_*`, or 100 + an `ACC_*` account code.
    refused_why: u8,
    sock: Option<TcpStream>,
    inb: Vec<u8>,
    out: Vec<u8>,
    phase: Phase,
    start_at: Instant,
    me: SelfState,
    camps: Vec<(f64, f64)>,
    camp: usize,
    nearest: Option<(f64, f64)>,
    known: HashMap<u16, (f64, f64)>,
    seq: u16,
    next_input: Instant,
    last_snap: Option<Instant>,
    strafe: bool,
    pack: bool,
    rng: u64,
    snaps: u64,
    bytes: u64,
    entities: u64,
    gaps_ms: Vec<u16>,
    role: Role,
    dead: bool,
    deaths: u64,
    acts: [u64; 5],
    portals: Vec<(f64, f64)>,
    next_chore: Instant,
    next_recall: Instant,
    delve_until: Option<Instant>,
    entering: Option<(f64, f64)>,
    /// What the shop sells (codes), for traders.
    shop: std::sync::Arc<Vec<u64>>,
    link: Link,
    /// Bytes on their way: to the server, from it (arrival time, bytes).
    wire_out: std::collections::VecDeque<(Instant, Vec<u8>)>,
    wire_in: std::collections::VecDeque<(Instant, Vec<u8>)>,
    /// Inputs sent and not yet acknowledged: (seq, when).
    unacked: std::collections::VecDeque<(u16, Instant)>,
    /// An ability sent (when, mana then), a pack move sent, a portal entered, a cut.
    ability_at: Option<(Instant, u16)>,
    inv_at: Option<Instant>,
    portal_at: Option<Instant>,
    cut_at: Option<Instant>,
    next_cut: Option<Instant>,
    felt: [Vec<f32>; 6],
    cuts: u64,
    /// Reconnects the server turned away (the old connection not yet gone).
    rejoin_refused: u64,
    soft_made: bool,
    /// QA profile (`--profile`), its record and plan, and what it needs to steer.
    profile: Option<profiles::Profile>,
    qa: Box<profiles::Qa>,
    all_camps: Vec<(f64, f64, u8)>,
    camp_cap: u8,
    known_kinds: HashMap<u16, u16>,
    last_out: (f64, f64),
}

fn rand(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

/// Fold a snapshot's records into the bot's picture of nearby monsters. Returns the record count.
fn for_each_entity_count(snap: &[u8], me: (i32, i32), known: &mut HashMap<u16, (f64, f64)>, kinds: &mut HashMap<u16, u16>) -> u64 {
    let mut n = 0;
    for_each_entity(snap, |e| {
        n += 1;
        if e.id & MONSTER_BIT != 0 {
            if e.hp31() == 0 {
                known.remove(&e.id);
            } else {
                kinds.insert(e.id, e.kind());
                known.insert(e.id, (near16(e.x, me.0) as f64 / 16.0, near16(e.y, me.1) as f64 / 16.0));
            }
        }
    });
    n
}

fn angle(dy: f64, dx: f64) -> u16 {
    ((dy.atan2(dx) / std::f64::consts::TAU).rem_euclid(1.0) * 65536.0) as u16
}

impl Bot {
    /// The account (and character) name: `bot7`, or `qa_mer7` for a profile bot.
    fn account(&self) -> String {
        match self.profile {
            Some(p) => format!("qa_{}{}", &p.name()[..3], self.n),
            None => format!("bot{}", self.n),
        }
    }

    fn step(&mut self, now: Instant, host: &str) {
        match self.phase {
            Phase::Waiting if now >= self.start_at => match TcpStream::connect(host) {
                Ok(sock) => {
                    let _ = sock.set_nodelay(true);
                    let _ = sock.set_nonblocking(true);
                    let req = format!(
                        "GET /ws HTTP/1.1\r\nHost: {host}\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n"
                    );
                    self.out.extend_from_slice(req.as_bytes());
                    self.sock = Some(sock);
                    self.phase = Phase::Handshake;
                }
                Err(_) => self.phase = Phase::Dropped,
            },
            // A profile bot whose connection was closed under it (kicked, or the server gave up
            // on it) counts it and signs in again, as a player would.
            Phase::Dropped if self.profile.is_some() => {
                self.qa_closed();
                self.cut(now);
                self.cuts -= 1;
                self.start_at = now + Duration::from_secs(3);
                return;
            }
            Phase::Waiting | Phase::Dropped => return,
            // Turned away on a reconnect (the server has not let go of the cut one yet): try
            // again shortly, as a player would.
            Phase::Refused if self.cut_at.is_some() && self.refused_why == 2 => {
                self.rejoin_refused += 1;
                self.sock = None;
                (self.phase, self.start_at) = (Phase::Waiting, now + Duration::from_secs(2));
                return;
            }
            // Turned away for load (the server's login gate) or after a kick: try again in 5 s.
            Phase::Refused if self.profile.is_some() && (self.qa.logins > 0 || self.refused_why == REFUSED_BUSY) && self.qa.kicked < 50 => {
                if self.refused_why == REFUSED_BUSY {
                    self.qa_busy();
                }
                self.sock = None;
                (self.phase, self.start_at) = (Phase::Waiting, now + Duration::from_secs(5));
                self.inb.clear();
                self.out.clear();
                return;
            }
            Phase::Refused => return,
            _ => {}
        }
        if self.phase == Phase::Playing && self.link.drops_per_hour > 0 {
            let next = *self.next_cut.get_or_insert_with(|| now + Duration::from_millis(rand(&mut self.rng) % (2 * 3_600_000 / self.link.drops_per_hour).max(1)));
            if now >= next {
                self.next_cut = Some(now + Duration::from_millis(rand(&mut self.rng) % (2 * 3_600_000 / self.link.drops_per_hour).max(1)));
                self.cut(now);
                return;
            }
        }
        self.read();
        self.wire(now);
        if self.phase == Phase::Handshake {
            if let Some(end) = self.inb.windows(4).position(|w| w == b"\r\n\r\n") {
                self.inb.drain(..end + 4);
                // Sign in (the account is made on first use), then play the bot's character.
                let mut login = Vec::new();
                let name = self.account();
                auth::encode_login(&mut login, auth::LOGIN_ANY, &name, &auth::login_key(&name, "bot-password"));
                self.send(&login);
                self.phase = Phase::Joining;
            }
        }
        if matches!(self.phase, Phase::Joining | Phase::Playing) {
            self.messages(now);
        }
        if self.phase == Phase::Playing && now >= self.next_input {
            // One input per simulation tick, like a real client. If the bot thread fell behind,
            // skip ahead instead of sending a burst.
            self.next_input += Duration::from_nanos(1_000_000_000 / 30);
            if self.next_input < now {
                self.next_input = now;
            }
            self.play();
        }
        self.wire(now);
        self.write();
    }

    /// Bots spread over every low-tier camp, or crowd the dozen nearest town with `--pack`.
    fn pick_camp(&mut self) -> usize {
        let pool = if self.pack { self.camps.len().min(12) } else { self.camps.len() };
        rand(&mut self.rng) as usize % pool.max(1)
    }

    fn send(&mut self, payload: &[u8]) {
        let mask = (rand(&mut self.rng) as u32).to_le_bytes();
        if !self.link.on() {
            ws::write_frame(&mut self.out, ws::OP_BINARY, payload, Some(mask));
            return;
        }
        let mut frame = Vec::new();
        ws::write_frame(&mut frame, ws::OP_BINARY, payload, Some(mask));
        let now = Instant::now();
        let at = self.link.arrive(&mut self.rng, now, frame.len(), self.wire_out.back().map(|w| w.0));
        self.wire_out.push_back((at, frame));
    }

    /// Bad network: hand over what has arrived, both ways.
    fn wire(&mut self, now: Instant) {
        while self.wire_out.front().is_some_and(|w| w.0 <= now) {
            let (_, b) = self.wire_out.pop_front().unwrap();
            self.out.extend_from_slice(&b);
        }
        while self.wire_in.front().is_some_and(|w| w.0 <= now) {
            let (_, b) = self.wire_in.pop_front().unwrap();
            self.inb.extend_from_slice(&b);
        }
    }

    fn feel(&mut self, kind: usize, since: Instant, now: Instant) {
        self.felt[kind].push((now - since).as_secs_f32() * 1000.0);
    }

    /// Cut the connection without a goodbye; reconnect in 2 s.
    fn cut(&mut self, now: Instant) {
        self.sock = None;
        self.inb.clear();
        self.out.clear();
        self.wire_in.clear();
        self.wire_out.clear();
        self.unacked.clear();
        (self.ability_at, self.inv_at, self.portal_at, self.entering) = (None, None, None, None);
        self.phase = Phase::Waiting;
        self.start_at = now + Duration::from_secs(2);
        self.cut_at = Some(now);
        self.cuts += 1;
        // The time away is counted as reconnecting, not as a gap between snapshots.
        self.last_snap = None;
    }

    fn read(&mut self) {
        let Some(sock) = self.sock.as_mut() else { return };
        let mut buf = [0u8; 8192];
        loop {
            match sock.read(&mut buf) {
                Ok(0) => {
                    self.phase = Phase::Dropped;
                    return;
                }
                Ok(n) => {
                    self.bytes += n as u64;
                    if self.link.on() {
                        let now = Instant::now();
                        let at = self.link.arrive(&mut self.rng, now, n, self.wire_in.back().map(|w| w.0));
                        self.wire_in.push_back((at, buf[..n].to_vec()));
                    } else {
                        self.inb.extend_from_slice(&buf[..n]);
                    }
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    self.phase = Phase::Dropped;
                    return;
                }
            }
        }
    }

    fn write(&mut self) {
        let Some(sock) = self.sock.as_mut() else { return };
        while !self.out.is_empty() {
            match sock.write(&self.out) {
                Ok(n) if n > 0 => {
                    self.out.drain(..n);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                _ => {
                    self.phase = Phase::Dropped;
                    return;
                }
            }
        }
    }

    fn messages(&mut self, now: Instant) {
        let mut pos = 0;
        while let Parsed::Frame { opcode, start, len, used, .. } = ws::parse(&self.inb[pos..], 1 << 20) {
            let b = &self.inb[pos + start..pos + start + len];
            pos += used;
            if opcode != ws::OP_BINARY || b.is_empty() {
                continue;
            }
            if self.profile.is_some() {
                let b = b.to_vec();
                self.qa_observe(&b, now);
            }
            let b = &self.inb[pos - used + start..pos - used + start + len];
            match b[0] {
                S_WELCOME if b.len() >= WELCOME_HEAD => {
                    let u16at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]) as f64;
                    // The portal lands in the middle of the realm.
                    let town = (u16at(5) / 2.0, u16at(5) / 2.0);
                    // Tier 1 camps only, nearest to the landing first: bots are new players.
                    let mut camps: Vec<(f64, f64, f64)> = b[(WELCOME_HEAD + WELCOME_SEEDS).min(b.len())..]
                        .chunks_exact(CAMP_BYTES)
                        .filter(|c| c[4] == 1)
                        .map(|c| {
                            let (x, y) = (u16::from_le_bytes([c[0], c[1]]) as f64, u16::from_le_bytes([c[2], c[3]]) as f64);
                            (x, y, (x - town.0).hypot(y - town.1))
                        })
                        .collect();
                    camps.sort_by(|a, b| a.2.total_cmp(&b.2));
                    self.camps = camps.into_iter().map(|c| (c.0, c.1)).collect();
                    self.camp = self.pick_camp();
                    self.phase = Phase::Playing;
                    if let Some(at) = self.cut_at.take() {
                        self.feel(F_RECONNECT, at, now);
                    }
                }
                S_PORTALS if b.len() >= 2 => {
                    let n = b[1] as usize;
                    let u32at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as f64 / 16.0;
                    self.portals = (0..n).filter(|k| 2 + k * PORTAL_BYTES + 8 <= b.len()).map(|k| (u32at(2 + k * PORTAL_BYTES), u32at(6 + k * PORTAL_BYTES))).collect();
                }
                S_REFUSED => (self.phase, self.refused_why) = (Phase::Refused, b.get(1).copied().unwrap_or(0)),
                auth::S_ACCOUNT if b.get(1) == Some(&auth::ACC_OK) => {
                    let mut play = Vec::new();
                    // Softcore profiles make a softcore character, then play it from then on.
                    let mode = if self.profile.is_some_and(|p| p.soft()) && self.qa.logins == 0 && !self.soft_made { auth::PLAY_NEW_SOFT } else { auth::PLAY_ANY };
                    auth::encode_play(&mut play, mode, [1u8, 3][self.n as usize % 2] /* Knight, Archer: the playable classes */, &self.account());
                    self.send(&play);
                }
                auth::S_ACCOUNT if b.get(1) == Some(&auth::ACC_CHAR_TAKEN) && self.profile.is_some() && !self.soft_made => {
                    // The softcore character exists already (an earlier run): play it.
                    self.soft_made = true;
                    let mut play = Vec::new();
                    auth::encode_play(&mut play, auth::PLAY_ANY, [1u8, 3][self.n as usize % 2], &self.account());
                    self.send(&play);
                }
                auth::S_ACCOUNT => (self.phase, self.refused_why) = (Phase::Refused, 100u8.saturating_add(b.get(1).copied().unwrap_or(0))),
                S_INV => {
                    // A move between two empty slots changes nothing and sends nothing: one
                    // not answered within 3 s is not counted.
                    if let Some(at) = self.inv_at.take().filter(|&at| now - at < Duration::from_secs(3)) {
                        self.feel(F_INV, at, now);
                    }
                }
                S_SNAP => {
                    let Some((_, me, _, _)) = read_snap_head(b) else { continue };
                    {
                        // The inputs up to `ack` are applied; the rest the client replays.
                        let ack = me.ack;
                        let mut hit = None;
                        while let Some(&(seq, at)) = self.unacked.front() {
                            if (ack.wrapping_sub(seq) as i16) < 0 {
                                break;
                            }
                            if seq == ack {
                                hit = Some(at);
                            }
                            self.unacked.pop_front();
                        }
                        if let Some(at) = hit {
                            self.felt[F_ACK].push((now - at).as_secs_f32() * 1000.0);
                            self.felt[F_REPLAY].push(self.unacked.len() as f32);
                        }
                        if let Some((at, mp)) = self.ability_at {
                            if me.mp < mp {
                                self.ability_at = None;
                                self.felt[F_ABILITY].push((now - at).as_secs_f32() * 1000.0);
                            } else if now - at > Duration::from_secs(3) {
                                self.ability_at = None;
                            }
                        }
                    }
                    self.me = me;
                    self.snaps += 1;
                    if let Some(last) = self.last_snap {
                        self.gaps_ms.push((now - last).as_millis().min(65535) as u16);
                    }
                    self.last_snap = Some(now);
                    // Remember the monsters in view (a snapshot only lists what changed), and aim
                    // at the nearest.
                    let known = &mut self.known;
                    self.entities += for_each_entity_count(b, (me.x, me.y), known, &mut self.known_kinds);
                    if self.known_kinds.len() > 4096 {
                        self.known_kinds.clear();
                    }
                    let (mx, my) = (me.x as f64 / UNITS, me.y as f64 / UNITS);
                    known.retain(|_, m| (m.0 - mx).hypot(m.1 - my) < 24.0);
                    self.nearest = known.values().copied().min_by(|a, b| (a.0 - mx).hypot(a.1 - my).total_cmp(&(b.0 - mx).hypot(b.1 - my)));
                }
                _ => {}
            }
        }
        self.inb.drain(..pos);
    }

    fn act(&mut self, kind: u8, a: u8, b: u8) {
        self.send(&[C_ACTION, kind, a, b, 0]);
    }

    fn trade(&mut self, op: u8, a: u8, b: u8, code: u64, qty: u32, price: u64) {
        let mut out = Vec::with_capacity(TRADE_BYTES);
        TradeReq { op, a, b, code, qty, price }.encode(&mut out);
        self.send(&out);
        self.acts[A_TRADE] += 1;
    }

    /// The other things players do besides fighting, on their own clocks.
    fn chores(&mut self, now: Instant) -> bool {
        let dead = self.me.flags & SELF_DEAD != 0;
        if dead && !self.dead {
            self.deaths += 1;
        }
        self.dead = dead;
        let safe = self.me.flags & SELF_SAFE != 0;
        let jitter = |rng: &mut u64, lo: u64, hi: u64| Duration::from_millis(lo + rand(rng) % (hi - lo));
        if now >= self.next_chore && !dead {
            self.next_chore = now + jitter(&mut self.rng, 20_000, 40_000);
            // Rearrange the pack: first two pack slots (worn slots come first).
            self.act(ACT_MOVE, 4, 5);
            self.acts[A_SWAP] += 1;
            self.inv_at = Some(now);
        }
        if self.role == Role::Trader {
            // Stays in the lobby: a market or shop request every couple of seconds.
            if safe && now >= self.next_recall && !self.shop.is_empty() {
                self.next_recall = now + jitter(&mut self.rng, 1_500, 3_000);
                let code = self.shop[rand(&mut self.rng) as usize % self.shop.len()];
                match self.acts[A_TRADE] % 4 {
                    0 => self.trade(TR_QUOTE, 0, 0, code, 0, 0),
                    1 => self.trade(TR_OFFER, 0, 1, code, 1, 1),
                    2 => self.trade(TR_ABORT, 0, 0, 0, 0, 0),
                    _ => self.trade(TR_SHOP_BUY, 0, 0, code, 1, 0),
                }
            }
            return true;
        }
        if now >= self.next_recall && !dead && !safe {
            self.next_recall = now + jitter(&mut self.rng, 240_000, 360_000);
            self.act(ACT_RECALL, 0, 0);
            self.acts[A_RECALL] += 1;
            self.delve_until = None;
        }
        if let Some(until) = self.delve_until {
            if now >= until && !dead && !safe {
                self.act(ACT_RECALL, 0, 0);
                self.acts[A_RECALL] += 1;
                self.delve_until = None;
            }
        }
        false
    }

    fn play(&mut self) {
        let now = Instant::now();
        let (x, y) = (self.me.x as f64 / UNITS, self.me.y as f64 / UNITS);
        // Through a portal: the character is somewhere else entirely.
        if let Some((px, py)) = self.entering {
            if (px - x).hypot(py - y) > 30.0 {
                self.entering = None;
                if let Some(at) = self.portal_at.take() {
                    self.feel(F_PORTAL, at, now);
                }
                self.acts[A_DUNGEON] += 1;
                self.delve_until = Some(now + Duration::from_secs(120));
            }
        }
        let lobby = self.profile.is_none() && self.chores(now);
        let mut msg = InputMsg { seq: self.seq, ..Default::default() };
        {
            self.unacked.push_back((self.seq, now));
            if self.unacked.len() > 600 {
                self.unacked.pop_front();
            }
        }
        self.seq = self.seq.wrapping_add(1);
        if lobby {
            let mut b = Vec::with_capacity(INPUT_BYTES);
            msg.encode(&mut b);
            self.send(&b);
            return;
        }
        if self.profile.is_some() {
            let dead = self.me.flags & SELF_DEAD != 0;
            if dead && !self.dead {
                self.deaths += 1;
            }
            self.dead = dead;
            if self.profile_step(now, &mut msg) {
                let mut b = Vec::with_capacity(INPUT_BYTES);
                msg.encode(&mut b);
                self.send(&b);
                return;
            }
        }
        if self.me.flags & SELF_DEAD == 0 && !self.camps.is_empty() {
            let mut camp = self.camps[self.camp];
            // A delver heads for a dungeon portal in sight when it is not already inside one.
            if self.role == Role::Delver && self.delve_until.is_none() && self.me.flags & SELF_SAFE == 0 {
                if let Some(&p) = self.portals.iter().min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y))) {
                    if (p.0 - x).hypot(p.1 - y) < 40.0 {
                        camp = p;
                        if (p.0 - x).hypot(p.1 - y) < 0.8 && self.seq % 15 == 0 {
                            self.entering = Some((x, y));
                            self.portal_at.get_or_insert(now);
                            self.send(&[C_ACTION, ACT_ENTER, 0, 0, 0]);
                        }
                    }
                }
            }
            let target = self.nearest.filter(|m| (m.0 - x).hypot(m.1 - y) < 10.0);
            match target {
                Some((tx, ty)) => {
                    let (d, to) = ((tx - x).hypot(ty - y), angle(ty - y, tx - x));
                    if rand(&mut self.rng) % 60 == 0 {
                        self.strafe = !self.strafe;
                    }
                    // Knights fight up close; everyone else keeps their distance.
                    let (far, near) = if self.me.class == 1 { (2.8, 1.5) } else { (6.5, 4.0) };
                    if rand(&mut self.rng) % 90 == 0 {
                        self.acts[A_ABILITY] += 1;
                        msg.flags |= IN_ABILITY;
                        if self.ability_at.is_none() {
                            self.ability_at = Some((now, self.me.mp));
                        }
                        msg.reach = (d * 4.0).min(255.0) as u8;
                    }
                    msg.mv = if d > far {
                        to
                    } else if d < near {
                        to.wrapping_add(32768)
                    } else if self.strafe {
                        to.wrapping_add(16384)
                    } else {
                        to.wrapping_sub(16384)
                    };
                    msg.aim = to;
                    msg.flags |= IN_MOVE | IN_FIRE;
                }
                None => {
                    if (camp.0 - x).hypot(camp.1 - y) < 3.0 && self.camps.get(self.camp) == Some(&camp) {
                        self.camp = self.pick_camp();
                    } else {
                        msg.mv = angle(camp.1 - y, camp.0 - x);
                        msg.flags = IN_MOVE;
                    }
                }
            }
            if self.me.potions > 0 && (self.me.hp as u32) * 100 < self.me.max_hp as u32 * 40 {
                msg.flags |= IN_POTION;
            }
        }
        let mut b = Vec::with_capacity(INPUT_BYTES);
        msg.encode(&mut b);
        self.send(&b);
        // In the lobby (at login, and after every death): step through the portal.
        if self.profile.is_none() && self.me.flags & SELF_SAFE != 0 && self.me.flags & SELF_DEAD == 0 && self.seq % 30 == 0 {
            self.send(&[C_ACTION, ACT_ENTER, 0, 0, 0]);
        }
    }
}

/// Fetch the server's status document and pull numbers out of it by key.
fn status(host: &str) -> Option<String> {
    let mut s = TcpStream::connect(host).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(3))).ok()?;
    s.write_all(format!("GET /status HTTP/1.1\r\nHost: {host}\r\n\r\n").as_bytes()).ok()?;
    let mut body = String::new();
    s.read_to_string(&mut body).ok()?;
    body.split_once("\r\n\r\n").map(|(_, b)| b.to_string())
}

fn field(json: &str, key: &str) -> f64 {
    let pat = format!("\"{key}\":");
    json.find(&pat)
        .map(|i| &json[i + pat.len()..])
        .and_then(|rest| rest.split(|c: char| c == ',' || c == '}').next())
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(f64::NAN)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str, default: u64| value(name).and_then(|v| v.parse().ok()).unwrap_or(default);
    let count = number("--count", 200) as usize;
    let seconds = number("--seconds", 60);
    let ramp = number("--ramp", 50).max(1);
    let threads = number("--threads", 2).max(1) as usize;
    let host = value("--host").unwrap_or_else(|| "127.0.0.1:7777".into());
    let pack = args.iter().any(|a| a == "--pack");
    // QA profiles (PRR-003): `--profile mix` or a comma list; bot n plays profile n % count.
    let profiles: Vec<profiles::Profile> = match value("--profile") {
        Some(v) => profiles::Profile::parse(&v).unwrap_or_else(|| {
            eprintln!("--profile: one of beginner, casual, experienced, hardcore, gatherer, merchant, completionist, adversarial, mix (or a comma list)");
            std::process::exit(2)
        }),
        None => Vec::new(),
    };
    let report = value("--report");
    let link = Link {
        rtt_ms: number("--rtt", 0),
        jitter_ms: number("--jitter", 0),
        loss_ppm: value("--loss").and_then(|v| v.parse::<f64>().ok()).map_or(0, |p| (p * 10_000.0) as u64),
        drops_per_hour: number("--drops", 0),
    };
    if link.on() {
        println!("Network: {} ms round trip, up to {} ms jitter each way, {:.2}% segment loss, {} cuts a bot an hour.", link.rtt_ms, link.jitter_ms, link.loss_ppm as f64 / 10_000.0, link.drops_per_hour);
    }

    // QA profiles make accounts, trade and send hostile messages: this machine's own servers only.
    if !profiles.is_empty() && !(host.starts_with("127.") || host.starts_with("localhost:")) && !args.iter().any(|a| a == "--not-live-i-checked") {
        eprintln!("--profile runs only against a server on this machine (127.x or localhost); never the live server");
        std::process::exit(2);
    }
    if status(&host).is_none() {
        eprintln!("no server at {host}: start one with `cargo run --release --bin server`");
        std::process::exit(2);
    }
    let ramp_secs = count as u64 / ramp + 1;
    println!("{count} bots against {host}: {ramp_secs} s ramp at {ramp} logins a second, then {seconds} s measured.");

    let begin = Instant::now();
    let measure_from = begin + Duration::from_secs(ramp_secs + 3);
    let end = measure_from + Duration::from_secs(seconds);
    let handles: Vec<_> = (0..threads)
        .map(|t| {
            let host = host.clone();
            let profiles = profiles.clone();
            std::thread::spawn(move || {
                let shop = std::sync::Arc::new(lw_shared::town::shop_catalogue(&[]));
                let mut bots: Vec<Bot> = (0..count)
                    .filter(|n| n % threads == t)
                    .map(|n| Bot {
                        n,
                        sock: None,
                        inb: Vec::new(),
                        out: Vec::new(),
                        phase: Phase::Waiting,
                        refused_why: 0,
                        start_at: begin + Duration::from_millis(n as u64 * 1000 / ramp),
                        me: SelfState::default(),
                        camps: Vec::new(),
                        camp: 0,
                        nearest: None,
                        known: HashMap::new(),
                        seq: 0,
                        next_input: begin,
                        last_snap: None,
                        strafe: false,
                        pack,
                        rng: 0x9E37_79B9_7F4A_7C15 ^ (n as u64 + 1) * 0xD6E8_FEB8_6659_FD93,
                        snaps: 0,
                        bytes: 0,
                        entities: 0,
                        gaps_ms: Vec::new(),
                        role: match n % 10 {
                            3 => Role::Trader,
                            5 | 8 => Role::Delver,
                            _ => Role::Fighter,
                        },
                        dead: false,
                        deaths: 0,
                        acts: [0; 5],
                        portals: Vec::new(),
                        next_chore: begin + Duration::from_millis(5_000 + n as u64 * 7_919 % 30_000),
                        next_recall: begin + Duration::from_millis(60_000 + n as u64 * 104_729 % 300_000),
                        delve_until: None,
                        entering: None,
                        shop: shop.clone(),
                        link,
                        wire_out: Default::default(),
                        wire_in: Default::default(),
                        unacked: Default::default(),
                        ability_at: None,
                        inv_at: None,
                        portal_at: None,
                        cut_at: None,
                        next_cut: None,
                        felt: Default::default(),
                        cuts: 0,
                        rejoin_refused: 0,
                        soft_made: false,
                        profile: (!profiles.is_empty()).then(|| profiles[n % profiles.len()]),
                        qa: Default::default(),
                        all_camps: Vec::new(),
                        camp_cap: 0,
                        known_kinds: HashMap::new(),
                        last_out: (0.0, 0.0),
                    })
                    .collect();
                let mut measuring = false;
                loop {
                    let now = Instant::now();
                    if now >= end {
                        break;
                    }
                    // Counters restart once every bot is in, so the ramp is not in the numbers.
                    if !measuring && now >= measure_from {
                        measuring = true;
                        for b in bots.iter_mut() {
                            (b.snaps, b.bytes, b.entities, b.deaths, b.acts) = (0, 0, 0, 0, [0; 5]);
                            b.gaps_ms.clear();
                            b.felt = Default::default();
                            (b.cuts, b.rejoin_refused) = (0, 0);
                        }
                    }
                    for b in bots.iter_mut() {
                        b.step(now, &host);
                    }
                    std::thread::sleep(Duration::from_millis(4));
                }
                bots
            })
        })
        .collect();

    // Meanwhile, sample the server's own view once it is in steady state.
    let mut samples: Vec<String> = Vec::new();
    // Polls of /status that failed in a row (the worst run): a server that died or hung.
    let (mut down_run, mut server_down) = (0u64, 0u64);
    while Instant::now() < end {
        std::thread::sleep(Duration::from_secs(2));
        let s = status(&host);
        down_run = if s.is_some() { 0 } else { down_run + 1 };
        server_down = server_down.max(down_run);
        if Instant::now() >= measure_from + Duration::from_secs(8) {
            samples.extend(s);
        }
    }
    let server_down = if server_down >= 3 { server_down } else { 0 };
    let bots: Vec<Bot> = handles.into_iter().flat_map(|h| h.join().unwrap()).collect();

    let playing = bots.iter().filter(|b| b.phase == Phase::Playing).count();
    let refused = bots.iter().filter(|b| b.phase == Phase::Refused).count();
    let dropped = bots.iter().filter(|b| b.phase == Phase::Dropped).count();
    let snaps: u64 = bots.iter().map(|b| b.snaps).sum();
    let bytes: u64 = bots.iter().map(|b| b.bytes).sum();
    let entities: u64 = bots.iter().map(|b| b.entities).sum();
    let mut gaps: Vec<u16> = bots.iter().flat_map(|b| b.gaps_ms.iter().copied()).collect();
    gaps.sort_unstable();
    let gap = |p: f64| gaps.get(((gaps.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(0) as f64;
    let live = playing.max(1) as f64;
    let secs = seconds as f64;

    let avg = |key: &str| samples.iter().map(|s| field(s, key)).sum::<f64>() / samples.len().max(1) as f64;
    let last = samples.last().cloned().unwrap_or_default();

    println!("\nBots:   {playing} playing, {refused} refused, {dropped} dropped");
    if refused > 0 {
        let mut why: std::collections::BTreeMap<u8, usize> = Default::default();
        for b in bots.iter().filter(|b| b.phase == Phase::Refused) {
            *why.entry(b.refused_why).or_default() += 1;
        }
        let name = |w: u8| match w {
            1 => "full".to_string(),
            2 => "already online".to_string(),
            3 => "busy (server load)".to_string(),
            4 => "version".to_string(),
            w if w >= 100 => format!("account answer {}", w - 100),
            w => format!("code {w}"),
        };
        println!("        refused because: {}", why.iter().map(|(w, n)| format!("{} x{n}", name(*w))).collect::<Vec<_>>().join(", "));
    }
    println!(
        "        {:.1} snapshots/s each, {:.2} KB/s each, {:.1} entity records per snapshot",
        snaps as f64 / live / secs,
        bytes as f64 / 1024.0 / live / secs,
        entities as f64 / snaps.max(1) as f64
    );
    println!("        snapshot gap p50 {:.0} ms, p99 {:.0} ms, worst {:.0} ms", gap(0.5), gap(0.99), gap(1.0));
    // Exact tick figures for the measured window: the server's histogram since it started,
    // read at the window's two ends.
    let first = samples.first().cloned().unwrap_or_default();
    let hist = |json: &str| -> Vec<u64> {
        json.split_once("\"hist\":[").and_then(|(_, r)| r.split_once(']')).map_or(Vec::new(), |(a, _)| a.split(',').filter_map(|v| v.trim().parse().ok()).collect())
    };
    let (h0, h1) = (hist(&first), hist(&last));
    let window: Vec<u64> = h1.iter().enumerate().map(|(i, &n)| n - h0.get(i).copied().unwrap_or(0)).collect();
    let ticks: u64 = window.iter().sum();
    let tick_pct = |p: f64| {
        let want = (ticks as f64 * p).ceil().max(1.0) as u64;
        let mut seen = 0;
        for (i, &n) in window.iter().enumerate() {
            seen += n;
            if seen >= want {
                return (i + 1) as f64 / 4.0;
            }
        }
        f64::NAN
    };
    let d = |key: &str| field(&last, key) - field(&first, key);
    let span_s = d("ticks") / 30.0;
    let tick_mean = d("sumMs") / d("ticks").max(1.0);
    let tick_max = window.iter().rposition(|&n| n > 0).map_or(0.0, |i| (i + 1) as f64 / 4.0);
    let (p50, p95, p99) = (tick_pct(0.5), tick_pct(0.95), tick_pct(0.99));
    let cpu_pct = d("cpuMs") / (span_s * 1000.0).max(1.0) * 100.0;
    let rss_mb = field(&last, "rssKB") / 1024.0;
    let rss_first_mb = field(&first, "rssKB") / 1024.0;
    let out_kbps = d("outBytes") / 1024.0 / span_s.max(1.0);
    let in_kbps = d("inBytes") / 1024.0 / span_s.max(1.0);
    let late = d("late");
    let deaths: u64 = bots.iter().map(|b| b.deaths).sum();
    let acts: Vec<u64> = (0..A_NAMES.len()).map(|k| bots.iter().map(|b| b.acts[k]).sum()).collect();
    let roles = |r: Role| bots.iter().filter(|b| b.role == r && b.phase == Phase::Playing).count();

    println!(
        "Server: tick mean {tick_mean:.2} ms, p50 {p50:.2}, p95 {p95:.2}, p99 {p99:.2}, max {tick_max:.2} ms (bucket upper bounds, 0.25 ms) over {ticks} ticks; {late:.0} missed the {:.1} ms deadline",
        field(&last, "budgetMs")
    );
    println!("        per tick: world {:.2} ms, brains {:.2} ms, frame {:.2} ms", avg("sim"), avg("brains"), avg("frame"));
    println!(
        "        {:.0} visitors ({} fighters, {} traders, {} delvers), {:.0} residents awake, {:.0} live bullets",
        field(&last, "visitors"),
        roles(Role::Fighter),
        roles(Role::Trader),
        roles(Role::Delver),
        field(&last, "residentsAwake"),
        avg("bullets")
    );
    println!("        server process: {cpu_pct:.0}% of one core, resident memory {rss_first_mb:.0} MB at the window's start, {rss_mb:.0} MB at its end");
    println!(
        "        out {out_kbps:.0} KB/s, in {in_kbps:.0} KB/s; skipped {:.0}, kicked {:.0}, crowd-trimmed snapshots {:.0}",
        field(&last, "skipped"),
        field(&last, "kicked"),
        field(&last, "trimmed")
    );
    println!(
        "        in the window: {deaths} deaths, {}",
        A_NAMES.iter().zip(&acts).map(|(n, a)| format!("{a} {n}")).collect::<Vec<_>>().join(", ")
    );
    // What players felt, with the bad network on.
    let felt_json;
    {
        let cuts: u64 = bots.iter().map(|b| b.cuts).sum();
        let rejoin_refused: u64 = bots.iter().map(|b| b.rejoin_refused).sum();
        println!("Felt:   ({cuts} connections cut, {rejoin_refused} reconnects turned away while the old one was still held)");
        let mut parts = Vec::new();
        for (k, name) in F_NAMES.iter().enumerate() {
            let mut v: Vec<f32> = bots.iter().flat_map(|b| b.felt[k].iter().copied()).collect();
            v.sort_by(|a, b| a.total_cmp(b));
            let q = |p: f64| v.get(((v.len().max(1) - 1) as f64 * p) as usize).copied().unwrap_or(f32::NAN);
            let mean = v.iter().sum::<f32>() / v.len().max(1) as f32;
            println!("        {name}: n {}, mean {mean:.0}, p50 {:.0}, p95 {:.0}, p99 {:.0}, max {:.0}", v.len(), q(0.5), q(0.95), q(0.99), q(1.0));
            parts.push(format!("\"{k}\":{{\"n\":{},\"mean\":{mean:.1},\"p50\":{:.1},\"p95\":{:.1},\"p99\":{:.1},\"max\":{:.1}}}", v.len(), q(0.5), q(0.95), q(0.99), q(1.0)));
        }
        felt_json = format!(",\"rtt\":{},\"jitter\":{},\"lossPct\":{:.2},\"drops\":{},\"cuts\":{cuts},\"rejoinRefused\":{rejoin_refused},\"felt\":{{{}}}", link.rtt_ms, link.jitter_ms, link.loss_ppm as f64 / 10_000.0, link.drops_per_hour, parts.join(","));
    }
    if let Some(path) = value("--json") {
        let line = format!(
            "{{\"bots\":{count},\"playing\":{playing},\"refused\":{refused},\"dropped\":{dropped},\"seconds\":{span_s:.0},\"ticks\":{ticks},\"meanMs\":{tick_mean:.3},\"p50Ms\":{p50:.2},\"p95Ms\":{p95:.2},\"p99Ms\":{p99:.2},\"maxMs\":{tick_max:.2},\"late\":{late:.0},\"worldMs\":{:.3},\"brainsMs\":{:.3},\"frameMs\":{:.3},\"cpuPct\":{cpu_pct:.1},\"rssMB\":{rss_mb:.1},\"rssStartMB\":{rss_first_mb:.1},\"outKBps\":{out_kbps:.1},\"inKBps\":{in_kbps:.1},\"snapsPerBot\":{:.2},\"kbpsPerBot\":{:.2},\"gapP50\":{},\"gapP99\":{},\"gapMax\":{},\"deaths\":{deaths},\"acts\":{:?},\"residents\":{:.0},\"monsters\":{:.0}{felt_json}}}\n",
            avg("sim"),
            avg("brains"),
            avg("frame"),
            snaps as f64 / live / secs,
            bytes as f64 / 1024.0 / live / secs,
            gap(0.5),
            gap(0.99),
            gap(1.0),
            acts,
            field(&last, "residentsAwake"),
            field(&last, "monsters"),
        );
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(&path).expect("open --json file");
        let _ = f.write_all(line.as_bytes());
    }

    let mut qa_failed = false;
    if !profiles.is_empty() {
        let sums = profiles::summarise(&bots, (Instant::now() - begin).as_secs_f64());
        let legit = sums.iter().filter(|(p, _)| **p != profiles::Profile::Adversarial).map(|(_, s)| s.max_speed).fold(0.0, f64::max);
        let problems = profiles::adversarial_problems(&sums, server_down, legit);
        let header = format!("{count} bots ({}) against {host}, {} s ramp and {seconds} s, network rtt {} ms jitter {} ms loss {:.2}% drops {}/h", profiles.iter().map(|p| p.name()).collect::<Vec<_>>().join(", "), ramp_secs + 3, link.rtt_ms, link.jitter_ms, link.loss_ppm as f64 / 10_000.0, link.drops_per_hour);
        let path = report.clone().unwrap_or_else(|| "qa-report".into());
        profiles::write_report(&path, &sums, &header, &problems, server_down);
        println!("\nQA:     report written to {path}.md and {path}.json");
        for (p, s) in &sums {
            let tried: u64 = s.actions.values().map(|t| t.tried).sum();
            let ok: u64 = s.actions.values().map(|t| t.ok).sum();
            println!("        {:<13} {} bots, {tried} requests, {ok} went through, {} deaths, highest level {}", p.name(), s.bots, s.deaths_at.values().sum::<u64>(), s.level_max);
        }
        for p in &problems {
            println!("  FAIL qa: {p}");
        }
        qa_failed = !problems.is_empty();
    }

    let checks = [
        ("tick mean", tick_mean <= TICK_MEAN_MS, format!("{tick_mean:.2} ms of {TICK_MEAN_MS} ms")),
        ("tick p95", p95 <= TICK_P95_MS, format!("{p95:.2} ms of {TICK_P95_MS} ms")),
        ("tick p99", p99 <= TICK_P99_MS, format!("{p99:.2} ms of {TICK_P99_MS} ms")),
        ("snapshot gap p99", gap(0.99) <= GAP_P99_MS, format!("{:.0} ms of {GAP_P99_MS} ms", gap(0.99))),
        ("nobody dropped", dropped == 0, format!("{dropped} dropped")),
        ("snapshot gap p99 beyond the added network", gap(0.99) <= GAP_P99_MS + if link.on() { (link.rtt_ms + 4 * link.jitter_ms).max(200) as f64 } else { 0.0 }, format!("{:.0} ms", gap(0.99))),
        ("everyone got in", refused == 0, format!("{refused} refused")),
    ];
    println!();
    for (name, ok, detail) in &checks {
        println!("  {} {name}: {detail}", if *ok { "PASS" } else { "FAIL" });
    }
    if checks.iter().any(|c| !c.1) || qa_failed {
        std::process::exit(1);
    }
}
