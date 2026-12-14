//! The LotL dev client.
//!
//!   lotl-dev [--server host:port] [--user name] [--pass password] [--content dir]
//!
//! Signs in to a running world as an admin (an account in `admins.txt`) and changes it live:
//! the tuning knobs (`lw_shared::tune`), timed boosts, projectiles and enemies
//! (`lw_shared::live`), realms, dungeons and players. Nothing here grants anything: the server
//! checks every request against its admin list. Changes reach every player at once and are
//! kept in `tuning.cfg` on the server.
//!
//! Testing flags: --headless --frames N --shot out.png --size WxH --page NAME --select N
//! --do REQ (may repeat: `knob:xp=300`, `boost:xp=200,60`, `edit:shot.arrow.speed=200`,
//! `reset:all`, `realm:1=open`), sent once the first state arrives.
//! `--item-viewer out.html` builds the item viewer and exits (no window, no server).

#[path = "../../editor/src/kit.rs"]
mod kit;
#[path = "../../client/src/net.rs"]
#[allow(dead_code)]
mod net;
mod viewer;

use kit::*;
use lw_draw::gfx::{Canvas, Look};
use lw_draw::paint::Shots;
use lw_draw::platform::*;
use lw_draw::{png, Fonts};
use lw_protocol::admin::*;
use lw_protocol::auth;
use lw_protocol::dev::*;
use lw_shared::content::Content;
use lw_shared::fx::{V2, ONE};
use lw_shared::live::{self, Field, Kind, Live};
use lw_shared::tune::{self, Tune, Unit, BOOSTS, KNOBS};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TOP: i32 = 40;
const RAIL: i32 = 150;
const FOOT: i32 = 26;
const PAD: i32 = 18;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Overview,
    Knobs(usize),
    Boosts,
    Shots,
    Enemies,
    Players,
    Items,
}

const PAGES: [(&str, Page); 14] = [
    ("Overview", Page::Overview),
    ("World", Page::Knobs(tune::T_WORLD)),
    ("Combat", Page::Knobs(tune::T_COMBAT)),
    ("Loot", Page::Knobs(tune::T_LOOT)),
    ("Economy", Page::Knobs(tune::T_ECONOMY)),
    ("Realms", Page::Knobs(tune::T_REALMS)),
    ("Dungeons", Page::Knobs(tune::T_DUNGEONS)),
    ("Permadeath", Page::Knobs(tune::T_PERMADEATH)),
    ("Softcore", Page::Knobs(tune::T_SOFTCORE)),
    ("Boosts", Page::Boosts),
    ("Projectiles", Page::Shots),
    ("Enemies", Page::Enemies),
    ("Players", Page::Players),
    ("Items", Page::Items),
];

struct Args {
    server: Option<String>,
    user: Option<String>,
    pass: Option<String>,
    content: Option<PathBuf>,
    size: (usize, usize),
    headless: bool,
    frames: u64,
    shot: Option<String>,
    page: usize,
    select: Option<usize>,
    script: Vec<String>,
    item_viewer: Option<String>,
}

fn args() -> Args {
    let mut a = Args { server: None, user: None, pass: None, content: None, size: (1360, 820), headless: false, frames: 120, shot: None, page: 0, select: None, script: Vec::new(), item_viewer: None };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--server" => a.server = it.next(),
            "--user" => a.user = it.next(),
            "--pass" => a.pass = it.next(),
            "--content" => a.content = it.next().map(PathBuf::from),
            "--size" => {
                if let Some((w, h)) = it.next().and_then(|v| v.split_once('x').and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)))) {
                    a.size = (usize::max(w, 1000), usize::max(h, 640));
                }
            }
            "--headless" => a.headless = true,
            "--frames" => a.frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.frames),
            "--shot" => a.shot = it.next(),
            "--page" => a.page = it.next().and_then(|v| PAGES.iter().position(|p| p.0.eq_ignore_ascii_case(&v))).unwrap_or(0),
            "--select" => a.select = it.next().and_then(|v| v.parse().ok()),
            "--do" => a.script.extend(it.next()),
            "--item-viewer" => a.item_viewer = it.next(),
            other => eprintln!("unknown option {other}"),
        }
    }
    a
}

fn beside(name: &str) -> PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| name.into())
}

/// Server, account and login key, kept beside the program so the next start signs straight in.
#[derive(Default)]
struct Saved {
    server: String,
    user: String,
    key: Option<[u8; 32]>,
}

fn load_saved() -> Saved {
    let mut s = Saved { server: option_env!("LOTL_SERVER").unwrap_or("127.0.0.1:7777").to_string(), ..Default::default() };
    for line in std::fs::read_to_string(beside("lotl-dev.cfg")).unwrap_or_default().lines() {
        if let Some((k, v)) = line.split_once('=') {
            match k.trim() {
                "server" => s.server = v.trim().to_string(),
                "user" => s.user = v.trim().to_string(),
                "key" => {
                    let v = v.trim();
                    let mut key = [0u8; 32];
                    if v.len() == 64 && (0..32).all(|i| u8::from_str_radix(&v[i * 2..i * 2 + 2], 16).map(|b| key[i] = b ^ 0x5A).is_ok()) {
                        s.key = Some(key);
                    }
                }
                _ => {}
            }
        }
    }
    s
}

fn store_saved(s: &Saved) {
    let key: String = s.key.map(|k| k.iter().map(|b| format!("{:02x}", b ^ 0x5A)).collect()).unwrap_or_default();
    let _ = std::fs::write(beside("lotl-dev.cfg"), format!("# LotL dev client: the last server and admin account.\nserver = {}\nuser = {}\nkey = {key}\n", s.server, s.user));
}

/// Everything the pages read.
struct Data {
    state: Option<DevState>,
    live: Live,
    base: Option<Arc<Content>>,
    edited: Option<Arc<Content>>,
    shots: Option<Shots>,
    sprites: PathBuf,
    sprite_files: Vec<String>,
    /// The edits `edited` was built from.
    built: Option<std::collections::BTreeMap<String, String>>,
}

impl Data {
    /// The server's state arrived, or a local change was made: rebuild what follows the edits.
    fn follow(&mut self) {
        let Some(base) = &self.base else { return };
        if self.built.as_ref() == Some(&self.live.edits) {
            return;
        }
        let c = Arc::new(self.live.apply(base));
        self.shots = Some(Shots::with_art(&c, 40, Some(&self.sprites)));
        self.edited = Some(c);
        self.built = Some(self.live.edits.clone());
    }

    fn edited(&self) -> Option<&Content> {
        self.edited.as_deref()
    }
}

/// What only the screen keeps: selections and half-typed values.
struct View {
    page: usize,
    shot: usize,
    enemy: usize,
    phase: usize,
    attack: usize,
    player: usize,
    tier: i64,
    gold: i64,
    item: i64,
    dungeon: usize,
    spawn_kind: usize,
    boost_pct: [i64; BOOSTS.len()],
    boost_min: [i64; BOOSTS.len()],
    announce: String,
    unban: String,
    confirm_reset: f64,
}

