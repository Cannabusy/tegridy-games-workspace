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
    /// Frames that are facings, not an animation (index "facings"): from facing right,
    /// clockwise on the screen. 0: an animation.
    pub facings: usize,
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
        let facings = d.get("facings").and_then(|f| f.num()).unwrap_or(0.0) as usize;
        Some(Prop { frames, w, h: img.h, anchor, fps, tiles, scale: 0, sprites: Vec::new(), top, facings })
    }

    /// How far its art reaches above its anchor, in tiles (for a name over it).
    pub fn rise(&self) -> f32 {
        (self.anchor.1 - self.top as f32).max(0.0) * self.tiles / self.h as f32
    }

    /// How wide it is drawn, in tiles.
    pub fn wide(&self) -> f32 {
        self.w as f32 * self.tiles / self.h as f32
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

    /// The frame facing screen angle `a` (radians, 0 right, clockwise as y grows down), for
    /// art whose frames are facings.
    pub fn facing_frame(&self, a: f32) -> usize {
        let n = self.facings.max(1);
        let step = std::f32::consts::TAU / n as f32;
        ((a.rem_euclid(std::f32::consts::TAU) / step).round() as usize) % n
    }
}

/// A colour as a `Look` tint, so white art takes that colour.
pub fn tint(color: u32, alpha: u32) -> Look {
    Look { tint: [(color >> 16 & 255) * 257 >> 8, (color >> 8 & 255) * 257 >> 8, (color & 255) * 257 >> 8], alpha, white: 0, edge: alpha, ..Look::PLAIN }
}

/// Bag colours index the bag sheet in the order of `lw_shared::item::BAG_NAMES` (see
/// `item::bag_color`, which the server also uses for how long a bag lasts).

/// Which portal art. The realm's gate is the Starlit rift and the way out of a dungeon the
/// Solar one; a dungeon's is its `portal` theme from world.json (verdant, tide, ember, arcane,
/// or one of the three Overgrown looks); the hideout is its cave mouth. Without the new art,
/// Austin's older sheets stand in (green, or white tinted in the dungeon's colour).
#[derive(Clone, Copy)]
pub enum Portal {
    Realm,
    Exit,
    Hideout,
    /// A dungeon's: its theme (`lw_shared::dungeon::PORTAL_THEMES`), colour, and for an
    /// Overgrown one its stage (0 overgrown, 1 torn, 2 torn and crackling).
    Dungeon { theme: u8, color: u32, stage: u8 },
}

/// The new portal art (`tools/import_portals.py`, "pt-" in the index): name, how tall its
/// frame stands in tiles, and the glow on the ground under it. Indexed by `Portal::gate`.
pub const GATES: [(&str, f32, u32); 9] = [
    // Half the size they first had (Austin: they were huge, and stood into walls).
    ("rift", 2.2, 0x8FD8FF),
    ("verdant", 1.5, 0x5FE07A),
    ("tide", 1.5, 0x4FD0F0),
    ("ember", 1.6, 0xFF7A2A),
    ("arcane", 1.65, 0xC070FF),
    ("exit", 2.2, 0xFFC24A),
    ("overgrown1", 1.75, 0x7FE05A),
    ("overgrown2", 1.75, 0x7FE05A),
    ("overgrown3", 1.75, 0x5FD8FF),
];

impl Portal {
    /// Which of `GATES` it is drawn with (none for the hideout).
    pub fn gate(self) -> Option<usize> {
        use lw_shared::dungeon::{PORTAL_ARCANE, PORTAL_OVERGROWN};
        match self {
            Portal::Realm => Some(0),
            Portal::Exit => Some(5),
            Portal::Hideout => None,
            Portal::Dungeon { theme: PORTAL_OVERGROWN, stage, .. } => Some(6 + stage.min(2) as usize),
            Portal::Dungeon { theme, .. } => Some(theme.min(PORTAL_ARCANE) as usize),
        }
    }
}

/// One portal's animations: opening (plays once), idle (loops), closing (plays once, ending
/// in nothing). The Overgrown ones have no opening; their closing is the "Destroyed" strip.
pub struct GateArt {
    pub open: Option<Prop>,
    pub idle: Option<Prop>,
    pub close: Option<Prop>,
}

