//! Pets on the client: the art (cats, dinosaurs, eggs, the incubator), what the server says
//! about your pets and the pets around you, the companions trotting after their owners, the
//! Pet Sitter and her incubator in your hideout, and the Pets window (Space by either).
//!
//! A pet has no position on the server: it acts from its owner's. Here it is a follower that
//! eases after its owner, so it moves like an animal and not like a cursor, and it leaps or
//! pounces whenever one of its volleys arrives.

use crate::assets::Art;
use crate::game::Game;
use crate::render::View;
use crate::ui::{button, ACCENT, HAZE, LINE, MUTE, PANEL_2, RESIN, SOFT};
use lw_draw::gfx::{Canvas, Look, Sprite};
use lw_draw::platform::Events;
use lw_protocol::*;
use lw_shared::content::Content;
use lw_shared::fx::{ONE, V2};
use lw_shared::pet::{self, Book, Egg, Look as PetLook};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

/// Why a pet button is off away from the incubator.
const AT_INCUBATOR: &str = "Do this at the incubator in your hideout";

// The kernel's pet requests (`lw_kernel::world::pets::PET_*`).
pub const PET_BUY: u8 = 1;
pub const PET_INCUBATE: u8 = 2;
pub const PET_ACTIVE: u8 = 3;
pub const PET_UPGRADE: u8 = 4;
pub const PET_REROLL: u8 = 5;
pub const PET_RELEASE: u8 = 6;
pub const PET_TAKE_EGG: u8 = 7;

/// The skin the Pet Sitter wears.
const SITTER_SKIN: &str = "renegade-caster";
const OUTLINE: u32 = 0x05080C;

// ---- Art ---------------------------------------------------------------------------------------

/// One cat's clips, facing right and flipped to face left.
struct CatArt {
    idle: Vec<[Sprite; 2]>,
    walk: Vec<[Sprite; 2]>,
    run: Vec<[Sprite; 2]>,
    sit: Vec<[Sprite; 2]>,
    meow: Vec<[Sprite; 2]>,
}

/// One eight-facing animal's clips (a dinosaur or a mega-pack animal): eight facings (rows E, SE, S, SW, W, NW, N, NE on screen), eight
/// frames each.
pub struct BeastArt {
    idle: Vec<Vec<Sprite>>,
    walk: Vec<Vec<Sprite>>,
    run: Vec<Vec<Sprite>>,
    attack: Vec<Vec<Sprite>>,
    /// How big the animal is drawn in its idle clip, in pixels (its longer side), for fitting
    /// it in a box.
    size: f32,
}

/// A side-on animal's clips, facing right and flipped to face left. `sleep` may be empty.
pub struct SideArt {
    idle: Vec<[Sprite; 2]>,
    run: Vec<[Sprite; 2]>,
    sleep: Vec<[Sprite; 2]>,
    size: f32,
}

/// The longer side of what is drawn in the frames of row `row` (cells of `c` pixels).
fn extent(img: &lw_draw::png::Image, c: usize, row: usize) -> f32 {
    let (mut x0, mut y0, mut x1, mut y1) = (c, c, 0, 0);
    for y in row * c..((row + 1) * c).min(img.h) {
        for x in 0..img.w {
            if img.rgba[(y * img.w + x) * 4 + 3] > 0 {
                let (fx, fy) = (x % c, y % c);
                (x0, y0, x1, y1) = (x0.min(fx), y0.min(fy), x1.max(fx), y1.max(fy));
            }
        }
    }
    (x1.saturating_sub(x0)).max(y1.saturating_sub(y0)).max(8) as f32
}

/// Where the ground is in an eight-facing sheet's cells: the lowest drawn line of the side
/// views (rows 0 and 4, east and west), where only feet reach down. Seen from the front or
/// the back a tail or a long neck hangs lower on screen than the feet, so the lowest line of
/// the whole sheet would hold every facing up off the ground.
fn ground_of(img: &lw_draw::png::Image, c: usize) -> usize {
    let mut foot = 0;
    for row in [0, 4] {
        for y in row * c..((row + 1) * c).min(img.h) {
            if (0..img.w).any(|x| img.rgba[(y * img.w + x) * 4 + 3] > 0) {
                foot = foot.max(y - row * c);
            }
        }
    }
    if foot == 0 { foot_of(img, c) } else { foot }
}

/// The lowest drawn line within a sheet's cells of height `c`: where the feet are.
fn foot_of(img: &lw_draw::png::Image, c: usize) -> usize {
    let mut foot = 0;
    for y in 0..img.h {
        if (0..img.w).any(|x| img.rgba[(y * img.w + x) * 4 + 3] > 0) {
            foot = foot.max(y % c);
        }
    }
    foot
}

pub struct PetArt {
    cats: Vec<CatArt>,
    /// The eight-facing animals and the side-on ones, each read the first time it is wanted:
    /// on the side (`want`) as soon as a pet of that kind is known, so the window and the
    /// hideout never stop to read one (PERF-002: about 20 ms each, a pause per pet on the
    /// first incubator open). Drawing one not read yet reads it there, as before.
    beasts: Arc<Vec<OnceLock<Option<BeastArt>>>>,
    sides: Arc<Vec<OnceLock<Option<SideArt>>>>,
    /// Kinds already sent to the reader thread (beasts, then sides), and that thread.
    asked: Vec<AtomicBool>,
    reader: Mutex<Option<std::sync::mpsc::Sender<PetLook>>>,
    dir: std::path::PathBuf,
    /// Egg designs: the whole egg, then five frames of hatching.
    eggs: Vec<Vec<Sprite>>,
    /// Box, nest, cover, lamp, beam.
    incubator: Vec<Sprite>,
    loaded: bool,
}

fn crop(img: &lw_draw::png::Image, x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; w * h * 4];
    for row in 0..h {
        for col in 0..w {
            let (sx, sy) = (x + col, y + row);
            if sx < img.w && sy < img.h {
                let s = (sy * img.w + sx) * 4;
                out[(row * w + col) * 4..(row * w + col) * 4 + 4].copy_from_slice(&img.rgba[s..s + 4]);
            }
        }
    }
    out
}

fn flip(rgba: &[u8], w: usize, h: usize) -> Vec<u8> {
    let mut out = vec![0u8; rgba.len()];
    for y in 0..h {
        for x in 0..w {
            let (a, b) = ((y * w + x) * 4, (y * w + w - 1 - x) * 4);
            out[b..b + 4].copy_from_slice(&rgba[a..a + 4]);
        }
    }
    out
}

