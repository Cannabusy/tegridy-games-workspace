//! Layout overlays (EDIT-002, `docs/design-live-editor-and-fx.md` Part A step 1): hand edits
//! laid over a dungeon's generated map. The generator stays: every opening still gets a fresh
//! map from its seed, and then the dungeon's overlay, if it has one, is applied to it in order.
//!
//! An overlay is `content/layouts/<dungeon-id>.json`:
//!
//! ```json
//! { "dungeon": "bear-den", "edits": [
//!   { "op": "tile", "kind": "lava", "from": "entrance", "x": 2, "y": -3, "w": 3, "h": 1 },
//!   { "op": "prop", "sprite": "bones-1", "from": "boss", "x": 4, "y": 0 },
//!   { "op": "prop", "remove": true, "from": "corner", "x": 10, "y": 10, "w": 4, "h": 4 },
//!   { "op": "spawn", "home": 3, "from": "boss", "x": -5, "y": 6 } ] }
//! ```
//!
//! - `tile` sets ground over a rectangle (a texture swap is a kind swap; walls and lava block).
//! - `prop` places one scenery prop (by its name in `sprites/decor/index.json`) on a tile, or
//!   with `"remove": true` clears a rectangle of scattered and placed scenery. Props are looks
//!   only: they never block. Blocking scenery is a `tile` of wall or lava.
//! - `spawn` moves minion home `home` (0..`MINIONS` in a dungeon, every home of the Abyss) of
//!   the dungeon's existing enemy groups. No enemy kinds are added and the boss keeps its hall.
//!
//! Every position is `from` an anchor of the generated map (`corner`, the local tile grid's
//! top-left; `entrance`; `boss`; `home-N`) plus `x`, `y` tiles, so an edit follows the room it
//! was made in when the seed changes. Rectangles are clipped to the slot's inside: its outer
//! ring stays rock, so instances stay sealed from each other. After the edits, the map must
//! still work: entrance, boss and every home on open ground, the boss reachable from the
//! entrance (homes under a new wall step to the nearest open tile).
//! When it does not (a seed put a room where an edit walls it off), that opening gets the plain
//! generated map: the overlay applies whole or not at all, the same on server and client.
//!
//! The overlays are part of the content hash; a pack without any hashes exactly as before.
//! A dungeon grows by painting ground into the rock round its generated map (DUNG-001: slots
//! are `POCKET` tiles, the map `DEN_SIDE`). The Abyss takes an overlay too (EDIT-008, under its
//! first stage's dungeon id): its map is its whole slot, `corner` is the slot's corner, its
//! stage gates are left as generated (no edit lands on them), every stage boss must stay
//! reachable with the gates counted open, and `home-N`/`spawn` reach all of its homes.

use crate::dungeon::{DEN_AT, POCKET};

/// The farthest an edit's offset or size reaches, in tiles: the Abyss's map is up to 232 tiles.
pub const SPAN: i32 = 255;
use crate::json::Json;
use crate::terrain::*;

/// The folder of a content pack the overlays live in.
pub const DIR: &str = "layouts";
/// Size limits: edits per overlay, and placed props per map.
pub const MAX_EDITS: usize = 4096;
pub const MAX_PROPS: usize = 512;
const MAX_NAME: usize = 48;

/// Ground kinds an edit may lay, by id. Not the sea, shallows, roads, the ditch, Pocket Dim's
/// marble or safe-zone glade: those carry rules of their own outside dungeons.
pub const KINDS: [(&str, u8); 14] = [
    ("wall", WALL),
    ("floor", FLOOR),
    ("stone", ROCK),
    ("sand", SAND),
    ("grass", GRASS),
    ("forest", FOREST),
    ("swamp", SWAMP),
    ("snow", SNOW),
    ("concrete", CONCRETE),
    ("dirt", DIRT),
    ("ash", ASH),
    ("lava", LAVA),
    ("cursed", CURSED),
    ("rubble", RUBBLE),
];

pub fn kind_id(kind: u8) -> Option<&'static str> {
    KINDS.iter().find(|(_, k)| *k == kind).map(|(id, _)| *id)
}

/// What an edit's position is counted from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Anchor {
    Corner,
    Entrance,
    Boss,
    Home(u8),
}

impl Anchor {
    fn id(self) -> String {
        match self {
            Anchor::Corner => "corner".into(),
            Anchor::Entrance => "entrance".into(),
            Anchor::Boss => "boss".into(),
            Anchor::Home(n) => format!("home-{n}"),
        }
    }

    fn parse(s: &str) -> Option<Anchor> {
        Some(match s {
            "corner" => Anchor::Corner,
            "entrance" => Anchor::Entrance,
            "boss" => Anchor::Boss,
            _ => Anchor::Home(s.strip_prefix("home-")?.parse().ok()?),
        })
    }
}

/// A tile position: `from` an anchor, plus `x`, `y` tiles.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct At {
    pub from: Anchor,
    pub x: i32,
    pub y: i32,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Edit {
    /// Lay `kind` over `w` x `h` tiles from `at`.
    Tile { at: At, w: u8, h: u8, kind: u8 },
    /// Put scenery prop `sprite` on the tile at `at`. A `block`ing prop (a crate, a pillar)
    /// stops walking and shots like rock: its tile is laid as `WALL` and the ground it stood
    /// on is kept in `Laid::solid` for drawing.
    Prop { at: At, sprite: String, block: bool },
    /// No scenery over `w` x `h` tiles from `at` (neither scattered nor placed before).
    Bare { at: At, w: u8, h: u8 },
    /// Minion home `home` stands at `at`.
    Spawn { home: u8, at: At },
}

/// One dungeon's overlay: its id in world.json and its edits, applied in order.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Overlay {
    pub dungeon: String,
    pub edits: Vec<Edit>,
}

/// The generated map an overlay is laid on, in the slot's local tiles (0..`w`, 0..`h`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Base {
    /// `w` x `h`, row by row: `POCKET` square for a dungeon, the whole slot for the Abyss.
    pub tiles: Vec<u8>,
    pub w: i32,
    pub h: i32,
    /// Where `corner` stands: the generated map's corner (`DEN_AT` in) for a dungeon, the
    /// slot's for the Abyss.
    pub origin: (i32, i32),
    /// The Abyss's stage gates (x0, y0, x1, y1, inclusive), shut as generated: no edit lands
    /// on them, and the way through counts them open.
    pub gates: Vec<(i32, i32, i32, i32)>,
    /// Homes that must stay reachable from the entrance (the Abyss's stage bosses).
    pub must_reach: Vec<usize>,
    pub entrance: (i32, i32),
    pub boss: (i32, i32),
    pub homes: Vec<(i32, i32)>,
    /// The way through, tile by tile corner points (`Pocket::path`).
    pub path: Vec<(i32, i32)>,
}

