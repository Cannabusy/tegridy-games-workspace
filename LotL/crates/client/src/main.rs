//! The Land of the Lost (LotL) game client.
//!
//! A native window, a software renderer, and exactly the code needed to play: connect, send
//! inputs, draw what the server says. There is no editor, console or developer switch in
//! here, and nothing in it can change the world except by playing.
//!
//!     lotl                      open the window
//!     lotl --server host:port   skip the address on the login screen
//!     lotl --headless --frames 600 --shot out.png [--class 2] [--name X]
//!                                      run with no window, play automatically, write a frame
//!     ... --user U --pass P            the account it signs in as (made if new; default Tester)
//!     ... --world N                    the world to pick, counted from 0 (default: the server's own)
//!     ... --stop worlds|characters|create|graveyard   stop on that screen (for a picture of it)
//!     ... --dungeon                    the automatic player uses its key and goes in
//!     ... --angle 40                   turn the camera this many degrees
//!     ... --idle                       stand still;  --busiest  keep the busiest frame
//!     ... --fx-storm                   keep the screen full of bursts and status marks (FX-006)
//!     ... --device-shots DIR           save frames while a device is in sight (BUG-005)
//!     ... --relog                      once in: switch character, come back in, quit (timed in startup.log)
//!     ... --say TEXT                   say it in chat;  --tab inventory|equipment|stats|social
//!     ... --menu main|settings|shop    open the Esc menu on that page (for screenshots)
//!     ... --admin-do 'dungeon;27:0:tile wall corner 5 5 1 1'   admin requests once inside a dungeon, with the layout editor shown
//!     lotl --headless --frames 0 --shot login.png
//!                                      write a picture of the sign-in screen

// A release build on Windows is a windowed program: no console appears behind it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod admin;
mod boot;
mod crash;
mod catalogue;
mod dummies;
mod gather;
mod prestige;
mod insurance;
mod missions;
mod record;
mod audio;
mod barter;
mod assets;
mod chat;
mod cursor;
mod front;
mod props;
mod decor;
mod layout_edit;
mod skin;
mod vfx;
mod fxpick;
mod gates;
mod game;
mod net;
mod pets;
mod render;
mod report;
mod restart;
mod space;
mod trade;
mod ui;
mod textbox;
mod workshop;
#[cfg(test)]
mod fx_matrix;

use game::{Controls, Game, TICK_SECS};
use lw_protocol::*;
use lw_shared::class::{class, CLASS_COUNT};
use lw_shared::fx::ONE;
use lw_shared::item::{self, QUICK_SLOTS};
use lw_draw::platform::*;
use lw_draw::{gfx, png};
use lw_shared::content::Content;
use std::sync::Arc;
use std::time::{Duration, Instant};

struct Args {
    headless: bool,
    frames: u64,
    shot: Option<String>,
    name: Option<String>,
    class: Option<u8>,
    server: Option<String>,
    size: (usize, usize),
    /// `--size` was given: keep that window size instead of maximising.
    size_given: bool,
    idle: bool,
    /// Headless: use the offset camera.
    offset_cam: bool,
    /// Headless: the minimap's zoom step (-2..=2).
    map_zoom: i8,
    busiest: bool,
    /// Headless only (FX-006 perf and readability): keep the screen full of effects.
    fx_storm: bool,
    /// Headless only (BUG-005): while any device (a grenade, a trap, a turret) is in sight, save
    /// every 4th frame to this folder as device-NNN.png (at most 60), for its whole life.
    device_shots: Option<String>,
    /// Headless: save every 6th frame inside a dungeon, at most 80 (`--frame-shots DIR`).
    frame_shots: Option<String>,
    /// Headless: once in, switch character, come back in, then quit (times each step).
    relog: bool,
    dungeon: bool,
    angle: f32,
    /// Headless: zoom in and out every frame, and report the slowest frame.
    zoom_sweep: bool,
    content: Option<String>,
    menu: Option<String>,
    user: Option<String>,
    pass: Option<String>,
    world: Option<usize>,
    stop: Option<String>,
    /// Headless: walk to a station (shop, exchange, bank, pets) and open it.
    station: Option<String>,
    /// Headless: draw the tooltips of these items (items.json keys, comma separated), side by side.
    tip: Option<String>,
    /// Headless: keep the chat line open (to see the open box).
    chat_open: bool,
    /// UI fixtures for screenshots: statuses shown as if on (`--fixture-status 1,5,12`) and a
    /// fixed mouse position in canvas pixels (`--mouse 640,650`). Display only.
    fixture_status: u64,
    /// Headless: states to fake for screenshots (`dead`, `fallen`, `bag`, `event`, `reconnect`).
    fixture: String,
    /// Headless: raw trade requests `op:a:b:code:qty:price;...`, one a second (refusal tests).
    send_trade: String,
    mouse_at: Option<(i32, i32)>,
    /// Headless UI fixture: clicks at canvas points on given frames (`--clicks x,y@f;...`).
    clicks: Vec<(i32, i32, u64)>,
    /// Headless right-button presses (`--rclicks x,y@frame;...`), held for that frame.
    rclicks: Vec<(i32, i32, u64)>,
    /// `--clicks-from-edit`: click frames count from when the layout editor came on.
    clicks_from_edit: bool,
    edit_frame: Option<u64>,
    /// Headless UI fixture: key presses on given frames (`--keys tab@f;shift+tab@f;space@f`).
    keys: Vec<(u8, bool, u64)>,
    /// Headless UI fixture: start with auto-fire on (`--autofire`).
    autofire: bool,
    /// Headless: end a few frames after an enemy shows a status mark (`--shot-on-mark`).
    shot_on_mark: bool,
    /// Headless: say this in chat once in the world.
    say: Option<String>,
    /// Headless: open this side-panel tab (inventory, equipment, stats, social).
    tab: Option<String>,
    /// Headless: open the bug report window with this text typed in (`--report-send`: and send it).
    report: Option<String>,
    report_send: bool,
    /// Headless: the admin panel's tab to show once it opens (players, reports, server).
    admin_tab: Option<String>,
    /// Headless: once the admin panel is open, send these requests (`op:arg:text;...`), aimed
    /// at the first other player listed (testing the server's admin checks).
    admin_do: Option<String>,
    /// Headless: walk up to this player and trade with them (`--trade-steps` says what to do).
    trade: Option<String>,
    trade_steps: String,
    /// Headless: right-click this player once they are in view (the trade menu).
    trade_menu: Option<String>,
    /// Write every item's data and icon to this folder and quit (`tools/item_viewer.py`).
    item_catalogue: Option<String>,
    /// Bring this content folder's items.json up to date with the game and quit.
    item_registry: Option<String>,
}

fn args() -> Args {
    let mut a = Args { headless: false, frames: 600, shot: None, name: None, class: None, server: None, size: (1280, 720), size_given: false, idle: false, offset_cam: false, map_zoom: 0, busiest: false, fx_storm: false, device_shots: None, frame_shots: None, relog: false, dungeon: false, angle: 0.0, zoom_sweep: false, content: None, menu: None, user: None, pass: None, world: None, stop: None, station: None, tip: None, chat_open: false, fixture_status: 0, fixture: String::new(), send_trade: String::new(), mouse_at: None, clicks: Vec::new(), rclicks: Vec::new(), clicks_from_edit: false, edit_frame: None, keys: Vec::new(), autofire: false, shot_on_mark: false, say: None, tab: None, report: None, report_send: false, admin_tab: None, admin_do: None, trade: None, trade_steps: String::new(), trade_menu: None, item_catalogue: None, item_registry: None };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--headless" => a.headless = true,
            "--item-catalogue" => a.item_catalogue = it.next(),
            "--item-registry" => a.item_registry = it.next(),
            "--idle" => a.idle = true,
            "--offset-cam" => a.offset_cam = true,
            "--map-zoom" => a.map_zoom = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--busiest" => a.busiest = true,
            "--fx-storm" => a.fx_storm = true,
            "--device-shots" => a.device_shots = it.next(),
            "--frame-shots" => a.frame_shots = it.next(),
            "--relog" => a.relog = true,
            "--zoom-sweep" => a.zoom_sweep = true,
            "--dungeon" => a.dungeon = true,
            "--content" => a.content = it.next(),
            "--menu" => a.menu = it.next(),
            "--station" => a.station = it.next(),
            "--tip" => a.tip = it.next(),
            "--chat-open" => a.chat_open = true,
            "--send-trade" => a.send_trade = it.next().unwrap_or_default(),
            "--fixture" => {
                a.fixture = it.next().unwrap_or_default();
                // `marks+12,5`: status ids added to enemies that already show a live mark.
                if let Some(list) = a.fixture.split(',').find_map(|f| f.strip_prefix("marks+")).map(|_| a.fixture.split_once("marks+").map_or("", |x| x.1).to_string()) {
                    let bits = list.split(['+', ',']).filter_map(|v| v.trim().parse::<u8>().ok()).fold(0u32, |m, s| m | lw_shared::status::shown_bits(1 << s));
                    render::EXTRA_MARKS.store(bits, std::sync::atomic::Ordering::Relaxed);
                }
            }
            "--fixture-status" => a.fixture_status = it.next().map_or(0, |v| v.split(',').filter_map(|n| n.trim().parse::<u32>().ok()).filter(|&n| n < 64).fold(0u64, |m, n| m | 1 << n)),
            "--autofire" => a.autofire = true,
            "--shot-on-mark" => a.shot_on_mark = true,
            // `--shot-on-marks N`: wait for an enemy showing at least N statuses at once.
            "--shot-on-marks" => {
                a.shot_on_mark = true;
                render::MARKS_WANTED.store(it.next().and_then(|v| v.parse().ok()).unwrap_or(1), std::sync::atomic::Ordering::Relaxed);
            }
            "--clicks-from-edit" => a.clicks_from_edit = true,
            "--clicks" | "--rclicks" => {
                let right = flag == "--rclicks";
                let list: Vec<(i32, i32, u64)> = it.next().unwrap_or_default().split(';').filter_map(|c| {
                    let (p, f) = c.split_once('@')?;
                    let (x, y) = p.split_once(',')?;
                    Some((x.parse().ok()?, y.parse().ok()?, f.parse().ok()?))
                }).collect();
                if right { a.rclicks = list } else { a.clicks = list }
            }
            "--keys" => {
                a.keys = it.next().unwrap_or_default().split(';').filter_map(|c| {
                    let (k, f) = c.split_once('@')?;
                    let (shift, k) = k.strip_prefix("shift+").map_or((false, k), |k| (true, k));
                    let code = match k {
                        "tab" => lw_draw::platform::KEY_TAB,
                        "space" => lw_draw::platform::KEY_SPACE,
                        "enter" => lw_draw::platform::KEY_ENTER,
                        "esc" => lw_draw::platform::KEY_ESC,
                        // A letter or digit key: `f` (interact, on the item under `--mouse`), `2` (pack slot 2).
                        k if k.len() == 1 && k.as_bytes()[0].is_ascii_alphanumeric() => k.as_bytes()[0].to_ascii_uppercase(),
                        _ => return None,
                    };
                    Some((code, shift, f.parse().ok()?))
                }).collect()
            }
            "--mouse" => a.mouse_at = it.next().and_then(|v| v.split_once(',').and_then(|(x, y)| Some((x.parse().ok()?, y.parse().ok()?)))),
            "--say" => a.say = it.next(),
            "--tab" => a.tab = it.next(),
            "--report" => a.report = it.next(),
            "--report-send" => a.report_send = true,
            "--admin-tab" => a.admin_tab = it.next(),
            "--admin-do" => a.admin_do = it.next(),
            "--trade" => a.trade = it.next(),
            "--trade-menu" => a.trade_menu = it.next(),
            "--trade-steps" => a.trade_steps = it.next().unwrap_or_default(),
            "--frames" => a.frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(600),
            "--angle" => a.angle = it.next().and_then(|v| v.parse().ok()).unwrap_or(0.0),
            "--shot" => a.shot = it.next(),
            "--name" => a.name = it.next(),
            "--user" => a.user = it.next(),
            "--pass" => a.pass = it.next(),
            "--world" => a.world = it.next().and_then(|v| v.parse().ok()),
            "--stop" => a.stop = it.next(),
            "--class" => a.class = it.next().and_then(|v| v.parse().ok()),
            "--server" => a.server = it.next(),
            "--size" => {
                if let Some((w, h)) = it.next().as_deref().and_then(|v| v.split_once('x')) {
                    a.size = (w.parse().unwrap_or(1280), h.parse().unwrap_or(720));
                    a.size_given = true;
                }
            }
            other if !other.starts_with('-') => a.server = Some(other.to_string()),
            _ => {}
        }
    }
    a
}