fn read(dir: &Path, file: &str) -> Option<lw_draw::png::Image> {
    lw_draw::png::decode(&lw_shared::pak::read(dir.join(file)).ok()?).ok()
}

/// Read an eight-facing animal's art (`PetArt::beast`, or the reader thread).
fn read_beast(dir: &Path, n: u8) -> Option<BeastArt> {
    let name = pet::BEASTS[n as usize];
    // A clip: eight square frames a row, eight rows of facings. The feet sit on the
    // lowest drawn line of the sheet's cells.
    let cut = |img: &lw_draw::png::Image| -> Vec<Vec<Sprite>> {
        let c = img.w / 8;
        let foot = ground_of(img, c);
        (0..8).map(|row| (0..8).map(|f| Sprite::outlined(&crop(img, f * c, row * c, c, c), c, c, (c / 2) as i32, foot as i32, OUTLINE)).collect()).collect()
    };
    let clip = |what: &str| -> Option<Vec<Vec<Sprite>>> { Some(cut(&read(dir, &format!("{name}-{what}.png"))?)) };
    // The idle sheet is read once, for its frames and the animal's size.
    let idle_img = read(dir, &format!("{name}-idle.png"))?;
    let size = extent(&idle_img, idle_img.w / 8, 1);
    Some(BeastArt { idle: cut(&idle_img), walk: clip("walk")?, run: clip("run")?, attack: clip("attack")?, size })
}

/// Read a side-on animal's art.
fn read_side(dir: &Path, n: u8) -> Option<SideArt> {
    let (name, sleeps) = pet::SIDES[n as usize];
    // Square frames in a row, facing right.
    let clip = |what: &str| -> Option<Vec<[Sprite; 2]>> {
        let img = read(dir, &format!("side-{name}-{what}.png"))?;
        let c = img.h;
        let foot = foot_of(&img, c) as i32;
        Some(
            (0..img.w / c)
                .map(|f| {
                    let px = crop(&img, f * c, 0, c, c);
                    [Sprite::outlined(&px, c, c, c as i32 / 2, foot, OUTLINE), Sprite::outlined(&flip(&px, c, c), c, c, c as i32 / 2, foot, OUTLINE)]
                })
                .collect(),
        )
    };
    let sleep = if sleeps { clip("sleep")? } else { Vec::new() };
    let size = read(dir, &format!("side-{name}-idle.png")).map_or(32.0, |img| extent(&img, img.h, 0));
    Some(SideArt { idle: clip("idle")?, run: clip("run")?, sleep, size })
}

impl PetArt {
    pub fn load(sprites: &Path) -> PetArt {
        let dir = sprites.join("pets");
        let beasts = Arc::new((0..pet::BEASTS.len()).map(|_| OnceLock::new()).collect());
        let sides = Arc::new((0..pet::SIDES.len()).map(|_| OnceLock::new()).collect());
        let asked = (0..pet::BEASTS.len() + pet::SIDES.len()).map(|_| AtomicBool::new(false)).collect();
        let mut art = PetArt { cats: Vec::new(), beasts, sides, asked, reader: Mutex::new(None), dir: dir.clone(), eggs: Vec::new(), incubator: Vec::new(), loaded: false };
        // A cat clip: 50 px frames in a row, the feet on row 32, facing right.
        let clip = |name: &str| -> Vec<[Sprite; 2]> {
            let Some(img) = read(&dir, name) else { return Vec::new() };
            (0..img.w / 50)
                .map(|f| {
                    let px = crop(&img, f * 50, 0, 50, 50);
                    [Sprite::outlined(&px, 50, 50, 25, 32, OUTLINE), Sprite::outlined(&flip(&px, 50, 50), 50, 50, 25, 32, OUTLINE)]
                })
                .collect()
        };
        for n in 1..=6 {
            art.cats.push(CatArt {
                idle: clip(&format!("cat-{n}-idle.png")),
                walk: clip(&format!("cat-{n}-walk.png")),
                run: clip(&format!("cat-{n}-run.png")),
                sit: clip(&format!("cat-{n}-sit.png")),
                meow: clip(&format!("cat-{n}-meow.png")),
            });
        }
        if let Some(img) = read(&dir, "eggs.png") {
            for row in 0..img.h / 16 {
                art.eggs.push((0..13).map(|col| Sprite::outlined(&crop(&img, col * 16, row * 16, 16, 16), 16, 16, 8, 15, OUTLINE)).collect());
            }
        }
        if let Some(img) = read(&dir, "incubator.png") {
            for i in 0..5 {
                art.incubator.push(Sprite::from_rgba(&crop(&img, i * 26, 0, 26, 26), 26, 26, 13, 26));
            }
        }
        art.loaded = !art.cats.iter().any(|c| c.idle.is_empty()) && pet::BEASTS.iter().all(|d| lw_shared::pak::is_file(dir.join(format!("{d}-idle.png")))) && art.eggs.len() >= 32 && art.incubator.len() == 5;
        if !art.loaded {
            eprintln!("pet art is missing from {} (run tools/import_pets.py): pets are drawn as dots", dir.display());
        }
        art
    }

    /// A pet of this species will be drawn (one you own, or one near): read its art on the
    /// side thread now, once. Cats and eggs are read at start.
    pub fn want(&self, species: u8) {
        if !self.loaded {
            return;
        }
        let look = pet::species(species).look;
        let k = match look {
            PetLook::Beast(n) => n as usize,
            PetLook::Side(n) => pet::BEASTS.len() + n as usize,
            _ => return,
        };
        let Some(asked) = self.asked.get(k) else { return };
        if asked.swap(true, Ordering::Relaxed) {
            return;
        }
        let mut reader = self.reader.lock().unwrap_or_else(|e| e.into_inner());
        if reader.is_none() {
            let (tx, rx) = std::sync::mpsc::channel::<PetLook>();
            let (beasts, sides, dir) = (self.beasts.clone(), self.sides.clone(), self.dir.clone());
            let spawned = std::thread::Builder::new().name("pet art".into()).spawn(move || {
                while let Ok(look) = rx.recv() {
                    match look {
                        PetLook::Beast(n) => {
                            if let Some(cell) = beasts.get(n as usize) {
                                cell.get_or_init(|| read_beast(&dir, n));
                            }
                        }
                        PetLook::Side(n) => {
                            if let Some(cell) = sides.get(n as usize) {
                                cell.get_or_init(|| read_side(&dir, n));
                            }
                        }
                        _ => {}
                    }
                }
            });
            if spawned.is_err() {
                return;
            }
            *reader = Some(tx);
        }
        if let Some(tx) = reader.as_ref() {
            let _ = tx.send(look);
        }
    }