struct App {
    saved: Saved,
    pass: String,
    link: Option<net::Link>,
    signed: bool,
    /// When the first state was asked for (no answer means not an admin).
    asked: Option<Instant>,
    polled: Instant,
    retry_at: Option<Instant>,
    note: (String, u32, f64),
    data: Data,
    view: View,
    viewer: Viewer,
    content_dir: PathBuf,
}

impl App {
    fn say(&mut self, text: impl Into<String>, color: u32, now: f64) {
        self.note = (text.into(), color, now);
    }

    fn connect(&mut self, now: f64) {
        let user = self.saved.user.trim().to_ascii_lowercase();
        if !self.pass.is_empty() {
            self.saved.key = Some(auth::login_key(&user, &self.pass));
            self.pass.clear();
        }
        let Some(key) = self.saved.key else {
            self.say("Type the password.", EMBER, now);
            return;
        };
        match net::connect(self.saved.server.trim()) {
            Ok(mut link) => {
                let mut out = Vec::new();
                auth::encode_login_as(&mut out, auth::LOGIN_SIGN_IN, &user, &key, auth::DEV_BUILD);
                link.send(&out);
                self.link = Some(link);
                self.signed = false;
                self.asked = None;
                self.say(format!("Signing in to {}...", self.saved.server), SOFT, now);
            }
            Err(e) => {
                self.say(e, EMBER, now);
                self.retry_at = self.data.state.is_some().then(|| Instant::now() + Duration::from_secs(3));
            }
        }
    }

    fn send(&mut self, r: &DevReq) {
        if let Some(link) = &mut self.link {
            link.send(&r.encode());
        }
        // Shown at once; the server's answer replaces it a moment later.
        match r.op {
            DV_KNOB => {
                self.data.live.tune.set(r.a as usize, r.b);
            }
            DV_EDIT => {
                if let (Some(base), Some((k, v))) = (self.data.base.clone(), r.text.split_once('=')) {
                    self.data.live.edit(&base, k.trim(), v.trim());
                    self.data.follow();
                }
            }
            _ => {}
        }
    }

    fn pump(&mut self, now: f64) {
        let mut closed = false;
        let mut msgs = Vec::new();
        if let Some(link) = &self.link {
            while let Ok(m) = link.rx.try_recv() {
                match m {
                    net::Msg::Data(b, _) => msgs.push(b),
                    net::Msg::Closed => closed = true,
                }
            }
        }
        for b in msgs {
            match b.first() {
                Some(&auth::S_ACCOUNT) if !self.signed => {
                    let code = b.get(1).copied().unwrap_or(255);
                    if code == auth::ACC_OK {
                        self.signed = true;
                        self.asked = Some(Instant::now());
                        store_saved(&self.saved);
                        self.send(&DevReq::new(DV_STATE, 0, 0, ""));
                        self.polled = Instant::now();
                    } else {
                        self.say(if code == auth::ACC_VERSION { "This dev client is out of date with the server: rebuild it." } else { auth::account_message(code) }, EMBER, now);
                        if code == auth::ACC_WRONG {
                            self.saved.key = None;
                        }
                        self.link = None;
                        return;
                    }
                }
                Some(&S_DEV) => {
                    if let Some(st) = DevState::decode(&b) {
                        if !st.note.is_empty() {
                            let bad = st.note.starts_with("No ") || st.note.starts_with("Not ") || st.note.starts_with("Can't") || st.note.starts_with("That ");
                            self.say(st.note.clone(), if bad { EMBER } else { LEAF }, now);
                        } else if self.data.state.is_none() {
                            self.say(format!("Connected to {}.", st.world), LEAF, now);
                        }
                        self.data.live = Live::from_text(&st.live);
                        self.data.state = Some(st);
                        self.data.follow();
                    }
                }
                _ => {}
            }
        }
        if closed {
            self.link = None;
            self.signed = false;
            self.say("Lost the server. Trying again...", EMBER, now);
            self.retry_at = Some(Instant::now() + Duration::from_secs(3));
        }
        if self.signed && self.polled.elapsed() >= Duration::from_millis(900) {
            self.polled = Instant::now();
            self.send(&DevReq::new(DV_STATE, 0, 0, ""));
        }
        if self.signed && self.data.state.is_none() && self.asked.is_some_and(|t| t.elapsed() > Duration::from_secs(4)) {
            self.say("Signed in, but this account is not on the server's admin list.", EMBER, now);
            self.link = None;
            self.signed = false;
        }
        if self.link.is_none() && self.retry_at.is_some_and(|t| Instant::now() >= t) && self.saved.key.is_some() {
            self.retry_at = None;
            self.connect(now);
        }
    }
}

fn content_dir(dir: Option<PathBuf>) -> PathBuf {
    dir.unwrap_or_else(|| if beside("content").is_dir() || beside("content.pak").is_file() { beside("content") } else { "content".into() })
}

fn load_content(dir: Option<PathBuf>) -> Option<(Arc<Content>, PathBuf)> {
    let dir = content_dir(dir);
    if !dir.is_dir() && beside("content.pak").is_file() {
        lw_shared::pak::mount(&dir, &beside("content.pak")).ok()?;
    }
    let c = Content::load(&dir).ok()?;
    Some((Arc::new(c), dir.join("sprites")))
}

/// The item viewer, built on a thread (the client draws every icon, about a second) and opened.
#[derive(Default)]
struct Viewer {
    busy: Option<std::sync::mpsc::Receiver<Result<usize, String>>>,
    last: String,
}

impl Viewer {
    fn start(&mut self, content: PathBuf) {
        if self.busy.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        self.busy = Some(rx);
        std::thread::spawn(move || {
            let out = beside("item-review.html");
            let r = viewer::build(&content, &out);
            if r.is_ok() {
                viewer::open(&out);
            }
            let _ = tx.send(r);
        });
    }

    /// The build's result, once, when it is done.
    fn poll(&mut self) -> Option<Result<usize, String>> {
        let r = self.busy.as_ref()?.try_recv().ok()?;
        self.busy = None;
        self.last = match &r {
            Ok(n) => format!("{n} items, opened in your browser."),
            Err(e) => e.clone(),
        };
        Some(r)
    }
}