/// Files that live beside the executable: the server address, and what was typed last time.
fn beside(file: &str) -> std::path::PathBuf {
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(file))).unwrap_or_else(|| file.into())
}

/// The new-account intro: not for this session, waiting for Pocket Dim, or playing since.
#[derive(Default, Clone, Copy, PartialEq)]
enum Intro {
    #[default]
    No,
    Waiting,
    Playing(f64),
}

/// Austin's voice lines (`content/sounds/voice/`), by name, and when each plays:
/// - NewAccountIntro: a new account's first character, in Pocket Dim; cut off if you leave it.
/// - 10ElitesKilled, 30Elites, 60ElitesKilled, 80ElitesKilled: your realm's elites slain
///   reaching that many, while you are in it.
/// - RealmClose: your realm starts collapsing, while you are in it.
/// - AbyssEntry: stepping into the Abyss. AbyssBossKilled: its last boss falls.
#[derive(Default)]
struct Announcer {
    intro: Intro,
    /// Each realm's elites slain and whether it was collapsing, once heard.
    elites: [Option<u8>; lw_shared::terrain::REALMS],
    collapsing: [Option<bool>; lw_shared::terrain::REALMS],
    in_abyss: bool,
}

/// How long the intro runs, in seconds (after this, leaving Pocket Dim has nothing to cut).
const INTRO_SECS: f64 = 17.0;

/// Elites slain that are announced, and their lines.
const ELITE_LINES: [(u8, &str); 4] = [(10, "10ElitesKilled"), (30, "30Elites"), (60, "60ElitesKilled"), (80, "80ElitesKilled")];

impl Announcer {
    fn frame(&mut self, g: &mut Game, now: f64) {
        let slain = std::mem::take(&mut g.slain);
        let lobby = g.in_lobby();
        match self.intro {
            Intro::Waiting if lobby => {
                audio::voice("NewAccountIntro");
                self.intro = Intro::Playing(now);
            }
            Intro::Playing(at) if !lobby && now - at < INTRO_SECS => {
                audio::stop_voice("NewAccountIntro");
                self.intro = Intro::No;
            }
            _ => {}
        }
        let here = g.map.realm_of(g.pos);
        for k in 0..lw_shared::terrain::REALMS {
            let st = g.realm_state(k);
            if st[0] & 1 == 0 {
                continue;
            }
            let (count, collapsing) = (st[2], st[4] > 0);
            if let (Some(before), true) = (self.elites[k], here == Some(k)) {
                if let Some(&(_, line)) = ELITE_LINES.iter().rev().find(|&&(at, _)| before < at && count >= at) {
                    audio::voice(line);
                }
            }
            if let (Some(false), true, true) = (self.collapsing[k], collapsing, here == Some(k)) {
                audio::voice("RealmClose");
            }
            self.elites[k] = Some(count);
            self.collapsing[k] = Some(collapsing);
        }
        // The Abyss: realm k's is pocket `ABYSS + k`.
        let abyss = g.inside().is_some_and(|s| (lw_shared::terrain::ABYSS..lw_shared::terrain::ABYSS + lw_shared::terrain::REALMS).contains(&s));
        if abyss && !self.in_abyss {
            audio::voice("AbyssEntry");
        }
        self.in_abyss = abyss;
        if abyss {
            let last = g.content.dungeons.iter().find(|d| d.id == "abyss-throne").map(|d| d.boss);
            if last.is_some_and(|b| slain.contains(&b)) {
                audio::voice("AbyssBossKilled");
            }
        }
    }
}

/// Where you are, for the music. Menus, Pocket Dim, the hideout and realms loop a track; a
/// dungeon plays a random playlist for the whole visit; event boss music starts with the world
/// event's boss within `audio::BOSS_NEAR` tiles and lasts until it has been out of range
/// `audio::BOSS_LINGER` seconds (`heard` keeps it: the monster id, whether event, and when).
fn music_scene(g: &Game, now: f64, heard: &mut Option<(String, bool, f64)>) -> audio::Scene {
    if g.map.in_hideout(g.pos) {
        *heard = None;
        return audio::Scene::Hideout;
    }
    if g.in_lobby() {
        *heard = None;
        return audio::Scene::Lobby;
    }
    if let Some(d) = g.inside().and(g.dungeon).map(|d| g.content.dungeon(d).id.clone()) {
        *heard = None;
        return audio::Scene::Dungeon(d);
    }
    let (past, me) = (g.past_tick(now), g.me_at(1.0));
    if g.journal.event.active {
        let boss = g.journal.event.boss;
        let near = g.ents.iter().filter(|(id, _)| **id & MONSTER_BIT != 0).filter(|(_, e)| e.kind() == boss).any(|(_, e)| {
            let p = e.at(past);
            (p.0 - me.0).hypot(p.1 - me.1) < audio::BOSS_NEAR
        });
        if near {
            *heard = Some((g.content.monster(boss).id.clone(), true, now));
        }
    }
    match heard.clone() {
        Some((id, _, seen)) if now - seen < audio::BOSS_LINGER => return audio::Scene::Event(id),
        _ => *heard = None,
    }
    audio::Scene::Realm(lw_shared::zones::THEME_IDS[g.map.zone(g.pos) as usize % lw_shared::zones::THEMES].to_string())
}

/// Plays the game by itself, for testing: through the portal, hunt the nearest monster in
/// the way its class should, use the ability, drink when hurt. Returns the controls and any
/// action to send.
fn autopilot(g: &Game, now: f64, dungeon: bool, keyed: bool) -> (Controls, Option<(u8, u8)>) {
    let me = g.me_at(1.0);
    let past = g.past_tick(now);
    let range = lw_shared::item::weapon_reach(&g.content, g.class, g.equip[0]) as f32 / ONE as f32;
    let mut c = Controls::default();
    let toward = |x: f32, y: f32| game::angle_of(y - me.1, x - me.0);
    if g.in_lobby() {
        // Walk to the portal and step through.
        let k = (0..lw_shared::terrain::REALMS).find(|&k| g.realm_state(k)[0] & 1 != 0 && g.realm_state(k)[0] & 2 == 0 && g.realm_state(k)[4] == 0).unwrap_or(0);
        let gate = g.map.realm_portal(k);
        c.mv = Some(toward(gate.x as f32 / ONE as f32, gate.y as f32 / ONE as f32));
        return (c, g.portal_here().map(|_| (ACT_ENTER, 0)));
    }
    if dungeon && !g.in_dungeon() {
        // Use the key once out in the realm, then take the portal it opens.
        if matches!(g.portal_here(), Some(game::Here::Dungeon { .. })) {
            return (c, Some((ACT_ENTER, 0)));
        }
        if let Some(p) = g.portals.iter().min_by(|a, b| (a.x - me.0).hypot(a.y - me.1).total_cmp(&(b.x - me.0).hypot(b.y - me.1))) {
            c.mv = Some(toward(p.x, p.y));
            return (c, None);
        }
        if let (false, Some(slot)) = (keyed, g.pack.iter().position(|&i| item::item(i).is_some_and(|i| i.slot == item::KEY))) {
            return (c, Some((ACT_USE, slot as u8)));
        }
    }
    let nearest = g
        .ents
        .iter()
        .filter(|(id, _)| **id & MONSTER_BIT != 0)
        .map(|(_, e)| (e.at(past), g.content.monster(e.kind()).boss))
        .map(|(p, boss)| (p, (p.0 - me.0).hypot(p.1 - me.1), boss))
        .min_by(|a, b| a.1.total_cmp(&b.1));
    match nearest {
        Some((p, d, _)) if d < 14.0 => {
            let to = toward(p.0, p.1);
            c.aim = to;
            c.reach = (d * 4.0).min(255.0) as u8;
            c.fire = d < range;
            let ab = item::worn_ability(g.class, g.equip[1]);
            // A charged ability (the Ninja's star) fires on release: hold about a second, let go.
            c.ability = d < range && g.me.mp >= ab.cost && (ab.charge.1 == 0 || now % 1.6 < 1.2);
            let side = if (now / 2.5) as i64 % 2 == 0 { 16384 } else { 49152u16 };
            c.mv = Some(if d > range * 0.75 { to } else if d < range * 0.4 { to.wrapping_add(32768) } else { to.wrapping_add(side) });
        }
        _ if g.in_dungeon() => {
            // Deeper in: along the way on, toward the boss's chamber.
            if let Some(p) = g.map.pocket_at(g.pos).map(|i| &g.map.pockets[i]) {
                let to = p.onward(g.pos).unwrap_or(p.boss);
                c.mv = Some(toward(to.x as f32 / ONE as f32, to.y as f32 / ONE as f32));
            }
        }
        _ => {
            // Walk to the nearest of the easiest camps.
            let camp = g.camps.iter().filter(|c| c.2 == 1).min_by(|a, b| (a.0 - me.0).hypot(a.1 - me.1).total_cmp(&(b.0 - me.0).hypot(b.1 - me.1)));
            if let Some(&(x, y, _)) = camp {
                c.mv = Some(toward(x, y));
            }
        }
    }
    c.aim = if c.fire || c.ability { c.aim } else { c.mv.unwrap_or(0) };
    if let Some(q) = g.quick_slot_of(0).filter(|_| (g.me.hp as u32) * 100 < g.me.max_hp as u32 * 35) {
        c.quick[q] = true;
    }
    if let Some(q) = g.quick_slot_of(1).filter(|_| (g.me.mp as u32) * 100 < g.me.max_mp as u32 * 20) {
        c.quick[q] = true;
    }
    (c, None)
}

/// How far from the cursor aim assist looks for an enemy, in tiles.
const AIM_ASSIST_TILES: f32 = 3.0;

/// Aim assist: when an enemy is within `AIM_ASSIST_TILES` of where the cursor points, aim
/// at it instead (the nearest to the cursor). Movement and everything else are untouched.
fn aim_assist(g: &Game, now: f64, mut c: Controls) -> Controls {
    let me = g.me_at(1.0);
    let past = g.past_tick(now);
    let a = c.aim as f32 / 65536.0 * std::f32::consts::TAU;
    let r = c.reach as f32 / 4.0;
    let cursor = (me.0 + a.cos() * r, me.1 + a.sin() * r);
    let target = g
        .ents
        .iter()
        .filter(|(id, _)| **id & MONSTER_BIT != 0)
        .map(|(_, e)| e.at(past))
        .map(|p| (p, (p.0 - cursor.0).hypot(p.1 - cursor.1)))
        .filter(|&(_, d)| d <= AIM_ASSIST_TILES)
        .min_by(|a, b| a.1.total_cmp(&b.1));
    if let Some((p, _)) = target {
        c.aim = game::angle_of(p.1 - me.1, p.0 - me.0);
        c.reach = ((p.0 - me.0).hypot(p.1 - me.1) * 4.0).min(255.0) as u8;
    }
    c
}

