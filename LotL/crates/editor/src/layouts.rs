//! The Dungeons stage (EDIT-003, live editor step 2): edit a dungeon's layout overlay
//! (`lw_shared::layout`) on its generated map, offline. The map is carved exactly as the
//! server carves an opening (`Terrain::carve_styled` in an instance slot), the overlay is laid
//! with the game's own `Overlay::lay`, and `layout::check` says whether the game would take it
//! on that seed. Saving writes `content/layouts/<dungeon-id>.json` with the rest of the pack.

use crate::kit::*;
use crate::panels::{Edit, DUNGEONS};
use lw_draw::gfx::{Ground, GROUND_TEX};
use lw_kernel::dungeon::{DEN_AT, POCKET};
use lw_kernel::layout::{self, Anchor, At, Base, Laid, Overlay};
use lw_kernel::terrain::{Terrain, REALMS, WALL};
use std::path::Path;

/// What a left click does on the stage.
pub const TOOLS: [&str; 4] = ["Ground", "Place prop", "Clear scenery", "Move spawn"];
pub const GROUND: usize = 0;
pub const PROP: usize = 1;
pub const BARE: usize = 2;
pub const SPAWN: usize = 3;
pub const SIZES: [u8; 3] = [1, 3, 5];
/// How many seeds the coverage check tries.
pub const COVERAGE_SEEDS: u64 = 64;

/// The tools' settings, kept in the editor's state (`Edit::lt`).
#[derive(Default)]
pub struct Tools {
    pub tool: usize,
    /// Into `layout::KINDS`.
    pub kind: usize,
    /// Into the decor props' names.
    pub prop: usize,
    /// Into `SIZES`.
    pub size: usize,
    /// Count positions from the corner instead of the nearest anchor.
    pub corner: bool,
    pub seed: i64,
    /// The home picked up by Move spawn, waiting for where to put it.
    pub home: Option<u8>,
    /// Seeds (of `COVERAGE_SEEDS`) whose map takes the overlay, and the overlay and style it
    /// was worked out for.
    pub coverage: Option<(usize, Overlay, u8)>,
    /// Decor props by name (`sprites/decor/index.json`): every one, and each style's own.
    pub props: Vec<String>,
    pub style_props: Vec<Vec<String>>,
}

impl Tools {
    pub fn new(sprites: &Path) -> Tools {
        let (props, style_props) = decor(sprites);
        Tools { props, style_props, ..Tools::default() }
    }

    /// The prop names offered for a dungeon of `style`: its own scenery first, then the rest.
    pub fn prop_names(&self, style: u8) -> Vec<String> {
        let own = self.style_props.get(style as usize).cloned().unwrap_or_default();
        own.iter().cloned().chain(self.props.iter().filter(|p| !own.contains(p)).cloned()).collect()
    }
}

pub struct Mapper {
    texels: Vec<Vec<u32>>,
    warp: Vec<u32>,
    /// A small world, only for its instance slots: maps are carved here as the game does.
    terrain: Terrain,
    slot: usize,
}

/// The decor index's prop names, and each dungeon style's own list (`dungeon-<style>`).
/// The edits of dungeon `id`'s overlay, made empty first if it has none.
fn edits_of<'a>(e: &'a mut Edit, id: &str) -> &'a mut Vec<layout::Edit> {
    let c = &mut e.content;
    if !c.layouts.iter().any(|o| o.dungeon == id) {
        c.layouts.push(Overlay { dungeon: id.to_string(), edits: Vec::new() });
    }
    &mut c.layouts.iter_mut().find(|o| o.dungeon == id).expect("just made").edits
}

fn decor(sprites: &Path) -> (Vec<String>, Vec<Vec<String>>) {
    use lw_shared::json::Json;
    let Some(index) = std::fs::read_to_string(sprites.join("decor").join("index.json")).ok().and_then(|t| Json::parse(&t).ok()) else { return (Vec::new(), Vec::new()) };
    let all = match index.get("props") {
        Some(Json::Obj(kv)) => kv.iter().map(|(k, _)| k.clone()).collect(),
        _ => Vec::new(),
    };
    let styles = lw_shared::dens::STYLE_IDS
        .iter()
        .map(|s| index.get("themes").and_then(|t| t.get(&format!("dungeon-{s}"))).and_then(|t| t.get("props")).map(Json::items).unwrap_or(&[]).iter().filter_map(|n| n.str().map(str::to_string)).collect())
        .collect();
    (all, styles)
}

