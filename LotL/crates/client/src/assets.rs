//! What the client draws with: the content pack's skins and shots (through `lw_draw`), the
//! ground's texels, item icons and fonts.

use lw_draw::atlas::Atlas;
use lw_draw::gfx::{Font, Sprite};
use lw_draw::paint::{darken, lighten, Paint, Shots};
use lw_shared::content::Content;
use lw_shared::item::{self, Item};
use lw_shared::terrain::*;
use std::cell::OnceCell;
use std::path::Path;
use std::sync::Arc;

/// Each class's colour, in class order: names, minimap dots, the character screen.
pub const CLASS_COLOR: [u32; lw_shared::class::CLASS_COUNT] = [0xFFE9A0, 0xDDE6F0, 0xD8C27A, 0x9DFF7A, 0xFFB45A, 0xB48CFF, 0x8FD0FF, 0x6AA8FF, 0x8FA8FF, 0xFF7A9A, 0xFFD36A, 0xA8B4C8, 0xFFF2C0, 0xE0A070, 0x8FD08A, 0xA070D0, 0x70C8FF, 0xD070C0, 0x9AA0FF, 0x70E0C0, 0xFF6A5A, 0x7AC060];

pub struct Art {
    pub content: Arc<Content>,
    /// `Game::content_rev` the shot pictures were last built for.
    content_rev: u32,
    pub tile_px: i32,
    /// Characters and enemies: the content pack's skins.
    /// Shared with the thread that builds every skin's sprites after the window opens.
    pub atlas: Arc<Atlas>,
    pub shots: Shots,
    /// Item icons by item id, made the first time each is drawn.
    icons: Vec<OnceCell<Sprite>>,
    /// Egg item icons by rarity and family (`pet::EGG_FAMILIES` a rarity).
    egg_icons: Vec<OnceCell<Sprite>>,
    pub bag: Sprite,
    /// Pixel-art props and effects (see `props.rs`).
    pub props: crate::props::Props,
    /// Scenery by region (see `decor.rs`).
    pub decor: crate::decor::Decor,
    /// The mouse cursors to pick from in Settings.
    pub cursors: crate::cursor::Cursors,
    /// Item icon art (`sprites/items`): key -> 32 px icon. See `icon_key`.
    icon_art: std::collections::BTreeMap<String, Sprite>,
    /// The same pictures unscaled, for `named_icon`.
    icon_raw: std::collections::BTreeMap<String, Sprite>,
    /// The side panel's tab icons, in the order of `ui::Tab`, at 2x.
    pub tab_icons: Vec<Sprite>,
    /// Status effect icons by status id (`sprites/ui/status.png`, 32 px cells in id order).
    pub status_icons: Vec<Sprite>,
    /// The main menu's turning portal behind the title (`tools/make_title_portal.py`).
    /// Its picture, square RGBA bytes and side; drawn turned (`Canvas::blit_turned`).
    pub title_portal: Option<(Vec<u8>, usize)>,
    /// Ground texels: one `GROUND_PERIOD` square texture for each kind of tile.
    pub texels: Vec<Vec<u32>>,
    pub warp: Vec<u32>,
    /// The sides of raised walls.
    pub wall_side: Vec<u32>,
    /// The content pack's `sprites` folder.
    sprites: std::path::PathBuf,
    shots_read: bool,
    pub small: Font,
    pub body: Font,
    pub title: Font,
    /// Small hard-pixel text for names over the world: draw it with `Art::tag`.
    pub tag: Font,
    /// Cats, birds, eggs and the incubator.
    pub pets: crate::pets::PetArt,
    /// The thread that builds skins before they are drawn, and which skins it has been asked
    /// for (at the size level drawn now).
    ahead: Option<std::sync::mpsc::Sender<usize>>,
    asked: std::cell::RefCell<Vec<bool>>,
    asked_level: usize,
    /// Skins the thread has finished, and how many the first batch (the classes and the
    /// town's keepers) holds: the loading screen stays up until the first batch is built.
    built_ahead: Arc<std::sync::atomic::AtomicUsize>,
    first_batch: usize,
}


/// The colour of each kind of ground on the minimap.
pub const TILE_COLOR: [u32; TILE_KINDS] = [
    0x22445A, 0x4A7C84, 0xC6B080, 0x5E7940, 0x3A5732, 0x4A553A, 0xD8DFE3, 0x7D7A74, 0xA7A49C, 0x6D8A4F, 0x343238, 0x544E5C, 0x434446, 0xA3241C, 0x93918A, 0x76603F, 0x4A4542, 0xE0561A, 0x553852, 0x6E6A62,
];

const TIER_COLOR: [u32; 12] = [0x8C8F96, 0xB7BDC6, 0x6FA8DC, 0xA98CFF, 0xFFD24A, 0x5FE8FF, 0xFF6A4A, 0xFF4A8C, 0xC060FF, 0x40E0C0, 0xFFE070, 0xFF7AF0];

/// Placeholder looks for the tiers that have no art yet (T7-T10, rings T4-T5, Untiered): the
/// T6 (Signet) picture tinted toward a colour of the tier's own. Austin will send real icons;
/// any key the index has wins over these.
const HIGH_TINT: [(&str, u32); 5] = [("7", 0xFF3060), ("8", 0xA040FF), ("9", 0x20D0C0), ("10", 0xFFD040), ("UT", 0xFF50E0)];