/// Keyboard and mouse into one tick's controls. Movement and aim are relative to the screen,
/// so they are turned by the camera's angle to get world directions.
#[allow(clippy::too_many_arguments)]
/// `rmb_ok`: the right button is the ability (not when it is over the side panel).
fn controls(ev: &Events, centre: (f32, f32), tile: f32, camera: u16, fire: bool, quick: [bool; QUICK_SLOTS], at_portal: bool, rmb_ok: bool) -> Controls {
    let dx = ev.down(b'D') as i32 - ev.down(b'A') as i32;
    let dy = ev.down(b'S') as i32 - ev.down(b'W') as i32;
    let (ax, ay) = (ev.mouse.0 as f32 - centre.0, ev.mouse.1 as f32 - centre.1);
    Controls {
        mv: (dx != 0 || dy != 0).then(|| game::angle_of(dy as f32, dx as f32).wrapping_add(camera)),
        aim: game::angle_of(ay, ax).wrapping_add(camera),
        reach: (ax.hypot(ay) / tile * 4.0).min(255.0) as u8,
        fire,
        // Space steps through a portal when standing at one; anywhere else it is the ability.
        ability: (ev.down(KEY_SPACE) && !at_portal) || (ev.rmb && rmb_ok),
        quick,
    }
}

/// Seconds without a word from the server before the connection is taken for dead and the
/// game reconnects.
const SILENCE_SECS: f64 = 6.0;

