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
    /// `stagger` (binary degrees, 65536 a turn) puts each bullet that much later in its weave
    /// than the one before, so a volley's bullets braid instead of crossing all at once.
    Wave { amp_x100: i32, period: u16, stagger: u16 },
    /// Flies out for half its life, then comes back.
    Boomerang,
    /// Speeds up (positive) or slows down (negative), in tenths of a tile a second, a second,
    /// starting `delay` ticks after it is fired. `cap_x10` is the speed it stops changing at,
    /// in tenths of a tile a second: a top speed when speeding up, a floor when slowing
    /// (0: no top speed; slows to a stop).
    Accel { x10: i32, delay: u16, cap_x10: i32 },
    /// Turns by this many tenths of a degree a second, tracing an arc, starting `delay` ticks
    /// after it is fired and for `stop` ticks (0: for good); then flies straight on.
    /// Alternate bullets turn opposite ways.
    Curve { deg_x10: i32, delay: u16, stop: u16 },
    /// A figure of eight through the point it was fired from, `size_x100` hundredths of a
    /// tile long, once every `period` ticks. It never leaves. Alternate bullets mirror.
    Loop { size_x100: i32, period: u16 },
    /// Flies out to `radius_x100` hundredths of a tile and circles the point it was fired
    /// from, by this many tenths of a degree a second. Alternate bullets circle the other way.
    Orbit { deg_x10: i32, radius_x100: i32 },
    /// Not a bullet but a beam: a line from where it was fired, `length_x100` hundredths of a
    /// tile long (cut short by a wall), that stays for the shot's life and hurts whatever
    /// stands in it once every `every` ticks. `radius` is half its width; speed means nothing.
    Beam { length_x100: i32, every: u16 },
}

pub const PATH_NAMES: [&str; 8] = ["straight", "wave", "boomerang", "accel", "curve", "loop", "orbit", "beam"];

impl Path {
    pub fn index(&self) -> usize {
        match self {
            Path::Straight => 0,
            Path::Wave { .. } => 1,
            Path::Boomerang => 2,
            Path::Accel { .. } => 3,
            Path::Curve { .. } => 4,
            Path::Loop { .. } => 5,
            Path::Orbit { .. } => 6,
            Path::Beam { .. } => 7,
        }
    }