impl Base {
    /// An ordinary dungeon's base: `POCKET` square, `corner` at `DEN_AT`, no gates.
    pub fn den(tiles: Vec<u8>, entrance: (i32, i32), boss: (i32, i32), homes: Vec<(i32, i32)>, path: Vec<(i32, i32)>) -> Base {
        Base { tiles, w: POCKET, h: POCKET, origin: (DEN_AT, DEN_AT), gates: Vec::new(), must_reach: Vec::new(), entrance, boss, homes, path }
    }

    fn in_gate(&self, (x, y): (i32, i32)) -> bool {
        self.gates.iter().any(|&(x0, y0, x1, y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)
    }
}

/// The map with the overlay laid on.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Laid {
    pub tiles: Vec<u8>,
    pub homes: Vec<(i32, i32)>,
    /// Placed props (x, y, name), sorted by (y, x), one a tile.
    pub props: Vec<(i32, i32, String)>,
    /// Rectangles (x0, y0, x1, y1, inclusive) with no scattered scenery.
    pub bare: Vec<(i32, i32, i32, i32)>,
    /// Tiles under blocking props (x, y, the ground drawn there), sorted by (y, x): laid as
    /// `WALL` in `tiles`.
    pub solid: Vec<(i32, i32, u8)>,
}

fn int(o: &Json, key: &str, default: Option<i64>, range: (i64, i64)) -> Result<i64, String> {
    let v = match o.get(key) {
        None => default.ok_or_else(|| format!("needs \"{key}\""))?,
        Some(j) => j.num().filter(|n| n.fract() == 0.0).ok_or_else(|| format!("\"{key}\" must be a whole number"))? as i64,
    };
    if v < range.0 || v > range.1 {
        return Err(format!("\"{key}\" must be {} to {}", range.0, range.1));
    }
    Ok(v)
}