fn main() {
    boot::begin();
    // Panics and failed starts leave a note beside the game (DIST-02: no console on Windows).
    crash::install(beside("crash.log"));
    let mut args = args();
    // Before the pack is loaded: a pack whose registry is behind the game is refused.
    if let Some(dir) = args.item_registry.take() {
        // `lotl --item-registry <content folder>`: rows the file has are kept as written,
        // new designs are added, ones the game no longer makes are marked retired.
        use lw_shared::itemdef::Registry;
        let path = std::path::Path::new(&dir).join(lw_shared::content::ITEMS_FILE);
        let old = match std::fs::read_to_string(&path) {
            Ok(text) => Registry::parse(&text).unwrap_or_else(|e| {
                eprintln!("{e}");
                std::process::exit(1)
            }),
            Err(_) => Registry::default(),
        };
        let new = old.merged();
        let (added, retired) = (new.defs.len() - old.defs.len(), new.defs.iter().filter(|d| d.retired).count());
        if let Err(e) = std::fs::write(&path, new.write()) {
            eprintln!("{}: {e}", path.display());
            std::process::exit(1);
        }
        println!("{}: {} designs ({added} added, {retired} retired)", path.display(), new.defs.len());
        return;
    }
    // The content pack: beside the executable in a tester's copy, or in the working folder
    // when run from the source tree.
    // A player's install has content.pak (built by the launcher) instead of the folder.
    let dir = args.content.clone().map(std::path::PathBuf::from).unwrap_or_else(|| if beside("content").is_dir() || beside("content.pak").is_file() { beside("content") } else { "content".into() });
    if args.content.is_none() && !beside("content").is_dir() && beside("content.pak").is_file() {
        if let Err(e) = lw_shared::pak::mount(&dir, &beside("content.pak")) {
            crash::fail(&format!("content.pak cannot be read: {e}"));
            return;
        }
    }
    let content = match Content::load(&dir) {
        Ok(c) => Arc::new(c),
        Err(e) => {
            crash::fail(&format!("The content folder ({}) cannot be used:\n  {e}", dir.display()));
            return;
        }
    };
    boot::mark("content pack read");
    if let Some(out) = args.item_catalogue.take() {
        let art = assets::Art::load(&dir, content.clone());
        match catalogue::write(&art, &content, std::path::Path::new(&out)) {
            Ok(n) => println!("item catalogue: {n} items written to {out}"),
            Err(e) => eprintln!("item catalogue: {e}"),
        }
        return;
    }
    // The window first, with a loading card in it, then the art: the game is seen to start at
    // once rather than after a wait with nothing on screen.
    let mut window = match Window::open("Land of the Lost", args.size.0, args.size.1, args.headless) {
        Ok(w) => w,
        Err(e) => {
            crash::fail(&format!("The window cannot open: {e}"));
            return;
        }
    };
    // Start maximised (Austin 2026-12-18, UX-127), unless a size was asked for.
    if !args.size_given {
        window.maximize();
    }
    boot::mark("window open");
    let mut ev = Events::new(args.size.0, args.size.1);
    let mut canvas = gfx::Canvas::new(args.size.0, args.size.1);
    {
        let font = lw_draw::Fonts::load().body;
        front::first_card(&mut canvas, &font, 0.0);
        window.present(&canvas);
        boot::mark("loading card shown");
    }
    let mut art = assets::Art::load(&dir, content.clone());
    boot::mark("art loaded");
    // The loading screen (Austin, 2026-12-15: a proper one, like the launcher's splash) stays
    // up until the classes and the town's keepers are built, so the menu opens with everything
    // it shows ready. Monsters are built on the side as they come near. At most 30 s, in case
    // the builder thread could not start.
    {
        let shown = Instant::now();
        art.rescale(50);
        loop {
            window.poll(&mut ev);
            if ev.quit {
                boot::mark("window closed while loading");
                return;
            }
            let (done, total) = art.loading();
            let now = shown.elapsed().as_secs_f64();
            if done >= total || now > 30.0 {
                break;
            }
            let shrink = canvas_shrink(ev.size);
            canvas.resize((ev.size.0 / shrink).max(640), (ev.size.1 / shrink).max(360));
            front::loading_screen(&mut canvas, &art, now, done, total, &format!("Preparing heroes and keepers  {done} / {total}"));
            window.present(&canvas);
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        boot::mark("loading screen done");
        // For checking the look: LOTL_LOADING_SHOT=out.png draws it half way and saves it.
        if let Ok(path) = std::env::var("LOTL_LOADING_SHOT") {
            let (_, total) = art.loading();
            front::loading_screen(&mut canvas, &art, 1.0, total / 2, total.max(1), &format!("Preparing heroes and keepers  {} / {total}", total / 2));
            let _ = std::fs::write(&path, png::encode_rgb(canvas.w, canvas.h, &canvas.px));
        }
    }

    // The username and world from last time (never the password). The server's address is built
    // in (set LOTL_SERVER=host:port when building to change it); --server overrides it for
    // development.
    let saved = std::fs::read_to_string(beside("lotl.cfg")).or_else(|_| std::fs::read_to_string(beside("livingworld.cfg"))).unwrap_or_default();
    let mut saved = saved.lines().map(str::trim);
    let server = args.server.clone().unwrap_or_else(|| option_env!("LOTL_SERVER").unwrap_or("127.0.0.1:7777").to_string());
    let user = args.user.clone().or_else(|| saved.next().map(str::to_string)).unwrap_or_default();
    let mut front = front::Front::new(user, server, saved.next().unwrap_or("").to_string());
    front.space = space::Space::load(&dir);
    if !args.headless {
        front.remember_file = Some(beside("login.dat"));
        front.load_remembered();
    }
    if args.headless {
        if front.user.is_empty() {
            front.user = "Tester".into();
        }
        front.pass = args.pass.clone().unwrap_or_else(|| "tester-pass".into());
        if args.frames > 0 {
            let stop = match args.stop.as_deref() {
                Some("login") => Some(front::Screen::Login),
                Some("worlds") => Some(front::Screen::Worlds),
                Some("characters") => Some(front::Screen::Characters),
                Some("create") => Some(front::Screen::Create),
                Some("graveyard") => {
                    front.graveyard_open = true;
                    Some(front::Screen::Characters)
                }
                _ => None,
            };
            let name = args.name.clone().unwrap_or_else(|| front.user.clone());
            front.fixture = args.fixture.clone();
            front.auto = Some(front::Auto { world: args.world, name, class: args.class.map(|c| c % CLASS_COUNT as u8).unwrap_or(lw_shared::class::KNIGHT), stop });
        }
    }
    let remember = |front: &front::Front| {
        let _ = std::fs::write(beside("lotl.cfg"), format!("{}\n{}\n", front.user, front.last_world));
    };

    let start = Instant::now();
    let mut session: Option<(Game, net::Link)> = None;
    // When the server was last heard from. It sends 15 snapshots a second, so a long silence
    // means the connection is dead even if it has not closed (a dropped Wi-Fi, say).
    let mut news_at = 0.0f64;
    let (mut lag_seen, mut lag_lines) = (0u64, 0u32);
    // The last session's lag.log is kept as lag.old.log (DIST-02: a relaunch after a crash
    // used to wipe it).
    crash::keep_last(&beside("lag.log"));
    let _ = std::fs::write(beside("lag.log"), if cfg!(debug_assertions) { "built without --release (fine for testing, use cargo run --release to play)\n" } else { "" });
    let (mut acc, mut last) = (0.0f64, 0.0f64);
    let mut autofire = args.autofire;
    // Drinks asked for since the last tick, per quick slot.
    let mut drink = [false; QUICK_SLOTS];
    let mut hud = ui::Hud::default();
    hud.map_zoom = args.map_zoom;
    let mut stations = trade::Trade::default();
    let mut ascend = prestige::Prestige::default();
    let mut insure = insurance::Insurance::default();
    let mut journeys = missions::Windows::default();
    // Headless "rewards:take": frames the chest has stood open, then Take all once (BUG-010 check).
    let mut chest_open_frames = 0u32;
    let mut talk = chat::Chat::default();
    let mut barter = barter::Barter::default();
    // Which windows were open last frame (see the one-window rule in the frame).
    let mut last_windows = 0u16;
    let mut trade_script = barter::Script::default();
    let mut admin = admin::Admin::default();
    let mut layout_ed = layout_edit::LayoutEdit::default();
    let mut reporter = report::Reporter::default();
    let mut last_said = 0.0;
    // A friend's world picked from the friends list: (world, friend, the class played now).
    let mut join_world: Option<(String, String, u8)> = None;
    // After hopping to a friend's world: whom to teleport to, and when.
    let mut tp_after: Option<(String, f64)> = None;
    let settings_path = beside("settings.cfg");
    let mut settings = ui::Settings::load(&settings_path);
    settings.offset_cam |= args.offset_cam;
    let mut page = match args.menu.as_deref() {
        Some("settings") => ui::Page::Settings,
        Some("controls") => ui::Page::Controls,
        Some("sound") => ui::Page::Sound,
        Some(m) if ui::settings_category(m) => ui::Page::Settings,
        Some("shop") => ui::Page::Shop,
        Some("pass") => ui::Page::Pass,
        Some("calendar") => ui::Page::Calendar,
        Some(_) => ui::Page::Main,
        None => ui::Page::Closed,
    };
    // Sound: only with a window (a headless run is silent). Music follows where you are.
    boot::mark("settings read");
    audio::start(&dir, settings.sound, !args.headless, beside("sound.log"));
    boot::mark("sound started");
    let mut director = audio::Director::new(audio::MusicMap::load(&dir.join("music")));
    boot::mark("music map read");
    let mut volumes = settings.sound;
    let mut boss_heard: Option<(String, bool, f64)> = None;
    let mut announcer = Announcer::default();
    // The camera's turn, in turns: 0 is north up. Q and E turn it; Z sets it straight.
    let mut turn = args.angle / 360.0;
    let mut tiles_across = settings.zoom as f32;
    let mut quit = false;
    let (mut sweep_frame, mut worst_zoom_ms, mut worst_frame_ms) = (0u32, 0f64, 0f64);
    let mut net_hist: std::collections::VecDeque<(f64, u64)> = std::collections::VecDeque::new();
    let mut meter = ui::Meter { fps: 0.0, frame_ms: 0.0, worst_ms: 0.0, kbps: 0.0, sprites: 0, bullets: 0 };
    let (mut frames, mut window_frames, mut window_start, mut window_bytes, mut busy) = (0u64, 0u32, 0.0f64, 0u64, 0.0f64);
    let (mut busiest, mut busiest_px) = (0usize, Vec::new());
    let mut device_saved = 0u32;
    let mut frame_saved = 0u32;
    let (mut keyed, mut last_act, mut seen) = (false, 0.0f64, [false; 3]);
    let mut dps_said = false;
    // --relog: frames since entering the world, and switches done.
    let (mut world_frames, mut relogs) = (0u32, 0u32);
    // Headless: the slowest frame drawn in the world, and how many took over 50 ms.
    let (mut worst_world_ms, mut slow_world) = (0f64, 0u32);
    // Headless: every world frame's time, for the percentiles printed at the end (PERF-001).
    let mut world_ms: Vec<f32> = Vec::new();
    // The first 120 frames after first stepping into a dungeon: the slowest, and how many
    // over 50 ms (Phase A: monsters met for the first time).
    let (mut dungeon_frames, mut worst_dungeon_ms, mut slow_dungeon) = (0u32, 0f64, 0u32);
    let preload = std::env::var("LOTL_PRELOAD").map_or(true, |v| v.trim() != "0");

    loop {
        window.poll(&mut ev);
        let now = start.elapsed().as_secs_f64();
        let dt = (now - last).min(0.25);
        last = now;
        if ev.quit {
            boot::mark("window closed");
            break;
        }

        // The picture is drawn at the window's size, or at half of it on very large screens.
        let shrink = canvas_shrink(ev.size);
        canvas.resize((ev.size.0 / shrink).max(640), (ev.size.1 / shrink).max(360));
        let mouse = ev.mouse;
        ev.mouse = (mouse.0 / shrink as i32, mouse.1 / shrink as i32);
        if args.headless {
            if let Some(m) = args.mouse_at {
                ev.mouse = m;
            }
            // `--fixture scroll` (or `scroll+N`): the wheel turns down over `--mouse` for the last
            // 40 (N) frames, to shoot further down a scrolled window (Settings > Controls).
            let turns = args.fixture.split(',').find_map(|f| f.strip_prefix("scroll").map(|n| n.strip_prefix('+').and_then(|n| n.parse().ok()).unwrap_or(40u64)));
            if turns.is_some_and(|n| frames + n >= args.frames) {
                ev.wheel = -1;
            }
            // Click frames count from the start, or from the layout editor's start.
            let from = if args.clicks_from_edit { args.edit_frame.unwrap_or(u64::MAX / 2) } else { 0 };
            for &(x, y, f) in &args.clicks {
                if frames == f + from {
                    (ev.mouse, ev.click) = ((x, y), true);
                }
            }
            // A scripted right press lasts its one frame.
            if !args.rclicks.is_empty() {
                ev.rmb = false;
            }
            for &(x, y, f) in &args.rclicks {
                if frames == f + from {
                    (ev.mouse, ev.rmb) = ((x, y), true);
                }
            }
            ev.keys[0x10] = false;
            // A listed key is also held down for its frame (Space casts the ability).
            for &(k, _, _) in &args.keys {
                ev.keys[k as usize] = false;
            }
            for &(k, shift, f) in &args.keys {
                if frames == f {
                    ev.pressed.push(k);
                    ev.keys[k as usize] = true;
                    ev.keys[0x10] = shift;
                }
            }
        }
        let view_w = canvas.w as i32 - ui::SIDEBAR;
        textbox::frame(&mut ev);
        // The wheel over the chat box scrolls the chat, not the camera.
        if let Some((g, _)) = &session {
            if talk.wheel(&ev, g.chat.len()) {
                ev.wheel = 0;
            }
            if stations.wheel(&ev) || admin.wheel(&ev) {
                ev.wheel = 0;
            }
            // Over the sidebar the wheel never zooms the camera; over the minimap it zooms it.
            hud.side_wheel = 0;
            if ev.wheel != 0 && ev.mouse.0 >= view_w {
                // Below the minimap it scrolls the Social lists (`ui::side_list`).
                hud.side_wheel = if ev.mouse.1 >= 200 { ev.wheel } else { 0 };
                if ev.mouse.1 < 200 {
                    hud.map_zoom = (hud.map_zoom + ev.wheel.signum() as i8).clamp(-2, 2);
                }
                ev.wheel = 0;
            }
        }
        if ev.wheel != 0 && session.is_some() && page == ui::Page::Closed {
            tiles_across = (tiles_across - ev.wheel as f32 * 2.0).clamp(16.0, 36.0);
            settings.zoom = tiles_across as u32;
        }
        tiles_across = settings.zoom as f32;
        // Keyboard focus (Tab through a window's buttons): only while a window is open and no
        // text field has the keyboard, so Tab, Enter and Space keep their game meaning otherwise.
        let window_open = session.as_ref().is_some_and(|(g, _)| {
            page != ui::Page::Closed || stations.open.is_some() || g.workshop.open.is_some() || ascend.open || insure.open || journeys.any() || g.pets.open || admin.open
        });
        hud.window_open = window_open;
        ui::focus_begin(&mut ev, window_open && !talk.typing && !reporter.open && !stations.typing() && !admin.typing());
        let before = settings;
        if args.zoom_sweep && session.is_some() {
            tiles_across = 26.0 + 10.0 * (sweep_frame as f32 * 0.37).sin();
            sweep_frame += 1;
        }
        let zoom_t = Instant::now();
        // The way-in screens show the characters larger than the world does.
        art.rescale(if session.is_some() { ((view_w as f32 / tiles_across) as i32).clamp(20, 110) } else { 50 });
        let zoom_ms = zoom_t.elapsed().as_secs_f64() * 1000.0;
        // The server's live projectile edits: shots drawn from the edited pack.
        if let Some((g, _)) = &session {
            art.follow_content(&g.content, g.content_rev);
            // Monsters in the snapshot, most of them still off screen: their skins are built
            // on the side before they are drawn.
            for (id, e) in &g.ents {
                if *id & MONSTER_BIT != 0 {
                    art.want(g.content.monster(EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext }.kind()).skin as usize);
                }
            }
            // A dungeon's roster as its portal comes near, or as it is entered: the first
            // frames inside do not build its monsters on the spot.
            // (`LOTL_PRELOAD=0` turns this off, to measure without it.)
            for d in g.dungeons_near(if preload { 18.0 } else { -1.0 }) {
                art.want_dungeon(g.content.dungeon(d));
            }
        }
        // Over the sprite budget: monster skins not drawn for a while are let go.
        art.end_frame();
        // The first rescale reads and builds every sprite: that is loading, not zooming.
        if sweep_frame > 1 {
            worst_zoom_ms = worst_zoom_ms.max(zoom_ms);
        }
        let t0 = Instant::now();

        let mut lost = args.headless && args.fixture.split(',').any(|f| f == "reconnect") && frames + 3 == args.frames;
        if let Some((g, link)) = &mut session {
            loop {
                match link.rx.try_recv() {
                    Ok(net::Msg::Data(b, at)) => {
                        news_at = now;
                        g.on_message(&b, at.duration_since(start).as_secs_f64());
                    }
                    Ok(net::Msg::Closed) | Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        lost = true;
                        break;
                    }
                    Err(std::sync::mpsc::TryRecvError::Empty) => break,
                }
            }
            if now - news_at > SILENCE_SECS {
                lost = true;
            }

            // The bug report window and the admin panel's text boxes take the keyboard first.
            let report_enter = reporter.keys(&mut ev);
            if let Some(req) = admin.keys(&mut ev, g) {
                link.send(&req.encode());
            }
            if args.headless && g.have_state && g.ticks > 30 {
                if let Some(text) = args.report.take() {
                    reporter.fill(&text);
                }
                if let Some(t) = args.admin_tab.as_deref() {
                    admin.show_tab(t, g);
                }
                if let (Some(p), true) = (&g.admin, now - last_said > 1.0) {
                    let target = p.players.iter().find(|q| q.ch != p.me).map_or(p.me, |q| q.ch);
                    // `realm;...`: wait until out of Pocket Dim and the hideout first (spawning
                    // is refused in safe places; UX-102 live-enemy shots).
                    if args.admin_do.as_deref().is_some_and(|l| l.starts_with("realm;")) && !g.in_lobby() && !g.map.in_hideout(g.pos) {
                        args.admin_do = args.admin_do.take().map(|l| l["realm;".len()..].to_string());
                    }
                    // `dungeon;...`: wait until inside a dungeon, and show the layout editor
                    // there (EDIT-004 screenshots).
                    if args.admin_do.as_deref().is_some_and(|l| l.starts_with("dungeon;")) && g.dungeon.is_some() && g.carved().is_some() {
                        args.admin_do = args.admin_do.take().map(|l| l["dungeon;".len()..].to_string());
                        layout_ed.on = true;
                        (admin.open, args.admin_tab) = (false, None);
                        args.edit_frame = Some(frames);
                    }
                    // `place;...`: wait until standing in a realm place (EDIT-009 screenshots).
                    if args.admin_do.as_deref().is_some_and(|l| l.starts_with("place;")) && g.place_here().is_some() {
                        args.admin_do = args.admin_do.take().map(|l| l["place;".len()..].to_string());
                        layout_ed.on = true;
                        (admin.open, args.admin_tab) = (false, None);
                        args.edit_frame = Some(frames);
                    }
                    if let Some(list) = args.admin_do.take_if(|l| !l.starts_with("realm;") && !l.starts_with("dungeon;") && !l.starts_with("place;")) {
                        let (first, rest) = list.split_once(';').map_or((list.as_str(), None), |(a, b)| (a, Some(b.to_string())));
                        // `op:arg:text[:target]`: the target is the first other player unless given.
                        let mut f = first.splitn(4, ':');
                        let (op, arg, text) = (f.next().and_then(|v| v.parse().ok()).unwrap_or(0), f.next().and_then(|v| v.parse::<i64>().ok()).unwrap_or(0) as u32, f.next().unwrap_or(""));
                        let target = f.next().and_then(|v| v.parse().ok()).unwrap_or(target);
                        link.send(&lw_protocol::admin::AdminReq { op, target, arg, text: text.into() }.encode());
                        args.admin_do = rest;
                        last_said = now;
                    }
                }
            }
            // One window at a time (Austin, 2026-12-13: no UI over UI): the one opened last
            // stays and the rest close. A player trade under way closes every other window.
            {
                let open = [stations.open.is_some(), g.workshop.open.is_some(), ascend.open, journeys.any(), g.pets.open, reporter.open, admin.open, page != ui::Page::Closed, insure.open];
                let mask = open.iter().enumerate().fold(0u16, |m, (k, &o)| m | (o as u16) << k);
                let fresh = mask & !last_windows;
                let keep = if g.barter.is_some() { 0 } else if fresh != 0 { fresh & fresh.wrapping_neg() } else { mask };
                if mask & !keep != 0 {
                    let shut = |k: usize| mask & !keep & (1 << k) != 0;
                    if shut(0) {
                        while stations.esc() {}
                    }
                    if shut(1) {
                        g.workshop.open = None;
                    }
                    if shut(2) {
                        ascend.open = false;
                    }
                    if shut(3) {
                        journeys.esc();
                    }
                    if shut(4) {
                        g.pets.open = false;
                    }
                    if shut(5) {
                        reporter.esc();
                    }
                    if shut(6) {
                        admin.open = false;
                    }
                    if shut(7) {
                        page = ui::Page::Closed;
                    }
                    if shut(8) {
                        insure.open = false;
                    }
                }
                last_windows = mask & keep;
            }
            // Chat first: while a line is being typed, the keys are the chat's alone.
            let can_talk = page == ui::Page::Closed && stations.open.is_none() && g.workshop.open.is_none() && !ascend.open && !insure.open && !journeys.any() && !g.pets.open && !reporter.open && g.have_state;
            if let Some(text) = talk.keys(&mut ev, can_talk) {
                link.send(&lw_protocol::chat::encode_say(&text));
            }
            // The bank's search box, while it has the keyboard, takes the keys the same way.
            stations.keys(&mut ev);
            if args.headless && g.have_state && g.ticks > 30 {
                // Several lines split by "||", a second apart (the server's chat limit).
                if let Some(text) = args.say.take_if(|_| now - last_said > 1.0) {
                    let (first, rest) = text.split_once("||").map_or((text.as_str(), None), |(a, b)| (a, Some(b.to_string())));
                    link.send(&lw_protocol::chat::encode_say(first.trim()));
                    args.say = rest;
                    last_said = now;
                }
                g.fixture_status = args.fixture_status;
                if !args.send_trade.is_empty() && now - last_said > 1.0 && g.trade.is_some() && frames + 40 >= args.frames {
                    let list = std::mem::take(&mut args.send_trade);
                    let (first, rest) = list.split_once(';').map_or((list.as_str(), ""), |(a, b)| (a, b));
                    let f: Vec<u64> = first.split(':').map(|v| v.parse().unwrap_or(0)).collect();
                    let n = |k: usize| f.get(k).copied().unwrap_or(0);
                    g.trade_req(link, &lw_protocol::TradeReq { op: n(0) as u8, a: n(1) as u8, b: n(2) as u8, code: n(3), qty: n(4) as u32, price: n(5) });
                    args.send_trade = rest.to_string();
                    last_said = now;
                }
                let fixture = args.fixture.clone();
                let fx = |n: &str| fixture.split(',').any(|f| f == n);
                if fx("dead") || fx("fallen") {
                    g.me.flags |= lw_protocol::SELF_DEAD;
                    g.fell_for_good = fx("fallen");
                }
                if fx("bag") {
                    use lw_shared::item::{def_gear, Mods};
                    let pick = |key: &str, rarity: u8| g.content.items.by_key(key).and_then(|d| lw_shared::item::item(def_gear(d.def))).map_or(0, |mut it| {
                        it.mods = Mods { rarity, ..it.mods };
                        it.gear()
                    });
                    let items = [pick("sword-longsword", 2), pick("shield-steel-buckler", 1), pick("ring-signet-ring-of-vit", 0), pick("robe-cope", 3), 0, 0, 0, 0];
                    // Kept under the player every frame (the autopilot walks on; PRR-005).
                    let (x, y) = (g.pos.x as f32 / game::UNITS, g.pos.y as f32 / game::UNITS);
                    g.bags.retain(|b| b.items != items);
                    g.bags.push(game::Bag { x, y, items });
                }
                stress_fixture(g, &fixture);
                if let Some(n) = fixture.split(',').find_map(|f| f.strip_prefix("needs")?.parse::<usize>().ok()) {
                    workshop::FIXTURE_NEEDS.with(|k| k.set(n));
                }
                if fx("pass") {
                    // Battle pass shots: tiers 1-5 reached and claimed on both tracks, 6 claimable.
                    let st = &mut g.journal.state;
                    st.points = st.points.max(6 * lw_shared::journey::PASS_STEP);
                    (st.premium, st.free, st.prem) = (true, 0b1_1111, 0b1_1111);
                }
                if fx("ask") && g.barter_asks.is_empty() {
                    // A trade request from a made-up player, for shots of the request card.
                    g.barter_asks.push((u16::MAX, "Kestrel".into(), now));
                }
                if fx("event") && !g.journal.event.active {
                    let boss = g.content.regions.iter().find_map(|r| r.boss).unwrap_or(0);
                    let realm = g.map.realm_of(g.pos).unwrap_or(0) as u8;
                    g.journal.event = lw_shared::journey::EventView { active: true, boss, realm, secs_left: 1059, hp_pct: 64, season: 1, ..Default::default() };
                    g.journal.got_at = now;
                }
                if args.chat_open && args.say.is_none() && !talk.typing {
                    talk.start("");
                }
            }
            if let Some(t) = args.tab.as_deref() {
                hud.tab = match t {
                    "stats" => ui::Tab::Stats,
                    "gear" | "equipment" => ui::Tab::Gear,
                    "social" | "clan" | "ignored" => ui::Tab::Social,
                    _ => ui::Tab::Inventory,
                };
                hud.social_page = match t {
                    "clan" => 1,
                    "ignored" => 2,
                    _ => hud.social_page,
                };
            }

            // Keys that are not held controls.
            if ev.hit(b'T') {
                autofire = !autofire;
            }
            if ev.hit(KEY_F3) {
                settings.perf = !settings.perf;
            }
            hud.detail = settings.perf;
            let pets_esc = page == ui::Page::Closed && g.pets.open && ev.hit(KEY_ESC);
            if pets_esc {
                g.pets.open = false;
            } else if settings.binding.is_some() {
                // Esc while choosing a key on the Controls page only cancels that.
            } else if ev.hit(KEY_ESC) && !(page == ui::Page::Closed && (layout_ed.esc() || barter.esc(g) || reporter.esc() || admin.esc() || stations.esc() || g.workshop.esc() || ascend.esc() || insure.esc() || journeys.esc())) {
                page = if page == ui::Page::Closed { ui::Page::Main } else if page == ui::Page::Main { ui::Page::Closed } else { ui::Page::Main };
            }
            let menu_open = page != ui::Page::Closed;
            let typing = talk.typing;
            if !menu_open && !typing {
                for (q, &key) in settings.keys.quick.iter().enumerate() {
                    drink[q] |= key != 0 && ev.hit(key);
                }
                // The inventory keys, RotMG-style: use what is in that pack slot (equip gear
                // that fits, drink a consumable, open a key's dungeon).
                for (p, &key) in settings.keys.pack.iter().enumerate() {
                    if key != 0 && ev.hit(key) && g.pack[p] != 0 {
                        g.action(link, ACT_USE, p as u8, 0);
                    }
                }
            }
            if ev.hit(b'R') && !g.in_lobby() && !menu_open {
                // The server refuses until the teleport cooldown runs out; say so.
                if g.teleport_wait() > 0 {
                    hud.denied_at = now;
                } else {
                    g.action(link, ACT_RECALL, 0, 0);
                }
            }
            let at_portal = g.portal_here().is_some();
            let at_anvil = workshop::near(g).is_some();
            let at_pets = g.at_sitter();
            let at_ascend = prestige::near(g);
            let at_wayfinder = missions::near(g);
            let at_insure = insurance::near(g);
            let at_rewards = missions::near_chest(g);
            let at_station = trade::station(g).is_some() || at_anvil || at_pets || at_ascend || at_wayfinder || at_insure || at_rewards;
            if ev.hit(KEY_SPACE) && at_portal {
                g.action(link, ACT_ENTER, 0, 0);
            } else if ev.hit(KEY_SPACE) && at_anvil && !menu_open {
                workshop::space(g);
            } else if ev.hit(KEY_SPACE) && at_ascend && !menu_open {
                ascend.space();
            } else if ev.hit(KEY_SPACE) && at_insure && !menu_open {
                insure.space();
            } else if ev.hit(KEY_SPACE) && at_wayfinder && !menu_open {
                journeys.space();
            } else if ev.hit(KEY_SPACE) && at_rewards && !menu_open {
                journeys.chest_space();
            } else if ev.hit(KEY_SPACE) && at_pets && !menu_open {
                g.pets.open = !g.pets.open;
            } else if ev.hit(KEY_SPACE) && at_station && !menu_open {
                if let Some(kind) = stations.space(g) {
                    g.action(link, kind, 0, 0);
                }
            }
            turn += (ev.down(b'E') as i32 - ev.down(b'Q') as i32) as f32 * dt as f32 * 0.33 * settings.turn_speed as f32 / 100.0;
            if ev.hit(b'Z') {
                turn = 0.0;
            }
            render::REDUCE_FX.store(settings.reduce_fx, std::sync::atomic::Ordering::Relaxed);
            ui::REDUCE_MOTION.store(settings.reduce_motion, std::sync::atomic::Ordering::Relaxed);
            let camera = (turn.rem_euclid(1.0) * 65536.0) as u32 as u16;
            let tile = art.tile_px as f32;
            // The offset camera puts you low on the screen, so more of what lies ahead (up the
            // screen) shows; the camera's centre moves that far up the screen in the world.
            let lift = if settings.offset_cam { canvas.h as f32 * 0.22 } else { 0.0 };
            let centre = (view_w as f32 * 0.5, canvas.h as f32 * 0.5 + lift);

            // Fixed 30 Hz simulation, however fast frames are drawn. After a stall (the
            // window being dragged, say) the backlog is dropped, not sent as a burst.
            acc += dt;
            if acc > 5.0 * TICK_SECS {
                acc = TICK_SECS;
            }
            while acc >= TICK_SECS {
                acc -= TICK_SECS;
                let c = if args.idle || (menu_open && !args.headless) {
                    Controls::default()
                } else if let (true, Some(want)) = (args.headless, &args.station) {
                    // Pets: into the hideout as for the bank, then over to the Pet Sitter.
                    let mut dummy_ctl = None;
                    let (mv, act) = if want == "wayfinder" {
                        let mv = missions::visit(g);
                        if mv.is_none() && !journeys.hub {
                            journeys.space();
                        }
                        (mv, None)
                    } else if let Some(tab) = want.strip_prefix("record") {
                        // "record", "record:bosses", "record:mastery"; "+demo" shows a full one.
                        if !journeys.record.open {
                            journeys.open_record();
                            journeys.record.show(tab);
                        }
                        if tab.ends_with("+demo") {
                            (g.record, g.records) = (record::demo(&g.content), 1);
                        }
                        (None, None)
                    } else if want.starts_with("insurance") {
                        let mv = insurance::visit(g);
                        if mv.is_none() && !insure.open && want == "insurance" {
                            insure.space();
                        }
                        (mv, None)
                    } else if want == "prestige" {
                        let mv = prestige::visit(g);
                        if mv.is_none() && !ascend.open {
                            ascend.space();
                        }
                        (mv, None)
                    } else if want.starts_with("dummy") && g.map.in_hideout(g.pos) {
                        let (c, arrived) = dummies::visit(g, want);
                        if arrived && !dps_said {
                            dps_said = true;
                            link.send(&lw_protocol::chat::encode_say("/dps"));
                        }
                        let mv = c.mv;
                        dummy_ctl = c.fire.then_some(c);
                        (mv, None)
                    } else if want.starts_with("rewards") && g.map.in_hideout(g.pos) {
                        // "rewards:look" walks up without opening it (to see the chest).
                        let mv = missions::visit_chest(g, want != "rewards" && want != "rewards:take");
                        if mv.is_none() && !journeys.chest && (want == "rewards" || want == "rewards:take") {
                            journeys.chest_space();
                        }
                        if journeys.chest && want == "rewards:take" {
                            chest_open_frames += 1;
                            if chest_open_frames == 30 {
                                eprintln!("headless: reward chest Take all sent");
                                // The same request the window's Take all sends.
                                g.action(link, ACT_JOURNEY + lw_shared::journey::OP_CHEST_TAKE, 255, 0);
                            }
                        }
                        (mv, None)
                    } else if want.starts_with("vein") {
                        // GATH-011 check: into the realm, to the nearest ore vein, and mine it.
                        // "vein:walk" mines a while, then walks off (the bar should stay put).
                        if g.in_lobby() {
                            let (c, act) = autopilot(g, now, false, true);
                            (c.mv, act.map(|a| a.0))
                        } else {
                            let me = g.me_at(1.0);
                            let (tx, ty) = (me.0 as i32, me.1 as i32);
                            let node = (ty - 30..=ty + 30).flat_map(|y| (tx - 30..=tx + 30).map(move |x| (x, y))).filter_map(|(x, y)| lw_shared::gather::node_at(&g.map, x, y)).filter(|n| n.kind < lw_shared::gather::COAL_SEAM && !g.gathering.is_spent(g, n.x, n.y)).min_by_key(|n| (n.x - tx).pow(2) + (n.y - ty).pow(2));
                            match node {
                                Some(n) if gather::near(g) == Some(n) => {
                                    let v = g.gathering.view;
                                    if want == "vein:walk" && (v.x, v.y) == (n.x, n.y) && v.count >= 2 {
                                        (Some(game::angle_of(n.y as f32 + 3.5 - me.1, n.x as f32 + 0.5 - me.0)), None)
                                    } else if (v.x, v.y) != (n.x, n.y) || v.state == lw_shared::gather::IDLE {
                                        (None, Some(ACT_GATHER))
                                    } else {
                                        (None, None)
                                    }
                                }
                                Some(n) if want == "vein:walk" && (g.gathering.view.x, g.gathering.view.y) == (n.x, n.y) && g.gathering.view.count >= 2 => {
                                    // Stand three tiles south, looking back at it.
                                    let (x, y) = (n.x as f32 + 0.5, n.y as f32 + 3.5);
                                    if (x - me.0).hypot(y - me.1) < 0.4 { (None, None) } else { (Some(game::angle_of(y - me.1, x - me.0)), None) }
                                }
                                Some(n) => (Some(game::angle_of(n.y as f32 + 1.5 - me.1, n.x as f32 + 0.5 - me.0)), None),
                                None => (None, None),
                            }
                        }
                    } else if want == "pets" && g.map.in_hideout(g.pos) {
                        (pets::visit(g), None)
                    } else if matches!(want.split([':', '@']).next().unwrap_or(""), "forge" | "scrap" | "smelt" | "plans" | "tools" | "cook" | "bench" | "enchant" | "alchemy") {
                        if g.map.in_hideout(g.pos) { (workshop::visit(g, want), None) } else { stations.visit(g, "bank") }
                    } else { stations.visit(g, if want == "pets" || want.starts_with("rewards") || want.starts_with("dummy") { "bank" } else { want }) };
                    if let (Some(kind), true) = (act, now - last_act > 0.5) {
                        last_act = now;
                        g.action(link, kind, 0, 0);
                    }
                    dummy_ctl.unwrap_or(Controls { mv, ..Controls::default() })
                } else if let (true, Some(name)) = (args.headless, args.trade.as_deref()) {
                    let (mv, r) = trade_script.tick(g, name, &args.trade_steps, now);
                    if let Some(r) = r {
                        g.trade_req(link, &r);
                    }
                    Controls { mv, ..Controls::default() }
                } else if args.headless && layout_ed.on {
                    // An admin editing a layout stands still (the `--clicks` land where meant).
                    Controls::default()
                } else if args.headless {
                    let (c, act) = autopilot(g, now, args.dungeon, keyed);
                    // `--dungeon --fixture portal`: stop at the key's portal, prompt showing (NPE-08).
                    let hold = args.fixture.split(',').any(|f| f == "portal") && matches!(g.portal_here(), Some(game::Here::Dungeon { .. }));
                    let (c, act) = if hold { (Controls::default(), None) } else { (c, act) };
                    if let (Some((kind, a)), true) = (act, now - last_act > 0.5) {
                        last_act = now;
                        keyed |= kind == ACT_USE;
                        g.action(link, kind, a, 0);
                    }
                    c
                } else {
                    // While editing a layout the mouse buttons paint and erase instead.
                    controls(&ev, centre, tile, camera, (ev.lmb || autofire) && !hud.busy && !stations.busy && !barter.busy && !layout_ed.on, drink, at_portal || at_station, !hud.busy && !layout_ed.on)
                };
                drink = [false; QUICK_SLOTS];
                let c = if settings.aim_assist { aim_assist(g, now, c) } else { c };
                if !g.tick(c, link) {
                    lost = true;
                }
            }
            let alpha = acc / TICK_SECS;
            g.frame(now, alpha, dt as f32);
            if g.have_state {
                director.play(&music_scene(g, now, &mut boss_heard));
                announcer.frame(g, now);
            }
            let mut pets = std::mem::take(&mut g.pets);
            pets.frame(g, now, alpha, dt as f32);
            g.pets = pets;

            g.mouse = ev.mouse;
            let me = g.me_at(alpha);
            // Headless `--fx-storm` (FX-006): every burst going off round you, the big ones
            // (grenade, pillars) beside you, and a status mark on everyone in sight, so the
            // drawing time and the screenshot show the worst case. Nothing is sent.
            if args.headless && args.fx_storm {
                let beat = (now * 2.0) as u64;
                if g.vfx.iter().filter(|f| !f.on_me).count() < 60 && (now * 2.0).fract() < dt * 2.0 {
                    let n = crate::props::BURSTS.len() as u64;
                    for k in 0..12u64 {
                        // One of the big ones (novas, pillars, the grenade) every beat, beside you.
                        let w = if k == 0 { (beat % (crate::props::GRENADE_BLAST as u64 + 1)) as u8 } else { ((beat * 12 + k) % n) as u8 };
                        let a = k as f32 * 0.5236 + beat as f32 * 0.3;
                        let r = if k == 0 { 2.0 } else { 3.0 + (k % 3) as f32 * 1.5 };
                        g.vfx.push(crate::vfx::Vfx::new(crate::vfx::VfxKind::Burst(w), me.0 + a.cos() * r, me.1 + a.sin() * r, now));
                    }
                }
                let ids: Vec<u16> = g.ents.keys().copied().collect();
                for id in ids {
                    g.marks.insert(id, 1 << ((id as u64 + beat / 2) % 17));
                }
            }
            // Headless `--station dummy:hover`: the mouse on the middle mannequin.
            if args.headless && args.station.as_deref() == Some("dummy:hover") && g.map.in_hideout(g.pos) {
                let p = lw_shared::dummy::spot(&g.map, 2);
                let (dx, dy) = (p.x as f32 / lw_shared::fx::ONE as f32 - me.0, p.y as f32 / lw_shared::fx::ONE as f32 - me.1);
                g.mouse = ((view_w as f32 * 0.5 + dx * tile) as i32, (canvas.h as f32 * 0.5 + lift + (dy - 0.6) * tile) as i32);
            }
            let view = {
                let a = camera as f32 / 65536.0 * std::f32::consts::TAU;
                let k = lift / tile;
                // Drunk: only the picture sways a few degrees, slowly; steering and aim keep
                // the true camera. Not with reduced screen effects.
                let drunk = lw_shared::status::has(g.smask(), lw_shared::status::DRUNK) && !settings.reduce_fx;
                let sway = if drunk { ((now * 1.3).sin() * 0.017 * 65536.0) as i32 } else { 0 };
                render::View::new(me.0 + a.sin() * k, me.1 - a.cos() * k, tile, view_w as f32, canvas.h as f32, camera.wrapping_add(sway as u16))
            };
            render::world(&mut canvas, &art, g, &view, now, alpha, settings.player_alpha(), settings.hit_ring, settings.pet_alpha(), settings.shot_alpha(), settings.health_bars);
            if settings.chat_bubbles {
                render::bubbles(&mut canvas, &art, g, &view, now, alpha, settings.chat_filter);
            }
            let blind = lw_shared::status::has(g.smask(), lw_shared::status::BLIND);
            if blind || lw_shared::status::has(g.smask(), lw_shared::status::DARKNESS) {
                render::darkness(&mut canvas, &view, me.0, me.1, blind);
            }
            meter.sprites = g.ents.len() + 1;
            meter.bullets = g.vols.iter().map(|v| v.live.count_ones() as usize).sum();
            hud.keys = settings.keys;
            hud.barter_open = g.barter.is_some();
            hud.offered = barter::Barter::offered(g);
            for act in ui::hud(&mut canvas, &art, g, &ev, &meter, &mut hud, &view, now, autofire) {
                match act {
                    ui::Act::Move(from, to) => g.action(link, ACT_MOVE, from, to),
                    ui::Act::Use(slot) => g.action(link, ACT_USE, slot, 0),
                    ui::Act::Waystone(i) => g.action(link, ACT_WAYSTONE, i, 0),
                    ui::Act::Split(slot, how) => g.action(link, ACT_SPLIT, slot, how),
                    ui::Act::ToBank(slot) => g.trade_req(link, &stations.drop_into_bank(slot)),
                    ui::Act::WornToBank(worn) => {
                        if let Some(req) = stations.worn_into_bank(g, worn) {
                            g.trade_req(link, &req);
                        }
                    }
                    ui::Act::Sell(slot) => {
                        if let Some(req) = stations.sell_from_pack(g, slot) {
                            g.trade_req(link, &req);
                        }
                    }
                    ui::Act::Offer(slot) => g.trade_req(link, &TradeReq { op: TR_P_OFFER, a: slot, ..TradeReq::default() }),
                    ui::Act::Prompt(text) => talk.start(&text),
                    ui::Act::Say(text) => {
                        link.send(&lw_protocol::chat::encode_say(&text));
                    }
                    ui::Act::HopTo(world, friend) => join_world = Some((world, friend, g.class)),
                    ui::Act::Drink(k) => drink[k as usize % QUICK_SLOTS] = true,
                }
            }
            talk.draw(&mut canvas, &art, &ev, &g.chat, view_w, now, settings.chat_filter);
            // Player trades: the right-click menu, a request card, the trade window.
            if let Some(name) = args.trade_menu.clone().filter(|_| g.ticks > 120) {
                if barter.right_click_on(g, &view, now, &name) {
                    args.trade_menu = None;
                }
            }
            for r in barter.frame(&mut canvas, &art, g, &ev, &view, view_w, now, &talk.names, hud.busy || stations.busy) {
                g.trade_req(link, &r);
            }
            barter::Barter::toast(&mut canvas, &art, g, view_w, now);
            hud.busy |= barter.busy;
            restart::draw(&mut canvas, &art, g, view_w, now);
            // The admin panel (admin accounts only: the server decides) and the bug report button.
            admin.hold = layout_ed.on;
            let (reqs, over_admin) = admin.frame(&mut canvas, &art, g, &ev, view_w, now);
            for req in reqs {
                link.send(&req.encode());
            }
            hud.busy |= over_admin;
            // The live dungeon layout editor (EDIT-004), started from the admin panel.
            if std::mem::take(&mut admin.layout_start) {
                layout_ed.on = true;
            }
            let (reqs, over_layout) = layout_ed.frame(&mut canvas, &art, g, &ev, &view, view_w, hud.busy, now);
            for req in reqs {
                link.send(&req.encode());
            }
            hud.busy |= over_layout;
            let send_now = args.report_send && reporter.open && g.ticks > 60;
            let (report, over_report) = reporter.frame(&mut canvas, &art, &ev, view_w, now, report_enter || send_now, (meter.fps, meter.frame_ms, meter.kbps));
            if let Some(r) = report {
                link.send(&r.encode());
                args.report_send = false;
            }
            hud.busy |= over_report;
            if let Some((friend, at)) = tp_after.clone() {
                if now >= at {
                    link.send(&lw_protocol::chat::encode_say(&format!("/tp {friend}")));
                    tp_after = None;
                }
            }
            pets::warm(&art, g);
            if pets::prompt(&mut canvas, &art, g, &ev, view_w) && page == ui::Page::Closed {
                g.pets.open = true;
            }
            let (pet_act, over_pets) = pets::window(&mut canvas, &art, g, &ev, view_w, now);
            if let Some((op, arg)) = pet_act {
                g.action(link, ACT_PET, op, arg);
            }
            hud.busy |= over_pets;
            if workshop::prompt(&mut canvas, &art, g, &ev, view_w) && page == ui::Page::Closed {
                workshop::space(g);
            }
            let (job, over_shop) = workshop::window(&mut canvas, &art, g, &ev, view_w, now);
            if let Some((op, a, b)) = job {
                g.action(link, ACT_WORKSHOP + op, a, b);
            }
            hud.busy |= over_shop;
            let (ascend_stat, over_ascend) = ascend.frame(&mut canvas, &art, g, &ev, view_w);
            if let Some(stat) = ascend_stat {
                g.action(link, ACT_PRESTIGE, stat, 0);
            }
            hud.busy |= over_ascend;
            let over_insure = insure.frame(&mut canvas, &art, g, &ev, view_w);
            if std::mem::take(&mut insure.switch) {
                g.action(link, ACT_MODE, 0, 0);
            }
            hud.busy |= over_insure;
            // The event banner steps aside for the hub and the menu (they open at the top).
            if !journeys.any() && page == ui::Page::Closed {
                missions::banner(&mut canvas, &art, g, view_w, now);
            }
            if page == ui::Page::Closed && missions::star_button(&mut canvas, &art, g, &ev) {
                journeys.toggle();
            }
            hud.busy |= page == ui::Page::Closed && ui::inside(&ev, 8, 26, 24, 24);
            let (asks, over_journey) = journeys.frame(&mut canvas, &art, g, &ev, view_w, now);
            for (op, a, b) in asks {
                g.action(link, ACT_JOURNEY + op, a, b);
            }
            if let Some(t) = journeys.record.wear.take() {
                g.action(link, ACT_RECORD, 1, t);
            }
            if journeys.record.wants(now) | std::mem::take(&mut g.workshop.want_record) {
                g.action(link, ACT_RECORD, 0, 0);
            }
            hud.busy |= over_journey;
            stations.worn_hover = hud.hover.filter(|&at| at < lw_shared::item::AT_PACK);
            stations.pack_hover = hud.hover.filter(|&at| (lw_shared::item::AT_PACK..lw_shared::item::AT_BAG).contains(&at)).map(|at| at - lw_shared::item::AT_PACK);
            for req in stations.frame(&mut canvas, &art, g, &ev, view_w, now) {
                g.trade_req(link, &req);
            }
            // DR-02: the Market opened (or its History was clicked): ask for the player's fills.
            if std::mem::take(&mut stations.want_history) {
                g.action(link, ACT_MARKET_HISTORY, 0, 0);
            }
            // The hub's Shop tab: the gold packs, drawn in the hub's content area.
            if let Some(rect) = journeys.shop_rect {
                for req in stations.gold_panel(&mut canvas, &art, &ev, rect) {
                    g.trade_req(link, &req);
                }
            }
            hud.drop_zone = stations.bank_rect;
            hud.market_open = stations.market_open();
            // The interact key (F) on the item under the mouse: out of the bank, into the bank,
            // or what a double-click does (pick loot up, equip, use).
            if page == ui::Page::Closed && !talk.typing && settings.keys.interact != 0 && ev.hit(settings.keys.interact) {
                use lw_shared::item::{AT_BAG, AT_PACK};
                if let Some(req) = stations.take_hovered(g) {
                    g.trade_req(link, &req);
                } else if hud.hover.is_none() && (gather::near(g).is_some() || gather::objective_near(g).is_some()) {
                    // By an ore vein or a fishing spot, with no item under the mouse: work it.
                    g.action(link, ACT_GATHER, 0, 0);
                } else if let Some(at) = hud.hover {
                    if stations.bank_open() && (AT_PACK..AT_BAG).contains(&at) && g.pack[(at - AT_PACK) as usize] != 0 {
                        g.trade_req(link, &stations.drop_into_bank(at - AT_PACK));
                    } else {
                        match ui::quick_move(g, at) {
                            Some(ui::Act::Move(from, to)) => g.action(link, ACT_MOVE, from, to),
                            Some(ui::Act::Use(slot)) => g.action(link, ACT_USE, slot, 0),
                            _ => {}
                        }
                    }
                }
            }
            if stations.bank_opened {
                hud.tab = ui::Tab::Inventory;
            }
            let mut left = false;
            if let Some((world, friend, class)) = join_world.take() {
                front.error.clear();
                left = front.hop_to(&world, &friend, class, now);
            }
            world_frames += 1;
            let scripted = (args.headless && args.relog && world_frames == 90).then(|| if relogs == 0 { ui::MenuAct::SwitchCharacter } else { ui::MenuAct::Quit });
            relogs += scripted.is_some() as u32;
            match ui::menu(&mut canvas, &art, &ev, &mut page, &mut settings, view_w).or(scripted) {
                Some(ui::MenuAct::SwitchCharacter) => {
                    boot::mark("switch character clicked");
                    left = true;
                    front.error.clear();
                    front.back_to_characters(now);
                }
                Some(ui::MenuAct::Logout) => {
                    boot::mark("log out clicked");
                    left = true;
                    front.error.clear();
                    front.logout();
                }
                Some(ui::MenuAct::Quit) => quit = true,
                None => {}
            }
            // The item being carried, over every window.
            ui::motion_flush(&mut canvas);
            ui::draw_tips(&mut canvas, &art, &ev, &[barter.tip.as_ref(), stations.tip.as_ref(), hud.item_tip.as_ref()]);
            ui::draw_why(&mut canvas, &art);
            if let (true, Some(keys)) = (args.headless, &args.tip) {
                let across = keys.split(',').count().max(1) as i32;
                for (n, key) in keys.split(',').enumerate() {
                    // `key@R` shows it at rarity R (0 Common .. 4 Divine), enchantment slots empty.
                    let (key, rarity) = key.split_once('@').map_or((key, 0), |(k, r)| (k, r.parse::<u8>().unwrap_or(0)));
                    let tip = g.content.items.by_key(key).and_then(|d| {
                        let mut it = lw_shared::item::item(lw_shared::item::def_gear(d.def))?;
                        it.mods.rarity = rarity.min(4);
                        ui::item_tip(g, it.gear())
                    });
                    if let Some(t) = tip {
                        let x = canvas.w as i32 * (n as i32 + 1) / across - 20;
                        ui::draw_tip_at(&mut canvas, &art, &t, (x, 60 + 150 * (n as i32 % 2)));
                    }
                }
            }
            ui::draw_drag(&mut canvas, &art, g, &ev, &hud);
            stations.carried(&mut canvas, &art, &ev);
            hud.carrying = stations.carry.is_some();
            if page == ui::Page::Shop {
                page = ui::Page::Closed;
                journeys.open(missions::TAB_SHOP);
            }
            if page == ui::Page::Record {
                journeys.open_record();
                page = ui::Page::Closed;
            }
            if matches!(page, ui::Page::Pass | ui::Page::Calendar) {
                journeys.open_pass(page == ui::Page::Calendar);
                page = ui::Page::Closed;
            }
            if left {
                lost = true;
                page = ui::Page::Closed;
            } else if lost && g.kicked.is_some() {
                // Closed on purpose: say why, and do not reconnect.
                front.logout();
                front.error = match g.kicked {
                    Some(REFUSED_REPLACED) => "This character was signed in again from somewhere else.",
                    _ => "You were removed from the world by an admin.",
                }
                .into();
            } else if lost && !g.restart.warned && front.can_rejoin() {
                // A dropped connection (the network, a hiccup on the server): try to get back
                // in as the same character before giving up.
                use std::io::Write;
                if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(beside("lag.log")) {
                    let _ = writeln!(f, "{now:.1}s: connection lost ({:.1} s since the server was last heard), reconnecting", now - news_at);
                }
                front.reconnect(&g.name, g.class, now);
            } else if lost {
                // The server is gone (a restart, a crash or the network): back to the login
                // screen, where signing in again works once it is back. "Remember me" still
                // fills the password.
                front.logout();
                if g.restart.warned {
                    front.error.clear();
                    front.show_notice("The server was updated. Reopen the LotL Launcher to get the new version.");
                } else if front.error.is_empty() {
                    front.error = "The connection to the server was lost. Log in again.".into();
                }
            }
            window_bytes = link.bytes_in.load(std::sync::atomic::Ordering::Relaxed);
            seen = [seen[0] || g.in_lobby(), seen[1] || !g.in_lobby() && !g.in_dungeon(), seen[2] || g.in_dungeon()];
            if let (true, Some(dir)) = (args.headless, &args.frame_shots) {
                if g.in_dungeon() && frames % 6 == 0 && frame_saved < 80 {
                    let _ = std::fs::write(format!("{dir}/frame-{frame_saved:03}.png"), png::encode_rgb(canvas.w, canvas.h, &canvas.px));
                    frame_saved += 1;
                }
            }
            if let (true, Some(dir)) = (args.headless, &args.device_shots) {
                if !g.devices.is_empty() && frames % 4 == 0 && device_saved < 60 {
                    let _ = std::fs::write(format!("{dir}/device-{device_saved:03}.png"), png::encode_rgb(canvas.w, canvas.h, &canvas.px));
                    device_saved += 1;
                }
            }
            if args.busiest {
                // Monsters near the middle of the view, bosses most of all, bullets in the air and flashes.
                let past = g.past_tick(now);
                let near = g.ents.iter().filter(|(id, e)| **id & MONSTER_BIT != 0 && (e.at(past).0 - me.0).hypot(e.at(past).1 - me.1) < 8.0);
                let score = near.map(|(_, e)| if g.content.monster(e.kind()).boss { 400 } else { 20 }).sum::<usize>() + meter.bullets * if args.fx_storm { 60 } else { 1 } + g.vfx.iter().filter(|f| f.overlay()).count() * 30 + args.dungeon as usize * g.in_dungeon() as usize * 1000;
                if score > busiest {
                    busiest = score;
                    busiest_px = canvas.px.clone();
                }
            }
        } else {
            director.play(&audio::Scene::Menu);
            boss_heard = None;
            if let Some((g, link)) = front.frame(&mut canvas, &art, &ev, now) {
                if args.headless {
                    println!("joined {} as {} the {}, realm of {}", front.worlds_name(), g.name, class(g.class).name, g.realm_name);
                }
                front.last_world = front.worlds_name();
                remember(&front);
                // Hopped worlds to join a friend: teleport to them once in.
                tp_after = front.take_hop().map(|friend| (friend, now + 1.0));
                // A brand-new account's first time in: the intro, in Pocket Dim.
                announcer = Announcer { intro: if std::mem::take(&mut front.new_account) { Intro::Waiting } else { Intro::No }, ..Announcer::default() };
                session = Some((g, link));
                boot::mark("in world");
                world_frames = 0;
                news_at = now;
                acc = 0.0;
            }
        }
        if lost {
            stations = trade::Trade::default();
            barter = barter::Barter::default();
            trade_script = barter::Script::default();
            admin = admin::Admin::default();
            layout_ed = layout_edit::LayoutEdit::default();
            reporter.open = false;
            session = None;
            page = ui::Page::Closed;
        }
        if settings != before {
            settings.save(&settings_path);
        }
        if settings.sound != volumes {
            volumes = settings.sound;
            audio::set_volumes(volumes);
        }
        // The game's own cursor, last, over everything (a headless run has no mouse).
        let own_cursor = art.cursors.drawn(settings.cursor);
        window.system_cursor(!own_cursor);
        if own_cursor && !args.headless {
            art.cursors.draw(&mut canvas, settings.cursor, ev.mouse.0, ev.mouse.1, settings.cursor_size);
        }
        ev.mouse = mouse;
        if quit {
            boot::mark("quit clicked");
            break;
        }

        // Frame time is measured before the frame is handed to the system.
        let spent = t0.elapsed().as_secs_f64();
        // Freezes go to lag.log beside the game, so one on someone else's machine says whether
        // it was this program (a slow frame) or the server or network (a long wait for news).
        let gap = session.as_ref().map_or((0, 0.0), |(g, _)| (g.stats.snapshots, g.stats.last_gap_ms));
        let (slow_frame, slow_news) = (spent > 0.25, gap.0 != lag_seen && gap.0 > 30 && gap.1 > 500.0);
        lag_seen = gap.0;
        if (slow_frame || slow_news) && lag_lines < 500 {
            lag_lines += 1;
            let line = if slow_frame { format!("{now:.1}s: a frame took {:.0} ms", spent * 1000.0) } else { format!("{now:.1}s: no news from the server for {:.0} ms", gap.1) };
            use std::io::Write;
            if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(beside("lag.log")) {
                let _ = writeln!(f, "{line}");
            }
        }
        busy += spent;
        if session.is_some() && world_frames > 2 {
            worst_world_ms = worst_world_ms.max(spent * 1000.0);
            if args.headless {
                world_ms.push((spent * 1000.0) as f32);
            }
            slow_world += (spent > 0.05) as u32;
        }
        if dungeon_frames < 120 && session.as_ref().is_some_and(|(g, _)| g.in_dungeon()) {
            dungeon_frames += 1;
            worst_dungeon_ms = worst_dungeon_ms.max(spent * 1000.0);
            slow_dungeon += (spent > 0.05) as u32;
        }
        meter.worst_ms = meter.worst_ms.max(spent as f32 * 1000.0);
        if sweep_frame > 1 {
            worst_frame_ms = worst_frame_ms.max(spent * 1000.0 + zoom_ms);
        }
        window.present(&canvas);
        frames += 1;
        if frames == 1 {
            boot::mark("first frame shown");
            let _ = std::fs::write(beside("startup.log"), boot::report());
        }
        window_frames += 1;
        if now - window_start >= 0.5 {
            // Bytes over the last two seconds: the server sends some things once a second, so
            // a half-second window swung between them (Austin 2026-12-18 saw 1 and 20 KB/s).
            net_hist.push_back((now, window_bytes));
            while net_hist.len() > 2 && now - net_hist[1].0 >= 2.0 {
                net_hist.pop_front();
            }
            meter.fps = window_frames as f32 / (now - window_start) as f32;
            meter.frame_ms = (busy / window_frames as f64 * 1000.0) as f32;
            if let (Some(&(t0, b0)), Some(&(t1, b1))) = (net_hist.front(), net_hist.back()) {
                meter.kbps = if t1 > t0 { b1.saturating_sub(b0) as f32 / 1024.0 / (t1 - t0) as f32 } else { 0.0 };
            }
            (window_frames, window_start, busy) = (0, now, 0.0);
            if frames % 4 == 0 {
                meter.worst_ms = 0.0;
            }
        }

        // `--shot-on-mark`: end a few frames after an enemy first shows a status mark, so the
        // shot catches it (UX-102: statuses on live enemies).
        if args.headless && args.shot_on_mark {
            let nudge = args.fixture.split(',').any(|f| f == "nudge") && render::PLATE_NUDGED.load(std::sync::atomic::Ordering::Relaxed);
            if (render::ENEMY_MARK_DRAWN.load(std::sync::atomic::Ordering::Relaxed) && !args.fixture.split(',').any(|f| f == "nudge") || nudge) && frames + 1 < args.frames {
                args.frames = frames + 1;
                args.shot_on_mark = false;
                let at = render::ENEMY_MARK_AT.load(std::sync::atomic::Ordering::Relaxed);
                let names: Vec<&str> = lw_shared::status::shown_list(at as u32).map(|s| lw_shared::status::NAMES[s as usize]).collect();
                println!("enemy mark at {},{}: {}", at >> 48, at >> 32 & 0xFFFF, names.join(", "));
            }
        }
        if args.headless && frames >= args.frames {
            if let Some((g, _)) = &session {
                println!("played {} ticks as a level {} {}: hp {}/{}, mp {}/{}", g.ticks, g.me.level, class(g.class).name, g.me.hp, g.me.max_hp, g.me.mp, g.me.max_mp);
                println!("visited: Pocket Dim {}, realm {}, dungeon {}", seen[0], seen[1], seen[2]);
                let names = |ids: &[item::Gear]| ids.iter().filter_map(|&i| item::item(i)).map(|i| i.name()).collect::<Vec<_>>().join(", ");
                println!("wearing: {}.  carrying: {}.  loot bags: {}", names(&g.equip), names(&g.pack), g.bags.len());
                println!("prediction: {} inputs sent, {} corrections, worst {:.3} tiles", g.stats.inputs, g.stats.corrections, g.stats.worst_error);
                println!("network: {} snapshots, {:.1} records each, worst gap {:.0} ms, {:.1} KB/s", g.stats.snapshots, g.stats.records as f64 / g.stats.snapshots.max(1) as f64, g.stats.worst_gap_ms, meter.kbps);
                if args.zoom_sweep {
                    println!("zoom sweep: {sweep_frame} zoom changes, slowest rescale {worst_zoom_ms:.2} ms, slowest frame drawn {worst_frame_ms:.2} ms");
                }
                println!("drawing: {:.2} ms a frame at {} x {}, {} sprites and {} bullets in the last one; slowest {worst_world_ms:.1} ms, {slow_world} over 50 ms", meter.frame_ms, canvas.w, canvas.h, meter.sprites, meter.bullets);
                if !world_ms.is_empty() {
                    let mut v = world_ms.clone();
                    v.sort_by(|a, b| a.total_cmp(b));
                    let pct = |p: f64| v[((v.len() - 1) as f64 * p).round() as usize];
                    let over = |t: f32| v.iter().filter(|&&x| x > t).count();
                    println!(
                        "frame time: {} world frames on {} threads, p50 {:.1} ms, p95 {:.1}, p99 {:.1}, max {:.1}; over 16.7 ms {}, over 33 ms {}, over 50 ms {}",
                        v.len(), std::thread::available_parallelism().map_or(1, |n| n.get()), pct(0.5), pct(0.95), pct(0.99), v[v.len() - 1], over(16.7), over(33.3), over(50.0)
                    );
                }
                if dungeon_frames > 0 {
                    println!("dungeon entry: first {dungeon_frames} frames inside, slowest {worst_dungeon_ms:.1} ms, {slow_dungeon} over 50 ms");
                }
                let (held, budget) = art.atlas.held();
                // Linux only: the process's memory now and at its peak.
                let mem: String = std::fs::read_to_string("/proc/self/status").unwrap_or_default().lines().filter(|l| l.starts_with("VmRSS") || l.starts_with("VmHWM")).map(|l| l.split_whitespace().take(2).collect::<Vec<_>>().join(" ")).collect::<Vec<_>>().join(", ");
                println!("sprites: {} MB built, budget {} MB; {mem}", held >> 20, budget >> 20);
            }
            if let Some(path) = &args.shot {
                let px = if args.busiest && busiest_px.len() == canvas.px.len() { &busiest_px } else { &canvas.px };
                let _ = std::fs::write(path, png::encode_rgb(canvas.w, canvas.h, px));
                println!("wrote {path}");
            }
            break;
        }

        // Up to 144 frames a second; the rest of each frame's time is given back.
        let target = if args.headless { 1.0 / 60.0 } else { 1.0 / 144.0 };
        let used = start.elapsed().as_secs_f64() - now;
        if used < target {
            std::thread::sleep(Duration::from_secs_f64(target - used));
        }
    }
    boot::mark("loop left");
    // Quitting is at once: the connection is closed now (the server saves the character as
    // it sees it go, as on any log out), and the process ends without freeing, one by one,
    // the hundreds of megabytes of sprites the system takes back whole anyway.
    drop(session);
    let _ = std::fs::write(beside("startup.log"), boot::report());
    std::process::exit(0);
}