    /// An eight-facing animal's art, read on first use.
    fn beast(&self, n: u8) -> Option<&BeastArt> {
        let cell = self.beasts.get(n as usize)?;
        cell.get_or_init(|| read_beast(&self.dir, n)).as_ref()
    }

    /// A side-on animal's art, read on first use.
    fn side(&self, n: u8) -> Option<&SideArt> {
        let cell = self.sides.get(n as usize)?;
        cell.get_or_init(|| read_side(&self.dir, n)).as_ref()
    }

    /// An egg design's frame: 0 whole, 1-4 cracking, 5 the cap, 6 the open bottom. Half the
    /// designs crack in the sheet's second pattern (columns 7-12).
    pub(crate) fn egg(&self, look: u8, frame: usize) -> Option<&Sprite> {
        let frame = frame.min(6);
        let col = if look % 2 == 1 && frame > 0 { frame + 6 } else { frame };
        self.eggs.get(look as usize).and_then(|e| e.get(col))
    }
}

/// The design an egg is drawn with: its rarity's picture for its family, the same as its item
/// in the pack (Austin 2026-12-18: the picture hints at what it hatches and never changes).
fn egg_look(e: Egg) -> u8 {
    pet::family_look(e.rarity, e.family())
}

/// The skin index of the Pet Sitter, for warming the atlas.
pub fn sitter_skin(content: &Content) -> Option<usize> {
    content.skins.iter().position(|s| s.id == SITTER_SKIN)
}

// ---- State -------------------------------------------------------------------------------------

/// A pet drawn following its owner, in tiles.
pub struct Follower {
    x: f32,
    y: f32,
    /// Its speed last frame, tiles a second, and which way it last faced on screen.
    speed: f32,
    left: bool,
    /// The way it last moved, in tiles (world axes), for eight-way facing.
    dir: (f32, f32),
    still_since: f64,
    /// When it last attacked, and toward where.
    attack_at: f64,
    attack_to: (f32, f32),
    species: u8,
    rarity: u8,
    seen: f64,
}

#[derive(Default)]
pub struct Pets {
    pub book: Book,
    /// Seconds the incubating egg still needed when the book arrived, and when that was.
    hatch_secs: u16,
    book_at: f64,
    have_book: bool,
    /// Pets near you: owner id -> (species, rarity, level).
    near: HashMap<u16, (u8, u8, u8)>,
    followers: HashMap<u16, Follower>,
    pub open: bool,
    selected: usize,
    /// A line for the window: what just happened.
    note: Option<(String, u32, f64)>,
    /// The last egg to hatch, what came out, and when: the opening plays in the incubator.
    hatched: Option<(Egg, pet::Pet, f64)>,
    /// The egg picked in the basket: Incubate or Take out acts on it.
    egg_sel: Option<usize>,
}

impl Pets {
    /// A pet message. Returns what to announce over your head: (text, colour).
    pub fn on_message(&mut self, b: &[u8], now: f64) -> Vec<(String, u32)> {
        let mut say = Vec::new();
        match b.first() {
            Some(&S_PETBOOK) => {
                let Some((book, secs)) = Book::decode(b) else { return say };
                if self.have_book {
                    if book.eggs.len() > self.book.eggs.len() {
                        let e = book.eggs[book.eggs.len() - 1];
                        say.push((format!("{} egg!", pet::RARITY_NAMES[e.rarity as usize % pet::RARITIES]), pet::RARITY_COLOR[e.rarity as usize % pet::RARITIES]));
                    }
                    if book.pets.len() > self.book.pets.len() && book.incubating.is_none() && self.book.incubating.is_some() {
                        let p = book.pets[book.pets.len() - 1];
                        if let Some(e) = self.book.incubating {
                            self.hatched = Some((e, p, now));
                        }
                        let text = format!("Hatched: {} {}!", pet::RARITY_NAMES[p.rarity as usize % pet::RARITIES], p.name());
                        self.note = Some((text.clone(), pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES], now));
                        self.selected = book.pets.len() - 1;
                        say.push((text, pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES]));
                    }
                }
                self.book = book;
                (self.hatch_secs, self.book_at, self.have_book) = (secs, now, true);
                self.selected = self.selected.min(self.book.pets.len().saturating_sub(1));
            }
            Some(&S_PETS) if b.len() >= 2 => {
                self.near = b[2..].chunks_exact(PET_BYTES).take(b[1] as usize).map(|r| (u16::from_le_bytes([r[0], r[1]]), (r[2], r[3] >> 4, r[3] & 15))).collect();
            }
            _ => {}
        }
        say
    }

    /// Seconds until the egg in the incubator hatches, counting down between messages.
    pub fn hatch_left(&self, now: f64) -> f32 {
        (self.hatch_secs as f64 - (now - self.book_at)).max(0.0) as f32
    }

    /// A volley arrived: if a pet made it, the nearest pet to where it started springs.
    pub fn on_volley(&mut self, x: f32, y: f32, flags: u8, aim: u16, now: f64) {
        if flags & VF_PET == 0 || flags & VF_HEAL != 0 {
            return;
        }
        let a = aim as f32 / 65536.0 * std::f32::consts::TAU;
        if let Some(f) = self.followers.values_mut().filter(|f| (f.x - x).hypot(f.y - y) < 4.0).min_by(|a, b| (a.x - x).hypot(a.y - y).total_cmp(&(b.x - x).hypot(b.y - y))) {
            f.attack_at = now;
            f.attack_to = (x + a.cos() * 1.2, y + a.sin() * 1.2);
        }
    }

    /// Once a frame: every pet eases after its owner.
    pub fn frame(&mut self, g: &Game, now: f64, alpha: f64, dt: f32) {
        let past = g.past_tick(now);
        let mut owners: Vec<(u16, (f32, f32), u16, (u8, u8))> = Vec::new();
        if let (Some(p), true) = (self.book.active_pet(), g.alive() && g.have_state) {
            owners.push((g.id, g.me_at(alpha), g.heading, (p.species, p.rarity)));
        }
        for (&id, &(species, rarity, _)) in &self.near {
            if id == g.id {
                continue;
            }
            if let Some(e) = g.ents.get(&id) {
                owners.push((id, e.at(past), e.heading, (species, rarity)));
            }
        }
        for &(id, (ox, oy), heading, (species, rarity)) in &owners {
            // Behind and a little to the side of where the owner is heading.
            let h = heading as f32 / 65536.0 * std::f32::consts::TAU;
            let side = if id % 2 == 0 { 1.0 } else { -1.0 };
            let (tx, ty) = (ox - h.cos() * 0.9 - h.sin() * 0.6 * side, oy - h.sin() * 0.9 + h.cos() * 0.6 * side);
            let f = self.followers.entry(id).or_insert(Follower { x: tx, y: ty, speed: 0.0, left: false, dir: (0.0, 1.0), still_since: now, attack_at: -10.0, attack_to: (tx, ty), species, rarity, seen: now });
            (f.species, f.rarity, f.seen) = (species, rarity, now);
            let (dx, dy) = (tx - f.x, ty - f.y);
            let d = dx.hypot(dy);
            if d > 10.0 {
                (f.x, f.y) = (tx, ty);
            }
            // Ease in, never faster than a sprint; stand still when close enough.
            let step = if d < 0.35 { 0.0 } else { (d * 4.0).min(12.0) * dt };
            let (mx, my) = if d > 0.0 { (dx / d * step.min(d), dy / d * step.min(d)) } else { (0.0, 0.0) };
            f.x += mx;
            f.y += my;
            f.speed = if dt > 0.0 { step / dt } else { 0.0 };
            if f.speed < 0.3 {
                if now - f.still_since > 1000.0 {
                    f.still_since = now;
                }
            } else {
                f.still_since = now + 1000.0;
            }
            if f.speed >= 0.3 {
                // Which way it faces is decided on screen, where left and right mean something.
                f.left = mx < 0.0;
                f.dir = (mx, my);
            }
        }
        self.followers.retain(|id, f| now - f.seen < 0.5 && owners.iter().any(|o| o.0 == *id));
    }

    /// Where every pet stands, for the world's back-to-front drawing.
    pub fn followers(&self) -> impl Iterator<Item = (u16, f32, f32)> + '_ {
        self.followers.iter().map(|(&id, f)| (id, f.x, f.y))
    }
}

