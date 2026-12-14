//! Load test: a swarm of bot players that are real clients speaking the real protocol.
//!
//!   bots [--count 200] [--host 127.0.0.1:7777] [--seconds 60] [--ramp 50] [--threads 2] [--pack]
//!
//! Each bot logs in, walks to a low-tier camp, fights what it finds and drinks potions when
//! hurt, sending input ten times a second. The tool reports what the bots saw (snapshot rate,
//! gaps, bytes) next to what the server measured (tick time, load), then gives a verdict
//! against the budgets below. Exit code 1 means a budget was missed.
//!
//! Run it on a second machine for numbers you can trust: on one machine the bots compete with
//! the server for CPU.

use lw_protocol::ws::{self, Parsed};
use lw_protocol::*;
use lw_protocol::auth;
use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Budgets for the verdict.
const TICK_P99_MS: f64 = 8.0;
const GAP_P99_MS: f64 = 150.0;

const UNITS: f64 = 4096.0; // kernel units per tile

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
}

fn rand(state: &mut u64) -> u64 {
    *state ^= *state << 13;
    *state ^= *state >> 7;
    *state ^= *state << 17;
    *state
}

/// Fold a snapshot's records into the bot's picture of nearby monsters. Returns the record count.
fn for_each_entity_count(snap: &[u8], me: (i32, i32), known: &mut HashMap<u16, (f64, f64)>) -> u64 {
    let mut n = 0;
    for_each_entity(snap, |e| {
        n += 1;
        if e.id & MONSTER_BIT != 0 {
            if e.hp31() == 0 {
                known.remove(&e.id);
            } else {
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
            Phase::Waiting | Phase::Refused | Phase::Dropped => return,
            _ => {}
        }
        self.read();
        if self.phase == Phase::Handshake {
            if let Some(end) = self.inb.windows(4).position(|w| w == b"\r\n\r\n") {
                self.inb.drain(..end + 4);
                // Sign in (the account is made on first use), then play the bot's character.
                let mut login = Vec::new();
                let name = format!("bot{}", self.n);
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
        self.write();
    }

    /// Bots spread over every low-tier camp, or crowd the dozen nearest town with `--pack`.
    fn pick_camp(&mut self) -> usize {
        let pool = if self.pack { self.camps.len().min(12) } else { self.camps.len() };
        rand(&mut self.rng) as usize % pool.max(1)
    }

    fn send(&mut self, payload: &[u8]) {
        let mask = (rand(&mut self.rng) as u32).to_le_bytes();
        ws::write_frame(&mut self.out, ws::OP_BINARY, payload, Some(mask));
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
                    self.inb.extend_from_slice(&buf[..n]);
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
                }
                S_REFUSED => self.phase = Phase::Refused,
                auth::S_ACCOUNT if b.get(1) == Some(&auth::ACC_OK) => {
                    let mut play = Vec::new();
                    auth::encode_play(&mut play, auth::PLAY_ANY, [1u8, 3][self.n as usize % 2] /* Knight, Archer: the playable classes */, &format!("bot{}", self.n));
                    self.send(&play);
                }
                auth::S_ACCOUNT => self.phase = Phase::Refused,
                S_SNAP => {
                    let Some((_, me, _, _)) = read_snap_head(b) else { continue };
                    self.me = me;
                    self.snaps += 1;
                    if let Some(last) = self.last_snap {
                        self.gaps_ms.push((now - last).as_millis().min(65535) as u16);
                    }
                    self.last_snap = Some(now);
                    // Remember the monsters in view (a snapshot only lists what changed), and aim
                    // at the nearest.
                    let known = &mut self.known;
                    self.entities += for_each_entity_count(b, (me.x, me.y), known);
                    let (mx, my) = (me.x as f64 / UNITS, me.y as f64 / UNITS);
                    known.retain(|_, m| (m.0 - mx).hypot(m.1 - my) < 24.0);
                    self.nearest = known.values().copied().min_by(|a, b| (a.0 - mx).hypot(a.1 - my).total_cmp(&(b.0 - mx).hypot(b.1 - my)));
                }
                _ => {}
            }
        }
        self.inb.drain(..pos);
    }

    fn play(&mut self) {
        let (x, y) = (self.me.x as f64 / UNITS, self.me.y as f64 / UNITS);
        let mut msg = InputMsg { seq: self.seq, ..Default::default() };
        self.seq = self.seq.wrapping_add(1);
        if self.me.flags & SELF_DEAD == 0 && !self.camps.is_empty() {
            let camp = self.camps[self.camp];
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
                        msg.flags |= IN_ABILITY;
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
                    if (camp.0 - x).hypot(camp.1 - y) < 3.0 {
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
        if self.me.flags & SELF_SAFE != 0 && self.me.flags & SELF_DEAD == 0 && self.seq % 30 == 0 {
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
            std::thread::spawn(move || {
                let mut bots: Vec<Bot> = (0..count)
                    .filter(|n| n % threads == t)
                    .map(|n| Bot {
                        n,
                        sock: None,
                        inb: Vec::new(),
                        out: Vec::new(),
                        phase: Phase::Waiting,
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
                            (b.snaps, b.bytes, b.entities) = (0, 0, 0);
                            b.gaps_ms.clear();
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
    while Instant::now() < end {
        std::thread::sleep(Duration::from_secs(2));
        if Instant::now() >= measure_from + Duration::from_secs(8) {
            samples.extend(status(&host));
        }
    }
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
    let max = |key: &str| samples.iter().map(|s| field(s, key)).fold(0.0, f64::max);
    let last = samples.last().cloned().unwrap_or_default();

    println!("\nBots:   {playing} playing, {refused} refused, {dropped} dropped");
    println!(
        "        {:.1} snapshots/s each, {:.2} KB/s each, {:.1} entity records per snapshot",
        snaps as f64 / live / secs,
        bytes as f64 / 1024.0 / live / secs,
        entities as f64 / snaps.max(1) as f64
    );
    println!("        snapshot gap p50 {:.0} ms, p99 {:.0} ms, worst {:.0} ms", gap(0.5), gap(0.99), gap(1.0));
    println!(
        "Server: tick mean {:.2} ms, p99 {:.2} ms (worst 10 s window {:.2} ms) of a {:.1} ms budget",
        avg("mean"),
        avg("p99"),
        max("p99"),
        field(&last, "budgetMs")
    );
    println!("        per tick: world {:.2} ms, brains {:.2} ms, frame {:.2} ms", avg("sim"), avg("brains"), avg("frame"));
    println!(
        "        {:.0} visitors, {:.0} residents awake, {:.0} resting, {:.0} live bullets",
        field(&last, "visitors"),
        field(&last, "residentsAwake"),
        field(&last, "resting"),
        avg("bullets")
    );
    println!(
        "        out {:.0} KB/s total, late ticks {:.0}, skipped {:.0}, kicked {:.0}, crowd-trimmed snapshots {:.0}",
        avg("outKBps"),
        field(&last, "lateTicks"),
        field(&last, "skipped"),
        field(&last, "kicked"),
        field(&last, "trimmed")
    );

    let checks = [
        ("tick p99 within budget", max("p99") <= TICK_P99_MS, format!("{:.2} ms of {TICK_P99_MS} ms", max("p99"))),
        ("snapshot gap p99", gap(0.99) <= GAP_P99_MS, format!("{:.0} ms of {GAP_P99_MS} ms", gap(0.99))),
        ("nobody dropped", dropped == 0, format!("{dropped} dropped")),
        ("everyone got in", refused == 0, format!("{refused} refused")),
    ];
    println!();
    for (name, ok, detail) in &checks {
        println!("  {} {name}: {detail}", if *ok { "PASS" } else { "FAIL" });
    }
    if checks.iter().any(|c| !c.1) {
        std::process::exit(1);
    }
}
