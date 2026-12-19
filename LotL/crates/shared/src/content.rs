//! The content pack: everything about a game that is data, not engine.
//!
//! Shots, enemies and their phases, skins (how things look), dungeons and what lives where
//! are read from the `content/` folder: `shots.json`, `enemies.json`, `skins.json` and
//! `world.json`. The server, the client and the editor all read the same files through this
//! module; the editor also writes them. Nothing here is compiled in, so a different game is a
//! different folder.
//!
//! In the files, things refer to each other by id (`"shot": "bile"`). In memory they refer by
//! position in their list, which is also what goes over the wire. A pack is checked as it is
//! read, and an error says which file and which entry.

use crate::dungeon::{DungeonDef, MAX_DUNGEONS};
use crate::json::Json;
use crate::monster::*;
use crate::shot::*;
use crate::terrain::PoiDef;
use std::path::Path as FsPath;

// ---- Skins ---------------------------------------------------------------------------------

/// What a body can be doing. A rig says which of its clips plays for each; a skin may
/// override that (a shambler walks where a runner runs).
pub const ROLES: [&str; 13] = ["idle", "walk", "run", "back", "left", "right", "attack", "attack_run", "cast", "hurt", "die", "legs", "torso"];
pub const IDLE: usize = 0;
pub const WALK: usize = 1;
pub const RUN: usize = 2;
pub const BACK: usize = 3;
pub const LEFT: usize = 4;
pub const RIGHT: usize = 5;
pub const ATTACK: usize = 6;
pub const ATTACK_RUN: usize = 7;
pub const CAST: usize = 8;
pub const HURT: usize = 9;
pub const DIE: usize = 10;
/// Upper/lower split ("run and gun"): the legs of the run cycle alone, and the upper body
/// of the attack alone. A body that moves while attacking draws both, each on its own clock,
/// the way an engine layers an upper-body animation over locomotion. Made by
/// `tools/make_split.py`; `Rig::torso_bob` keeps the torso riding on the hips.
pub const LEGS: usize = 11;
pub const TORSO: usize = 12;
pub type Roles = [Option<u8>; ROLES.len()];

/// One animation: a sheet file with a row for each facing and a column for each frame.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Clip {
    pub name: String,
    pub file: String,
    pub frames: u16,
    pub fps: u16,
    pub looping: bool,
}

/// A sheet layout shared by a family of art: the cell size, where the feet are in a cell, how
/// many facings and which way they run, how big a tile is in its pixels, and its clips.
/// Every layer folder drawn with a rig holds one file per clip, laid out the same way.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Rig {
    pub id: String,
    pub cell: (u16, u16),
    pub anchor: (i16, i16),
    pub dirs: u8,
    /// Which way row 0 faces, in degrees on screen: 0 is right, 90 is down (toward the viewer).
    pub first_deg: i32,
    pub clockwise: bool,
    /// How many of its pixels make one tile at a skin scale of 100%.
    pub tile_px: u16,
    /// Blend pixels when resizing (painted or rendered art) or keep them hard (pixel art).
    pub smooth: bool,
    pub clips: Vec<Clip>,
    pub roles: Roles,
    /// For the upper/lower split: for each facing (sheet row), for each frame of the `legs`
    /// clip, how far (dx, dy in cell pixels) the torso is moved so it rides the hips' bob.
    pub torso_bob: Vec<Vec<(i8, i8)>>,
}

/// One sheet folder of a skin, multiplied by a colour. Grey art takes its colour from the
/// tint; `gain_pct` above 100 brightens.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Layer {
    pub folder: String,
    pub tint: u32,
    pub gain_pct: u16,
}

/// How something looks: a rig, and layers drawn bottom to top. A character's clothes and
/// weapon are layers; so is a shadow.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Skin {
    pub id: String,
    pub rig: u16,
    pub layers: Vec<Layer>,
    pub scale_pct: u16,
    /// Hundredths of a tile it floats up and down, for art with no animation of its own.
    pub bob_x100: u16,
    /// Clips that replace the rig's choice for a role.
    pub roles: Roles,
}

impl Rig {
    pub fn new(id: &str) -> Rig {
        Rig { id: id.into(), cell: (128, 128), anchor: (64, 96), dirs: 8, first_deg: 0, clockwise: true, tile_px: 46, smooth: false, clips: Vec::new(), roles: [None; ROLES.len()], torso_bob: Vec::new() }
    }

    /// The row of a sheet that faces `turn` (a binary angle on screen, 0 right, clockwise).
    pub fn row(&self, turn: u16) -> usize {
        let dirs = self.dirs.max(1) as i64;
        let rel = (turn.wrapping_sub((self.first_deg as i64 * 65536 / 360) as u16)) as i64;
        let step = (rel * dirs + 32768) / 65536 % dirs;
        (if self.clockwise { step } else { (dirs - step) % dirs }) as usize
    }
}

impl Skin {
    pub fn new(id: &str, rig: u16) -> Skin {
        Skin { id: id.into(), rig, layers: Vec::new(), scale_pct: 100, bob_x100: 0, roles: [None; ROLES.len()] }
    }

    /// The clip to play for a role, falling back to the nearest thing the art has: no
    /// backpedal means run, no run means walk, no attack-while-running means run, and so on.
    /// `None` means the art has nothing at all for it.
    pub fn clip(&self, rig: &Rig, role: usize) -> Option<usize> {
        const FALLBACK: [&[usize]; ROLES.len()] = [&[IDLE], &[WALK, RUN, IDLE], &[RUN, WALK, IDLE], &[BACK], &[LEFT], &[RIGHT], &[ATTACK, CAST, IDLE], &[ATTACK_RUN], &[CAST, ATTACK, IDLE], &[HURT], &[DIE], &[LEGS], &[TORSO]];
        FALLBACK[role % ROLES.len()].iter().find_map(|&r| self.roles[r].or(rig.roles[r])).map(|c| c as usize).filter(|&c| c < rig.clips.len())
    }
}

/// The skins the player classes name in code, until characters are dressed by their gear.
/// The skin each class slot is drawn with, in class order (see `class.rs`).
/// The fourteen classes of 2026-12-13 wear Herosmith stand-ins ("hero-*", picked 2026-12-14
/// from the Knights, Survivors and Ranger packs; see `tools/import_art.py`) until Austin makes
/// each one himself.
pub const CLASS_SKINS: [&str; crate::class::CLASS_COUNT] =
    ["class-paladin", "class-knight", "class-soldier", "class-archer", "class-gunslinger", "class-deathknight", "class-arbalest", "class-riot", "hero-wizard", "hero-ninja", "hero-bard", "hero-rogue",
     "hero-priest", "hero-warrior", "hero-assassin", "hero-necromancer", "hero-mage", "hero-witch", "hero-sorcerer", "hero-summoner", "hero-samurai", "hero-druid"];

// ---- The pack ------------------------------------------------------------------------------

/// The four files of a pack, as text.
#[derive(Clone, Default, PartialEq, Eq, Debug)]
pub struct Files {
    /// The registry of item designs (`itemdef`). Empty: a pack from before it existed, which
    /// gets the registry the code generates.
    pub items: String,
    pub shots: String,
    pub enemies: String,
    pub skins: String,
    pub world: String,
    /// Layout overlays (`layout.rs`): `layouts/<dungeon-id>.json`, as (dungeon id, text).
    pub layouts: Vec<(String, String)>,
}

pub const FILE_NAMES: [&str; 4] = ["shots.json", "enemies.json", "skins.json", "world.json"];
/// The fifth file, read if it is there (`Files::items`).
pub const ITEMS_FILE: &str = "items.json";

/// The most enemy kinds a pack may hold. Enemy kinds are sixteen bits everywhere (protocol
/// 89): fifteen on the wire (`lw_protocol::monster_bits`), numbers in saves and records. The
/// top few hundred values are kept back. A kind's number is its row's place in enemies.json
/// and is permanent: rows are appended, never inserted or reordered.
pub const MAX_ENEMIES: usize = 32_000;
/// The most shot kinds: ten bits on the wire (`lw_protocol::VolleyMsg`), sixteen in memory.
pub const MAX_SHOTS: usize = 1024;
/// The most device kinds: nine bits on the wire (`lw_protocol::device_bits`); a telegraph
/// names its device plus one, so 511.
pub const MAX_DEVICE_KINDS: usize = 511;
/// One entry in world.json's realm tiers per danger ring.
pub const REALM_TIERS: usize = crate::terrain::RINGS as usize;

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Content {
    pub shots: Vec<ShotDef>,
    pub monsters: Vec<MonsterDef>,
    pub rigs: Vec<Rig>,
    pub skins: Vec<Skin>,
    pub dungeons: Vec<DungeonDef>,
    /// What lives in the realm's rings, innermost first: the ordinary kind, and the kind on
    /// harsh ground (sand, snow, swamp).
    pub tiers: Vec<[u16; 2]>,
    /// The bosses that may hold a lair in the realm.
    pub lairs: Vec<u16>,
    /// Prefab points of interest the realm generator places and joins with roads.
    pub pois: Vec<PoiDef>,
    /// Who lives in each kind of region (indexed by `zones::THEME_IDS`): the enemies that
    /// roam there, and the boss of its lairs. Empty: the ring's own `tiers` and `lairs`.
    pub regions: Vec<RegionDef>,
    /// Which projectile each weapon fires (`WeaponFx`), in order: the first that matches.
    pub weapon_fx: Vec<WeaponFx>,
    /// What characters can leave standing in the world (`device.rs`).
    pub devices: Vec<crate::device::DeviceDef>,
    /// Every item design (`content/items.json`): numbers, text ids, names, families.
    pub items: crate::itemdef::Registry,
    /// What characters can be turned into (`form.rs`). A form's number is its row plus one.
    pub forms: Vec<crate::form::FormDef>,
    /// Equipment sets (`set.rs`), also installed for every character's stats (`set::install`).
    pub sets: Vec<crate::set::SetDef>,
    pub blueprints: Vec<crate::workshop::Blueprint>,
    /// Challenges, achievements and the titles they give (world.json "feats"; `feat.rs`).
    pub feats: Vec<crate::feat::Feat>,
    /// Loot pools (world.json `"loot_pools"`; `loot::Pool`), and where each is rolled
    /// (`"pool_rolls"`). The general Untiered pool is the code's own (`item::ut_pool`); these
    /// are the content's: none yet.
    pub pools: Vec<crate::loot::Pool>,
    pub pool_rolls: Vec<crate::loot::PoolRoll>,
    /// `shot::PLAYER_SHOTS` and `CLASS_SKINS`, found in this pack.
    pub player_shots: [u16; PLAYER_SHOTS.len()],
    pub class_skins: [u16; CLASS_SKINS.len()],
    /// Hand edits laid over generated dungeon maps (`layout.rs`, EDIT-002), in dungeon order.
    pub layouts: Vec<crate::layout::Overlay>,
    /// Identifies the rules of this pack (shots, enemies, world): a client and a server must
    /// agree on it, since both simulate from it. Art is not part of it.
    pub hash: u64,
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c.to_ascii_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_string()
}