impl Mapper {
    pub fn new() -> Mapper {
        let (texels, warp) = lw_draw::ground::textures();
        let terrain = Terrain::generate(1, 240, &[]);
        Mapper { texels, warp, terrain, slot: REALMS + 1 }
    }

    /// The generated map of a dungeon in `style` for `seed`, in local tiles.
    pub fn base(&mut self, style: u8, seed: u64) -> Base {
        self.terrain.carve_styled(self.slot, seed, style);
        self.terrain.layout_base(self.slot).expect("an ordinary instance slot")
    }

    /// How many of `COVERAGE_SEEDS` seeds' maps take `o`.
    pub fn coverage(&mut self, style: u8, o: &Overlay) -> usize {
        (0..COVERAGE_SEEDS).filter(|&s| o.apply(&self.base(style, s * 7919 + 1)).is_ok()).count()
    }

    /// Draw the selected dungeon's map with its overlay laid on, and edit the overlay.
    pub fn stage(&mut self, ui: &mut Ui, e: &mut Edit, stage: (i32, i32, i32, i32)) {
        let Some(d) = e.content.dungeons.get(e.sel[DUNGEONS]).cloned() else { return };
        let title = format!("{}   tier {}   danger {}   layout {}   seed {}", d.name, d.tier, d.danger, lw_shared::dens::STYLE_IDS.get(d.style as usize).unwrap_or(&"?"), e.lt.seed);
        ui.c.label(ui.font, stage.0 + 12, stage.1 + 12, &title, SOFT);
        if d.legendary {
            ui.c.label(ui.font, stage.0 + 12, stage.1 + 36, "The Abyss's stages take no layout overlay yet.", MUTE);
            return;
        }
        let base = self.base(d.style, e.lt.seed as u64);
        let overlay = e.content.layouts.iter().find(|o| o.dungeon == d.id).cloned().unwrap_or(Overlay { dungeon: d.id.clone(), edits: Vec::new() });
        let laid = overlay.lay(&base);
        let verdict = layout::check(&laid.tiles, &base, &laid.homes);
        if e.lt.coverage.as_ref().is_none_or(|(_, o, st)| *o != overlay || *st != d.style) {
            e.lt.coverage = Some((self.coverage(d.style, &overlay), overlay.clone(), d.style));
        }

        let n = POCKET;
        let cell = ((stage.2 - 40) / n).min((stage.3 - 110) / n).clamp(6, 40);
        let (x0, y0) = (stage.0 + (stage.2 - n * cell) / 2, stage.1 + 60 + (stage.3 - 110 - n * cell) / 2);
        self.draw(ui, &base, &laid, (x0, y0), cell, e.lt.home);

        // The verdict, and what the coverage check found.
        let (msg, col) = match &verdict {
            Ok(()) if overlay.edits.is_empty() => ("No edits: players get the generated map.".to_string(), MUTE),
            Ok(()) => (format!("{} edits. This seed's map takes them.", overlay.edits.len()), LEAF),
            Err(why) => (format!("This seed's map refuses the overlay ({why}): players would get the plain map."), EMBER),
        };
        ui.c.label(ui.font, stage.0 + 12, stage.1 + 34, &msg, col);
        if let Some((ok, _, _)) = &e.lt.coverage {
            let col = if *ok as u64 == COVERAGE_SEEDS { LEAF } else { RESIN };
            ui.c.label(ui.font, stage.0 + stage.2 - 260, stage.1 + 34, &format!("Takes it on {ok} of {COVERAGE_SEEDS} seeds"), col);
        }
        let hint = match e.lt.tool {
            SPAWN if e.lt.home.is_some() => "Click where the picked spawn should stand   right button cancels",
            SPAWN => "Click a numbered spawn to pick it up   right button removes edits on a tile",
            _ => "Left button applies the tool   right button removes the edits on a tile   Ctrl+Z undoes",
        };
        ui.c.label(ui.font, stage.0 + 12, stage.1 + stage.3 - 26, hint, MUTE);

        // The tile under the mouse.
        let (mx, my) = ui.ev.mouse;
        let (tx, ty) = ((mx - x0).div_euclid(cell.max(1)), (my - y0).div_euclid(cell.max(1)));
        if mx < x0 || my < y0 || tx < 1 || ty < 1 || tx > n - 2 || ty > n - 2 || ui.st.busy() {
            return;
        }
        ui.c.outline(x0 + tx * cell, y0 + ty * cell, cell, cell, FROST);
        let (a, dx, dy) = if e.lt.corner { (Anchor::Corner, tx - DEN_AT, ty - DEN_AT) } else { Anchor::nearest(&base, (tx, ty)) };
        let kind = lw_kernel::terrain::TILE_NAMES[laid.tiles[(ty * n + tx) as usize] as usize];
        let from = match a {
            Anchor::Corner => "corner".to_string(),
            Anchor::Entrance => "entrance".to_string(),
            Anchor::Boss => "boss".to_string(),
            Anchor::Home(j) => format!("spawn {j}"),
        };
        let prop = laid.props.iter().find(|p| (p.0, p.1) == (tx, ty)).map_or(String::new(), |p| format!("   prop {}", p.2));
        ui.c.label(ui.font, stage.0 + 12, stage.1 + stage.3 - 48, &format!("({tx}, {ty})  {kind}   from {from} {dx:+}, {dy:+}{prop}"), SOFT);

        if ui.ev.rmb {
            if e.lt.home.take().is_none() && !overlay.edits.is_empty() {
                let before = overlay.edits.len();
                let list = edits_of(e, &d.id);
                list.retain(|ed| !ed.footprint(&base).is_some_and(|(a, b, c, d)| tx >= a && tx <= c && ty >= b && ty <= d));
                if list.len() != before {
                    ui.st.changed = true;
                }
            }
            return;
        }
        if !ui.ev.lmb {
            return;
        }
        let size = SIZES[e.lt.size.min(SIZES.len() - 1)];
        let half = size as i32 / 2;
        let at = At { from: a, x: dx - half, y: dy - half };
        let new = match e.lt.tool {
            GROUND => {
                let k = layout::KINDS[e.lt.kind.min(layout::KINDS.len() - 1)].1;
                let fp = (tx - half, ty - half, tx + half, ty + half);
                let same = (fp.1..=fp.3).all(|y| (fp.0..=fp.2).all(|x| !(1..=n - 2).contains(&x) || !(1..=n - 2).contains(&y) || laid.tiles[(y * n + x) as usize] == k));
                (!same).then_some(layout::Edit::Tile { at, w: size, h: size, kind: k })
            }
            PROP if ui.ev.click => {
                let names = e.lt.prop_names(d.style);
                names.get(e.lt.prop).filter(|p| laid.props.iter().all(|q| (q.0, q.1, &q.2) != (tx, ty, p))).map(|p| layout::Edit::Prop { at: At { from: a, x: dx, y: dy }, sprite: p.clone(), block: false })
            }
            BARE if ui.ev.click => Some(layout::Edit::Bare { at, w: size, h: size }),
            SPAWN if ui.ev.click => match e.lt.home.take() {
                None => {
                    e.lt.home = laid.homes.iter().position(|&h| (h.0 - tx).abs() <= 1 && (h.1 - ty).abs() <= 1).map(|j| j as u8);
                    None
                }
                Some(j) => {
                    // Anchored to anything but the home being moved, so it does not follow
                    // itself; one spawn edit a home.
                    let (a, dx, dy) = if e.lt.corner || a == Anchor::Home(j) { (Anchor::Corner, tx - DEN_AT, ty - DEN_AT) } else { (a, dx, dy) };
                    edits_of(e, &d.id).retain(|ed| !matches!(ed, layout::Edit::Spawn { home, .. } if *home == j));
                    Some(layout::Edit::Spawn { home: j, at: At { from: a, x: dx, y: dy } })
                }
            },
            _ => None,
        };
        if let Some(ed) = new {
            if edits_of(e, &d.id).len() >= layout::MAX_EDITS {
                e.say(format!("An overlay holds at most {} edits.", layout::MAX_EDITS), EMBER);
            } else {
                edits_of(e, &d.id).push(ed);
                ui.st.changed = true;
            }
        }
    }

