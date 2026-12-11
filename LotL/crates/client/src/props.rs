//! Pixel-art props drawn in the world: loot bags, chests, portals, coin piles, and short
//! effects (warping out and in, drinking a potion). The art is in `content/sprites/props`,
//! made by `tools/make_props.py`; `index.json` there says each one's frames and anchor.
//!
//! Each prop is kept at a whole-number multiple of its own pixels (so the pixels stay square)
//! and resized to the exact zoom as it is drawn. A new multiple is built only when the zoom
//! crosses one, so zooming costs nothing.
//!
//! If a file is missing the prop is simply absent and the caller draws its old painted shape.

use lw_draw::gfx::{scale_nearest, Canvas, Look, Sprite};
use lw_shared::json::Json;
use std::path::Path;

/// One prop: its frames at native size, and the same as sprites at `scale` x.
pub struct Prop {
    frames: Vec<Vec<u8>>,
    w: usize,
    h: usize,
    anchor: (f32, f32),
    pub fps: f32,
    /// How tall it stands in the world, in tiles.
    tiles: f32,
    scale: usize,
    sprites: Vec<Sprite>,
    /// The topmost drawn pixel row over every frame.
    top: usize,
}

impl Prop {
    pub(crate) fn read(dir: &Path, index: &Json, name: &str, tiles: f32) -> Option<Prop> {
        let d = index.get(name)?;
        let file = d.get("file")?.str()?;
        let n = d.get("frames")?.num()? as usize;
        let img = lw_draw::png::decode(&lw_shared::pak::read(dir.join(file)).ok()?).ok()?;
        let w = img.w / n.max(1);
        if w == 0 {
            return None;
        }
        let frames = (0..n)
            .map(|f| {
                let mut out = Vec::with_capacity(w * img.h * 4);
                for y in 0..img.h {
                    let at = (y * img.w + f * w) * 4;
                    out.extend_from_slice(&img.rgba[at..at + w * 4]);
                }
                out
            })
            .collect();
        let a = d.get("anchor")?.items();
        let anchor = (a.first()?.num()? as f32, a.get(1)?.num()? as f32);
        let fps = d.get("fps").and_then(|f| f.num()).unwrap_or(0.0) as f32;
        let top = (0..img.h).find(|&y| (0..img.w).any(|x| img.rgba[(y * img.w + x) * 4 + 3] > 0)).unwrap_or(0);
        Some(Prop { frames, w, h: img.h, anchor, fps, tiles, scale: 0, sprites: Vec::new(), top })
    }

    /// How far its art reaches above its anchor, in tiles (for a name over it).
    pub fn rise(&self) -> f32 {
        (self.anchor.1 - self.top as f32).max(0.0) * self.tiles / self.h as f32
    }

    pub fn frames(&self) -> usize {
        self.frames.len()
    }

    /// Screen pixels per art pixel at this tile size.
    fn zoom(&self, tile_px: f32) -> f32 {
        tile_px * self.tiles / self.h as f32
    }

    pub(crate) fn rescale(&mut self, tile_px: i32) {
        let k = (self.zoom(tile_px as f32).ceil() as usize).clamp(1, 12);
        if k == self.scale {
            return;
        }
        self.scale = k;
        self.sprites = self
            .frames
            .iter()
            .map(|f| {
                let (px, w, h) = scale_nearest(f, self.w, self.h, k as f32);
                Sprite::from_rgba(&px, w, h, (self.anchor.0 * k as f32) as i32, (self.anchor.1 * k as f32) as i32)
            })
            .collect();
    }

    /// Draw frame `f` with its anchor at (x, y), sized for `tile` pixels a tile, times `grow`.
    pub fn draw(&self, c: &mut Canvas, f: usize, x: i32, y: i32, tile: f32, grow: f32, look: &Look) {
        if let Some(s) = self.sprites.get(f.min(self.sprites.len().saturating_sub(1))) {
            c.blit_scaled(s, x, y, self.zoom(tile) * grow / self.scale as f32, look);
        }
    }

    /// The frame showing at `t` seconds, looping.
    pub fn frame_at(&self, t: f64) -> usize {
        ((t * self.fps as f64).max(0.0) as usize) % self.frames.len().max(1)
    }
}

/// A colour as a `Look` tint, so white art takes that colour.
pub fn tint(color: u32, alpha: u32) -> Look {
    Look { tint: [(color >> 16 & 255) * 257 >> 8, (color >> 8 & 255) * 257 >> 8, (color & 255) * 257 >> 8], alpha, white: 0, edge: alpha, ..Look::PLAIN }
}