fn main() {
    let args = args();
    if let Some(out) = &args.item_viewer {
        match viewer::build(&content_dir(args.content.clone()), std::path::Path::new(out)) {
            Ok(n) => println!("item viewer: {n} items written to {out}"),
            Err(e) => eprintln!("item viewer: {e}"),
        }
        return;
    }
    let mut window = match Window::open("LotL Dev", args.size.0, args.size.1, args.headless) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    let fonts = Fonts::load();
    let (base, sprites) = match load_content(args.content.clone()) {
        Some((c, s)) => (Some(c), s),
        None => (None, PathBuf::from("content/sprites")),
    };
    let sprite_files: Vec<String> = base.as_ref().map(|b| live::sprites(b).into_iter().map(|s| s.file).collect()).unwrap_or_default();
    let mut saved = load_saved();
    if let Some(s) = &args.server {
        saved.server = s.clone();
    }
    if let Some(u) = &args.user {
        saved.user = u.clone();
    }
    let mut app = App {
        pass: args.pass.clone().unwrap_or_default(),
        saved,
        link: None,
        signed: false,
        asked: None,
        polled: Instant::now(),
        retry_at: None,
        note: (String::new(), SOFT, 0.0),
        data: Data { state: None, live: Live::default(), base, edited: None, shots: None, sprites, sprite_files, built: None },
        viewer: Viewer::default(),
        content_dir: content_dir(args.content.clone()),
        view: View {
            page: args.page,
            shot: 0,
            enemy: 0,
            phase: 0,
            attack: 0,
            player: 0,
            tier: 5,
            gold: 100_000,
            item: 1,
            dungeon: 0,
            spawn_kind: 0,
            boost_pct: [200; BOOSTS.len()],
            boost_min: [60; BOOSTS.len()],
            announce: String::new(),
            unban: String::new(),
            confirm_reset: -10.0,
        },
    };
    if let Some(n) = args.select {
        (app.view.shot, app.view.enemy, app.view.player) = (n, n, n);
    }
    app.data.follow();
    if args.headless || (args.pass.is_some() || app.saved.key.is_some()) && !app.saved.user.is_empty() {
        app.connect(0.0);
    }
    let mut script = args.script.clone();
    let mut state = State::default();
    let mut ev = Events::new(args.size.0, args.size.1);
    let mut canvas = Canvas::new(args.size.0, args.size.1);
    let start = Instant::now();
    let mut frame = 0u64;

    loop {
        window.poll(&mut ev);
        if ev.quit || args.headless && frame >= args.frames {
            break;
        }
        if args.headless {
            ev.mouse = (-1, -1);
        }
        let now = start.elapsed().as_secs_f64();
        frame += 1;
        app.pump(now);
        if let Some(r) = app.viewer.poll() {
            let ok = r.is_ok();
            app.say(format!("Item viewer: {}", app.viewer.last), if ok { LEAF } else { EMBER }, now);
        }
        if app.data.state.is_some() && !script.is_empty() {
            for line in std::mem::take(&mut script) {
                match scripted(&line, &app.data) {
                    Some(r) => app.send(&r),
                    None => eprintln!("cannot read --do {line}"),
                }
            }
        }
        canvas.resize(ev.size.0.max(1000), ev.size.1.max(640));
        let (w, h) = (canvas.w as i32, canvas.h as i32);
        state.changed = false;
        let mut out: Vec<DevReq> = Vec::new();
        let mut connect = false;
        let open_viewer: bool;
        {
            let mut ui = Ui::new(&mut canvas, &ev, &fonts.small, &mut state);
            ui.c.fill(0, 0, w, h, BG);
            if app.data.state.is_none() {
                (connect, open_viewer) = login(&mut ui, &fonts, &mut app, w, h);
            } else {
                open_viewer = frame_ui(&mut ui, &fonts, &app.data, &mut app.view, &app.viewer, &mut out, w, h, now);
            }
            // The bottom line: the last thing that happened.
            ui.c.fill(0, h - FOOT, w, FOOT, PANEL);
            ui.c.fill(0, h - FOOT, w, 1, LINE);
            let age = now - app.note.2;
            if !app.note.0.is_empty() && age < 12.0 {
                ui.c.text(&fonts.small, 12, h - FOOT + 5, &app.note.0, app.note.1);
            }
            ui.finish();
        }
        for r in &out {
            app.send(r);
        }
        if connect {
            app.connect(now);
        }
        if open_viewer {
            app.viewer.start(app.content_dir.clone());
            app.say("Item viewer: drawing every icon...", SOFT, now);
        }
        window.present(&canvas);
        let spent = start.elapsed().as_secs_f64() - now;
        std::thread::sleep(Duration::from_secs_f64((1.0 / 60.0 - spent).max(0.001)));
    }
    if let Some(path) = &args.shot {
        match std::fs::write(path, png::encode_rgb(canvas.w, canvas.h, &canvas.px)) {
            Ok(()) => println!("wrote {path}"),
            Err(err) => eprintln!("could not write {path}: {err}"),
        }
    }
    if args.headless {
        match &app.data.state {
            Some(st) => println!("connected to {}: {} players, {} residents, {} settings changed, {} edits", st.world, st.players, st.residents, app.data.live.tune.changed(), app.data.live.edits.len()),
            None => println!("not connected: {}", app.note.0),
        }
    }
}

/// A `--do` line as a request.
fn scripted(line: &str, d: &Data) -> Option<DevReq> {
    let (what, rest) = line.split_once(':')?;
    let (k, v) = rest.split_once('=').unwrap_or((rest, ""));
    Some(match what {
        "knob" => {
            let i = (0..tune::COUNT).find(|&i| Tune::key(i) == k)?;
            DevReq::new(DV_KNOB, i as u16, v.parse().ok()?, "")
        }
        "boost" => {
            let j = tune::BOOST_KEYS.iter().position(|b| *b == k)?;
            let (pct, min) = v.split_once(',')?;
            DevReq::new(DV_BOOST, j as u16, pct.parse().ok()?, min)
        }
        "edit" => DevReq::new(DV_EDIT, 0, 0, rest),
        "reset" => DevReq::new(DV_RESET, 0, 0, k),
        "realm" => DevReq::new(DV_REALM, k.parse().ok()?, ["", "open", "close", "collapse"].iter().position(|a| *a == v)? as i32, ""),
        "announce" => DevReq::new(DV_ADMIN, 0, 0, &format!("{}{}", AD_ANNOUNCE as char, rest)),
        _ => {
            let _ = d;
            return None;
        }
    })
}

/// The sign-in screen. (Connect pressed, Item viewer pressed): the viewer needs no server.
fn login(ui: &mut Ui, fonts: &Fonts, app: &mut App, w: i32, h: i32) -> (bool, bool) {
    let (pw, ph) = (420, 250);
    let (x, y) = ((w - pw) / 2, (h - ph) / 2 - 20);
    ui.c.panel(x, y, pw, ph, PANEL, LINE);
    ui.c.text(&fonts.body, x + 20, y + 16, "LotL Dev", ACCENT);
    ui.c.text(&fonts.small, x + 110, y + 20, "admin sign-in", MUTE);
    ui.column(x + 20, y + 54, pw - 40);
    ui.label = 96;
    ui.text("Server", &mut app.saved.server);
    ui.text("Account", &mut app.saved.user);
    let mut pass = app.pass.clone();
    if ui.secret("Password", &mut pass) {
        app.pass = pass;
        app.saved.key = None;
    }
    ui.gap(10);
    let ready = app.link.is_none();
    let label = if !ready { "Signing in..." } else if app.saved.key.is_some() && app.pass.is_empty() { "Connect (saved)" } else { "Connect" };
    let hit = ui.button_at(x + 20, ui.y, pw - 40, label, ready) && ready;
    let items = ui.button_at(x + 20, y + ph - 44, pw - 40, if app.viewer.busy.is_some() { "Item viewer: building..." } else { "Item viewer" }, false);
    (hit || ready && ui.ev.hit(KEY_ENTER) && !ui.st.typing(), items)
}

fn clock(secs: u32) -> String {
    if secs >= 3600 { format!("{}h {:02}m", secs / 3600, secs % 3600 / 60) } else { format!("{}:{:02}", secs / 60, secs % 60) }
}

