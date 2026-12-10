//! Scenery: dead trees, graves, bones, flesh plants, broken masonry, scattered over the realm
//! by region (`lw_shared::zones`). Purely for looks: nothing here blocks or is sent by the
//! server. Where each prop stands is a hash of the map's seed and the tile, so every client
//! sees the same scenery in the same places.
//!
//! The art is in `content/sprites/decor`, made by `tools/import_decor.py`; its `index.json`
//! lists each prop and which props each region uses, and how thickly.

use crate::props::Prop;
use lw_shared::json::Json;
use lw_shared::terrain::*;
use lw_shared::zones::{THEMES, THEME_IDS};
use std::path::Path;

#[derive(Default)]
pub struct Decor {
    props: Vec<Prop>,
    /// For each region: one prop per this many open tiles, and which props.
    themes: Vec<(u32, Vec<usize>)>,
}

impl Decor {
    /// `dir` is the content pack's `sprites` folder. Missing art: no scenery.
    pub fn load(dir: &Path) -> Decor {
        let Some(index) = std::fs::read_to_string(dir.join("decor").join("index.json")).ok().and_then(|t| Json::parse(&t).ok()) else { return Decor::default() };
        let (Some(Json::Obj(list)), Some(themes)) = (index.get("props"), index.get("themes")) else { return Decor::default() };
        let mut names = Vec::new();
        let mut props = Vec::new();
        let table = index.get("props").unwrap();
        for (name, d) in list {
            let tiles = d.get("tiles").and_then(Json::num).unwrap_or(1.0) as f32;
            if let Some(p) = Prop::read(dir, table, name, tiles) {
                names.push(name.clone());
                props.push(p);
            }
        }
        let themes = (0..THEMES)
            .map(|t| {
                let Some(th) = themes.get(THEME_IDS[t]) else { return (0, Vec::new()) };
                let every = th.get("every").and_then(Json::num).unwrap_or(0.0) as u32;
                let list = th.get("props").map(Json::items).unwrap_or(&[]).iter().filter_map(|n| n.str()).filter_map(|n| names.iter().position(|m| m == n)).collect();
                (every, list)
            })
            .collect();
        Decor { props, themes }
    }

    pub fn rescale(&mut self, tile_px: i32) {
        for p in &mut self.props {
            p.rescale(tile_px);
        }
    }

    /// The prop standing on tile (x, y), if any, and where in the tile (in tiles, 0..1).
    pub fn at(&self, map: &Terrain, x: i32, y: i32) -> Option<(usize, f32, f32)> {
        if x < 1 || y < 1 || x >= map.island - 1 || y >= map.island - 1 {
            return None;
        }
        let theme = map.zones[(y * map.island + x) as usize] as usize;
        let (every, list) = self.themes.get(theme)?;
        if *every == 0 || list.is_empty() {
            return None;
        }
        let h = lw_shared::rng::mix(map.seed ^ 0xDEC0 ^ (x as u32 as u64) << 32 ^ y as u32 as u64);
        if (h % *every as u64) != 0 {
            return None;
        }
        // Open ground only, and never against a wall or on a road.
        let open = |t: u8| !matches!(t, OCEAN | SHALLOW | WALL | ROAD | LAVA | MARBLE | GLADE | DITCH | FLOOR);
        if !(y - 1..=y + 1).all(|yy| (x - 1..=x + 1).all(|xx| open(map.tile(xx, yy)))) {
            return None;
        }
        let k = list[((h >> 20) % list.len() as u64) as usize];
        Some((k, 0.25 + ((h >> 40) & 255) as f32 / 512.0, 0.4 + ((h >> 48) & 255) as f32 / 512.0))
    }

    pub fn draw(&self, c: &mut lw_draw::gfx::Canvas, k: usize, x: i32, y: i32, tile: f32) {
        if let Some(p) = self.props.get(k) {
            p.draw(c, 0, x, y, tile, 1.0, &lw_draw::gfx::Look::PLAIN);
        }
    }
}