/// Bag colours, best item inside first: what `bag_kind` returns indexes the bag sheet.
pub const BAG_BROWN: usize = 0;
pub const BAG_PINK: usize = 1;
pub const BAG_PURPLE: usize = 2;
pub const BAG_CYAN: usize = 3;
pub const BAG_BLUE: usize = 4;
pub const BAG_WHITE: usize = 5;
pub const BAG_GOLD: usize = 6;

/// Which portal art: Austin's green and purple sheets, or the white one in a dungeon's colour.
#[derive(Clone, Copy)]
pub enum Portal {
    Realm,
    Hideout,
    Tint(u32),
}

pub struct Props {
    pub bags: Option<Prop>,
    pub chest: Option<Prop>,
    /// Portals: green (the realm), purple (the hideout), white (tinted per dungeon).
    pub portals: [Option<Prop>; 3],
    /// Austin's Pocket Dim stalls with their keepers: the Market's, then the Shop's.
    pub keepers: [Option<Prop>; 2],
    /// Austin's bunker entrance, the way into your hideout (in place of the cave portal).
    pub hideout: Option<Prop>,
    pub warp: Option<Prop>,
    pub sparkle: Option<Prop>,
    pub coins: Option<Prop>,
    /// The hideout's crafting stations (Austin's sheets, `tools/import_stations.py`): every
    /// "st-" entry of the index, by name without the prefix.
    pub stations: Vec<(String, Prop)>,
    /// Spell bursts from the effect packs, in the order of `BURSTS`.
    pub bursts: Vec<Option<Prop>>,
}

/// Spell bursts: prop name, height in tiles, seconds it plays.
pub const BURSTS: [(&str, f32, f32); 7] = [("holy-nova", 2.6, 0.55), ("heal", 1.9, 0.66), ("smite", 1.5, 0.5), ("holy-shield", 2.0, 0.6), ("dark-burst", 3.2, 0.56), ("heavens-fury", 4.0, 0.75), ("grenade-blast", 4.2, 1.15)];
pub const HOLY_NOVA: u8 = 0;
pub const HEAL: u8 = 1;
pub const SMITE: u8 = 2;
pub const HOLY_SHIELD: u8 = 3;
pub const DARK_BURST: u8 = 4;
pub const HEAVENS_FURY: u8 = 5;
/// A grenade going off: flash, fireball, smoke (the Frag Grenade, and bombs that throw shards).
pub const GRENADE_BLAST: u8 = 6;

/// The crafting stations' art pixels to a tile.
pub const STATION_PX: f32 = 19.0;