// ---- Drawing in the world ----------------------------------------------------------------------

/// Pixels of cat art to a tile.
const CAT_PX: f32 = 27.0;

/// How many tiles across an animal `size` pixels across in its art is drawn: bigger animals
/// are bigger pets, but only a little, so a mammoth still trots at your heels.
fn drawn_tiles(size: f32) -> f32 {
    (0.55 + 0.012 * size).min(1.5)
}

/// Which of a dinosaur's eight facing rows shows a screen direction (x right, y down):
/// 0 east, then clockwise.
fn dino_row(dx: f32, dy: f32) -> usize {
    let a = dy.atan2(dx);
    ((a / std::f32::consts::FRAC_PI_4).round() as i32).rem_euclid(8) as usize
}

/// Draw one owner's pet, its feet at (sx, sy).
pub fn draw_pet(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, owner: u16, sx: i32, sy: i32, alpha: u32) {
    let look = Look { alpha, edge: alpha, ..Look::PLAIN };
    let Some(f) = g.pets.followers.get(&owner) else { return };
    let pa = &art.pets;
    let since = (now - f.attack_at) as f32;
    // A pounce: out to the enemy and back in a quarter second.
    let (mut sx, mut sy) = (sx as f32, sy as f32);
    if since < 0.3 {
        let k = (since / 0.3 * std::f32::consts::PI).sin();
        let (ax, ay) = v.at(f.attack_to.0, f.attack_to.1);
        sx += (ax - sx) * k * 0.6;
        sy += (ay - sy) * k * 0.6 - k * 0.3 * v.tile;
    }
    let ring = pet::RARITY_COLOR[f.rarity as usize % pet::RARITIES];
    c.disc(sx, sy, 0.28 * v.tile, 0x000000, 60 * alpha / 256);
    // No rarity ring under the pet (Austin): just the pet and its shadow.
    if !pa.loaded {
        c.disc(sx, sy - 0.3 * v.tile, 0.25 * v.tile, ring, alpha);
        return;
    }
    let screen_left = {
        // The follower's facing in world terms, turned by the camera.
        let (a, b) = (v.at(f.x, f.y), v.at(f.x + if f.left { -1.0 } else { 1.0 }, f.y));
        b.0 < a.0
    };
    match pet::species(f.species).look {
        PetLook::Cat(n) => {
            let cat = &pa.cats[(n as usize).saturating_sub(1) % pa.cats.len()];
            let (clip, fps) = if since < 0.3 {
                (&cat.run, 16.0)
            } else if f.speed > 4.0 {
                (&cat.run, 14.0)
            } else if f.speed >= 0.3 {
                (&cat.walk, 10.0)
            } else if since < 1.2 {
                (&cat.meow, 8.0)
            } else if now - f.still_since > 4.0 {
                (&cat.sit, 1.0)
            } else {
                (&cat.idle, 8.0)
            };
            if clip.is_empty() {
                return;
            }
            let frame = ((now + owner as f64 * 0.31) * fps) as usize % clip.len();
            let s = &clip[frame][screen_left as usize];
            c.blit_scaled(s, sx as i32, sy as i32 + (0.05 * v.tile) as i32, v.tile / CAT_PX, &look);
        }
        PetLook::Beast(n) => {
            let Some(d) = pa.beast(n) else { return };
            let (clip, fps) = if since < 0.45 {
                (&d.attack, 18.0)
            } else if f.speed > 4.0 {
                (&d.run, 14.0)
            } else if f.speed >= 0.3 {
                (&d.walk, 10.0)
            } else {
                (&d.idle, 7.0)
            };
            // Facing: toward its prey while it strikes, else the way it last moved, as seen
            // through the camera.
            let (a, b) = if since < 0.45 { (v.at(f.x, f.y), v.at(f.attack_to.0, f.attack_to.1)) } else { (v.at(f.x, f.y), v.at(f.x + f.dir.0, f.y + f.dir.1)) };
            let row = dino_row(b.0 - a.0, b.1 - a.1);
            let frame = if since < 0.45 { ((since * fps as f32) as usize).min(7) } else { ((now + owner as f64 * 0.31) * fps) as usize % 8 };
            if let Some(s) = clip.get(row).and_then(|r| r.get(frame)) {
                c.blit_scaled(s, sx as i32, sy as i32 + (0.05 * v.tile) as i32, drawn_tiles(d.size) * v.tile / d.size, &look);
            }
        }
        PetLook::Side(n) => {
            let Some(a) = pa.side(n) else { return };
            let (clip, fps) = if since < 0.3 || f.speed >= 0.3 {
                (&a.run, 12.0)
            } else if now - f.still_since > 6.0 && !a.sleep.is_empty() {
                (&a.sleep, 3.0)
            } else {
                (&a.idle, 8.0)
            };
            if clip.is_empty() {
                return;
            }
            let frame = ((now + owner as f64 * 0.31) * fps) as usize % clip.len();
            c.blit_scaled(&clip[frame][screen_left as usize], sx as i32, sy as i32 + (0.05 * v.tile) as i32, drawn_tiles(a.size) * v.tile / a.size, &look);
        }
        PetLook::Retired => {}
    }
    let _ = g;
}


