//! Projectile types. Every weapon, ability and monster attack names one of these, the way a
//! gun names its ammunition: how fast it flies, how long it lives, how big it is, the path it
//! takes, and what it looks like.
//!
//! A bullet's position is a pure function of its shot type, where and when it was fired, and
//! the tick. That function is `shot_pos`, in fixed point, and the server and every client run
//! it: so however odd the path, the bullet on screen is where the server says it is.

use crate::fx::*;

/// The path a bullet takes. Distances are in hundredths of a tile and time in ticks, the
/// units the content files and the editor use; `shot_pos` turns them into fixed point.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Path {
    Straight,
    /// Weaves from side to side. Alternate bullets of a volley weave in opposite directions.
    Wave { amp_x100: i32, period: u16 },
    /// Flies out for half its life, then comes back.
    Boomerang,
    /// Speeds up (positive) or slows down (negative), in tenths of a tile a second, a second.
    Accel { x10: i32 },
    /// Turns by this many tenths of a degree a second, tracing an arc. Alternate bullets
    /// turn opposite ways.
    Curve { deg_x10: i32 },
}

pub const PATH_NAMES: [&str; 5] = ["straight", "wave", "boomerang", "accel", "curve"];

impl Path {
    pub fn index(&self) -> usize {
        match self {
            Path::Straight => 0,
            Path::Wave { .. } => 1,
            Path::Boomerang => 2,
            Path::Accel { .. } => 3,
            Path::Curve { .. } => 4,
        }
    }

    /// A path of this kind with ordinary values, for the editor's kind switch.
    pub fn of(index: usize) -> Path {
        match index {
            1 => Path::Wave { amp_x100: 50, period: 12 },
            2 => Path::Boomerang,
            3 => Path::Accel { x10: -30 },
            4 => Path::Curve { deg_x10: 600 },
            _ => Path::Straight,
        }
    }
}

/// How a client draws it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Orb,
    Bolt,
    Arrow,
    Slash,
    Blob,
    Star,
    Flame,
    Blade,
    Rock,
    Shard,
}

pub const SHAPES: [Shape; 10] = [Shape::Orb, Shape::Bolt, Shape::Arrow, Shape::Slash, Shape::Blob, Shape::Star, Shape::Flame, Shape::Blade, Shape::Rock, Shape::Shard];
pub const SHAPE_NAMES: [&str; 10] = ["orb", "bolt", "arrow", "slash", "blob", "star", "flame", "blade", "rock", "shard"];

/// One projectile type, as the content files hold it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShotDef {
    pub id: String,
    pub name: String,
    /// Tenths of a tile a second.
    pub speed_x10: i32,
    /// Ticks it flies for.
    pub life: u16,
    /// Tenths of a tile.
    pub radius_x10: i32,
    pub path: Path,
    pub pierce: bool,
    /// Its damage ignores Defence (statuses that change damage taken still count).
    pub armor_pierce: bool,
    /// Flies through walls.
    pub passes_cover: bool,
    pub shape: Shape,
    pub color: u32,
    /// The shape spins as it flies.
    pub spin: bool,
    /// A picture to draw instead of the shape: art, not rules.
    pub sprite: Option<ShotSprite>,
}

/// A shot drawn from a sheet: its frames side by side in one file under `content/sprites`,
/// pointing right (the way it flies). Only the client and the editor look at this.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ShotSprite {
    /// Path under `content/sprites`, such as `fx/FireSpell.png`.
    pub file: String,
    pub frames: u16,
    /// The point of a frame that sits where the shot is: the head of a streak, the middle of
    /// a ball. In pixels of one frame.
    pub anchor: (i16, i16),
    /// How long the frame's long side is drawn, in hundredths of a tile.
    pub length_x100: u16,
    pub fps: u16,
    /// Which way the picture's front points, in degrees clockwise from right on screen: 0 for
    /// art drawn flying right, -90 for a sweep drawn opening upwards. Turned to fly forward.
    pub faces_deg: i16,
}

/// The shots the player classes name in code, until weapons are content too. A content
/// pack must define each of these ids.
pub const PLAYER_SHOTS: [&str; 16] = [
    "wand-bolt", "sword-slash", "rifle-round", "arrow", "shield-wave", "frag-shard", "heavy-arrow", "pistol-round", "great-cleave", "crossbow-bolt", "spell-spark", "staff-wave", "katana-slash",
    "dagger-stab", "shuriken", "lute-note",
];
pub const WAND_BOLT: u8 = 0;
pub const SWORD_SLASH: u8 = 1;
/// The Soldier's rifle (slot 2 was the Wizard's staff bolt, still in the pack for enemies).
pub const RIFLE_ROUND: u8 = 2;
pub const ARROW: u8 = 3;
pub const SHIELD_WAVE: u8 = 4;
/// The Soldier's grenade burst (slot 5 was the Wizard's spark).
pub const FRAG_SHARD: u8 = 5;
pub const HEAVY_ARROW: u8 = 6;
/// The Gunslinger's revolver.
pub const PISTOL_ROUND: u8 = 7;
/// The Death Knight's greatsword: a wide arc that passes through.
pub const GREAT_CLEAVE: u8 = 8;
/// The Hunter's heavy bolt, which passes through.
pub const CROSSBOW_BOLT: u8 = 9;
/// The Death Knight's ring of souls.
pub const SOUL_SPARK: u8 = 10;
/// The Wizard's staff: two bolts that weave across each other.
pub const STAFF_WAVE: u8 = 11;
/// The Ninja's katana: a short cut that passes through.
pub const KATANA_SLASH: u8 = 12;
/// The Rogue's dagger: quick, mid range.
pub const DAGGER_STAB: u8 = 13;
/// The Ninja's thrown star: far, and it passes through.
pub const SHURIKEN: u8 = 14;
/// The Bard's notes.
pub const LUTE_NOTE: u8 = 15;

