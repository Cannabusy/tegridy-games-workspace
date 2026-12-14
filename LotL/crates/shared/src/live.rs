//! Live content edits: projectiles and enemies changed on a running world from the dev
//! client, on top of the content pack.
//!
//! An edit is one line, `shot.<id>.<field> = <value>` or `enemy.<id>.<field> = <value>`
//! (an enemy's phase and attack fields are `p<N>.<field>` and `p<N>.a<M>.<field>`). The server
//! keeps them with the tuning knobs in `tuning.cfg`, applies them to its pack (`Live::apply`)
//! and sends the same text to every player, whose client applies it to its own copy, so both
//! sides fly the same bullets. The pack's hash is kept: an edit is not a different pack.
//!
//! Fields are listed here (`SHOT_FIELDS`, `ENEMY_FIELDS`, `PHASE_FIELDS`, `ATTACK_FIELDS`) so
//! the dev client can draw an editor for each without knowing what it means.

use crate::content::Content;
use crate::monster::{Aim, Move, AIM_NAMES, MOVE_NAMES};
use crate::shot::{Path, ShotSprite, PATH_NAMES, SHAPES, SHAPE_NAMES};
use crate::tune::Tune;
use std::collections::BTreeMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// A whole number shown divided by `div`.
    Num { min: i32, max: i32, step: i32, div: i32 },
    Flag,
    Color,
    /// One of a fixed list of names.
    Pick(&'static [&'static str]),
    /// One of the pack's shots (by id).
    Shot,
    /// One of the pack's skins (by id).
    Skin,
    /// One of the pictures the pack's shots use, or none.
    Sprite,
}

pub struct Field {
    pub key: &'static str,
    pub label: &'static str,
    pub kind: Kind,
}

const fn num(key: &'static str, label: &'static str, min: i32, max: i32, step: i32, div: i32) -> Field {
    Field { key, label, kind: Kind::Num { min, max, step, div } }
}

pub const SHOT_FIELDS: [Field; 14] = [
    num("speed", "Speed", 1, 600, 5, 10),
    num("life", "Life (ticks)", 1, 600, 1, 1),
    num("radius", "Hit size", 1, 50, 1, 10),
    Field { key: "pierce", label: "Pierce", kind: Kind::Flag },
    Field { key: "armor_pierce", label: "Ignores DEF", kind: Kind::Flag },
    Field { key: "passes_cover", label: "Through walls", kind: Kind::Flag },
    Field { key: "path", label: "Path", kind: Kind::Pick(&PATH_NAMES) },
    num("path_a", "Path amount", -7200, 7200, 5, 1),
    num("path_b", "Path period", 0, 600, 1, 1),
    num("path_c", "Path limit", 0, 6000, 5, 1),
    Field { key: "shape", label: "Shape", kind: Kind::Pick(&SHAPE_NAMES) },
    Field { key: "color", label: "Color", kind: Kind::Color },
    Field { key: "sprite", label: "Picture", kind: Kind::Sprite },
    num("size", "Picture size", 5, 2000, 5, 100),
];

pub const ENEMY_FIELDS: [Field; 6] = [
    num("hp", "Health", 1, 100_000, 10, 1),
    num("reward", "XP reward", 0, 100_000, 10, 1),
    num("radius", "Hit size", 1, 60, 1, 10),
    num("aggro", "Sight", 1, 40, 1, 1),
    Field { key: "boss", label: "Boss", kind: Kind::Flag },
    Field { key: "skin", label: "Look", kind: Kind::Skin },
];

pub const PHASE_FIELDS: [Field; 4] = [
    num("below", "Below health", 1, 100, 5, 1),
    Field { key: "move", label: "Movement", kind: Kind::Pick(&MOVE_NAMES) },
    num("distance", "Distance", 0, 40, 1, 1),
    num("speed", "Speed", 0, 1000, 10, 1),
];

pub const ATTACK_FIELDS: [Field; 8] = [
    Field { key: "shot", label: "Projectile", kind: Kind::Shot },
    num("count", "Count", 1, 64, 1, 1),
    num("spread", "Spread", 0, 3600, 50, 10),
    num("every", "Every (ticks)", 1, 6000, 5, 1),
    num("delay", "Delay (ticks)", 0, 6000, 5, 1),
    Field { key: "aim", label: "Aim", kind: Kind::Pick(&AIM_NAMES) },
    num("angle", "Angle", -3600, 3600, 50, 10),
    num("damage", "Damage", 0, 5000, 10, 1),
];