/// The incubator beside her: a straw nest in a crate under a warm lamp. Your own egg sits in
/// it while it hatches, cracking more as the time runs down.
pub fn draw_incubator(c: &mut Canvas, art: &Art, g: &Game, v: &View, now: f64, sx: i32, sy: i32) {
    let pa = &art.pets;
    if !pa.loaded {
        return;
    }
    let k = v.tile / 22.0;
    let (sx, sy) = (sx as f32, sy as f32);
    let px = |n: f32| (n * k) as i32;
    c.disc(sx, sy, 0.6 * v.tile, 0x000000, 70);
    c.blit_scaled(&pa.incubator[0], sx as i32, sy as i32, k, &Look::PLAIN);
    c.blit_scaled(&pa.incubator[1], sx as i32, sy as i32 - px(4.0), k, &Look::PLAIN);
    let egg = g.pets.book.incubating;
    let opening = g.pets.hatched.filter(|h| egg.is_none() && now - h.2 < HATCH_ANIM);
    if let Some(e) = egg {
        let progress = 1.0 - g.pets.hatch_left(now) / pet::HATCH_SECS as f32;
        egg_waiting(c, art, e, progress, now, sx as i32, sy as i32 - px(11.0), k);
    } else if let Some((e, p, at)) = opening {
        egg_opening(c, art, e, &p, (now - at) as f32, sx as i32, sy as i32 - px(11.0), k);
    }
    c.blit_scaled(&pa.incubator[2], sx as i32, sy as i32 - px(4.0), k, &Look::PLAIN);
    if let Some((_, p, at)) = opening {
        hatchling(c, art, &p, (now - at) as f32, now, sx as i32, sy as i32 - px(11.0), k);
    }
    let t = match egg {
        Some(_) if g.pets.hatch_left(now) > 0.0 => format!("Incubator  {}s", g.pets.hatch_left(now).ceil() as i32),
        Some(_) => "Hatching...".into(),
        None => "Incubator".into(),
    };
    art.tag(c, sx as i32, sy as i32 - px(34.0), &t, 0xFFFFFF);
}

/// How long an egg takes to open once it hatches, in seconds.
const HATCH_ANIM: f64 = 2.6;

/// An egg waiting in the incubator, `progress` 0..1: whole for the first half, then cracking
/// more and rocking harder as the time runs down. Its bottom at `foot`, `k` pixels a pixel.
fn egg_waiting(c: &mut Canvas, art: &Art, e: Egg, progress: f32, now: f64, cx: i32, foot: i32, k: f32) {
    let frame = if progress < 0.5 { 0 } else { (1 + ((progress - 0.5) / 0.5 * 4.0) as usize).min(4) };
    let rock = if progress > 0.6 { ((now * 9.0).sin() as f32 * progress * 2.0 * k / 2.0) as i32 } else { 0 };
    if let Some(s) = art.pets.egg(egg_look(e), frame) {
        c.blit_scaled(s, cx + rock, foot, k, &Look::PLAIN);
    }
}

/// The new pet springing up out of its egg, `t` seconds after it hatched (drawn over the nest,
/// after `egg_opening`): it pops up to full size a little above the nest, then settles.
fn hatchling(c: &mut Canvas, art: &Art, p: &pet::Pet, t: f32, now: f64, cx: i32, foot: i32, k: f32) {
    let u = t - 0.35;
    if u < 0.0 {
        return;
    }
    let grow = (u / 0.3).min(1.0);
    let hop = (u / 0.5 * std::f32::consts::PI).sin().max(0.0) * 8.0 * k;
    portrait(c, art, p, cx, foot - (3.0 * k) as i32 - hop as i32, 0.7 * k * grow.max(0.05), now);
}

/// An egg opening, `t` seconds after it hatched: it shakes, the cap pops off and tumbles away,
/// and the bottom half fades once the pet is out (`hatchling`).
fn egg_opening(c: &mut Canvas, art: &Art, e: Egg, p: &pet::Pet, t: f32, cx: i32, foot: i32, k: f32) {
    let pa = &art.pets;
    if t < 0.35 {
        let shake = ((t * 60.0).sin() * 1.5 * k) as i32;
        if let Some(s) = pa.egg(egg_look(e), 4) {
            c.blit_scaled(s, cx + shake, foot, k, &Look::PLAIN);
        }
        return;
    }
    let u = t - 0.35;
    // The bottom shell stays a moment, then fades.
    let fade = (1.0 - (t - 1.6).max(0.0) / 1.0).clamp(0.0, 1.0);
    if let Some(s) = pa.egg(egg_look(e), 6) {
        c.blit_scaled(s, cx, foot, k, &Look { alpha: (fade * 256.0) as u32, edge: (fade * 256.0) as u32, ..Look::PLAIN });
    }
    // The cap flies up and to the side, turning over, and fades as it goes.
    if u < 0.9 {
        let a = 1.0 - u / 0.9;
        let (dx, dy) = (u * 22.0 * k, -(u * 40.0 - u * u * 38.0) * k);
        if let Some(s) = pa.egg(egg_look(e), 5) {
            c.blit_scaled(s, cx + dx as i32, foot + dy as i32 - (5.0 * k) as i32, k, &Look { alpha: (a * 256.0) as u32, edge: (a * 256.0) as u32, ..Look::PLAIN });
        }
    }
    // A burst of the rarity's colour as it opens.
    if u < 0.4 {
        let r = u / 0.4;
        c.ring(cx as f32, foot as f32 - 6.0 * k, (4.0 + 14.0 * r) * k, 2.0, pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES], ((1.0 - r) * 220.0) as u32);
    }
}

// ---- The Pets window ---------------------------------------------------------------------------

fn inside(ev: &Events, x: i32, y: i32, w: i32, h: i32) -> bool {
    ev.mouse.0 >= x && ev.mouse.0 < x + w && ev.mouse.1 >= y && ev.mouse.1 < y + h
}

/// Draw `s` at scale `k` with the middle of its pixels on (cx, cy).
fn blit_centred(c: &mut Canvas, s: &lw_draw::gfx::Sprite, cx: i32, cy: i32, k: f32, look: &Look) {
    let (dx, dy) = s.drawn_mid();
    c.blit_scaled(s, cx - (dx * k).round() as i32, cy - (dy * k).round() as i32, k, look);
}