/// Paint an item's icon: a silhouette for what it is, coloured by its tier.
fn paint_icon(it: Item, n: usize, content: &Content) -> Sprite {
    let mut p = Paint::new(n);
    let c = if it.slot == item::KEY {
        content.dungeon(it.kind).color
    } else if it.slot == item::POTION {
        [0xE0483C, 0x3E7BE8, 0xF08A24, 0xB8C4D4][it.kind as usize & 3]
    } else {
        TIER_COLOR[(it.tier as usize).min(TIER_COLOR.len() - 1)]
    };
    let (dark, light, wood) = (darken(c, 120), lighten(c, 130), 0x8A6238);
    let seg = |x: f32, y: f32, ax: f32, ay: f32, bx: f32, by: f32, w: f32| {
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        (x - ax - dx * t).hypot(y - ay - dy * t) < w
    };
    match (it.slot, it.kind) {
        (item::WEAPON, 0) => {
            p.fill(wood, |x, y| seg(x, y, 0.25, 0.8, 0.68, 0.32, 0.05));
            p.fill(c, |x, y| (x - 0.74).hypot(y - 0.26) < 0.13);
            p.fill(light, |x, y| (x - 0.71).hypot(y - 0.23) < 0.05);
        }
        (item::WEAPON, 1) => {
            p.fill(c, |x, y| seg(x, y, 0.36, 0.64, 0.8, 0.2, 0.065));
            p.fill(light, |x, y| seg(x, y, 0.4, 0.6, 0.78, 0.22, 0.02));
            p.fill(dark, |x, y| seg(x, y, 0.24, 0.52, 0.48, 0.76, 0.045));
            p.fill(wood, |x, y| seg(x, y, 0.2, 0.8, 0.33, 0.67, 0.05));
        }
        (item::WEAPON, 2) => {
            // A rifle: stock, body, barrel, magazine.
            p.fill(wood, |x, y| seg(x, y, 0.12, 0.62, 0.32, 0.52, 0.07));
            p.fill(dark, |x, y| seg(x, y, 0.3, 0.52, 0.66, 0.38, 0.065));
            p.fill(c, |x, y| seg(x, y, 0.3, 0.5, 0.64, 0.37, 0.04));
            p.fill(dark, |x, y| seg(x, y, 0.64, 0.38, 0.92, 0.27, 0.025));
            p.fill(dark, |x, y| seg(x, y, 0.5, 0.46, 0.56, 0.66, 0.045));
            p.fill(light, |x, y| seg(x, y, 0.36, 0.47, 0.6, 0.38, 0.012));
        }
        (item::WEAPON, 4) => {
            // A revolver: grip, cylinder, barrel.
            p.fill(wood, |x, y| seg(x, y, 0.24, 0.78, 0.36, 0.52, 0.075));
            p.fill(dark, |x, y| ((x - 0.44) / 0.13).powi(2) + ((y - 0.44) / 0.1).powi(2) < 1.0);
            p.fill(c, |x, y| ((x - 0.44) / 0.09).powi(2) + ((y - 0.44) / 0.065).powi(2) < 1.0);
            p.fill(dark, |x, y| seg(x, y, 0.5, 0.4, 0.86, 0.28, 0.035));
            p.fill(light, |x, y| seg(x, y, 0.52, 0.38, 0.84, 0.27, 0.01));
            p.fill(dark, |x, y| seg(x, y, 0.38, 0.54, 0.44, 0.62, 0.02));
        }
        (item::WEAPON, 7) => {
            // A baton with a side handle.
            p.fill(dark, |x, y| seg(x, y, 0.22, 0.82, 0.8, 0.2, 0.06));
            p.fill(c, |x, y| seg(x, y, 0.26, 0.78, 0.78, 0.22, 0.035));
            p.fill(dark, |x, y| seg(x, y, 0.34, 0.66, 0.5, 0.78, 0.04));
        }
        (item::WEAPON, _) => {
            p.fill(c, |x, y| {
                let d = (x - 0.62).hypot(y - 0.5);
                d < 0.42 && d > 0.34 && x < 0.62
            });
            p.fill(0xE8F4FC, |x, y| seg(x, y, 0.62, 0.1, 0.62, 0.9, 0.015));
            p.fill(wood, |x, y| seg(x, y, 0.2, 0.5, 0.8, 0.5, 0.025));
            p.fill(light, |x, y| x > 0.74 && x < 0.9 && (y - 0.5).abs() < (0.9 - x) * 0.6);
        }
        (item::ABILITY, 0) => {
            p.fill(dark, |x, y| x > 0.2 && x < 0.8 && y > 0.16 && y < 0.84);
            p.fill(c, |x, y| x > 0.26 && x < 0.8 && y > 0.16 && y < 0.78);
            p.fill(light, |x, y| (x - 0.53).abs() < 0.035 && (y - 0.47).abs() < 0.17 || (x - 0.53).abs() < 0.12 && (y - 0.42).abs() < 0.035);
        }
        (item::ABILITY, 1) => {
            p.fill(dark, |x, y| y > 0.14 && (x - 0.5).abs() < 0.36 * (1.0 - ((y - 0.3).max(0.0) / 0.62).powi(2)));
            p.fill(c, |x, y| y > 0.2 && (x - 0.5).abs() < 0.29 * (1.0 - ((y - 0.3).max(0.0) / 0.55).powi(2)));
            p.fill(light, |x, y| (x - 0.5).hypot(y - 0.42) < 0.09);
        }
        (item::ABILITY, 2) => {
            // A grenade: body, lever, pin ring.
            p.fill(dark, |x, y| ((x - 0.5) / 0.27).powi(2) + ((y - 0.6) / 0.31).powi(2) < 1.0);
            p.fill(c, |x, y| ((x - 0.5) / 0.22).powi(2) + ((y - 0.6) / 0.26).powi(2) < 1.0);
            p.fill(dark, |x, y| (y - 0.6).abs() < 0.025 && (x - 0.5).abs() < 0.22 || (x - 0.5).abs() < 0.025 && (y - 0.6).abs() < 0.26);
            p.fill(0x6A6F76, |x, y| x > 0.42 && x < 0.6 && y > 0.22 && y < 0.34);
            p.fill(0x9AA0A8, |x, y| seg(x, y, 0.58, 0.26, 0.74, 0.44, 0.03));
            p.fill(light, |x, y| {
                let d = (x - 0.34).hypot(y - 0.24);
                d < 0.08 && d > 0.045
            });
        }
        (item::ABILITY, _) => {
            p.fill(wood, |x, y| x > 0.3 && x < 0.66 && y > 0.3 && y < 0.88);
            p.fill(dark, |x, y| x > 0.3 && x < 0.66 && y > 0.3 && y < 0.4);
            for k in 0..3 {
                let ax = 0.38 + k as f32 * 0.1;
                p.fill(c, move |x, y| seg(x, y, ax, 0.12, ax, 0.32, 0.03));
            }
        }
        (item::ARMOR, kind) => {
            let body = move |x: f32, y: f32, grow: f32| y > 0.2 - grow && y < 0.86 + grow && (x - 0.5).abs() < (if y < 0.4 { 0.38 } else { 0.26 }) + grow;
            p.fill(dark, |x, y| body(x, y, 0.04));
            p.fill(if kind == 2 { wood } else { c }, |x, y| body(x, y, 0.0));
            p.fill(if kind == 0 { light } else { dark }, |x, y| (x - 0.5).abs() < 0.03 && y > 0.3 && y < 0.82);
            if kind == 1 {
                p.fill(light, |x, y| (y - 0.34).abs() < 0.03 && (x - 0.5).abs() < 0.3);
            } else if kind == 2 {
                p.fill(c, |x, y| (y - 0.6).abs() < 0.035 && (x - 0.5).abs() < 0.26);
            }
        }
        (item::POTION, _) => {
            // A round flask: glass, the liquid, a cork, a glint.
            let glass = 0xBFD6E6;
            p.fill(glass, |x, y| (x - 0.5).hypot(y - 0.62) < 0.27 || (x - 0.5).abs() < 0.09 && y > 0.2 && y < 0.45);
            p.fill(c, |x, y| (x - 0.5).hypot(y - 0.62) < 0.22 && y > 0.5);
            p.fill(dark, |x, y| (x - 0.5).hypot(y - 0.62) < 0.22 && y > 0.78);
            p.fill(0x8A6238, |x, y| (x - 0.5).abs() < 0.1 && y > 0.12 && y < 0.22);
            p.fill(0xFFFFFF, |x, y| (x - 0.4).hypot(y - 0.56) < 0.04);
        }
        (item::MATERIAL, 0) => {
            // A bundle of herbs: three leaves on stems, tied.
            let leaf = |x: f32, y: f32, cx: f32, cy: f32, a: f32| {
                let (dx, dy) = (x - cx, y - cy);
                let (u, v) = (dx * a.cos() + dy * a.sin(), -dx * a.sin() + dy * a.cos());
                (u / 0.2).powi(2) + (v / 0.09).powi(2) < 1.0
            };
            p.fill(0x3E6B2A, |x, y| seg(x, y, 0.5, 0.86, 0.32, 0.36, 0.025) || seg(x, y, 0.5, 0.86, 0.5, 0.3, 0.025) || seg(x, y, 0.5, 0.86, 0.68, 0.36, 0.025));
            p.fill(0x2F5A22, |x, y| leaf(x, y, 0.3, 0.32, -1.1) || leaf(x, y, 0.7, 0.32, 1.1) || leaf(x, y, 0.5, 0.24, 1.57));
            p.fill(0x6DB04A, |x, y| leaf(x, y, 0.31, 0.33, -1.1) && x > 0.27 || leaf(x, y, 0.69, 0.33, 1.1) && x < 0.73 || leaf(x, y, 0.5, 0.25, 1.57) && (x - 0.5).abs() < 0.05);
            p.fill(0xA3D67A, |x, y| seg(x, y, 0.5, 0.36, 0.5, 0.14, 0.012));
            p.fill(0x8A6238, |x, y| (y - 0.7).abs() < 0.035 && (x - 0.5).abs() < 0.07);
        }
        (item::MATERIAL, _) => {
            // A lump of ore: grey rock with bright flecks of metal.
            let rock = |x: f32, y: f32, g: f32| ((x - 0.5) / (0.34 + g)).powi(2) + ((y - 0.58) / (0.26 + g)).powi(2) < 1.0 && y > 0.3 - g;
            p.fill(0x2E3034, |x, y| rock(x, y, 0.03));
            p.fill(0x6E6A64, |x, y| rock(x, y, 0.0));
            p.fill(0x8E8A82, |x, y| rock(x, y, 0.0) && x + y < 0.95);
            for (fx, fy) in [(0.38, 0.52), (0.58, 0.48), (0.62, 0.66), (0.44, 0.7), (0.3, 0.62)] {
                p.fill(0xE8C878, move |x, y| (x - fx).hypot(y - fy) < 0.035);
            }
        }
        (item::RING, _) => {
            p.fill(0xD9B44A, |x, y| {
                let d = (x - 0.5).hypot(y - 0.58);
                d < 0.26 && d > 0.17
            });
            p.fill(dark, |x, y| (x - 0.5).hypot(y - 0.28) < 0.14);
            p.fill(c, |x, y| (x - 0.5).hypot(y - 0.28) < 0.1);
            p.fill(light, |x, y| (x - 0.47).hypot(y - 0.25) < 0.035);
        }
        _ => {
            p.fill(dark, |x, y| (x - 0.3).hypot(y - 0.34) < 0.2);
            p.fill(c, |x, y| {
                let d = (x - 0.3).hypot(y - 0.34);
                d < 0.16 && d > 0.07
            });
            p.fill(c, |x, y| seg(x, y, 0.42, 0.46, 0.82, 0.86, 0.045));
            p.fill(c, |x, y| seg(x, y, 0.7, 0.74, 0.8, 0.64, 0.035) || seg(x, y, 0.6, 0.64, 0.68, 0.56, 0.035));
        }
    }
    p.sprite()
}

