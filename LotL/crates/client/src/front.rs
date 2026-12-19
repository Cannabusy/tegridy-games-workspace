//! The way in: sign in (or make an account), choose a world, choose (or make) a character.
//!
//! Every screen is immediate mode like the rest of the UI. The front owns the connection until
//! the server's welcome arrives, then hands it to the game. Coming back from the game ("Switch
//! character") signs in again with the key kept from this session, so the player lands on the
//! character screen without typing the password again; "Log out" forgets the key.
//!
//! The password is never kept or sent: only its login key (see `lw_protocol::auth`).

use crate::assets::{Art, CLASS_COLOR};
use crate::game::Game;
use crate::net;
use crate::skin;
use crate::ui::{self, button, inside, ACCENT, BG, EMBER, FROST, HAZE, LINE, MUTE, PANEL, RESIN, SOFT};
use lw_draw::atlas::At;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::platform::*;
use lw_protocol::auth::*;
use lw_protocol::*;
use lw_shared::class::{class, playable, PLAYABLE};
use lw_shared::content::{IDLE, RUN};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver};
use std::sync::{Arc, Mutex};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Screen {
    Login,
    Worlds,
    Characters,
    Create,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Wait {
    /// A sign-in: the answer is the roster.
    Account,
    /// A character pick: the answer is the welcome (or a refusal).
    Welcome,
    /// A delete: the answer is the roster.
    Roster,
}

/// How long the game keeps trying to get back in after the connection drops, before it
/// gives up and shows the login screen.
pub const REJOIN_SECS: f64 = 10.0;
/// Seconds between tries.
const REJOIN_GAP: f64 = 2.0;

/// Getting back into the world after the connection dropped: the character to play again.
struct Rejoin {
    name: String,
    class: u8,
    since: f64,
    next: f64,
    tries: u32,
    /// The character has been asked for on the current connection.
    asked: bool,
}

/// What a world's status page said, and how long it took to answer.
#[derive(Clone, Copy, Debug, Default)]
pub struct Status {
    pub online: bool,
    pub players: u32,
    pub cap: u32,
    pub ping_ms: u32,
}

/// For tests and screenshots: sign in, pick a world and a character with no hands.
pub struct Auto {
    pub world: Option<usize>,
    pub name: String,
    pub class: u8,
    /// Stop on this screen instead of going on (for a picture of it).
    pub stop: Option<Screen>,
}

pub struct Front {
    pub screen: Screen,
    pub user: String,
    pub pass: String,
    confirm: String,
    pub server: String,
    /// 0 username, 1 password, 2 confirm password, 3 server. On Create: the name field.
    focus: u8,
    /// The login screen is making a new account.
    pub creating: bool,
    /// This session made the account: its first character into the game hears the intro.
    pub new_account: bool,
    key: Option<[u8; 32]>,
    pub error: String,
    notice: String,
    /// What the login server said: the account name and the world list.
    pub roster: Option<Roster>,
    /// The world chosen (index into the list), and the one the open connection is signed in to.
    pub world: usize,
    /// The world list's first row shown (UIA-15), and whether to bring the chosen row into
    /// view on the next frame (a new roster).
    world_top: usize,
    world_reveal: bool,
    linked_world: Option<usize>,
    pub last_world: String,
    status: Arc<Mutex<HashMap<String, Status>>>,
    polled: f64,
    pub chars: Vec<CharEntry>,
    slots: usize,
    picked: usize,
    delete_armed: Option<(usize, f64)>,
    /// The account's characters that died for good, newest first, and whether that list
    /// (the Graveyard) is open over the characters.
    pub fallen: Vec<lw_protocol::auth::FallenEntry>,
    pub graveyard_open: bool,
    pub new_class: u8,
    /// The new character is softcore (else permadeath).
    pub new_soft: bool,
    link: Option<net::Link>,
    waiting: Option<(Wait, f64)>,
    /// Signing in: the connection being made on its own thread (DNS, TCP, the WebSocket
    /// handshake and the login sent), so a slow network never freezes the screen.
    connecting: Option<Receiver<Result<net::Link, String>>>,
    /// Entering: the game (its world map) being built on its own thread from the welcome; the
    /// link waits here, its messages queued, until the game takes it.
    building: Option<(Receiver<Result<Game, String>>, net::Link)>,
    last_click: (i32, f64),
    pub auto: Option<Auto>,
    /// The character to pick when the roster arrives (the one just played).
    pub last_char: String,
    /// "Remember me": keep this account's login key (never the password) on this computer.
    pub remember: bool,
    /// The remembered key, while the password box is left empty.
    saved_key: Option<[u8; 32]>,
    /// Where the remembered key is kept.
    pub remember_file: Option<std::path::PathBuf>,
    pub space: Option<crate::space::Space>,
    /// Hopping worlds to join a friend: their name, the class to play if there is one, and
    /// whether a character has been picked for it yet.
    hop: Option<(String, u8, bool)>,
    rejoin: Option<Rejoin>,
    /// The last answer was one that trying again cannot change (a wrong key, another
    /// version, a kick): reconnecting stops.
    fatal: bool,
    /// Headless shots only (`--fixture longnames`): rosters get the longest names the rules
    /// allow on every character, a full set of slots and the longest world names.
    pub fixture: String,
}

impl Front {
    pub fn new(user: String, server: String, last_world: String) -> Front {
        let user_empty = user.is_empty();
        Front {
            screen: Screen::Login,
            focus: if user.is_empty() { 0 } else { 1 },
            user,
            pass: String::new(),
            confirm: String::new(),
            server,
            // No remembered username is a first launch: open on Create account (NPE-04).
            creating: user_empty,
            new_account: false,
            key: None,
            error: String::new(),
            notice: String::new(),
            roster: None,
            world: 0,
            linked_world: None,
            last_world,
            status: Arc::new(Mutex::new(HashMap::new())),
            polled: -100.0,
            chars: Vec::new(),
            slots: SLOTS,
            picked: 0,
            delete_armed: None,
            fallen: Vec::new(),
            graveyard_open: false,
            fixture: String::new(),
            world_top: 0,
            world_reveal: false,
            new_class: lw_shared::class::KNIGHT,
            new_soft: false,
            link: None,
            waiting: None,
            connecting: None,
            building: None,
            last_click: (-1, 0.0),
            auto: None,
            last_char: String::new(),
            remember: false,
            saved_key: None,
            remember_file: None,
            space: None,
            hop: None,
            rejoin: None,
            fatal: false,
        }
    }

    /// The name of the chosen world.
    pub fn worlds_name(&self) -> String {
        self.worlds().get(self.world).map_or_else(|| "the world".into(), |w| w.name.clone())
    }

    fn worlds(&self) -> &[WorldEntry] {
        self.roster.as_ref().map_or(&[], |r| &r.worlds)
    }

    fn address(&self, i: usize) -> String {
        self.worlds().get(i).map_or_else(|| self.server.clone(), |w| world_address(&w.address, &self.server))
    }

    /// Sign in to `addr` with the key, and wait for the roster.
    fn sign_in(&mut self, addr: &str, mode: u8, now: f64) {
        let Some(key) = self.key else { return };
        self.drop_link();
        self.linked_world = None;
        crate::boot::mark("connect: start");
        let (tx, rx) = channel();
        let (addr, user) = (addr.to_string(), self.user.clone());
        let job = move || {
            let link = net::connect(&addr).map(|mut link| {
                let mut b = Vec::new();
                encode_login(&mut b, mode, &user, &key);
                link.send(&b);
                link
            });
            let _ = tx.send(link);
        };
        if let Err(e) = std::thread::Builder::new().name("connect".into()).spawn(job) {
            self.error = e.to_string();
            return;
        }
        self.connecting = Some(rx);
        self.waiting = Some((Wait::Account, now));
    }

    /// Close the connection, and any being made or waiting for its game.
    fn drop_link(&mut self) {
        self.link = None;
        self.connecting = None;
        self.building = None;
    }

    /// Whether there is a connection, or one is being made.
    fn linking(&self) -> bool {
        self.link.is_some() || self.connecting.is_some()
    }

    fn submit_login(&mut self, now: f64) {
        crate::boot::mark("login clicked");
        self.error.clear();
        self.notice.clear();
        if !valid_name(&self.user) {
            self.error = account_message(ACC_BAD_NAME).into();
            return;
        }
        let remembered = self.saved_key.filter(|_| self.pass.is_empty() && !self.creating);
        if remembered.is_none() && self.pass.len() < MIN_PASSWORD {
            self.error = format!("Passwords are at least {MIN_PASSWORD} characters.");
            return;
        }
        if self.creating && self.pass != self.confirm {
            self.error = "The two passwords are not the same.".into();
            return;
        }
        self.key = Some(remembered.unwrap_or_else(|| login_key(&self.user, &self.pass)));
        // The password is not needed again: only the key is kept, until logging out.
        self.pass.clear();
        self.confirm.clear();
        self.roster = None;
        let mode = if self.auto.is_some() { LOGIN_ANY } else if self.creating { LOGIN_CREATE } else { LOGIN_SIGN_IN };
        let server = self.server.clone();
        self.sign_in(&server, mode, now);
        if !self.linking() {
            self.key = None;
        }
        self.new_account = mode == LOGIN_CREATE && self.linking() && self.error.is_empty();
    }

    /// Open the chosen world's character screen, signing in there if this connection is not.
    pub fn enter_world(&mut self, i: usize, now: f64) {
        self.error.clear();
        self.notice.clear();
        self.world = i;
        if self.linked_world == Some(i) && self.link.is_some() {
            self.screen = Screen::Characters;
            return;
        }
        let addr = self.address(i);
        self.sign_in(&addr, LOGIN_SIGN_IN, now);
    }

    /// Back from the game to the character screen of the same world.
    pub fn back_to_characters(&mut self, now: f64) {
        self.drop_link();
        self.linked_world = None;
        if self.key.is_some() {
            let w = self.world;
            self.enter_world(w, now);
            self.screen = Screen::Characters;
        } else {
            self.screen = Screen::Login;
        }
    }

    /// From the game to the character screen of the world named `name` (to join a friend).
    /// False if there is no such world in the list.
    pub fn switch_world(&mut self, name: &str, now: f64) -> bool {
        let Some(i) = self.worlds().iter().position(|w| w.name == name) else { return false };
        self.world = i;
        self.back_to_characters(now);
        true
    }

    /// From the game to a friend's world: sign in there, enter as a character of the same
    /// class (or the highest level one), and the game then teleports to the friend.
    pub fn hop_to(&mut self, world: &str, friend: &str, class: u8, now: f64) -> bool {
        if !self.switch_world(world, now) {
            self.error = format!("{world} is not in the world list.");
            return false;
        }
        self.hop = Some((friend.to_string(), class, false));
        self.notice = format!("Hopping to {world} to join {friend}...");
        true
    }

    /// The friend to teleport to, once in the world after a hop.
    pub fn take_hop(&mut self) -> Option<String> {
        self.hop.take().map(|h| h.0)
    }

    /// On the character screen after a hop: pick the character and go in.
    fn hop_in(&mut self, now: f64) {
        let Some((friend, class, false)) = self.hop.clone() else { return };
        if self.screen != Screen::Characters || self.waiting.is_some() || self.linked_world != Some(self.world) {
            return;
        }
        let pick = self.chars.iter().position(|c| c.class == class).or_else(|| (0..self.chars.len()).max_by_key(|&i| self.chars[i].level));
        match pick {
            Some(i) => {
                self.hop = Some((friend, class, true));
                self.picked = i;
                let ce = self.chars[i].clone();
                self.play(PLAY_EXISTING, ce.class, &ce.name, now);
            }
            None => {
                // No character here yet: make one, and the teleport still follows.
                self.hop = Some((friend.clone(), class, true));
                self.notice = format!("Make a character on {} to join {friend}.", self.worlds_name());
            }
        }
    }

    /// Whether a dropped game can be got back into without the player (signed in this session).
    pub fn can_rejoin(&self) -> bool {
        self.key.is_some() && self.roster.is_some()
    }

    /// The connection dropped in play: keep trying to sign in again and enter as the same
    /// character, for `REJOIN_SECS`, before going back to the login screen.
    pub fn reconnect(&mut self, name: &str, class: u8, now: f64) {
        self.drop_link();
        self.linked_world = None;
        self.waiting = None;
        self.hop = None;
        self.fatal = false;
        self.error.clear();
        self.notice.clear();
        self.last_char = name.to_string();
        self.screen = Screen::Characters;
        self.rejoin = Some(Rejoin { name: name.to_string(), class, since: now, next: now + 0.5, tries: 0, asked: false });
    }

    /// One frame of reconnecting: a calm card over the backdrop, and the next step.
    fn rejoining(&mut self, c: &mut Canvas, art: &Art, ev: &Events, now: f64) {
        let Some(r) = self.rejoin.as_mut() else { return };
        let waited = now - r.since;
        if self.fatal || (waited > REJOIN_SECS && self.waiting.is_none()) {
            let why = std::mem::take(&mut self.error);
            let fatal = self.fatal;
            self.rejoin = None;
            self.logout();
            self.error = if fatal && !why.is_empty() { why } else { "The connection to the server was lost. Log in again.".into() };
            return;
        }
        if self.waiting.is_none() {
            if !self.error.is_empty() || r.asked {
                // That try failed (no answer, refused for now, closed): again in a moment.
                self.error.clear();
                self.link = None;
                self.connecting = None;
                self.building = None;
                self.linked_world = None;
                r.asked = false;
                r.next = now + REJOIN_GAP;
            } else if self.link.is_some() && self.linked_world == Some(self.world) {
                r.asked = true;
                let (class, name) = (r.class, r.name.clone());
                self.play(PLAY_EXISTING, class, &name, now);
            } else if now >= r.next {
                r.tries += 1;
                r.next = now + REJOIN_GAP;
                let w = self.world;
                self.drop_link();
                self.enter_world(w, now);
            }
        }
        let (w, h) = (c.w as i32, c.h as i32);
        let (pw, ph) = (420, crate::ui::TITLE_H + 96 + crate::ui::ACTION_H);
        let (x, y) = ((w - pw) / 2, (h - ph) / 2);
        let close = crate::ui::window(c, art, ev, x, y, pw, ph, "Connection lost", crate::ui::ACCENT);
        let top = y + crate::ui::TITLE_H;
        let dots = ".".repeat(1 + (now * 2.0) as usize % 3);
        let line = format!("Reconnecting{dots}");
        c.text(&art.body, x + (pw - art.body.width("Reconnecting...")) / 2, top + 14, &line, FROST);
        let left = (REJOIN_SECS - waited).max(0.0).ceil() as u32;
        let sub = format!("{left} s left");
        c.text(&art.small, x + (pw - art.small.width(&sub)) / 2, top + 44, &sub, MUTE);
        let fy = y + ph - crate::ui::ACTION_H - 12;
        c.fill(x + 10, fy - 10, pw - 20, 1, LINE);
        if button(c, &art.small, ev, x + (pw - crate::ui::ACTION_W) / 2, fy, crate::ui::ACTION_W, crate::ui::ACTION_H, "Cancel", true) || close || ev.hit(KEY_ESC) {
            self.rejoin = None;
            self.logout();
        }
    }

    /// A calm (not error) line on the next screen shown.
    pub fn show_notice(&mut self, text: &str) {
        self.notice = text.to_string();
    }

    pub fn logout(&mut self) {
        self.hop = None;
        self.drop_link();
        self.linked_world = None;
        self.key = None;
        self.roster = None;
        self.chars.clear();
        self.pass.clear();
        self.confirm.clear();
        self.waiting = None;
        self.screen = Screen::Login;
        self.focus = if self.user.is_empty() { 0 } else { 1 };
    }

    fn play(&mut self, mode: u8, class: u8, name: &str, now: f64) {
        self.error.clear();
        self.notice.clear();
        if self.link.is_none() {
            // The connection dropped while choosing: sign in again first.
            let w = self.world;
            self.enter_world(w, now);
            self.error = "Reconnected. Choose again.".into();
            return;
        }
        let mut b = Vec::new();
        encode_play(&mut b, mode, class, name);
        if let Some(link) = &mut self.link {
            link.send(&b);
        }
        crate::boot::mark("play sent");
        // A new character takes the account's name (the server sees to that).
        self.last_char = if mode == PLAY_EXISTING { name.to_string() } else { self.chars.iter().find(|c| c.class == class).map_or_else(|| self.account(), |c| c.name.clone()) };
        self.waiting = Some((Wait::Welcome, now));
    }

    /// The account's name as it was made: every new character's name.
    fn account(&self) -> String {
        self.roster.as_ref().map_or_else(|| self.user.clone(), |r| r.account.clone())
    }

    fn take_roster(&mut self, mut r: Roster) {
        if self.fixture.split(',').any(|f| f == "longnames") {
            let c = r.chars.first().cloned().unwrap_or_default();
            r.chars = (0..r.slots as usize).map(|i| CharEntry { name: format!("W{}{:02}", "W".repeat(13), i), class: (i * 5 % lw_shared::class::CLASS_COUNT) as u8, level: 20, gold: u32::MAX, ..c.clone() }).collect();
            for w in &mut r.worlds {
                w.name = format!("{}{}", w.name, "W".repeat(48usize.saturating_sub(w.name.len())));
            }
        }
        // `--fixture worlds=N`: the list holds N worlds (copies of the first, display only).
        if let Some(n) = self.fixture.split(',').find_map(|f| f.strip_prefix("worlds=")?.parse::<usize>().ok()) {
            if let Some(first) = r.worlds.first().cloned() {
                r.worlds = (0..n.min(64)).map(|k| WorldEntry { name: format!("{} {}", first.name, k + 1), ..first.clone() }).collect();
            }
        }
        self.world_reveal = true;
        self.chars = r.chars.clone();
        self.fallen = r.fallen.clone();
        self.slots = r.slots as usize;
        self.picked = self.chars.iter().position(|c| c.name == self.last_char).unwrap_or(0).min(self.chars.len().saturating_sub(1));
        // The first roster (from the login server) carries the world list; keep it.
        if self.roster.is_none() {
            self.keep_remembered();
            let here = r.here as usize;
            self.world = r.worlds.iter().position(|w| w.name == self.last_world).unwrap_or(here.min(r.worlds.len().saturating_sub(1)));
            if (here) < r.worlds.len() {
                self.linked_world = Some(here);
            }
            self.roster = Some(r);
            self.screen = Screen::Worlds;
        } else {
            self.linked_world = Some(self.world);
            if self.screen != Screen::Create || self.chars.len() >= self.slots {
                self.screen = Screen::Characters;
            }
        }
    }

    /// Read what the server said. Returns the game once the welcome has arrived.
    fn receive(&mut self, art: &Art, now: f64) -> Option<(Game, net::Link)> {
        let content = &art.content;
        if let Some(rx) = &self.connecting {
            match rx.try_recv() {
                Ok(Ok(link)) => {
                    crate::boot::mark("connect: handshake done");
                    self.connecting = None;
                    self.link = Some(link);
                    // The wait for an answer starts now that the request is out.
                    self.waiting = self.waiting.map(|(w, _)| (w, now));
                }
                // Still connecting (it gives up by itself within a few seconds).
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                done => {
                    self.connecting = None;
                    self.waiting = None;
                    self.error = match done {
                        Ok(Err(e)) => e,
                        _ => "The game server is not answering. Try again in a moment.".into(),
                    };
                    // A sign-in that never reached the server keeps nothing.
                    if self.roster.is_none() {
                        self.key = None;
                        self.new_account = false;
                    }
                    return None;
                }
            }
        }
        if let Some((rx, _)) = &self.building {
            let built = match rx.try_recv() {
                Err(std::sync::mpsc::TryRecvError::Empty) => return None,
                Ok(r) => r,
                Err(_) => Err("The world could not be built. Try again.".to_string()),
            };
            let (_, link) = self.building.take()?;
            self.waiting = None;
            crate::boot::mark("game built");
            return match built {
                Ok(g) => Some((g, link)),
                Err(e) => {
                    self.error = e;
                    None
                }
            };
        }
        let (wait, since) = self.waiting?;
        loop {
            let msg = match self.link.as_ref().map(|l| l.rx.try_recv()) {
                Some(Ok(m)) => m,
                Some(Err(std::sync::mpsc::TryRecvError::Empty)) => {
                    if now - since > 8.0 {
                        self.error = "The server did not answer.".into();
                        self.waiting = None;
                        self.drop_link();
                    }
                    return None;
                }
                _ => net::Msg::Closed,
            };
            match msg {
                net::Msg::Data(b, _) if b.first() == Some(&S_ACCOUNT) => {
                    self.waiting = None;
                    let code = b.get(1).copied().unwrap_or(ACC_VERSION);
                    match Roster::decode(&b[2..]) {
                        Some(r) => {
                            crate::boot::mark("roster received");
                            self.take_roster(r);
                            if code == ACC_DELETED {
                                self.notice = account_message(code).into();
                            } else if code != ACC_OK {
                                self.error = account_message(code).into();
                            }
                        }
                        None => {
                            // A refused sign-in: back to the login screen, key forgotten.
                            self.error = account_message(code).into();
                            self.fatal = true;
                            if wait == Wait::Account && self.roster.is_none() {
                                if code == ACC_WRONG && self.saved_key.is_some() {
                                    // The remembered key no longer works: forget it.
                                    self.saved_key = None;
                                    self.forget_remembered();
                                }
                                self.key = None;
                                self.drop_link();
                                self.screen = Screen::Login;
                                self.focus = 1;
                            }
                        }
                    }
                    return None;
                }
                net::Msg::Data(b, _) if b.first() == Some(&S_WELCOME) && wait == Wait::Welcome => {
                    let link = self.link.take()?;
                    self.linked_world = None;
                    crate::boot::mark("welcome received");
                    // The world map takes a second or more to make: on its own thread, while
                    // "Entering the world..." stays up and the screen keeps drawing. What the
                    // server sends meanwhile waits in the link for the game.
                    let (tx, rx) = channel();
                    let (name, content) = (self.last_char.clone(), content.clone());
                    match std::thread::Builder::new().name("world map".into()).spawn(move || {
                        let _ = tx.send(Game::new(&b, &name, content));
                    }) {
                        Ok(_) => {
                            self.building = Some((rx, link));
                            return None;
                        }
                        Err(e) => {
                            self.waiting = None;
                            self.error = e.to_string();
                            return None;
                        }
                    }
                }
                net::Msg::Data(b, _) if b.first() == Some(&S_REFUSED) => {
                    self.waiting = None;
                    self.fatal = matches!(b.get(1), Some(&REFUSED_VERSION | &REFUSED_KICKED | &REFUSED_REPLACED));
                    self.error = match b.get(1) {
                        Some(&REFUSED_FULL) => "The world is full.",
                        Some(&REFUSED_ONLINE) => "That character is already in the world. Try again in a moment.",
                        Some(&REFUSED_BUSY) => "The server is too busy to take logins right now.",
                        _ => "The server refused: this client and the server are different versions.",
                    }
                    .into();
                    return None;
                }
                net::Msg::Data(..) => {}
                net::Msg::Closed => {
                    self.waiting = None;
                    self.drop_link();
                    self.linked_world = None;
                    if self.error.is_empty() {
                        self.error = "The server closed the connection.".into();
                    }
                    return None;
                }
            }
        }
    }

    /// Ask every listed world how full it is, on a thread of its own. Every five seconds while
    /// the world screen is up.
    fn poll(&mut self, now: f64) {
        if now - self.polled < 5.0 {
            return;
        }
        self.polled = now;
        let addrs: Vec<String> = (0..self.worlds().len()).map(|i| self.address(i)).collect();
        let out = self.status.clone();
        std::thread::spawn(move || {
            for a in addrs {
                let s = probe(&a);
                out.lock().unwrap().insert(a, s);
            }
        });
    }

    /// One frame of whichever screen is up. Returns the game once a character is in the world.
    pub fn frame(&mut self, c: &mut Canvas, art: &Art, ev: &Events, now: f64) -> Option<(Game, net::Link)> {
        match &mut self.space {
            Some(space) => space.draw(c, now),
            None => backdrop(c, art, now),
        }
        let entered = self.receive(art, now);
        if entered.is_some() {
            self.rejoin = None;
            return entered;
        }
        if self.rejoin.is_some() {
            self.rejoining(c, art, ev, now);
            return None;
        }
        self.automate(now);
        self.hop_in(now);
        match self.screen {
            Screen::Login => self.login_screen(c, art, ev, now),
            Screen::Worlds => self.world_screen(c, art, ev, now),
            Screen::Characters => self.char_screen(c, art, ev, now),
            Screen::Create => self.create_screen(c, art, ev, now),
        }
        None
    }

    /// A screen's primary action. While an answer is awaited it says so in its own place
    /// ("Entering world...") instead of a box drawn over it (UX-126, Austin 2026-12-18: the
    /// popup covered Play; no window over another).
    #[allow(clippy::too_many_arguments)]
    fn cta(&self, c: &mut Canvas, art: &Art, ev: &Events, x: i32, y: i32, w: i32, h: i32, label: &str, ready: bool) -> bool {
        let busy = match self.waiting.map(|w| w.0) {
            Some(Wait::Welcome) => Some("Entering world..."),
            Some(Wait::Account) => Some("Connecting..."),
            Some(Wait::Roster) => Some("Please wait..."),
            None => None,
        };
        match busy {
            Some(t) => {
                skin::get().frame(c, skin::Frame::ButtonPrimary, x, y, w, h);
                c.text(&art.body, x + (w - art.body.width(t)) / 2, y + (h - art.body.line) / 2, t, RESIN);
                false
            }
            None => crate::ui::button_primary(c, &art.body, ev, x, y, w, h, label, ready),
        }
    }

    fn automate(&mut self, now: f64) {
        let Some(auto) = &self.auto else { return };
        if self.waiting.is_some() || auto.stop == Some(self.screen) {
            return;
        }
        if !self.error.is_empty() {
            eprintln!("{}", self.error);
            std::process::exit(1);
        }
        let (name, class, world) = (auto.name.clone(), auto.class, auto.world);
        match self.screen {
            Screen::Login => {
                self.pass = if self.pass.is_empty() { "tester-pass".into() } else { self.pass.clone() };
                self.submit_login(now);
            }
            Screen::Worlds => {
                let w = world.unwrap_or(self.world).min(self.worlds().len().saturating_sub(1));
                self.enter_world(w, now);
            }
            Screen::Characters | Screen::Create => {
                if auto.stop == Some(Screen::Create) {
                    self.screen = Screen::Create;
                    // `--class N` with `--stop create` shows that class's card (UI checks).
                    if playable(class) {
                        self.new_class = class;
                    }
                    return;
                }
                let class = if playable(class) { class } else { lw_shared::class::KNIGHT };
                self.play(PLAY_ANY, class, &name, now);
            }
        }
    }

    /// A mask over the remembered key, so the file is not the key in plain sight. This keeps
    /// casual eyes off it; it is not a lock against someone with the file and this code.
    fn pad(user: &str) -> [u8; 32] {
        let host = std::env::var("COMPUTERNAME").or_else(|_| std::env::var("HOSTNAME")).unwrap_or_default();
        sha256(format!("lotl-remember:{}:{host}", user.to_ascii_lowercase()).as_bytes())
    }

    /// Read the remembered sign-in, if there is one (for this username, when one is typed).
    pub fn load_remembered(&mut self) {
        let Some(text) = self.remember_file.as_ref().and_then(|p| std::fs::read_to_string(p).ok()) else { return };
        let mut lines = text.lines().map(str::trim);
        let (Some(user), Some(masked)) = (lines.next(), lines.next().and_then(unhex)) else { return };
        if masked.len() != 32 || !valid_name(user) || (!self.user.is_empty() && !self.user.eq_ignore_ascii_case(user)) {
            return;
        }
        let pad = Self::pad(user);
        self.user = user.to_string();
        self.saved_key = Some(std::array::from_fn(|i| masked[i] ^ pad[i]));
        self.remember = true;
        self.focus = 1;
    }

    /// After a good sign-in: keep the key if "Remember me" is ticked, otherwise forget it.
    fn keep_remembered(&mut self) {
        match (self.remember, self.key, &self.remember_file) {
            (true, Some(key), Some(path)) => {
                let pad = Self::pad(&self.user);
                let masked: Vec<u8> = key.iter().zip(pad).map(|(k, p)| k ^ p).collect();
                let _ = std::fs::write(path, format!("{}\n{}\n", self.user, hex(&masked)));
                self.saved_key = Some(key);
            }
            _ => {
                self.saved_key = None;
                self.forget_remembered();
            }
        }
    }

    fn forget_remembered(&self) {
        if let Some(p) = &self.remember_file {
            let _ = std::fs::remove_file(p);
        }
    }

    fn double(&mut self, id: i32, now: f64) -> bool {
        let twice = self.last_click.0 == id && now - self.last_click.1 < 0.4;
        self.last_click = (id, now);
        twice
    }

    // ---- Sign in --------------------------------------------------------------------------

    fn login_screen(&mut self, c: &mut Canvas, art: &Art, ev: &Events, now: f64) {
        let (w, h) = (c.w as i32, c.h as i32);
        let (pw, ph) = (440, if self.creating { 420 } else { 350 });
        let (px, py) = ((w - pw) / 2, ((h - ph) / 2 + 40).max(150));
        title(c, art, w / 2, py - 128, now);
        skin::panel(c, px, py, pw, ph);

        // Two tabs: sign in, or make an account. Equal-width toggles inset inside the panel's
        // rounded frame (UX-123: no square fill over the frame, no underline).
        let (tx0, tw) = (px + 30, (pw - 60 - ui::SP_S) / 2);
        for (i, label) in ["Sign in", "Create account"].iter().enumerate() {
            let tx = tx0 + i as i32 * (tw + ui::SP_S);
            let on = self.creating == (i == 1);
            if ui::toggle(c, &art.body, ev, tx, py + 16, tw, 34, label, on, true) && !on {
                self.creating = i == 1;
                self.error.clear();
                self.focus = if self.user.is_empty() || self.creating { 0 } else { 1 };
            }
        }

        // The server's address is built into the game: there is no field for it.
        let fields: Vec<u8> = if self.creating { vec![0, 1, 2] } else { vec![0, 1] };
        if ev.hit(KEY_TAB) {
            let at = fields.iter().position(|&f| f == self.focus).unwrap_or(0);
            self.focus = fields[(at + 1) % fields.len()];
        }
        let (user_before, pass_before) = (self.user.clone(), self.pass.is_empty());
        let target = match self.focus {
            0 => &mut self.user,
            1 => &mut self.pass,
            _ => &mut self.confirm,
        };
        let limit = [16, MAX_PASSWORD, MAX_PASSWORD][self.focus.min(2) as usize];
        for &ch in &ev.text {
            let ok = match self.focus {
                0 => ch.is_ascii_alphanumeric() || ch == '_' || ch == '-',
                1 | 2 => ch.is_ascii_graphic() || ch == ' ',
                _ => ch.is_ascii_graphic(),
            };
            if ok && target.len() < limit {
                target.push(ch);
            }
        }
        if ev.hit(KEY_BACK) {
            target.pop();
        }
        // Typing a different name, or clearing the remembered password, forgets the key.
        if self.saved_key.is_some() && (self.user != user_before || (self.focus == 1 && pass_before && ev.hit(KEY_BACK))) {
            self.saved_key = None;
        }
        let (fx, fw) = (px + 30, pw - 60);
        let mut y = py + 66;
        let stars = |s: &str| "*".repeat(s.len());
        for f in fields {
            let (label, value) = match f {
                0 => ("Username", self.user.clone()),
                // A remembered password shows as dots until something is typed over it.
                1 if self.pass.is_empty() && self.saved_key.is_some() && !self.creating => ("Password", "********".to_string()),
                1 => ("Password", stars(&self.pass)),
                _ => ("Confirm password", stars(&self.confirm)),
            };
            if ui::field(c, art, ev, fx, y, fw, label, &value, self.focus == f, now) {
                self.focus = f;
            }
            y += 70;
        }
        // Remember me: a box to tick.
        let hot = inside(ev, fx, y - 4, 160, 24);
        c.fill(fx, y, 16, 16, 0x060B11);
        c.outline(fx, y, 16, 16, if hot { ACCENT } else { MUTE });
        if self.remember {
            c.fill(fx + 4, y + 4, 8, 8, ACCENT);
        }
        c.text(&art.small, fx + 24, y, "Remember me", if hot { FROST } else { SOFT });
        if hot && ev.click {
            self.remember = !self.remember;
        }
        y += 26;
        let has_pass = !self.pass.is_empty() || (self.saved_key.is_some() && !self.creating);
        let ready = !self.user.is_empty() && has_pass && self.waiting.is_none();
        let label = if self.creating { "Create account" } else { "Sign in" };
        if self.cta(c, art, ev, fx, y + 4, fw, 46, label, ready) || (ready && ev.hit(KEY_ENTER)) {
            self.submit_login(now);
        }
        if self.creating {
            for (k, note) in create_notes().iter().enumerate() {
                c.text(&art.small, px + (pw - art.small.width(note)) / 2, y + 60 + k as i32 * (art.small.line + 2), note, MUTE);
            }
        }
        message(c, art, w / 2, py + ph + 16, &self.error, &self.notice);
        // DIST-05: which build this is, so a tester can say it in a bug report.
        let build = build_label();
        c.text(&art.small, w - art.small.width(&build) - 12, h - art.small.line - 8, &build, ui::DIM);
    }

    // ---- Worlds ---------------------------------------------------------------------------

    fn world_screen(&mut self, c: &mut Canvas, art: &Art, ev: &Events, now: f64) {
        self.poll(now);
        let (w, h) = (c.w as i32, c.h as i32);
        let account = self.roster.as_ref().map_or(String::new(), |r| r.account.clone());
        header(c, art, w, "CHOOSE A WORLD", &format!("Signed in as {account}"));
        if button(c, &art.body, ev, w - 22 - NAV_W, 22, NAV_W, NAV_H, "Log out", true) {
            self.logout();
            return;
        }
        let (lw, lx) = (680.min(w - 40), (w - 680.min(w - 40)) / 2);
        let (top, bottom) = (110, h - 96);
        skin::panel(c, lx, top, lw, bottom - top);
        // Column heads.
        let cols = [(lx + 44, "World"), (lx + lw - 286, "Players"), (lx + lw - 110, "Ping")];
        for (x, t) in cols {
            c.text(&art.small, x, top + 10, t, MUTE);
        }
        c.fill(lx + 1, top + 32, lw - 2, 1, LINE);

        // One row per world, named for its region (US North East 1, ...). No headings, no notes.
        let status = self.status.lock().unwrap().clone();
        let mut y = top + 40;
        let mut enter = None;
        // UIA-15: as many rows as fit; past that the list scrolls (wheel over it, or its bar).
        let total = self.worlds().len();
        let (shown, max_top) = world_rows(bottom - top, total);
        if self.world_reveal {
            self.world_top = self.world_top.min(self.world).max((self.world + 1).saturating_sub(shown));
            self.world_reveal = false;
        }
        if ev.wheel != 0 && inside(ev, lx, top, lw, bottom - top) {
            self.world_top = (self.world_top as i32 - ev.wheel.signum()).max(0) as usize;
        }
        self.world_top = self.world_top.min(max_top);
        let row_w = lw - 16 - if max_top > 0 { 14 } else { 0 };
        if max_top > 0 {
            let bh = shown as i32 * 50 - 6;
            self.world_top = crate::ui::scroll_bar(c, ev, 0x3011D, lx + lw - 16, y, 6, bh, self.world_top as i32, max_top as i32, shown as i32, total as i32, true) as usize;
        }
        for i in self.world_top..(self.world_top + shown).min(total) {
            let wd = self.worlds()[i].clone();
            let st = status.get(&self.address(i)).copied();
            let chosen = self.world == i;
            let hot = inside(ev, lx + 8, y, row_w, 44);
            c.fill(lx + 8, y, row_w, 44, if chosen { 0x10263A } else if hot { 0x0D1823 } else { 0x081019 });
            if chosen {
                c.outline(lx + 8, y, row_w, 44, ACCENT);
            }
            // A light: green when the world answers, red when it does not, grey until known.
            let light = match st {
                Some(s) if s.online => HAZE,
                Some(_) => EMBER,
                None => MUTE,
            };
            c.disc((lx + 30) as f32, (y + 22) as f32, 5.0, light, 256);
            // The name stops short of the Players column (PRR-005 UIA-01: a long name ran
            // under the bar and the ping and out of the row).
            let last = wd.name == self.last_world;
            let room = lw - 286 - 44 - 16 - if last { art.small.width("last played") + 12 } else { 0 };
            let nw = c.text(&art.body, lx + 44, y + 12, &crate::ui::clip_text(&art.body, &wd.name, room), if chosen { FROST } else { SOFT });
            if last {
                c.text(&art.small, lx + 56 + nw, y + 15, "last played", MUTE);
            }
            // Everyone in the world (players and residents) against what it holds, as a bar.
            let (bx, bw) = (lx + lw - 286, 150);
            match st {
                Some(s) if s.online => {
                    c.fill(bx, y + 26, bw, 6, 0x060B11);
                    let fill = (bw as u64 * s.players.min(s.cap) as u64 / s.cap.max(1) as u64) as i32;
                    let col = if s.players * 10 >= s.cap * 9 { EMBER } else if s.players * 2 >= s.cap { RESIN } else { HAZE };
                    c.fill(bx, y + 26, fill.max(if s.players > 0 { 2 } else { 0 }), 6, col);
                    c.text(&art.small, bx, y + 6, &format!("{} / {}", s.players, s.cap), SOFT);
                    let ping = format!("{} ms", s.ping_ms);
                    c.text(&art.small, lx + lw - 110, y + 14, &ping, if s.ping_ms < 80 { HAZE } else if s.ping_ms < 200 { RESIN } else { EMBER });
                }
                Some(_) => {
                    c.text(&art.small, bx, y + 14, "Offline", EMBER);
                }
                None => {
                    c.text(&art.small, bx, y + 14, "...", MUTE);
                }
            }
            if hot && ev.click {
                self.world = i;
                if self.double(i as i32, now) {
                    enter = Some(i);
                }
            }
            y += 50;
        }
        if self.worlds().is_empty() {
            c.text(&art.body, lx + 30, top + 60, "This server lists no worlds.", MUTE);
        }
        if ev.hit(KEY_ENTER) && !self.worlds().is_empty() {
            enter = Some(self.world);
        }
        if ev.hit(KEY_ESC) {
            self.logout();
            return;
        }
        let ready = self.waiting.is_none() && self.world < self.worlds().len();
        if self.cta(c, art, ev, w / 2 - CTA_W / 2, h - 80, CTA_W, CTA_H, "Enter world", ready) {
            enter = Some(self.world);
        }
        if button(c, &art.body, ev, w / 2 + CTA_W / 2 + SIDE_GAP, h - 80, NAV_W, CTA_H, "Refresh", true) {
            self.polled = -100.0;
        }
        if let (Some(i), true) = (enter, ready) {
            self.enter_world(i, now);
        }
        message(c, art, w / 2, h - 26, &self.error, &self.notice);
    }

    // ---- Characters -----------------------------------------------------------------------

    fn char_screen(&mut self, c: &mut Canvas, art: &Art, ev: &Events, now: f64) {
        let (w, h) = (c.w as i32, c.h as i32);
        let world = self.worlds().get(self.world).map_or("World".to_string(), |w| w.name.clone());
        header(c, art, w, "CHOOSE A CHARACTER", &format!("{world}  -  {} of {} slots used", self.chars.len(), self.slots));
        if button(c, &art.body, ev, 22, 22, NAV_W, NAV_H, "Worlds", self.waiting.is_none()) || (ev.hit(KEY_ESC) && self.waiting.is_none() && !self.graveyard_open) {
            self.screen = Screen::Worlds;
            self.hop = None;
            self.error.clear();
            self.notice.clear();
            return;
        }
        if button(c, &art.body, ev, w - 22 - NAV_W, 22, NAV_W, NAV_H, "Log out", true) {
            self.logout();
            return;
        }
        let label = if self.fallen.is_empty() { "Graveyard".to_string() } else { format!("Graveyard ({})", self.fallen.len()) };
        if button(c, &art.body, ev, w - 22 - 2 * NAV_W - 10, 22, NAV_W, NAV_H, &label, true) {
            self.graveyard_open = !self.graveyard_open;
        }
        if self.graveyard_open {
            self.graveyard(c, art, ev);
            return;
        }
        let cols = 4;
        let rows = (self.slots as i32 + cols - 1) / cols;
        // Play and Delete sit a full step (SP_L) under the grid; the cards give up height on short
        // windows rather than run into them.
        let by = h - CTA_H - crate::ui::SP_L;
        let room = by - crate::ui::SP_L - 122;
        let gap = 12;
        let (cw, ch) = (((w - 80 - (cols - 1) * 14) / cols).min(230), ((room - (rows - 1) * gap) / rows.max(1)).clamp(200, 234));
        let x0 = (w - (cols * cw + (cols - 1) * gap)) / 2;
        let y0 = 122 + ((room - rows * (ch + gap) + gap) / 2).max(0);
        let mut play = None;
        let mut tip = None;
        for slot in 0..self.slots {
            let (x, y) = (x0 + (slot as i32 % cols) * (cw + gap), y0 + (slot as i32 / cols) * (ch + gap));
            let hot = inside(ev, x, y, cw, ch);
            match self.chars.get(slot).cloned() {
                Some(ce) => {
                    let chosen = self.picked == slot;
                    let col = CLASS_COLOR[ce.class as usize % CLASS_COLOR.len()];
                    c.panel(x, y, cw, ch, if chosen { 0x10202E } else { PANEL }, if chosen { col } else if hot { MUTE } else { LINE });
                    if chosen {
                        c.fill(x, y, cw, 3, col);
                    }
                    // Centred inside the card above its name (UX-125).
                    ui::portrait(c, art, art.class_skin(ce.class), if chosen { RUN } else { IDLE }, At::Time(now + slot as f64 * 0.37), x + 12, y + 10, cw - 24, 124, 66, true);
                    // Every character carries the account's name, so the card leads with the class.
                    let cname = class(ce.class).name;
                    c.text(&art.body, x + (cw - art.body.width(cname)) / 2, y + 140, cname, col);
                    let mode = if ce.mode & 1 != 0 { "Softcore" } else { "Permadeath" };
                    let what = if ce.name.eq_ignore_ascii_case(&self.account()) { format!("Level {}  -  {mode}", ce.level) } else {
                        // The name gives way so the line stays inside its card (PRR-005 UIA-02).
                        let rest = art.small.width(&format!("Level {}  -    -  {mode}", ce.level));
                        format!("Level {}  -  {}  -  {mode}", ce.level, ui::clip_text(&art.small, &ce.name, cw - 16 - rest))
                    };
                    c.text(&art.small, x + (cw - art.small.width(&what)) / 2, y + 164, &what, SOFT);
                    // Everything it wears, one icon a slot side by side (weapon, ability, armour,
                    // ring); the mouse over one shows its tooltip (UX-124, Austin 2026-12-18).
                    // A roster from an older server has only the weapon.
                    let gear = if ce.gear == [0; 4] { [ce.weapon, 0, 0, 0] } else { ce.gear };
                    let (gs, gg) = (36, crate::ui::SP_S);
                    let gx = x + (cw - (4 * gs + 3 * gg)) / 2;
                    for (k, &code) in gear.iter().enumerate() {
                        let sx = gx + k as i32 * (gs + gg);
                        let over = inside(ev, sx, y + 186, gs, gs);
                        skin::slot(c, sx, y + 186, gs, gs, over && code != 0);
                        if let Some(sprite) = (code != 0).then(|| art.icon(code)).flatten() {
                            c.blit_scaled(sprite, sx + gs / 2, y + 186 + gs / 2, 30.0 / crate::assets::ICON_FIT as f32, &Look::PLAIN);
                        }
                        if over && code != 0 {
                            let ctx = crate::ui::TipCtx { game: None, content: &art.content, class: ce.class, equip: gear, elixirs: None };
                            tip = crate::ui::item_tip_in(&ctx, code);
                        }
                    }
                    if hot && ev.click {
                        self.picked = slot;
                        self.delete_armed = None;
                        if self.double(100 + slot as i32, now) {
                            play = Some(slot);
                        }
                    }
                }
                None if slot == self.chars.len() => {
                    // The first free slot makes a new character.
                    c.panel(x, y, cw, ch, if hot { 0x0E1B27 } else { 0x070D13 }, if hot { ACCENT } else { LINE });
                    let (mx, my) = (x + cw / 2, y + 100);
                    c.disc(mx as f32, my as f32, 31.0, if hot { ACCENT } else { MUTE }, 256);
                    c.disc(mx as f32, my as f32, 29.0, if hot { 0x0E1B27 } else { 0x070D13 }, 256);
                    c.fill(mx - 12, my - 1, 24, 3, if hot { ACCENT } else { MUTE });
                    c.fill(mx - 1, my - 12, 3, 24, if hot { ACCENT } else { MUTE });
                    let t = "New character";
                    c.text(&art.body, x + (cw - art.body.width(t)) / 2, y + 150, t, if hot { FROST } else { SOFT });
                    if hot && ev.click {
                        self.open_create();
                    }
                }
                None => {
                    c.shade(x, y, cw, ch, 0x05090E, 200);
                    c.outline(x, y, cw, ch, 0x111C27);
                    let t = "Empty slot";
                    c.text(&art.small, x + (cw - art.small.width(t)) / 2, y + ch / 2 - 8, t, crate::ui::DIM);
                }
            }
        }
        if self.chars.is_empty() {
            let t = "No characters yet";
            c.text(&art.body, (w - art.body.width(t)) / 2, y0 - 30, t, SOFT);
        }
        let some = !self.chars.is_empty() && self.waiting.is_none();
        if self.cta(c, art, ev, w / 2 - CTA_W / 2, by, CTA_W, CTA_H, "Play", some) || (some && ev.hit(KEY_ENTER)) {
            play = Some(self.picked);
        }
        // Deleting takes two clicks, the second within four seconds.
        let armed = self.delete_armed.filter(|&(s, t)| s == self.picked && now - t < 4.0).is_some();
        let label = if armed { "Confirm delete" } else { "Delete" };
        // Same height, font and baseline as Play, set well apart from it (REV-015).
        let dx = w / 2 + CTA_W / 2 + SIDE_GAP;
        if button(c, &art.body, ev, dx, by, NAV_W, CTA_H, label, some) {
            if armed {
                let ce = self.chars[self.picked].clone();
                let mut b = Vec::new();
                encode_delete(&mut b, ce.class, &ce.name);
                if let Some(link) = &mut self.link {
                    link.send(&b);
                    self.waiting = Some((Wait::Roster, now));
                }
                self.delete_armed = None;
            } else {
                self.delete_armed = Some((self.picked, now));
            }
        }
        if armed {
            c.outline(dx, by, NAV_W, CTA_H, EMBER);
            let t = "Click again to delete";
            c.text(&art.small, dx + (NAV_W - art.small.width(t)) / 2, by + CTA_H + 4, t, EMBER);
        }
        if let Some(slot) = play.filter(|_| self.waiting.is_none()) {
            if let Some(ce) = self.chars.get(slot).cloned() {
                self.picked = slot;
                self.play(PLAY_EXISTING, ce.class, &ce.name, now);
            }
        }
        message(c, art, w / 2, h - 26, &self.error, &self.notice);
        if let Some(t) = &tip {
            crate::ui::draw_tip_at(c, art, t, ev.mouse);
        }
    }

    /// The Graveyard: the account's characters that died for good.
    fn graveyard(&mut self, c: &mut Canvas, art: &Art, ev: &Events) {
        let (w, h) = (c.w as i32, c.h as i32);
        let (pw, ph) = (720.min(w - 40), (h - 200).max(240));
        let (px, py) = ((w - pw) / 2, 100);
        let close = crate::ui::window(c, art, ev, px, py, pw, ph, "Graveyard", EMBER);
        let row_h = 34;
        let mut y = py + crate::ui::TITLE_H + 14;
        if self.fallen.is_empty() {
            let t = "Nobody rests here yet";
            c.text(&art.body, px + (pw - art.body.width(t)) / 2, py + ph / 2 - 10, t, MUTE);
        }
        let cols = [16, 190, 270, 370, 470, 560];
        for (i, head) in ["Class", "Level", "Prestige", "Elixirs", "Kills", "Fell in"].iter().enumerate() {
            if !self.fallen.is_empty() {
                c.text(&art.small, px + cols[i], y, head, MUTE);
            }
        }
        y += 24;
        for f in self.fallen.iter().take(((ph - 120) / row_h).max(1) as usize) {
            c.fill(px + 10, y - 4, pw - 20, 1, LINE);
            let col = CLASS_COLOR[f.class as usize % CLASS_COLOR.len()];
            c.text(&art.body, px + cols[0], y + 2, class(f.class).name, col);
            for (i, v) in [f.level.to_string(), f.prestige.to_string(), f.elixirs.to_string(), f.kills.to_string()].iter().enumerate() {
                c.text(&art.small, px + cols[i + 1], y + 6, v, FROST);
            }
            let when = days_ago(f.when);
            c.text(&art.small, px + cols[5], y + 6, &clip(art, &format!("{}, {when}", f.place), pw - cols[5] - 16), SOFT);
            y += row_h;
        }
        if close || ev.hit(KEY_ESC) {
            self.graveyard_open = false;
        }
    }

    fn open_create(&mut self) {
        self.screen = Screen::Create;
        self.error.clear();
        self.notice.clear();
        // Start on a class the account does not have here yet.
        if self.chars.iter().any(|c| c.class == self.new_class) {
            if let Some(&free) = PLAYABLE.iter().find(|&&k| !self.chars.iter().any(|c| c.class == k)) {
                self.new_class = free;
            }
        }
    }

    // ---- A new character ------------------------------------------------------------------

    fn create_screen(&mut self, c: &mut Canvas, art: &Art, ev: &Events, now: f64) {
        let (w, h) = (c.w as i32, c.h as i32);
        let world = self.worlds().get(self.world).map_or("World".to_string(), |w| w.name.clone());
        header(c, art, w, "NEW CHARACTER", &format!("{} on {world}", self.account()));
        if button(c, &art.body, ev, 22, 22, NAV_W, NAV_H, "Back", self.waiting.is_none()) || (ev.hit(KEY_ESC) && self.waiting.is_none()) {
            self.screen = Screen::Characters;
            self.error.clear();
            return;
        }
        // Centred in the room under the header like the character grid (PRR-005 UIA-12: on
        // tall 1x screens it hung from the top with half the screen empty under it). The block
        // is the 400-row grid, the mode toggle and line, the button and its note: 546 rows.
        let top = 110 + ((h - 30 - 110 - 546) / 2).max(0);
        ui::class_cards(c, art, ev, &mut self.new_class, top, now);
        // One character of each class per world: they all go by the account's name.
        let owned = self.chars.iter().any(|ch| ch.class == self.new_class);
        let ready = !owned && self.waiting.is_none() && playable(self.new_class);
        let by = (top + 412).min(h - 80);
        // Permadeath or softcore: chosen here, changed once per account at the Fatekeeper.
        let my = by;
        for (k, (label, soft)) in [("Permadeath", false), ("Softcore", true)].into_iter().enumerate() {
            let bx = w / 2 - 130 + k as i32 * 134;
            let on = self.new_soft == soft;
            if ui::toggle(c, &art.small, ev, bx, my, 126, 28, label, on, self.waiting.is_none()) {
                self.new_soft = soft;
            }
        }
        let what = mode_line(self.new_soft);
        // A dark plate behind it: the backdrop is busy (checklist 3.5).
        let ww = art.small.width(what) + 20;
        c.shade(w / 2 - ww / 2, my + 31, ww, art.small.line + 6, 0x000000, 150);
        c.text(&art.small, w / 2 - art.small.width(what) / 2, my + 34, what, SOFT);
        if self.cta(c, art, ev, w / 2 - CTA_W / 2, by + 58, CTA_W, CTA_H, "Create and play", ready) || (ready && ev.hit(KEY_ENTER)) {
            let (class, name) = (self.new_class, self.account());
            self.play(if self.new_soft { PLAY_NEW_SOFT } else { PLAY_NEW }, class, &name, now);
        }
        let note = if owned { format!("You already have a {} on {world}.", class(self.new_class).name) } else { String::new() };
        message(c, art, w / 2, by + 58 + CTA_H + 14, if self.error.is_empty() { &note } else { &self.error }, &self.notice);
        let _ = now;
    }
}

/// Front screens: one size for the top-bar buttons and the secondary actions, one for the
/// primary action at the foot (REV-013).
const NAV_W: i32 = 150;
const NAV_H: i32 = 34;
const CTA_W: i32 = 260;
const CTA_H: i32 = 46;
/// The space between the primary action and a secondary one beside it.
const SIDE_GAP: i32 = crate::ui::SP_XL;

/// Ask a world's `/status` how many players it has, and time the answer.
pub fn probe(addr: &str) -> Status {
    use std::io::{Read, Write};
    use std::net::{TcpStream, ToSocketAddrs};
    use std::time::{Duration, Instant};
    let t = Instant::now();
    let Some(sa) = addr.to_socket_addrs().ok().and_then(|mut a| a.next()) else { return Status::default() };
    let Ok(mut s) = TcpStream::connect_timeout(&sa, Duration::from_millis(1500)) else { return Status::default() };
    let _ = s.set_read_timeout(Some(Duration::from_millis(1500)));
    if s.write_all(format!("GET /status HTTP/1.1\r\nHost: {addr}\r\nConnection: close\r\n\r\n").as_bytes()).is_err() {
        return Status::default();
    }
    let mut text = String::new();
    let _ = s.read_to_string(&mut text);
    let num = |key: &str| text.split(&format!("\"{key}\":")).nth(1).and_then(|v| v.split(|c: char| !c.is_ascii_digit()).next()).and_then(|v| v.parse::<u32>().ok());
    // Everyone in the world counts, residents (bots) as well as players, out of all its seats.
    match (num("visitors"), num("residentsAwake"), num("seats")) {
        (Some(players), Some(bots), Some(cap)) => Status { online: true, players: players + bots, cap, ping_ms: t.elapsed().as_millis() as u32 },
        _ => Status::default(),
    }
}

/// How long ago a Unix time was, in words: "today", "yesterday", "5 days ago".
fn days_ago(when: i64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    match (now - when).max(0) / 86_400 {
        0 => "today".into(),
        1 => "yesterday".into(),
        n => format!("{n} days ago"),
    }
}

fn clip(art: &Art, s: &str, w: i32) -> String {
    if art.small.width(s) <= w {
        return s.to_string();
    }
    let mut out = s.to_string();
    while out.len() > 1 && art.small.width(&format!("{out}..")) > w {
        out.pop();
    }
    format!("{}..", out.trim_end())
}

fn message(c: &mut Canvas, art: &Art, cx: i32, y: i32, error: &str, notice: &str) {
    let (text, col) = if !error.is_empty() { (error, EMBER) } else { (notice, HAZE) };
    if !text.is_empty() {
        let tw = art.body.width(text);
        c.shade(cx - tw / 2 - 12, y - 4, tw + 24, art.body.line + 8, 0x000000, 150);
        c.text(&art.body, cx - tw / 2, y, text, col);
    }
}

fn header(c: &mut Canvas, art: &Art, w: i32, title: &str, sub: &str) {
    c.shade(0, 0, w, 84, 0x000000, 120);
    c.fill(0, 84, w, 1, LINE);
    // The display font where it fits between the top bar's buttons (two a side at most);
    // the body font on narrow windows, so the title never runs under a button.
    let room = w - 2 * (22 + 2 * NAV_W + 12) - 24;
    if art.title.width(title) <= room {
        c.text(&art.title, (w - art.title.width(title)) / 2, 14, title, ACCENT);
    } else {
        c.text(&art.body, (w - art.body.width(title)) / 2, 22, title, ACCENT);
    }
    c.text(&art.small, (w - art.small.width(sub)) / 2, 58, sub, SOFT);
}

/// The game's name over a portal that turns slowly: Austin's splash portal, small.
fn title(c: &mut Canvas, art: &Art, cx: i32, y: i32, now: f64) {
    if let Some((rgba, n)) = &art.title_portal {
        // A full turn every four seconds, the way it swirls, turned smoothly every frame
        // (Austin found a strip of 36 frames stuttered).
        let angle = -(now % 4.0 / 4.0 * std::f64::consts::TAU) as f32;
        c.blit_turned(rgba, *n, cx, y + 40, angle, 190);
    }
    let name = "LAND OF THE LOST";
    c.label(&art.title, cx - art.title.width(name) / 2, y + 22, name, FROST);
}

/// The loading screen, in the launcher splash's style: the turning portal and the game's name
/// over the night backdrop, with a bar for what is ready. `done` of `total` steps; `line` says
/// what is being prepared.
pub fn loading_screen(c: &mut Canvas, art: &Art, now: f64, done: usize, total: usize, line: &str) {
    backdrop(c, art, now);
    let (w, h) = (c.w as i32, c.h as i32);
    title(c, art, w / 2, h / 2 - 150, now);
    let (bw, bh) = ((w / 3).clamp(240, 480), 6);
    let (bx, by) = ((w - bw) / 2, h / 2 + 40);
    c.shade(bx - 1, by - 1, bw + 2, bh + 2, 0x000000, 140);
    c.fill(bx, by, bw, bh, PANEL);
    let filled = if total == 0 { bw } else { (bw as usize * done.min(total) / total) as i32 };
    c.fill(bx, by, filled, bh, ACCENT);
    c.label(&art.small, (w - art.small.width(line)) / 2, by + 18, line, SOFT);
}

/// The first card, before any art is read: the loading screen's night with its line.
pub fn first_card(c: &mut Canvas, font: &lw_draw::gfx::Font, now: f64) {
    night(c, now);
    let (w, h) = (c.w as i32, c.h as i32);
    let line = "Loading...";
    c.label(font, (w - font.width(line)) / 2, h / 2 - 10, line, SOFT);
}

/// Behind every screen: night, drifting motes, and a faint grid of the sanctuary floor.
fn backdrop(c: &mut Canvas, _art: &Art, now: f64) {
    night(c, now);
}

fn night(c: &mut Canvas, now: f64) {
    let (w, h) = (c.w as i32, c.h as i32);
    for band in 0..16 {
        let y = band * h / 16;
        let k = band as u32;
        let col = ((0x04 + k / 3) << 16) | ((0x08 + k / 2) << 8) | (0x0D + k);
        c.fill(0, y, w, h / 16 + 1, col);
    }
    let _ = BG;
    let t = now as f32;
    for i in 0..60u32 {
        let seed = i.wrapping_mul(2_654_435_761);
        let x = (seed % w.max(1) as u32) as f32;
        let speed = 6.0 + (seed >> 8) as f32 % 14.0;
        let y = (h as f32 - ((seed >> 16) as f32 % h as f32 + t * speed) % (h as f32 + 20.0)) as i32;
        let x = x + (t * 0.5 + i as f32).sin() * 6.0;
        let a = 60 + (seed >> 4) % 120;
        c.disc(x, y as f32, 1.0 + (seed % 3) as f32 * 0.5, if i % 3 == 0 { 0x9DFF7A } else { 0x5FD4FF }, a);
    }
}

/// The new-character screen's line under the mode toggle. A permadeath destroys the gear and
/// starts the character again at level 1 (`World::fall_for_good`; NPE-02): nothing drops.
fn mode_line(soft: bool) -> &'static str {
    if soft {
        "Death keeps worn gear, loses the pack. Half XP, rare loot 1 in 4."
    } else {
        "Death destroys all gear and resets to level 1. Full loot and XP."
    }
}