fn name_ok(s: &str) -> bool {
    !s.is_empty() && s.len() <= MAX_NAME && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Overlay {
    /// Read an overlay file's text. `MINIONS`, kinds, names and sizes are checked here; that
    /// the dungeon exists is the pack's check (`Content::link`).
    pub fn parse(text: &str) -> Result<Overlay, String> {
        let doc = Json::parse(text)?;
        let dungeon = doc.get("dungeon").and_then(Json::str).filter(|s| name_ok(s)).ok_or("needs \"dungeon\" (its id in world.json)")?.to_string();
        let list = doc.get("edits").map(Json::items).unwrap_or(&[]);
        if list.len() > MAX_EDITS {
            return Err(format!("at most {MAX_EDITS} edits"));
        }
        let mut edits = Vec::with_capacity(list.len());
        for (i, e) in list.iter().enumerate() {
            edits.push(Self::edit(e).map_err(|m| format!("edit {}: {m}", i + 1))?);
        }
        if edits.iter().filter(|e| matches!(e, Edit::Prop { .. })).count() > MAX_PROPS {
            return Err(format!("at most {MAX_PROPS} placed props"));
        }
        Ok(Overlay { dungeon, edits })
    }

    fn edit(e: &Json) -> Result<Edit, String> {
        let from = match e.get("from").and_then(Json::str) {
            None => Anchor::Corner,
            Some(s) => Anchor::parse(s).ok_or("\"from\" must be corner, entrance, boss or home-N (N 0 to 255)")?,
        };
        let span = SPAN as i64;
        let at = At { from, x: int(e, "x", Some(0), (-span, span))? as i32, y: int(e, "y", Some(0), (-span, span))? as i32 };
        let size = |e: &Json| -> Result<(u8, u8), String> { Ok((int(e, "w", Some(1), (1, span))? as u8, int(e, "h", Some(1), (1, span))? as u8)) };
        match e.get("op").and_then(Json::str) {
            Some("tile") => {
                let k = e.get("kind").and_then(Json::str).unwrap_or("");
                let kind = KINDS.iter().find(|(id, _)| *id == k).map(|(_, t)| *t).ok_or_else(|| format!("\"kind\" \"{k}\" is not one of {:?}", KINDS.map(|(id, _)| id)))?;
                let (w, h) = size(e)?;
                Ok(Edit::Tile { at, w, h, kind })
            }
            Some("prop") if e.get("remove").and_then(Json::bool) == Some(true) => {
                let (w, h) = size(e)?;
                Ok(Edit::Bare { at, w, h })
            }
            Some("prop") => {
                let sprite = e.get("sprite").and_then(Json::str).filter(|s| name_ok(s)).ok_or("needs \"sprite\" (a prop's name in sprites/decor/index.json)")?;
                Ok(Edit::Prop { at, sprite: sprite.to_string(), block: e.get("block").and_then(Json::bool) == Some(true) })
            }
            Some("spawn") => Ok(Edit::Spawn { home: int(e, "home", None, (0, 255))? as u8, at }),
            Some("grow") => Err("\"grow\" is not an op: paint ground into the rock round the map to grow it (slots are 64 tiles, the generated map 40)".into()),
            _ => Err("\"op\" must be tile, prop or spawn".into()),
        }
    }

    /// The file's text, in the shape `parse` reads.
    pub fn to_json(&self) -> Json {
        let s = |t: &str| Json::Str(t.to_string());
        let n = |v: i32| Json::Num(v as f64);
        let pos = |f: &mut Vec<(String, Json)>, at: &At| {
            if at.from != Anchor::Corner {
                f.push(("from".into(), s(&at.from.id())));
            }
            f.push(("x".into(), n(at.x)));
            f.push(("y".into(), n(at.y)));
        };
        let size = |f: &mut Vec<(String, Json)>, w: u8, h: u8| {
            if w != 1 || h != 1 {
                f.push(("w".into(), n(w as i32)));
                f.push(("h".into(), n(h as i32)));
            }
        };
        let edits = self
            .edits
            .iter()
            .map(|e| {
                let mut f: Vec<(String, Json)> = Vec::new();
                match e {
                    Edit::Tile { at, w, h, kind } => {
                        f.push(("op".into(), s("tile")));
                        f.push(("kind".into(), s(kind_id(*kind).unwrap_or("floor"))));
                        pos(&mut f, at);
                        size(&mut f, *w, *h);
                    }
                    Edit::Prop { at, sprite, block } => {
                        f.push(("op".into(), s("prop")));
                        f.push(("sprite".into(), s(sprite)));
                        pos(&mut f, at);
                        if *block {
                            f.push(("block".into(), Json::Bool(true)));
                        }
                    }
                    Edit::Bare { at, w, h } => {
                        f.push(("op".into(), s("prop")));
                        f.push(("remove".into(), Json::Bool(true)));
                        pos(&mut f, at);
                        size(&mut f, *w, *h);
                    }
                    Edit::Spawn { home, at } => {
                        f.push(("op".into(), s("spawn")));
                        f.push(("home".into(), n(*home as i32)));
                        pos(&mut f, at);
                    }
                }
                Json::Obj(f)
            })
            .collect();
        Json::Obj(vec![("dungeon".into(), s(&self.dungeon)), ("edits".into(), Json::Arr(edits))])
    }

    /// Lay the overlay on a generated map, or say why that map cannot take it.
    pub fn apply(&self, base: &Base) -> Result<Laid, String> {
        let laid = self.lay(base);
        check(&laid.tiles, base, &laid.homes)?;
        Ok(laid)
    }

    /// Lay the overlay without checking that the map still works (the editor shows this,
    /// with `check`'s verdict beside it; the game only ever uses `apply`).
    pub fn lay(&self, base: &Base) -> Laid {
        let n = base.w;
        let mut laid = Laid { tiles: base.tiles.clone(), homes: base.homes.clone(), props: Vec::new(), bare: Vec::new(), solid: Vec::new() };
        // Which placed props block (x, y), alongside `laid.props`.
        let mut blocking: Vec<(i32, i32)> = Vec::new();
        let inside = |(x, y): (i32, i32)| x >= 1 && y >= 1 && x <= base.w - 2 && y <= base.h - 2;
        for e in &self.edits {
            let fp = e.footprint(base);
            match e {
                Edit::Tile { kind, .. } => {
                    if let Some((x0, y0, x1, y1)) = fp {
                        for y in y0..=y1 {
                            for x in x0..=x1 {
                                laid.tiles[(y * n + x) as usize] = *kind;
                            }
                        }
                    }
                }
                Edit::Prop { sprite, block, .. } => {
                    if let Some((x, y, _, _)) = fp {
                        laid.props.retain(|(px, py, _)| (*px, *py) != (x, y));
                        laid.props.push((x, y, sprite.clone()));
                        blocking.retain(|&p| p != (x, y));
                        if *block {
                            blocking.push((x, y));
                        }
                    }
                }
                Edit::Bare { .. } => {
                    if let Some(r @ (x0, y0, x1, y1)) = fp {
                        let gone = |x: i32, y: i32| x >= x0 && x <= x1 && y >= y0 && y <= y1;
                        laid.props.retain(|(x, y, _)| !gone(*x, *y));
                        blocking.retain(|&(x, y)| !gone(x, y));
                        laid.bare.push(r);
                    }
                }
                Edit::Spawn { home, .. } => {
                    if let (Some((x, y, _, _)), Some(slot)) = (fp.filter(|&(x, y, _, _)| inside((x, y))), laid.homes.get_mut(*home as usize)) {
                        *slot = (x, y);
                    }
                }
            }
        }
        // The Abyss's gates stay as generated: shut until their stage boss falls, with nothing
        // standing in them (an edit there would open the way early or wall it for good).
        if !base.gates.is_empty() {
            for &(x0, y0, x1, y1) in &base.gates {
                for y in y0.max(0)..=y1.min(base.h - 1) {
                    for x in x0.max(0)..=x1.min(base.w - 1) {
                        laid.tiles[(y * n + x) as usize] = base.tiles[(y * n + x) as usize];
                    }
                }
            }
            laid.props.retain(|&(x, y, _)| !base.in_gate((x, y)));
            blocking.retain(|&p| !base.in_gate(p));
        }
        laid.props.sort_by_key(|&(x, y, _)| (y, x));
        // Blocking props stand like rock on whatever ground the edits left (rock stays rock).
        blocking.sort_by_key(|&(x, y)| (y, x));
        for (x, y) in blocking {
            let t = &mut laid.tiles[(y * n + x) as usize];
            if !blocked(*t) {
                laid.solid.push((x, y, *t));
                *t = WALL;
            }
        }
        // A home under a new wall (or moved onto one) steps to the nearest open tile, so walls
        // can be drawn freely round the rooms (Austin 2026-12-16: redesign by hand).
        for j in 0..laid.homes.len() {
            if blocked(laid.tiles[(laid.homes[j].1 * n + laid.homes[j].0) as usize]) {
                if let Some(q) = nearest_open(&laid.tiles, (base.w, base.h), laid.homes[j]) {
                    laid.homes[j] = q;
                }
            }
        }
        laid
    }

    /// Add `e` as the newest edit, dropping the earlier edits it wholly covers from the same
    /// anchor (so on every seed): painting the same tiles again and again, as the live editor
    /// does a tile at a time, never piles up edits.
    pub fn push(&mut self, e: Edit) {
        let rect = |o: &Edit| {
            let at = o.at();
            let (w, h) = match o {
                Edit::Tile { w, h, .. } | Edit::Bare { w, h, .. } => (*w as i32, *h as i32),
                _ => (1, 1),
            };
            (at.from, at.x, at.y, at.x + w - 1, at.y + h - 1)
        };
        let (from, x0, y0, x1, y1) = rect(&e);
        let covered = |o: &Edit| {
            let (f, a0, b0, a1, b1) = rect(o);
            f == from && a0 >= x0 && b0 >= y0 && a1 <= x1 && b1 <= y1
        };
        match &e {
            Edit::Tile { .. } => self.edits.retain(|o| !(matches!(o, Edit::Tile { .. }) && covered(o))),
            Edit::Bare { .. } | Edit::Prop { .. } => self.edits.retain(|o| !(matches!(o, Edit::Prop { .. }) && covered(o))),
            Edit::Spawn { home, .. } => self.edits.retain(|o| !matches!(o, Edit::Spawn { home: h, .. } if h == home)),
        }
        self.edits.push(e);
    }
}

/// The open tile nearest `p` (ring by ring, in a fixed order), inside the rock ring of a
/// `w` x `h` map.
pub fn nearest_open(tiles: &[u8], (w, h): (i32, i32), p: (i32, i32)) -> Option<(i32, i32)> {
    let n = w;
    for r in 1..w.max(h) {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let (x, y) = (p.0 + dx, p.1 + dy);
                if x >= 1 && y >= 1 && x <= w - 2 && y <= h - 2 && !blocked(tiles[(y * n + x) as usize]) {
                    return Some((x, y));
                }
            }
        }
    }
    None
}

impl Anchor {
    /// Where this anchor stands on a generated map. Homes are the generated ones, so moving
    /// a home never moves edits made from it.
    pub fn resolve(self, base: &Base) -> Option<(i32, i32)> {
        match self {
            // The generated map's corner (not the slot's: edits saved before slots grew to
            // `POCKET` 64 stay where they were); the Abyss's is its slot's.
            Anchor::Corner => Some(base.origin),
            Anchor::Entrance => Some(base.entrance),
            Anchor::Boss => Some(base.boss),
            Anchor::Home(j) => base.homes.get(j as usize).copied(),
        }
    }

    /// The anchor nearest tile `p` (entrance, boss, then homes in order on a tie), for an
    /// edit made there to follow that room when the seed changes.
    pub fn nearest(base: &Base, p: (i32, i32)) -> (Anchor, i32, i32) {
        let mut best = (Anchor::Corner, i32::MAX);
        let all = [Anchor::Entrance, Anchor::Boss].into_iter().chain((0..base.homes.len().min(256) as u16).map(|j| Anchor::Home(j as u8)));
        for a in all {
            if let Some((x, y)) = a.resolve(base) {
                let d = (p.0 - x).abs().max((p.1 - y).abs());
                if d < best.1 {
                    best = (a, d);
                }
            }
        }
        let (ax, ay) = best.0.resolve(base).unwrap_or((0, 0));
        (best.0, p.0 - ax, p.1 - ay)
    }
}