#[allow(clippy::too_many_arguments)]
fn frame_ui(ui: &mut Ui, fonts: &Fonts, d: &Data, v: &mut View, vw: &Viewer, out: &mut Vec<DevReq>, w: i32, h: i32, now: f64) -> bool {
    let Some(st) = &d.state else { return false };
    // ---- Header: the world, how it is doing, boosts on.
    ui.c.fill(0, 0, w, TOP, PANEL);
    ui.c.fill(0, TOP - 1, w, 1, LINE);
    ui.c.text(&fonts.body, 14, 9, "LotL Dev", ACCENT);
    let mut x = RAIL + PAD;
    let mut put = |c: &mut Canvas, s: &str, col: u32| {
        x += c.text(&fonts.small, x, 13, s, col) + 18;
    };
    put(ui.c, &st.world, FROST);
    put(ui.c, &format!("{} players", st.players), SOFT);
    put(ui.c, &format!("{} bots", st.residents), SOFT);
    put(ui.c, &format!("load {}%", st.load_pct), if st.load_pct > 70 { EMBER } else { SOFT });
    put(ui.c, &format!("up {}", clock(st.uptime)), MUTE);
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |t| t.as_secs());
    for (j, &(p, until)) in d.live.tune.boost.iter().enumerate() {
        if until > unix {
            put(ui.c, &format!("{} x{:.1} {}", BOOSTS[j], p as f32 / 100.0, clock((until - unix) as u32)), RESIN);
        }
    }
    if d.base.as_ref().is_some_and(|b| b.hash != st.content_hash) {
        put(ui.c, "local pack differs from the server's", EMBER);
    }

    // ---- The rail of pages.
    ui.c.fill(0, TOP, RAIL, h - TOP - FOOT, PANEL);
    ui.c.fill(RAIL - 1, TOP, 1, h - TOP - FOOT, LINE);
    let changed_on = |p: Page| -> bool {
        match p {
            Page::Knobs(t) => KNOBS.iter().enumerate().any(|(i, k)| k.tab == t && d.live.tune.get(i) != k.def) || t == tune::T_COMBAT && (KNOBS.len()..tune::COUNT).any(|i| d.live.tune.get(i) != 100),
            Page::Boosts => d.live.tune.boost.iter().any(|b| b.1 > unix),
            Page::Shots => d.live.edits.keys().any(|k| k.starts_with("shot.")),
            Page::Enemies => d.live.edits.keys().any(|k| k.starts_with("enemy.")),
            _ => false,
        }
    };
    for (i, (name, p)) in PAGES.iter().enumerate() {
        let y = TOP + 10 + i as i32 * 30 + if i >= 7 { 12 } else { 0 } + if i >= 1 { 8 } else { 0 };
        if ui.button_at(8, y, RAIL - 16, name, v.page == i) {
            v.page = i;
        }
        if changed_on(*p) {
            ui.c.fill(RAIL - 18, y + 9, 5, 5, ACCENT);
        }
    }

    v.player = v.player.min(st.online.len().saturating_sub(1));
    let (cx, cy) = (RAIL + PAD, TOP + 14);
    let (cw, ch) = (w - RAIL - 2 * PAD, h - TOP - FOOT - 24);
    ui.label = 150;
    match PAGES[v.page].1 {
        Page::Overview => overview(ui, fonts, d, st, v, out, cx, cy, cw, now),
        Page::Knobs(t) => knobs(ui, fonts, d, st, v, out, t, cx, cy, cw),
        Page::Boosts => boosts(ui, fonts, d, v, out, cx, cy, unix),
        Page::Shots => shots(ui, fonts, d, v, out, cx, cy, cw, ch, now),
        Page::Enemies => enemies(ui, fonts, d, st, v, out, cx, cy, cw, ch, now),
        Page::Players => players(ui, fonts, d, st, v, out, cx, cy, cw, ch),
        Page::Items => return items(ui, fonts, vw, cx, cy, cw),
    }
    false
}

/// The item viewer page: one button. True when it is pressed.
fn items(ui: &mut Ui, fonts: &Fonts, vw: &Viewer, x: i32, y: i32, w: i32) -> bool {
    heading(ui, fonts, x, y, "Item viewer");
    ui.column(x, y + 34, w.min(520));
    ui.note("Opens in your browser. Your review is kept there between rebuilds.", MUTE);
    ui.gap(8);
    let busy = vw.busy.is_some();
    let hit = ui.button_at(x, ui.y, 240, if busy { "Building..." } else { "Open item viewer" }, false) && !busy;
    ui.gap(36);
    if !vw.last.is_empty() {
        ui.note(&vw.last, if vw.last.contains(" items,") { LEAF } else { EMBER });
    }
    hit
}

fn heading(ui: &mut Ui, fonts: &Fonts, x: i32, y: i32, text: &str) {
    ui.c.text(&fonts.body, x, y, text, FROST);
}

fn unit_of(k: &tune::Knob) -> (i64, &'static str) {
    match k.unit {
        Unit::Gold => (1000, "K"),
        u => (1, u.suffix()),
    }
}

fn show(i: usize, v: i32) -> String {
    match KNOBS.get(i) {
        Some(k) if k.unit == Unit::Flag => (if v != 0 { "on" } else { "off" }).into(),
        Some(k) if k.unit == Unit::Gold => format!("{}K", v / 1000),
        Some(k) => format!("{v}{}", k.unit.suffix()),
        None => format!("{v}%"),
    }
}

/// One knob: its control, a dot when it is not at its default, and a button with the
/// default on it that puts it back.
fn knob_row(ui: &mut Ui, d: &Data, out: &mut Vec<DevReq>, i: usize) {
    let k = &KNOBS[i];
    let cur = d.live.tune.get(i);
    let (x, y) = (ui.x, ui.y);
    let changed = cur != k.def;
    if changed {
        ui.c.fill(x - 10, y + 10, 5, 5, ACCENT);
    }
    if k.unit == Unit::Flag {
        let mut b = cur != 0;
        if ui.toggle(k.label, &mut b) {
            out.push(DevReq::new(DV_KNOB, i as u16, b as i32, ""));
        }
    } else {
        let (div, unit) = unit_of(k);
        let mut val = cur as i64;
        if ui.number(k.label, &mut val, (k.min as i64, k.max as i64), k.step as i64, div, unit) {
            out.push(DevReq::new(DV_KNOB, i as u16, val as i32, ""));
        }
    }
    if changed && ui.button_at(x + ui.w + 8, y, 74, &show(i, k.def), false) {
        out.push(DevReq::new(DV_KNOB, i as u16, k.def, ""));
    }
}

#[allow(clippy::too_many_arguments)]
fn knobs(ui: &mut Ui, fonts: &Fonts, d: &Data, st: &DevState, v: &mut View, out: &mut Vec<DevReq>, tab: usize, x: i32, y: i32, w: i32) {
    heading(ui, fonts, x, y, tune::TABS[tab]);
    if ui.button_at(x + 330, y - 2, 90, "Reset tab", false) {
        out.push(DevReq::new(DV_RESET, 0, 0, &format!("tab.{tab}")));
    }
    ui.column(x + 10, y + 34, 330);
    for i in (0..KNOBS.len()).filter(|&i| KNOBS[i].tab == tab) {
        knob_row(ui, d, out, i);
    }
    let right = x + 470;
    match tab {
        tune::T_COMBAT => class_table(ui, fonts, d, out, right, y),
        tune::T_REALMS => realm_table(ui, fonts, st, out, right, y, w - 470),
        tune::T_DUNGEONS => dungeon_list(ui, fonts, d, st, v, out, right, y),
        _ => {}
    }
}