/// The key an item's picture has in `sprites/items/index.json`: "<Kind>/<tier>" (its kind
/// name: "Iron Sword" -> "Sword/1", "Riot Shield/2"), "Ring/<stat>" ("Ring/HP"), "Key/<grade>" (copper, silver, gold or glowing
/// gold by the dungeon's danger), "scroll" or "pouch". Keys not in the index fall back to the
/// painted icon, so new items show something until they get art.
pub fn icon_key(it: &Item, content: &Content) -> String {
    match it.slot {
        // Tiered rings: one picture per stat, shared by every tier (UX-130,
        // tools/import_ring_icons.py). Untiered rings keep their family's "Ring/<tier>".
        item::RING if !it.untiered() => format!("Ring/{}", lw_shared::class::STAT_NAMES[it.kind as usize % lw_shared::class::STAT_COUNT]),
        item::RING => format!("Ring/{}", it.tier),
        // Untiered: "<Kind>/UT/<n>" if it has art of its own, else its family's "<Kind>/UT".
        _ if it.untiered() => format!("{}/UT", it.kind_name()),
        // By the dungeon's danger (Austin 2026-12-18): copper for low, silver for the middle,
        // gold for high, and the gold key with a glow (`tools/make_key_glow.py`) for the
        // endgame ones. The Abyss and world event dungeons have no keys (`DungeonDef::keyed`).
        item::KEY => {
            let grade = match content.dungeon(it.kind).danger {
                0..=6 => 0,
                7..=12 => 1,
                13..=16 => 2,
                _ => 3,
            };
            format!("Key/{grade}")
        }
        item::COIN => "coin".to_string(),
        item::TOKEN => match it.kind {
            0 => "scroll",
            1 => "pouch",
            _ => "egg",
        }
        .to_string(),
        // All four flasks from the same sheet art, so they read the same size (Austin): the
        // tinctures were painted smaller.
        item::POTION => ["potion-hp", "potion-mp", "potion-yellow", "potion-purple"][it.kind as usize & 3].to_string(),
        // Herb and ore are painted; essence is the gem the Market already shows for it.
        item::MATERIAL => ["herb", "ore", "gem"][(it.kind as usize).min(2)].to_string(),
        // Elixirs: their own strip, `elixirs.png` (tools/make_elixirs.py).
        item::ELIXIR => format!("elixir/{}", it.kind),
        item::RESOURCE => format!("res/{}", it.kind),
        item::FOOD => format!("food/{}", it.kind),
        item::PLAN => "plan".to_string(),
        item::RECALL => "recall".to_string(),
        item::TOOL => format!("{}/{}", if it.kind == item::ROD { "rod" } else { "pick" }, it.tier),
        // A reskinned gun has a picture of its own.
        item::WEAPON if it.mods.variant > 0 => match item::variant_def(it.kind, it.mods.variant) {
            Some(d) => d.3.to_string(),
            None => format!("{}/{}", it.kind_name(), it.tier),
        },
        _ => format!("{}/{}", it.kind_name(), it.tier),
    }
}

