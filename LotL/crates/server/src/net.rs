//! Network workers: sockets in, snapshots out.
//!
//! Each worker owns a share of the connections and never touches world state. It reads what
//! arrived, turns it into commands for the kernel thread, and assembles each client's snapshot
//! from the shared tick frame.
//!
//! This is the std-only version: non-blocking sockets polled when a frame is published or a
//! short timeout passes. It is portable and has no dependencies, at the cost of one read call
//! per connection per pass. The production transport replaces this file, not the design.

use crate::frame::TickFrame;
use crate::game::{Cmd, Reply, Shared};
use crate::users::AuthReq;
use lw_protocol::auth::{self, C_DELETE, C_LOGIN, C_PLAY, S_ACCOUNT};
use lw_protocol::ws::{self, Parsed};
use lw_protocol::*;
use std::io::{ErrorKind, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// A client this far behind has its snapshots skipped until it catches up.
const SLOW_SKIP: usize = 256 * 1024;
/// A client this far behind is disconnected instead of eating server memory.
const SLOW_KICK: usize = 4 * 1024 * 1024;
const MAX_REQUEST: usize = 8 * 1024;
const MAX_MESSAGE: usize = 256;
/// Inputs accepted per connection per tick. More are dropped: sending faster gains nothing.
const INPUTS_PER_TICK: u32 = 4;
const FLOOD_PER_SECOND: u32 = 300;
const MAX_LOGINS: u32 = 8;
/// A player whose client has sent nothing for this long is gone (its network dropped without
/// the connection closing): the connection is closed and the character leaves the world.
/// A playing client sends 30 inputs a second, so this is never a quiet player. Signing in
/// again before then takes the character over anyway.
const SILENT_DROP: Duration = Duration::from_secs(20);
/// A pass of the worker loop this late means this process (or the whole machine) was paused:
/// nobody's silence during it counts against them.
const STALL: Duration = Duration::from_secs(1);

#[derive(PartialEq)]
enum State {
    Http,
    Ws,
    /// Flush what is queued, then close.
    Closing,
}

struct Conn {
    id: u64,
    sock: TcpStream,
    inb: Vec<u8>,
    out: Vec<u8>,
    out_pos: usize,
    state: State,
    ch: Option<u32>,
    joining: bool,
    /// The account signed in on this connection (lowercase), once the password checked out.
    account: Option<String>,
    /// A sign-in is being checked.
    authing: bool,
    /// Signed in by the dev client: it may send `C_DEV`, never play or delete.
    dev_only: bool,
    /// Sign-ins tried on this connection. Past `MAX_LOGINS` the connection is closed.
    logins: u32,
    last_snap: u32,
    /// The area-of-interest cell this client was in at its last snapshot.
    home: Option<(i32, i32)>,
    inputs: u32,
    flood: u32,
    dead: bool,
    /// The inventory revision this client was last sent.
    inv_rev: u32,
    /// The pet book revision this client was last sent.
    pet_rev: u32,
    /// The crafting stations revision this client was last sent (none yet: `None`).
    shop_rev: Option<u32>,
    journey_rev: Option<u32>,
    dps_rev: u32,
    gather_rev: u32,
    legacy_rev: u32,
    /// The Market history last sent.
    history_rev: u32,
    /// The player-to-player trade state last sent.
    barter_rev: u32,
    /// The realms' map revision last sent (`S_REALMS`; none yet: `None`).
    map_rev: Option<u32>,
    /// A hash of the lair bitmap last sent with `S_PORTALS` (protocol 141: sent only when it
    /// changes; none yet: `None`).
    lairs_sent: Option<u64>,
    /// The live tuning revision last sent (`S_LIVE`; none yet: `None`).
    live_rev: Option<u32>,
    /// The trade state revision this client was last sent.
    trade_rev: u32,
    /// The last chat line sent to this connection, and when it last spoke.
    chat_seen: u64,
    /// Lines for this character alone count from here (its join).
    chat_mine_after: u64,
    chat_at: Option<std::time::Instant>,
    /// When this connection last sent a bug report.
    report_at: Option<std::time::Instant>,
    /// When anything last arrived from this client.
    heard: Instant,
}

pub fn acceptor(listener: TcpListener, workers: Vec<Sender<TcpStream>>) {
    for (n, sock) in listener.incoming().flatten().enumerate() {
        if sock.set_nonblocking(true).is_ok() {
            let _ = sock.set_nodelay(true);
            let _ = workers[n % workers.len()].send(sock);
        }
    }
}

pub fn worker(idx: usize, new_rx: Receiver<TcpStream>, reply_rx: Receiver<Reply>, cmd: Sender<Cmd>, auth: Sender<AuthReq>, shared: Arc<Shared>, web: PathBuf) {
    let mut conns: Vec<Conn> = Vec::new();
    let mut serial = 0u64;
    let mut seen = 0u32;
    let (mut scratch, mut volleys) = (Vec::with_capacity(4096), Vec::with_capacity(1024));
    let mut last_pass = Instant::now();
    let mut flood_from = Instant::now();
    loop {
        // Wake for a new frame, or after a short wait to service sockets anyway.
        let frame: Arc<TickFrame> = {
            let mut guard = shared.frame.lock().unwrap();
            if guard.tick == seen {
                guard = shared.fresh.wait_timeout(guard, Duration::from_millis(12)).unwrap().0;
            }
            guard.clone()
        };
        let fresh = frame.tick != seen;
        seen = frame.tick;
        let now = Instant::now();
        // The flood limit counts per second of real time, not per 30 ticks: when the world
        // stalls, clients keep sending 30 inputs a second and must not be kicked for it.
        if now.duration_since(flood_from) >= Duration::from_secs(1) {
            flood_from = now;
            conns.iter_mut().for_each(|c| c.flood = 0);
        }
        let gap = now - last_pass;
        last_pass = now;
        if gap > STALL {
            conns.iter_mut().for_each(|c| c.heard += gap);
        }

        while let Ok(sock) = new_rx.try_recv() {
            serial += 1;
            shared.net.conns.fetch_add(1, Relaxed);
            conns.push(Conn {
                id: (idx as u64) << 48 | serial,
                sock,
                inb: Vec::new(),
                out: Vec::new(),
                out_pos: 0,
                state: State::Http,
                ch: None,
                joining: false,
                account: None,
                authing: false,
                dev_only: false,
                logins: 0,
                last_snap: 0,
                home: None,
                inputs: 0,
                flood: 0,
                dead: false,
                inv_rev: 0,
                pet_rev: 0,
                shop_rev: None,
                journey_rev: None,
                dps_rev: 0,
                gather_rev: 0,
                legacy_rev: 0,
                history_rev: 0,
                barter_rev: 0,
                map_rev: None,
                lairs_sent: None,
                live_rev: None,
                trade_rev: 0,
                chat_seen: 0,
                chat_mine_after: 0,
                chat_at: None,
                report_at: None,
                heard: now,
            });
        }

        while let Ok(reply) = reply_rx.try_recv() {
            let (id, payload, ch, account) = match reply {
                Reply::Joined { conn, ch, welcome } => (conn, welcome, Some(ch), None),
                Reply::Refused { conn, reason } => (conn, vec![S_REFUSED, reason], None, None),
                Reply::Account { conn, account, payload } => (conn, payload, None, account),
                // An admin removed this player: say so, then close once it is sent.
                Reply::Kick { conn, notice, reason } => {
                    if let Some(c) = conns.iter_mut().find(|c| c.id == conn && !c.dead) {
                        ws::write_frame(&mut c.out, ws::OP_BINARY, &notice, None);
                        ws::write_frame(&mut c.out, ws::OP_BINARY, &[S_REFUSED, reason], None);
                        c.state = State::Closing;
                    }
                    continue;
                }
                // The dev client's view of the world: nothing about the connection changes.
                Reply::Dev { conn, payload } => {
                    if let Some(c) = conns.iter_mut().find(|c| c.id == conn && !c.dead) {
                        ws::write_frame(&mut c.out, ws::OP_BINARY, &payload, None);
                    }
                    continue;
                }
            };
            match conns.iter_mut().find(|c| c.id == id && !c.dead) {
                Some(c) => {
                    c.joining = false;
                    c.authing = false;
                    if account.is_some() {
                        c.account = account;
                    }
                    if ch.is_some() {
                        // Someone joining sees the last few lines said.
                        let log = shared.chat.lock().unwrap();
                        c.chat_seen = log.seq.saturating_sub(8);
                        // Lines meant for whoever had this character before are not ours.
                        c.chat_mine_after = log.seq;
                    }
                    c.ch = ch;
                    c.shop_rev = None;
                    c.journey_rev = None;
                    c.dps_rev = 0;
                    c.gather_rev = 0;
                    c.legacy_rev = 0;
                    c.history_rev = 0;
                    c.barter_rev = 0;
                    c.map_rev = None;
                    c.live_rev = None;
                    c.last_snap = frame.tick;
                    c.heard = now;
                    ws::write_frame(&mut c.out, ws::OP_BINARY, &payload, None);
                }
                // The socket closed while the login was in flight: give the seat back.
                None => {
                    if let Some(ch) = ch {
                        let _ = cmd.send(Cmd::Leave { ch, conn: id });
                    }
                }
            }
        }

        let mut inputs = Vec::new();
        for c in conns.iter_mut() {
            c.read(&shared);
            if c.ch.is_some() && c.state == State::Ws && now.duration_since(c.heard) > SILENT_DROP {
                shared.net.silent.fetch_add(1, Relaxed);
                c.dead = true;
            }
            c.process(idx, &cmd, &auth, &shared, &web, &mut inputs);
            if fresh {
                c.inputs = 0;
                c.snapshot(&frame, &shared, &mut scratch, &mut volleys);
                // Portals near the player, once a second.
                if let (Some(ch), true) = (c.ch, crate::frame::portals_due(frame.tick)) {
                    scratch.clear();
                    let lairs = c.lairs_sent != Some(frame.lairs_hash());
                    frame.portals_msg(ch, lairs, &mut scratch);
                    if lairs {
                        c.lairs_sent = Some(frame.lairs_hash());
                    }
                    ws::write_frame(&mut c.out, ws::OP_BINARY, &scratch, None);
                    if let Some(me) = frame.selfs.get(ch as usize) {
                        scratch.clear();
                        frame.pets.near_msg(lw_kernel::fx::V2::new(me.x, me.y), &mut scratch);
                        ws::write_frame(&mut c.out, ws::OP_BINARY, &scratch, None);
                    }
                }
                // The realms, when one has been rebuilt (and once after joining).
                if c.ch.is_some() && c.map_rev != Some(frame.map.0) && !frame.map.1.is_empty() {
                    c.map_rev = Some(frame.map.0);
                    ws::write_frame(&mut c.out, ws::OP_BINARY, &frame.map.1, None);
                }
                // Live tuning and content edits: on joining, then whenever the dev client
                // changes them.
                if c.ch.is_some() && c.live_rev != Some(frame.live.0) && !frame.live.1.is_empty() {
                    c.live_rev = Some(frame.live.0);
                    ws::write_frame(&mut c.out, ws::OP_BINARY, &frame.live.1, None);
                }
                // The pet book, like the inventory, only when it has changed.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.book(ch)) {
                    if rev != c.pet_rev {
                        c.pet_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // The crafting stations: on joining, then when they change.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.workshop(ch)) {
                    if Some(rev) != c.shop_rev {
                        c.shop_rev = Some(rev);
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // Missions, the pass and the world event: on joining, then when they change.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.journey(ch)) {
                    if Some(rev) != c.journey_rev {
                        c.journey_rev = Some(rev);
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // The /dps meter: when it changes.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.meter(ch)) {
                    if rev != c.dps_rev {
                        c.dps_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // Gathering at a vein or fishing spot: when it changes.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.gather(ch)) {
                    if rev != c.gather_rev {
                        c.gather_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // The account's record: once for each time it is asked for.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.legacy(ch)) {
                    if rev != c.legacy_rev {
                        c.legacy_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // Their Market history: after each fill, and when they open the Market.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.history(ch)) {
                    if rev != c.history_rev {
                        c.history_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // A player-to-player trade: when it changes, and once when it ends.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.pets.barter(ch)) {
                    if rev != c.barter_rev {
                        c.barter_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // The inventory goes out only when it has changed since this client last saw it.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.inv(ch)) {
                    if rev != c.inv_rev {
                        c.inv_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
                // Chat said since this connection last heard.
                if c.ch.is_some() {
                    let log = shared.chat.lock().unwrap();
                    if log.seq > c.chat_seen {
                        let (seen, mine_after, ch) = (c.chat_seen, c.chat_mine_after, c.ch);
                        for (n, _, line) in log.lines.iter().filter(|(n, to, _)| *n > seen && to.is_none_or(|to| Some(to) == ch && *n > mine_after)) {
                            // An announcement made before this player joined is not shown late.
                            if *n <= mine_after && line.len() > 1 && line[0] == lw_protocol::chat::S_CHAT && line[1] == lw_protocol::chat::KIND_ANNOUNCE {
                                continue;
                            }
                            ws::write_frame(&mut c.out, ws::OP_BINARY, line, None);
                        }
                        c.chat_seen = log.seq;
                    }
                }
                // So does the trade state, and only in a safe place.
                if let Some((rev, bytes)) = c.ch.and_then(|ch| frame.trade(ch)) {
                    if rev != c.trade_rev {
                        c.trade_rev = rev;
                        ws::write_frame(&mut c.out, ws::OP_BINARY, bytes, None);
                    }
                }
            }
            c.write(&shared);
        }
        if !inputs.is_empty() {
            let _ = cmd.send(Cmd::Inputs(inputs));
        }

        conns.retain(|c| {
            if c.dead {
                shared.net.conns.fetch_sub(1, Relaxed);
                if let Some(ch) = c.ch {
                    let _ = cmd.send(Cmd::Leave { ch, conn: c.id });
                }
            }
            !c.dead
        });
    }
}

impl Conn {
    fn read(&mut self, shared: &Shared) {
        let mut buf = [0u8; 4096];
        for _ in 0..8 {
            match self.sock.read(&mut buf) {
                Ok(0) => {
                    self.dead = true;
                    return;
                }
                Ok(n) => {
                    self.heard = Instant::now();
                    shared.net.bytes_in.fetch_add(n as u64, Relaxed);
                    self.inb.extend_from_slice(&buf[..n]);
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    self.dead = true;
                    return;
                }
            }
        }
    }

    fn write(&mut self, shared: &Shared) {
        while self.out_pos < self.out.len() {
            match self.sock.write(&self.out[self.out_pos..]) {
                Ok(0) => {
                    self.dead = true;
                    return;
                }
                Ok(n) => {
                    shared.net.bytes_out.fetch_add(n as u64, Relaxed);
                    self.out_pos += n;
                }
                Err(e) if e.kind() == ErrorKind::WouldBlock => return,
                Err(e) if e.kind() == ErrorKind::Interrupted => {}
                Err(_) => {
                    self.dead = true;
                    return;
                }
            }
        }
        self.out.clear();
        self.out_pos = 0;
        if self.state == State::Closing {
            let _ = self.sock.shutdown(std::net::Shutdown::Both);
            self.dead = true;
        }
    }

    fn snapshot(&mut self, frame: &TickFrame, shared: &Shared, scratch: &mut Vec<u8>, volleys: &mut Vec<u8>) {
        let Some(ch) = self.ch else { return };
        // Half the clients each tick: 15 Hz snapshots, with the work spread evenly.
        if self.state != State::Ws || (frame.tick as u64 + self.id) % 2 != 0 {
            return;
        }
        let backlog = self.out.len() - self.out_pos;
        if backlog > SLOW_KICK {
            shared.net.kicked.fetch_add(1, Relaxed);
            self.dead = true;
            return;
        }
        if backlog > SLOW_SKIP {
            shared.net.skipped.fetch_add(1, Relaxed);
            return;
        }
        scratch.clear();
        let trimmed = frame.assemble(ch, self.last_snap, &mut self.home, self.id, scratch, volleys);
        ws::write_frame(&mut self.out, ws::OP_BINARY, scratch, None);
        self.last_snap = frame.tick;
        shared.net.snaps.fetch_add(1, Relaxed);
        if trimmed {
            shared.net.trimmed.fetch_add(1, Relaxed);
        }
    }

    fn process(&mut self, worker: usize, cmd: &Sender<Cmd>, auth: &Sender<AuthReq>, shared: &Shared, web: &PathBuf, inputs: &mut Vec<(u32, InputMsg)>) {
        match self.state {
            State::Http => self.http(shared, web),
            State::Ws => self.frames(worker, cmd, auth, shared, inputs),
            State::Closing => self.inb.clear(),
        }
    }

    /// One HTTP request: either the WebSocket upgrade, the status document, or a static file.
    fn http(&mut self, shared: &Shared, web: &PathBuf) {
        let Some(end) = self.inb.windows(4).position(|w| w == b"\r\n\r\n") else {
            self.dead |= self.inb.len() > MAX_REQUEST;
            return;
        };
        let head = String::from_utf8_lossy(&self.inb[..end]).into_owned();
        self.inb.drain(..end + 4);
        let mut lines = head.lines();
        let mut first = lines.next().unwrap_or("").split_whitespace();
        let (method, target) = (first.next().unwrap_or(""), first.next().unwrap_or("/"));
        let path = target.split('?').next().unwrap_or("/");
        let key = lines.filter_map(|l| l.split_once(':')).find(|(k, _)| k.eq_ignore_ascii_case("sec-websocket-key")).map(|(_, v)| v);

        if let (Some(key), "/ws") = (key, path) {
            let reply = format!(
                "HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Accept: {}\r\n\r\n",
                ws::accept_key(key)
            );
            self.out.extend_from_slice(reply.as_bytes());
            self.state = State::Ws;
            return;
        }

        let (code, kind, body): (&str, &str, Vec<u8>) = if method != "GET" {
            ("405 Method Not Allowed", "text/plain", b"GET only".to_vec())
        } else if path == "/status" {
            ("200 OK", "application/json", shared.status.lock().unwrap().clone().into_bytes())
        } else {
            let rel = if path == "/" { "index.html" } else { path.trim_start_matches('/') };
            let safe = !rel.contains("..") && !rel.contains('\\') && !rel.starts_with('/') && !rel.contains(':');
            match safe.then(|| std::fs::read(web.join(rel)).ok()).flatten() {
                Some(bytes) => {
                    let kind = match rel.rsplit('.').next() {
                        Some("html") => "text/html; charset=utf-8",
                        Some("js") => "text/javascript; charset=utf-8",
                        Some("css") => "text/css; charset=utf-8",
                        Some("png") => "image/png",
                        Some("json") => "application/json",
                        _ => "application/octet-stream",
                    };
                    ("200 OK", kind, bytes)
                }
                None => ("404 Not Found", "text/plain", b"not found".to_vec()),
            }
        };
        let head = format!(
            "HTTP/1.1 {code}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nAccess-Control-Allow-Origin: *\r\nConnection: close\r\n\r\n",
            body.len()
        );
        self.out.extend_from_slice(head.as_bytes());
        self.out.extend_from_slice(&body);
        self.state = State::Closing;
    }

    /// Game messages. Everything a client sends is checked; nothing it sends is trusted.
    fn frames(&mut self, worker: usize, cmd: &Sender<Cmd>, auth: &Sender<AuthReq>, shared: &Shared, inputs: &mut Vec<(u32, InputMsg)>) {
        let mut pos = 0;
        loop {
            match ws::parse(&self.inb[pos..], MAX_MESSAGE) {
                Parsed::Incomplete => break,
                Parsed::Invalid => {
                    self.dead = true;
                    break;
                }
                Parsed::Frame { opcode, fin, start, len, mask, used } => {
                    let payload = &mut self.inb[pos + start..pos + start + len];
                    // Browsers always mask; an unmasked client frame is a protocol error.
                    let Some(mask) = mask else {
                        self.dead = true;
                        break;
                    };
                    ws::unmask(payload, mask);
                    self.flood += 1;
                    if !fin || opcode == ws::OP_CLOSE || self.flood > FLOOD_PER_SECOND {
                        if self.flood > FLOOD_PER_SECOND {
                            shared.net.kicked.fetch_add(1, Relaxed);
                        }
                        self.dead = true;
                        break;
                    }
                    match (opcode, payload.first().copied()) {
                        (ws::OP_PING, _) => {
                            let echo = payload.to_vec();
                            ws::write_frame(&mut self.out, ws::OP_PONG, &echo, None);
                        }
                        // Before accounts, a name was enough to play. Such a client is out of date.
                        (ws::OP_BINARY, Some(C_JOIN)) => {
                            ws::write_frame(&mut self.out, ws::OP_BINARY, &[S_REFUSED, REFUSED_VERSION], None);
                        }
                        // Sign in. The password check runs on its own thread; its answer comes
                        // back as a reply like a join's.
                        (ws::OP_BINARY, Some(C_LOGIN)) if self.ch.is_none() && !self.joining && !self.authing && len >= 2 => {
                            self.logins += 1;
                            // The dev client says so instead of naming a build: it never plays,
                            // so it need not match the game's, only the protocol.
                            let dev = auth::login_build(payload) == auth::DEV_BUILD;
                            if payload[1] != PROTOCOL || !dev && !auth::build_ok(auth::BUILD, auth::login_build(payload)) {
                                ws::write_frame(&mut self.out, ws::OP_BINARY, &[S_ACCOUNT, auth::ACC_VERSION], None);
                            } else if self.logins > MAX_LOGINS {
                                self.dead = true;
                                break;
                            } else if let Some((mode, user, key)) = auth::decode_login(payload).filter(|l| !dev || l.0 == auth::LOGIN_SIGN_IN) {
                                self.dev_only = dev;
                                self.authing = true;
                                let _ = auth.send(AuthReq { worker, conn: self.id, mode, user, key });
                            }
                        }
                        // Enter the world as one of the account's characters, or make one.
                        (ws::OP_BINARY, Some(C_PLAY)) if self.ch.is_none() && !self.joining && !self.authing && !self.dev_only && len >= 3 => {
                            if let Some(account) = self.account.clone() {
                                self.joining = true;
                                let name = String::from_utf8_lossy(&payload[3..]).into_owned();
                                let _ = cmd.send(Cmd::Join { account, name, class: payload[2], mode: payload[1], worker, conn: self.id });
                            }
                        }
                        (ws::OP_BINARY, Some(C_DELETE)) if self.ch.is_none() && !self.joining && !self.authing && !self.dev_only && len >= 2 => {
                            if let Some(account) = self.account.clone() {
                                self.joining = true;
                                let name = String::from_utf8_lossy(&payload[2..]).into_owned();
                                let _ = cmd.send(Cmd::Delete { account, name, class: payload[1], worker, conn: self.id });
                            }
                        }
                        (ws::OP_BINARY, Some(C_INPUT)) => {
                            if let (Some(ch), Some(msg)) = (self.ch, InputMsg::decode(payload)) {
                                self.inputs += 1;
                                if self.inputs <= INPUTS_PER_TICK {
                                    inputs.push((ch, msg));
                                }
                            }
                        }
                        (ws::OP_BINARY, Some(C_TRADE)) => {
                            if let (Some(ch), Some(req)) = (self.ch, TradeReq::decode(payload)) {
                                self.inputs += 1;
                                if self.inputs <= INPUTS_PER_TICK {
                                    let _ = cmd.send(Cmd::Trade { ch, req });
                                }
                            }
                        }
                        (ws::OP_BINARY, Some(lw_protocol::chat::C_CHAT)) => {
                            let now = std::time::Instant::now();
                            let quiet = self.chat_at.is_none_or(|t| now.duration_since(t).as_secs_f64() >= lw_protocol::chat::CHAT_GAP_SECS);
                            if let (Some(ch), Some(text), true) = (self.ch, lw_protocol::chat::decode_say(payload), quiet) {
                                self.chat_at = Some(now);
                                let _ = cmd.send(Cmd::Chat { ch, text });
                            }
                        }
                        // Admin requests: passed on as they are; the kernel thread checks the
                        // account is an admin before doing anything.
                        (ws::OP_BINARY, Some(lw_protocol::admin::C_ADMIN)) => {
                            if let (Some(ch), Some(req)) = (self.ch, lw_protocol::admin::AdminReq::decode(payload)) {
                                self.inputs += 1;
                                if self.inputs <= INPUTS_PER_TICK {
                                    let _ = cmd.send(Cmd::Admin { ch, req });
                                }
                            }
                        }
                        // The dev client: a signed-in account with no character. The kernel
                        // thread checks the account is an admin before anything happens.
                        (ws::OP_BINARY, Some(lw_protocol::dev::C_DEV)) if !self.authing => {
                            if let (Some(account), Some(req)) = (self.account.clone(), lw_protocol::dev::DevReq::decode(payload)) {
                                self.inputs += 1;
                                if self.inputs <= INPUTS_PER_TICK {
                                    let _ = cmd.send(Cmd::Dev { account, req, worker, conn: self.id });
                                }
                            }
                        }
                        // A bug report: one a minute per connection at most (the kernel thread
                        // also limits accounts and the world); faster ones are dropped here.
                        (ws::OP_BINARY, Some(lw_protocol::admin::C_REPORT)) => {
                            let now = std::time::Instant::now();
                            let quiet = self.report_at.is_none_or(|t| now.duration_since(t).as_secs() >= lw_protocol::admin::REPORT_GAP_SECS);
                            if let (Some(ch), true) = (self.ch, quiet) {
                                if let Some(report) = lw_protocol::admin::Report::decode(payload) {
                                    self.report_at = Some(now);
                                    let _ = cmd.send(Cmd::Report { ch, report });
                                }
                            }
                        }
                        (ws::OP_BINARY, Some(C_ACTION)) if len == ACTION_BYTES => {
                            if let Some(ch) = self.ch {
                                self.inputs += 1;
                                if self.inputs <= INPUTS_PER_TICK {
                                    let qty = u16::from_le_bytes([payload[3], payload[4]]);
                                    let _ = cmd.send(Cmd::Action { ch, kind: payload[1], item: payload[2], qty });
                                }
                            }
                        }
                        _ => {}
                    }
                    pos += used;
                }
            }
        }
        self.inb.drain(..pos);
    }
}