/// A realm place as lines: its rows (camps marked `M`), then its props and bare areas
/// (`PoiDef::extra_lines`). The wire form (`S_PLACE`) and the file form's content.
pub fn place_lines(d: &PoiDef) -> Vec<String> {
    d.rows().into_iter().chain(d.extra_lines()).collect()
}

/// Read `place_lines` over the content pack's place `base`: the same size, the rest from
/// the lines.
pub fn read_place_lines(base: &PoiDef, lines: &[&str]) -> Result<PoiDef, String> {
    let h = base.h as usize;
    if lines.len() < h {
        return Err(format!("{} rows, the place has {h}", lines.len()));
    }
    let mut d = base.clone();
    d.set_rows(&lines[..h])?;
    if (d.w, d.h) != (base.w, base.h) {
        return Err(format!("{}x{} is not the place's size ({}x{})", d.w, d.h, base.w, base.h));
    }
    (d.props, d.bare) = (Vec::new(), Vec::new());
    for l in &lines[h..] {
        d.read_extra(l)?;
    }
    Ok(d)
}

/// A realm place's live state as a file (EDIT-009/010): `{"id", "rows": [...], "extra": [...]}`.
pub fn place_json(d: &PoiDef) -> String {
    let rows = d.rows().into_iter().map(Json::Str).collect();
    let mut f = vec![("id".into(), Json::Str(d.id.clone())), ("rows".into(), Json::Arr(rows))];
    let extra = d.extra_lines();
    if !extra.is_empty() {
        f.push(("extra".into(), Json::Arr(extra.into_iter().map(Json::Str).collect())));
    }
    Json::Obj(f).write()
}

/// Read a live place file over the content pack's place of that id.
pub fn read_place(text: &str, base: &PoiDef) -> Result<PoiDef, String> {
    let j = Json::parse(text)?;
    if j.get("id").and_then(Json::str) != Some(base.id.as_str()) {
        return Err("the file names another place".into());
    }
    let lines: Vec<&str> = j.get("rows").ok_or("needs \"rows\"")?.items().iter().chain(j.get("extra").map(Json::items).unwrap_or(&[])).filter_map(Json::str).collect();
    read_place_lines(base, &lines)
}

/// The cells of place `d` nobody can walk to from its edge (walls, deep water and lava,
/// solid props block; cells that keep the realm's ground count as open).
fn sealed(d: &PoiDef) -> Vec<bool> {
    let (w, h) = (d.w as i32, d.h as i32);
    let open = |x: i32, y: i32| !d.solid_at(x, y) && (d.cell(x, y) == POI_KEEP || !blocked(d.cell(x, y)));
    let mut seen = vec![false; (w * h) as usize];
    let mut todo: Vec<(i32, i32)> = (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).filter(|&(x, y)| (x == 0 || y == 0 || x == w - 1 || y == h - 1) && open(x, y)).collect();
    for &(x, y) in &todo {
        seen[(y * w + x) as usize] = true;
    }
    while let Some((x, y)) = todo.pop() {
        for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if nx >= 0 && ny >= 0 && nx < w && ny < h && !seen[(ny * w + nx) as usize] && open(nx, ny) {
                seen[(ny * w + nx) as usize] = true;
                todo.push((nx, ny));
            }
        }
    }
    (0..h).flat_map(|y| (0..w).map(move |x| (x, y))).map(|(x, y)| open(x, y) && !seen[(y * w + x) as usize]).collect()
}

/// May place `before` become `after` (EDIT-010)? No open ground that could be walked to from
/// the edge is shut off (nobody is walled in, no way through is cut, nothing sealed to shoot
/// out of), every camp stays on open ground that can be reached, and the camps stay as many.
pub fn check_place(before: &PoiDef, after: &PoiDef) -> Result<(), String> {
    if after.camps.len() != before.camps.len() {
        return Err("a place keeps its number of camps".into());
    }
    let (was, now) = (sealed(before), sealed(after));
    if let Some(i) = (0..now.len()).find(|&i| now[i] && !was[i]) {
        return Err(format!("that would shut off ground at {},{} from the way in", i % after.w as usize, i / after.w as usize));
    }
    for (j, &(cx, cy)) in after.camps.iter().enumerate() {
        let (x, y) = (cx as i32, cy as i32);
        if after.solid_at(x, y) || blocked(after.ground(x, y, DIRT)) || now[(y * after.w as i32 + x) as usize] {
            return Err(format!("camp {j} at {cx},{cy} must stand on open ground that can be reached"));
        }
    }
    // Camps never gather into one spot (no stacked spawns to farm, REV-079): two camps stand at
    // least `CAMP_GAP` tiles apart, unless the place already had them closer and this edit
    // brings them no nearer.
    let gap = |c: &[(u8, u8)], a: usize, b: usize| (c[a].0 as i32 - c[b].0 as i32).abs().max((c[a].1 as i32 - c[b].1 as i32).abs());
    for a in 0..after.camps.len() {
        for b in a + 1..after.camps.len() {
            let d = gap(&after.camps, a, b);
            if d < CAMP_GAP && d < gap(&before.camps, a, b) {
                return Err(format!("camps {a} and {b} would stand {d} tiles apart; keep them at least {CAMP_GAP}"));
            }
        }
    }
    Ok(())
}

/// The fewest tiles (on either axis) between two camps of a realm place after a live edit.
pub const CAMP_GAP: i32 = 4;