/// A pet egg's icon: its rarity's design for its family (`pet::EGG_LOOKS`) from `pets/eggs.png`.
fn egg_icon(sprites: &Path, rarity: u8, family: u8) -> Option<Sprite> {
    let img = lw_draw::png::decode(&lw_shared::pak::read(sprites.join("pets").join("eggs.png")).ok()?).ok()?;
    let row = lw_shared::pet::family_look(rarity, family) as usize;
    if (row + 1) * 16 > img.h {
        return None;
    }
    let mut px = Vec::with_capacity(16 * 16 * 4);
    for y in row * 16..row * 16 + 16 {
        px.extend_from_slice(&img.rgba[y * img.w * 4..(y * img.w + 16) * 4]);
    }
    let (big, w, h) = fit_icon(&px, 16, 16, ICON_FIT - 4);
    Some(Sprite::from_rgba(&big, w, h, w as i32 / 2, h as i32 / 2))
}

/// Read the icon sheet: 32 px cells, anchored in their middle.
/// A strip of square `cell` px pictures, each scaled by `k` and anchored at its middle.
fn read_strip(path: &Path, cell: usize, k: f32) -> Vec<Sprite> {
    let Some(img) = lw_shared::pak::read(path).ok().and_then(|b| lw_draw::png::decode(&b).ok()) else { return Vec::new() };
    (0..img.w / cell)
        .map(|i| {
            let mut px = Vec::with_capacity(cell * cell * 4);
            for y in 0..cell.min(img.h) {
                px.extend_from_slice(&img.rgba[(y * img.w + i * cell) * 4..(y * img.w + i * cell + cell) * 4]);
            }
            let (big, w, h) = lw_draw::gfx::scale_nearest(&px, cell, cell.min(img.h), k);
            Sprite::from_rgba(&big, w, h, w as i32 / 2, h as i32 / 2)
        })
        .collect()
}