/// Every frame: start reading the art of every pet kind this player owns or has near, on the
/// side, before it is drawn (PERF-002). Each kind is sent once; this is a few map reads.
pub fn warm(art: &Art, g: &Game) {
    for p in &g.pets.book.pets {
        art.pets.want(p.species);
    }
    for &(species, _, _) in g.pets.near.values() {
        art.pets.want(species);
    }
}

/// A species' picture centred at (`mid`, `mid`), for the item catalogue (`catalogue.rs`).
pub fn catalogue_portrait(c: &mut Canvas, art: &Art, species: u8, mid: i32) {
    let p = pet::Pet { species, rarity: pet::species(species).rarity, level: 1, skills: Default::default() };
    portrait_centred(c, art, &p, mid, mid, 2.6, 0.0);
}

/// A pet's picture centred in a window box: `centre` is the box's middle.
fn portrait_centred(c: &mut Canvas, art: &Art, p: &pet::Pet, cx: i32, cy: i32, scale: f32, now: f64) {
    let pa = &art.pets;
    if !pa.loaded {
        c.disc(cx as f32, cy as f32, 10.0, pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES], 256);
        return;
    }
    match pet::species(p.species).look {
        PetLook::Cat(n) => {
            let cat = &pa.cats[(n as usize).saturating_sub(1) % pa.cats.len()];
            let frame = (now * 8.0) as usize % cat.idle.len().max(1);
            if let Some(s) = cat.idle.get(frame) {
                blit_centred(c, &s[0], cx, cy, scale, &Look::PLAIN);
            }
        }
        PetLook::Side(n) => {
            if let Some(a) = pa.side(n) {
                if let Some(s) = a.idle.get((now * 8.0) as usize % a.idle.len().max(1)) {
                    blit_centred(c, &s[0], cx, cy, (28.0 * scale / a.size).clamp(0.4, 3.0), &Look::PLAIN);
                }
            }
        }
        PetLook::Beast(n) => {
            if let Some(d) = pa.beast(n) {
                let fit = (30.0 * scale / d.size).clamp(0.4, 3.0);
                if let Some(s) = d.idle.get(1).and_then(|r| r.get((now * 7.0) as usize % 8)) {
                    blit_centred(c, s, cx, cy, fit, &Look::PLAIN);
                }
            }
        }
        PetLook::Retired => {}
    }
}

/// A pet's picture standing in a box, for the window.
fn portrait(c: &mut Canvas, art: &Art, p: &pet::Pet, cx: i32, foot: i32, scale: f32, now: f64) {
    let pa = &art.pets;
    if !pa.loaded {
        c.disc(cx as f32, foot as f32 - 10.0, 10.0, pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES], 256);
        return;
    }
    match pet::species(p.species).look {
        PetLook::Cat(n) => {
            let cat = &pa.cats[(n as usize).saturating_sub(1) % pa.cats.len()];
            let frame = (now * 8.0) as usize % cat.idle.len().max(1);
            if let Some(s) = cat.idle.get(frame) {
                c.blit_scaled(&s[0], cx, foot, scale, &Look::PLAIN);
            }
        }
        PetLook::Side(n) => {
            if let Some(a) = pa.side(n) {
                if let Some(s) = a.idle.get((now * 8.0) as usize % a.idle.len().max(1)) {
                    c.blit_scaled(&s[0], cx, foot, (28.0 * scale / a.size).clamp(0.4, 3.0), &Look::PLAIN);
                }
            }
        }
        PetLook::Beast(n) => {
            // Three-quarter view, facing down and right, at about a cat's size in the box.
            if let Some(d) = pa.beast(n) {
                let fit = (30.0 * scale / d.size).clamp(0.4, 3.0);
                if let Some(s) = d.idle.get(1).and_then(|r| r.get((now * 7.0) as usize % 8)) {
                    c.blit_scaled(s, cx, foot + 4, fit, &Look::PLAIN);
                }
            }
        }
        PetLook::Retired => {}
    }
}

/// An egg centred on (cx, cy).
fn egg_centred(c: &mut Canvas, art: &Art, e: Egg, cx: i32, cy: i32, scale: f32) {
    match art.pets.egg(egg_look(e), 0) {
        Some(s) => blit_centred(c, s, cx, cy, scale, &Look::PLAIN),
        None => c.disc(cx as f32, cy as f32, 7.0 * scale, pet::RARITY_COLOR[e.rarity as usize % pet::RARITIES], 256),
    }
}

fn egg_icon(c: &mut Canvas, art: &Art, e: Egg, cx: i32, foot: i32, scale: f32, frame: usize) {
    if let Some(s) = art.pets.egg(egg_look(e), frame) {
        c.blit_scaled(s, cx, foot, scale, &Look::PLAIN);
    } else {
        c.disc(cx as f32, foot as f32 - 8.0 * scale, 7.0 * scale, pet::RARITY_COLOR[e.rarity as usize % pet::RARITIES], 256);
    }
}