/// An id made from a name, that nothing in `taken` has yet.
pub fn fresh_id<'a>(name: &str, taken: impl Iterator<Item = &'a str> + Clone) -> String {
    let base = if slug(name).is_empty() { "new".to_string() } else { slug(name) };
    let mut id = base.clone();
    let mut n = 2;
    while taken.clone().any(|t| t == id) {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

// ---- Reading -------------------------------------------------------------------------------

fn text(o: &Json, key: &str) -> Result<String, String> {
    o.get(key).and_then(Json::str).map(str::to_string).ok_or_else(|| format!("needs \"{key}\" (text)"))
}

fn number(o: &Json, key: &str, default: Option<f64>) -> Result<f64, String> {
    match o.get(key) {
        Some(v) => v.num().ok_or_else(|| format!("\"{key}\" must be a number")),
        None => default.ok_or_else(|| format!("needs \"{key}\" (a number)")),
    }
}

/// A number, times `scale`, as an integer within `range`.
fn int(o: &Json, key: &str, scale: f64, default: Option<i64>, range: (i64, i64)) -> Result<i64, String> {
    let v = (number(o, key, default.map(|d| d as f64 / scale))? * scale).round() as i64;
    if v < range.0 || v > range.1 {
        return Err(format!("\"{key}\" must be between {} and {}", range.0 as f64 / scale, range.1 as f64 / scale));
    }
    Ok(v)
}

fn flag(o: &Json, key: &str) -> bool {
    o.get(key).and_then(Json::bool).unwrap_or(false)
}

fn color(o: &Json, key: &str, default: u32) -> Result<u32, String> {
    match o.get(key).and_then(Json::str) {
        Some(s) => u32::from_str_radix(s.trim_start_matches('#'), 16).ok().filter(|_| s.len() == 7).ok_or_else(|| format!("\"{key}\" must look like \"#FF8800\"")),
        None => Ok(default),
    }
}

fn one_of(o: &Json, key: &str, names: &[&str], default: Option<usize>) -> Result<usize, String> {
    match o.get(key).and_then(Json::str) {
        Some(s) => names.iter().position(|n| *n == s).ok_or_else(|| format!("\"{key}\" is \"{s}\"; it must be one of: {}", names.join(", "))),
        None => default.ok_or_else(|| format!("needs \"{key}\": one of {}", names.join(", "))),
    }
}

/// Find an id in a list of ids.
fn find(ids: &[&str], o: &Json, key: &str, what: &str) -> Result<usize, String> {
    let id = text(o, key)?;
    ids.iter().position(|i| *i == id).ok_or_else(|| format!("\"{key}\": there is no {what} called \"{id}\""))
}

fn find_id(ids: &[&str], v: &Json, what: &str) -> Result<usize, String> {
    let id = v.str().ok_or_else(|| format!("expected the id of a {what}"))?;
    ids.iter().position(|i| *i == id).ok_or_else(|| format!("there is no {what} called \"{id}\""))
}

/// A loot finish (`loot::Finish`) from a row's `"quality"` (a profile's name, or four
/// numbers), `"least"`, `"rarity"` (fixed) and `"enchants"`; `None` when it names none.
fn read_finish(o: &Json) -> Result<Option<crate::loot::Finish>, String> {
    use crate::loot::{Enchants, Finish, Quality, ENCHANTS, QUALITIES};
    let names: Vec<&str> = ENCHANTS.iter().map(|e| e.0).collect();
    let ench = match o.get("enchants") {
        Some(_) => ENCHANTS[one_of(o, "enchants", &names, None)?].1,
        None => Enchants::Full,
    };
    let least = |q: Quality| -> Result<Quality, String> { Ok(Quality { least: int(o, "least", 1.0, Some(q.least as i64), (0, crate::item::MAX_RARITY as i64))? as u8, ..q }) };
    match (o.get("quality"), o.get("rarity")) {
        (Some(_), Some(_)) => Err("give \"quality\" or \"rarity\", not both".into()),
        (Some(q), None) if q.str() == Some("plain") => {
            if o.get("enchants").is_some() || o.get("least").is_some() {
                return Err("\"plain\" takes no \"enchants\" or \"least\"".into());
            }
            Ok(Some(Finish::Plain))
        }
        (Some(q), None) => {
            let base = if let Some(name) = q.str() {
                QUALITIES.iter().find(|(n, _)| *n == name).map(|(_, q)| *q).ok_or_else(|| format!("\"quality\" is \"{name}\"; it must be four numbers or one of: {}", QUALITIES.iter().map(|q| q.0).collect::<Vec<_>>().join(", ")))?
            } else {
                let v: Vec<f64> = q.items().iter().filter_map(Json::num).collect();
                if v.len() != 4 || v.iter().any(|&x| !(0.0..=100.0).contains(&x)) {
                    return Err("\"quality\" must be four percentages (Uncommon, Rare, Legendary, Divine) or a profile's name".into());
                }
                Quality { odds: [v[0] as u32, v[1] as u32, v[2] as u32, v[3] as u32], least: 0 }
            };
            Ok(Some(Finish::Rolled(least(base)?, ench)))
        }
        (None, Some(_)) => Ok(Some(Finish::Fixed(int(o, "rarity", 1.0, None, (0, crate::item::MAX_RARITY as i64))? as u8, ench))),
        (None, None) if o.get("enchants").is_some() || o.get("least").is_some() => Err("\"enchants\" and \"least\" go with a \"quality\" or a \"rarity\"".into()),
        (None, None) => Ok(None),
    }
}

/// A dungeon's or a boss's reward rule (`loot::LootRule`): `"chances_by"`, `"potions_by"`
/// (S45) and `"gear_tier_by"` (`"tier"` or `"danger"`), `"gear_finish"` and `"loot_finish"` (each an
/// object with a finish's fields). `boss`: a `"boss_loot"` entry, which may hold nothing else
/// but its `"enemy"`.
fn read_rule(o: &Json, boss: bool) -> Result<crate::loot::LootRule, String> {
    use crate::loot::{GearFinish, LootRule, SELECTS};
    let names: Vec<&str> = SELECTS.iter().map(|x| x.0).collect();
    let sel = |key: &str| -> Result<Option<crate::loot::Select>, String> { Ok(match o.get(key) { Some(_) => Some(SELECTS[one_of(o, key, &names, None)?].1), None => None }) };
    let gear = match o.get("gear_finish") {
        Some(g) => Some(read_finish(g).map_err(|e| format!("gear_finish: {e}"))?.and_then(GearFinish::from_finish).ok_or("gear_finish: give a \"quality\" or a \"rarity\"")?),
        None => None,
    };
    let rows = match o.get("loot_finish") {
        Some(f) => Some(read_finish(f).map_err(|e| format!("loot_finish: {e}"))?.ok_or("loot_finish: give a \"quality\" or a \"rarity\"")?),
        None => None,
    };
    if boss {
        if let Json::Obj(fields) = o {
            if let Some((k, _)) = fields.iter().find(|(k, _)| !["enemy", "chances_by", "potions_by", "gear_tier_by", "gear_finish", "loot_finish"].contains(&k.as_str())) {
                return Err(format!("\"{k}\" is not a boss rule's field"));
            }
        }
    }
    Ok(LootRule { chances_by: sel("chances_by")?, gear_tier_by: sel("gear_tier_by")?, potions_by: sel("potions_by")?, gear, rows })
}

/// A reward rule as world.json fields (the inverse of `read_rule`): nothing for an empty one.
fn rule_fields(r: &crate::loot::LootRule) -> Vec<(&'static str, Json)> {
    use crate::loot::Finish;
    let mut f = Vec::new();
    if let Some(x) = r.chances_by {
        f.push(("chances_by", Json::Str(x.name().into())));
    }
    if let Some(x) = r.gear_tier_by {
        f.push(("gear_tier_by", Json::Str(x.name().into())));
    }
    if let Some(x) = r.potions_by {
        f.push(("potions_by", Json::Str(x.name().into())));
    }
    if let Some(g) = r.gear {
        f.push(("gear_finish", Json::Obj(finish_fields(Finish::Rolled(g.q, g.e)).into_iter().map(|(k, v)| (k.to_string(), v)).collect())));
    }
    if let Some(x) = r.rows {
        f.push(("loot_finish", Json::Obj(finish_fields(x).into_iter().map(|(k, v)| (k.to_string(), v)).collect())));
    }
    f
}

/// A finish as world.json fields (the inverse of `read_finish`): nothing for `Auto`.
fn finish_fields(f: crate::loot::Finish) -> Vec<(&'static str, Json)> {
    use crate::loot::{Enchants, Finish, ENCHANTS, QUALITIES};
    let ench = |e: Enchants| (e != Enchants::Full).then(|| ("enchants", Json::Str(ENCHANTS.iter().find(|x| x.1 == e).map_or("full", |x| x.0).to_string())));
    match f {
        Finish::Auto => vec![],
        Finish::Plain => vec![("quality", Json::Str("plain".into()))],
        Finish::Rolled(q, e) => {
            let mut out = match QUALITIES.iter().find(|(_, p)| p.odds == q.odds) {
                Some((name, p)) => {
                    let mut v = vec![("quality", Json::Str(name.to_string()))];
                    if p.least != q.least {
                        v.push(("least", Json::Num(q.least as f64)));
                    }
                    v
                }
                None => {
                    let mut v = vec![("quality", Json::Arr(q.odds.iter().map(|&x| Json::Num(x as f64)).collect()))];
                    if q.least != 0 {
                        v.push(("least", Json::Num(q.least as f64)));
                    }
                    v
                }
            };
            out.extend(ench(e));
            out
        }
        Finish::Fixed(r, e) => {
            let mut out = vec![("rarity", Json::Num(r as f64))];
            out.extend(ench(e));
            out
        }
    }
}

/// world.json's `"loot_pools"`: `{"id", "kind", "items": [{"item", "weight"}], ...finish}`.
fn read_pool(o: &Json, items: &crate::itemdef::Registry) -> Result<crate::loot::Pool, String> {
    use crate::loot::{Finish, Pool, POOL_KINDS};
    let id = text(o, "id")?;
    let at = |e: String| format!("pool \"{id}\": {e}");
    let kinds: Vec<&str> = POOL_KINDS.iter().map(|k| k.0).collect();
    let kind = POOL_KINDS[one_of(o, "kind", &kinds, None).map_err(at)?].1;
    let mut entries = Vec::new();
    for (n, e) in o.get("items").map(Json::items).unwrap_or(&[]).iter().enumerate() {
        let at = |x: String| at(format!("item {}: {x}", n + 1));
        let key = text(e, "item").map_err(at)?;
        let def = items.by_key(&key).filter(|i| !i.retired).ok_or_else(|| at(format!("items.json has no item \"{key}\"")))?.def;
        entries.push((def, int(e, "weight", 1.0, Some(1), (1, 1_000_000)).map_err(at)? as u32));
    }
    if entries.is_empty() {
        return Err(at("needs \"items\"".into()));
    }
    Ok(Pool { id: id.clone(), kind, entries, finish: read_finish(o).map_err(at)?.unwrap_or(Finish::Auto) })
}

fn unique(ids: &[&str], what: &str) -> Result<(), String> {
    for (i, id) in ids.iter().enumerate() {
        if id.is_empty() || ids[..i].contains(id) {
            return Err(format!("two {what} are both called \"{id}\", or one has no id"));
        }
    }
    Ok(())
}

fn read_shot(o: &Json) -> Result<ShotDef, String> {
    let path = o.get("path").cloned().unwrap_or(Json::Obj(vec![("kind".into(), Json::Str("straight".into()))]));
    let path = match one_of(&path, "kind", &PATH_NAMES, Some(0))? {
        1 => Path::Wave {
            amp_x100: int(&path, "width", 100.0, None, (0, 1000))? as i32,
            period: int(&path, "period_ticks", 1.0, None, (2, 600))? as u16,
            stagger: (int(&path, "stagger_deg", 1.0, Some(0), (0, 359))? * 65536 / 360) as u16,
        },
        2 => Path::Boomerang,
        3 => Path::Accel {
            x10: int(&path, "tiles_per_s2", 10.0, None, (-2000, 2000))? as i32,
            delay: int(&path, "delay_ticks", 1.0, Some(0), (0, 600))? as u16,
            cap_x10: int(&path, "speed_limit", 10.0, Some(0), (0, 600))? as i32,
        },
        4 => Path::Curve {
            deg_x10: int(&path, "deg_per_s", 10.0, None, (-7200, 7200))? as i32,
            delay: int(&path, "delay_ticks", 1.0, Some(0), (0, 600))? as u16,
            stop: int(&path, "turn_ticks", 1.0, Some(0), (0, 6000))? as u16,
        },
        5 => Path::Loop { size_x100: int(&path, "size", 100.0, None, (10, 6000))? as i32, period: int(&path, "period_ticks", 1.0, None, (2, 600))? as u16 },
        6 => Path::Orbit { deg_x10: int(&path, "deg_per_s", 10.0, None, (-7200, 7200))? as i32, radius_x100: int(&path, "radius", 100.0, None, (10, 6000))? as i32 },
        7 => Path::Beam { length_x100: int(&path, "length", 100.0, None, (50, 4000))? as i32, every: int(&path, "every_ticks", 1.0, Some(6), (2, 600))? as u16 },
        _ => Path::Straight,
    };
    Ok(ShotDef {
        id: text(o, "id")?,
        name: text(o, "name")?,
        speed_x10: int(o, "speed", 10.0, None, (1, 600))? as i32,
        life: int(o, "life_ticks", 1.0, None, (1, 600))? as u16,
        radius_x10: int(o, "radius", 10.0, None, (1, 50))? as i32,
        path,
        pierce: flag(o, "pierce"),
        armor_pierce: flag(o, "armor_pierce"),
        passes_cover: flag(o, "passes_cover"),
        chain: match o.get("chain") {
            Some(c) => {
                let at = |e: String| format!("chain: {e}");
                (int(c, "jumps", 1.0, None, (1, 5)).map_err(at)? as u8, int(c, "range", 10.0, Some(40), (5, 120)).map_err(at)? as u8, int(c, "keeps_pct", 1.0, Some(75), (1, 100)).map_err(at)? as u8)
            }
            None => (0, 0, 0),
        },
        shape: SHAPES[one_of(o, "shape", &SHAPE_NAMES, Some(0))?],
        color: color(o, "color", 0xFFFFFF)?,
        spin: flag(o, "spin"),
        sprite: match o.get("sprite") {
            None | Some(Json::Null) => None,
            Some(sp) => {
                let at = |e: String| format!("sprite: {e}");
                let anchor = match sp.get("anchor") {
                    Some(Json::Arr(a)) if a.len() == 2 => (a[0].num().unwrap_or(0.0) as i16, a[1].num().unwrap_or(0.0) as i16),
                    _ => return Err(at("needs \"anchor\": [x, y]".into())),
                };
                Some(ShotSprite {
                    file: text(sp, "file").map_err(at)?,
                    frames: int(sp, "frames", 1.0, Some(1), (1, 256)).map_err(at)? as u16,
                    anchor,
                    length_x100: int(sp, "length", 100.0, Some(100), (5, 2000)).map_err(at)? as u16,
                    fps: int(sp, "fps", 1.0, Some(20), (1, 120)).map_err(at)? as u16,
                    faces_deg: int(sp, "faces", 1.0, Some(0), (-360, 360)).map_err(at)? as i16,
                })
            }
        },
    })
}

/// A list of status ids (`"immune": ["stunned", "stasis"]`) as a bit mask.
fn status_mask(o: &Json, key: &str) -> Result<Option<crate::status::Mask>, String> {
    let Some(list) = o.get(key) else { return Ok(None) };
    let mut mask = 0;
    for it in list.items() {
        let id = it.str().ok_or_else(|| format!("\"{key}\" must be a list of status ids"))?;
        let i = crate::status::IDS.iter().position(|n| *n == id).ok_or_else(|| format!("\"{key}\": there is no status called \"{id}\""))?;
        mask |= 1 << i;
    }
    Ok(Some(mask))
}

fn status_list(mask: crate::status::Mask) -> Json {
    Json::Arr((0..crate::status::COUNT).filter(|&i| mask >> i & 1 != 0).map(|i| Json::Str(crate::status::IDS[i].to_string())).collect())
}

/// A part of a row that is there and not null.
fn part<'a>(o: &'a Json, key: &str) -> Option<&'a Json> {
    o.get(key).filter(|v| !matches!(v, Json::Null))
}

fn read_enemy(o: &Json, shots: &[&str], skins: &[&str], enemies: &[&str], devices: &[&str]) -> Result<MonsterDef, String> {
    let mut phases = Vec::new();
    for (i, p) in o.get("phases").map(Json::items).unwrap_or(&[]).iter().enumerate() {
        let at = |e: String| format!("phase {}: {e}", i + 1);
        let mut attacks = Vec::new();
        for (j, a) in p.get("attacks").map(Json::items).unwrap_or(&[]).iter().enumerate() {
            let at = |e: String| format!("phase {} attack {}: {e}", i + 1, j + 1);
            let angle = int(a, "angle", 10.0, Some(0), (-3600, 3600)).map_err(at)? as i32;
            attacks.push(Attack {
                shot: find(shots, a, "shot", "shot").map_err(at)? as u16,
                count: int(a, "count", 1.0, Some(1), (1, 64)).map_err(at)? as u8,
                spread_x10: int(a, "spread", 10.0, Some(0), (0, 3600)).map_err(at)? as i32,
                period: int(a, "every_ticks", 1.0, None, (1, 6000)).map_err(at)? as u16,
                offset: int(a, "delay_ticks", 1.0, Some(0), (0, 6000)).map_err(at)? as u16,
                aim: Aim::of(one_of(a, "aim", &AIM_NAMES, Some(0)).map_err(at)?, angle),
                dmg_pct: int(a, "damage", 1.0, Some(100), (0, 5000)).map_err(at)? as u16,
                inflict: if a.get("inflict").is_some() { one_of(a, "inflict", &crate::status::IDS, None).map_err(at)? as u8 } else { crate::class::NO_STATUS },
                inflict_x10: int(a, "inflict_secs", 10.0, Some(30), (0, 200)).map_err(at)? as u8,
                warn: if a.get("warn").is_some() { find(devices, a, "warn", "device").map_err(at)? as u16 + 1 } else { 0 },
            });
        }
        phases.push(Phase {
            below_pct: int(p, "below", 1.0, None, (1, 100)).map_err(at)? as u8,
            movement: Move::of(one_of(p, "move", &MOVE_NAMES, Some(0)).map_err(at)?, int(p, "distance", 1.0, Some(4), (0, 40)).map_err(at)? as i32),
            speed_pct: int(p, "speed", 1.0, Some(100), (0, 1000)).map_err(at)? as u16,
            attacks,
            immune: status_mask(p, "immune").map_err(at)?.unwrap_or(0),
            guard_x10: int(p, "guard_secs", 10.0, Some(0), (0, 6000)).map_err(at)? as u16,
            shield: match part(p, "shield") {
                Some(s) => {
                    let at = |e: String| format!("phase {} shield: {e}", i + 1);
                    Some(Shield {
                        hp_pct: int(s, "hp", 1.0, None, (1, 1000)).map_err(at)? as u16,
                        secs_x10: int(s, "secs", 10.0, None, (10, 6000)).map_err(at)? as u16,
                        stagger_x10: int(s, "stagger_secs", 10.0, Some(40), (0, 600)).map_err(at)? as u16,
                        heal_pct: int(s, "heal", 1.0, Some(0), (0, 100)).map_err(at)? as u8,
                    })
                }
                None => None,
            },
            adds: match part(p, "adds") {
                Some(a) => {
                    let at = |e: String| format!("phase {} adds: {e}", i + 1);
                    Some(Adds {
                        kind: find(enemies, a, "enemy", "enemy").map_err(at)? as u16,
                        count: int(a, "count", 1.0, Some(1), (1, 12)).map_err(at)? as u8,
                        radius_x10: int(a, "radius", 10.0, Some(30), (5, 120)).map_err(at)? as u8,
                        guarded: flag(a, "guarded"),
                    })
                }
                None => None,
            },
            hazard: match part(p, "hazard") {
                Some(h) => {
                    let at = |e: String| format!("phase {} hazard: {e}", i + 1);
                    Some(Hazard {
                        device: find(devices, h, "device", "device").map_err(at)? as u16,
                        count: int(h, "count", 1.0, Some(1), (1, 8)).map_err(at)? as u8,
                        radius_x10: int(h, "radius", 10.0, Some(40), (0, 150)).map_err(at)? as u8,
                        period: int(h, "every_ticks", 1.0, Some(0), (0, 6000)).map_err(at)? as u16,
                        on_target: flag(h, "on_target"),
                        dmg_pct: int(h, "damage", 1.0, Some(100), (0, 5000)).map_err(at)? as u16,
                    })
                }
                None => None,
            },
            becomes: match p.get("becomes") {
                Some(_) => Some(find(enemies, p, "becomes", "enemy").map_err(|e| format!("phase {}: {e}", i + 1))? as u16),
                None => None,
            },
        });
    }
    let def = MonsterDef {
        id: text(o, "id")?,
        name: text(o, "name")?,
        skin: find(skins, o, "skin", "skin")? as u16,
        boss: flag(o, "boss"),
        boss_loot: flag(o, "boss") && o.get("boss_loot").map_or(true, |v| v.bool() != Some(false)),
        hp_pct: int(o, "hp", 1.0, Some(100), (1, 1_000_000))? as u32,
        reward_pct: int(o, "reward", 1.0, Some(100), (0, 1_000_000))? as u32,
        radius_x10: int(o, "radius", 10.0, Some(6), (1, 60))? as i32,
        aggro: int(o, "aggro", 1.0, Some(9), (1, 40))? as i32,
        loot: one_of(o, "loot", &crate::item::LOOT_THEMES, Some(crate::item::loot_theme_for(&text(o, "id")?) as usize))? as u8,
        immune: status_mask(o, "immune")?.unwrap_or(if flag(o, "boss") { crate::status::BOSS_IMMUNE } else { 0 }),
        enrage: match part(o, "enrage") {
            Some(e) => {
                let at = |x: String| format!("enrage: {x}");
                Some(Enrage { secs: int(e, "secs", 1.0, None, (5, 3600)).map_err(at)? as u16, dmg_pct: int(e, "damage", 1.0, Some(150), (100, 1000)).map_err(at)? as u16, speed_pct: int(e, "speed", 1.0, Some(125), (100, 400)).map_err(at)? as u16 })
            }
            None => None,
        },
        stagger: match part(o, "stagger") {
            Some(e) => {
                let at = |x: String| format!("stagger: {x}");
                Some(Stagger {
                    hp_pct: int(e, "hp", 1.0, None, (1, 100)).map_err(at)? as u16,
                    window_x10: int(e, "window_secs", 10.0, Some(60), (5, 600)).map_err(at)? as u16,
                    secs_x10: int(e, "secs", 10.0, Some(30), (5, 600)).map_err(at)? as u16,
                    rest_x10: int(e, "rest_secs", 10.0, Some(100), (0, 6000)).map_err(at)? as u16,
                })
            }
            None => None,
        },
        budget: int(o, "bullet_budget", 1.0, Some(0), (0, 4000))? as u16,
        phases,
    };
    def.check(shots.len())?;
    Ok(def)
}