fn class_table(ui: &mut Ui, fonts: &Fonts, d: &Data, out: &mut Vec<DevReq>, x: i32, y: i32) {
    heading(ui, fonts, x, y, "Per class");
    if ui.button_at(x + 330, y - 2, 90, "Reset", false) {
        out.push(DevReq::new(DV_RESET, 0, 0, "classes"));
    }
    let col = 118;
    for (f, name) in tune::CLASS_FIELDS.iter().enumerate() {
        ui.c.text(&fonts.small, x + 110 + f as i32 * (col + 6), y + 36, name, MUTE);
    }
    for (row, &c) in lw_shared::class::PLAYABLE.iter().enumerate() {
        let ry = y + 58 + row as i32 * ROW;
        ui.c.text(&fonts.small, x, ry + 4, lw_shared::class::CLASSES[c as usize].name, SOFT);
        for f in 0..tune::CLASS_FIELDS.len() {
            let i = Tune::class_index(c as usize, f);
            let mut val = d.live.tune.get(i) as i64;
            if val != 100 {
                ui.c.fill(x + 100, ry + 10, 5, 5, ACCENT);
            }
            if ui.number_at(&format!("class{i}"), x + 110 + f as i32 * (col + 6), ry, col, &mut val, (tune::CLASS_MIN as i64, tune::CLASS_MAX as i64), 5, 1, "%") {
                out.push(DevReq::new(DV_KNOB, i as u16, val as i32, ""));
            }
        }
    }
}

fn realm_state(r: &DevRealm) -> (String, u32) {
    if r.shut > 0 {
        (format!("Abyss {}", clock(r.shut)), EMBER)
    } else if r.closing > 0 {
        (format!("Collapsing {}", clock(r.closing)), RESIN)
    } else if r.open {
        ("Open".into(), LEAF)
    } else if r.up {
        ("Up".into(), SOFT)
    } else {
        ("Down".into(), MUTE)
    }
}

fn realm_table(ui: &mut Ui, fonts: &Fonts, st: &DevState, out: &mut Vec<DevReq>, x: i32, y: i32, w: i32) {
    heading(ui, fonts, x, y, "Realms now");
    let cols = [0, 150, 280, 350, 440];
    for (c, name) in ["Realm", "State", "Players", "Elites"].iter().enumerate() {
        ui.c.text(&fonts.small, x + cols[c], y + 36, name, MUTE);
    }
    for (k, r) in st.realms.iter().enumerate() {
        let ry = y + 58 + k as i32 * ROW;
        let (state, col) = realm_state(r);
        ui.c.text(&fonts.small, x, ry + 4, if r.name.is_empty() { "-" } else { &r.name }, if r.up { FROST } else { MUTE });
        ui.c.text(&fonts.small, x + cols[1], ry + 4, &state, col);
        ui.c.text(&fonts.small, x + cols[2], ry + 4, &r.players.to_string(), SOFT);
        ui.c.text(&fonts.small, x + cols[3], ry + 4, &r.elites.to_string(), SOFT);
        let bx = x + cols[4];
        if bx + 250 > x + w {
            continue;
        }
        if !r.up && ui.button_at(bx, ry, 80, "Open", false) {
            out.push(DevReq::new(DV_REALM, k as u16, RA_OPEN, ""));
        }
        if r.up && k > 0 && r.shut == 0 && ui.button_at(bx, ry, 80, "Close", false) {
            out.push(DevReq::new(DV_REALM, k as u16, RA_CLOSE, ""));
        }
        if r.open && ui.button_at(bx + 84, ry, 90, "Collapse", false) {
            out.push(DevReq::new(DV_REALM, k as u16, RA_COLLAPSE, ""));
        }
    }
}

fn names_of(st: &DevState) -> Vec<String> {
    st.online.iter().map(|p| p.name.clone()).collect()
}

#[allow(clippy::too_many_arguments)]
fn dungeon_list(ui: &mut Ui, fonts: &Fonts, d: &Data, st: &DevState, v: &mut View, out: &mut Vec<DevReq>, x: i32, y: i32) {
    heading(ui, fonts, x, y, &format!("Open now ({})", st.dungeons.len()));
    let mut open: Vec<&DevDungeon> = st.dungeons.iter().collect();
    open.sort_by_key(|dn| std::cmp::Reverse(dn.players));
    let name = |k: u8| d.base.as_ref().and_then(|c| c.dungeons.get(k as usize)).map_or(format!("Dungeon {k}"), |dd| dd.name.clone());
    if st.dungeons.is_empty() {
        ui.c.text(&fonts.small, x, y + 36, "None", MUTE);
    }
    for (i, dn) in open.iter().take(14).enumerate() {
        let ry = y + 36 + i as i32 * 22;
        ui.c.text(&fonts.small, x, ry, &name(dn.kind), SOFT);
        ui.c.text(&fonts.small, x + 220, ry, &format!("{} in", dn.players), MUTE);
        ui.c.text(&fonts.small, x + 290, ry, &clock(dn.secs_left), MUTE);
    }
    let Some(base) = &d.base else { return };
    let oy = y + 36 + 15 * 22;
    heading(ui, fonts, x, oy, "Open a portal");
    ui.column(x, oy + 30, 400);
    ui.label = 90;
    let dnames: Vec<&str> = base.dungeons.iter().map(|dd| dd.name.as_str()).collect();
    ui.choice("Dungeon", &mut v.dungeon, &dnames);
    let names = names_of(st);
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.choice("Beside", &mut v.player, &refs);
    if let Some(p) = st.online.get(v.player) {
        if ui.buttons(&["Open portal"]).is_some() {
            out.push(DevReq::new(DV_DUNGEON, v.dungeon as u16, p.ch as i32, ""));
        }
    }
    ui.label = 150;
}

#[allow(clippy::too_many_arguments)]
fn boosts(ui: &mut Ui, fonts: &Fonts, d: &Data, v: &mut View, out: &mut Vec<DevReq>, x: i32, y: i32, unix: u64) {
    heading(ui, fonts, x, y, "Boosts");
    for (c, name) in ["", "Now", "Boost", "Minutes"].iter().enumerate() {
        ui.c.text(&fonts.small, x + [0, 120, 260, 420][c], y + 36, name, MUTE);
    }
    for (j, name) in BOOSTS.iter().enumerate() {
        let ry = y + 58 + j as i32 * (ROW + 6);
        let (p, until) = d.live.tune.boost[j];
        ui.c.text(&fonts.small, x, ry + 4, name, FROST);
        let (now, col) = if until > unix { (format!("x{:.1}  {}", p as f32 / 100.0, clock((until - unix) as u32)), RESIN) } else { ("off".into(), MUTE) };
        ui.c.text(&fonts.small, x + 120, ry + 4, &now, col);
        ui.number_at(&format!("bp{j}"), x + 260, ry, 150, &mut v.boost_pct[j], (110, tune::BOOST_MAX as i64), 50, 100, "x");
        ui.number_at(&format!("bm{j}"), x + 420, ry, 150, &mut v.boost_min[j], (1, 7 * 24 * 60), 30, 1, "m");
        if ui.button_at(x + 580, ry, 80, "Start", false) {
            out.push(DevReq::new(DV_BOOST, j as u16, v.boost_pct[j] as i32, &v.boost_min[j].to_string()));
        }
        if until > unix && ui.button_at(x + 664, ry, 80, "Stop", false) {
            out.push(DevReq::new(DV_BOOST, j as u16, 100, "0"));
        }
    }
    ui.c.text(&fonts.small, x, y + 70 + BOOSTS.len() as i32 * (ROW + 6), "Everyone is told when a boost starts and ends.", MUTE);
}