/// Everything the dev client changes on a world: the knobs and the content edits.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Live {
    pub tune: Tune,
    /// `shot.<id>.<field>` or `enemy.<id>...` to the value as text, sorted.
    pub edits: BTreeMap<String, String>,
}

/// The distinct pictures the pack's shots use, by file, in pack order.
pub fn sprites(base: &Content) -> Vec<ShotSprite> {
    let mut out: Vec<ShotSprite> = Vec::new();
    for s in base.shots.iter().filter_map(|s| s.sprite.clone()) {
        if !out.iter().any(|o| o.file == s.file) {
            out.push(s);
        }
    }
    out
}

impl Live {
    pub fn to_text(&self) -> String {
        let mut s = self.tune.to_text();
        for (k, v) in &self.edits {
            s += &format!("{k} = {v}\n");
        }
        s
    }

    pub fn from_text(text: &str) -> Live {
        let mut edits = BTreeMap::new();
        for line in text.lines().map(str::trim) {
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                if k.starts_with("shot.") || k.starts_with("enemy.") {
                    edits.insert(k.to_string(), v.trim().to_string());
                }
            }
        }
        Live { tune: Tune::from_text(text), edits }
    }

    /// The pack with every edit made. Edits naming something the pack lacks are skipped.
    pub fn apply(&self, base: &Content) -> Content {
        let mut c = base.clone();
        let sprites = sprites(base);
        // A picture's size after the picture itself ("size" sorts before "sprite").
        for (k, v) in self.edits.iter().filter(|(k, _)| !k.ends_with(".size")).chain(self.edits.iter().filter(|(k, _)| k.ends_with(".size"))) {
            set(&mut c, base, &sprites, k, v);
        }
        c
    }

    /// Set one edit; a value equal to the pack's own removes it. True if anything changed.
    pub fn edit(&mut self, base: &Content, key: &str, value: &str) -> bool {
        let sprites = sprites(base);
        // Made on top of the other edits (a path's amount needs its path, a size its picture),
        // then compared with the pack's own value.
        let mut probe = self.apply(base);
        if !set(&mut probe, base, &sprites, key, value) {
            return false;
        }
        let pack = get(base, key);
        let now = get(&probe, key);
        // Changing a path or a picture makes its amount or size mean something else.
        if key.ends_with(".path") || key.ends_with(".sprite") {
            let stem = &key[..key.rfind('.').unwrap_or(0)];
            for sub in [".path_a", ".path_b", ".size"] {
                self.edits.remove(&format!("{stem}{sub}"));
            }
        }
        let before = self.edits.get(key).cloned();
        if now == pack {
            self.edits.remove(key);
        } else if let Some(now) = now {
            self.edits.insert(key.to_string(), now);
        }
        self.edits.get(key).cloned() != before
    }

    /// Drop every edit of one shot or enemy (`shot.<id>` or `enemy.<id>`).
    pub fn reset(&mut self, prefix: &str) -> bool {
        let n = self.edits.len();
        let dot = format!("{prefix}.");
        self.edits.retain(|k, _| !k.starts_with(&dot));
        n != self.edits.len()
    }
}

fn shot_index(c: &Content, id: &str) -> Option<usize> {
    c.shots.iter().position(|s| s.id == id)
}

fn enemy_index(c: &Content, id: &str) -> Option<usize> {
    c.monsters.iter().position(|m| m.id == id)
}

/// Split `shot.<id>.<rest>`: ids hold no dots.
fn split(key: &str) -> Option<(&str, &str, &str)> {
    let (what, rest) = key.split_once('.')?;
    let (id, field) = rest.split_once('.')?;
    Some((what, id, field))
}

/// An enemy field path: (phase, attack, field).
fn enemy_path(field: &str) -> (Option<usize>, Option<usize>, &str) {
    let mut parts = field.split('.');
    let mut phase = None;
    let mut attack = None;
    let mut last = field;
    for p in parts.by_ref() {
        if let Some(n) = p.strip_prefix('p').and_then(|n| n.parse().ok()) {
            phase = Some(n);
        } else if let Some(n) = p.strip_prefix('a').and_then(|n| n.parse().ok()).filter(|_| phase.is_some()) {
            attack = Some(n);
        } else {
            last = p;
        }
    }
    (phase, attack, last)
}

fn clampn(kind: Kind, v: i64) -> i32 {
    match kind {
        Kind::Num { min, max, .. } => v.clamp(min as i64, max as i64) as i32,
        _ => v as i32,
    }
}