fn read_roles(o: Option<&Json>, clips: &[Clip]) -> Result<Roles, String> {
    let mut roles = [None; ROLES.len()];
    if let Some(Json::Obj(fields)) = o {
        for (role, clip) in fields {
            let r = ROLES.iter().position(|n| n == role).ok_or_else(|| format!("\"{role}\" is not a role; the roles are: {}", ROLES.join(", ")))?;
            let name = clip.str().unwrap_or_default();
            roles[r] = Some(clips.iter().position(|c| c.name == name).ok_or_else(|| format!("role \"{role}\": the rig has no clip called \"{name}\""))? as u8);
        }
    }
    Ok(roles)
}

fn pair(o: &Json, key: &str, range: (i64, i64)) -> Result<(i64, i64), String> {
    match o.get(key).map(Json::items) {
        Some([a, b]) => match (a.num(), b.num()) {
            (Some(a), Some(b)) if a >= range.0 as f64 && a <= range.1 as f64 && b >= range.0 as f64 && b <= range.1 as f64 => Ok((a as i64, b as i64)),
            _ => Err(format!("\"{key}\" must be two numbers between {} and {}", range.0, range.1)),
        },
        _ => Err(format!("needs \"{key}\": [x, y]")),
    }
}

fn read_rig(o: &Json) -> Result<Rig, String> {
    let mut clips = Vec::new();
    for c in o.get("clips").map(Json::items).unwrap_or(&[]) {
        let name = text(c, "name")?;
        let at = |e: String| format!("clip \"{name}\": {e}");
        clips.push(Clip {
            file: c.get("file").and_then(Json::str).map(str::to_string).unwrap_or_else(|| format!("{name}.png")),
            frames: int(c, "frames", 1.0, None, (1, 256)).map_err(at)? as u16,
            fps: int(c, "fps", 1.0, Some(12), (1, 60)).map_err(at)? as u16,
            looping: c.get("loop").and_then(Json::bool).unwrap_or(true),
            name: name.clone(),
        });
    }
    let (cell, anchor) = (pair(o, "cell", (1, 1024))?, pair(o, "anchor", (-1024, 2048))?);
    Ok(Rig {
        id: text(o, "id")?,
        cell: (cell.0 as u16, cell.1 as u16),
        anchor: (anchor.0 as i16, anchor.1 as i16),
        dirs: int(o, "dirs", 1.0, Some(8), (1, 32))? as u8,
        first_deg: int(o, "first_faces_deg", 1.0, Some(0), (0, 359))? as i32,
        clockwise: o.get("clockwise").and_then(Json::bool).unwrap_or(true),
        tile_px: int(o, "tile_px", 1.0, None, (1, 1024))? as u16,
        smooth: flag(o, "smooth"),
        roles: read_roles(o.get("roles"), &clips)?,
        clips,
        torso_bob: o
            .get("torso_bob")
            .map(Json::items)
            .unwrap_or(&[])
            .iter()
            .map(|row| row.items().chunks_exact(2).map(|p| (p[0].num().unwrap_or(0.0).clamp(-127.0, 127.0) as i8, p[1].num().unwrap_or(0.0).clamp(-127.0, 127.0) as i8)).collect())
            .collect(),
    })
}

fn read_skin(o: &Json, rigs: &[Rig]) -> Result<Skin, String> {
    let ids: Vec<&str> = rigs.iter().map(|r| r.id.as_str()).collect();
    let rig = find(&ids, o, "rig", "rig")?;
    let mut layers = Vec::new();
    for l in o.get("layers").map(Json::items).unwrap_or(&[]) {
        layers.push(Layer { folder: text(l, "folder")?, tint: color(l, "tint", 0xFFFFFF)?, gain_pct: int(l, "gain", 100.0, Some(100), (0, 400))? as u16 });
    }
    Ok(Skin {
        id: text(o, "id")?,
        rig: rig as u16,
        layers,
        scale_pct: int(o, "scale", 100.0, Some(100), (5, 2000))? as u16,
        bob_x100: int(o, "bob", 100.0, Some(0), (0, 200))? as u16,
        roles: read_roles(o.get("roles"), &rigs[rig].clips)?,
    })
}

/// world.json's `weapon_fx`: which projectile a weapon fires, by its family, tier and
/// enchantments. Only the look differs: a rule's shot must fly exactly like its family's own
/// (speed, life, size, path, piercing), so balance never depends on it. The first rule that
/// matches wins; a weapon no rule matches fires its family's shot.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct WeaponFx {
    /// Weapon family: an index into `item::WEAPON_KINDS`.
    pub family: u8,
    /// Tiers it applies to, inclusive.
    pub tiers: (u8, u8),
    /// An enchantment the weapon must carry (an index into `item::ENCHANTS`).
    pub enchant: Option<u8>,
    /// A variant the weapon must be (`item::WEAPON_VARIANTS`, its number within the family).
    pub variant: Option<u8>,
    /// One item (its `items.json` key): a special unique's own look (FX-009).
    pub item: Option<String>,
    pub shot: u16,
}

fn read_weapon_fx(o: &Json, shots: &[&str]) -> Result<WeaponFx, String> {
    let fam = text(o, "weapon")?;
    let family = crate::item::WEAPON_KINDS.iter().position(|k| k.eq_ignore_ascii_case(&fam)).ok_or_else(|| format!("no weapon family \"{fam}\" (one of {:?})", crate::item::WEAPON_KINDS))? as u8;
    let tiers = match o.get("tiers") {
        Some(Json::Arr(a)) if a.len() == 2 => (a[0].num().unwrap_or(0.0) as u8, a[1].num().unwrap_or(0.0) as u8),
        None | Some(Json::Null) => (0, u8::MAX),
        _ => return Err("\"tiers\" is [lowest, highest]".into()),
    };
    let enchant = match o.get("enchant").and_then(Json::str) {
        None => None,
        Some(name) => Some(crate::item::ENCHANTS.iter().position(|e| !e.name.is_empty() && e.name.eq_ignore_ascii_case(name)).ok_or_else(|| format!("no enchantment \"{name}\""))? as u8),
    };
    let variant = match o.get("variant").and_then(Json::str) {
        None => None,
        Some(name) => Some(
            (1..=crate::item::WEAPON_VARIANTS.len() as u8)
                .find(|&v| crate::item::variant_def(family, v).is_some_and(|d| d.2.eq_ignore_ascii_case(name)))
                .ok_or_else(|| format!("{fam} has no variant \"{name}\""))?,
        ),
    };
    let shot = find(shots, o, "shot", "shot")? as u16;
    let item = o.get("item").and_then(Json::str).map(str::to_string);
    Ok(WeaponFx { family, tiers, enchant, variant, item, shot })
}

#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct RegionDef {
    pub enemies: Vec<u16>,
    pub boss: Option<u16>,
}

/// One status effect and how long: `{"status": "slowed", "secs": 3}`.
fn status_for(o: &Json, key: &str) -> Result<(u8, u8), String> {
    let Some(v) = o.get(key) else { return Ok((u8::MAX, 0)) };
    let at = |e: String| format!("{key}: {e}");
    let i = one_of(v, "status", &crate::status::IDS, None).map_err(at)?;
    Ok((i as u8, int(v, "secs", 10.0, None, (1, 255)).map_err(at)? as u8))
}

fn read_fire(o: &Json, shots: &[&str], timed: bool) -> Result<crate::device::Fire, String> {
    Ok(crate::device::Fire {
        shot: find(shots, o, "shot", "shot")? as u16,
        shots: int(o, "shots", 1.0, Some(1), (1, 60))? as u8,
        spread_deg: int(o, "spread_deg", 1.0, Some(0), (0, 180))? as u16,
        dmg_pct: int(o, "damage_pct", 1.0, Some(100), (0, 2000))? as u16,
        period: if timed { int(o, "every_ticks", 1.0, None, (3, 6000))? as u16 } else { 0 },
        range_x10: if timed { int(o, "range", 10.0, Some(80), (5, 200))? as u16 } else { 0 },
        inflict: status_for(o, "inflict")?,
    })
}

/// world.json's `forms`: see `form.rs`.
fn read_form(o: &Json, shots: &[&str], skins: &[&str]) -> Result<crate::form::FormDef, String> {
    let id = text(o, "id")?;
    Ok(crate::form::FormDef {
        name: o.get("name").and_then(Json::str).unwrap_or(&id).to_string(),
        skin: match o.get("skin").filter(|v| !matches!(v, Json::Null)) {
            Some(_) => Some(find(skins, o, "skin", "skin")? as u16),
            None => None,
        },
        speed_pct: int(o, "speed_pct", 1.0, Some(100), (10, 300))? as u16,
        rate_pct: int(o, "fire_rate_pct", 1.0, Some(100), (10, 400))? as u16,
        dmg_pct: int(o, "damage_pct", 1.0, Some(100), (0, 500))? as u16,
        def_add: int(o, "defense", 1.0, Some(0), (-100, 100))? as i16,
        casts: o.get("casts").and_then(Json::bool).unwrap_or(true),
        immune: status_mask(o, "immune")?.unwrap_or(0),
        hexed: flag(o, "hexed"),
        weapon: match o.get("weapon").filter(|v| !matches!(v, Json::Null)) {
            Some(w) => {
                let at = |e: String| format!("weapon: {e}");
                Some((find(shots, w, "shot", "shot").map_err(at)? as u16, int(w, "shots", 1.0, Some(1), (1, 20)).map_err(at)? as u8, int(w, "spread_deg", 1.0, Some(0), (0, 180)).map_err(at)? as u16))
            }
            None => None,
        },
        inflict: status_for(o, "inflict")?,
        src: o.write(),
        id,
    })
}

/// world.json's `sets`: see `set.rs`. Pieces are named by their text ids in items.json.
fn read_set(o: &Json, items: &crate::itemdef::Registry, devices: &[&str]) -> Result<crate::set::SetDef, String> {
    use crate::set::*;
    let id = text(o, "id")?;
    let mut pieces = Vec::new();
    for p in o.get("pieces").map(Json::items).unwrap_or(&[]) {
        let key = p.str().ok_or("\"pieces\" must be a list of item text ids")?;
        let def = items.by_key(key).ok_or_else(|| format!("pieces: items.json has no item \"{key}\""))?;
        if pieces.contains(&def.def) {
            return Err(format!("pieces: \"{key}\" is listed twice"));
        }
        pieces.push(def.def);
    }
    if pieces.is_empty() || pieces.len() > 8 {
        return Err("a set has one to eight pieces".into());
    }
    let mut thresholds = Vec::new();
    for t in o.get("bonuses").map(Json::items).unwrap_or(&[]) {
        let at = |e: String| format!("bonuses: {e}");
        let n = int(t, "pieces", 1.0, None, (1, pieces.len() as i64)).map_err(at)? as u8;
        if thresholds.iter().any(|x: &Threshold| x.pieces >= n) {
            return Err("bonuses: list them by \"pieces\", fewest first, each count once".into());
        }
        let mut stats = [0i16; crate::class::STAT_COUNT];
        if let Some(st) = t.get("stats") {
            for (i, name) in crate::class::STAT_NAMES.iter().enumerate() {
                stats[i] = int(st, &name.to_lowercase(), 1.0, Some(0), (-500, 500)).map_err(at)? as i16;
            }
        }
        let proc = match t.get("proc").filter(|v| !matches!(v, Json::Null)) {
            Some(p) => {
                let at = |e: String| format!("proc: {e}");
                let status = match p.get("status").and_then(Json::str) {
                    Some(name) => crate::status::IDS.iter().position(|n| *n == name).ok_or_else(|| format!("proc: there is no status called \"{name}\""))? as u8,
                    None => crate::class::NO_STATUS,
                };
                let echo_ticks = int(p, "echo_ticks", 1.0, Some(0), (0, 90)).map_err(at)? as u16;
                let pr = Proc {
                    on: one_of(p, "on", &ON_NAMES, None).map_err(at)? as u8,
                    every: int(p, "every", 1.0, Some(1), (1, 50)).map_err(at)? as u8,
                    status,
                    // An attack echo fires the weapon's own volley again: it leaves no device.
                    device: if echo_ticks > 0 && p.get("device").is_none() { String::new() } else { devices[find(devices, p, "device", "device").map_err(at)?].to_string() },
                    power_pct: int(p, "power_pct", 1.0, Some(100), (1, 1000)).map_err(at)? as u16,
                    cooldown_ticks: int(p, "cooldown_ticks", 1.0, Some(0), (0, 18_000)).map_err(at)? as u16,
                    spreads: int(p, "spreads", 1.0, Some(0), (0, 8)).map_err(at)? as u8,
                    at_reach: flag(p, "at_reach"),
                    mana: int(p, "mana", 1.0, Some(0), (0, 60_000)).map_err(at)? as u16,
                    echo_ticks,
                    chain_targets: int(p, "chain_targets", 1.0, Some(0), (0, 48)).map_err(at)? as u8,
                    chain_total: int(p, "chain_total", 1.0, Some(0), (0, 1000)).map_err(at)? as u16,
                    chain_keep_pct: int(p, "chain_keep_pct", 1.0, Some(100), (1, 100)).map_err(at)? as u8,
                };
                if pr.echo_ticks > 0 && (pr.on != ON_ATTACK || !pr.device.is_empty()) {
                    return Err("proc: \"echo_ticks\" is for an attack proc with no device".into());
                }
                if pr.spreads == 0 && (pr.chain_targets > 0 || pr.chain_total > 0 || pr.chain_keep_pct < 100) {
                    return Err("proc: the chain limits are for a proc that \"spreads\"".into());
                }
                if pr.spreads > 0 && (pr.on != ON_KILL || pr.status == crate::class::NO_STATUS) {
                    return Err("proc: \"spreads\" is for a kill proc that names a status".into());
                }
                if pr.at_reach && pr.on != ON_ATTACK {
                    return Err("proc: \"at_reach\" is for an attack proc".into());
                }
                if (pr.on == ON_MANA) != (pr.mana > 0) {
                    return Err("proc: a mana proc needs \"mana\", and only a mana proc has one".into());
                }
                Some(pr)
            }
            None => None,
        };
        let mut fx = [0i16; FX_COUNT];
        for (i, name) in FX_NAMES.iter().enumerate() {
            fx[i] = int(t, name, 1.0, Some(0), (0, 100)).map_err(at)? as i16;
        }
        thresholds.push(Threshold { pieces: n, stats, fx, dmg_pct: int(t, "weapon_damage_pct", 1.0, Some(0), (-50, 100)).map_err(at)? as i16, proc });
    }
    if thresholds.is_empty() {
        return Err("a set needs at least one entry in \"bonuses\"".into());
    }
    Ok(SetDef { name: o.get("name").and_then(Json::str).unwrap_or(&id).to_string(), pieces, thresholds, src: o.write(), id })
}

