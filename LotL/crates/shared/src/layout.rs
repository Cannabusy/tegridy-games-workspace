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
//! - `spawn` moves minion home `home` (0..`MINIONS`) of the dungeon's existing enemy groups. No
//!   enemy kinds are added and the boss keeps its hall.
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
//! `grow` (bigger dungeons) is not here yet: a slot is `POCKET` tiles square, and growing past
//! that is a change to the instance grid (EDIT-002 notes, DUNG-001). The Abyss (legendary
//! dungeons) takes no overlay yet.

use crate::dungeon::{DEN_AT, MINIONS, POCKET};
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
            _ => Anchor::Home(s.strip_prefix("home-")?.parse().ok().filter(|&n: &u8| (n as usize) < MINIONS)?),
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

/// The generated map an overlay is laid on, in the slot's local tiles (0..`POCKET`).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Base {
    /// `POCKET` x `POCKET`, row by row.
    pub tiles: Vec<u8>,
    pub entrance: (i32, i32),
    pub boss: (i32, i32),
    pub homes: Vec<(i32, i32)>,
    /// The way through, tile by tile corner points (`Pocket::path`).
    pub path: Vec<(i32, i32)>,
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
            Some(s) => Anchor::parse(s).ok_or_else(|| format!("\"from\" must be corner, entrance, boss or home-0 to home-{}", MINIONS - 1))?,
        };
        let span = POCKET as i64;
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
            Some("spawn") => Ok(Edit::Spawn { home: int(e, "home", None, (0, MINIONS as i64 - 1))? as u8, at }),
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
        let n = POCKET;
        let mut laid = Laid { tiles: base.tiles.clone(), homes: base.homes.clone(), props: Vec::new(), bare: Vec::new(), solid: Vec::new() };
        // Which placed props block (x, y), alongside `laid.props`.
        let mut blocking: Vec<(i32, i32)> = Vec::new();
        let inside = |(x, y): (i32, i32)| x >= 1 && y >= 1 && x <= n - 2 && y <= n - 2;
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
                if let Some(q) = nearest_open(&laid.tiles, laid.homes[j]) {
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

/// The open tile nearest `p` (ring by ring, in a fixed order), inside the rock ring.
pub fn nearest_open(tiles: &[u8], p: (i32, i32)) -> Option<(i32, i32)> {
    let n = POCKET;
    for r in 1..n {
        for dy in -r..=r {
            for dx in -r..=r {
                if dx.abs().max(dy.abs()) != r {
                    continue;
                }
                let (x, y) = (p.0 + dx, p.1 + dy);
                if x >= 1 && y >= 1 && x <= n - 2 && y <= n - 2 && !blocked(tiles[(y * n + x) as usize]) {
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
            // `POCKET` 64 stay where they were).
            Anchor::Corner => Some((DEN_AT, DEN_AT)),
            Anchor::Entrance => Some(base.entrance),
            Anchor::Boss => Some(base.boss),
            Anchor::Home(j) => base.homes.get(j as usize).copied(),
        }
    }

    /// The anchor nearest tile `p` (entrance, boss, then homes in order on a tie), for an
    /// edit made there to follow that room when the seed changes.
    pub fn nearest(base: &Base, p: (i32, i32)) -> (Anchor, i32, i32) {
        let mut best = (Anchor::Corner, i32::MAX);
        let all = [Anchor::Entrance, Anchor::Boss].into_iter().chain((0..base.homes.len().min(MINIONS) as u8).map(Anchor::Home));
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
        let span = POCKET as i64;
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
                Ok(Edit::Spawn { home: num(1, 0, MINIONS as i64 - 1)? as u8, at: at(2)? })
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
        let n = POCKET;
        let at = self.at();
        let (x, y) = at.from.resolve(base).map(|(x, y)| (x + at.x, y + at.y))?;
        let (w, h) = match self {
            Edit::Tile { w, h, .. } | Edit::Bare { w, h, .. } => (*w as i32, *h as i32),
            _ => (1, 1),
        };
        let (x0, y0, x1, y1) = (x.max(1), y.max(1), (x + w - 1).min(n - 2), (y + h - 1).min(n - 2));
        (x0 <= x1 && y0 <= y1).then_some((x0, y0, x1, y1))
    }
}

/// Does a map still work: entrance, boss and homes on open ground, and the boss reachable from
/// the entrance? (The generated way through, `Base::path`, need not stay clear: monsters and
/// residents find their own way with `nav.rs`. Austin 2026-12-16 wants to redesign rooms
/// freely, and a check on the old corridor refused most walls drawn across it.)
pub fn check(tiles: &[u8], base: &Base, homes: &[(i32, i32)]) -> Result<(), String> {
    let n = POCKET;
    let at = |(x, y): (i32, i32)| if x >= 0 && y >= 0 && x < n && y < n { tiles[(y * n + x) as usize] } else { WALL };
    let open = |p: (i32, i32)| !blocked(at(p));
    if !open(base.entrance) {
        return Err("the entrance is blocked".into());
    }
    if !open(base.boss) {
        return Err("the boss's place is blocked".into());
    }
    if let Some(j) = homes.iter().position(|&h| !open(h)) {
        return Err(format!("home {j} is blocked"));
    }
    // Boss reachable from the entrance, walking tile to tile.
    let mut seen = vec![false; (n * n) as usize];
    let mut todo = vec![base.entrance];
    seen[(base.entrance.1 * n + base.entrance.0) as usize] = true;
    while let Some((x, y)) = todo.pop() {
        if (x, y) == base.boss {
            return Ok(());
        }
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let q = (x + dx, y + dy);
            if q.0 >= 0 && q.1 >= 0 && q.0 < n && q.1 < n && open(q) && !seen[(q.1 * n + q.0) as usize] {
                seen[(q.1 * n + q.0) as usize] = true;
                todo.push(q);
            }
        }
    }
    Err("the boss cannot be reached from the entrance".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base() -> Base {
        // A room: rock all round, floor inside, entrance at the bottom, boss at the top.
        let n = POCKET;
        let mut tiles = vec![WALL; (n * n) as usize];
        for y in 2..n - 2 {
            for x in 2..n - 2 {
                tiles[(y * n + x) as usize] = FLOOR;
            }
        }
        Base { tiles, entrance: (20, 35), boss: (20, 5), homes: (0..MINIONS as i32).map(|j| (5 + j * 2, 20)).collect(), path: vec![(20, 35), (20, 5)] }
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
        ] {
            let line = e.to_line();
            assert!(line.len() <= 80, "{line}");
            assert_eq!(Edit::from_line(&line), Ok(e));
        }
        for bad in ["", "tile ocean corner 0 0 1 1", "tile wall corner 0 0 0 1", "prop ../x corner 0 0", "spawn 12 boss 0 0", "bare corner 0 0 1", "tile wall moon 0 0 1 1", "grow corner 0 0 1 1"] {
            assert!(Edit::from_line(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn bad_files_are_refused() {
        for bad in [
            r#"{ "edits": [] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "ocean" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "spawn", "home": 12 }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "grow" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "wall", "w": 0 }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "prop", "sprite": "../x" }] }"#,
            r#"{ "dungeon": "x", "edits": [{ "op": "tile", "kind": "wall", "from": "home-99" }] }"#,
        ] {
            assert!(Overlay::parse(bad).is_err(), "{bad}");
        }
    }
}