fn find_field(list: &'static [Field], key: &str) -> Option<&'static Field> {
    list.iter().find(|f| f.key == key)
}

fn parse_num(v: &str) -> Option<i64> {
    v.trim().parse::<i64>().ok()
}

fn parse_flag(v: &str) -> bool {
    matches!(v.trim(), "1" | "true" | "yes" | "on")
}

fn parse_color(v: &str) -> Option<u32> {
    u32::from_str_radix(v.trim().trim_start_matches('#'), 16).ok().filter(|c| *c <= 0xFF_FFFF)
}

fn pick(names: &[&str], v: &str) -> Option<usize> {
    names.iter().position(|n| *n == v.trim())
}

/// Read one field as its saved text, or None if the key names nothing.
pub fn get(c: &Content, key: &str) -> Option<String> {
    let (what, id, field) = split(key)?;
    match what {
        "shot" => {
            let s = &c.shots[shot_index(c, id)?];
            Some(match field {
                "speed" => s.speed_x10.to_string(),
                "life" => s.life.to_string(),
                "radius" => s.radius_x10.to_string(),
                "pierce" => (s.pierce as u8).to_string(),
                "armor_pierce" => (s.armor_pierce as u8).to_string(),
                "passes_cover" => (s.passes_cover as u8).to_string(),
                "path" => PATH_NAMES[s.path.index()].to_string(),
                "path_a" => match s.path {
                    Path::Wave { amp_x100, .. } => amp_x100,
                    Path::Accel { x10, .. } => x10,
                    Path::Curve { deg_x10, .. } | Path::Orbit { deg_x10, .. } => deg_x10,
                    Path::Loop { size_x100, .. } => size_x100,
                    Path::Beam { length_x100, .. } => length_x100,
                    _ => 0,
                }
                .to_string(),
                "path_b" => match s.path {
                    Path::Wave { period, .. } | Path::Loop { period, .. } => period as i32,
                    Path::Accel { delay, .. } | Path::Curve { delay, .. } => delay as i32,
                    Path::Beam { every, .. } => every as i32,
                    _ => 0,
                }
                .to_string(),
                "path_c" => match s.path {
                    Path::Accel { cap_x10, .. } => cap_x10,
                    Path::Curve { stop, .. } => stop as i32,
                    Path::Orbit { radius_x100, .. } => radius_x100,
                    _ => 0,
                }
                .to_string(),
                "shape" => SHAPE_NAMES[SHAPES.iter().position(|x| *x == s.shape)?].to_string(),
                "color" => format!("#{:06X}", s.color & 0xFF_FFFF),
                "sprite" => s.sprite.as_ref().map_or("none".to_string(), |sp| sp.file.clone()),
                "size" => s.sprite.as_ref().map_or(100, |sp| sp.length_x100).to_string(),
                _ => return None,
            })
        }
        "enemy" => {
            let m = &c.monsters[enemy_index(c, id)?];
            let (phase, attack, f) = enemy_path(field);
            match (phase, attack) {
                (None, _) => Some(match f {
                    "hp" => m.hp_pct.to_string(),
                    "reward" => m.reward_pct.to_string(),
                    "radius" => m.radius_x10.to_string(),
                    "aggro" => m.aggro.to_string(),
                    "boss" => (m.boss as u8).to_string(),
                    "skin" => c.skins.get(m.skin as usize)?.id.clone(),
                    _ => return None,
                }),
                (Some(p), None) => {
                    let ph = m.phases.get(p)?;
                    Some(match f {
                        "below" => ph.below_pct.to_string(),
                        "move" => MOVE_NAMES[ph.movement.index()].to_string(),
                        "distance" => ph.movement.distance().to_string(),
                        "speed" => ph.speed_pct.to_string(),
                        _ => return None,
                    })
                }
                (Some(p), Some(a)) => {
                    let at = m.phases.get(p)?.attacks.get(a)?;
                    let (aim, angle) = match at.aim {
                        Aim::Target(d) => (0, d),
                        Aim::Spin(d) => (1, d),
                    };
                    Some(match f {
                        "shot" => c.shots.get(at.shot as usize)?.id.clone(),
                        "count" => at.count.to_string(),
                        "spread" => at.spread_x10.to_string(),
                        "every" => at.period.to_string(),
                        "delay" => at.offset.to_string(),
                        "aim" => AIM_NAMES[aim].to_string(),
                        "angle" => angle.to_string(),
                        "damage" => at.dmg_pct.to_string(),
                        _ => return None,
                    })
                }
            }
        }
        _ => None,
    }
}

/// Make one edit on `c`. False if the key or value means nothing.
fn set(c: &mut Content, base: &Content, sprites: &[ShotSprite], key: &str, v: &str) -> bool {
    let Some((what, id, field)) = split(key) else { return false };
    match what {
        "shot" => {
            let Some(i) = shot_index(c, id) else { return false };
            let Some(f) = find_field(&SHOT_FIELDS, field) else { return false };
            let s = &mut c.shots[i];
            match field {
                "speed" | "life" | "radius" | "path_a" | "path_b" | "path_c" | "size" => {
                    let Some(n) = parse_num(v).map(|n| clampn(f.kind, n)) else { return false };
                    match field {
                        "speed" => s.speed_x10 = n,
                        "life" => s.life = n as u16,
                        "radius" => s.radius_x10 = n,
                        "path_a" => match &mut s.path {
                            Path::Wave { amp_x100, .. } => *amp_x100 = n.clamp(0, 1000),
                            Path::Accel { x10, .. } => *x10 = n.clamp(-2000, 2000),
                            Path::Curve { deg_x10, .. } | Path::Orbit { deg_x10, .. } => *deg_x10 = n,
                            Path::Loop { size_x100, .. } => *size_x100 = n.clamp(10, 6000),
                            Path::Beam { length_x100, .. } => *length_x100 = n.clamp(50, 4000),
                            _ => return false,
                        },
                        "path_b" => match &mut s.path {
                            Path::Wave { period, .. } | Path::Loop { period, .. } => *period = n.max(2) as u16,
                            Path::Accel { delay, .. } | Path::Curve { delay, .. } => *delay = n as u16,
                            Path::Beam { every, .. } => *every = n.clamp(2, 600) as u16,
                            _ => return false,
                        },
                        "path_c" => match &mut s.path {
                            Path::Accel { cap_x10, .. } => *cap_x10 = n.clamp(0, 600),
                            Path::Curve { stop, .. } => *stop = n as u16,
                            Path::Orbit { radius_x100, .. } => *radius_x100 = n.clamp(10, 6000),
                            _ => return false,
                        },
                        _ => match &mut s.sprite {
                            Some(sp) => sp.length_x100 = n as u16,
                            None => return false,
                        },
                    }
                }
                "pierce" => s.pierce = parse_flag(v),
                "armor_pierce" => s.armor_pierce = parse_flag(v),
                "passes_cover" => s.passes_cover = parse_flag(v),
                "path" => {
                    let Some(k) = pick(&PATH_NAMES, v) else { return false };
                    if k != s.path.index() {
                        s.path = Path::of(k);
                    }
                }
                "shape" => {
                    let Some(k) = pick(&SHAPE_NAMES, v) else { return false };
                    s.shape = SHAPES[k];
                }
                "color" => {
                    let Some(col) = parse_color(v) else { return false };
                    s.color = col;
                }
                "sprite" => {
                    let v = v.trim();
                    if v == "none" {
                        s.sprite = None;
                    } else {
                        let Some(sp) = sprites.iter().find(|sp| sp.file == v) else { return false };
                        // Its own picture keeps its own size; another starts at that one's.
                        let own = base.shots.get(i).and_then(|b| b.sprite.clone()).filter(|b| b.file == v);
                        s.sprite = Some(own.unwrap_or_else(|| sp.clone()));
                    }
                }
                _ => return false,
            }
            true
        }
        "enemy" => {
            let Some(i) = enemy_index(c, id) else { return false };
            let (phase, attack, f) = enemy_path(field);
            let shot = |id: &str| c.shots.iter().position(|s| s.id == id.trim());
            let skin = |id: &str| c.skins.iter().position(|s| s.id == id.trim());
            let (shot_i, skin_i) = (shot(v), skin(v));
            let m = &mut c.monsters[i];
            match (phase, attack) {
                (None, _) => {
                    let Some(fd) = find_field(&ENEMY_FIELDS, f) else { return false };
                    match f {
                        "boss" => m.boss = parse_flag(v),
                        "skin" => match skin_i {
                            Some(k) => m.skin = k as u16,
                            None => return false,
                        },
                        _ => {
                            let Some(n) = parse_num(v).map(|n| clampn(fd.kind, n)) else { return false };
                            match f {
                                "hp" => m.hp_pct = n as u32,
                                "reward" => m.reward_pct = n as u32,
                                "radius" => m.radius_x10 = n,
                                "aggro" => m.aggro = n,
                                _ => return false,
                            }
                        }
                    }
                }
                (Some(p), None) => {
                    let Some(fd) = find_field(&PHASE_FIELDS, f) else { return false };
                    let Some(ph) = m.phases.get_mut(p) else { return false };
                    match f {
                        "move" => match pick(&MOVE_NAMES, v) {
                            Some(k) => ph.movement = Move::of(k, ph.movement.distance().max(1)),
                            None => return false,
                        },
                        _ => {
                            let Some(n) = parse_num(v).map(|n| clampn(fd.kind, n)) else { return false };
                            match f {
                                "below" => ph.below_pct = n as u8,
                                "distance" => ph.movement = Move::of(ph.movement.index(), n),
                                "speed" => ph.speed_pct = n as u16,
                                _ => return false,
                            }
                        }
                    }
                }
                (Some(p), Some(a)) => {
                    let Some(fd) = find_field(&ATTACK_FIELDS, f) else { return false };
                    let Some(at) = m.phases.get_mut(p).and_then(|ph| ph.attacks.get_mut(a)) else { return false };
                    match f {
                        "shot" => match shot_i {
                            Some(k) => at.shot = k as u8,
                            None => return false,
                        },
                        "aim" => {
                            let Some(k) = pick(&AIM_NAMES, v) else { return false };
                            let d = match at.aim {
                                Aim::Target(d) | Aim::Spin(d) => d,
                            };
                            at.aim = if k == 0 { Aim::Target(d) } else { Aim::Spin(d) };
                        }
                        _ => {
                            let Some(n) = parse_num(v).map(|n| clampn(fd.kind, n)) else { return false };
                            match f {
                                "count" => at.count = n as u8,
                                "spread" => at.spread_x10 = n,
                                "every" => at.period = n as u16,
                                "delay" => at.offset = n as u16,
                                "angle" => {
                                    at.aim = match at.aim {
                                        Aim::Target(_) => Aim::Target(n),
                                        Aim::Spin(_) => Aim::Spin(n),
                                    }
                                }
                                "damage" => at.dmg_pct = n as u16,
                                _ => return false,
                            }
                        }
                    }
                }
            }
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_apply_round_trip_and_keep_the_hash() {
        let base = Content::shipped();
        let mut live = Live::default();
        assert!(live.edit(&base, "shot.arrow.speed", "200"));
        assert!(live.edit(&base, "shot.arrow.color", "#FF0000"));
        assert!(live.edit(&base, "shot.arrow.path", "wave"));
        let e = base.monsters[0].id.clone();
        assert!(live.edit(&base, &format!("enemy.{e}.hp"), "333"));
        assert!(live.edit(&base, &format!("enemy.{e}.p0.a0.count"), "7"));
        // Nonsense is refused; out of range is clamped; the pack's own value is no edit.
        assert!(!live.edit(&base, "shot.nope.speed", "3"));
        assert!(!live.edit(&base, "shot.arrow.bogus", "3"));
        assert!(live.edit(&base, "shot.arrow.life", "99999"));
        assert_eq!(live.edits.get("shot.arrow.life").map(String::as_str), Some("600"));
        let own = get(&base, "shot.arrow.life").unwrap();
        assert!(live.edit(&base, "shot.arrow.life", &own));
        assert!(!live.edits.contains_key("shot.arrow.life"));

        let c = live.apply(&base);
        let a = c.shots.iter().find(|s| s.id == "arrow").unwrap();
        assert_eq!((a.speed_x10, a.color, a.path.index()), (200, 0xFF0000, 1));
        assert_eq!(c.monsters[0].hp_pct, 333);
        assert_eq!(c.monsters[0].phases[0].attacks[0].count, 7);
        assert_eq!(c.hash, base.hash);

        let text = live.to_text();
        let back = Live::from_text(&text);
        assert_eq!(back, live);
        assert!(back.clone().reset("shot.arrow"));
        // Every field of every shot reads back as something it accepts.
        for s in &base.shots {
            for f in &SHOT_FIELDS {
                let key = format!("shot.{}.{}", s.id, f.key);
                if let Some(v) = get(&base, &key) {
                    let mut probe = base.clone();
                    let ok = set(&mut probe, &base, &sprites(&base), &key, &v);
                    assert!(ok || f.key.starts_with("path_") || f.key == "size", "{key} = {v}");
                    assert_eq!(probe.shots, base.shots.clone(), "{key} changed by its own value");
                }
            }
        }
    }
}