/// world.json's `devices`: see `device.rs`.
fn read_device(o: &Json, shots: &[&str], skins: &[&str], earlier: &[&str]) -> Result<crate::device::DeviceDef, String> {
    use crate::device::*;
    let id = text(o, "id")?;
    let part = |key: &'static str| o.get(key).filter(|v| !matches!(v, Json::Null));
    let d = DeviceDef {
        name: o.get("name").and_then(Json::str).unwrap_or(&id).to_string(),
        skin: match part("skin") {
            Some(_) => Some(find(skins, o, "skin", "skin")? as u16),
            None => None,
        },
        color: color(o, "color", 0xFFFFFF)?,
        motion: one_of(o, "motion", &MOTION_NAMES, Some(0))? as u8,
        life: int(o, "life_ticks", 1.0, None, (1, 18_000))? as u16,
        flight: int(o, "flight_ticks", 1.0, Some(0), (0, 300))? as u16,
        hp: int(o, "hp", 1.0, Some(0), (0, 60_000))? as u16,
        radius_x10: int(o, "radius", 10.0, Some(4), (1, 50))? as u8,
        limit: int(o, "limit", 1.0, Some(1), (1, MAX_PER_OWNER as i64))? as u8,
        keeps: flag(o, "keeps"),
        taunt: flag(o, "taunt"),
        follow_x10: int(o, "follow", 10.0, Some(20), (5, 100))? as u8,
        seek: (int(o, "speed", 10.0, Some(60), (5, 300))? as u16, int(o, "turn_deg_per_s", 1.0, Some(240), (0, 3600))? as u16, int(o, "seek_range", 10.0, Some(80), (5, 200))? as u16),
        fire: match part("fire") {
            Some(f) => Some(read_fire(f, shots, true).map_err(|e| format!("fire: {e}"))?),
            None => None,
        },
        pulse: match part("pulse") {
            Some(p) => {
                let at = |e: String| format!("pulse: {e}");
                Some(Pulse {
                    period: int(p, "every_ticks", 1.0, None, (3, 6000)).map_err(at)? as u16,
                    radius_x10: int(p, "radius", 10.0, None, (5, 200)).map_err(at)? as u16,
                    heal_pct: int(p, "heal_pct", 1.0, Some(0), (0, 2000)).map_err(at)? as u16,
                    dmg_pct: int(p, "damage_pct", 1.0, Some(0), (0, 2000)).map_err(at)? as u16,
                    ally: status_for(p, "ally").map_err(at)?,
                    enemy: status_for(p, "enemy").map_err(at)?,
                    cleanse: flag(p, "cleanse"),
                    enemy2: status_for(p, "enemy2").map_err(at)?,
                    pull_x10: int(p, "pull", 10.0, Some(0), (0, 50)).map_err(at)? as u16,
                    spare_bosses: flag(p, "spare_bosses"),
                })
            }
            None => None,
        },
        trigger: match part("trigger") {
            Some(t) => Some((int(t, "arm_ticks", 1.0, Some(15), (0, 600)).map_err(|e| format!("trigger: {e}"))? as u16, int(t, "radius", 10.0, None, (3, 100)).map_err(|e| format!("trigger: {e}"))? as u16)),
            None => None,
        },
        burst: match part("burst") {
            Some(f) => Some(read_fire(f, shots, false).map_err(|e| format!("burst: {e}"))?),
            None => None,
        },
        fuse: flag(o, "fuse"),
        delay: int(o, "delay_ticks", 1.0, Some(0), (0, 300))? as u16,
        mark: match part("mark") {
            Some(m) => {
                let at = |e: String| format!("mark: {e}");
                let shape = one_of(m, "shape", &crate::device::MARK_NAMES, None).map_err(at)? as u8;
                Some(crate::device::Mark {
                    shape,
                    len_x10: int(m, "length", 10.0, None, (5, 250)).map_err(at)? as u8,
                    width: if shape == crate::device::MARK_CONE { int(m, "arc", 1.0, None, (5, 360)).map_err(at)? as u16 } else { int(m, "width", 10.0, Some(10), (2, 100)).map_err(at)? as u16 },
                })
            }
            None => None,
        },
        objective: int(o, "objective_secs", 1.0, Some(0), (0, 60))? as u8,
        leaves: match part("leaves") {
            Some(l) => {
                let at = |e: String| format!("leaves: {e} (a device leaves only a row above its own)");
                Some((find(earlier, l, "device", "device").map_err(at)? as u16, int(l, "count", 1.0, Some(1), (1, 8)).map_err(at)? as u8, int(l, "scatter", 10.0, Some(0), (0, 80)).map_err(at)? as u8, int(l, "power_pct", 1.0, Some(100), (1, 1000)).map_err(at)? as u16))
            }
            None => None,
        },
        look: match part("look_of") {
            Some(_) => {
                let of = find(earlier, o, "look_of", "device").map_err(|e| format!("look_of: {e} (a look is of a row above its own)"))? as u16;
                let items: Vec<String> = o.get("look_items").map(Json::items).unwrap_or(&[]).iter().filter_map(|k| k.str().map(str::to_string)).collect();
                if items.is_empty() {
                    return Err("a \"look_of\" row needs \"look_items\": the items whose holders get it".into());
                }
                Some((of, items))
            }
            None => None,
        },
        src: o.write(),
        id,
    };
    if d.motion == THROWN && (d.flight == 0 || d.flight >= d.life) {
        return Err("a thrown device needs \"flight_ticks\" above 0 and below \"life_ticks\"".into());
    }
    if d.mark.is_some() && (d.pulse.is_some() || d.burst.is_some() || d.fire.is_some() || d.trigger.is_some() || d.hp > 0 || d.life > 150) {
        return Err("a \"mark\" only shows: no pulse, burst, fire, trigger or hp, and at most 150 \"life_ticks\"".into());
    }
    if (d.trigger.is_some() || d.fuse) && d.burst.is_none() && d.pulse.is_none() {
        return Err("a trigger or a fuse needs a \"burst\" or a \"pulse\" to set off".into());
    }
    Ok(d)
}

/// world.json's `regions`: one entry per kind of region that has its own inhabitants.
fn read_regions(v: Option<&Json>, enemies: &[&str]) -> Result<Vec<RegionDef>, String> {
    let mut out = vec![RegionDef::default(); crate::zones::THEMES];
    for o in v.map(Json::items).unwrap_or(&[]) {
        let id = text(o, "id")?;
        let at = |e: String| format!("world.json: region \"{id}\": {e}");
        let t = crate::zones::THEME_IDS.iter().position(|&t| t == id).ok_or_else(|| at(format!("no such region (there are {})", crate::zones::THEME_IDS.join(", "))))?;
        for e in o.get("enemies").map(Json::items).unwrap_or(&[]) {
            out[t].enemies.push(find_id(enemies, e, "enemy").map_err(at)? as u16);
        }
        if let Some(b) = o.get("boss") {
            out[t].boss = Some(find_id(enemies, b, "enemy").map_err(at)? as u16);
        }
    }
    Ok(out)
}

fn read_poi(o: &Json, enemies: &[&str]) -> Result<PoiDef, String> {
    let id = text(o, "id")?;
    let mut p = PoiDef::new(&id);
    p.name = o.get("name").and_then(Json::str).unwrap_or(&id).to_string();
    let rows: Vec<&str> = o.get("rows").map(Json::items).unwrap_or(&[]).iter().filter_map(Json::str).collect();
    p.set_rows(&rows)?;
    // Hand-placed props and bare areas (EDIT-010), as `PoiDef::extra_lines`.
    for l in o.get("extra").map(Json::items).unwrap_or(&[]).iter().filter_map(Json::str) {
        p.read_extra(l)?;
    }
    let rings = o.get("rings").map(Json::items).unwrap_or(&[]);
    let ring = |i: usize, d: f64| rings.get(i).and_then(Json::num).unwrap_or(d).clamp(1.0, crate::terrain::RINGS as f64) as u8;
    p.rings = (ring(0, 1.0), ring(1, 5.0));
    for v in o.get("enemies").map(Json::items).unwrap_or(&[]) {
        p.kinds.push(find_id(enemies, v, "enemy")? as u16);
    }
    if p.rings.1 < p.rings.0 {
        return Err("rings: the second must not be below the first".into());
    }
    p.count = int(o, "count", 1.0, Some(1), (0, 50))? as u8;
    Ok(p)
}

fn read_dungeon(o: &Json, enemies: &[&str], devices: &[&str]) -> Result<DungeonDef, String> {
    let mut dropped_by = Vec::new();
    for v in o.get("dropped_by").map(Json::items).unwrap_or(&[]) {
        dropped_by.push(find_id(enemies, v, "enemy")? as u16);
    }
    let mut minions = Vec::new();
    for v in o.get("minions").map(Json::items).unwrap_or(&[]) {
        minions.push(find_id(enemies, v, "enemy")? as u16);
    }
    let mut elites = Vec::new();
    for v in o.get("elites").map(Json::items).unwrap_or(&[]) {
        elites.push(find_id(enemies, v, "enemy")? as u16);
    }
    Ok(DungeonDef {
        id: text(o, "id")?,
        name: text(o, "name")?,
        tier: int(o, "tier", 1.0, None, (1, crate::terrain::RINGS as i64))? as u8,
        danger: {
            let tier = int(o, "tier", 1.0, None, (1, crate::terrain::RINGS as i64))?;
            int(o, "danger", 1.0, Some(tier), (tier, crate::dungeon::MAX_DANGER as i64))? as u8
        },
        minion: find(enemies, o, "minion", "enemy")? as u16,
        boss: find(enemies, o, "boss", "enemy")? as u16,
        dropped_by,
        drop_per_1000: int(o, "drop_per_1000", 1.0, Some(0), (0, 1000))? as u32,
        in_world: flag(o, "in_world"),
        realm_elites: match part(o, "realm_elites") {
            Some(re) => Some((
                int(re, "from_ring", 1.0, None, (1, crate::terrain::RINGS as i64)).map_err(|e| format!("realm_elites: {e}"))? as u8,
                int(re, "per_1000", 1.0, None, (1, 1000)).map_err(|e| format!("realm_elites: {e}"))? as u16,
            )),
            None => None,
        },
        event: flag(o, "event"),
        color: color(o, "color", 0xFFFFFF)?,
        minions,
        elites,
        style: match o.get("style").and_then(Json::str) {
            None => crate::dens::CAVE,
            Some(id) => crate::dens::STYLE_IDS.iter().position(|&s| s == id).ok_or_else(|| format!("style: unknown \"{id}\" (one of {:?})", crate::dens::STYLE_IDS))? as u8,
        },
        legendary: flag(o, "legendary"),
        portal: match o.get("portal").and_then(Json::str) {
            None => crate::dungeon::portal_for_tier(int(o, "tier", 1.0, None, (1, crate::terrain::RINGS as i64))? as u8),
            Some(id) => crate::dungeon::PORTAL_THEMES.iter().position(|&s| s == id).ok_or_else(|| format!("portal: unknown \"{id}\" (one of {:?})", crate::dungeon::PORTAL_THEMES))? as u8,
        },
        objective: match part(o, "objective") {
            Some(ob) => Some((find(devices, ob, "device", "device").map_err(|e| format!("objective: {e}"))? as u16, int(ob, "count", 1.0, Some(2), (1, 6)).map_err(|e| format!("objective: {e}"))? as u8)),
            None => None,
        },
        // Joined up by id once every dungeon is read (see `read_dungeons`' caller).
        next: None,
        // Read once the item registry is (`Content::parse`).
        loot: Vec::new(),
        older_loot: Vec::new(),
        rule: read_rule(o, false)?,
        boss_rules: {
            let mut v = Vec::new();
            for (n, b) in o.get("boss_loot").map(Json::items).unwrap_or(&[]).iter().enumerate() {
                let at = |e: String| format!("boss_loot {}: {e}", n + 1);
                let k = find(enemies, b, "enemy", "enemy").map_err(at)? as u16;
                if v.iter().any(|(x, _)| *x == k) {
                    return Err(at("this enemy has a rule already".into()));
                }
                v.push((k, read_rule(b, true).map_err(at)?));
            }
            v
        },
        status: one_of(o, "status", &crate::report::STATUS_IDS, Some(crate::report::CONFIGURED as usize))? as u8,
    })
}

/// Read each item of a file's list, saying which item an error is in.
fn each<T>(file: &str, list: &Json, mut read: impl FnMut(&Json) -> Result<T, String>) -> Result<Vec<T>, String> {
    list.items()
        .iter()
        .enumerate()
        .map(|(i, o)| {
            read(o).map_err(|e| {
                let who = o.get("id").and_then(Json::str).map_or(format!("entry {}", i + 1), |id| format!("\"{id}\""));
                format!("{file}: {who}: {e}")
            })
        })
        .collect()
}

fn fnv(text: &str, mut h: u64) -> u64 {
    for b in text.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100_0000_01B3);
    }
    h
}