/// How many pixels an item icon's art spans, its longer side: large enough to read at a
/// glance in a 56 px slot (Austin wanted large, centred icons).
/// How many pixels a potion's art spans in a slot (smaller than other items).
pub const POTION_FIT: usize = 30;
pub const ICON_FIT: usize = 41;

/// Crop an icon to its drawn pixels, centred, and scale it so its longer side is `fit`: hard
/// pixels tripled, then smoothed down, so odd scales keep crisp, even edges.
fn fit_icon(px: &[u8], w: usize, h: usize, fit: usize) -> (Vec<u8>, usize, usize) {
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if px[(y * w + x) * 4 + 3] > 8 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    if x1 <= x0 {
        return (px.to_vec(), w, h);
    }
    let side = (x1 - x0).max(y1 - y0);
    // Square the crop round the art's centre so it stays centred in the slot.
    let (cx, cy) = ((x0 + x1) / 2, (y0 + y1) / 2);
    let mut sq = vec![0u8; side * side * 4];
    for y in 0..side {
        for x in 0..side {
            let (sx, sy) = ((cx + x) as isize - (side / 2) as isize, (cy + y) as isize - (side / 2) as isize);
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                let i = (sy as usize * w + sx as usize) * 4;
                sq[(y * side + x) * 4..][..4].copy_from_slice(&px[i..i + 4]);
            }
        }
    }
    if side >= fit {
        return lw_draw::gfx::scale_rgba(&sq, side, side, fit as f32 / side as f32);
    }
    let (big, bw, bh) = lw_draw::gfx::scale_nearest(&sq, side, side, 3.0);
    lw_draw::gfx::scale_rgba(&big, bw, bh, fit as f32 / (3 * side) as f32)
}

/// The icon sheet's pictures by key: scaled up to fill a slot (`fit_icon`) for item icons,
/// and as drawn for the named ones (the coin, potions) that windows draw at their own size.
type Icons = (std::collections::BTreeMap<String, Sprite>, std::collections::BTreeMap<String, Sprite>);

fn read_icons(dir: &Path) -> Icons {
    let mut out = std::collections::BTreeMap::new();
    let mut raw = std::collections::BTreeMap::new();
    let (Some(index), Some(img)) = (
        lw_shared::pak::read_to_string(dir.join("index.json")).ok().and_then(|t| lw_shared::json::Json::parse(&t).ok()),
        lw_shared::pak::read(dir.join("icons.png")).ok().and_then(|b| lw_draw::png::decode(&b).ok()),
    ) else {
        return (out, raw);
    };
    let cell = index.get("cell").and_then(|c| c.num()).unwrap_or(32.0) as usize;
    let cols = index.get("cols").and_then(|c| c.num()).unwrap_or(16.0) as usize;
    let Some(lw_shared::json::Json::Obj(icons)) = index.get("icons") else { return (out, raw) };
    for (key, at) in icons {
        let Some(i) = at.num().map(|n| n as usize) else { continue };
        let (x0, y0) = ((i % cols) * cell, (i / cols) * cell);
        if x0 + cell > img.w || y0 + cell > img.h {
            continue;
        }
        let mut px = Vec::with_capacity(cell * cell * 4);
        for y in y0..y0 + cell {
            px.extend_from_slice(&img.rgba[(y * img.w + x0) * 4..(y * img.w + x0 + cell) * 4]);
        }
        raw.insert(key.clone(), Sprite::from_rgba(&px, cell, cell, cell as i32 / 2, cell as i32 / 2));
        // Flasks stay near their drawn size (Austin: the Healing Draught as the Shop showed
        // it is right; filled to a slot they looked too big).
        let fit = if key.starts_with("potion-") || key.starts_with("elixir/") { POTION_FIT } else { ICON_FIT };
        let (px, w, h) = fit_icon(&px, cell, cell, fit);
        out.insert(key.clone(), Sprite::from_rgba(&px, w, h, w as i32 / 2, h as i32 / 2));
    }
    // Placeholder pictures for the new tiers, from each family's top picture (`HIGH_TINT`).
    let tops: Vec<(String, Vec<u8>)> = icons
        .iter()
        .filter_map(|(key, at)| {
            let (kind, tier) = key.split_once('/')?;
            if !(tier == "6" || kind == "Ring" && tier == "3") || kind.contains('/') {
                return None;
            }
            let i = at.num()? as usize;
            let (x0, y0) = ((i % cols) * cell, (i / cols) * cell);
            if x0 + cell > img.w || y0 + cell > img.h {
                return None;
            }
            let mut px = Vec::with_capacity(cell * cell * 4);
            for y in y0..y0 + cell {
                px.extend_from_slice(&img.rgba[(y * img.w + x0) * 4..(y * img.w + x0 + cell) * 4]);
            }
            Some((kind.to_string(), px))
        })
        .collect();
    for (kind, px) in tops {
        let names: Vec<(String, u32)> = if kind == "Ring" {
            vec![("4".into(), HIGH_TINT[0].1), ("5".into(), HIGH_TINT[2].1)]
        } else {
            HIGH_TINT.iter().map(|&(t, c)| (t.to_string(), c)).collect()
        };
        for (t, tint) in names {
            let key = format!("{kind}/{t}");
            if out.contains_key(&key) {
                continue;
            }
            let tinted = tint_rgba(&px, tint);
            let (big, w, h) = fit_icon(&tinted, cell, cell, ICON_FIT);
            out.insert(key, Sprite::from_rgba(&big, w, h, w as i32 / 2, h as i32 / 2));
        }
    }
    // The elixirs, a strip of `cell` px flasks of their own (one per stat), flask-sized.
    if let Some(strip) = lw_shared::pak::read(dir.join("elixirs.png")).ok().and_then(|b| lw_draw::png::decode(&b).ok()) {
        for k in 0..strip.w / cell {
            let mut px = Vec::with_capacity(cell * cell * 4);
            for y in 0..cell.min(strip.h) {
                px.extend_from_slice(&strip.rgba[(y * strip.w + k * cell) * 4..(y * strip.w + k * cell + cell) * 4]);
            }
            let (px, w, h) = fit_icon(&px, cell, cell.min(strip.h), POTION_FIT);
            // A picture in the atlas under the same key (Austin's, from his item review) wins.
            out.entry(format!("elixir/{k}")).or_insert_with(|| Sprite::from_rgba(&px, w, h, w as i32 / 2, h as i32 / 2));
        }
    }
    (out, raw)
}