#[allow(clippy::too_many_arguments)]
fn overview(ui: &mut Ui, fonts: &Fonts, d: &Data, st: &DevState, v: &mut View, out: &mut Vec<DevReq>, x: i32, y: i32, w: i32, now: f64) {
    // Tiles.
    let tiles_ = [
        ("Players", st.players.to_string()),
        ("Bots", st.residents.to_string()),
        ("Load", format!("{}%", st.load_pct)),
        ("Realms open", st.realms.iter().filter(|r| r.open).count().to_string()),
        ("Dungeons", st.dungeons.len().to_string()),
        ("Changes", (d.live.tune.changed() + d.live.edits.len()).to_string()),
    ];
    for (i, (label, val)) in tiles_.iter().enumerate() {
        let tx = x + i as i32 * 150;
        ui.c.panel(tx, y, 140, 62, PANEL, LINE);
        ui.c.text(&fonts.small, tx + 12, y + 8, label, MUTE);
        ui.c.text(&fonts.title, tx + 12, y + 26, val, FROST);
    }
    realm_table(ui, fonts, st, out, x, y + 86, w.min(720));

    // What differs from the defaults, each with a way back.
    let cy = y + 86 + 58 + 5 * ROW + 20;
    heading(ui, fonts, x, cy, "Changed");
    let mut row = 0;
    let mut line = |ui: &mut Ui, text: &str, reset: Option<DevReq>| {
        let ry = cy + 30 + row * 24;
        row += 1;
        if ry > ui.c.h as i32 - FOOT - 60 {
            return;
        }
        ui.c.text(&fonts.small, x, ry + 3, text, SOFT);
        if let Some(r) = reset {
            if ui.button_at(x + 420, ry, 70, "Undo", false) {
                out.push(r);
            }
        }
    };
    for i in (0..tune::COUNT).filter(|&i| d.live.tune.get(i) != Tune::default_of(i)) {
        let name = KNOBS.get(i).map_or_else(|| Tune::key(i), |k| format!("{} / {}", tune::TABS[k.tab], k.label));
        line(ui, &format!("{name}:  {}  (was {})", show(i, d.live.tune.get(i)), show(i, Tune::default_of(i))), Some(DevReq::new(DV_KNOB, i as u16, Tune::default_of(i), "")));
    }
    let mut things: Vec<(String, usize)> = Vec::new();
    for k in d.live.edits.keys() {
        let mut parts = k.splitn(3, '.');
        let (what, id) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
        let stem = format!("{what}.{id}");
        match things.iter_mut().find(|t| t.0 == stem) {
            Some(t) => t.1 += 1,
            None => things.push((stem, 1)),
        }
    }
    for (stem, n) in &things {
        line(ui, &format!("{}:  {n} change{}", stem.replacen('.', " ", 1), if *n == 1 { "" } else { "s" }), Some(DevReq::new(DV_RESET, 0, 0, stem)));
    }
    if things.is_empty() && d.live.tune.changed() == 0 {
        line(ui, "Nothing: the world runs the pack and the defaults.", None);
    } else {
        let armed = now - v.confirm_reset < 4.0;
        if ui.button_at(x + 300, cy - 2, 190, if armed { "Click again to reset all" } else { "Reset everything" }, armed) {
            if armed {
                out.push(DevReq::new(DV_RESET, 0, 0, "all"));
                v.confirm_reset = -10.0;
            } else {
                v.confirm_reset = now;
            }
        }
    }
}

/// A field editor for a projectile or enemy field. Sends an edit when it changes.
fn field(ui: &mut Ui, d: &Data, out: &mut Vec<DevReq>, f: &Field, key: &str, label: &str) {
    let Some(c) = d.edited() else { return };
    let Some(cur) = live::get(c, key) else { return };
    let base = d.base.as_ref().and_then(|b| live::get(b, key));
    if base.as_ref() != Some(&cur) {
        ui.c.fill(ui.x - 10, ui.y + 10, 5, 5, ACCENT);
    }
    let mut send = |v: String| out.push(DevReq::new(DV_EDIT, 0, 0, &format!("{key}={v}")));
    match f.kind {
        Kind::Num { min, max, step, div } => {
            let mut v = cur.parse::<i64>().unwrap_or(0);
            if ui.number(label, &mut v, (min as i64, max as i64), step as i64, div as i64, "") {
                send(v.to_string());
            }
        }
        Kind::Flag => {
            let mut b = cur == "1";
            if ui.toggle(label, &mut b) {
                send((b as u8).to_string());
            }
        }
        Kind::Color => {
            let mut col = u32::from_str_radix(cur.trim_start_matches('#'), 16).unwrap_or(0);
            if ui.color(label, &mut col) {
                send(format!("#{col:06X}"));
            }
        }
        Kind::Pick(names) => {
            let mut i = names.iter().position(|n| *n == cur).unwrap_or(0);
            if ui.choice(label, &mut i, names) {
                send(names[i].to_string());
            }
        }
        Kind::Shot => {
            let ids: Vec<&str> = c.shots.iter().map(|s| s.name.as_str()).collect();
            let mut i = c.shots.iter().position(|s| s.id == cur).unwrap_or(0);
            if ui.choice(label, &mut i, &ids) {
                send(c.shots[i].id.clone());
            }
        }
        Kind::Skin => {
            let ids: Vec<&str> = c.skins.iter().map(|s| s.id.as_str()).collect();
            let mut i = c.skins.iter().position(|s| s.id == cur).unwrap_or(0);
            if ui.choice(label, &mut i, &ids) {
                send(c.skins[i].id.clone());
            }
        }
        Kind::Sprite => {
            let mut opts: Vec<&str> = vec!["none"];
            opts.extend(d.sprite_files.iter().map(|s| s.as_str()));
            let mut i = opts.iter().position(|o| *o == cur).unwrap_or(0);
            if ui.choice(label, &mut i, &opts) {
                send(opts[i].to_string());
            }
        }
    }
}

fn stage(ui: &mut Ui, x: i32, y: i32, w: i32, h: i32) {
    ui.c.fill(x, y, w, h, 0x080C11);
    ui.c.outline(x, y, w, h, LINE);
    // A tile grid, for scale.
    let mut gx = x + 20;
    while gx < x + w {
        ui.c.fill(gx, y + 1, 1, h - 2, 0x0E151D);
        gx += 40;
    }
    let mut gy = y + h / 2 % 40;
    while gy < y + h {
        ui.c.fill(x + 1, gy, w - 2, 1, 0x0E151D);
        gy += 40;
    }
}