/// Readiness-audit stress fixtures (PRR-005, display only, never sent): `gold=N|imax|max` sets
/// the gold carried and banked; `fullpack` and `fullbank` fill the pack and a 420-slot bank
/// with the longest-named gear of every rarity; `longnames` gives the character, friends,
/// clan and ignored list the longest names the rules allow; `offers` fills the 12 Market
/// slots; `refuse=N` shows refusal N; `empty` clears friends, clan, bank and offers.
fn stress_fixture(g: &mut game::Game, fixture: &str) {
    let fx = |n: &str| fixture.split(',').any(|f| f == n);
    if let Some(v) = fixture.split(',').find_map(|f| f.strip_prefix("gold=")) {
        let n = match v {
            "max" => u64::MAX,
            "imax" => i64::MAX as u64,
            _ => v.parse().unwrap_or(0),
        };
        g.me.gold = n;
        if let Some(t) = g.trade.as_mut() {
            t.bank = n;
        }
    }
    // Gear with the longest names first, rarities 0-4 in turn.
    let gear = |n: usize| -> Vec<u64> {
        use lw_shared::item::{def_gear, item, Mods, RING, WEAPON};
        let mut defs: Vec<_> = g.content.items.defs.iter().filter(|d| !d.retired).filter_map(|d| item(def_gear(d.def)).filter(|it| (WEAPON..=RING).contains(&it.slot))).collect();
        defs.sort_by_key(|it| std::cmp::Reverse(it.name().len()));
        (0..n).filter_map(|i| defs.get(i % defs.len().max(1)).map(|it| {
            let mut it = *it;
            it.mods = Mods { rarity: (i % 5) as u8, ..it.mods };
            it.gear()
        })).collect()
    };
    if fx("fullpack") {
        let mut list = gear(g.pack.len());
        list[0] = lw_shared::item::coins(i64::MAX);
        let n = g.pack.len();
        g.pack.copy_from_slice(&list[..n]);
    }
    if fx("fullbank") {
        if let Some(t) = g.trade.as_mut() {
            t.vault = gear(lw_shared::town::VAULT_MAX);
            t.vault_ids = vec![0; t.vault.len()];
        }
    }
    if fx("offers") {
        let list = gear(lw_shared::town::OFFER_SLOTS);
        if let Some(t) = g.trade.as_mut() {
            t.offers = list.iter().enumerate().map(|(i, &code)| lw_protocol::trade::OfferRec { code, buy: i % 2 == 0, aborted: i % 5 == 4, qty: 999_999, done: (i as u32 * 83_333) % 999_999, price: i64::MAX as u64 / (i as u64 + 1), value: 0, gold: if i % 3 == 0 { i64::MAX as u64 } else { 0 }, items: if i % 3 == 1 { 999_999 } else { 0 } }).collect();
        }
    }
    if fx("longnames") {
        use lw_protocol::chat::{Friend, FRIEND_AWAY, FRIEND_HERE, FRIEND_OFF, RANK_MEMBER};
        let name = |i: usize| format!("W{}{:02}", "W".repeat(13), i);
        let world = "W".repeat(48);
        g.name = name(99);
        g.friends = (0..lw_protocol::chat::FRIENDS_MAX).map(|i| Friend { name: name(i), state: [FRIEND_HERE, FRIEND_AWAY, FRIEND_OFF][i % 3], world: world.clone() }).collect();
        g.clan.name = format!("{} {}", "W".repeat(10), "W".repeat(9));
        g.clan.members = (0..lw_protocol::chat::CLAN_MAX).map(|i| (Friend { name: name(i), state: [FRIEND_HERE, FRIEND_AWAY, FRIEND_OFF][i % 3], world: world.clone() }, (i % 3) as u8 + RANK_MEMBER)).collect();
        g.ignored = (0..30).map(name).collect();
    }
    // `refuse=N`: the server's refusal `town::REFUSE_*` N, as a new one every frame (the toast).
    if let Some(why) = fixture.split(',').find_map(|f| f.strip_prefix("refuse=")?.parse::<u8>().ok()) {
        if let Some(t) = g.trade.as_mut() {
            t.refused = (why, t.refused.1.wrapping_add(1));
        }
    }
    if fx("empty") {
        g.friends.clear();
        g.clan = Default::default();
        g.ignored.clear();
        g.market_history.clear();
        if let Some(t) = g.trade.as_mut() {
            t.vault.iter_mut().for_each(|v| *v = 0);
            t.bank = 0;
            t.offers.iter_mut().for_each(|o| *o = Default::default());
        }
    }
}