/// The Pets window, over the world. Returns a request to send (`ACT_PET`, op, arg), and
/// whether the mouse is over it (so a click here does not also attack).
pub fn window(c: &mut Canvas, art: &Art, g: &mut Game, ev: &Events, view_w: i32, now: f64) -> (Option<(u8, u8)>, bool) {
    // Like every station's window, it closes when you walk away.
    if !g.at_sitter() {
        g.pets.open = false;
    }
    if !g.pets.open {
        return (None, false);
    }
    let (small, body) = (&art.small, &art.body);
    let (at_sitter, gold, level) = (g.at_sitter(), g.me.gold as i64, g.me.level as u16);
    let pack_room = g.pack.iter().any(|&p| p == 0);
    let st = &mut g.pets;
    // As tall as its content: pets, incubator and eggs, the egg shop, a line for notes.
    let (x, y, w, h) = crate::ui::window_at(view_w, c.h as i32, 680, 566);
    let hover = inside(ev, x, y, w, h);
    let closed = crate::ui::window(c, art, ev, x, y, w, h, "Pets", crate::ui::PETS);
    crate::ui::title_note(c, art, x, y, w, &format!("{} gold", lw_shared::item::short_gold(gold as i64)), RESIN);
    let mut act = None;
    if closed {
        st.open = false;
    }

    // Your pets: thirty places, six by five.
    let (gx, gy, cell, cols) = (x + crate::ui::PAD, y + 46, 48, 6);
    crate::ui::section_head(c, small, gx, gy, cols * (cell + 4) - 4, "Your pets", &format!("{}/{}", st.book.pets.len(), pet::MAX_PETS));
    for i in 0..pet::MAX_PETS {
        let (cx, cy) = (gx + (i as i32 % cols) * (cell + 4), gy + 20 + (i as i32 / cols) * (cell + 4));
        let p = st.book.pets.get(i);
        let chosen = p.is_some() && st.selected == i;
        let hot = p.is_some() && inside(ev, cx, cy, cell, cell);
        c.fill(cx, cy, cell, cell, if chosen { 0x10202E } else { PANEL_2 });
        let edge = p.map_or(LINE, |p| pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES]);
        c.outline(cx, cy, cell, cell, if chosen || hot { edge } else { LINE });
        if let Some(p) = p {
            // Still on its first idle frame unless hovered or chosen (Austin 2026-12-18: thirty
            // pets all moving at once is busy and wasted drawing).
            portrait_centred(c, art, p, cx + cell / 2, cy + cell / 2, 1.05, if hot || chosen { now } else { 0.0 });
            c.label(small, cx + 3, cy + 1, &p.level.to_string(), SOFT);
            if st.book.active == Some(i as u8) {
                c.fill(cx + cell - 10, cy + 3, 7, 7, HAZE);
            }
            if hot && ev.click {
                st.selected = i;
            }
        }
    }

    // The chosen pet.
    // Beside the pets and the incubator, as tall as both.
    let (dx, dy, dw, dh) = (gx + cols * (cell + 4) + 8, y + 46, w - (cols * (cell + 4) + 8) - 28, 20 + 5 * (cell + 4) - 4);
    crate::skin::slot(c, dx, dy, dw, dh, false);
    if let Some(&p) = st.book.pets.get(st.selected) {
        let rc = pet::RARITY_COLOR[p.rarity as usize % pet::RARITIES];
        c.text(body, dx + 10, dy + 8, p.name(), rc);
        let sub = format!("{}  Level {}/{}", pet::RARITY_NAMES[p.rarity as usize % pet::RARITIES], p.level, pet::MAX_LEVEL);
        c.text(small, dx + 10, dy + 32, &sub, SOFT);
        let i = st.selected as u8;
        let (bw, by) = ((dw - 30) / 2, dy + dh - 64);
        // The abilities scroll inside the panel (wheel, with a bar) so they never run under
        // the buttons (Austin, 2026-12-13).
        let lines: Vec<(String, u32)> = p
            .skills
            .iter()
            .filter(|s| s.kind != pet::NO_ABILITY)
            .flat_map(|s| {
                let def = pet::ability(s.kind);
                [(format!("{}  ({}% roll)", def.name, s.quality), def.color), (pet::describe(s, p.rarity, p.level, level), SOFT)]
            })
            .collect();
        let ty = dy + 54;
        crate::textbox::draw(c, small, 0x9E75, dx + 10, ty, dw - 16, by - 6 - ty, small.line, &lines);
        let following = st.book.active == Some(i);
        if button(c, small, ev, dx + 10, by, bw, 24, if following { "Send home" } else { "Follow me" }, true) {
            act = Some((PET_ACTIVE, if following { 255 } else { i }));
        }
        let up = pet::upgrade_price(p.rarity, p.level);
        let up_label = if p.level >= pet::MAX_LEVEL { "Max level".to_string() } else { format!("Level up  {}", lw_shared::item::short_gold(up as i64)) };
        let why = if p.level >= pet::MAX_LEVEL { Some("Already at the top level") } else if !at_sitter { Some(AT_INCUBATOR) } else if gold < up { Some("Not enough gold") } else { None };
        if crate::ui::button_why(c, small, ev, dx + 20 + bw, by, bw, 24, &up_label, why) {
            act = Some((PET_UPGRADE, i));
        }
        let rr = pet::reroll_price(p.rarity);
        let why = if !at_sitter { Some(AT_INCUBATOR) } else if gold < rr { Some("Not enough gold") } else { None };
        if crate::ui::button_why(c, small, ev, dx + 10, by + 30, bw, 24, &format!("Reroll  {}", lw_shared::item::short_gold(rr as i64)), why) {
            act = Some((PET_REROLL, i));
        }
        if crate::ui::button_why(c, small, ev, dx + 20 + bw, by + 30, bw, 24, "Release", (!at_sitter).then_some(AT_INCUBATOR)) {
            act = Some((PET_RELEASE, i));
        }
    } else {
        // Empty state: centred, short.
        // Empty state (UI-007): a faded egg over the words, so the pane reads as "a pet goes
        // here" rather than an empty box.
        let a = "No pets yet";
        let (cx, cy) = (dx + dw / 2, dy + dh / 2 - 24);
        if let Some(s) = art.pets.egg(egg_look(Egg::of(0, pet::FAMILY_ANY)), 0) {
            blit_centred(c, s, cx, cy, 4.0, &Look { alpha: 70, ..Look::PLAIN });
        }
        c.text(body, dx + (dw - body.width(a)) / 2, cy + 34, a, MUTE);
        let _ = small;
    }

    // The incubator and your eggs.
    let iy = y + 46 + 20 + 5 * (cell + 4) + 10;
    crate::ui::section_head(c, small, gx, iy, 110, "Incubator", "");
    crate::skin::slot(c, gx, iy + 20, 110, 96, false);
    match st.book.incubating {
        Some(e) => {
            let left = st.hatch_left(now);
            let progress = 1.0 - left / pet::HATCH_SECS as f32;
            if art.pets.egg(egg_look(e), 0).is_some() {
                egg_waiting(c, art, e, progress, now, gx + 55, iy + 82, 3.0);
            } else {
                egg_icon(c, art, e, gx + 55, iy + 82, 3.0, 0);
            }
            let bar = (100.0 * progress.clamp(0.0, 1.0)) as i32;
            c.fill(gx + 5, iy + 100, 100, 6, 0x060B11);
            c.fill(gx + 5, iy + 100, bar, 6, RESIN);
            let t = if left > 0.0 { format!("{}s", left.ceil() as i32) } else { "Hatching".into() };
            c.text(small, gx + 55 - small.width(&t) / 2, iy + 24, &t, RESIN);
        }
        None => match st.hatched.filter(|h| now - h.2 < HATCH_ANIM) {
            Some((e, p, at)) => {
                egg_opening(c, art, e, &p, (now - at) as f32, gx + 55, iy + 82, 3.0);
                hatchling(c, art, &p, (now - at) as f32, now, gx + 55, iy + 82, 3.0);
            }
            None => {
                c.text(small, gx + 55 - small.width("Empty") / 2, iy + 58, "Empty", MUTE);
            }
        },
    }
    // Your eggs: ten by three beside the incubator. Click one to pick it, then put it in the
    // incubator or take it out to your pack (Austin 2026-12-18).
    let ex = gx + 124;
    let (ew, eh) = (48, 30);
    let egg_at = |i: usize| (ex + (i as i32 % 10) * (ew + 4), iy + 20 + (i as i32 / 10) * (eh + 3));
    if st.egg_sel.is_some_and(|i| i >= st.book.eggs.len()) {
        st.egg_sel = None;
    }
    let hovered = st.book.eggs.iter().enumerate().find(|(i, _)| inside(ev, egg_at(*i).0, egg_at(*i).1, ew, eh)).map(|(_, e)| *e);
    let shown = hovered.or_else(|| st.egg_sel.and_then(|i| st.book.eggs.get(i).copied()));
    let egg_title = match shown {
        Some(e) => format!("{} egg: {}", pet::RARITY_NAMES[e.rarity as usize % pet::RARITIES], pet::FAMILY_HATCHES[e.family() as usize].to_lowercase()),
        None => format!("Eggs  {}/{}", st.book.eggs.len(), pet::MAX_EGGS),
    };
    match shown {
        Some(e) => {
            c.text(small, ex, iy, &egg_title, pet::RARITY_COLOR[e.rarity as usize % pet::RARITIES]);
        }
        None => crate::ui::section_head(c, small, ex, iy, x + w - crate::ui::PAD - ex, "Eggs", &format!("{}/{}", st.book.eggs.len(), pet::MAX_EGGS)),
    }
    // The picked egg's two actions, on the title's line, right-aligned over the basket.
    if let Some(sel) = st.egg_sel {
        let (bw, bh, right) = (84, 20, ex + 10 * (ew + 4) - 4);
        let why_in = if !at_sitter { Some(AT_INCUBATOR) } else if st.book.incubating.is_some() { Some("The incubator is in use") } else { None };
        if crate::ui::button_why(c, small, ev, right - 2 * bw - 6, iy - 3, bw, bh, "Incubate", why_in) {
            act = Some((PET_INCUBATE, sel as u8));
            st.egg_sel = None;
        }
        let why_out = if !at_sitter { Some(AT_INCUBATOR) } else if !pack_room { Some("Your pack is full") } else { None };
        if crate::ui::button_why(c, small, ev, right - bw, iy - 3, bw, bh, "Take out", why_out) {
            act = Some((PET_TAKE_EGG, sel as u8));
            st.egg_sel = None;
        }
    }
    for i in 0..pet::MAX_EGGS {
        let (cx, cy) = egg_at(i);
        let e = st.book.eggs.get(i).copied();
        let picked = e.is_some() && st.egg_sel == Some(i);
        let hot = e.is_some() && inside(ev, cx, cy, ew, eh);
        c.fill(cx, cy, ew, eh, if picked { 0x10202E } else { PANEL_2 });
        c.outline(cx, cy, ew, eh, if hot || picked { ACCENT } else { e.map_or(LINE, |e| pet::RARITY_COLOR[e.rarity as usize % pet::RARITIES]) });
        if let Some(e) = e {
            egg_centred(c, art, e, cx + ew / 2, cy + eh / 2, 1.6);
            if hot && ev.click {
                st.egg_sel = if picked { None } else { Some(i) };
            }
        }
    }

    // The Pet Sitter's eggs for sale.
    let sy = iy + 20 + 3 * (eh + 3) + 10;
    crate::ui::section_head(c, small, gx, sy, w - 2 * crate::ui::PAD, "Buy an egg", "");
    let bw = (w - 2 * crate::ui::PAD - 4 * 8) / 5;
    // Only what this world's Pet Sitter sells (REV-011: rarer eggs are found, never bought).
    for r in (0..pet::RARITIES).filter(|&r| g.workshop.eggs.sells(r as u8)) {
        let price = pet::EGG_PRICE[r];
        let bx = gx + r as i32 * (bw + 8);
        let ok = at_sitter && gold >= price && st.book.eggs.len() < pet::MAX_EGGS;
        c.fill(bx, sy + 20, bw, 4, pet::RARITY_COLOR[r]);
        let why = if !at_sitter { Some(AT_INCUBATOR) } else if gold < price { Some("Not enough gold") } else if st.book.eggs.len() >= pet::MAX_EGGS { Some("Your egg basket is full") } else { None };
        if crate::ui::button_why(c, small, ev, bx, sy + 24, bw, 40, "", why.filter(|_| !ok)) {
            act = Some((PET_BUY, r as u8));
        }
        egg_icon(c, art, Egg::of(r as u8, pet::FAMILY_ANY), bx + 18, sy + 58, 2.0, 0);
        c.text(small, bx + 34, sy + 28, pet::RARITY_NAMES[r], if ok { pet::RARITY_COLOR[r] } else { MUTE });
        c.text(small, bx + 34, sy + 44, &lw_shared::item::short_gold(price as i64), if ok { RESIN } else { MUTE });
    }

    if let Some((text, color, at)) = &st.note {
        if now - at < 4.0 {
            c.label(body, x + (w - body.width(text)) / 2, y + h - 34, text, *color);
        }
    }
    (act, hover)
}

/// By the Pet Sitter with the window shut: the "Space   Pets" prompt, which a click opens too.
/// True when clicked.
pub fn prompt(c: &mut Canvas, art: &Art, g: &Game, ev: &Events, view_w: i32) -> bool {
    if g.pets.open || !g.at_sitter() {
        return false;
    }
    let p = "Space   Pets and eggs";
    crate::ui::space_prompt(c, art, ev, view_w, &p)
}

/// Headless (`--station pets`), once in the hideout: walk to the Pet Sitter and open the window.
pub fn visit(g: &mut Game) -> Option<u16> {
    if g.at_sitter() {
        g.pets.open = true;
        return None;
    }
    let at = pet::incubator(&g.map);
    let me = g.me_at(1.0);
    Some(crate::game::angle_of(at.y as f32 / ONE as f32 - me.1, at.x as f32 / ONE as f32 - me.0))
}

/// Where the Pet Sitter and the incubator stand, in tiles.
pub fn places(g: &Game) -> [(f32, f32); 2] {
    let to = |p: V2| (p.x as f32 / ONE as f32, p.y as f32 / ONE as f32);
    [to(pet::sitter(&g.map)), to(pet::incubator(&g.map))]
}