#[allow(clippy::too_many_arguments)]
fn shots(ui: &mut Ui, fonts: &Fonts, d: &Data, v: &mut View, out: &mut Vec<DevReq>, x: i32, y: i32, w: i32, h: i32, now: f64) {
    let (Some(c), Some(art)) = (d.edited(), d.shots.as_ref()) else {
        ui.c.text(&fonts.small, x, y, "No content folder beside the dev client: projectiles can't be shown.", EMBER);
        return;
    };
    v.shot = v.shot.min(c.shots.len().saturating_sub(1));
    let names: Vec<String> = c.shots.iter().map(|s| s.name.clone()).collect();
    let marks: Vec<u32> = c.shots.iter().map(|s| if d.live.edits.keys().any(|k| k.starts_with(&format!("shot.{}.", s.id))) { ACCENT } else { 0 }).collect();
    ui.column(x, y, 210);
    ui.list("shots", &names, &marks, &mut v.shot, (h - 10) / 24);
    let s = &c.shots[v.shot];
    let ix = x + 236;
    heading(ui, fonts, ix, y, &s.name);
    if ui.button_at(ix + 270, y - 2, 70, "Reset", false) {
        out.push(DevReq::new(DV_RESET, 0, 0, &format!("shot.{}", s.id)));
    }
    ui.column(ix + 10, y + 34, 330);
    ui.label = 120;
    for f in &live::SHOT_FIELDS {
        let path = s.path.index();
        let label = match (f.key, path) {
            ("path_a", 1) => "Wave width",
            ("path_a", 3) => "Acceleration",
            ("path_a", 4 | 6) => "Turn",
            ("path_a", 5) => "Loop size",
            ("path_a", _) | ("path_b", 0 | 2 | 6) | ("path_c", 0 | 1 | 2 | 5) => continue,
            ("path_b", 3 | 4) => "Starts after",
            ("path_b", 5) => "Loop period",
            ("path_b", _) => "Wave period",
            ("path_c", 3) => "Speed limit",
            ("path_c", 4) => "Turns for",
            ("path_c", _) => "Radius",
            ("size", _) if s.sprite.is_none() => continue,
            _ => f.label,
        };
        field(ui, d, out, f, &format!("shot.{}.{}", s.id, f.key), label);
    }
    ui.label = 150;
    let range = s.range() as f32 / ONE as f32;
    ui.c.text(&fonts.small, ix + 10, ui.y + 10, &format!("Range {range:.1} tiles    {:.1} tiles/s", s.speed_x10 as f32 / 10.0), MUTE);

    // The stage: it flies from the left, again and again.
    let (sx, sy, sw, sh) = (ix + 370, y, w - (ix + 370 - x), h.min(420));
    stage(ui, sx, sy, sw, sh);
    let life = (s.life as f64).max(1.0);
    let t = (now * 30.0) % (life + 12.0);
    let (ox, oy) = (sx as f32 + 40.0, (sy + sh / 2) as f32);
    let to = |a: lw_shared::fx::Fx| a as f32 / ONE as f32 * 40.0;
    ui.c.disc(ox, oy, 5.0, LEAF, 220);
    for n in 0..3u8 {
        let aim = ((n as i32 - 1) * 2200) as u16;
        // The way it flies, faintly, then the shot itself while it is in the air.
        for k in (0..life as u32).step_by(2) {
            let r = lw_shared::shot::shot_pos(s, V2::new(0, 0), aim, n, k);
            ui.c.fill((ox + to(r.x)) as i32 - 1, (oy + to(r.y)) as i32 - 1, 3, 3, 0x2A3B4C);
        }
        if t > life {
            continue;
        }
        let age = t;
        let p = lw_shared::shot::shot_pos(s, V2::new(0, 0), aim, n, age as u32);
        let q = lw_shared::shot::shot_pos(s, V2::new(0, 0), aim, n, age as u32 + 1);
        let turn = if p == q { aim } else { p.angle_to(q) };
        art.draw(ui.c, c, v.shot as u16, false, turn, (age / 30.0) as f32, (ox + to(p.x)) as i32, (oy + to(p.y)) as i32, &Look::PLAIN);
    }
}

#[allow(clippy::too_many_arguments)]
fn enemies(ui: &mut Ui, fonts: &Fonts, d: &Data, st: &DevState, v: &mut View, out: &mut Vec<DevReq>, x: i32, y: i32, w: i32, h: i32, now: f64) {
    let (Some(c), Some(art)) = (d.edited(), d.shots.as_ref()) else {
        ui.c.text(&fonts.small, x, y, "No content folder beside the dev client: enemies can't be shown.", EMBER);
        return;
    };
    v.enemy = v.enemy.min(c.monsters.len().saturating_sub(1));
    let names: Vec<String> = c.monsters.iter().map(|m| m.name.clone()).collect();
    let marks: Vec<u32> = c.monsters.iter().map(|m| if d.live.edits.keys().any(|k| k.starts_with(&format!("enemy.{}.", m.id))) { ACCENT } else if m.boss { RESIN } else { 0 }).collect();
    ui.column(x, y, 210);
    let before = v.enemy;
    ui.list("enemies", &names, &marks, &mut v.enemy, (h - 10) / 24);
    if v.enemy != before {
        (v.phase, v.attack) = (0, 0);
    }
    let m = &c.monsters[v.enemy];
    let ix = x + 236;
    heading(ui, fonts, ix, y, &m.name);
    if ui.button_at(ix + 270, y - 2, 70, "Reset", false) {
        out.push(DevReq::new(DV_RESET, 0, 0, &format!("enemy.{}", m.id)));
    }
    ui.column(ix + 10, y + 34, 330);
    ui.label = 120;
    for f in &live::ENEMY_FIELDS {
        field(ui, d, out, f, &format!("enemy.{}.{}", m.id, f.key), f.label);
    }
    // Phases and their attacks.
    v.phase = v.phase.min(m.phases.len().saturating_sub(1));
    let (bx, by) = (ui.x, ui.y + 6);
    for p in 0..m.phases.len() {
        if ui.button_at(bx + p as i32 * 50, by, 46, &format!("P{}", p + 1), v.phase == p) {
            (v.phase, v.attack) = (p, 0);
        }
    }
    ui.y = by + ROW + 2;
    let Some(ph) = m.phases.get(v.phase) else { return };
    for f in &live::PHASE_FIELDS {
        field(ui, d, out, f, &format!("enemy.{}.p{}.{}", m.id, v.phase, f.key), f.label);
    }
    v.attack = v.attack.min(ph.attacks.len().saturating_sub(1));
    let (bx, by) = (ui.x, ui.y + 6);
    for a in 0..ph.attacks.len() {
        if ui.button_at(bx + a as i32 * 50, by, 46, &format!("A{}", a + 1), v.attack == a) {
            v.attack = a;
        }
    }
    ui.y = by + ROW + 2;
    if !ph.attacks.is_empty() {
        for f in &live::ATTACK_FIELDS {
            field(ui, d, out, f, &format!("enemy.{}.p{}.a{}.{}", m.id, v.phase, v.attack, f.key), f.label);
        }
    }
    ui.label = 150;

    // The stage: this phase's attacks, fired from the middle at a target to the right.
    let (sx, sy, sw, sh) = (ix + 370, y, w - (ix + 370 - x), (h - 120).min(460));
    stage(ui, sx, sy, sw, sh);
    let (mx, my) = (sx + sw / 2, sy + sh / 2);
    ui.c.disc(mx as f32, my as f32, m.radius_x10 as f32 * 4.0, RESIN, 200);
    ui.c.disc((mx + 200) as f32, my as f32, 8.0, LEAF, 220);
    let tick = (now * 30.0) as i64;
    let scale = |a: lw_shared::fx::Fx| a as f32 / ONE as f32 * 40.0;
    for (ai, a) in ph.attacks.iter().enumerate() {
        let shot = c.shot(a.shot);
        let life = shot.life as i64;
        let period = a.period.max(1) as i64;
        // Every volley still in the air.
        let mut start = tick - (tick - a.offset as i64).rem_euclid(period);
        while start > tick - life && start >= 0 {
            let age = (tick - start) as u32;
            let base = match a.aim {
                lw_shared::monster::Aim::Target(off) => lw_shared::monster::deg_x10(off),
                lw_shared::monster::Aim::Spin(rate) => ((start / period) * (rate as i64 * 65536 / 3600)) as u16,
                lw_shared::monster::Aim::Fixed(d) => lw_shared::monster::deg_x10(d),
                // A preview has no dice: show the middle of the arc.
                lw_shared::monster::Aim::Random(_) => 0,
            };
            let spread = lw_shared::class::ring_spread(a.count, a.spread());
            for i in 0..a.count {
                let angle = base.wrapping_add(((2 * i as i32 - (a.count as i32 - 1)) * spread as i32 / 2) as u16);
                let p = lw_shared::shot::shot_pos(shot, V2::new(0, 0), angle, i, age);
                let q = lw_shared::shot::shot_pos(shot, V2::new(0, 0), angle, i, age + 1);
                let turn = if p == q { angle } else { p.angle_to(q) };
                art.draw(ui.c, c, a.shot, true, turn, age as f32 / 30.0, mx + scale(p.x) as i32, my + scale(p.y) as i32, &Look::PLAIN);
            }
            start -= period;
            let _ = ai;
        }
    }

    // Spawn it beside a player.
    let names = names_of(st);
    if names.is_empty() {
        return;
    }
    let refs: Vec<&str> = names.iter().map(String::as_str).collect();
    ui.column(sx, sy + sh + 12, 320);
    ui.label = 70;
    ui.choice("Beside", &mut v.player, &refs);
    ui.number("Tier", &mut v.tier, (1, 10), 1, 1, "");
    if let Some(p) = st.online.get(v.player) {
        if ui.button_at(sx + 330, sy + sh + 12, 110, "Spawn", false) {
            out.push(DevReq::new(DV_SPAWN, v.enemy as u16, p.ch as i32, &v.tier.to_string()));
        }
    }
    ui.label = 150;
}

