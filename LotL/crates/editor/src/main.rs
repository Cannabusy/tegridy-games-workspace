//! The LotL editor.
//!
//!   lotl-editor [--content content] [--size 1600x900]
//!
//! A separate program from the game. It edits the content pack (the `content/` folder: shots,
//! enemies and their boss phases, skins and rigs, and the prefab places the realm generator
//! scatters) and previews everything live:
//!
//! - enemies fight in an arena that runs the real simulation kernel, in this process;
//! - skins play their clips in every facing, at any zoom;
//! - dungeons show their generated map with their layout overlay laid on (`layouts.rs`), to
//!   paint ground, place or clear scenery and move spawns.
//!
//! It has no network code. It cannot reach a running server, and nothing in the game client
//! or the server listens for it: what it makes reaches a game only as files, read when a
//! server starts. So there is no developer mode to switch on in a live session.
//!
//! Testing flags: --headless --frames N --shot out.png --tab enemies|shots|skins|rigs|places|dungeons
//! --select N --part N --fight --click X,Y (may repeat) --resave

mod arena;
mod kit;
mod layouts;
mod panels;
mod places;
mod preview;

use arena::{Arena, SPEEDS};
use kit::*;
use lw_draw::atlas::Atlas;
use lw_draw::gfx::Canvas;
use lw_draw::paint::Shots;
use lw_draw::platform::*;
use lw_draw::{png, Fonts};
use lw_kernel::class::class;
use lw_kernel::content::Content;
use panels::*;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

const TOP: i32 = 38;
const LIST_W: i32 = 208;
const INSPECT_W: i32 = 392;
const BOTTOM: i32 = 26;
const KEY_CTRL: u8 = 0x11;

struct Args {
    content: PathBuf,
    size: (usize, usize),
    headless: bool,
    frames: u64,
    shot: Option<String>,
    tab: usize,
    select: Option<usize>,
    part: usize,
    fight: bool,
    clicks: Vec<(i32, i32)>,
    resave: bool,
}

fn args() -> Args {
    let mut a = Args { content: "content".into(), size: (1600, 900), headless: false, frames: 90, shot: None, tab: 0, select: None, part: 0, fight: false, clicks: Vec::new(), resave: false };
    let mut it = std::env::args().skip(1);
    let pair = |v: Option<String>, sep: char| v.and_then(|v| v.split_once(sep).and_then(|(a, b)| Some((a.parse::<i32>().ok()?, b.parse::<i32>().ok()?))));
    while let Some(flag) = it.next() {
        match flag.as_str() {
            "--content" => a.content = it.next().map(PathBuf::from).unwrap_or(a.content),
            "--size" => a.size = pair(it.next(), 'x').map_or(a.size, |(w, h)| (w.max(1100) as usize, h.max(700) as usize)),
            "--headless" => a.headless = true,
            "--frames" => a.frames = it.next().and_then(|v| v.parse().ok()).unwrap_or(a.frames),
            "--shot" => a.shot = it.next(),
            "--tab" => a.tab = it.next().and_then(|v| TABS.iter().position(|t| t.eq_ignore_ascii_case(&v))).unwrap_or(0),
            "--select" => a.select = it.next().and_then(|v| v.parse().ok()),
            "--part" => a.part = it.next().and_then(|v| v.parse().ok()).unwrap_or(0),
            "--fight" => a.fight = true,
            "--click" => a.clicks.extend(pair(it.next(), ',')),
            "--resave" => a.resave = true,
            other => eprintln!("unknown option {other}"),
        }
    }
    a
}