/// EDIT-009/010: one live edit to a realm prefab (a place the generator scatters), as the
/// admin's palette sends it, from the place's corner:
/// - `tile <kind|keep> corner x y w h`: ground or walls (`keep`: the realm's own ground);
/// - `prop <sprite> corner x y [block]`: a prop on that cell (one a cell; `block`: solid);
/// - `bare corner x y w h`: takes placed props off those cells and hides the realm's own
///   scattered scenery there;
/// - `spawn <camp> corner x y`: moves one of its monster camps (never adds one).
///
/// Then `check_place`. A camp's own tile is never repainted (the rows mark camps, not their
/// ground), and a camp moved takes dirt under it (as `M` reads).
pub fn edit_place(d: &PoiDef, line: &str) -> Result<PoiDef, String> {
    let w: Vec<&str> = line.split_whitespace().collect();
    let num = |i: usize| w.get(i).and_then(|v| v.parse::<i32>().ok()).filter(|v| (-SPAN..=SPAN).contains(v)).ok_or(format!("word {} must be a number", i + 1));
    let on = |x: i32, y: i32| x >= 0 && y >= 0 && x < d.w as i32 && y < d.h as i32;
    let mut out = d.clone();
    match (w.first().copied(), w.len()) {
        (Some("tile"), 7) if w[2] == "corner" => {
            let kind = if w[1] == "keep" { POI_KEEP } else { KINDS.iter().find(|(id, _)| *id == w[1]).map(|(_, k)| *k).ok_or("unknown ground kind")? };
            let (x, y, ew, eh) = (num(3)?, num(4)?, num(5)?, num(6)?);
            let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + ew - 1).min(d.w as i32 - 1), (y + eh - 1).min(d.h as i32 - 1));
            if ew < 1 || eh < 1 || x0 > x1 || y0 > y1 {
                return Err("that is outside the place".into());
            }
            for yy in y0..=y1 {
                for xx in x0..=x1 {
                    if !d.camps.contains(&(xx as u8, yy as u8)) {
                        out.cells[(yy * d.w as i32 + xx) as usize] = kind;
                    }
                }
            }
        }
        (Some("prop"), 5 | 6) if w[2] == "corner" && (w.len() == 5 || w[5] == "block") => {
            let (x, y) = (num(3)?, num(4)?);
            if !on(x, y) {
                return Err("that is outside the place".into());
            }
            if !sprite_ok(w[1]) {
                return Err("a prop's name is letters, digits, - and _".into());
            }
            if d.cell(x, y) != POI_KEEP && blocked(d.cell(x, y)) {
                return Err("a prop stands on open ground, not in a wall".into());
            }
            out.props.retain(|p| (p.x as i32, p.y as i32) != (x, y));
            if out.props.len() >= PLACE_MAX_PROPS {
                return Err(format!("a place holds at most {PLACE_MAX_PROPS} props"));
            }
            out.props.push(PlaceProp { x: x as u8, y: y as u8, sprite: w[1].to_string(), block: w.len() == 6 });
        }
        (Some("bare"), 6) if w[1] == "corner" => {
            let (x, y, ew, eh) = (num(2)?, num(3)?, num(4)?, num(5)?);
            let (x0, y0, x1, y1) = (x.max(0), y.max(0), (x + ew - 1).min(d.w as i32 - 1), (y + eh - 1).min(d.h as i32 - 1));
            if ew < 1 || eh < 1 || x0 > x1 || y0 > y1 {
                return Err("that is outside the place".into());
            }
            out.props.retain(|p| !((x0..=x1).contains(&(p.x as i32)) && (y0..=y1).contains(&(p.y as i32))));
            let r = (x0 as u8, y0 as u8, (x1 - x0 + 1) as u8, (y1 - y0 + 1) as u8);
            let covered = out.bare.iter().any(|&(bx, by, bw, bh)| bx <= r.0 && by <= r.1 && bx + bw >= r.0 + r.2 && by + bh >= r.1 + r.3);
            if !covered {
                if out.bare.len() >= PLACE_MAX_BARE {
                    return Err(format!("a place holds at most {PLACE_MAX_BARE} bare areas"));
                }
                out.bare.push(r);
            }
        }
        (Some("spawn"), 5) if w[2] == "corner" => {
            let j = w[1].parse::<usize>().ok().filter(|&j| j < d.camps.len()).ok_or("no such camp in this place")?;
            let (x, y) = (num(3)?, num(4)?);
            if !on(x, y) {
                return Err("that is outside the place".into());
            }
            if d.camps.iter().enumerate().any(|(k, &c)| k != j && c == (x as u8, y as u8)) {
                return Err("another camp stands there".into());
            }
            if d.cell(x, y) != POI_KEEP && blocked(d.cell(x, y)) {
                return Err("a camp stands on open ground".into());
            }
            out.camps[j] = (x as u8, y as u8);
            out.cells[(y * d.w as i32 + x) as usize] = DIRT;
        }
        _ => return Err("a place edit is tile, prop, bare or spawn, from the corner".into()),
    }
    check_place(d, &out)?;
    Ok(out)
}

impl Edit {
    /// The edit as one short line (the live editor sends edits this way, one admin request
    /// each): `tile <kind> <from> <x> <y> <w> <h>`, `prop <sprite> <from> <x> <y> [block]`,
    /// `bare <from> <x> <y> <w> <h>`, `spawn <home> <from> <x> <y>`. At most 80 bytes.
    pub fn to_line(&self) -> String {
        let p = |at: &At| format!("{} {} {}", at.from.id(), at.x, at.y);
        match self {
            Edit::Tile { at, w, h, kind } => format!("tile {} {} {w} {h}", kind_id(*kind).unwrap_or("floor"), p(at)),
            Edit::Prop { at, sprite, block } => format!("prop {sprite} {}{}", p(at), if *block { " block" } else { "" }),
            Edit::Bare { at, w, h } => format!("bare {} {w} {h}", p(at)),
            Edit::Spawn { home, at } => format!("spawn {home} {}", p(at)),
        }
    }

    /// Read `to_line`'s form, with the same checks as the file.
    pub fn from_line(line: &str) -> Result<Edit, String> {
        let w: Vec<&str> = line.split_whitespace().collect();
        let num = |i: usize, lo: i64, hi: i64| -> Result<i64, String> { w.get(i).and_then(|v| v.parse::<i64>().ok()).filter(|v| (lo..=hi).contains(v)).ok_or_else(|| format!("word {} must be a number {lo} to {hi}", i + 1)) };
        let span = SPAN as i64;
        let at = |i: usize| -> Result<At, String> {
            let from = w.get(i).and_then(|s| Anchor::parse(s)).ok_or("unknown anchor")?;
            Ok(At { from, x: num(i + 1, -span, span)? as i32, y: num(i + 2, -span, span)? as i32 })
        };
        let n = |k: usize| if w.len() == k { Ok(()) } else { Err(format!("needs {k} words")) };
        match w.first().copied() {
            Some("tile") => {
                n(7)?;
                let kind = KINDS.iter().find(|(id, _)| *id == w[1]).map(|(_, k)| *k).ok_or("unknown ground kind")?;
                Ok(Edit::Tile { at: at(2)?, w: num(5, 1, span)? as u8, h: num(6, 1, span)? as u8, kind })
            }
            Some("prop") => {
                let block = w.len() == 6 && w[5] == "block";
                if !block {
                    n(5)?;
                }
                if !name_ok(w[1]) {
                    return Err("bad prop name".into());
                }
                Ok(Edit::Prop { at: at(2)?, sprite: w[1].to_string(), block })
            }
            Some("bare") => {
                n(6)?;
                Ok(Edit::Bare { at: at(1)?, w: num(4, 1, span)? as u8, h: num(5, 1, span)? as u8 })
            }
            Some("spawn") => {
                n(5)?;
                Ok(Edit::Spawn { home: num(1, 0, 255)? as u8, at: at(2)? })
            }
            _ => Err("an edit starts with tile, prop, bare or spawn".into()),
        }
    }

    pub fn at(&self) -> &At {
        match self {
            Edit::Tile { at, .. } | Edit::Prop { at, .. } | Edit::Bare { at, .. } | Edit::Spawn { at, .. } => at,
        }
    }