/// Pull a picture's colours halfway toward `tint`, keeping its light and shade.
fn tint_rgba(px: &[u8], tint: u32) -> Vec<u8> {
    let (tr, tg, tb) = ((tint >> 16 & 255) as f32, (tint >> 8 & 255) as f32, (tint & 255) as f32);
    px.chunks(4)
        .flat_map(|p| {
            let l = (0.3 * p[0] as f32 + 0.59 * p[1] as f32 + 0.11 * p[2] as f32) / 255.0;
            let mix = |c: u8, t: f32| (c as f32 * 0.45 + t * (0.25 + l) * 0.75).min(255.0) as u8;
            [mix(p[0], tr), mix(p[1], tg), mix(p[2], tb), p[3]]
        })
        .collect()
}

impl Art {
    /// `dir` is the content folder: the pack's files and its `sprites` folder.
    pub fn load(dir: &Path, content: Arc<Content>) -> Art {
        let fonts = lw_draw::Fonts::load();
        let mut art = Art {
            atlas: Arc::new(Atlas::new(dir.join("sprites"), content.clone(), 0)),
            shots: Shots::new(&content, 0),
            content_rev: 0,
            content,
            tile_px: 0,
            icons: (0..=item::MAX_ID as usize).map(|_| OnceCell::new()).collect(),
            egg_icons: (0..lw_shared::pet::RARITIES * lw_shared::pet::EGG_FAMILIES).map(|_| OnceCell::new()).collect(),
            bag: Sprite::from_rgba(&[0; 4], 1, 1, 0, 0),
            props: crate::props::Props::load(&dir.join("sprites")),
            decor: crate::decor::Decor::load(&dir.join("sprites")),
            cursors: crate::cursor::Cursors::load(&dir.join("sprites")),
            icon_art: Default::default(),
            icon_raw: Default::default(),
            tab_icons: read_strip(&dir.join("sprites").join("ui").join("tabs.png"), 28, 1.0),
            status_icons: read_strip(&dir.join("sprites").join("ui").join("status.png"), 32, 1.0),
            title_portal: lw_shared::pak::read(&dir.join("sprites").join("ui").join("title-portal.png")).ok().and_then(|b| lw_draw::png::decode(&b).ok()).filter(|i| i.w == i.h).map(|i| (i.rgba, i.w)),
            texels: Vec::new(),
            warp: Vec::new(),
            wall_side: Vec::new(),
            sprites: dir.join("sprites"),
            pets: crate::pets::PetArt::load(&dir.join("sprites")),
            ahead: None,
            asked: Default::default(),
            asked_level: 0,
            built_ahead: Default::default(),
            first_batch: 0,
            shots_read: false,
            small: fonts.small,
            body: fonts.body,
            title: fonts.title,
            tag: fonts.tag,
        };
        (art.icon_art, art.icon_raw) = read_icons(&dir.join("sprites").join("items"));
        crate::skin::init(&dir.join("sprites"));
        (art.texels, art.warp) = lw_draw::ground::textures();
        art.wall_side = lw_draw::ground::wall_side();
        art.rescale(46);
        art
    }