/// How many window pixels a canvas pixel covers: 2 on very large screens (wider than 2048),
/// 1 otherwise. Halving needs 1200 rows (a 600-row canvas, the tallest window's room):
/// before (PRR-005 UIA-11) a 2560x1080 ultrawide drew a 540-row canvas and the Bank, Pets and
/// Settings windows ran off its bottom.
fn canvas_shrink(size: (usize, usize)) -> usize {
    if size.0 > 2048 && size.1 >= 1200 { 2 } else { 1 }
}

#[cfg(test)]
mod scale_tests {
    /// PRR-005 UIA-11: every common desktop size gets a canvas at least 600 rows tall, and the
    /// big screens (Austin's 2560x1369, 2560x1440, 3440x1440, 4K) stay at 2x.
    #[test]
    fn canvas_is_tall_enough_at_every_size() {
        for (w, h) in [(1024, 768), (1280, 720), (1366, 768), (1920, 1080), (2560, 1080), (3440, 1440), (2560, 1369), (2560, 1440), (3840, 1600), (3840, 2160), (5120, 1440)] {
            let k = super::canvas_shrink((w, h));
            assert!(h / k >= 600 || h < 1200 && k == 1, "{w}x{h}: {k}");
        }
        assert_eq!([(2560, 1369), (3440, 1440), (3840, 2160)].map(super::canvas_shrink), [2, 2, 2]);
        assert_eq!(super::canvas_shrink((2560, 1080)), 1);
    }
}