impl Props {
    /// A crafting station's strip by name ("forge2-work", "bench-dust", ...).
    pub fn station(&self, name: &str) -> Option<&Prop> {
        self.stations.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// `dir` is the content pack's `sprites` folder.
    pub fn load(dir: &Path) -> Props {
        let index = lw_shared::pak::read_to_string(dir.join("props").join("index.json")).ok().and_then(|t| Json::parse(&t).ok());
        let read = |name: &str, tiles: f32| index.as_ref().and_then(|i| Prop::read(dir, i, name, tiles));
        Props {
            bags: read("bags", 0.85),
            chest: read("chest", 1.0),
            portals: [read("portal-green", 3.2), read("cave-hideout", 3.4), read("portal-white", 3.2)],
            // Austin (2026-12-11): 10-15% smaller than first imported (3.8 tiles).
            keepers: [read("keeper-market", 3.3), read("keeper-shop", 3.3)],
            hideout: read("hideout-bunker", 3.3),
            stations: match index.as_ref() {
                Some(Json::Obj(entries)) => entries
                    .iter()
                    .filter_map(|(k, d)| {
                        let name = k.strip_prefix("st-")?;
                        // All at one scale: `STATION_PX` art pixels to a tile.
                        let h = d.get("h")?.num()? as f32;
                        Some((name.to_string(), Prop::read(dir, index.as_ref()?, k, h / STATION_PX)?))
                    })
                    .collect(),
                _ => Vec::new(),
            },
            warp: read("warp", 2.9),
            sparkle: read("sparkle", 2.0),
            coins: read("coins", 0.9),
            bursts: BURSTS.iter().map(|(name, tiles, _)| read(name, *tiles)).collect(),
        }
    }

    pub fn rescale(&mut self, tile_px: i32) {
        for p in [&mut self.bags, &mut self.chest, &mut self.warp, &mut self.sparkle, &mut self.coins, &mut self.hideout].into_iter().chain(self.keepers.iter_mut()).flatten() {
            p.rescale(tile_px);
        }
        for (_, p) in self.stations.iter_mut() {
            p.rescale(tile_px);
        }
        for p in self.bursts.iter_mut().chain(self.portals.iter_mut()).flatten() {
            p.rescale(tile_px);
        }
    }

    /// A standing portal at (x, y), its foot, turning in its loop. False if there is no art
    /// (the caller paints one).
    pub fn portal(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, kind: Portal, now: f64) -> bool {
        let (i, look, glow) = match kind {
            Portal::Realm => (0, Look::PLAIN, 0x4FE05A),
            Portal::Hideout => (1, Look::PLAIN, 0xB57CFF),
            Portal::Tint(color) => (2, tint(color, 256), color),
        };
        let Some(p) = &self.portals[i] else { return false };
        let (x, y) = (x.round() as i32, y.round() as i32);
        // A soft glow on the ground under it.
        let pulse = 0.85 + 0.15 * (now * 2.4).sin() as f32;
        c.disc(x as f32, y as f32, tile * 0.8 * pulse, glow, 40);
        p.draw(c, p.frame_at(now), x, y, tile, 1.0, &look);
        motes(c, x as f32, y as f32, tile, glow, now, false);
        true
    }

    /// A closed portal (a collapsed realm's): the portal still, grey and faint, with ash
    /// drifting down. No ground shadow. False without art.
    pub fn portal_closed(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, now: f64) -> bool {
        let Some(p) = &self.portals[0] else { return false };
        let (x, y) = (x.round() as i32, y.round() as i32);
        let breath = 0.5 + 0.5 * (now * 0.8).sin() as f32;
        let look = Look { tint: [120, 110, 130], white: 110, alpha: (95.0 + 30.0 * breath) as u32, ..Look::PLAIN };
        p.draw(c, 0, x, y, tile, 1.0, &look);
        motes(c, x as f32, y as f32, tile, 0x8A8A96, now, true);
        true
    }

    /// A warp beam at (x, y), the feet. `t` runs 0 to 1. Leaving plays it forwards (the beam
    /// lifts away); arriving plays it backwards (it comes down and settles).
    pub fn warp(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, t: f32, arriving: bool, color: u32) {
        if let Some(w) = &self.warp {
            let n = w.frames();
            let k = ((t.clamp(0.0, 0.999) * n as f32) as usize).min(n - 1);
            let f = if arriving { n - 1 - k } else { k };
            w.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &tint(color, 256));
        } else {
            // No art: a fading ring.
            c.ring(x, y, tile * (0.4 + t), 3.0, color, ((1.0 - t) * 230.0) as u32);
        }
    }

    /// Spell burst `which` (see `BURSTS`) at (x, y), `t` running 0 to 1. False without art.
    pub fn burst(&self, c: &mut Canvas, which: u8, x: f32, y: f32, tile: f32, t: f32) -> bool {
        let Some(Some(p)) = self.bursts.get(which as usize) else { return false };
        let n = p.frames();
        let f = ((t.clamp(0.0, 0.999) * n as f32) as usize).min(n - 1);
        p.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &Look::PLAIN);
        true
    }

    /// Sparkles rising round a character (a potion, a heal). `t` runs 0 to 1.
    pub fn sparkle(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, t: f32, color: u32) {
        if let Some(s) = &self.sparkle {
            let n = s.frames();
            let f = ((t.clamp(0.0, 0.999) * n as f32) as usize).min(n - 1);
            s.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &tint(color, 256));
        } else {
            c.ring(x, y - t * tile, tile * 0.5, 2.0, color, ((1.0 - t) * 230.0) as u32);
        }
    }
}

/// Motes round a portal at (x, y) (its foot): rising and swirling in `col` while it is open,
/// or sinking slowly like ash when `closed`.
fn motes(c: &mut Canvas, x: f32, y: f32, tile: f32, col: u32, now: f64, closed: bool) {
    const N: usize = 10;
    for k in 0..N {
        let speed = if closed { 0.18 } else { 0.55 };
        let t = ((now * speed + k as f64 * 0.618) % 1.0) as f32;
        let a = k as f32 * 2.399 + now as f32 * if closed { 0.3 } else { 1.6 };
        let r = tile * (0.55 - if closed { 0.0 } else { 0.25 * t });
        let rise = if closed { (1.0 - t) * 2.0 } else { 0.2 + t * 2.1 };
        let (mx, my) = (x + a.cos() * r, y - rise * tile + a.sin() * r * 0.35);
        let fade = if closed { (t * (1.0 - t) * 4.0 * 140.0) as u32 } else { ((1.0 - t) * 230.0) as u32 };
        let size = (tile * 0.05).max(1.5);
        c.disc(mx, my, size, col, fade);
        if !closed && k % 3 == 0 {
            c.disc(mx, my, size * 0.5, 0xFFFFFF, fade);
        }
    }
}