    /// The game's pack changed (live projectile edits from the server): rebuild the shots'
    /// pictures from it. Skins are not edited, so the atlas stays.
    pub fn follow_content(&mut self, content: &Arc<Content>, rev: u32) {
        if rev == self.content_rev {
            return;
        }
        self.content_rev = rev;
        self.content = content.clone();
        if self.shots_read {
            self.shots = Shots::with_art(&self.content, self.tile_px, Some(&self.sprites));
        }
    }

    /// Draw at a new tile size. Cheap: sprites are kept at a few sizes and resized as drawn.
    pub fn rescale(&mut self, tile_px: i32) {
        if tile_px == self.tile_px {
            return;
        }
        self.tile_px = tile_px;
        self.atlas.rescale(tile_px);
        self.props.rescale(tile_px);
        self.decor.rescale(tile_px);
        if self.shots_read {
            self.shots.rescale(&self.content, tile_px);
        } else {
            // The first time only: read the shots' pictures, and start the thread that builds
            // skins ahead of their being drawn. Everything was once built here, every skin at
            // every size: 15 seconds before the window opened and 7 GB held (S55). Now the
            // classes and the town's keepers are built at once, behind the open window, and a
            // monster as it comes into the snapshot, before it is on screen.
            self.shots = Shots::with_art(&self.content, tile_px, Some(&self.sprites));
            self.shots_read = true;
            let (tx, rx) = std::sync::mpsc::channel::<usize>();
            // A few builders side by side (one core is left for the game): the first batch
            // of 25 skins takes about 5 s on one, under 2 s on three.
            let rx = Arc::new(std::sync::Mutex::new(rx));
            let workers = std::thread::available_parallelism().map(|n| n.get().saturating_sub(1)).unwrap_or(1).clamp(1, 3);
            let mut spawned: Result<(), ()> = Err(());
            for k in 0..workers {
                let (atlas, built, rx) = (self.atlas.clone(), self.built_ahead.clone(), rx.clone());
                let ok = std::thread::Builder::new().name(format!("art ahead {k}")).spawn(move || loop {
                    let next = rx.lock().ok().and_then(|r| r.recv().ok());
                    let Some(skin) = next else { break };
                    atlas.build_skin(skin);
                    if built.fetch_add(1, std::sync::atomic::Ordering::Relaxed) == 0 {
                        crate::boot::mark("first skin built ahead");
                    }
                });
                if ok.is_ok() {
                    spawned = Ok(());
                }
            }
            if spawned.is_ok() {
                self.ahead = Some(tx);
                // With builders on the side, drawing no longer builds a whole roster in one
                // frame (PERF-002): it leaves what is not built yet for a moment and asks.
                // (`LOTL_DEFER=0` turns this off, to measure without it.)
                self.atlas.set_defer(std::env::var("LOTL_DEFER").map_or(true, |v| v.trim() != "0"));
            }
            self.asked_level = self.atlas.level();
            let classes = lw_shared::class::PLAYABLE.iter().map(|&c| self.content.class_skins[c as usize] as usize);
            let town: Vec<usize> = classes.chain(crate::pets::sitter_skin(&self.content)).chain(crate::prestige::skin(&self.content)).chain(crate::missions::skin(&self.content)).chain(crate::insurance::skin(&self.content)).chain(crate::trade::keeper_skins(&self.content)).collect();
            let before = self.asked.borrow().iter().filter(|&&a| a).count();
            for skin in town {
                // The first batch stays built: the sprite budget never lets it go.
                self.atlas.pin(skin);
                self.want(skin);
            }
            self.first_batch = if self.ahead.is_some() { self.asked.borrow().iter().filter(|&&a| a).count() - before } else { 0 };
        }
        // A new size level: what was asked for is asked for again, at this level.
        let level = self.atlas.level();
        if level != self.asked_level {
            self.asked_level = level;
            let asked: Vec<usize> = self.asked.borrow().iter().enumerate().filter(|(_, &a)| a).map(|(i, _)| i).collect();
            self.asked.borrow_mut().clear();
            for skin in asked {
                self.want(skin);
            }
        }
        // A loot bag: a tied sack.
        let mut bag = Paint::new((tile_px as usize * 3 / 4).max(8));
        bag.fill(0x3A2A18, |x, y| (x - 0.5).hypot(y - 0.62) < 0.36 || (x - 0.5).abs() < 0.16 && y > 0.12 && y < 0.4);
        bag.fill(0xB8894A, |x, y| (x - 0.5).hypot(y - 0.62) < 0.3 || (x - 0.5).abs() < 0.1 && y > 0.16 && y < 0.4);
        bag.fill(0xE8C27A, |x, y| (x - 0.42).hypot(y - 0.54) < 0.09);
        bag.fill(0x7A4E22, |x, y| (y - 0.34).abs() < 0.035 && (x - 0.5).abs() < 0.14);
        self.bag = bag.sprite();
    }

    /// The loading screen's progress: skins of the first batch built, and how many it holds.
    /// (0, 0) before the first `rescale`, and once there is no thread to build on the side.
    pub fn loading(&self) -> (usize, usize) {
        (self.built_ahead.load(std::sync::atomic::Ordering::Relaxed).min(self.first_batch), self.first_batch)
    }

    /// This skin will be drawn soon (a monster in the snapshot): build it on the side, once.
    /// Drawing it before then builds what is drawn on the spot, as before.
    pub fn want(&self, skin: usize) {
        let mut asked = self.asked.borrow_mut();
        if asked.len() <= skin {
            asked.resize(skin + 1, false);
        }
        if !asked[skin] {
            asked[skin] = true;
            if let Some(tx) = &self.ahead {
                let _ = tx.send(skin);
            }
        }
    }