pub struct Props {
    pub bags: Option<Prop>,
    pub chest: Option<Prop>,
    /// Austin's older portals: green (fallback for the realm), the hideout's cave, white
    /// (tinted per dungeon, fallback).
    pub portals: [Option<Prop>; 3],
    /// Austin's Pocket Dim stalls with their keepers: the Market's, then the Shop's.
    pub keepers: [Option<Prop>; 2],
    /// Austin's bunker entrance, the way into your hideout (in place of the cave portal).
    pub hideout: Option<Prop>,
    /// The themed portals, in the order of `GATES`.
    pub gates: Vec<GateArt>,
    pub warp: Option<Prop>,
    /// The teleport flash (a ring, a beam, sparks) from the portal pack.
    pub teleport: Option<Prop>,
    pub sparkle: Option<Prop>,
    pub coins: Option<Prop>,
    /// Ore veins and the coal seam standing in the realms, a frame per node kind
    /// (`tools/make_veins.py`).
    pub veins: Option<Prop>,
    /// A waystone's glowing crystal (`tools/import_vfx.py`, PVFX `ambient/crystal-glow`).
    pub waystone: Option<Prop>,
    /// The hideout's crafting stations (Austin's sheets, `tools/import_stations.py`): every
    /// "st-" entry of the index, by name without the prefix.
    pub stations: Vec<(String, Prop)>,
    /// The hideout's training dummies (`tools/import_dummies.py`): every "dm-" entry of the
    /// index, by name without the prefix, at `dummies::DUMMY_PX` art pixels to a tile.
    pub dummies: Vec<(String, Prop)>,
    /// Spell bursts from the effect packs, in the order of `BURSTS`.
    pub bursts: Vec<Option<Prop>>,
    /// Effect art for devices (`tools/import_vfx.py`): every "dv-" entry of the index, by
    /// device id, and whether it is stretched to the device's reach ("fit").
    pub devices: Vec<(String, Prop, bool)>,
    /// What a device leaves as it goes (index "gone"): device id and a burst (`BURSTS`).
    pub gone: Vec<(String, u8)>,
    /// Effects shown while a status lasts, in the order of `STATUS_FX`.
    pub status_fx: Vec<Option<Prop>>,
    /// A gun's flash, a frame per facing (`tools/import_vfx.py` MUZZLE).
    pub muzzle: Option<Prop>,
    /// Statuses seen on monsters and other players (protocol 122 marks), in the order of
    /// `MARK_FX` (= `lw_shared::status::SHOWN`).
    pub mark_fx: Vec<Option<Prop>>,
}

/// A loop per shown status, in `lw_shared::status::SHOWN` order: prop name, height in tiles,
/// how far above the feet it is drawn in tiles.
pub const MARK_FX: [(&str, f32, f32); 17] = [
    ("sf-slowed", 1.0, 0.0),
    ("sf-cursed", 1.1, 0.0),
    // Weak: amber chevrons over the head, apart from Cursed's sigil underfoot (REV-005).
    ("sf-weak", 0.6, 1.35),
    ("sf-exposed", 1.0, 0.0),
    ("sf-broken", 0.8, 0.0),
    ("sf-bleeding", 1.0, 0.0),
    ("sf-paralyzed", 1.1, 0.0),
    ("sf-poisoned", 1.2, 0.0),
    ("sf-stasis", 0.9, 0.0),
    ("sf-tslow", 0.9, 0.0),
    ("sf-locked", 1.0, 0.0),
    ("sf-power", 1.0, 0.0),
    ("sf-armor", 1.5, 0.0),
    ("sf-berserk", 1.3, 0.0),
    ("sf-regen", 1.3, 0.0),
    ("sf-haste", 0.8, 0.0),
    ("sf-inspired", 1.2, 0.0),
];

/// Effects looped on a character while a status lasts (`tools/import_vfx.py` STATUS_FX):
/// prop name, height in tiles.
pub const STATUS_FX: [(&str, f32); 8] = [("sf-stun", 0.45), ("sf-haste", 0.8), ("sf-ward", 1.9), ("sf-cloak", 1.7), ("sf-power", 1.0), ("sf-berserk", 1.3), ("sf-armor", 1.5), ("sf-regen", 1.3)];
pub const SF_STUN: usize = 0;
pub const SF_HASTE: usize = 1;
pub const SF_WARD: usize = 2;
pub const SF_POWER: usize = 4;
pub const SF_BERSERK: usize = 5;
pub const SF_ARMOR: usize = 6;
pub const SF_REGEN: usize = 7;

