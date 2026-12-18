//! Skins from the content pack, as sprites ready to draw.
//!
//! A skin is a rig (a sheet layout and its clips) and layers (folders of sheets, each with a
//! tint). The atlas reads a layer's sheet the first time something draws it, cuts it into
//! frames, tints and resizes them for the screen, and keeps the result. Layers are kept
//! apart and drawn stacked, so a thousand differently dressed characters share the same few
//! layers, and changing what one wears costs nothing.
//!
//! Three caches, each feeding the next:
//! - `sheets`: a file, decoded and cut into frames. Survives zooming and content edits.
//! - `built`:  those frames tinted and resized for one tile size. Cleared on zoom.
//! - `table`:  for each skin, layer and clip, which built set to draw. Rebuilt when the
//!   content changes. This is the only one the drawing path touches, and it is a plain index.
//!
//! Built sprites are held to a memory budget (`LOTL_SPRITE_MB`, default `SPRITE_MB`): each
//! skin carries the frame it was last drawn or built in, and `trim`, called between frames,
//! lets go of the skins drawn longest ago once the budget is passed. Class skins and pinned
//! skins (the loading screen's first batch) are never let go, nor a skin drawn this frame. A
//! skin let go is built again the next time it is wanted. With builders on the side
//! (`set_defer`, the game client) drawing never builds or waits: a skin not built yet is left
//! out for the few frames its builder takes (at most `WAIT_FRAMES`, then built on the spot),
//! because building it in the frame froze the game (PERF-002). Without them (the editor, tests)
//! it is built on the spot and never missing. The drawing path holds an `Arc` of what it draws,
//! so letting go of a cell never pulls sprites from under a draw.

use crate::gfx::{scale_nearest, scale_rgba, Canvas, Look, Sprite};
use crate::png;
use lw_shared::content::{Content, Rig, ATTACK, ATTACK_RUN, BACK, CAST, IDLE, LEFT, LEGS, RIGHT, RUN, TORSO};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// One frame, cut down to the pixels that are not empty.
struct Source {
    w: usize,
    h: usize,
    /// Where the cut-down frame's corner sits relative to the anchor.
    ox: i32,
    oy: i32,
    rgba: Vec<u8>,
}

type Frames = Arc<Vec<Sprite>>;
/// One skin, layer, clip and size: not built yet (`None`), built (`Some(Some)`), or known to
/// have nothing to show (`Some(None)`). Locked while it is built, so a sprite is built once
/// even when the drawing thread and a builder want it together.
type Cell = Mutex<Option<Option<Frames>>>;
type BuiltKey = (String, u32, u16, u32, bool);

/// The default budget for built sprites, in megabytes (`LOTL_SPRITE_MB` overrides it).
pub const SPRITE_MB: usize = 1024;
/// A skin not drawn (or built) for this many frames may be let go when over budget.
pub const IDLE_FRAMES: u32 = 600;

/// The budget for built sprites, in bytes: `LOTL_SPRITE_MB` if set, else `SPRITE_MB`.
pub fn sprite_budget() -> usize {
    std::env::var("LOTL_SPRITE_MB").ok().and_then(|v| v.trim().parse::<usize>().ok()).unwrap_or(SPRITE_MB).max(16) << 20
}

/// Where in a clip to draw from.
#[derive(Clone, Copy)]
pub enum At {
    /// Seconds: the clip plays at its own speed, looping or holding its last frame.
    Time(f64),
    /// A share of the way through, 0 to 1: for an action with a length of its own.
    Part(f32),
    /// Seconds, played backwards: legs backpedalling under a torso that aims ahead.
    Reverse(f64),
}

/// What a body is doing: which role's clip, facing which way on screen, and where in it.
pub struct Pose {
    pub role: usize,
    pub turn: u16,
    pub at: At,
    /// Upper/lower split: the role above is the legs (`LEGS`), and this is the torso's
    /// facing and where in the attack it is. Drawn over the legs, riding their bob.
    pub torso: Option<(u16, At)>,
}

/// Outline colours: player characters, everything else.
pub const PLAYER_EDGE: u32 = 0x05080C;
pub const MONSTER_EDGE: u32 = 0x2A0505;