impl Content {
    pub fn parse(files: &Files) -> Result<Content, String> {
        let doc = |name: &str, text: &str| Json::parse(text).map_err(|e| format!("{name}: {e}"));
        let (shots_doc, enemies_doc, skins_doc, world) = (doc("shots.json", &files.shots)?, doc("enemies.json", &files.enemies)?, doc("skins.json", &files.skins)?, doc("world.json", &files.world)?);

        let shots = each("shots.json", &shots_doc, read_shot)?;
        let shot_ids: Vec<&str> = shots.iter().map(|s| s.id.as_str()).collect();
        let rigs = each("skins.json", skins_doc.get("rigs").unwrap_or(&Json::Null), read_rig)?;
        let skins = each("skins.json", skins_doc.get("skins").unwrap_or(&Json::Null), |o| read_skin(o, &rigs))?;
        let skin_ids: Vec<&str> = skins.iter().map(|s| s.id.as_str()).collect();
        // Enemies name each other (adds) and devices (hazards) by id, wherever those rows are.
        let id_of = |o: &Json| o.get("id").and_then(Json::str).unwrap_or("").to_string();
        let (enemy_names, device_names): (Vec<String>, Vec<String>) = (enemies_doc.items().iter().map(id_of).collect(), world.get("devices").map(Json::items).unwrap_or(&[]).iter().map(id_of).collect());
        let (enemy_names, device_names): (Vec<&str>, Vec<&str>) = (enemy_names.iter().map(String::as_str).collect(), device_names.iter().map(String::as_str).collect());
        let monsters = each("enemies.json", &enemies_doc, |o| read_enemy(o, &shot_ids, &skin_ids, &enemy_names, &device_names))?;
        if let Some(m) = monsters.iter().find(|m| m.phases.iter().filter_map(|p| p.adds).any(|a| monsters[a.kind as usize].phases.iter().any(|q| q.adds.is_some()))) {
            return Err(format!("enemies.json: \"{}\": an enemy it calls in calls in others itself", m.id));
        }
        // A declared bullet budget is a promise the pack must keep.
        for m in monsters.iter().filter(|m| m.budget > 0) {
            let peak = m.peak_bullets(|s| shots[s as usize].life);
            if peak > m.budget as u32 {
                return Err(format!("enemies.json: \"{}\": up to {peak} of its bullets are in the air at once, over its bullet_budget of {}", m.id, m.budget));
            }
        }
        let enemy_ids: Vec<&str> = monsters.iter().map(|m| m.id.as_str()).collect();
        let mut dungeons = each("world.json", world.get("dungeons").unwrap_or(&Json::Null), |o| read_dungeon(o, &enemy_ids, &device_names))?;
        let dungeon_ids: Vec<String> = dungeons.iter().map(|d| d.id.clone()).collect();
        for (d, o) in dungeons.iter_mut().zip(world.get("dungeons").map(Json::items).unwrap_or(&[])) {
            if let Some(next) = o.get("next").and_then(Json::str) {
                let i = dungeon_ids.iter().position(|id| id == next).ok_or_else(|| format!("world.json: dungeon \"{}\": next: no dungeon \"{next}\"", d.id))?;
                d.next = Some(i as u8);
            }
        }

        let realm = world.get("realm").ok_or("world.json: needs \"realm\"")?;
        let mut tiers = Vec::new();
        for (i, t) in realm.get("tiers").map(Json::items).unwrap_or(&[]).iter().enumerate() {
            let at = |e: String| format!("world.json: realm tier {}: {e}", i + 1);
            tiers.push([find(&enemy_ids, t, "plain", "enemy").map_err(at)? as u16, find(&enemy_ids, t, "harsh", "enemy").map_err(at)? as u16]);
        }
        let mut lairs = Vec::new();
        for v in realm.get("lairs").map(Json::items).unwrap_or(&[]) {
            lairs.push(find_id(&enemy_ids, v, "enemy").map_err(|e| format!("world.json: realm lairs: {e}"))? as u16);
        }

        let pois = each("world.json", world.get("pois").unwrap_or(&Json::Null), |o| read_poi(o, &enemy_ids))?;

        let regions = read_regions(world.get("regions"), &enemy_ids)?;
        let weapon_fx = each("world.json", world.get("weapon_fx").unwrap_or(&Json::Null), |o| read_weapon_fx(o, &shot_ids))?;
        let device_rows = world.get("devices").map(Json::items).unwrap_or(&[]);
        let device_ids: Vec<&str> = device_rows.iter().map(|o| o.get("id").and_then(Json::str).unwrap_or("")).collect();
        let mut row = 0;
        let devices = each("world.json", world.get("devices").unwrap_or(&Json::Null), |o| {
            row += 1;
            read_device(o, &shot_ids, &skin_ids, &device_ids[..row - 1])
        })?;
        // An attack's warning is a mark, and is over before the attack comes round again.
        for m in &monsters {
            for a in m.phases.iter().flat_map(|p| &p.attacks).filter(|a| a.warn > 0) {
                let d = &devices[a.warn as usize - 1];
                if d.mark.is_none() || d.life >= a.period {
                    return Err(format!("enemies.json: \"{}\": \"warn\": \"{}\" must be a device with a \"mark\" that lasts less than the attack's every_ticks", m.id, d.id));
                }
            }
        }
        let forms = each("world.json", world.get("forms").unwrap_or(&Json::Null), |o| read_form(o, &shot_ids, &skin_ids))?;
        // The item registry: the file's, checked against what the game can make; a pack
        // without the file gets the code's own.
        let items = if files.items.trim().is_empty() { crate::itemdef::Registry::generated() } else { crate::itemdef::Registry::parse(&files.items)? };
        items.check_against_code()?;
        crate::itemdef::use_names(&items);
        crate::itemdef::use_stats(&items);
        crate::itemdef::use_values(&items);
        crate::itemdef::use_guides(&items);
        crate::itemdef::use_categories(&items);
        crate::itemdef::use_patterns(&items, &shot_ids)?;
        // Loot pools, and where each is rolled (`loot::Pool`, `loot::PoolRoll`).
        let pools = each("world.json", world.get("loot_pools").unwrap_or(&Json::Null), |o| read_pool(o, &items))?;
        unique(&pools.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(), "loot pools")?;
        let pool_ids: Vec<&str> = pools.iter().map(|p| p.id.as_str()).collect();
        let dungeon_names: Vec<String> = dungeons.iter().map(|d| d.id.clone()).collect();
        let dungeon_refs: Vec<&str> = dungeon_names.iter().map(String::as_str).collect();
        let mut pool_rolls = Vec::new();
        for (n, o) in world.get("pool_rolls").map(Json::items).unwrap_or(&[]).iter().enumerate() {
            use crate::loot::RollAt;
            let at = |e: String| format!("world.json: pool_rolls {}: {e}", n + 1);
            let pool = find(&pool_ids, o, "pool", "loot pool").map_err(at)? as u16;
            let wheres = ["enemy", "region", "dungeon", "event", "anywhere"];
            let given: Vec<&str> = wheres.iter().copied().filter(|w| o.get(w).is_some()).collect();
            if given.len() != 1 {
                return Err(at("give exactly one of \"enemy\", \"region\", \"dungeon\", \"event\" or \"anywhere\"".into()));
            }
            let place = match given[0] {
                "enemy" => RollAt::Enemy(find(&enemy_ids, o, "enemy", "enemy").map_err(at)? as u16),
                "region" => RollAt::Region(find(&crate::zones::THEME_IDS, o, "region", "region").map_err(at)? as u8),
                "dungeon" => RollAt::Dungeon(find(&dungeon_refs, o, "dungeon", "dungeon").map_err(at)? as u8),
                "event" => RollAt::Event(one_of(o, "event", &["any", "world", "holiday"], None).map_err(at)? as u8),
                _ => RollAt::Anywhere,
            };
            pool_rolls.push(crate::loot::PoolRoll { pool, at: place, per_1000: int(o, "per_1000", 1.0, None, (1, 1000)).map_err(at)? as u16, bosses_only: flag(o, "bosses_only") });
        }
        // Dungeon loot tables name items by their text ids and enemies by theirs.
        for (d, o) in dungeons.iter_mut().zip(world.get("dungeons").map(Json::items).unwrap_or(&[])) {
            // `"older_loot"` (PC-02/PC-04, `--older-dungeon-loot`): the same rows, in their own list.
            let lists = [("loot", o.get("loot")), ("older_loot", o.get("older_loot"))];
            for (list, n, l) in lists.iter().flat_map(|&(name, v)| v.map(Json::items).unwrap_or(&[]).iter().enumerate().map(move |(n, l)| (name, n, l))) {
                let older = list == "older_loot";
                let at = |e: String| format!("world.json: dungeon \"{}\": {list} {}: {e}", d.id, n + 1);
                let (def, pool) = match (l.get("item"), l.get("pool")) {
                    (Some(_), None) => {
                        let key = text(l, "item").map_err(at)?;
                        (items.by_key(&key).filter(|i| !i.retired).ok_or_else(|| at(format!("items.json has no item \"{key}\"")))?.def, None)
                    }
                    (None, Some(_)) => (0, Some(find(&pool_ids, l, "pool", "loot pool").map_err(at)? as u16)),
                    _ => return Err(at("give \"item\" or \"pool\"".into())),
                };
                let from = if l.get("from").is_some() { find(&enemy_ids, l, "from", "enemy").map_err(at)? as u16 } else { d.boss };
                // Nothing said: `Auto` (the dungeon's or boss's `loot_finish`, else the loot
                // configuration's profile; `LootConfig::row_finish`).
                let finish = read_finish(l).map_err(at)?.unwrap_or_default();
                // SB-01 (`--ut-homes`): the candidate's chance; a row only the candidate rolls has
                // `per_1000` 0.
                let homes_per_1000 = if l.get("homes_per_1000").is_some() { Some(int(l, "homes_per_1000", 1.0, None, (0, 1000)).map_err(at)? as u16) } else { None };
                let least = if homes_per_1000.is_some() { 0 } else { 1 };
                let row = crate::dungeon::Loot { from, def, per_1000: int(l, "per_1000", 1.0, None, (least, 1000)).map_err(at)? as u16, finish, pool, homes_per_1000 };
                if older {
                    if homes_per_1000.is_some() {
                        return Err(at("an \"older_loot\" row takes no \"homes_per_1000\"".into()));
                    }
                    d.older_loot.push(row);
                } else {
                    d.loot.push(row);
                }
            }
            if d.loot.len() > 24 || d.older_loot.len() > 24 {
                return Err(format!("world.json: dungeon \"{}\": a loot table holds 24 rows at most", d.id));
            }
        }
        let sets = each("world.json", world.get("sets").unwrap_or(&Json::Null), |o| read_set(o, &items, &device_ids))?;
        unique(&sets.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "sets")?;
        for (i, a) in sets.iter().enumerate() {
            // An item's own effect (a set of one) may be a piece of a real set as well.
            if let Some(b) = sets[..i].iter().find(|b| a.pieces.len().min(b.pieces.len()) > 1 && b.pieces.iter().any(|p| a.pieces.contains(p))) {
                return Err(format!("world.json: sets \"{}\" and \"{}\" share a piece", b.id, a.id));
            }
        }
        crate::set::install(&sets);
        let blueprints = each("world.json", world.get("blueprints").unwrap_or(&Json::Null), |o| {
            let item_of = |key: &str| -> Result<crate::item::DefId, String> {
                let k = text(o, key)?;
                items.by_key(&k).filter(|i| !i.retired).map(|i| i.def).ok_or_else(|| format!("\"{key}\": items.json has no item \"{k}\""))
            };
            Ok(crate::workshop::Blueprint {
                def: item_of("item")?,
                metal: one_of(o, "metal", &crate::item::METAL_NAMES.map(|m| m.to_ascii_lowercase()).each_ref().map(|m| m.as_str()), None)? as u8,
                ingots: int(o, "ingots", 1.0, None, (1, 999))? as u16,
                essence: int(o, "essence", 1.0, Some(0), (0, 999))? as u16,
                component: if o.get("component").is_some() { Some(item_of("component")?) } else { None },
                boss: find(&enemy_ids, o, "boss", "enemy")? as u16,
                kills: int(o, "kills", 1.0, None, (0, 1000))? as u16,
                tier: int(o, "forge_tier", 1.0, Some(1), (1, crate::workshop::MAX_TIER as i64))? as u8,
                candidate: flag(o, "candidate"),
                src: o.write(),
            })
        })?;
        crate::workshop::use_plan_names(blueprints.iter().map(|b| format!("Plan: {}", items.get(b.def).map_or(String::new(), |d| d.name.clone()))).collect());
        if blueprints.len() > 200 {
            return Err("world.json: at most 200 blueprints".into());
        }
        let class_ids: Vec<String> = (0..crate::class::CLASS_COUNT as u8).map(|c| crate::class::class(c).name.to_ascii_lowercase().replace(' ', "-")).collect();
        let feats = each("world.json", world.get("feats").unwrap_or(&Json::Null), |o| {
            use crate::feat as ft;
            let kind = one_of(o, "kind", &ft::KINDS, None)? as u8;
            let of = match kind {
                ft::BOSS => find(&enemy_ids, o, "of", "enemy")?,
                ft::DUNGEON => find(&dungeon_ids.iter().map(|d| d.as_str()).collect::<Vec<_>>(), o, "of", "dungeon")?,
                ft::CLASS_RANK => find(&class_ids.iter().map(|d| d.as_str()).collect::<Vec<_>>(), o, "of", "class")?,
                ft::CLASSES_AT_RANK => int(o, "rank", 1.0, None, (1, crate::legacy::MASTERY_RANKS.len() as i64))? as usize,
                _ => 0,
            };
            Ok(ft::Feat { id: text(o, "id")?, name: text(o, "name")?, kind, of: of as u16, count: int(o, "count", 1.0, None, (1, 10_000_000))? as u32, title: o.get("title").and_then(Json::str).unwrap_or("").to_string(), src: o.write() })
        })?;
        if feats.len() > crate::feat::MAX_FEATS {
            return Err(format!("world.json: at most {} feats", crate::feat::MAX_FEATS));
        }
        for (i, f) in feats.iter().enumerate() {
            if feats[..i].iter().any(|g| g.id == f.id || !f.title.is_empty() && g.title == f.title) {
                return Err(format!("world.json: feat \"{}\" repeats an id or a title", f.id));
            }
            if f.name.len() > 40 || f.title.len() > 24 {
                return Err(format!("world.json: feat \"{}\": a name is at most 40 letters, a title 24", f.id));
            }
        }
        let mut layouts = Vec::with_capacity(files.layouts.len());
        for (name, text) in &files.layouts {
            let o = crate::layout::Overlay::parse(text).map_err(|e| format!("layouts/{name}.json: {e}"))?;
            if o.dungeon != *name {
                return Err(format!("layouts/{name}.json: is for \"{}\"; the file must be named after its dungeon", o.dungeon));
            }
            layouts.push(o);
        }
        let mut content = Content { items, shots, monsters, rigs, skins, dungeons, tiers, lairs, pois, regions, weapon_fx, devices, forms, sets, blueprints, feats, pools, pool_rolls, layouts, ..Content::default() };
        content.link()?;
        Ok(content)
    }