/// The create-account screen's two hint lines, from the server's own rule (NPE-05).
fn create_notes() -> [String; 2] {
    [format!("Name: {NAME_RULE}"), format!("Password: {MIN_PASSWORD} or more characters")]
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UIA-15: the world list shows what fits and scrolls to the last world; two worlds never
    /// scroll. 1280x684 at 1x gives a panel of 684 - 96 - 110 = 478 px.
    #[test]
    fn the_world_list_scrolls_past_what_fits() {
        assert_eq!(world_rows(478, 2), (8, 0));
        let (shown, max) = world_rows(478, 20);
        assert_eq!((shown, max), (8, 12));
        // The last row shown at the furthest scroll is the last world, inside the panel.
        assert_eq!(max + shown, 20);
        assert!(40 + (shown as i32 - 1) * 50 + 44 <= 478 - 6);
        assert_eq!(world_rows(40, 5).0, 1, "at least one row");
    }

    /// NPE-02: the new-character mode line never says a permadeath drops the gear.
    #[test]
    fn mode_line_says_gear_is_destroyed() {
        assert!(mode_line(false).contains("destroys all gear") && !mode_line(false).contains("drops"));
        assert!(mode_line(true).contains("keeps worn gear"));
    }

    /// NPE-05: the hint says what `valid_name` checks (a name starting with a digit is refused).
    #[test]
    fn name_hint_matches_the_server_rule() {
        let [name, pass] = create_notes();
        assert!(name.contains("3-16") && name.contains("_ or -") && name.contains("starting with a letter"));
        assert!(pass.contains(&MIN_PASSWORD.to_string()));
        assert!(!valid_name("1abc") && valid_name("a_b-1") && !valid_name("ab") && valid_name(&"a".repeat(16)) && !valid_name(&"a".repeat(17)));
    }

    /// NPE-04: a first launch (no remembered username) opens on Create account; a returning
    /// player opens on Sign in with the password field focused.
    #[test]
    fn first_launch_opens_create_account() {
        let f = Front::new(String::new(), "127.0.0.1:7777".into(), String::new());
        assert!(f.creating);
        assert_eq!(f.focus, 0);
        let f = Front::new("ann".into(), "127.0.0.1:7777".into(), String::new());
        assert!(!f.creating);
        assert_eq!(f.focus, 1);
    }
}

/// The build string on the sign-in screen (DIST-05): the release commit, or "dev build".
pub fn build_label() -> String {
    let b = lw_protocol::auth::BUILD;
    if b.is_empty() { "dev build".into() } else { format!("Build {}", &b[..b.len().min(7)]) }
}

#[cfg(test)]
mod build_label_tests {
    #[test]
    fn the_build_label_is_short() {
        let l = super::build_label();
        assert!(l == "dev build" || (l.starts_with("Build ") && l.len() <= 13), "{l}");
    }
}

/// The world list's rows (UIA-15): how many fit in a panel `panel_h` tall (rows 50 px from 40 px
/// under its top, the last ending 50 px above its bottom), and the furthest the first row shown
/// can scroll for `total` worlds.
fn world_rows(panel_h: i32, total: usize) -> (usize, usize) {
    let shown = ((panel_h - 90) / 50 + 1).max(1) as usize;
    (shown, total.saturating_sub(shown))
}