#[allow(clippy::too_many_arguments)]
fn players(ui: &mut Ui, fonts: &Fonts, d: &Data, st: &DevState, v: &mut View, out: &mut Vec<DevReq>, x: i32, y: i32, w: i32, h: i32) {
    let names: Vec<String> = st.online.iter().map(|p| format!("{}  L{} {}", p.name, p.level, lw_shared::class::CLASSES.get(p.class as usize).map_or("", |c| c.name))).collect();
    let marks: Vec<u32> = st.online.iter().map(|p| if p.muted { EMBER } else { 0 }).collect();
    heading(ui, fonts, x, y, &format!("Online ({})", st.online.len()));
    ui.column(x, y + 30, 300);
    ui.list("players", &names, &marks, &mut v.player, ((h - 200) / 24).max(4));
    // Messages for everyone, and lifting a ban.
    ui.column(x, h + y - 150, 300);
    ui.label = 70;
    ui.text("Announce", &mut v.announce);
    if ui.buttons(&["Send to world"]).is_some() && !v.announce.trim().is_empty() {
        out.push(DevReq::new(DV_ADMIN, 0, 0, &format!("{}{}", AD_ANNOUNCE as char, v.announce.trim())));
        v.announce.clear();
    }
    ui.text("Unban", &mut v.unban);
    if ui.buttons(&["Lift ban"]).is_some() && !v.unban.trim().is_empty() {
        out.push(DevReq::new(DV_ADMIN, 0, 0, &format!("{}{}", AD_UNBAN as char, v.unban.trim())));
        v.unban.clear();
    }
    ui.label = 150;

    let Some(p) = st.online.get(v.player) else {
        ui.c.text(&fonts.small, x + 330, y + 34, "Nobody online.", MUTE);
        return;
    };
    let ix = x + 330;
    let _ = w;
    heading(ui, fonts, ix, y, &p.name);
    ui.c.text(&fonts.small, ix, y + 26, &format!("{}    {}{}", p.account, p.place, if p.muted { "    muted" } else { "" }), MUTE);
    let admin = |op: u8, arg: i32, text: &str| DevReq::new(DV_ADMIN, p.ch, arg, &format!("{}{text}", op as char));
    ui.column(ix, y + 56, 420);
    if let Some(i) = ui.buttons(&["Heal", "Kick", "Ban"]) {
        out.push(admin([AD_HEAL, AD_KICK, AD_BAN][i], 0, ""));
    }
    if let Some(i) = ui.buttons(&["Mute 1h", "Mute 1d", "Mute", "Unmute"]) {
        out.push(match i {
            0 => admin(AD_MUTE, 60, ""),
            1 => admin(AD_MUTE, 1440, ""),
            2 => admin(AD_MUTE, 0, ""),
            _ => admin(AD_UNMUTE, 0, ""),
        });
    }
    ui.gap(8);
    ui.label = 90;
    ui.number("Gold", &mut v.gold, (1, GOLD_MAX as i64), 10_000, 1000, "K");
    if ui.buttons(&["Give gold (bank)"]).is_some() {
        out.push(admin(AD_GOLD, v.gold as i32, ""));
    }
    ui.number("Item id", &mut v.item, (1, 255), 1, 1, "");
    if ui.buttons(&["Give item"]).is_some() {
        out.push(admin(AD_ITEM, v.item as i32, ""));
    }
    if let Some(base) = &d.base {
        ui.gap(8);
        let enames: Vec<&str> = base.monsters.iter().map(|m| m.name.as_str()).collect();
        ui.choice("Enemy", &mut v.spawn_kind, &enames);
        ui.number("Tier", &mut v.tier, (1, 10), 1, 1, "");
        if ui.buttons(&["Spawn beside"]).is_some() {
            out.push(DevReq::new(DV_SPAWN, v.spawn_kind as u16, p.ch as i32, &v.tier.to_string()));
        }
        let dnames: Vec<&str> = base.dungeons.iter().map(|dd| dd.name.as_str()).collect();
        ui.choice("Dungeon", &mut v.dungeon, &dnames);
        if ui.buttons(&["Open portal beside"]).is_some() {
            out.push(DevReq::new(DV_DUNGEON, v.dungeon as u16, p.ch as i32, ""));
        }
    }
    ui.label = 150;
}