/// Spell bursts: prop name, height in tiles, seconds it plays.
/// From `FX_POOF` on: PVFX Foundry effects (`tools/import_vfx.py` BURST_FX, S58 part 3).
pub const BURSTS: [(&str, f32, f32); 38] = [
    ("holy-nova", 2.6, 0.55),
    ("heal", 1.9, 0.66),
    ("smite", 1.5, 0.5),
    ("holy-shield", 2.0, 0.6),
    ("dark-burst", 2.6, 0.56),
    ("heavens-fury", 3.2, 0.75),
    ("grenade-blast", 3.4, 1.15),
    ("fx-poof", 0.9, 0.91),
    ("fx-wreck", 1.4, 0.84),
    ("fx-dispel", 1.6, 1.02),
    ("fx-blink-out", 1.7, 1.14),
    ("fx-blink-in", 1.7, 1.14),
    ("fx-dash", 0.6, 0.78),
    ("fx-dash-in", 1.0, 0.54),
    ("fx-haste", 1.2, 1.02),
    ("fx-vanish", 1.4, 1.47),
    ("fx-power", 1.4, 0.98),
    ("fx-berserk", 1.5, 1.12),
    ("fx-shift", 1.5, 0.91),
    // Where a shot strikes (`fxpick::impact`), played quickly so a fight stays readable.
    ("fx-hit-spark", 0.8, 0.3),
    ("fx-hit-bullet", 0.7, 0.3),
    ("fx-hit-fire", 0.9, 0.36),
    ("fx-hit-ice", 0.9, 0.34),
    ("fx-hit-water", 0.9, 0.36),
    ("fx-hit-nature", 0.7, 0.4),
    ("fx-hit-lightning", 0.9, 0.3),
    ("fx-hit-holy", 0.9, 0.36),
    ("fx-hit-arcane", 0.9, 0.34),
    ("fx-hit-shadow", 0.9, 0.34),
    // A spell leaving its caster (`fxpick::cast`).
    ("fx-cast-fire", 1.3, 0.45),
    ("fx-cast-ice", 1.3, 0.45),
    ("fx-cast-water", 1.3, 0.45),
    ("fx-cast-nature", 1.3, 0.45),
    ("fx-cast-lightning", 1.3, 0.45),
    ("fx-cast-holy", 1.3, 0.45),
    ("fx-cast-arcane", 1.3, 0.45),
    ("fx-cast-shadow", 1.3, 0.45),
    ("fx-dust", 0.55, 0.6),
];
/// The first impact burst; impacts run to `FX_CAST_0` (drawn centred where they struck).
pub const FX_HIT_0: u8 = 19;
/// The first cast burst.
pub const FX_CAST_0: u8 = 29;
pub const HOLY_NOVA: u8 = 0;
pub const HEAL: u8 = 1;
pub const SMITE: u8 = 2;
pub const HOLY_SHIELD: u8 = 3;
pub const DARK_BURST: u8 = 4;
pub const HEAVENS_FURY: u8 = 5;
/// A grenade going off: flash, fireball, smoke (the Frag Grenade, and bombs that throw shards).
pub const GRENADE_BLAST: u8 = 6;
// 7-9 (fx-poof, fx-wreck, fx-dispel): a device going, chosen by name from its art's "gone"
// (a summon, decoy or trap's puff, a machine's wreck, an aura running out).
/// A magic step: where it starts, where it ends.
pub const FX_BLINK_OUT: u8 = 10;
pub const FX_BLINK_IN: u8 = 11;
/// A dash: dust where it starts, a rush of air where it ends.
pub const FX_DASH: u8 = 12;
pub const FX_DASH_IN: u8 = 13;
/// Statuses taking hold on yourself: Speedy, Invisible, Damaging, Berserk.
pub const FX_HASTE: u8 = 14;
pub const FX_VANISH: u8 = 15;
pub const FX_POWER: u8 = 16;
pub const FX_BERSERK: u8 = 17;
/// Shifting into or out of a form.
pub const FX_FORM: u8 = 18;
/// A burst 2.5 tiles or more across (novas, pillars, the grenade's smoke): drawn under the
/// bullets and characters, and thinning over its tail, so it never hides a shot (REV-005).
pub fn big_burst(which: u8) -> bool {
    BURSTS.get(which as usize).is_some_and(|b| b.1 >= 2.5)
}