    /// Check the pack as a whole and work out what is derived from it. Call after any change.
    pub fn link(&mut self) -> Result<(), String> {
        unique(&self.shots.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "shots")?;
        unique(&self.monsters.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "enemies")?;
        unique(&self.rigs.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "rigs")?;
        unique(&self.skins.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "skins")?;
        unique(&self.dungeons.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "dungeons")?;
        unique(&self.pois.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "points of interest")?;
        unique(&self.devices.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "devices")?;
        unique(&self.forms.iter().map(|s| s.id.as_str()).collect::<Vec<_>>(), "forms")?;
        if self.forms.len() > 254 || self.forms.iter().filter(|f| f.hexed).count() > 1 {
            return Err("world.json: at most 254 forms, and one of them \"hexed\"".into());
        }
        if self.devices.len() > MAX_DEVICE_KINDS {
            return Err(format!("world.json: at most {MAX_DEVICE_KINDS} devices"));
        }
        if self.pois.len() > 255 {
            return Err("a pack may hold 255 points of interest at most".into());
        }
        if self.shots.is_empty() || self.shots.len() > MAX_SHOTS {
            return Err(format!("a pack needs between 1 and {MAX_SHOTS} shots"));
        }
        if self.monsters.is_empty() || self.monsters.len() > MAX_ENEMIES {
            return Err(format!("a pack needs between 1 and {MAX_ENEMIES} enemies"));
        }
        if self.dungeons.len() > MAX_DUNGEONS {
            return Err(format!("a pack may hold {MAX_DUNGEONS} dungeons at most"));
        }
        if self.tiers.len() != REALM_TIERS || self.lairs.is_empty() {
            return Err(format!("world.json: the realm needs exactly {REALM_TIERS} tiers (one per danger ring) and at least one lair boss"));
        }
        for m in &self.monsters {
            m.check(self.shots.len()).map_err(|e| format!("enemy \"{}\": {e}", m.id))?;
            if m.skin as usize >= self.skins.len() {
                return Err(format!("enemy \"{}\": its skin does not exist", m.id));
            }
        }
        for s in &self.skins {
            if s.rig as usize >= self.rigs.len() {
                return Err(format!("skin \"{}\": its rig does not exist", s.id));
            }
        }
        let enemies = self.monsters.len();
        let known = |k: u16| (k as usize) < enemies;
        if !self.tiers.iter().flatten().chain(&self.lairs).chain(self.pois.iter().flat_map(|p| &p.kinds)).chain(self.regions.iter().flat_map(|r| r.enemies.iter().chain(&r.boss))).all(|&k| known(k)) || !self.dungeons.iter().all(|d| known(d.minion) && known(d.boss) && d.dropped_by.iter().chain(&d.minions).chain(&d.elites).all(|&k| known(k))) {
            return Err("world.json names an enemy that does not exist".into());
        }
        for (i, id) in PLAYER_SHOTS.iter().enumerate() {
            self.player_shots[i] = self.shots.iter().position(|s| s.id == *id).ok_or_else(|| format!("the player classes need a shot called \"{id}\""))? as u16;
        }
        // A weapon's look may not change how its shots fly: a rule's shot flies like the shot
        // of a class that wields that family. (Families can be shared, e.g. Paladins and Death
        // Knights both wield greatswords: each class only takes the rules that fly like its own.)
        for (i, fx) in self.weapon_fx.iter().enumerate() {
            let mut owns: Vec<u16> = (0..crate::class::CLASS_COUNT as u8).filter(|&c| crate::item::WEAPON_FAMILY[c as usize] == fx.family).map(|c| self.player_shots[crate::class::class(c).weapon.shot as usize % PLAYER_SHOTS.len()]).collect();
            // And the family's own way of firing, where another class may wield it.
            if crate::item::WEAPON_ALSO.iter().any(|also| also.contains(&fx.family)) {
                owns.push(self.player_shots[crate::class::FAMILY_WEAPONS[fx.family as usize % crate::class::FAMILY_WEAPONS.len()].shot as usize % PLAYER_SHOTS.len()]);
            }
            if owns.is_empty() {
                return Err(format!("world.json: weapon_fx {}: no class uses that weapon family", i + 1));
            }
            if fx.shot as usize >= self.shots.len() {
                return Err("world.json: weapon_fx names a shot that does not exist".into());
            }
            if let Some(k) = &fx.item {
                if !crate::item::all_defs().into_iter().any(|d| crate::item::def_key(d).as_deref() == Some(k.as_str())) {
                    return Err(format!("world.json: weapon_fx {}: no item \"{k}\"", i + 1));
                }
            }
            if !owns.iter().any(|&own| self.flies_like(fx.shot, own)) {
                let names: Vec<&str> = owns.iter().map(|&o| self.shot(o).id.as_str()).collect();
                return Err(format!("world.json: weapon_fx {}: shot \"{}\" must fly like {:?} (speed, life_ticks, radius, path, pierce)", i + 1, self.shot(fx.shot).id, names));
            }
        }
        // A look of a device is that device in everything but its name, colour and art.
        for d in &self.devices {
            if let Some((of, items)) = &d.look {
                let base = self.device(*of);
                let strip = |src: &str| -> String {
                    match Json::parse(src) {
                        Ok(Json::Obj(kv)) => Json::Obj(kv.into_iter().filter(|(k, _)| !["id", "name", "color", "look_of", "look_items"].contains(&k.as_str())).collect()).write(),
                        _ => String::new(),
                    }
                };
                if base.look.is_some() || strip(&d.src) != strip(&base.src) {
                    return Err(format!("world.json: device \"{}\" is a look of \"{}\": it must match it in everything but id, name and color", d.id, base.id));
                }
                for k in items {
                    if !crate::item::all_defs().into_iter().any(|g| crate::item::def_key(g).as_deref() == Some(k.as_str())) {
                        return Err(format!("world.json: device \"{}\": no item \"{k}\"", d.id));
                    }
                }
            }
        }
        for (i, id) in CLASS_SKINS.iter().enumerate() {
            self.class_skins[i] = self.skins.iter().position(|s| s.id == *id).ok_or_else(|| format!("the player classes need a skin called \"{id}\""))? as u16;
        }
        // Layout overlays: one a dungeon, for a dungeon with an ordinary instance (not the
        // Abyss), kept in dungeon order so the pack hashes the same however they were read.
        for o in &self.layouts {
            let d = self.dungeons.iter().find(|d| d.id == o.dungeon).ok_or_else(|| format!("layouts/{}.json: no dungeon \"{}\" in world.json", o.dungeon, o.dungeon))?;
            if d.legendary {
                return Err(format!("layouts/{}.json: the Abyss's stages take no overlay yet", o.dungeon));
            }
        }
        let row = |o: &crate::layout::Overlay| self.dungeons.iter().position(|d| d.id == o.dungeon);
        let mut layouts = std::mem::take(&mut self.layouts);
        layouts.sort_by_key(|o| row(o));
        unique(&layouts.iter().map(|o| o.dungeon.as_str()).collect::<Vec<_>>(), "layouts")?;
        self.layouts = layouts;
        let files = self.to_files();
        let mut hash = fnv(&files.world, fnv(&files.enemies, fnv(&files.shots, 0xCBF2_9CE4_8422_2325)));
        // A pack without overlays (or with only empty ones, which change nothing) hashes as
        // it always did.
        for (o, (name, text)) in self.layouts.iter().zip(&files.layouts) {
            if !o.edits.is_empty() {
                hash = fnv(text, fnv(name, hash));
            }
        }
        self.hash = hash;
        Ok(())
    }

    /// Read a pack from a folder.
    pub fn load(dir: &FsPath) -> Result<Content, String> {
        let read = |name: &str| crate::pak::read_to_string(dir.join(name)).map_err(|e| format!("{}: {e}", dir.join(name).display()));
        let items = crate::pak::read_to_string(dir.join(ITEMS_FILE)).unwrap_or_default();
        let mut layouts = Vec::new();
        let ldir = dir.join(crate::layout::DIR);
        if crate::pak::is_dir(&ldir) {
            for path in crate::pak::read_dir(&ldir).map_err(|e| format!("{}: {e}", ldir.display()))? {
                let Some(name) = path.file_name().and_then(|n| n.to_str()).and_then(|n| n.strip_suffix(".json")) else { continue };
                let text = crate::pak::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
                layouts.push((name.to_string(), text));
            }
        }
        Content::parse(&Files { items, shots: read(FILE_NAMES[0])?, enemies: read(FILE_NAMES[1])?, skins: read(FILE_NAMES[2])?, world: read(FILE_NAMES[3])?, layouts })
    }

