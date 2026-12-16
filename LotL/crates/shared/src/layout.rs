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
//! entrance, and the generator's way through (`Pocket::path`, which residents walk) unblocked.
//! When it does not (a seed put a room where an edit walls it off), that opening gets the plain
//! generated map: the overlay applies whole or not at all, the same on server and client.
//!
//! The overlays are part of the content hash; a pack without any hashes exactly as before.
//! `grow` (bigger dungeons) is not here yet: a slot is `POCKET` tiles square, and growing past
//! that is a change to the instance grid (EDIT-002 notes, DUNG-001). The Abyss (legendary
//! dungeons) takes no overlay yet.

use crate::dungeon::{MINIONS, POCKET};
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
    /// Put scenery prop `sprite` on the tile at `at`.
    Prop { at: At, sprite: String },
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
                Ok(Edit::Prop { at, sprite: sprite.to_string() })
            }
            Some("spawn") => Ok(Edit::Spawn { home: int(e, "home", None, (0, MINIONS as i64 - 1))? as u8, at }),
            Some("grow") => Err("\"grow\" is not supported yet (bigger dungeons need a larger instance slot)".into()),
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
                    Edit::Prop { at, sprite } => {
                        f.push(("op".into(), s("prop")));
                        f.push(("sprite".into(), s(sprite)));
                        pos(&mut f, at);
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
        let n = POCKET;
        let mut laid = Laid { tiles: base.tiles.clone(), homes: base.homes.clone(), props: Vec::new(), bare: Vec::new() };
        let anchor = |homes: &[(i32, i32)], a: Anchor| -> Option<(i32, i32)> {
            match a {
                Anchor::Corner => Some((0, 0)),
                Anchor::Entrance => Some(base.entrance),
                Anchor::Boss => Some(base.boss),
                // The generated home, so moving a home never moves edits made from it.
                Anchor::Home(j) => base.homes.get(j as usize).or(homes.get(j as usize)).copied(),
            }
        };
        let tile = |homes: &[(i32, i32)], at: &At| anchor(homes, at.from).map(|(x, y)| (x + at.x, y + at.y));
        // Inside the slot's rock ring, inclusive.
        let rect = |(x, y): (i32, i32), w: u8, h: u8| -> Option<(i32, i32, i32, i32)> {
            let (x0, y0, x1, y1) = (x.max(1), y.max(1), (x + w as i32 - 1).min(n - 2), (y + h as i32 - 1).min(n - 2));
            (x0 <= x1 && y0 <= y1).then_some((x0, y0, x1, y1))
        };
        let inside = |(x, y): (i32, i32)| x >= 1 && y >= 1 && x <= n - 2 && y <= n - 2;
        for e in &self.edits {
            match e {
                Edit::Tile { at, w, h, kind } => {
                    if let Some((x0, y0, x1, y1)) = tile(&laid.homes, at).and_then(|p| rect(p, *w, *h)) {
                        for y in y0..=y1 {
                            for x in x0..=x1 {
                                laid.tiles[(y * n + x) as usize] = *kind;
                            }
                        }
                    }
                }
                Edit::Prop { at, sprite } => {
                    if let Some(p) = tile(&laid.homes, at).filter(|&p| inside(p)) {
                        laid.props.retain(|(x, y, _)| (*x, *y) != p);
                        laid.props.push((p.0, p.1, sprite.clone()));
                    }
                }
                Edit::Bare { at, w, h } => {
                    if let Some(r @ (x0, y0, x1, y1)) = tile(&laid.homes, at).and_then(|p| rect(p, *w, *h)) {
                        laid.props.retain(|(x, y, _)| !(*x >= x0 && *x <= x1 && *y >= y0 && *y <= y1));
                        laid.bare.push(r);
                    }
                }
                Edit::Spawn { home, at } => {
                    if let (Some(p), Some(slot)) = (tile(&laid.homes, at).filter(|&p| inside(p)), laid.homes.get_mut(*home as usize)) {
                        *slot = p;
                    }
                }
            }
        }
        laid.props.sort_by_key(|&(x, y, _)| (y, x));
        check(&laid.tiles, base, &laid.homes)?;
        Ok(laid)
    }
}

/// Does a map still work: entrance, boss and homes on open ground, the boss reachable from the
/// entrance, and the way through clear?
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
    // The way through, sampled every quarter tile.
    for w in base.path.windows(2) {
        let ((ax, ay), (bx, by)) = (w[0], w[1]);
        let steps = ((bx - ax).abs().max((by - ay).abs()) * 4).max(1);
        for s in 0..=steps {
            // Tile centres: (a * 2 + 1) / 2, in quarter-tile steps.
            let qx = (ax * 2 + 1) * 2 * steps + (bx - ax) * 4 * s;
            let qy = (ay * 2 + 1) * 2 * steps + (by - ay) * 4 * s;
            let p = (qx.div_euclid(4 * steps), qy.div_euclid(4 * steps));
            if !open(p) {
                return Err(format!("the way through is blocked at ({}, {})", p.0, p.1));
            }
        }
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
        assert_eq!(laid.bare, vec![(2, 2, 4, 4)]);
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
        let wall = |x: i32, y: i32, w: u8, h: u8| Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Corner, x, y }, w, h, kind: WALL }] };
        // Across the whole room: the boss is cut off.
        assert!(wall(0, 25, 40, 1).apply(&b).unwrap_err().contains("way through"));
        // On the entrance.
        assert!(wall(20, 35, 1, 1).apply(&b).unwrap_err().contains("entrance"));
        // Beside the way through and off the homes: fine.
        assert!(wall(30, 30, 3, 3).apply(&b).is_ok());
        // A ring of wall round the boss, with no way through given: cut off all the same.
        let open_map = Base { path: Vec::new(), ..b.clone() };
        let ring = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Boss, x: -2, y: -2 }, w: 5, h: 5, kind: WALL }, Edit::Tile { at: At { from: Anchor::Boss, x: -1, y: -1 }, w: 3, h: 3, kind: FLOOR }] };
        assert!(ring.apply(&open_map).unwrap_err().contains("cannot be reached"));
        // The rock ring round the slot is never opened.
        let edge = Overlay { dungeon: "x".into(), edits: vec![Edit::Tile { at: At { from: Anchor::Corner, x: -5, y: -5 }, w: 40, h: 40, kind: FLOOR }] };
        let laid = edge.apply(&b).unwrap();
        assert!((0..POCKET).all(|i| laid.tiles[i as usize] == WALL && laid.tiles[(i * POCKET) as usize] == WALL));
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