    /// A dungeon's monsters will be met soon (its portal is near, or it was just entered):
    /// build its roster on the side, the boss and the elites included.
    pub fn want_dungeon(&self, d: &lw_shared::dungeon::DungeonDef) {
        // The cast, the boss, the elites, the minibosses its loot rows name (DUNG-007), and
        // whatever any of them calls in as adds (PERF-002: those were built on the spot).
        let mut kinds: Vec<u16> = [d.minion, d.boss].into_iter().chain(d.minions.iter().copied()).chain(d.elites.iter().copied()).chain(d.loot.iter().map(|l| l.from)).collect();
        let mut i = 0;
        while i < kinds.len() && kinds.len() < 64 {
            let adds: Vec<u16> = self.content.monster(kinds[i]).phases.iter().filter_map(|p| p.adds.as_ref().map(|a| a.kind)).collect();
            for a in adds {
                if !kinds.contains(&a) {
                    kinds.push(a);
                }
            }
            i += 1;
        }
        for kind in kinds {
            self.want(self.content.monster(kind).skin as usize);
        }
    }

    /// Between frames: the next frame begins, and if built sprites are over the budget
    /// (`LOTL_SPRITE_MB`) the monster skins drawn longest ago are let go. A skin let go is
    /// asked for again, on the side, the next time it is wanted (and drawn on the spot if it
    /// is drawn before then).
    pub fn end_frame(&self) {
        // Skins drawing left unbuilt this frame: to the builders, even if asked for before
        // (a skin asked at another size, or by a content change, is built again).
        if let Some(tx) = &self.ahead {
            for skin in self.atlas.take_missed() {
                let _ = tx.send(skin);
            }
        }
        self.atlas.next_frame();
        let gone = self.atlas.trim(lw_draw::atlas::IDLE_FRAMES);
        if !gone.is_empty() {
            let mut asked = self.asked.borrow_mut();
            for s in gone {
                if let Some(a) = asked.get_mut(s) {
                    *a = false;
                }
            }
        }
    }

    /// The skin a class is drawn with.
    pub fn class_skin(&self, class: u8) -> usize {
        self.content.class_skins[class as usize % lw_shared::content::CLASS_SKINS.len()] as usize
    }

    /// An item's icon: its picture from `sprites/items` if there is one, else a painted shape.
    /// By base id: enchantments do not change the picture (the slot's border shows rarity).
    pub fn icon(&self, g: item::Gear) -> Option<&Sprite> {
        let it = item::item(g)?;
        // Coins: a bigger pile for a bigger stack (Austin's art: one coin up to the heap).
        if let Some(n) = item::coins_of(g) {
            let key = match item::coin_look(n) {
                0 => "coin".to_string(),
                k => format!("coins/{k}"),
            };
            if let Some(s) = self.icon_art.get(&key).or_else(|| self.icon_art.get("coin")) {
                return Some(s);
            }
        }
        if let Some(s) = self.def_icon_key(g).and_then(|k| self.icon_art.get(&k)) {
            return Some(s);
        }
        if let Some(s) = self.icon_art.get(&icon_key(&it, &self.content)) {
            return Some(s);
        }
        // A pet egg: its rarity's design for its family, from the pet art, scaled up.
        if let Some(r) = it.egg_rarity() {
            let f = item::egg_family(g);
            let k = (r as usize).min(lw_shared::pet::RARITIES - 1) * lw_shared::pet::EGG_FAMILIES + f as usize;
            return Some(self.egg_icons[k].get_or_init(|| egg_icon(&self.sprites, r, f).unwrap_or_else(|| paint_icon(it, ICON_FIT, &self.content))));
        }
        Some(self.icons[it.id as usize].get_or_init(|| paint_icon(it, ICON_FIT, &self.content)))
    }

    /// A name over the world (a portal, a station, a monster): small white text with a black
    /// outline, centred on `cx`, its top at `y`.
    pub fn tag(&self, c: &mut lw_draw::gfx::Canvas, cx: i32, y: i32, s: &str, color: u32) {
        c.outlined(&self.tag, cx - self.tag.width(s) / 2, y, s, color);
    }

    /// An Untiered item's own picture, `def/<definition key>` (tools/import_unique_icons.py),
    /// when the atlas has one; other items share their family's `<Family>/<tier>` picture.
    pub fn def_icon_key(&self, g: item::Gear) -> Option<String> {
        if !item::item(g)?.untiered() {
            return None;
        }
        let key = format!("def/{}", item::def_key(item::def_id(g))?);
        self.icon_art.contains_key(&key).then_some(key)
    }

    /// Is there sheet art (not a tinted placeholder) under this icon key?
    pub fn has_raw_icon(&self, key: &str) -> bool {
        self.icon_raw.contains_key(key)
    }

    /// Is there any picture (art or a tinted placeholder) under this icon key?
    pub fn has_icon(&self, key: &str) -> bool {
        self.icon_art.contains_key(key)
    }

    /// A named icon that is not an item: "coin", "potion-hp", "potion-mp", "scroll", ...
    #[allow(dead_code)]
    pub fn named_icon(&self, key: &str) -> Option<&Sprite> {
        self.icon_raw.get(key)
    }
}