/// Dust kicked up behind you while you are Invisible (Austin 2026-12-16).
pub const FX_DUST: u8 = 37;

/// The crafting stations' art pixels to a tile.
pub const STATION_PX: f32 = 19.0;

impl Props {
    /// A crafting station's strip by name ("forge2-work", "bench-dust", ...).
    pub fn station(&self, name: &str) -> Option<&Prop> {
        self.stations.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// A training dummy's strip by name ("mannequin1-idle", "target", ...).
    pub fn dummy(&self, name: &str) -> Option<&Prop> {
        self.dummies.iter().find(|(n, _)| n == name).map(|(_, p)| p)
    }

    /// The burst a device leaves as it goes, if any.
    pub fn gone(&self, id: &str) -> Option<u8> {
        self.gone.iter().find(|(n, _)| n == id).map(|(_, b)| *b)
    }

    /// A status effect's loop (`STATUS_FX`), frame at `t` seconds, at (x, y), see-through by `alpha`.
    pub fn status_fx(&self, c: &mut Canvas, which: usize, x: i32, y: i32, tile: f32, t: f64, alpha: u32) -> bool {
        let Some(Some(p)) = self.status_fx.get(which) else { return false };
        p.draw(c, p.frame_at(t), x, y, tile, 1.0, &Look { alpha, ..Look::PLAIN });
        true
    }

    /// The statuses in `bits` (a protocol 122 mark) on a body centred at (x, y): one at a time,
    /// a second each, so several never pile up into noise. False when none has art.
    pub fn marks(&self, c: &mut Canvas, bits: u32, x: i32, y: i32, tile: f32, t: f64) -> bool {
        let on: Vec<usize> = (0..MARK_FX.len()).filter(|i| bits & 1 << i != 0 && matches!(self.mark_fx.get(*i), Some(Some(_)))).collect();
        if on.is_empty() {
            return false;
        }
        let i = on[(t as usize) % on.len()];
        let Some(Some(p)) = self.mark_fx.get(i) else { return false };
        p.draw(c, p.frame_at(t), x, y - (MARK_FX[i].2 * tile) as i32, tile, 1.0, &Look { alpha: 170, ..Look::PLAIN });
        true
    }

    /// A device's effect art by device id, and whether it fits the device's reach.
    pub fn device(&self, id: &str) -> Option<(&Prop, bool)> {
        self.devices.iter().find(|(n, _, _)| n == id).map(|(_, p, fit)| (p, *fit))
    }

    /// `dir` is the content pack's `sprites` folder.
    pub fn load(dir: &Path) -> Props {
        let index = lw_shared::pak::read_to_string(dir.join("props").join("index.json")).ok().and_then(|t| Json::parse(&t).ok());
        let read = |name: &str, tiles: f32| index.as_ref().and_then(|i| Prop::read(dir, i, name, tiles));
        Props {
            // Austin's bags (`tools/import_bags.py`): 32-pixel cells, the bag about 24 of them.
            bags: read("bags", 1.05),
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
            dummies: match index.as_ref() {
                Some(Json::Obj(entries)) => entries
                    .iter()
                    .filter_map(|(k, d)| {
                        let name = k.strip_prefix("dm-")?;
                        let h = d.get("h")?.num()? as f32;
                        Some((name.to_string(), Prop::read(dir, index.as_ref()?, k, h / crate::dummies::DUMMY_PX)?))
                    })
                    .collect(),
                _ => Vec::new(),
            },
            gates: GATES
                .iter()
                .map(|(name, tiles, _)| GateArt { open: read(&format!("pt-{name}-open"), *tiles), idle: read(&format!("pt-{name}-idle"), *tiles), close: read(&format!("pt-{name}-close"), *tiles).or_else(|| read(&format!("pt-{name}-break"), *tiles)) })
                .collect(),
            warp: read("warp", 2.9),
            teleport: read("pt-teleport", 2.6),
            sparkle: read("sparkle", 2.0),
            coins: read("coins", 0.9),
            veins: read("veins", 1.8),
            waystone: read("waystone", 2.2),
            bursts: BURSTS.iter().map(|(name, tiles, _)| read(name, *tiles)).collect(),
            status_fx: STATUS_FX.iter().map(|(name, tiles)| read(name, *tiles)).collect(),
            mark_fx: MARK_FX.iter().map(|(name, tiles, _)| read(name, *tiles)).collect(),
            muzzle: read("fx-muzzle", 0.45),
            gone: match index.as_ref() {
                Some(Json::Obj(entries)) => entries
                    .iter()
                    .filter_map(|(k, d)| {
                        let name = k.strip_prefix("dv-")?;
                        let burst = d.get("gone")?.str()?;
                        Some((name.to_string(), BURSTS.iter().position(|b| b.0 == burst)? as u8))
                    })
                    .collect(),
                _ => Vec::new(),
            },
            devices: match index.as_ref() {
                Some(Json::Obj(entries)) => entries
                    .iter()
                    .filter_map(|(k, d)| {
                        let name = k.strip_prefix("dv-")?;
                        let tiles = d.get("tiles").and_then(|t| t.num()).unwrap_or(1.0) as f32;
                        let fit = matches!(d.get("fit"), Some(Json::Bool(true)));
                        Some((name.to_string(), Prop::read(dir, index.as_ref()?, k, tiles)?, fit))
                    })
                    .collect(),
                _ => Vec::new(),
            },
        }
    }

    pub fn rescale(&mut self, tile_px: i32) {
        for g in self.gates.iter_mut() {
            for p in [&mut g.open, &mut g.idle, &mut g.close].into_iter().flatten() {
                p.rescale(tile_px);
            }
        }
        for p in [&mut self.bags, &mut self.chest, &mut self.warp, &mut self.teleport, &mut self.sparkle, &mut self.coins, &mut self.veins, &mut self.waystone, &mut self.hideout, &mut self.muzzle].into_iter().chain(self.keepers.iter_mut()).flatten() {
            p.rescale(tile_px);
        }
        for (_, p) in self.stations.iter_mut().chain(self.dummies.iter_mut()) {
            p.rescale(tile_px);
        }
        for (_, p, _) in self.devices.iter_mut() {
            p.rescale(tile_px);
        }
        for p in self.bursts.iter_mut().chain(self.status_fx.iter_mut()).chain(self.mark_fx.iter_mut()).chain(self.portals.iter_mut()).flatten() {
            p.rescale(tile_px);
        }
    }

    /// How far a portal's art reaches above its foot, in tiles (for the name over it).
    pub fn portal_rise(&self, kind: Portal) -> f32 {
        let art = kind.gate().and_then(|g| self.gates.get(g)).and_then(|g| g.idle.as_ref());
        art.or(match kind {
            Portal::Hideout => self.portals[1].as_ref(),
            _ => self.portals[0].as_ref(),
        })
        .map_or(2.0, |p| p.rise())
    }

    /// A standing portal at (x, y), its foot, turning in its loop; `opened` is when it opened,
    /// if that is recent enough to still be playing its opening. False if there is no art
    /// (the caller paints one).
    pub fn portal(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, kind: Portal, now: f64, opened: Option<f64>) -> bool {
        let (xi, yi) = (x.round() as i32, y.round() as i32);
        if let Some((g, (_, _, glow))) = kind.gate().and_then(|g| Some((self.gates.get(g)?, GATES[g]))) {
            if let Some(idle) = &g.idle {
                // Opening: its own strip once, growing the glow with it, then the loop.
                let age = opened.map_or(f64::MAX, |t| now - t);
                let open = g.open.as_ref().map(|o| (o, (age.max(0.0) * o.fps as f64) as usize)).filter(|(o, f)| *f < o.frames());
                let grow = open.map_or(1.0, |(o, f)| (f + 1) as f32 / o.frames() as f32);
                let pulse = 0.85 + 0.15 * (now * 2.4).sin() as f32;
                // A rift is a narrow tear: a small glow at its foot, not a pool.
                let size = if matches!(kind, Portal::Realm | Portal::Exit) { 0.25 } else { 0.45 };
                c.disc(x, y, tile * size * pulse * grow, glow, 34);
                c.disc(x, y, tile * size * 0.5 * pulse * grow, glow, 34);
                match open {
                    Some((o, f)) => o.draw(c, f, xi, yi, tile, 1.0, &Look::PLAIN),
                    None => idle.draw(c, idle.frame_at(now), xi, yi, tile, 1.0, &Look::PLAIN),
                }
                if grow >= 1.0 {
                    motes(c, x, y, tile * 0.5, glow, now, false);
                }
                return true;
            }
        }
        let (i, look, glow) = match kind {
            Portal::Realm | Portal::Exit => (0, Look::PLAIN, 0x4FE05A),
            Portal::Hideout => (1, Look::PLAIN, 0xB57CFF),
            Portal::Dungeon { color, .. } => (2, tint(color, 256), color),
        };
        let Some(p) = &self.portals[i] else { return false };
        // A soft glow on the ground under it.
        let pulse = 0.85 + 0.15 * (now * 2.4).sin() as f32;
        c.disc(xi as f32, yi as f32, tile * 0.8 * pulse, glow, 40);
        p.draw(c, p.frame_at(now), xi, yi, tile, 1.0, &look);
        motes(c, xi as f32, yi as f32, tile, glow, now, false);
        true
    }

    /// A portal going: its closing strip, `age` seconds in. False once it has finished (or
    /// with no art for it), so the caller can forget it.
    pub fn portal_closing(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, kind: Portal, age: f64) -> bool {
        let Some(g) = kind.gate().and_then(|g| self.gates.get(g)) else { return false };
        let Some(p) = &g.close else { return false };
        let f = (age.max(0.0) * p.fps as f64) as usize;
        if f >= p.frames() {
            return false;
        }
        let glow = GATES[kind.gate().unwrap_or(0)].2;
        let fade = 1.0 - f as f32 / p.frames() as f32;
        c.disc(x, y, tile * 0.45 * fade, glow, (60.0 * fade) as u32);
        p.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &Look::PLAIN);
        true
    }