impl ShotDef {
    pub fn new(id: &str, name: &str) -> ShotDef {
        ShotDef { id: id.into(), name: name.into(), speed_x10: 80, life: 40, radius_x10: 3, path: Path::Straight, pierce: false, armor_pierce: false, passes_cover: false, shape: Shape::Orb, color: 0xFF5A6E, spin: false, sprite: None }
    }

    /// Distance a tick, in fixed point.
    #[inline]
    pub fn speed(&self) -> Fx {
        ONE * self.speed_x10 / 300
    }

    #[inline]
    pub fn radius(&self) -> Fx {
        tenths(self.radius_x10)
    }

    pub fn range(&self) -> Fx {
        let far = shot_pos(self, V2::new(0, 0), 0, 0, if self.path == Path::Boomerang { self.life as u32 / 2 } else { self.life as u32 });
        (far.dist2(V2::new(0, 0)) as u64).isqrt() as Fx
    }
}

/// A shot's life in ticks, stretched by `far` tenths: a weapon's range enchantment. Server
/// and client both use this, so a longer-ranged volley ends on the same tick for both.
pub fn stretched_life(life: u16, far: u8) -> u16 {
    (life as u32 * (10 + far as u32) / 10).min(u16::MAX as u32) as u16
}

/// Where bullet `index` of a volley is, `age` ticks after it was fired from `origin` along
/// `angle`. A pure function in fixed point: the server and every client compute the same.
pub fn shot_pos(d: &ShotDef, origin: V2, angle: Angle, index: u8, age: u32) -> V2 {
    let (t, speed) = (age as i64, d.speed() as i64);
    let flip = if index & 1 == 1 { -1 } else { 1 };
    match d.path {
        Path::Straight => origin.step(angle, speed * t),
        Path::Wave { amp_x100, period } => {
            let along = origin.step(angle, speed * t);
            let phase = (t * 65536 / period.max(1) as i64) as u16;
            let side = V2::new(0, 0).step(phase, (ONE * amp_x100 / 100) as i64).y as i64 * flip;
            along.step(angle.wrapping_add(QUARTER), side)
        }
        Path::Boomerang => {
            let half = d.life as i64 / 2;
            origin.step(angle, speed * if t <= half { t } else { (d.life as i64 - t).max(0) })
        }
        Path::Accel { x10 } => {
            // Tenths of a tile a second, a second, as fixed point a tick, a tick. A slowing
            // bullet stops where its speed runs out; it never turns back.
            let a = (ONE * x10 / 9000) as i64;
            let t = if a < 0 { t.min((speed / -a).max(1)) } else { t };
            origin.step(angle, speed * t + a * t * t / 2)
        }
        Path::Curve { deg_x10 } => {
            // Tenths of a degree a second, as binary angle a tick.
            let turn = deg_x10 as i64 * 65536 / 108_000 * flip;
            if turn == 0 {
                return origin.step(angle, speed * t);
            }
            let radius = speed * 10430 / turn.abs();
            let side = if turn > 0 { QUARTER } else { QUARTER.wrapping_neg() };
            let from = angle.wrapping_sub(side);
            let to = from.wrapping_add((turn * t) as u16);
            let (a, b) = (V2::new(0, 0).step(from, radius), V2::new(0, 0).step(to, radius));
            V2::new(origin.x + b.x - a.x, origin.y + b.y - a.y)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::Content;

    #[test]
    fn every_path_starts_at_the_muzzle_and_moves() {
        let content = Content::shipped();
        let o = V2::new(tiles(50), tiles(50));
        for d in &content.shots {
            for index in 0..2 {
                assert_eq!(shot_pos(d, o, 9000, index, 0), o, "{} must start where it is fired", d.name);
                let (a, b) = (shot_pos(d, o, 9000, index, 3), shot_pos(d, o, 9000, index, 4));
                assert!(a != o && a != b, "{} must move", d.name);
                for age in 0..d.life as u32 {
                    let (p, q) = (shot_pos(d, o, 9000, index, age), shot_pos(d, o, 9000, index, age + 1));
                    assert!(p.dist2(q) <= sq(tiles(2)), "{} jumps at age {age}", d.name);
                }
            }
            assert!(d.range() > tiles(1), "{} goes nowhere", d.name);
        }
    }

    #[test]
    fn boomerangs_come_home_and_waves_cross_over() {
        let o = V2::new(tiles(50), tiles(50));
        let blade = ShotDef { path: Path::Boomerang, life: 64, ..ShotDef::new("blade", "Blade") };
        assert_eq!(shot_pos(&blade, o, 0, 0, blade.life as u32), o);
        let staff = ShotDef { path: Path::Wave { amp_x100: 45, period: 10 }, ..ShotDef::new("staff", "Staff") };
        let (a, b) = (shot_pos(&staff, o, 0, 0, 3), shot_pos(&staff, o, 0, 1, 3));
        assert_eq!(a.x, b.x);
        assert_eq!(a.y - o.y, o.y - b.y);
    }
}