    /// A path of this kind with ordinary values, for the editor's kind switch.
    pub fn of(index: usize) -> Path {
        match index {
            1 => Path::Wave { amp_x100: 50, period: 12, stagger: 0 },
            2 => Path::Boomerang,
            3 => Path::Accel { x10: -30, delay: 0, cap_x10: 0 },
            4 => Path::Curve { deg_x10: 600, delay: 0, stop: 0 },
            5 => Path::Loop { size_x100: 300, period: 60 },
            6 => Path::Orbit { deg_x10: 1200, radius_x100: 300 },
            7 => Path::Beam { length_x100: 800, every: 6 },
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
    /// A hit jumps on to the nearest other enemy: how many times, how far (tenths of a tile),
    /// and what share of the damage each jump keeps, in percent. (0, ..): it does not chain.
    pub chain: (u8, u8, u8),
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
pub const PLAYER_SHOTS: [&str; 21] = [
    "wand-bolt", "sword-slash", "rifle-round", "arrow", "shield-wave", "frag-shard", "heavy-arrow", "pistol-round", "great-cleave", "crossbow-bolt", "spell-spark", "staff-wave", "katana-slash",
    "dagger-stab", "shuriken", "lute-note", "chain-bolt", "axe-cleave", "hammer-smash", "scythe-sweep", "shotgun-pellet",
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
/// The Sorcerer's lightning: it jumps from enemy to enemy (`ShotDef::chain`).
pub const CHAIN_BOLT: u8 = 16;
/// The Axe: a broad cleave that passes through.
pub const AXE_CLEAVE: u8 = 17;
/// The Hammer: a slow, heavy blow that ignores Defence.
pub const HAMMER_SMASH: u8 = 18;
/// The Scythe: a sweep that flies out and comes back, passing through both ways.
pub const SCYTHE_SWEEP: u8 = 19;
/// The Shotgun: a wide fan of pellets that die a few tiles out.
pub const SHOTGUN_PELLET: u8 = 20;

impl ShotDef {
    pub fn new(id: &str, name: &str) -> ShotDef {
        ShotDef { id: id.into(), name: name.into(), speed_x10: 80, life: 40, radius_x10: 3, path: Path::Straight, pierce: false, armor_pierce: false, passes_cover: false, chain: (0, 0, 0), shape: Shape::Orb, color: 0xFF5A6E, spin: false, sprite: None }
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
        match self.path {
            // These stay round where they were fired: their reach is their size.
            Path::Loop { size_x100, .. } => return ONE * size_x100 / 100,
            Path::Orbit { radius_x100, .. } => return ONE * radius_x100 / 100,
            Path::Beam { length_x100, .. } => return ONE * length_x100 / 100,
            _ => {}
        }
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
        Path::Wave { amp_x100, period, stagger } => {
            let along = origin.step(angle, speed * t);
            let phase = ((t * 65536 / period.max(1) as i64) as u16).wrapping_add(stagger.wrapping_mul(index as u16));
            let mut side = V2::new(0, 0).step(phase, (ONE * amp_x100 / 100) as i64).y as i64 * flip;
            // A staggered bolt starts off its centre line, so its swing grows in over the
            // first quarter period: every bolt still leaves the muzzle (2026-12-15).
            if stagger != 0 {
                let ramp = (period / 4).max(1) as i64;
                side = side * t.min(ramp) / ramp;
            }
            along.step(angle.wrapping_add(QUARTER), side)
        }
        Path::Boomerang => {
            let half = d.life as i64 / 2;
            origin.step(angle, speed * if t <= half { t } else { (d.life as i64 - t).max(0) })
        }
        Path::Accel { x10, delay, cap_x10 } => {
            // Tenths of a tile a second, a second, as fixed point a tick, a tick.
            let a = (ONE * x10 / 9000) as i64;
            let (d, cap) = (t.min(delay as i64), (ONE * cap_x10 / 300) as i64);
            // Ticks of changing speed so far, and how many there can be before it settles.
            let t1 = t - d;
            let (settle, after) = if a > 0 {
                if cap > speed { ((cap - speed) / a, cap) } else if cap_x10 > 0 { (0, speed) } else { (i64::MAX, 0) }
            } else if a < 0 {
                // A slowing bullet stops (or holds its floor) where its speed runs out; it
                // never turns back.
                let floor = cap.clamp(0, speed);
                (((speed - floor) / -a).max(1), floor)
            } else {
                (i64::MAX, 0)
            };
            let tc = t1.min(settle);
            origin.step(angle, speed * d + speed * tc + a * tc * tc / 2 + after * (t1 - tc))
        }
        Path::Curve { deg_x10, delay, stop } => {
            // Tenths of a degree a second, as binary angle a tick.
            let turn = deg_x10 as i64 * 65536 / 108_000 * flip;
            let d = t.min(delay as i64);
            let start = origin.step(angle, speed * d);
            if turn == 0 || t == d {
                return start.step(angle, speed * (t - d));
            }
            // Ticks spent turning, and ticks flown straight on after the turn stops.
            let tt = if stop > 0 { (t - d).min(stop as i64) } else { t - d };
            let radius = speed * 10430 / turn.abs();
            let side = if turn > 0 { QUARTER } else { QUARTER.wrapping_neg() };
            let from = angle.wrapping_sub(side);
            let to = from.wrapping_add((turn * tt) as u16);
            let (a, b) = (V2::new(0, 0).step(from, radius), V2::new(0, 0).step(to, radius));
            let end = V2::new(start.x + b.x - a.x, start.y + b.y - a.y);
            end.step(angle.wrapping_add((turn * tt) as u16), speed * (t - d - tt))
        }
        Path::Loop { size_x100, period } => {
            // Along the aim: one swing out and back each way a period; across it: twice as
            // often and half as far. Together a figure of eight.
            let phase = (t * 65536 / period.max(1) as i64) as u16;
            let size = (ONE * size_x100 / 100) as i64;
            let along = V2::new(0, 0).step(phase, size).y as i64;
            let across = V2::new(0, 0).step(phase.wrapping_mul(2), size / 2).y as i64 * flip;
            origin.step(angle, along).step(angle.wrapping_add(QUARTER), across)
        }
        // A beam's "bullet" is its far end (before any wall): the line is origin to here.
        Path::Beam { length_x100, .. } => origin.step(angle, (ONE * length_x100 / 100) as i64),
        Path::Orbit { deg_x10, radius_x100 } => {
            let turn = deg_x10 as i64 * 65536 / 108_000 * flip;
            let r = (speed * t).min((ONE * radius_x100 / 100) as i64);
            origin.step(angle.wrapping_add((turn * t) as u16), r)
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
        let staff = ShotDef { path: Path::Wave { amp_x100: 45, period: 10, stagger: 0 }, ..ShotDef::new("staff", "Staff") };
        let (a, b) = (shot_pos(&staff, o, 0, 0, 3), shot_pos(&staff, o, 0, 1, 3));
        assert_eq!(a.x, b.x);
        assert_eq!(a.y - o.y, o.y - b.y);
    }

    /// The paths added for the master audit (phase 1): each is the same pure function of the
    /// tick on server and client, so these numbers are what both see.
    #[test]
    fn delayed_capped_turning_looping_and_orbiting_paths() {
        let o = V2::new(tiles(50), tiles(50));
        let base = ShotDef { speed_x10: 60, life: 120, ..ShotDef::new("t", "T") };
        let at = |d: &ShotDef, age: u32| shot_pos(d, o, 0, 0, age);
        let step = |d: &ShotDef, age: u32| ((at(d, age + 1).dist2(at(d, age)) as u64).isqrt()) as Fx;
        // Old content (no delay, no limit) flies exactly as before.
        let old = ShotDef { path: Path::Accel { x10: -30, delay: 0, cap_x10: 0 }, ..base.clone() };
        let (a, t) = ((ONE * -30 / 9000) as i64, 20i64);
        assert_eq!(at(&old, 20), o.step(0, old.speed() as i64 * t + a * t * t / 2));
        // Delayed acceleration: straight at its own speed until the delay, then faster, and
        // never past its top speed.
        let acc = ShotDef { path: Path::Accel { x10: 120, delay: 15, cap_x10: 150 }, ..base.clone() };
        let straight = ShotDef { path: Path::Straight, ..base.clone() };
        assert_eq!(at(&acc, 15), at(&straight, 15));
        assert!(at(&acc, 40).x > at(&straight, 40).x);
        let top = ONE * 150 / 300;
        assert!((step(&acc, 100) - top).abs() <= 2 && step(&acc, 110) == step(&acc, 100), "holds its top speed: {} vs {top}", step(&acc, 100));
        // Slowing to a floor instead of a stop.
        let slow = ShotDef { path: Path::Accel { x10: -60, delay: 0, cap_x10: 20 }, ..base.clone() };
        let floor = ONE * 20 / 300;
        assert!((step(&slow, 110) - floor).abs() <= 2, "{} vs {floor}", step(&slow, 110));
        // No jump where the phases of a path meet.
        for d in [&acc, &slow] {
            for age in 0..119 {
                assert!(step(d, age) <= d.speed().max(top) + 2, "jump at {age}");
            }
        }
        // A turn that waits, turns a quarter, then flies straight on that heading.
        // 90 degrees a second for 30 ticks (one second) = a quarter turn.
        let turn = ShotDef { path: Path::Curve { deg_x10: 900, delay: 10, stop: 30 }, ..base.clone() };
        assert_eq!(at(&turn, 10), at(&straight, 10));
        let (p, q) = (at(&turn, 60), at(&turn, 90));
        assert!((q.x - p.x).abs() < ONE / 8 && (q.y - p.y).abs() > tiles(5), "after the turn it flies along the new heading: {p:?} {q:?}");
        for age in 0..119 {
            assert!((step(&turn, age) - turn.speed()).abs() <= turn.speed() / 8 + 2, "speed holds through the turn at {age}: {}", step(&turn, age));
        }
        // A loop comes back through the muzzle every half period and never strays past its size.
        let lp = ShotDef { path: Path::Loop { size_x100: 300, period: 60 }, ..base.clone() };
        assert!(at(&lp, 30).dist2(o) < sq(ONE / 8) && at(&lp, 60).dist2(o) < sq(ONE / 8));
        assert!(at(&lp, 15).dist2(o) > sq(tiles(2)));
        for age in 0..120 {
            assert!(at(&lp, age).dist2(o) <= sq(tiles(3) + tiles(2)));
        }
        assert_eq!(at(&lp, 10).y - o.y, o.y - shot_pos(&lp, o, 0, 1, 10).y, "alternate bullets mirror");
        // An orbit flies out to its radius and stays on it.
        let orb = ShotDef { path: Path::Orbit { deg_x10: 1200, radius_x100: 300 }, ..base.clone() };
        for age in 40..120 {
            let r = (at(&orb, age).dist2(o) as u64).isqrt() as Fx;
            assert!((r - tiles(3)).abs() <= ONE / 16, "radius {r} at {age}");
        }
        assert!(at(&orb, 40) != at(&orb, 41));
        assert_eq!((lp.range(), orb.range()), (tiles(3), tiles(3)));
    }
}