    /// Write a pack to a folder. Each file is written beside the old one and then swapped in,
    /// so a crash cannot leave half a file.
    pub fn save(&self, dir: &FsPath) -> Result<(), String> {
        let files = self.to_files();
        for (name, text) in FILE_NAMES.iter().chain([&ITEMS_FILE]).zip([&files.shots, &files.enemies, &files.skins, &files.world, &files.items]) {
            let (path, tmp) = (dir.join(name), dir.join(format!("{name}.tmp")));
            std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        // Overlays the pack holds. A file whose overlay was taken out of the pack is left for
        // the editor to remove on purpose (`layouts/` is never swept here).
        if self.layouts.iter().any(|o| !o.edits.is_empty() || dir.join(crate::layout::DIR).join(format!("{}.json", o.dungeon)).exists()) {
            let ldir = dir.join(crate::layout::DIR);
            std::fs::create_dir_all(&ldir).map_err(|e| format!("{}: {e}", ldir.display()))?;
            for (o, (name, text)) in self.layouts.iter().zip(&files.layouts) {
                let (path, tmp) = (ldir.join(format!("{name}.json")), ldir.join(format!("{name}.json.tmp")));
                // An empty overlay changes nothing: written only to empty a file already there.
                if o.edits.is_empty() && !path.exists() {
                    continue;
                }
                std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, &path)).map_err(|e| format!("{}: {e}", path.display()))?;
            }
        }
        Ok(())
    }

    /// The pack in this source tree. For tests and tools run from it.
    pub fn shipped() -> Content {
        let dir = FsPath::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
        Content::load(&dir).unwrap_or_else(|e| panic!("the shipped content pack is broken: {e}"))
    }

    #[inline]
    pub fn shot(&self, id: u16) -> &ShotDef {
        &self.shots[id as usize % self.shots.len()]
    }

    /// Two shots that fly the same way (only their look differs).
    pub fn flies_like(&self, a: u16, b: u16) -> bool {
        let (a, b) = (self.shot(a), self.shot(b));
        (a.speed_x10, a.life, a.radius_x10, a.path, a.pierce, a.armor_pierce, a.passes_cover, a.chain) == (b.speed_x10, b.life, b.radius_x10, b.path, b.pierce, b.armor_pierce, b.passes_cover, b.chain)
    }

    /// The shot a worn weapon fires: the first `weapon_fx` rule it matches that flies like
    /// `own` (the class's shot), else `own`.
    pub fn weapon_shot(&self, weapon: crate::item::Gear, own: u16) -> u16 {
        let Some(it) = crate::item::item(weapon).filter(|it| it.slot == crate::item::WEAPON) else { return own };
        // Only worked out when a rule names an item (the special uniques' own looks).
        let key = std::cell::OnceCell::new();
        self.weapon_fx
            .iter()
            .find(|fx| {
                fx.family == it.kind
                    && (fx.tiers.0..=fx.tiers.1).contains(&it.tier) && fx.enchant.is_none_or(|e| it.mods.ench.iter().any(|x| x.kind == e))
                    && fx.variant.is_none_or(|v| v == it.mods.variant)
                    && fx.item.as_deref().is_none_or(|k| key.get_or_init(|| crate::item::def_key(crate::item::def_id(weapon))).as_deref() == Some(k))
                    && self.flies_like(fx.shot, own)
            })
            .map_or(own, |fx| fx.shot)
    }

    #[inline]
    /// The form with this number (0: none; else its row plus one).
    pub fn form(&self, n: u8) -> Option<&crate::form::FormDef> {
        self.forms.get((n as usize).wrapping_sub(1))
    }

    /// A form's number by its id, or 0.
    pub fn form_id(&self, id: &str) -> u8 {
        self.forms.iter().position(|f| f.id == id).map_or(0, |i| i as u8 + 1)
    }

    /// The form Hexed gives, or 0 if the pack has none.
    pub fn hex_form(&self) -> u8 {
        self.forms.iter().position(|f| f.hexed).map_or(0, |i| i as u8 + 1)
    }

    pub fn device(&self, kind: u16) -> &crate::device::DeviceDef {
        &self.devices[kind as usize % self.devices.len().max(1)]
    }

    /// The kind a device is placed as by whoever holds `gear` (an item definition): a look of
    /// it (`DeviceDef::look`) when one names that item, else itself. Cosmetic only.
    pub fn device_look(&self, kind: u16, gear: crate::item::DefId) -> u16 {
        if gear == 0 || !self.devices.iter().any(|d| d.look.as_ref().is_some_and(|l| l.0 == kind)) {
            return kind;
        }
        let Some(key) = crate::item::def_key(gear) else { return kind };
        self.devices.iter().position(|d| d.look.as_ref().is_some_and(|(of, items)| *of == kind && items.iter().any(|k| *k == key))).map_or(kind, |i| i as u16)
    }

    pub fn device_id(&self, id: &str) -> Option<u16> {
        self.devices.iter().position(|d| d.id == id).map(|i| i as u16)
    }

    pub fn monster(&self, kind: u16) -> &MonsterDef {
        &self.monsters[kind as usize % self.monsters.len()]
    }

    #[inline]
    pub fn dungeon(&self, kind: u8) -> &DungeonDef {
        &self.dungeons[kind as usize % self.dungeons.len().max(1)]
    }

    /// Dungeon `kind`'s layout overlay, if it has one (`layout.rs`).
    pub fn layout(&self, kind: u8) -> Option<&crate::layout::Overlay> {
        let id = &self.dungeons.get(kind as usize)?.id;
        self.layouts.iter().find(|o| o.dungeon == *id)
    }

    /// What roams a spot of danger ring `tier` in region `theme`: one of the region's own
    /// enemies (picked by `r`), or the ring's ordinary kind for that ground.
    pub fn kind_in(&self, tier: u8, theme: u8, harsh: bool, r: u64) -> u16 {
        match self.regions.get(theme as usize) {
            Some(reg) if !reg.enemies.is_empty() => reg.enemies[(r % reg.enemies.len() as u64) as usize],
            _ => self.kind_for(tier, harsh),
        }
    }

    /// The ordinary kind for a tier, by whether the ground is harsh (sand, snow or swamp).
    pub fn kind_for(&self, tier: u8, harsh: bool) -> u16 {
        self.tiers[(tier.clamp(1, REALM_TIERS as u8) - 1) as usize][harsh as usize]
    }

    // ---- Editing ----
    //
    // Entries refer to each other by position, so taking one out means checking nothing
    // still uses it and moving every later reference down by one. Each of these refuses, and
    // says who the user is, rather than leave something pointing at nothing.

    pub fn remove_shot(&mut self, i: usize) -> Result<(), String> {
        if let Some(m) = self.monsters.iter().find(|m| m.phases.iter().flat_map(|p| &p.attacks).any(|a| a.shot as usize == i)) {
            return Err(format!("enemy \"{}\" fires it", m.id));
        }
        if PLAYER_SHOTS.contains(&self.shots[i].id.as_str()) {
            return Err("a player class fires it".into());
        }
        if self.weapon_fx.iter().any(|fx| fx.shot as usize == i) {
            return Err("a weapon fires it (world.json weapon_fx)".into());
        }
        if let Some(f) = self.forms.iter().find(|f| f.weapon.is_some_and(|w| w.0 as usize == i)) {
            return Err(format!("form \"{}\" fires it", f.id));
        }
        if let Some(d) = self.devices.iter().find(|d| d.fire.iter().chain(&d.burst).any(|f| f.shot as usize == i)) {
            return Err(format!("device \"{}\" fires it", d.id));
        }
        self.shots.remove(i);
        for f in self.devices.iter_mut().flat_map(|d| d.fire.iter_mut().chain(&mut d.burst)) {
            f.shot -= (f.shot as usize > i) as u16;
        }
        for w in self.forms.iter_mut().filter_map(|f| f.weapon.as_mut()) {
            w.0 -= (w.0 as usize > i) as u16;
        }
        for fx in &mut self.weapon_fx {
            fx.shot -= (fx.shot as usize > i) as u16;
        }
        for a in self.monsters.iter_mut().flat_map(|m| &mut m.phases).flat_map(|p| &mut p.attacks) {
            a.shot -= (a.shot as usize > i) as u16;
        }
        Ok(())
    }

    pub fn remove_enemy(&mut self, i: usize) -> Result<(), String> {
        let k = i as u16;
        if self.tiers.iter().flatten().chain(&self.lairs).any(|&e| e == k) {
            return Err("it lives in the realm (world.json)".into());
        }
        if let Some(p) = self.pois.iter().find(|p| p.kinds.contains(&k)) {
            return Err(format!("the point of interest \"{}\" uses it", p.id));
        }
        if let Some(t) = self.regions.iter().position(|r| r.enemies.contains(&k) || r.boss == Some(k)) {
            return Err(format!("the region \"{}\" uses it", crate::zones::THEME_IDS[t]));
        }
        if let Some(d) = self.dungeons.iter().find(|d| d.minion == k || d.boss == k || d.dropped_by.contains(&k) || d.minions.contains(&k) || d.elites.contains(&k)) {
            return Err(format!("the dungeon \"{}\" uses it", d.id));
        }
        if let Some(m) = self.monsters.iter().find(|m| m.phases.iter().any(|p| p.adds.is_some_and(|a| a.kind == k))) {
            return Err(format!("the enemy \"{}\" calls it in", m.id));
        }
        if let Some(m) = self.monsters.iter().find(|m| m.phases.iter().any(|p| p.becomes == Some(k))) {
            return Err(format!("the enemy \"{}\" becomes it", m.id));
        }
        self.monsters.remove(i);
        let down = |e: &mut u16| *e -= (*e > k) as u16;
        self.monsters.iter_mut().flat_map(|m| &mut m.phases).filter_map(|p| p.adds.as_mut()).for_each(|a| down(&mut a.kind));
        self.monsters.iter_mut().flat_map(|m| &mut m.phases).filter_map(|p| p.becomes.as_mut()).for_each(down);
        self.tiers.iter_mut().flatten().chain(&mut self.lairs).for_each(down);
        self.pois.iter_mut().flat_map(|p| &mut p.kinds).for_each(down);
        for r in &mut self.regions {
            r.enemies.iter_mut().chain(&mut r.boss).for_each(down);
        }
        for d in &mut self.dungeons {
            down(&mut d.minion);
            down(&mut d.boss);
            d.dropped_by.iter_mut().for_each(down);
            d.minions.iter_mut().for_each(down);
            d.elites.iter_mut().for_each(down);
        }
        Ok(())
    }

    pub fn remove_skin(&mut self, i: usize) -> Result<(), String> {
        if let Some(m) = self.monsters.iter().find(|m| m.skin as usize == i) {
            return Err(format!("enemy \"{}\" wears it", m.id));
        }
        if CLASS_SKINS.contains(&self.skins[i].id.as_str()) {
            return Err("a player class wears it".into());
        }
        if let Some(f) = self.forms.iter().find(|f| f.skin == Some(i as u16)) {
            return Err(format!("form \"{}\" wears it", f.id));
        }
        if let Some(d) = self.devices.iter().find(|d| d.skin == Some(i as u16)) {
            return Err(format!("device \"{}\" wears it", d.id));
        }
        self.skins.remove(i);
        for d in &mut self.devices {
            d.skin = d.skin.map(|k| k - (k as usize > i) as u16);
        }
        for f in &mut self.forms {
            f.skin = f.skin.map(|k| k - (k as usize > i) as u16);
        }
        for m in &mut self.monsters {
            m.skin -= (m.skin as usize > i) as u16;
        }
        Ok(())
    }

    pub fn remove_rig(&mut self, i: usize) -> Result<(), String> {
        if let Some(k) = self.skins.iter().find(|k| k.rig as usize == i) {
            return Err(format!("skin \"{}\" is built on it", k.id));
        }
        self.rigs.remove(i);
        for k in &mut self.skins {
            k.rig -= (k.rig as usize > i) as u16;
        }
        Ok(())
    }

    // ---- Writing ----

    pub fn to_files(&self) -> Files {
        let obj = |fields: Vec<(&str, Json)>| Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect());
        let s = |t: &str| Json::Str(t.to_string());
        let n = |v: f64| Json::Num(v);
        let hex = |c: u32| Json::Str(format!("#{:06X}", c & 0xFFFFFF));

        let shots = Json::Arr(
            self.shots
                .iter()
                .map(|d| {
                    let path = match d.path {
                        Path::Straight => obj(vec![("kind", s("straight"))]),
                        Path::Wave { amp_x100, period, stagger } => {
                            let mut f = vec![("kind", s("wave")), ("width", n(amp_x100 as f64 / 100.0)), ("period_ticks", n(period as f64))];
                            if stagger > 0 {
                                f.push(("stagger_deg", n(((stagger as u32 * 360 + 32768) / 65536) as f64)));
                            }
                            obj(f)
                        }
                        Path::Boomerang => obj(vec![("kind", s("boomerang"))]),
                        Path::Accel { x10, delay, cap_x10 } => {
                            let mut f = vec![("kind", s("accel")), ("tiles_per_s2", n(x10 as f64 / 10.0))];
                            if delay > 0 {
                                f.push(("delay_ticks", n(delay as f64)));
                            }
                            if cap_x10 > 0 {
                                f.push(("speed_limit", n(cap_x10 as f64 / 10.0)));
                            }
                            obj(f)
                        }
                        Path::Curve { deg_x10, delay, stop } => {
                            let mut f = vec![("kind", s("curve")), ("deg_per_s", n(deg_x10 as f64 / 10.0))];
                            if delay > 0 {
                                f.push(("delay_ticks", n(delay as f64)));
                            }
                            if stop > 0 {
                                f.push(("turn_ticks", n(stop as f64)));
                            }
                            obj(f)
                        }
                        Path::Loop { size_x100, period } => obj(vec![("kind", s("loop")), ("size", n(size_x100 as f64 / 100.0)), ("period_ticks", n(period as f64))]),
                        Path::Orbit { deg_x10, radius_x100 } => obj(vec![("kind", s("orbit")), ("deg_per_s", n(deg_x10 as f64 / 10.0)), ("radius", n(radius_x100 as f64 / 100.0))]),
                        Path::Beam { length_x100, every } => obj(vec![("kind", s("beam")), ("length", n(length_x100 as f64 / 100.0)), ("every_ticks", n(every as f64))]),
                    };
                    let mut f = vec![("id", s(&d.id)), ("name", s(&d.name)), ("speed", n(d.speed_x10 as f64 / 10.0)), ("life_ticks", n(d.life as f64)), ("radius", n(d.radius_x10 as f64 / 10.0))];
                    f.extend([("shape", s(SHAPE_NAMES[SHAPES.iter().position(|x| *x == d.shape).unwrap_or(0)])), ("color", hex(d.color)), ("path", path)]);
                    if d.pierce {
                        f.push(("pierce", Json::Bool(true)));
                    }
                    if d.armor_pierce {
                        f.push(("armor_pierce", Json::Bool(true)));
                    }
                    if d.chain.0 > 0 {
                        f.push(("chain", obj(vec![("jumps", Json::Num(d.chain.0 as f64)), ("range", Json::Num(d.chain.1 as f64 / 10.0)), ("keeps_pct", Json::Num(d.chain.2 as f64))])));
                    }
                    if d.passes_cover {
                        f.push(("passes_cover", Json::Bool(true)));
                    }
                    if d.spin {
                        f.push(("spin", Json::Bool(true)));
                    }
                    if let Some(sp) = &d.sprite {
                        f.push((
                            "sprite",
                            obj(vec![
                                ("file", s(&sp.file)),
                                ("frames", n(sp.frames as f64)),
                                ("anchor", Json::Arr(vec![n(sp.anchor.0 as f64), n(sp.anchor.1 as f64)])),
                                ("length", n(sp.length_x100 as f64 / 100.0)),
                                ("fps", n(sp.fps as f64)),
                            ]
                            .into_iter()
                            .chain((sp.faces_deg != 0).then(|| ("faces", n(sp.faces_deg as f64))))
                            .collect()),
                        ));
                    }
                    obj(f)
                })
                .collect(),
        );

        let shot_id = |i: u16| s(&self.shots[i as usize % self.shots.len().max(1)].id);
        let enemy_id = |i: u16| s(self.monsters.get(i as usize).map_or("", |m| m.id.as_str()));
        let enemies = Json::Arr(
            self.monsters
                .iter()
                .map(|m| {
                    let phases = m
                        .phases
                        .iter()
                        .map(|p| {
                            let attacks = p
                                .attacks
                                .iter()
                                .map(|a| {
                                    let (aim, angle) = (AIM_NAMES[a.aim.index()], a.aim.angle());
                                    let fields = vec![("shot", shot_id(a.shot)), ("count", n(a.count as f64)), ("spread", n(a.spread_x10 as f64 / 10.0)), ("every_ticks", n(a.period as f64)), ("delay_ticks", n(a.offset as f64)), ("aim", s(aim)), ("angle", n(angle as f64 / 10.0)), ("damage", n(a.dmg_pct as f64))];
                                    let mut fields = fields;
                                    if a.warn > 0 {
                                        fields.push(("warn", s(self.devices.get(a.warn as usize - 1).map_or("", |d| d.id.as_str()))));
                                    }
                                    if let Some(id) = crate::status::IDS.get(a.inflict as usize) {
                                        fields.push(("inflict", s(id)));
                                        fields.push(("inflict_secs", n(a.inflict_x10 as f64 / 10.0)));
                                    }
                                    obj(fields)
                                })
                                .collect();
                            let mut f = vec![("below", n(p.below_pct as f64)), ("move", s(MOVE_NAMES[p.movement.index()])), ("distance", n(p.movement.distance() as f64)), ("speed", n(p.speed_pct as f64))];
                            if p.immune != 0 {
                                f.push(("immune", status_list(p.immune)));
                            }
                            if p.guard_x10 > 0 {
                                f.push(("guard_secs", n(p.guard_x10 as f64 / 10.0)));
                            }
                            if let Some(sh) = p.shield {
                                f.push(("shield", obj(vec![("hp", n(sh.hp_pct as f64)), ("secs", n(sh.secs_x10 as f64 / 10.0)), ("stagger_secs", n(sh.stagger_x10 as f64 / 10.0)), ("heal", n(sh.heal_pct as f64))])));
                            }
                            if let Some(a) = p.adds {
                                let mut g = vec![("enemy", s(&self.monsters[a.kind as usize].id)), ("count", n(a.count as f64)), ("radius", n(a.radius_x10 as f64 / 10.0))];
                                if a.guarded {
                                    g.push(("guarded", Json::Bool(true)));
                                }
                                f.push(("adds", obj(g)));
                            }
                            if let Some(h) = p.hazard {
                                let mut g = vec![("device", s(&self.devices[h.device as usize].id)), ("count", n(h.count as f64)), ("radius", n(h.radius_x10 as f64 / 10.0)), ("every_ticks", n(h.period as f64)), ("damage", n(h.dmg_pct as f64))];
                                if h.on_target {
                                    g.push(("on_target", Json::Bool(true)));
                                }
                                f.push(("hazard", obj(g)));
                            }
                            if let Some(k) = p.becomes {
                                f.push(("becomes", s(&self.monsters[k as usize].id)));
                            }
                            f.push(("attacks", Json::Arr(attacks)));
                            obj(f)
                        })
                        .collect();
                    let skin = s(self.skins.get(m.skin as usize).map_or("", |k| k.id.as_str()));
                    let mut f = vec![("id", s(&m.id)), ("name", s(&m.name)), ("skin", skin)];
                    if m.boss {
                        f.push(("boss", Json::Bool(true)));
                        if !m.boss_loot {
                            f.push(("boss_loot", Json::Bool(false)));
                        }
                    }
                    f.extend([("hp", n(m.hp_pct as f64)), ("reward", n(m.reward_pct as f64)), ("radius", n(m.radius_x10 as f64 / 10.0)), ("aggro", n(m.aggro as f64))]);
                    if m.loot != crate::item::loot_theme_for(&m.id) {
                        f.push(("loot", s(crate::item::LOOT_THEMES[m.loot as usize])));
                    }
                    if m.immune != if m.boss { crate::status::BOSS_IMMUNE } else { 0 } {
                        f.push(("immune", status_list(m.immune)));
                    }
                    if let Some(e) = m.enrage {
                        f.push(("enrage", obj(vec![("secs", n(e.secs as f64)), ("damage", n(e.dmg_pct as f64)), ("speed", n(e.speed_pct as f64))])));
                    }
                    if let Some(e) = m.stagger {
                        f.push(("stagger", obj(vec![("hp", n(e.hp_pct as f64)), ("window_secs", n(e.window_x10 as f64 / 10.0)), ("secs", n(e.secs_x10 as f64 / 10.0)), ("rest_secs", n(e.rest_x10 as f64 / 10.0))])));
                    }
                    if m.budget > 0 {
                        f.push(("bullet_budget", n(m.budget as f64)));
                    }
                    f.push(("phases", Json::Arr(phases)));
                    obj(f)
                })
                .collect(),
        );

        let roles = |roles: &Roles, clips: &[Clip]| Json::Obj(roles.iter().enumerate().filter_map(|(r, c)| c.and_then(|c| clips.get(c as usize)).map(|c| (ROLES[r].to_string(), s(&c.name)))).collect());
        let rigs = self
            .rigs
            .iter()
            .map(|r| {
                let clips = r.clips.iter().map(|c| obj(vec![("name", s(&c.name)), ("file", s(&c.file)), ("frames", n(c.frames as f64)), ("fps", n(c.fps as f64)), ("loop", Json::Bool(c.looping))])).collect();
                let pair = |a: f64, b: f64| Json::Arr(vec![n(a), n(b)]);
                let head = vec![("id", s(&r.id)), ("cell", pair(r.cell.0 as f64, r.cell.1 as f64)), ("anchor", pair(r.anchor.0 as f64, r.anchor.1 as f64)), ("dirs", n(r.dirs as f64)), ("first_faces_deg", n(r.first_deg as f64)), ("clockwise", Json::Bool(r.clockwise)), ("tile_px", n(r.tile_px as f64)), ("smooth", Json::Bool(r.smooth))];
                let mut tail = vec![("roles", roles(&r.roles, &r.clips)), ("clips", Json::Arr(clips))];
                if !r.torso_bob.is_empty() {
                    tail.push(("torso_bob", Json::Arr(r.torso_bob.iter().map(|row| Json::Arr(row.iter().flat_map(|&(x, y)| [n(x as f64), n(y as f64)]).collect())).collect())));
                }
                obj(head.into_iter().chain(tail).collect())
            })
            .collect();
        let skins = self
            .skins
            .iter()
            .map(|k| {
                let rig = self.rigs.get(k.rig as usize);
                let layers = k.layers.iter().map(|l| obj(vec![("folder", s(&l.folder)), ("tint", hex(l.tint)), ("gain", n(l.gain_pct as f64 / 100.0))])).collect();
                let mut f = vec![("id", s(&k.id)), ("rig", s(rig.map_or("", |r| r.id.as_str()))), ("scale", n(k.scale_pct as f64 / 100.0))];
                if k.bob_x100 > 0 {
                    f.push(("bob", n(k.bob_x100 as f64 / 100.0)));
                }
                if k.roles.iter().any(Option::is_some) {
                    f.push(("roles", roles(&k.roles, rig.map_or(&[][..], |r| &r.clips))));
                }
                f.push(("layers", Json::Arr(layers)));
                obj(f)
            })
            .collect();
        let skins = obj(vec![("rigs", Json::Arr(rigs)), ("skins", Json::Arr(skins))]);

        let tiers = self.tiers.iter().map(|t| obj(vec![("plain", enemy_id(t[0])), ("harsh", enemy_id(t[1]))])).collect();
        let dungeons = self
            .dungeons
            .iter()
            .map(|d| {
                let dropped = Json::Arr(d.dropped_by.iter().map(|&k| enemy_id(k)).collect());
                let head = vec![("id", s(&d.id)), ("name", s(&d.name)), ("tier", n(d.tier as f64)), ("minion", enemy_id(d.minion)), ("boss", enemy_id(d.boss))];
                let mut f: Vec<(&str, Json)> = head.into_iter().chain([("dropped_by", dropped), ("drop_per_1000", n(d.drop_per_1000 as f64)), ("in_world", Json::Bool(d.in_world)), ("color", hex(d.color))]).collect();
                if d.danger != d.tier {
                    f.push(("danger", n(d.danger as f64)));
                }
                if let Some((ring, per)) = d.realm_elites {
                    f.push(("realm_elites", obj(vec![("from_ring", n(ring as f64)), ("per_1000", n(per as f64))])));
                }
                if !d.minions.is_empty() {
                    f.push(("minions", Json::Arr(d.minions.iter().map(|&k| enemy_id(k)).collect())));
                }
                if !d.elites.is_empty() {
                    f.push(("elites", Json::Arr(d.elites.iter().map(|&k| enemy_id(k)).collect())));
                }
                if d.style != crate::dens::CAVE {
                    f.push(("style", s(crate::dens::STYLE_IDS[d.style as usize])));
                }
                if d.legendary {
                    f.push(("legendary", Json::Bool(true)));
                }
                if d.event {
                    f.push(("event", Json::Bool(true)));
                }
                f.push(("portal", s(crate::dungeon::PORTAL_THEMES[d.portal as usize])));
                if let Some((dev, count)) = d.objective {
                    f.push(("objective", obj(vec![("device", s(&self.devices[dev as usize].id)), ("count", n(count as f64))])));
                }
                if let Some(next) = d.next {
                    f.push(("next", s(&self.dungeons[next as usize].id)));
                }
                if d.status != crate::report::CONFIGURED {
                    f.push(("status", s(crate::report::STATUS_IDS[d.status as usize])));
                }
                f.extend(rule_fields(&d.rule));
                if !d.boss_rules.is_empty() {
                    f.push(("boss_loot", Json::Arr(d.boss_rules.iter().map(|(k, r)| {
                        let mut g = vec![("enemy", enemy_id(*k))];
                        g.extend(rule_fields(r));
                        obj(g)
                    }).collect())));
                }
                for (list, rows) in [("loot", &d.loot), ("older_loot", &d.older_loot)].into_iter().filter(|(_, rows)| !rows.is_empty()) {
                    f.push((list, Json::Arr(rows.iter().map(|l| {
                        let mut g = match l.pool {
                            Some(p) => vec![("pool", s(&self.pools[p as usize].id))],
                            None => vec![("item", s(&crate::item::def_key(l.def).unwrap_or_default()))],
                        };
                        if l.from != d.boss {
                            g.push(("from", enemy_id(l.from)));
                        }
                        g.push(("per_1000", n(l.per_1000 as f64)));
                        if let Some(h) = l.homes_per_1000 {
                            g.push(("homes_per_1000", n(h as f64)));
                        }
                        g.extend(finish_fields(l.finish));
                        obj(g)
                    }).collect())));
                }
                obj(f)
            })
            .collect();
        let realm = obj(vec![("tiers", Json::Arr(tiers)), ("lairs", Json::Arr(self.lairs.iter().map(|&k| enemy_id(k)).collect()))]);
        let pois = self
            .pois
            .iter()
            .map(|p| {
                let rows = Json::Arr(p.rows().iter().map(|r| s(r)).collect());
                let mut f = vec![("id", s(&p.id)), ("name", s(&p.name)), ("rings", Json::Arr(vec![n(p.rings.0 as f64), n(p.rings.1 as f64)])), ("count", n(p.count as f64))];
                if !p.kinds.is_empty() {
                    f.push(("enemies", Json::Arr(p.kinds.iter().map(|&k| enemy_id(k)).collect())));
                }
                f.push(("rows", rows));
                if !p.props.is_empty() || !p.bare.is_empty() {
                    f.push(("extra", Json::Arr(p.extra_lines().iter().map(|l| s(l)).collect())));
                }
                obj(f)
            })
            .collect();
        let regions = self
            .regions
            .iter()
            .enumerate()
            .filter(|(_, r)| !r.enemies.is_empty() || r.boss.is_some())
            .map(|(t, r)| {
                let mut f = vec![("id", s(crate::zones::THEME_IDS[t])), ("enemies", Json::Arr(r.enemies.iter().map(|&k| enemy_id(k)).collect()))];
                if let Some(b) = r.boss {
                    f.push(("boss", enemy_id(b)));
                }
                obj(f)
            })
            .collect();
        let weapon_fx = self
            .weapon_fx
            .iter()
            .map(|fx| {
                let mut f = vec![("weapon", s(crate::item::WEAPON_KINDS[fx.family as usize % crate::item::WEAPON_KINDS.len()]))];
                if fx.tiers != (0, u8::MAX) {
                    f.push(("tiers", Json::Arr(vec![n(fx.tiers.0 as f64), n(fx.tiers.1 as f64)])));
                }
                if let Some(d) = fx.variant.and_then(|v| crate::item::variant_def(fx.family, v)) {
                    f.push(("variant", s(d.2)));
                }
                if let Some(e) = fx.enchant {
                    f.push(("enchant", s(crate::item::ENCHANTS[e as usize % crate::item::ENCHANTS.len()].name)));
                }
                if let Some(k) = &fx.item {
                    f.push(("item", s(k)));
                }
                f.push(("shot", s(&self.shots[fx.shot as usize % self.shots.len()].id)));
                obj(f)
            })
            .collect();
        let mut world_fields = vec![("realm", realm), ("regions", Json::Arr(regions)), ("weapon_fx", Json::Arr(weapon_fx)), ("dungeons", Json::Arr(dungeons)), ("pois", Json::Arr(pois)), ("devices", Json::Arr(self.devices.iter().filter_map(|d| Json::parse(&d.src).ok()).collect())), ("forms", Json::Arr(self.forms.iter().filter_map(|d| Json::parse(&d.src).ok()).collect())), ("sets", Json::Arr(self.sets.iter().filter_map(|d| Json::parse(&d.src).ok()).collect())), ("blueprints", Json::Arr(self.blueprints.iter().filter_map(|d| Json::parse(&d.src).ok()).collect())), ("feats", Json::Arr(self.feats.iter().filter_map(|d| Json::parse(&d.src).ok()).collect()))];
        // Loot pools only when the pack has some, so a pack without them writes (and hashes)
        // as it always did.
        if !self.pools.is_empty() {
            let pools = self.pools.iter().map(|p| {
                let mut f = vec![("id", s(&p.id)), ("kind", s(crate::loot::pool_kind_name(p.kind)))];
                f.push(("items", Json::Arr(p.entries.iter().map(|&(d, w)| {
                    let mut e = vec![("item", s(&crate::item::def_key(d).unwrap_or_default()))];
                    if w != 1 {
                        e.push(("weight", n(w as f64)));
                    }
                    obj(e)
                }).collect())));
                f.extend(finish_fields(p.finish));
                obj(f)
            }).collect();
            world_fields.push(("loot_pools", Json::Arr(pools)));
        }
        if !self.pool_rolls.is_empty() {
            use crate::loot::RollAt;
            let rolls = self.pool_rolls.iter().map(|r| {
                let mut f = vec![("pool", s(&self.pools[r.pool as usize].id))];
                f.push(match r.at {
                    RollAt::Enemy(k) => ("enemy", enemy_id(k)),
                    RollAt::Region(t) => ("region", s(crate::zones::THEME_IDS[t as usize])),
                    RollAt::Dungeon(d) => ("dungeon", s(&self.dungeons[d as usize].id)),
                    RollAt::Event(e) => ("event", s(["any", "world", "holiday"][e as usize % 3])),
                    RollAt::Anywhere => ("anywhere", Json::Bool(true)),
                });
                f.push(("per_1000", n(r.per_1000 as f64)));
                if r.bosses_only {
                    f.push(("bosses_only", Json::Bool(true)));
                }
                obj(f)
            }).collect();
            world_fields.push(("pool_rolls", Json::Arr(rolls)));
        }
        let world = obj(world_fields);

        let layouts = self.layouts.iter().map(|o| (o.dungeon.clone(), o.to_json().write())).collect();
        Files { items: self.items.write(), shots: shots.write(), enemies: enemies.write(), skins: skins.write(), world: world.write(), layouts }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Layout overlays (EDIT-002): a pack without any hashes exactly as before they existed;
    /// one with an overlay reads, writes back the same and hashes differently; overlays for no
    /// dungeon, under the wrong file name, twice, or for the Abyss are refused.
    #[test]
    fn layout_overlays_read_write_and_hash() {
        let a = Content::shipped();
        let files = a.to_files();
        assert!(files.layouts.is_empty(), "no overlays are shipped yet");
        assert_eq!(a.hash, fnv(&files.world, fnv(&files.enemies, fnv(&files.shots, 0xCBF2_9CE4_8422_2325))), "without overlays the hash is the old one");
        let d = a.dungeons.iter().position(|d| !d.legendary).unwrap();
        let id = a.dungeons[d].id.clone();
        let text = format!(r#"{{ "dungeon": "{id}", "edits": [{{ "op": "tile", "kind": "rubble", "from": "entrance", "x": -1, "y": -1, "w": 3, "h": 3 }}] }}"#);
        let with = Files { layouts: vec![(id.clone(), text.clone())], ..files.clone() };
        let b = Content::parse(&with).expect("an overlay reads");
        assert_eq!(b.layout(d as u8).map(|o| o.edits.len()), Some(1));
        assert_ne!(b.hash, a.hash, "the overlay is part of the rules both sides must share");
        assert_eq!(Content::parse(&b.to_files()).unwrap(), b);
        // Saved to a folder and loaded back, the overlay comes too.
        let dir = std::env::temp_dir().join(format!("lotl-layout-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        b.save(&dir).unwrap();
        assert!(dir.join("layouts").join(format!("{id}.json")).is_file());
        assert_eq!(Content::load(&dir).unwrap().hash, b.hash);
        let _ = std::fs::remove_dir_all(&dir);
        let refused = |layouts: Vec<(String, String)>| Content::parse(&Files { layouts, ..files.clone() }).is_err();
        assert!(refused(vec![("elsewhere".into(), text.clone())]), "file named after another dungeon");
        assert!(refused(vec![("no-such".into(), text.replace(&id, "no-such"))]), "no such dungeon");
        if let Some(abyss) = a.dungeons.iter().find(|d| d.legendary) {
            assert!(refused(vec![(abyss.id.clone(), text.replace(&id, &abyss.id))]), "the Abyss takes none yet");
        }
    }

    #[test]
    fn the_shipped_pack_reads_and_writes_back_the_same() {
        let a = Content::shipped();
        let files = a.to_files();
        let b = Content::parse(&files).expect("what was written must read");
        assert_eq!(a, b);
        assert_eq!(b.to_files(), files, "writing is stable: a save with no edits changes nothing");
        assert!(a.monsters.iter().any(|m| m.boss && m.phases.len() >= 3));
        // The hash follows the rules, not the art.
        let mut c = a.clone();
        c.skins[0].scale_pct += 10;
        c.link().unwrap();
        assert_eq!(c.hash, a.hash);
        c.monsters[0].hp_pct += 1;
        c.link().unwrap();
        assert_ne!(c.hash, a.hash);
    }

    #[test]
    fn a_broken_pack_says_where() {
        let good = Content::shipped().to_files();
        let bad = Files { enemies: good.enemies.replacen("\"shot\": \"", "\"shot\": \"no-such-", 1), ..good.clone() };
        let e = Content::parse(&bad).unwrap_err();
        assert!(e.starts_with("enemies.json: \"") && e.contains("phase 1 attack 1") && e.contains("no-such-"), "{e}");
        let bad = Files { shots: good.shots.replacen("\"speed\": ", "\"speed\": 9", 1), ..good.clone() };
        assert!(Content::parse(&bad).unwrap_err().contains("\"speed\" must be between"));
        let mut c = Content::shipped();
        c.monsters[0].phases[0].below_pct = 90;
        assert!(c.link().unwrap_err().contains("100%"));
    }

    #[test]
    fn removing_keeps_every_reference_true() {
        let mut c = Content::shipped();
        let names = |c: &Content| c.monsters.iter().map(|m| (m.id.clone(), c.skins[m.skin as usize].id.clone(), m.phases[0].attacks.iter().map(|a| c.shots[a.shot as usize].id.clone()).collect::<Vec<_>>())).collect::<Vec<_>>();
        let before = names(&c);
        // In use: refused, and nothing moved.
        assert!(c.remove_shot(c.player_shots[0] as usize).is_err());
        assert!(c.remove_enemy(0).unwrap_err().contains("realm"));
        assert!(c.remove_skin(c.monsters[0].skin as usize).is_err() && c.remove_rig(0).is_err());
        assert_eq!(names(&c), before);
        // Not in use: gone, and everything that pointed past it still points at the same thing.
        let spare = c.shots.len();
        c.shots.insert(1, ShotDef::new("spare", "Spare"));
        for a in c.monsters.iter_mut().flat_map(|m| &mut m.phases).flat_map(|p| &mut p.attacks) {
            a.shot += (a.shot >= 1) as u16;
        }
        for fx in &mut c.weapon_fx {
            fx.shot += (fx.shot >= 1) as u16;
        }
        for f in c.devices.iter_mut().flat_map(|d| d.fire.iter_mut().chain(&mut d.burst)) {
            f.shot += (f.shot >= 1) as u16;
        }
        for w in c.forms.iter_mut().filter_map(|f| f.weapon.as_mut()) {
            w.0 += (w.0 >= 1) as u16;
        }
        c.remove_shot(1).unwrap();
        assert_eq!((c.shots.len(), names(&c)), (spare, before.clone()));
        let walker = c.monsters.iter().position(|m| m.id == "arcane-elemental").unwrap();
        assert!(c.remove_enemy(walker).unwrap_err().contains("region"));
        let haunt = |c: &Content| c.regions.iter().map(|r| r.enemies.iter().map(|&e| c.monster(e).id.clone()).collect::<Vec<_>>()).collect::<Vec<_>>();
        for r in &mut c.regions {
            r.enemies.retain(|&e| e as usize != walker);
        }
        let kept = haunt(&c);
        c.remove_enemy(walker).unwrap();
        assert_eq!(haunt(&c), kept);
        c.link().unwrap();
        assert_eq!(names(&c), before.into_iter().filter(|b| b.0 != "arcane-elemental").collect::<Vec<_>>());
        assert_eq!(c.monster(c.dungeon(0).boss).id, "old-grizzly");
        // A form (`becomes`) is a reference too: refused while used, and followed when rows move.
        let bear = c.monsters.iter().position(|m| m.id == "the-first-beast-bear").unwrap();
        assert!(c.remove_enemy(bear).unwrap_err().contains("becomes"));
        let beast = c.monsters.iter().position(|m| m.id == "the-first-beast").unwrap();
        assert_eq!(c.monster(c.monsters[beast].phases[1].becomes.unwrap()).id, "the-first-beast-bear");
    }

    #[test]
    fn rows_follow_the_facing() {
        let knight = Rig::new("eight");
        assert_eq!((knight.row(0), knight.row(16384), knight.row(32768), knight.row(65535)), (0, 2, 4, 0));
        let hero = Rig { dirs: 16, first_deg: 90, ..Rig::new("sixteen") };
        assert_eq!((hero.row(16384), hero.row(0), hero.row(32768)), (0, 12, 4));
        let ids = ["walker", "walker-2"];
        assert_eq!(fresh_id("Walker!", ids.iter().copied()), "walker-3");
    }
}

#[cfg(test)]
mod weapon_fx_tests {
    use super::*;
    use crate::item;

    /// A weapon's look comes from world.json's `weapon_fx`, first match first; it never
    /// changes how the shot flies; and the pack survives a save and reload with it.
    #[test]
    fn weapons_pick_their_own_projectiles() {
        let c = Content::shipped();
        assert!(!c.weapon_fx.is_empty());
        let rifle = c.player_shots[RIFLE_ROUND as usize];
        let id = |s: u16| c.shot(s).id.as_str();
        // Soldier rifles: brass for the old guns, the plain tracer mid-way, a Gauss slug at the top.
        assert_eq!(id(c.weapon_shot(item::weapon(2, 0), rifle)), "brass-round");
        assert_eq!(id(c.weapon_shot(item::weapon(2, 3), rifle)), "rifle-round");
        assert_eq!(id(c.weapon_shot(item::weapon(2, 6), rifle)), "heavy-round");
        // An enchantment's look wins over the tier's.
        let hex = item::ENCHANTS.iter().position(|e| e.name == "Hexing").unwrap() as u8;
        let mods = item::Mods { variant: 0, rarity: 1, ench: [item::Ench { kind: hex, grade: 1 }, item::Ench::default(), item::Ench::default(), item::Ench::default()], ext: 0 };
        assert_eq!(id(c.weapon_shot(mods.pack() | item::weapon(2, 6), rifle)), "rifle-hex-round");
        // A reskinned drop fires its own look, whatever the tier rule says.
        let awp = (1..=8).find(|&v| item::variant_def(2, v).is_some_and(|d| d.2 == "Longshot")).unwrap();
        let m = item::Mods { variant: awp, ..item::Mods::default() };
        assert_eq!(id(c.weapon_shot(m.pack() | item::weapon(2, 6), rifle)), "awp-round");
        // Paladins and Death Knights share greatswords; each takes only the looks that fly
        // like its own shot.
        let gs = item::weapon(5, 4);
        assert_eq!(id(c.weapon_shot(item::weapon(crate::class::PRIEST_CLASS, 4), c.player_shots[crate::shot::WAND_BOLT as usize])), "wand-bolt-azure");
        assert_eq!(id(c.weapon_shot(gs, c.player_shots[crate::shot::GREAT_CLEAVE as usize])), "great-cleave-emerald");
        // Not a weapon: its own shot.
        assert_eq!(c.weapon_shot(item::armor(2, 3), rifle), rifle);
        // FX-009: a special unique wears its own look; its family's other weapons do not.
        let ut = item::def_gear(item::all_defs().into_iter().find(|&d| item::def_key(d).as_deref() == Some("rifle-final-directive")).unwrap());
        assert_eq!(id(c.weapon_shot(ut, rifle)), "ut-final-directive-round");
        assert_eq!(id(c.weapon_shot(item::weapon(2, 3), rifle)), "rifle-round");
        // Round trip.
        let again = Content::parse(&c.to_files()).unwrap();
        assert_eq!(again.weapon_fx, c.weapon_fx);
    }

    /// A device's look (Austin's turret sheet) may change only its name, colour and art.
    #[test]
    fn a_device_look_must_match_its_device() {
        let c = Content::shipped();
        let mut f = c.to_files();
        assert!(f.world.contains("\"turret-plasma\""));
        assert!(Content::parse(&f).is_ok());
        let row = f.world.lines().find(|l| l.contains("\"id\":\"turret-plasma\"") || l.contains("\"id\": \"turret-plasma\"")).map(str::to_string);
        // Wherever the row is written, a stronger look is refused.
        let i = f.world.find("turret-plasma").unwrap();
        let j = i + f.world[i..].find("\"damage_pct\"").unwrap();
        f.world.replace_range(j..j + "\"damage_pct\"".len(), "\"damage_pct\":90,\"x\"");
        let e = Content::parse(&f).err().unwrap_or_default();
        assert!(e.contains("look of"), "{e} {row:?}");
    }
}