pub struct Atlas {
    root: PathBuf,
    content: Arc<Content>,
    /// The tile size drawn at; set from the drawing thread while the atlas may be warming on
    /// others.
    tile_px: AtomicI32,
    /// A sheet, cut: or why it could not be (`None` if the file is simply not there).
    sheets: Mutex<HashMap<String, Result<Arc<Vec<Source>>, Option<String>>>>,
    built: Mutex<HashMap<BuiltKey, Option<Frames>>>,
    table: Vec<Vec<Vec<[Cell; LEVELS.len()]>>>,
    /// Bytes held by the sprites in `built`, and the budget `trim` keeps them under.
    bytes: AtomicUsize,
    budget: AtomicUsize,
    /// The frame count (`next_frame`), and the frame each skin was last drawn or built in.
    now: AtomicU32,
    seen: Vec<AtomicU32>,
    /// Skins never let go: the classes, and whatever the client pins (its first batch).
    pinned: Vec<AtomicBool>,
    /// PERF-002. Set by a client with threads that build skins on the side: drawing then
    /// builds nothing on the spot, never waits for a set a builder is making, and leaves what
    /// is not built undrawn for a moment while it asks for it (`take_missed`). Entering a
    /// dungeon used to build its roster in one frame (0.4-0.55 s); one big sheet alone is
    /// 50-120 ms on a slow machine.
    defer: AtomicBool,
    spot: AtomicU32,
    /// Skins drawing found unbuilt and left, with the frame each was first left in.
    waiting: Mutex<HashMap<usize, u32>>,
    missed: Mutex<Vec<usize>>,
}

/// With builders on the side, how many overdue sprite sets drawing may build in a frame.
pub const SPOT_BUILDS: u32 = 1;
/// A skin left undrawn this many frames (about two seconds) is built on the spot after all,
/// `SPOT_BUILDS` a frame: a safety net, since the builders are asked again for every skin
/// left (`take_missed`) and normally finish in a fraction of that.
pub const WAIT_FRAMES: u32 = 120;

/// The tile sizes sprites are built at. Drawing at any other zoom resizes the nearest larger
/// one as it is drawn, so zooming costs nothing: nothing is rebuilt.
const LEVELS: [i32; 2] = [24, 44];

fn level_for(tile_px: i32) -> usize {
    LEVELS.iter().position(|&l| l as f32 >= tile_px as f32 * 0.85).unwrap_or(LEVELS.len() - 1)
}