    /// A closed portal (a collapsed realm's): the rift still, grey and faint, with ash
    /// drifting down. No ground shadow. `since` is how long ago it closed: it fades in after
    /// the closing has played. False without art.
    pub fn portal_closed(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, now: f64, since: f64) -> bool {
        let p = self.gates.first().and_then(|g| g.idle.as_ref()).or(self.portals[0].as_ref());
        let Some(p) = p else { return false };
        let (xi, yi) = (x.round() as i32, y.round() as i32);
        let breath = 0.5 + 0.5 * (now * 0.8).sin() as f32;
        let show = ((since - 1.0) / 1.5).clamp(0.0, 1.0) as f32;
        let look = Look { tint: [120, 110, 130], white: 110, alpha: ((95.0 + 30.0 * breath) * show) as u32, ..Look::PLAIN };
        if show > 0.0 {
            p.draw(c, 0, xi, yi, tile, 1.0, &look);
        }
        motes(c, x, y, tile * 0.5, 0x8A8A96, now, true);
        true
    }

    /// A warp beam at (x, y), the feet. `t` runs 0 to 1. Leaving plays it forwards (the beam
    /// lifts away); arriving plays it backwards (it comes down and settles).
    pub fn warp(&self, c: &mut Canvas, x: f32, y: f32, tile: f32, t: f32, arriving: bool, color: u32) {
        // The portal pack's teleport flash: a ring on the ground, a beam and sparks. Leaving,
        // it plays as it is; arriving, the beam comes down first (a flash where you land) and
        // the ring settles last.
        if let Some(w) = &self.teleport {
            let n = w.frames();
            let k = ((t.clamp(0.0, 0.999) * n as f32) as usize).min(n - 1);
            let f = if arriving { (k + n / 3).min(n - 1) } else { k };
            let flash = if arriving { (1.0 - t * 3.0).max(0.0) } else { (1.0 - (t - 0.35).abs() * 4.0).max(0.0) };
            if flash > 0.0 {
                c.disc(x, y - tile * 0.9, tile * 0.7 * flash, 0xDFFFFF, (150.0 * flash) as u32);
            }
            c.disc(x, y, tile * 0.6 * (1.0 - t), color, (70.0 * (1.0 - t)) as u32);
            w.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &Look::PLAIN);
            return;
        }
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
        // REV-005: a big burst (2.5 tiles or more: novas, pillars, the grenade's smoke) thins out
        // over the second half of its life, so its tail never hides the bullets behind it.
        let big = big_burst(which);
        let alpha = if big && t > 0.4 { (256.0 - (t - 0.4) / 0.6 * 196.0).max(60.0) as u32 } else { 256 };
        p.draw(c, f, x.round() as i32, y.round() as i32, tile, 1.0, &Look { alpha, ..Look::PLAIN });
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