    fn draw(&self, ui: &mut Ui, base: &Base, laid: &Laid, (x0, y0): (i32, i32), cell: i32, picked: Option<u8>) {
        let n = POCKET;
        let g = Ground { tiles: &laid.tiles, side: n, origin: (0, 0), texels: &self.texels, warp: &self.warp, drift: 0, bounds: (0, 0, n, n), outside: WALL };
        let t = GROUND_TEX as i32;
        for py in 0..n * cell {
            let row = (y0 + py) as usize;
            if row >= ui.c.h {
                break;
            }
            for px in 0..n * cell {
                let col = (x0 + px) as usize;
                if col < ui.c.w {
                    ui.c.px[row * ui.c.w + col] = g.color(px * t / cell, py * t / cell);
                }
            }
        }
        let at = |(x, y): (i32, i32)| (x0 + x * cell, y0 + y * cell);
        // Tiles an edit changed, faintly marked; scenery-free ground hatched.
        for y in 0..n {
            for x in 0..n {
                let k = (y * n + x) as usize;
                let (sx, sy) = at((x, y));
                if laid.tiles[k] != base.tiles[k] {
                    ui.c.shade(sx, sy, cell, cell, ACCENT, 40);
                }
                if laid.bare.iter().any(|&(a, b, c, d)| x >= a && x <= c && y >= b && y <= d) && (x + y) % 2 == 0 {
                    ui.c.shade(sx, sy, cell, cell, 0x000000, 70);
                }
            }
        }
        // The residents' way through, as dots.
        for w in base.path.windows(2) {
            let ((ax, ay), (bx, by)) = (w[0], w[1]);
            let steps = (bx - ax).abs().max((by - ay).abs()).max(1) * 2;
            for s in 0..=steps {
                let (fx, fy) = (ax * cell * 2 * steps + (bx - ax) * cell * 2 * s, ay * cell * 2 * steps + (by - ay) * cell * 2 * s);
                let (px, py) = (x0 + fx / (2 * steps) + cell / 2, y0 + fy / (2 * steps) + cell / 2);
                ui.c.fill(px - 1, py - 1, 3, 3, 0x7FD8FF);
            }
        }
        let mark = |ui: &mut Ui, p: (i32, i32), color: u32, text: &str| {
            let (sx, sy) = at(p);
            ui.c.outline(sx, sy, cell, cell, color);
            ui.c.outline(sx + 1, sy + 1, cell - 2, cell - 2, color);
            // Numbers fit in the box; words go above it.
            if text.len() <= 2 {
                ui.c.outlined(ui.font, sx + (cell - ui.font.width(text)) / 2, sy + (cell - 14) / 2, text, color);
            } else {
                ui.c.outlined(ui.font, sx + (cell - ui.font.width(text)) / 2, sy - 16, text, color);
            }
        };
        for &(x, y, ref name) in &laid.props {
            let (sx, sy) = at((x, y));
            ui.c.fill(sx + cell / 3, sy + cell / 3, cell / 3 + 1, cell / 3 + 1, 0xC77DFF);
            let _ = name;
        }
        for (j, (&h, &g)) in laid.homes.iter().zip(&base.homes).enumerate() {
            if h != g {
                let (gx, gy) = at(g);
                ui.c.shade(gx + cell / 4, gy + cell / 4, cell / 2, cell / 2, 0xFF9A3A, 90);
            }
            mark(ui, h, if picked == Some(j as u8) { FROST } else { 0xFF9A3A }, &j.to_string());
        }
        mark(ui, base.entrance, LEAF, "In");
        mark(ui, base.boss, EMBER, "Boss");
    }
}