fn main() {
    let args = args();
    let working = match Content::load(&args.content) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("The content folder ({}) cannot be read:\n  {e}\nFix that file by hand, or restore it from a backup, and start again.", args.content.display());
            std::process::exit(2);
        }
    };
    if args.resave {
        match working.save(&args.content) {
            Ok(()) => println!("rewrote the content files in {}", args.content.display()),
            Err(e) => eprintln!("could not write: {e}"),
        }
        return;
    }
    let mut window = match Window::open("LotL Editor", args.size.0, args.size.1, args.headless) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{e}");
            return;
        }
    };
    let sprites = args.content.join("sprites");
    let fonts = Fonts::load();
    let mut live = Arc::new(working.clone());
    let mut e = Edit::new(working, &sprites);
    (e.tab, e.part) = (args.tab, args.part);
    e.sel[e.tab] = args.select.unwrap_or(0);
    e.settle();
    let mut zoom = 150;
    let mut small = Atlas::new(sprites.clone(), live.clone(), 40);
    let mut big = Atlas::new(sprites.clone(), live.clone(), zoom);
    let mut shots = Shots::with_art(&live, 40, Some(&sprites));
    let mut arena = Arena::new(live.clone(), 3, 3);
    let painter = places::Painter::new();
    let mut mapper = layouts::Mapper::new();
    if args.fight {
        arena.fight(e.sel[ENEMIES] as u16);
    }
    let mut problem: Option<String> = None;
    let mut state = State::default();
    let mut ev = Events::new(args.size.0, args.size.1);
    let mut canvas = Canvas::new(args.size.0, args.size.1);
    let start = Instant::now();
    let (mut last, mut frame) = (0.0f64, 0u64);
    e.say(format!("Editing {}. Changes are live in the arena; Ctrl+S writes them to disk.", args.content.display()), SOFT);

    loop {
        window.poll(&mut ev);
        if args.headless {
            // Scripted clicks, one every other frame, so widgets can be tested with no screen.
            let k = frame.saturating_sub(4) as usize;
            if let Some(&(x, y)) = args.clicks.get(k / 2).filter(|_| frame >= 4) {
                ev.mouse = (x, y);
                (ev.click, ev.lmb) = (k % 2 == 0, k % 2 == 0);
            } else if frame >= 4 {
                ev.lmb = false;
                if args.clicks.is_empty() {
                    ev.mouse = (LIST_W + INSPECT_W + 400, 500);
                }
            }
            if frame >= args.frames {
                break;
            }
        }
        if ev.quit {
            break;
        }
        canvas.resize(ev.size.0.max(1100), ev.size.1.max(700));
        let now = if args.headless { frame as f64 / 60.0 } else { start.elapsed().as_secs_f64() };
        let dt = (now - last).clamp(0.0, 0.1);
        last = now;
        frame += 1;
        let (w, h) = (canvas.w as i32, canvas.h as i32);
        let stage = (LIST_W + INSPECT_W, TOP, w - LIST_W - INSPECT_W, h - TOP - BOTTOM);
        let over_stage = ev.mouse.0 >= stage.0 && ev.mouse.1 >= stage.1 + 2 * ROW && ev.mouse.1 < h - BOTTOM;
        let ctrl = ev.down(KEY_CTRL);
        state.changed = false;
        let in_arena = e.tab == ENEMIES || e.tab == SHOTS;

        // ---- The stage: the arena, or the skin preview.
        let mut ui = Ui::new(&mut canvas, &ev, &fonts.small, &mut state);
        ui.c.fill(0, 0, w, h, BG);
        if in_arena {
            let tile = small.tile_px() as f32;
            arena.emitter = (e.tab == SHOTS).then_some(e.sel[SHOTS] as u16);
            let selected = (e.tab == ENEMIES).then_some(e.sel[ENEMIES] as u16);
            let free = !ui.st.typing() && !ui.st.busy() && !ctrl;
            let mut controls = arena.controls(&ev, stage, tile, free);
            controls.fire &= over_stage;
            if free && over_stage && ev.rmb && frame % 6 == 0 {
                if let Some(kind) = selected {
                    arena.spawn(kind, arena.at_screen(stage, tile, ev.mouse.0, ev.mouse.1));
                }
            }
            // The toolbar across the top of the stage.
            arena.draw(ui.c, &fonts, &small, &shots, stage, selected, now);
            ui.c.shade(stage.0, stage.1, stage.2, ROW + 8, 0x05080C, 210);
            let (mut x, y) = (stage.0 + 10, stage.1 + 4);
            let button = |ui: &mut Ui, x: &mut i32, label: &str, lit: bool| {
                let bw = fonts.small.width(label) + 20;
                let hit = ui.button_at(*x, y, bw, label, lit);
                *x += bw + 4;
                hit
            };
            if let Some(kind) = selected {
                if button(&mut ui, &mut x, "Fight it", false) {
                    arena.fight(kind);
                }
                if button(&mut ui, &mut x, "Spawn one", false) {
                    // Around the middle, each a little further round, so they do not stack.
                    let at = arena.centre().step((arena.alive() as u32 * 0x2800) as u16, lw_kernel::fx::tiles(2) as i64);
                    arena.spawn(kind, at);
                }
            }
            if button(&mut ui, &mut x, "Clear", false) {
                arena.clear();
                arena.reset_player();
            }
            x += 10;
            if button(&mut ui, &mut x, if arena.paused { "Play" } else { "Pause" }, arena.paused) {
                arena.paused = !arena.paused;
            }
            let step = button(&mut ui, &mut x, "Step", false);
            if button(&mut ui, &mut x, &format!("Speed {}", SPEEDS[arena.speed].1), arena.speed != 2) {
                arena.speed = (arena.speed + 1) % SPEEDS.len();
            }
            x += 10;
            if button(&mut ui, &mut x, &format!("Tier {}", arena.tier), false) {
                arena.tier = arena.tier % 5 + 1;
                arena.reset_player();
            }
            if button(&mut ui, &mut x, &format!("Play as {}", class(arena.class).name), false) {
                let next = lw_kernel::class::PLAYABLE[(lw_kernel::class::PLAYABLE.iter().position(|&c| c == arena.class).unwrap_or(0) + 1) % lw_kernel::class::PLAYABLE.len()];
                let (tier, god, sizes) = (arena.tier, arena.god, arena.sizes);
                arena = Arena::new(live.clone(), next, tier);
                (arena.god, arena.sizes) = (god, sizes);
            }
            if button(&mut ui, &mut x, if arena.god { "Cannot die" } else { "Can die" }, arena.god) {
                arena.god = !arena.god;
            }
            if button(&mut ui, &mut x, "Hit sizes", arena.sizes) {
                arena.sizes = !arena.sizes;
            }
            if let Some(kind) = selected {
                let phases = live.monster(kind).phases.len();
                if phases > 1 {
                    x += 10;
                    for p in 0..phases {
                        if button(&mut ui, &mut x, &format!("Phase {}", p + 1), false) {
                            arena.force_phase(kind, p);
                        }
                    }
                }
            }
            let hint = if e.tab == SHOTS { "The shot fires from the middle toward you.   WASD move" } else { "WASD move   mouse aim   left button attack   Space ability   right button spawns the selected enemy" };
            ui.c.label(&fonts.small, stage.0 + 12, stage.1 + stage.3 - 50, hint, MUTE);
            arena.advance(dt, step, &controls, now);
        } else if e.tab == PLACES {
            painter.stage(&mut ui, &mut e, stage);
        } else if e.tab == DUNGEONS {
            if ctrl && ev.hit(b'Z') {
                e.undo_layout(&mut ui);
            }
            mapper.stage(&mut ui, &mut e, stage);
        } else {
            if over_stage && ev.wheel != 0 {
                zoom = (zoom + ev.wheel * 20).clamp(40, 320);
                big.rescale(zoom);
            }
            if let Some(clip) = preview::stage(&mut ui, &fonts, &big, &small, &live, e.preview_skin(), e.preview, stage, now) {
                e.preview = clip;
            }
        }

        // ---- The list and the inspector, over whatever the stage drew past its edge.
        ui.c.fill(0, TOP, LIST_W + INSPECT_W, h - TOP, BG);
        ui.c.fill(LIST_W, TOP, 1, h - TOP - BOTTOM, LINE);
        ui.c.fill(LIST_W + INSPECT_W - 1, TOP, 1, h - TOP - BOTTOM, LINE);
        ui.column(8, TOP + 8, LIST_W - 16);
        e.list(&mut ui, (h - TOP - BOTTOM - 60) / 24);
        ui.column(LIST_W + 14, TOP + 2, INSPECT_W - 28);
        e.inspector(&mut ui);

        // ---- The top bar: tabs, and saving.
        ui.c.fill(0, 0, w, TOP, PANEL);
        ui.c.fill(0, TOP - 1, w, 1, LINE);
        ui.c.text(&fonts.body, 12, 7, "EDITOR", ACCENT);
        for (i, name) in TABS.iter().enumerate() {
            if ui.button_at(LIST_W + 14 + i as i32 * 96, 6, 92, name, e.tab == i) {
                (e.tab, e.part, e.preview) = (i, 0, 0);
            }
        }
        let save = ui.button_at(w - 110, 6, 98, if e.dirty { "Save *" } else { "Save" }, e.dirty) || (ctrl && ev.hit(b'S'));
        if ui.button_at(w - 230, 6, 112, "Reload art", false) {
            small.reload();
            big.reload();
            e.folders = scan_folders(&sprites);
            e.say("Read the sprite folders again.", LEAF);
        }

        // ---- The bottom line: what is wrong with the pack, or the last thing that happened.
        ui.c.fill(0, h - BOTTOM, w, BOTTOM, PANEL);
        ui.c.fill(0, h - BOTTOM, w, 1, LINE);
        match &problem {
            Some(p) => ui.c.text(&fonts.small, 12, h - BOTTOM + 4, &format!("Not valid yet, so the arena still runs the last good version:  {p}"), EMBER),
            None => ui.c.text(&fonts.small, 12, h - BOTTOM + 4, &e.status.0, e.status.1),
        };
        ui.finish();

        // ---- After the frame: check an edited pack, and put it to work if it is sound.
        if state.changed {
            e.dirty = true;
            e.settle();
            match e.content.link() {
                Ok(()) => {
                    live = Arc::new(e.content.clone());
                    arena.set_content(live.clone());
                    small.set_content(live.clone());
                    big.set_content(live.clone());
                    shots = Shots::with_art(&live, 40, Some(&sprites));
                    problem = None;
                }
                Err(why) => problem = Some(why),
            }
        }
        if save {
            match (&problem, e.content.save(&args.content)) {
                (Some(p), _) => e.say(format!("Not saved: {p}"), EMBER),
                (None, Ok(())) => {
                    e.dirty = false;
                    e.say(format!("Saved {} enemies, {} shots, {} skins, {} rigs, {} places, {} dungeon layouts. A server reads them when it starts.", live.monsters.len(), live.shots.len(), live.skins.len(), live.rigs.len(), live.pois.len(), live.layouts.len()), LEAF);
                }
                (None, Err(why)) => e.say(format!("Could not save: {why}"), EMBER),
            }
        }
        window.present(&canvas);
        if !args.headless {
            let spent = start.elapsed().as_secs_f64() - now;
            std::thread::sleep(std::time::Duration::from_secs_f64((1.0 / 60.0 - spent).max(0.001)));
        }
    }

    if let Some(path) = &args.shot {
        match std::fs::write(path, png::encode_rgb(canvas.w, canvas.h, &canvas.px)) {
            Ok(()) => println!("wrote {path}"),
            Err(err) => eprintln!("could not write {path}: {err}"),
        }
    }
    if args.headless {
        println!("{} frames; arena tick {}, {} enemies alive, {} hostile bullets; pack {}", frame, arena.world.tick, arena.alive(), arena.bullets(), if problem.is_some() { "invalid" } else { "valid" });
    }
}