    /// The tiles this edit covers on a generated map (x0, y0, x1, y1, inclusive), clipped to
    /// the inside of the slot's rock ring; None when it falls wholly outside.
    pub fn footprint(&self, base: &Base) -> Option<(i32, i32, i32, i32)> {
        let at = self.at();
        let (x, y) = at.from.resolve(base).map(|(x, y)| (x + at.x, y + at.y))?;
        let (w, h) = match self {
            Edit::Tile { w, h, .. } | Edit::Bare { w, h, .. } => (*w as i32, *h as i32),
            _ => (1, 1),
        };
        let (x0, y0, x1, y1) = (x.max(1), y.max(1), (x + w - 1).min(base.w - 2), (y + h - 1).min(base.h - 2));
        (x0 <= x1 && y0 <= y1).then_some((x0, y0, x1, y1))
    }
}

/// Does a map still work: entrance, boss and homes on open ground, and the boss reachable from
/// the entrance? (The generated way through, `Base::path`, need not stay clear: monsters and
/// residents find their own way with `nav.rs`. Austin 2026-12-16 wants to redesign rooms
/// freely, and a check on the old corridor refused most walls drawn across it.)
pub fn check(tiles: &[u8], base: &Base, homes: &[(i32, i32)]) -> Result<(), String> {
    let (n, h) = (base.w, base.h);
    let at = |(x, y): (i32, i32)| if x >= 0 && y >= 0 && x < n && y < h { tiles[(y * n + x) as usize] } else { WALL };
    let open = |p: (i32, i32)| !blocked(at(p));
    // The way through counts the Abyss's gates open: each opens when its stage boss falls.
    let passable = |p: (i32, i32)| open(p) || (base.in_gate(p) && p.0 >= 0 && p.1 >= 0 && p.0 < n && p.1 < h);
    if !open(base.entrance) {
        return Err("the entrance is blocked".into());
    }
    if !open(base.boss) {
        return Err("the boss's place is blocked".into());
    }
    if let Some(j) = homes.iter().position(|&h| !open(h)) {
        return Err(format!("home {j} is blocked"));
    }
    // Boss (and the Abyss's stage bosses) reachable from the entrance, walking tile to tile.
    let mut seen = vec![false; (n * h) as usize];
    let mut todo = vec![base.entrance];
    seen[(base.entrance.1 * n + base.entrance.0) as usize] = true;
    while let Some((x, y)) = todo.pop() {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (x + dx, y + dy);
            if q.0 >= 0 && q.1 >= 0 && q.0 < n && q.1 < h && passable(q) && !seen[(q.1 * n + q.0) as usize] {
                seen[(q.1 * n + q.0) as usize] = true;
                todo.push(q);
            }
        }
    }
    let reached = |(x, y): (i32, i32)| seen[(y * n + x) as usize];
    if !reached(base.boss) {
        return Err("the boss cannot be reached from the entrance".into());
    }
    if let Some(&j) = base.must_reach.iter().find(|&&j| homes.get(j).is_some_and(|&p| !reached(p))) {
        return Err(format!("stage boss (home {j}) cannot be reached from the entrance"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dungeon::MINIONS;

    fn base() -> Base {
        // A room: rock all round, floor inside, entrance at the bottom, boss at the top.
        let n = POCKET;
        let mut tiles = vec![WALL; (n * n) as usize];
        for y in 2..n - 2 {
            for x in 2..n - 2 {
                tiles[(y * n + x) as usize] = FLOOR;
            }
        }
        Base::den(tiles, (20, 35), (20, 5), (0..MINIONS as i32).map(|j| (5 + j * 2, 20)).collect(), vec![(20, 35), (20, 5)])
    }

    /// A realm place edit (EDIT-009): a rectangle of one kind (or the ground kept), clipped
    /// to the place; walls never cover a camp; a camp's own tile is left as it is; the result
    /// survives its file form; anything else is refused.
    #[test]
    fn place_edits_paint_inside_the_place_and_keep_camps_open() {
        let mut d = PoiDef::new("test-place");
        d.camps = vec![(4, 3)];
        d.cells[(3 * 9 + 4) as usize] = crate::terrain::DIRT;
        let e = edit_place(&d, "tile wall corner 0 0 3 2").unwrap();
        assert!((0..2).all(|y| (0..3).all(|x| e.cell(x, y) == WALL)) && e.cell(3, 0) == crate::terrain::POI_KEEP);
        // Clipped at the place's edge.
        let e2 = edit_place(&e, "tile sand corner 7 5 5 5").unwrap();
        assert_eq!((e2.cell(8, 6), e2.cell(6, 6)), (SAND, crate::terrain::POI_KEEP));
        assert_eq!(edit_place(&e, "tile keep corner 0 0 1 1").unwrap().cell(0, 0), crate::terrain::POI_KEEP);
        // Ground or walls painted over a camp leave the camp's tile as it is (EDIT-010: a wall
        // brush near a camp still works; walling the camp in is refused by `check_place`).
        assert_eq!(edit_place(&d, "tile sand corner 3 2 3 3").unwrap().cell(4, 3), crate::terrain::DIRT);
        assert!(edit_place(&d, "tile wall corner 3 2 3 3").unwrap_err().contains("4,3"));
        for bad in ["prop rock corner 9 1", "prop ro.ck corner 1 1", "tile wall entrance 0 0 1 1", "tile goo corner 0 0 1 1", "tile wall corner 9 0 1 1", "tile wall corner 0 0 0 1"] {
            assert!(edit_place(&d, bad).is_err(), "{bad}");
        }
        // Every ground the palette offers can be written in a place's rows and read back.
        for (id, _) in KINDS {
            let e = edit_place(&d, &format!("tile {id} corner 0 0 9 2")).unwrap();
            assert_eq!(read_place(&place_json(&e), &d), Ok(e), "{id}");
        }
        assert!(read_place(&place_json(&d).replace("test-place", "other"), &d).is_err());
    }

    /// EDIT-010: props (solid ones stand like rock), bare areas and camps moved in a realm
    /// place; nothing may shut ground off from the edge or wall a camp in; the file form keeps
    /// all of it.
    #[test]
    fn place_props_spawns_and_nothing_sealed() {
        let mut d = PoiDef::new("test-place");
        d.camps = vec![(4, 3)];
        d.cells[(3 * 9 + 4) as usize] = crate::terrain::DIRT;
        let e = edit_place(&d, "prop crate_1 corner 1 1 block").unwrap();
        assert!(e.solid_at(1, 1) && e.laid(1, 1, GRASS) == WALL && e.ground(1, 1, GRASS) == GRASS);
        let e = edit_place(&e, "prop barrel corner 1 1").unwrap();
        assert_eq!(e.props.len(), 1, "one prop a cell: the new one replaces it");
        assert!(!e.solid_at(1, 1));
        let e = edit_place(&e, "bare corner 0 0 3 3").unwrap();
        assert!(e.props.is_empty() && e.bare == vec![(0, 0, 3, 3)]);
        assert_eq!(edit_place(&e, "bare corner 1 1 1 1").unwrap().bare.len(), 1, "inside one already: not kept twice");
        // A camp moves (onto dirt, as `M` reads); never onto a wall or another camp, never added.
        let m = edit_place(&d, "spawn 0 corner 6 5").unwrap();
        assert_eq!((m.camps.clone(), m.cell(6, 5)), (vec![(6, 5)], crate::terrain::DIRT));
        assert!(edit_place(&d, "spawn 1 corner 6 5").is_err());
        let walled = edit_place(&d, "tile wall corner 7 0 1 1").unwrap();
        assert!(edit_place(&walled, "spawn 0 corner 7 0").is_err());
        // Two camps never gather (REV-079): CAMP_GAP tiles apart at least, though a pair the
        // place already had closer may stay as it is or move apart.
        let mut two = d.clone();
        two.camps.push((8, 6));
        two.cells[(6 * 9 + 8) as usize] = crate::terrain::DIRT;
        assert!(edit_place(&two, "spawn 1 corner 5 4").unwrap_err().contains("at least"));
        assert!(edit_place(&two, "spawn 1 corner 8 3").is_ok(), "4 tiles apart is far enough");
        let mut close = two.clone();
        close.camps[1] = (6, 3);
        assert_eq!(check_place(&close, &close), Ok(()), "a pack's own close pair stays allowed");
        assert!(edit_place(&close, "spawn 1 corner 7 3").is_ok(), "moving them apart is fine");
        assert!(edit_place(&close, "spawn 1 corner 5 4").is_err(), "nearer still is refused");
        // Shutting ground off from the edge is refused, by walls or by solid props.
        let ring = ["tile wall corner 1 1 3 1", "tile wall corner 1 3 3 1", "tile wall corner 1 2 1 1"];
        let mut r = d.clone();
        for l in ring {
            r = edit_place(&r, l).unwrap();
        }
        assert!(edit_place(&r, "tile wall corner 3 2 1 1").unwrap_err().contains("shut off"));
        assert!(edit_place(&r, "prop rock corner 3 2 block").unwrap_err().contains("shut off"));
        assert!(edit_place(&r, "prop rock corner 3 2").is_ok(), "a prop that is not solid closes nothing");
        // Ground already shut off in the pack's own place stays allowed (only new sealing counts).
        let mut shut = r.clone();
        shut.cells[(2 * 9 + 3) as usize] = WALL;
        assert!(check_place(&shut, &edit_place(&shut, "tile sand corner 2 2 1 1").unwrap_or(shut.clone())).is_ok());
        // Every shipped place passes as it is, so each can be edited.
        for p in crate::content::Content::shipped().pois {
            assert_eq!(check_place(&p, &p), Ok(()), "{}", p.id);
        }
        // The file and wire forms keep props and bare areas.
        let f = edit_place(&edit_place(&m, "prop skull_2 corner 2 4 block").unwrap(), "bare corner 5 0 2 2").unwrap();
        assert_eq!(read_place(&place_json(&f), &d), Ok(f.clone()));
        let lines = place_lines(&f);
        assert_eq!(read_place_lines(&d, &lines.iter().map(String::as_str).collect::<Vec<_>>()), Ok(f));
    }

    #[test]
    fn an_empty_overlay_changes_nothing() {
        let b = base();
        let laid = Overlay::default().apply(&b).unwrap();
        assert_eq!((laid.tiles, laid.homes, laid.props.len(), laid.bare.len()), (b.tiles, b.homes, 0, 0));
    }

    #[test]
    fn edits_follow_their_anchors_and_round_trip() {
        let text = r#"{ "dungeon": "x", "edits": [
            { "op": "tile", "kind": "lava", "from": "entrance", "x": 3, "y": -2, "w": 2, "h": 1 },
            { "op": "prop", "sprite": "bones-1", "from": "boss", "x": 4 },
            { "op": "prop", "remove": true, "x": 2, "y": 2, "w": 3, "h": 3 },
            { "op": "spawn", "home": 3, "from": "boss", "x": -5, "y": 6 } ] }"#;
        let o = Overlay::parse(text).unwrap();
        assert_eq!(Overlay::parse(&o.to_json().write()).unwrap(), o);
        let mut b = base();
        let laid = o.apply(&b).unwrap();
        let n = POCKET;
        assert_eq!((laid.tiles[(33 * n + 23) as usize], laid.tiles[(33 * n + 24) as usize], laid.tiles[(33 * n + 25) as usize]), (LAVA, LAVA, FLOOR));
        assert_eq!(laid.props, vec![(24, 5, "bones-1".to_string())]);
        assert_eq!(laid.bare, vec![(2 + DEN_AT, 2 + DEN_AT, 4 + DEN_AT, 4 + DEN_AT)]);
        assert_eq!(laid.homes[3], (15, 11));
        // A new seed moved the entrance: the lava moves with it.
        b.entrance = (10, 35);
        b.path = vec![(10, 35), (10, 20), (20, 20), (20, 5)];
        let laid = o.apply(&b).unwrap();
        assert_eq!(laid.tiles[(33 * n + 13) as usize], LAVA);
    }

    #[test]
    fn a_map_that_stops_working_is_refused() {
        let b = base();
        // `corner` is the generated map's corner, `DEN_AT` in from the slot's.
        let wall = |x: i32, y: i32, w: u8, h: u8| Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Corner, x: x - DEN_AT, y: y - DEN_AT }, w, h, kind: WALL }] };
        // Across the whole room: the boss is cut off.
        assert!(wall(0, 25, POCKET as u8, 1).apply(&b).unwrap_err().contains("cannot be reached"));
        // Across the old way through with a gap: fine, the way through need not stay.
        assert!(wall(0, 25, POCKET as u8 - 10, 1).apply(&b).is_ok());
        // On the entrance.
        assert!(wall(20, 35, 1, 1).apply(&b).unwrap_err().contains("entrance"));
        // Beside the way through and off the homes: fine.
        assert!(wall(30, 30, 3, 3).apply(&b).is_ok());
        // A ring of wall round the boss, with no way through given: cut off all the same.
        let open_map = Base { path: Vec::new(), ..b.clone() };
        let ring = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Boss, x: -2, y: -2 }, w: 5, h: 5, kind: WALL }, Edit::Tile { at: At { from: Anchor::Boss, x: -1, y: -1 }, w: 3, h: 3, kind: FLOOR }] };
        assert!(ring.apply(&open_map).unwrap_err().contains("cannot be reached"));
        // The rock ring round the slot is never opened.
        let edge = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Corner, x: -5 - DEN_AT, y: -5 - DEN_AT }, w: 40, h: 40, kind: FLOOR }] };
        let laid = edge.apply(&b).unwrap();
        assert!((0..POCKET).all(|i| laid.tiles[i as usize] == WALL && laid.tiles[(i * POCKET) as usize] == WALL));
    }

    /// The live editor's rules (Austin 2026-12-16): a wall on a home moves the home to the
    /// nearest open tile instead of refusing, and painting the same tiles again keeps one edit.
    #[test]
    fn homes_step_aside_and_repainting_keeps_one_edit() {
        let b = base();
        let (hx, hy) = b.homes[2];
        let o = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Home(2), x: 0, y: 0 }, w: 1, h: 1, kind: WALL }] };
        let laid = o.apply(&b).unwrap();
        assert_ne!(laid.homes[2], (hx, hy));
        assert_eq!((laid.homes[2].0 - hx).abs().max((laid.homes[2].1 - hy).abs()), 1);
        let mut o = Overlay { dungeon: "x".into(), edits: Vec::new() };
        let t = |x: i32, w: u8, kind: u8| Edit::Tile { at: At { from: Anchor::Entrance, x, y: -3 }, w, h: w, kind };
        o.push(t(0, 1, WALL));
        o.push(t(0, 1, WALL));
        o.push(t(1, 1, WALL));
        assert_eq!(o.edits.len(), 2);
        // A 3x3 over both, from the same room: one edit left.
        o.push(t(-1, 3, FLOOR));
        assert_eq!(o.edits, vec![t(-1, 3, FLOOR)]);
        // From another room it may not cover them on another seed: both kept.
        o.push(Edit::Tile { at: At { from: Anchor::Boss, x: 0, y: 0 }, w: 5, h: 5, kind: WALL });
        assert_eq!(o.edits.len(), 2);
        // A prop placed twice on one tile is one prop; clearing the tile drops it.
        o.push(Edit::Prop { at: At { from: Anchor::Corner, x: 9, y: 9 }, sprite: "bones-1".into(), block: false });
        o.push(Edit::Prop { at: At { from: Anchor::Corner, x: 9, y: 9 }, sprite: "bones-2".into(), block: false });
        assert_eq!(o.edits.len(), 3);
        o.push(Edit::Bare { at: At { from: Anchor::Corner, x: 9, y: 9 }, w: 1, h: 1 });
        assert!(matches!(o.edits.last(), Some(Edit::Bare { .. })) && o.edits.len() == 3);
    }

    /// Blocking props (EDIT-007): the tile turns to rock with its ground kept for drawing, the
    /// prop stays a prop; clearing the tile takes both away; one on the entrance is refused.
    #[test]
    fn blocking_props_stand_like_rock() {
        let b = base();
        let at = |x: i32, y: i32| At { from: Anchor::Entrance, x, y };
        let solid = Edit::Prop { at: at(2, -3), sprite: "crate-1".into(), block: true };
        assert_eq!(Edit::from_line(&solid.to_line()), Ok(solid.clone()));
        assert_eq!(solid.to_line(), "prop crate-1 entrance 2 -3 block");
        let o = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: at(2, -3), w: 1, h: 1, kind: SAND }, solid.clone()] };
        assert_eq!(Overlay::parse(&o.to_json().write()), Ok(o.clone()));
        let laid = o.apply(&b).unwrap();
        let (x, y) = (b.entrance.0 + 2, b.entrance.1 - 3);
        assert_eq!(laid.tiles[(y * POCKET + x) as usize], WALL);
        assert_eq!(laid.solid, vec![(x, y, SAND)]);
        assert_eq!(laid.props, vec![(x, y, "crate-1".to_string())]);
        let mut cleared = o.clone();
        cleared.edits.push(Edit::Bare { at: at(2, -3), w: 1, h: 1 });
        let laid = cleared.apply(&b).unwrap();
        assert_eq!((laid.tiles[(y * POCKET + x) as usize], laid.solid.len(), laid.props.len()), (SAND, 0, 0));
        let on_door = Overlay { dungeon: "x".into(), edits: vec![Edit::Prop { at: at(0, 0), sprite: "crate-1".into(), block: true }] };
        assert!(on_door.apply(&b).unwrap_err().contains("entrance"));
    }

    /// The editor's helpers: an edit counts from the nearest room, and covers the tiles it
    /// says, clipped inside the rock ring.
    #[test]
    fn edits_count_from_the_nearest_room_and_cover_their_tiles() {
        let b = base();
        assert_eq!(Anchor::nearest(&b, (21, 33)), (Anchor::Entrance, 1, -2));
        assert_eq!(Anchor::nearest(&b, (19, 7)), (Anchor::Boss, -1, 2));
        assert_eq!(Anchor::nearest(&b, (10, 21)), (Anchor::Home(2), 1, 1));
        let tile = Edit::Tile { at: At { from: Anchor::Boss, x: -1, y: -1 }, w: 3, h: 3, kind: LAVA };
        assert_eq!(tile.footprint(&b), Some((19, 4, 21, 6)));
        let edge = Edit::Bare { at: At { from: Anchor::Corner, x: -3 - DEN_AT, y: POCKET - 3 - DEN_AT }, w: 5, h: 5 };
        assert_eq!(edge.footprint(&b), Some((1, POCKET - 3, 1, POCKET - 2)));
        assert_eq!(Edit::Prop { at: At { from: Anchor::Corner, x: -DEN_AT, y: -DEN_AT }, sprite: "x".into(), block: false }.footprint(&b), None);
        // Laying unchecked shows what a refused overlay would have done.
        let wall = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Entrance, x: 0, y: 0 }, w: 1, h: 1, kind: WALL }] };
        assert_eq!(wall.lay(&b).tiles[(35 * POCKET + 20) as usize], WALL);
        assert!(wall.apply(&b).is_err());
    }

    #[test]
    fn edits_survive_their_one_line_form() {
        let at = |from, x, y| At { from, x, y };
        for e in [
            Edit::Tile { at: at(Anchor::Entrance, -3, 2), w: 5, h: 1, kind: LAVA },
            Edit::Prop { at: at(Anchor::Home(11), 40, -40), sprite: "a".repeat(MAX_NAME), block: false },
            Edit::Bare { at: at(Anchor::Corner, 0, 0), w: 40, h: 40 },
            Edit::Spawn { home: 3, at: at(Anchor::Boss, -5, 6) },
            // The Abyss (EDIT-008): any of its homes, offsets across its whole map.
            Edit::Spawn { home: 170, at: at(Anchor::Home(160), -200, 231) },
            Edit::Tile { at: at(Anchor::Corner, 167, 231), w: 255, h: 255, kind: WALL },
        ] {
            let line = e.to_line();
            assert!(line.len() <= 80, "{line}");
            assert_eq!(Edit::from_line(&line), Ok(e));
        }
        for bad in ["", "tile ocean corner 0 0 1 1", "tile wall corner 0 0 0 1", "prop ../x corner 0 0", "spawn 256 boss 0 0", "tile wall home-256 0 0 1 1", "tile wall corner 256 0 1 1", "bare corner 0 0 1", "tile wall moon 0 0 1 1", "grow corner 0 0 1 1"] {
            assert!(Edit::from_line(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn bad_files_are_refused() {
        for bad in [
            r#"{ "edits": [] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "ocean" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "spawn", "home": 256 }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "grow" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "wall", "w": 0 }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "prop", "sprite": "../x" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "wall", "from": "home-256" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "wall", "x": 256 }] }"#,
        ] {
            assert!(Overlay::parse(bad).is_err(), "{bad}");
        }
    }
}