fn cut(img: &png::Image, rig: &Rig, frames: usize) -> Result<Vec<Source>, String> {
    let (cw, ch, dirs) = (rig.cell.0 as usize, rig.cell.1 as usize, rig.dirs as usize);
    if img.w != cw * frames || img.h != ch * dirs {
        return Err(format!("is {} x {}, but {} frames of {} x {} in {} facings need {} x {}", img.w, img.h, frames, cw, ch, dirs, cw * frames, ch * dirs));
    }
    let mut out = Vec::with_capacity(frames * dirs);
    for dir in 0..dirs {
        for frame in 0..frames {
            let (cx, cy) = (frame * cw, dir * ch);
            let alpha = |x: usize, y: usize| img.rgba[((cy + y) * img.w + cx + x) * 4 + 3];
            let (mut x0, mut y0, mut x1, mut y1) = (cw, ch, 0, 0);
            for y in 0..ch {
                for x in 0..cw {
                    if alpha(x, y) != 0 {
                        (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
                    }
                }
            }
            if x0 >= x1 {
                (x0, y0, x1, y1) = (0, 0, 1, 1);
            }
            let (w, h) = (x1 - x0, y1 - y0);
            let mut rgba = Vec::with_capacity(w * h * 4);
            for y in y0..y1 {
                let at = ((cy + y) * img.w + cx + x0) * 4;
                rgba.extend_from_slice(&img.rgba[at..at + w * 4]);
            }
            out.push(Source { w, h, ox: x0 as i32 - rig.anchor.0 as i32, oy: y0 as i32 - rig.anchor.1 as i32, rgba });
        }
    }
    Ok(out)
}

impl Atlas {
    /// `root` is the folder the skins' layer folders are in: `content/sprites`.
    pub fn new(root: PathBuf, content: Arc<Content>, tile_px: i32) -> Atlas {
        let mut atlas = Atlas {
            root,
            content: content.clone(),
            tile_px: AtomicI32::new(tile_px),
            sheets: Mutex::default(),
            built: Mutex::default(),
            table: Vec::new(),
            bytes: AtomicUsize::new(0),
            budget: AtomicUsize::new(sprite_budget()),
            now: AtomicU32::new(1),
            seen: Vec::new(),
            pinned: Vec::new(),
            defer: AtomicBool::new(false),
            spot: AtomicU32::new(SPOT_BUILDS),
            waiting: Mutex::default(),
            missed: Mutex::default(),
        };
        atlas.set_content(content);
        atlas
    }

    pub fn tile_px(&self) -> i32 {
        self.tile_px.load(Ordering::Relaxed)
    }

    /// Sheets that are there but could not be used, and why: unreadable, or not the size the
    /// rig's cell, facings and frame count call for.
    pub fn problems(&self) -> Vec<String> {
        let mut out: Vec<String> = self.sheets.lock().unwrap().iter().filter_map(|(key, v)| v.as_ref().err().and_then(|e| e.as_ref()).map(|e| format!("{}: {e}", key.split('#').next().unwrap_or(key)))).collect();
        out.sort();
        out
    }

    /// Follow a changed content pack. What was read from disk is kept; what failed is
    /// tried again, since the change may be what fixes it.
    pub fn set_content(&mut self, content: Arc<Content>) {
        self.sheets.lock().unwrap().retain(|_, v| v.is_ok());
        self.built.lock().unwrap().retain(|_, v| v.is_some());
        self.table = content
            .skins
            .iter()
            .map(|k| {
                let clips = content.rigs.get(k.rig as usize).map_or(0, |r| r.clips.len());
                k.layers.iter().map(|_| (0..clips).map(|_| std::array::from_fn(|_| Mutex::new(None))).collect()).collect()
            })
            .collect();
        let pinned: Vec<bool> = (0..content.skins.len()).map(|s| self.pinned.get(s).is_some_and(|p| p.load(Ordering::Relaxed)) || content.class_skins.contains(&(s as u16))).collect();
        self.pinned = pinned.into_iter().map(AtomicBool::new).collect();
        self.seen = (0..content.skins.len()).map(|_| AtomicU32::new(0)).collect();
        self.content = content;
    }

    /// Draw at a new tile size. Nothing is rebuilt: sprites built for the nearest level are
    /// resized as they are drawn, and a level not drawn before is built on first use.
    pub fn rescale(&self, tile_px: i32) {
        self.tile_px.store(tile_px, Ordering::Relaxed);
    }

    /// Read every sheet again: art changed on disk.
    pub fn reload(&mut self) {
        self.sheets.lock().unwrap().clear();
        self.built.lock().unwrap().clear();
        self.bytes.store(0, Ordering::Relaxed);
        self.set_content(self.content.clone());
    }

    fn sheet(&self, rig: &Rig, folder: &str, file: &str, frames: usize) -> Option<Arc<Vec<Source>>> {
        // How a sheet is cut depends on the rig, so the rig's layout is part of what it is.
        let key = format!("{folder}/{file}#{}x{}x{}x{}@{},{}", rig.cell.0, rig.cell.1, frames, rig.dirs, rig.anchor.0, rig.anchor.1);
        if let Some(hit) = self.sheets.lock().unwrap().get(&key) {
            return hit.as_ref().ok().cloned();
        }
        // Read outside the lock, so sheets load side by side when the atlas is warmed.
        let path = self.root.join(folder).join(file);
        let sheet = match lw_shared::pak::read(&path) {
            // A layer need not have every clip: a muzzle flash has no idle. A file that is
            // simply not there is not a problem; one that is there and wrong is.
            Err(_) => Err(None),
            Ok(bytes) => png::decode(&bytes).map_err(str::to_string).and_then(|img| cut(&img, rig, frames)).map(Arc::new).map_err(Some),
        };
        self.sheets.lock().unwrap().entry(key).or_insert(sheet).as_ref().ok().cloned()
    }

    /// Every character is outlined so it reads against any ground; only the bottom layer
    /// gets it, so stacked layers do not outline each other.
    fn edge(&self, skin: usize, layer: usize) -> Option<u32> {
        if layer > 0 { None } else if self.content.class_skins.contains(&(skin as u16)) { Some(PLAYER_EDGE) } else { Some(MONSTER_EDGE) }
    }

    /// What a built set is kept under in `built`: skins that share a layer share its sprites.
    fn built_key(&self, skin: usize, layer: usize, clip: usize, level: usize) -> Option<BuiltKey> {
        let k = self.content.skins.get(skin)?;
        let rig = self.content.rigs.get(k.rig as usize)?;
        let (l, c) = (k.layers.get(layer)?, rig.clips.get(clip)?);
        let scale = LEVELS[level] as f32 / rig.tile_px.max(1) as f32 * k.scale_pct as f32 / 100.0;
        let edge = self.edge(skin, layer);
        Some((format!("{}/{}#{}x{}x{}x{}@{},{}~{:?}", l.folder, c.file, rig.cell.0, rig.cell.1, c.frames, rig.dirs, rig.anchor.0, rig.anchor.1, edge), l.tint, l.gain_pct, (scale * 1000.0) as u32, rig.smooth))
    }

    fn build(&self, skin: usize, layer: usize, clip: usize, level: usize) -> Option<Frames> {
        let k = self.content.skins.get(skin)?;
        let rig = self.content.rigs.get(k.rig as usize)?;
        let (l, c) = (k.layers.get(layer)?, rig.clips.get(clip)?);
        let scale = LEVELS[level] as f32 / rig.tile_px.max(1) as f32 * k.scale_pct as f32 / 100.0;
        let edge = self.edge(skin, layer);
        let key = self.built_key(skin, layer, clip, level)?;
        if let Some(hit) = self.built.lock().unwrap().get(&key) {
            return hit.clone();
        }
        let frames = self.sheet(rig, &l.folder, &c.file, c.frames as usize).map(|sources| {
            let mul = [(l.tint >> 16 & 255) * l.gain_pct as u32, (l.tint >> 8 & 255) * l.gain_pct as u32, (l.tint & 255) * l.gain_pct as u32];
            let plain = l.tint & 0xFFFFFF == 0xFFFFFF && l.gain_pct == 100;
            Arc::new(
                sources
                    .iter()
                    .map(|f| {
                        let mut rgba = f.rgba.clone();
                        if !plain {
                            for p in rgba.chunks_exact_mut(4) {
                                for ch in 0..3 {
                                    p[ch] = (p[ch] as u32 * mul[ch] / 25500).min(255) as u8;
                                }
                            }
                        }
                        let (rgba, w, h) = if rig.smooth { scale_rgba(&rgba, f.w, f.h, scale) } else { scale_nearest(&rgba, f.w, f.h, scale) };
                        let (ax, ay) = (-(f.ox as f32 * scale).round() as i32, -(f.oy as f32 * scale).round() as i32);
                        match edge {
                            Some(color) => Sprite::outlined(&rgba, w, h, ax, ay, color),
                            None => Sprite::from_rgba(&rgba, w, h, ax, ay),
                        }
                    })
                    .collect::<Vec<Sprite>>(),
            )
        });
        let mut built = self.built.lock().unwrap();
        match built.entry(key) {
            std::collections::hash_map::Entry::Occupied(e) => e.get().clone(),
            std::collections::hash_map::Entry::Vacant(e) => {
                if let Some(f) = &frames {
                    self.bytes.fetch_add(f.iter().map(|s| s.bytes()).sum::<usize>(), Ordering::Relaxed);
                }
                e.insert(frames).clone()
            }
        }
    }

    /// The sprites for one skin, layer, clip and size, built now if they are not yet (or
    /// were let go). Marks the skin as used this frame.
    fn frames(&self, skin: usize, layer: usize, clip: usize, level: usize) -> Option<Frames> {
        let cell = &self.table.get(skin)?.get(layer)?.get(clip)?[level];
        if let Some(t) = self.seen.get(skin) {
            t.store(self.now.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        let mut slot = cell.lock().unwrap_or_else(|e| e.into_inner());
        if slot.is_none() {
            *slot = Some(self.build(skin, layer, clip, level));
        }
        slot.clone().flatten()
    }

    /// The sprites for drawing in the world (`draw_clip_sized` at the world's own size): like
    /// `frames`, but with builders on the side (`set_defer`) it never waits for a set being
    /// built there and builds nothing on the spot; a set it leaves is drawn a few frames
    /// later, once built (or on the spot after `WAIT_FRAMES`, `SPOT_BUILDS` a frame).
    fn frames_drawn(&self, skin: usize, layer: usize, clip: usize, level: usize) -> Option<Frames> {
        if !self.defer.load(Ordering::Relaxed) || level != self.level() {
            return self.frames(skin, layer, clip, level);
        }
        let cell = &self.table.get(skin)?.get(layer)?.get(clip)?[level];
        let now = self.now.load(Ordering::Relaxed);
        if let Some(t) = self.seen.get(skin) {
            t.store(now, Ordering::Relaxed);
        }
        let mut slot = match cell.try_lock() {
            Ok(s) => s,
            Err(std::sync::TryLockError::Poisoned(e)) => e.into_inner(),
            // A builder is making it this moment: draw it next frame.
            Err(std::sync::TryLockError::WouldBlock) => return None,
        };
        if slot.is_none() {
            let overdue = {
                let mut waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
                match waiting.get(&skin) {
                    Some(&first) => now.wrapping_sub(first) >= WAIT_FRAMES,
                    None => {
                        waiting.insert(skin, now);
                        self.missed.lock().unwrap_or_else(|e| e.into_inner()).push(skin);
                        false
                    }
                }
            };
            if !overdue || self.spot.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_sub(1)).is_err() {
                return None;
            }
            *slot = Some(self.build(skin, layer, clip, level));
        }
        slot.clone().flatten()
    }

    /// With threads building skins on the side, drawing defers what is not built yet
    /// (`frames_drawn`) instead of building all of it on the spot.
    pub fn set_defer(&self, on: bool) {
        self.defer.store(on, Ordering::Relaxed);
    }

    /// Skins drawing found unbuilt since the last call (each once until it is built): ask
    /// the builders for them.
    pub fn take_missed(&self) -> Vec<usize> {
        std::mem::take(&mut *self.missed.lock().unwrap_or_else(|e| e.into_inner()))
    }

    /// A new frame begins: skins drawn from now on are stamped with it.
    pub fn next_frame(&self) {
        self.now.fetch_add(1, Ordering::Relaxed);
        self.spot.store(SPOT_BUILDS, Ordering::Relaxed);
        // Skins left waiting that are built now (or long overdue) are let off the list.
        let now = self.now.load(Ordering::Relaxed);
        let mut waiting = self.waiting.lock().unwrap_or_else(|e| e.into_inner());
        if !waiting.is_empty() {
            waiting.retain(|&skin, first| now.wrapping_sub(*first) < WAIT_FRAMES * 2 && !self.is_built(skin));
        }
    }

    /// Never let this skin go (the client's first batch: the classes and the town's keepers).
    pub fn pin(&self, skin: usize) {
        if let Some(p) = self.pinned.get(skin) {
            p.store(true, Ordering::Relaxed);
        }
    }

    /// Bytes held by built sprites now, and the budget.
    pub fn held(&self) -> (usize, usize) {
        (self.bytes.load(Ordering::Relaxed), self.budget.load(Ordering::Relaxed))
    }

    pub fn set_budget(&self, bytes: usize) {
        self.budget.store(bytes, Ordering::Relaxed);
    }

    /// Is anything of this skin built (at any size)? A cell being built just now is not counted.
    pub fn is_built(&self, skin: usize) -> bool {
        self.table.get(skin).is_some_and(|layers| layers.iter().flatten().flatten().any(|c| c.try_lock().is_ok_and(|s| matches!(*s, Some(Some(_))))))
    }

    /// Over budget: let go of the skins drawn longest ago (not pinned, not drawn or built for
    /// `idle` frames) until a little under it, so it does not churn at the edge. Call it
    /// between frames. Returns the skins let go, for whoever asks for skins ahead to ask
    /// again when they are next wanted.
    pub fn trim(&self, idle: u32) -> Vec<usize> {
        let budget = self.budget.load(Ordering::Relaxed);
        if self.bytes.load(Ordering::Relaxed) <= budget {
            return Vec::new();
        }
        let now = self.now.load(Ordering::Relaxed);
        let mut old: Vec<(u32, usize)> = self
            .seen
            .iter()
            .enumerate()
            .filter(|&(s, _)| !self.pinned.get(s).is_some_and(|p| p.load(Ordering::Relaxed)))
            .map(|(s, t)| (t.load(Ordering::Relaxed), s))
            .filter(|&(t, _)| now.saturating_sub(t) >= idle.max(1))
            .collect();
        old.sort_unstable();
        let goal = budget - budget / 8;
        let mut out = Vec::new();
        for (_, skin) in old {
            if self.bytes.load(Ordering::Relaxed) <= goal {
                break;
            }
            if self.evict(skin) {
                out.push(skin);
            }
        }
        out
    }

    /// Let go of one skin's built sprites. A cell being built just now is left alone; sprites
    /// another skin shares stay until neither holds them.
    fn evict(&self, skin: usize) -> bool {
        let Some(layers) = self.table.get(skin) else { return false };
        let mut taken: Vec<(usize, usize, usize, Frames)> = Vec::new();
        for (l, clips) in layers.iter().enumerate() {
            for (c, levels) in clips.iter().enumerate() {
                for (v, cell) in levels.iter().enumerate() {
                    let Ok(mut slot) = cell.try_lock() else { continue };
                    if matches!(*slot, Some(Some(_))) {
                        if let Some(Some(f)) = slot.take() {
                            taken.push((l, c, v, f));
                        }
                    }
                }
            }
        }
        if taken.is_empty() {
            return false;
        }
        let mut built = self.built.lock().unwrap();
        for (l, c, v, f) in taken {
            drop(f);
            let Some(key) = self.built_key(skin, l, c, v) else { continue };
            // Only `built` holds it now: no other skin's cell, no draw.
            if built.get(&key).is_some_and(|e| e.as_ref().is_some_and(|f| Arc::strong_count(f) == 1)) {
                if let Some(Some(f)) = built.remove(&key) {
                    self.bytes.fetch_sub(f.iter().map(|s| s.bytes()).sum::<usize>(), Ordering::Relaxed);
                }
            }
        }
        true
    }

    /// Build everything these skins can show, at every size the atlas keeps, on every core:
    /// so that nothing is read or resized in the middle of play, zooming included. Each sheet
    /// is read, built at every size and let go, one at a time.
    pub fn warm(&self, skins: &[usize]) {
        self.warm_with(skins, std::thread::available_parallelism().map_or(2, |n| n.get()).min(8));
    }

    /// `warm` on `threads` threads, in the order the skins are given. Safe to run beside the
    /// drawing thread: a sprite drawn before its turn is built then, once, and the warm skips it.
    pub fn warm_with(&self, skins: &[usize], threads: usize) {
        let jobs: Vec<(usize, usize, usize)> = skins
            .iter()
            .flat_map(|&s| self.table.get(s).into_iter().flat_map(move |layers| layers.iter().enumerate().flat_map(move |(l, clips)| (0..clips.len()).map(move |c| (s, l, c)))))
            .collect();
        let next = AtomicUsize::new(0);
        std::thread::scope(|scope| {
            for _ in 0..threads.max(1) {
                scope.spawn(|| loop {
                    let Some(&(s, l, c)) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) else { break };
                    for v in 0..LEVELS.len() {
                        self.frames(s, l, c, v);
                    }
                    // Every size is built from this sheet: let the decoded sheet go, or the
                    // whole pack sits in memory at full size.
                    self.drop_sheet(s, l, c);
                });
            }
        });
    }

    /// Build one skin, every layer and clip, at the size now drawn (not every size: a zoom
    /// past a level builds that level when it is drawn, or when asked again). For a thread
    /// that builds skins ahead of their being drawn.
    pub fn build_skin(&self, skin: usize) {
        let level = self.level();
        let Some(layers) = self.table.get(skin) else { return };
        for (l, clips) in layers.iter().enumerate() {
            for c in 0..clips.len() {
                self.frames(skin, l, c, level);
                self.drop_sheet(skin, l, c);
            }
        }
    }

    /// Which of the built sizes the current tile size draws from.
    pub fn level(&self) -> usize {
        level_for(self.tile_px())
    }

    fn drop_sheet(&self, skin: usize, layer: usize, clip: usize) {
        let Some(k) = self.content.skins.get(skin) else { return };
        let Some(rig) = self.content.rigs.get(k.rig as usize) else { return };
        let (Some(l), Some(c)) = (k.layers.get(layer), rig.clips.get(clip)) else { return };
        let key = format!("{}/{}#{}x{}x{}x{}@{},{}", l.folder, c.file, rig.cell.0, rig.cell.1, c.frames, rig.dirs, rig.anchor.0, rig.anchor.1);
        let mut sheets = self.sheets.lock().unwrap();
        if matches!(sheets.get(&key), Some(Ok(_))) {
            sheets.remove(&key);
        }
    }

    /// Memory held by built sprites, in bytes, by skin folder and clip file.
    pub fn report(&self) -> Vec<(String, usize)> {
        let built = self.built.lock().unwrap();
        let mut by: std::collections::BTreeMap<String, usize> = Default::default();
        for (k, v) in built.iter() {
            if let Some(f) = v {
                *by.entry(k.0.split('#').next().unwrap_or("").to_string()).or_default() += f.iter().map(|s| s.bytes()).sum::<usize>();
            }
        }
        by.into_iter().collect()
    }

    /// Let go of the decoded sheets once everything is built from them: they are the bulk of
    /// the memory, and only a content change (which reads them again) needs them.
    pub fn forget_sheets(&self) {
        self.sheets.lock().unwrap().retain(|_, v| v.is_err());
    }

    /// The frame of a clip to show.
    fn frame(frames: usize, fps: u16, looping: bool, at: At) -> usize {
        match at {
            At::Time(t) if looping => (t.max(0.0) * fps as f64) as usize % frames.max(1),
            At::Time(t) => ((t.max(0.0) * fps as f64) as usize).min(frames.saturating_sub(1)),
            At::Part(p) => ((p.clamp(0.0, 1.0) * frames as f32) as usize).min(frames.saturating_sub(1)),
            At::Reverse(t) => frames.max(1) - 1 - (t.max(0.0) * fps as f64) as usize % frames.max(1),
        }
    }

    /// Draw a skin doing `role`, facing `turn` (a binary angle on screen: 0 right, clockwise),
    /// with its anchor at (x, y). Returns how far above the anchor the drawing reaches, for
    /// placing a name or a health bar; 0 if the skin has nothing for the role.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, c: &mut Canvas, skin: usize, role: usize, turn: u16, at: At, x: i32, y: i32, look: &Look) -> i32 {
        let Some(k) = self.content.skins.get(skin) else { return 0 };
        let Some(rig) = self.content.rigs.get(k.rig as usize) else { return 0 };
        match k.clip(rig, role) {
            Some(clip) => self.draw_clip(c, skin, clip, turn, at, x, y, look),
            None => 0,
        }
    }

    /// The box a role's first frame facing `turn` fills, relative to its anchor, as drawn at a
    /// tile of `tile_px` pixels: (left, top, right, bottom). For fitting a portrait to a frame.
    pub fn bounds(&self, skin: usize, role: usize, turn: u16, tile_px: i32) -> Option<(f32, f32, f32, f32)> {
        let k = self.content.skins.get(skin)?;
        let rig = self.content.rigs.get(k.rig as usize)?;
        let clip = k.clip(rig, role)?;
        let def = rig.clips.get(clip)?;
        let at = rig.row(turn) * def.frames as usize;
        let level = level_for(tile_px);
        let zoom = tile_px as f32 / LEVELS[level] as f32;
        let mut out: Option<(f32, f32, f32, f32)> = None;
        for layer in 0..k.layers.len() {
            let Some(f) = self.frames(skin, layer, clip, level) else { continue };
            let Some(s) = f.get(at) else { continue };
            let Some((l, t, r, b)) = s.bounds() else { continue };
            let bx = ((l - s.ax) as f32 * zoom, (t - s.ay) as f32 * zoom, (r - s.ax) as f32 * zoom, (b - s.ay) as f32 * zoom);
            out = Some(match out {
                None => bx,
                Some(o) => (o.0.min(bx.0), o.1.min(bx.1), o.2.max(bx.2), o.3.max(bx.3)),
            });
        }
        out
    }

    /// Draw one clip of a skin by its place in the rig's list. The editor previews with this.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_clip(&self, c: &mut Canvas, skin: usize, clip: usize, turn: u16, at: At, x: i32, y: i32, look: &Look) -> i32 {
        self.draw_clip_sized(c, skin, clip, turn, at, x, y, look, self.tile_px())
    }

    /// Draw a role as if a tile were `tile_px` pixels: a larger portrait in a window.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_sized(&self, c: &mut Canvas, skin: usize, role: usize, turn: u16, at: At, x: i32, y: i32, look: &Look, tile_px: i32) -> i32 {
        let Some(k) = self.content.skins.get(skin) else { return 0 };
        let Some(rig) = self.content.rigs.get(k.rig as usize) else { return 0 };
        match k.clip(rig, role) {
            Some(clip) => self.draw_clip_sized(c, skin, clip, turn, at, x, y, look, tile_px),
            None => 0,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_clip_sized(&self, c: &mut Canvas, skin: usize, clip: usize, turn: u16, at: At, x: i32, y: i32, look: &Look, tile_px: i32) -> i32 {
        let Some(k) = self.content.skins.get(skin) else { return 0 };
        let Some(rig) = self.content.rigs.get(k.rig as usize) else { return 0 };
        let Some(def) = rig.clips.get(clip) else { return 0 };
        let at = rig.row(turn) * def.frames as usize + Atlas::frame(def.frames as usize, def.fps, def.looping, at);
        let level = level_for(tile_px);
        let zoom = tile_px as f32 / LEVELS[level] as f32;
        let mut top = 0;
        for layer in 0..k.layers.len() {
            let Some(f) = self.frames_drawn(skin, layer, clip, level) else { continue };
            if let Some(sprite) = f.get(at) {
                c.blit_scaled(sprite, x, y, zoom, look);
                top = top.max((sprite.ay as f32 * zoom) as i32);
            }
        }
        top
    }

    /// Draw a pose: one clip, or for an upper/lower split the legs and then the torso, the
    /// torso moved by the rig's `torso_bob` for the legs' frame so it rides the hips.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_pose(&self, c: &mut Canvas, skin: usize, p: &Pose, x: i32, y: i32, look: &Look) -> i32 {
        let top = self.draw(c, skin, p.role, p.turn, p.at, x, y, look);
        let Some((turn, at)) = p.torso else { return top };
        let (Some(k), Some(rig)) = (self.content.skins.get(skin), self.content.skins.get(skin).and_then(|k| self.content.rigs.get(k.rig as usize))) else { return top };
        let (dx, dy) = match k.clip(rig, LEGS).and_then(|l| rig.clips.get(l)) {
            Some(def) => {
                let frame = Atlas::frame(def.frames as usize, def.fps, def.looping, p.at);
                rig.torso_bob.get(rig.row(p.turn)).and_then(|row| row.get(frame)).copied().unwrap_or((0, 0))
            }
            None => (0, 0),
        };
        // Bob is in cell pixels: scale it to the screen.
        let px = self.tile_px() as f32 / rig.tile_px.max(1) as f32 * k.scale_pct as f32 / 100.0;
        let t = self.draw(c, skin, TORSO, turn, at, x + (dx as f32 * px).round() as i32, y + (dy as f32 * px).round() as i32, look);
        top.max(t)
    }

    /// How far above its feet a skin's body is centred, in screen pixels at the current zoom:
    /// half its standing height. Bodies are drawn this much lower than their position, so the
    /// position (and the hit circle around it) is the middle of the body, not the feet.
    pub fn body_mid(&self, skin: usize) -> i32 {
        let tile_px = self.tile_px();
        let level = level_for(tile_px);
        let zoom = tile_px as f32 / LEVELS[level] as f32;
        let Some(k) = self.content.skins.get(skin) else { return 0 };
        let Some(rig) = self.content.rigs.get(k.rig as usize) else { return 0 };
        let Some(clip) = k.clip(rig, IDLE) else { return 0 };
        // The frame facing the viewer, first frame.
        let at = rig.row(16384) * rig.clips[clip].frames as usize;
        self.frames_drawn(skin, 0, clip, level).and_then(|f| f.get(at).map(|s| ((s.ay - 1) as f32 * zoom * 0.5) as i32)).unwrap_or(0)
    }

    /// Where to put a skin's anchor, relative to the character's position, so the body is
    /// centred on it facing `turn` (on screen): down by half its standing height (`body_mid`),
    /// and sideways by however far that facing's standing frame carries its mass off the
    /// anchor. The hit circle is round and centred on the position, so this keeps the body
    /// inside it the same way at every facing and every camera angle.
    pub fn body_offset(&self, skin: usize, turn: u16) -> (i32, i32) {
        let tile_px = self.tile_px();
        let level = level_for(tile_px);
        let zoom = tile_px as f32 / LEVELS[level] as f32;
        let mid = self.body_mid(skin);
        let Some(k) = self.content.skins.get(skin) else { return (0, mid) };
        let Some(rig) = self.content.rigs.get(k.rig as usize) else { return (0, mid) };
        let Some(clip) = k.clip(rig, IDLE) else { return (0, mid) };
        let at = rig.row(turn) * rig.clips[clip].frames as usize;
        let dx = self.frames_drawn(skin, 0, clip, level).and_then(|f| f.get(at).map(|s| s.mass_x() * zoom)).unwrap_or(0.0);
        (-dx.round() as i32, mid)
    }

    /// Choose what a body shows. Legs always match the ground: with strafing and backpedal
    /// clips, a body faces its aim and uses the cycle that fits the angle between that and
    /// where it is going; without them it turns to face the way it walks. An attack plays
    /// while moving only if there is a running attack; otherwise the legs win. Nothing
    /// slides. `heading` and `aiming` are world angles; `camera` is how far the view is
    /// turned. `swing` and `cast` are how far through an attack or an ability it is.
    #[allow(clippy::too_many_arguments)]
    pub fn pose(&self, skin: usize, moving: bool, heading: u16, aiming: Option<u16>, swing: Option<f32>, cast: Option<f32>, cycle: f64, camera: u16) -> Pose {
        let strafes = self.has(skin, LEFT) && self.has(skin, RIGHT) && self.has(skin, BACK);
        let facing = if moving && !strafes { heading } else { aiming.unwrap_or(heading) };
        let turn = facing.wrapping_sub(camera);
        if moving {
            // Attacking or casting on the move: the plain run, turned to face the aim (played
            // backwards when moving away from it); the shots and muzzle flash show the attack.
            // Austin (2026-12-10): no halves cut from flat art until layered exports arrive, and
            // the full attack only standing still. Layered art (the Soldier: Legs + Torso)
            // still splits, and a creature's one-shot running attack still plays.
            if let (true, Some(aim)) = (swing.is_some() || cast.is_some(), aiming) {
                let turn = aim.wrapping_sub(camera);
                let back = (heading.wrapping_sub(aim) as i16 as i32).abs() > 16384 + 2048;
                let at = if back { At::Reverse(cycle) } else { At::Time(cycle) };
                if let Some(p) = swing {
                    if self.has(skin, LEGS) && self.has(skin, TORSO) {
                        return Pose { role: LEGS, turn, at, torso: Some((turn, At::Part(p))) };
                    }
                    if self.has(skin, ATTACK_RUN) && !self.looping(skin, ATTACK_RUN) {
                        return Pose { role: ATTACK_RUN, turn, at: At::Part(p), torso: None };
                    }
                }
                return Pose { role: RUN, turn, at, torso: None };
            }
            let rel = heading.wrapping_sub(facing) as i16 as i32;
            let role = if rel.abs() <= 8192 {
                match swing {
                    Some(p) if aiming.is_some() && self.has(skin, ATTACK_RUN) && !self.looping(skin, ATTACK_RUN) => return Pose { role: ATTACK_RUN, turn, at: At::Part(p), torso: None },
                    _ => RUN,
                }
            } else if rel.abs() >= 24576 {
                BACK
            } else if rel > 0 {
                RIGHT
            } else {
                LEFT
            };
            return Pose { role, turn, at: At::Time(cycle), torso: None };
        }
        if let Some(p) = cast {
            return Pose { role: CAST, turn, at: At::Part(p), torso: None };
        }
        if let Some(p) = swing {
            return Pose { role: ATTACK, turn, at: At::Part(p), torso: None };
        }
        Pose { role: IDLE, turn, at: At::Time(cycle), torso: None }
    }

    /// Does this skin have a clip for the role itself (not a stand-in)?
    pub fn has(&self, skin: usize, role: usize) -> bool {
        self.content.skins.get(skin).is_some_and(|k| k.roles[role].is_some() || self.content.rigs.get(k.rig as usize).is_some_and(|r| r.roles[role].is_some()))
    }

    /// Does this role's clip loop?
    pub fn looping(&self, skin: usize, role: usize) -> bool {
        let clip = self.content.skins.get(skin).and_then(|k| self.content.rigs.get(k.rig as usize).and_then(|r| k.clip(r, role).map(|c| &r.clips[c])));
        clip.is_some_and(|c| c.looping)
    }

    /// How long a role's clip takes to play once, in seconds.
    pub fn seconds(&self, skin: usize, role: usize) -> f32 {
        let clip = self.content.skins.get(skin).and_then(|k| self.content.rigs.get(k.rig as usize).and_then(|r| k.clip(r, role).map(|c| &r.clips[c])));
        clip.map_or(0.5, |c| c.frames as f32 / c.fps.max(1) as f32)
    }
}
