//! Fixed-point math shared by server and client.
//!
//! Simulation state is integers only, so every CPU and OS produces the same world bit for bit.
//! Floats appear once, to build the trig tables at start-up; `table_hash` pins the result in a
//! test. A shipping build should embed the tables as generated data instead.

use crate::rng::mix;
use std::sync::OnceLock;

/// Fixed-point scalar: 4096 units per tile.
pub type Fx = i32;
pub const FX_SHIFT: u32 = 12;
pub const ONE: Fx = 1 << FX_SHIFT;

/// Binary angle: 65536 steps per turn. 0 points along +x, 16384 along +y.
pub type Angle = u16;
pub const QUARTER: Angle = 16384;
pub const HALF: Angle = 32768;

pub const fn tiles(t: i32) -> Fx {
    t << FX_SHIFT
}

/// Tenths of a tile, for readable tuning constants.
pub const fn tenths(t: i32) -> Fx {
    (t << FX_SHIFT) / 10
}

pub fn sq(r: Fx) -> i64 {
    r as i64 * r as i64
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct V2 {
    pub x: Fx,
    pub y: Fx,
}

impl V2 {
    pub const fn new(x: Fx, y: Fx) -> Self {
        Self { x, y }
    }

    pub fn dist2(self, o: V2) -> i64 {
        let dx = (self.x - o.x) as i64;
        let dy = (self.y - o.y) as i64;
        dx * dx + dy * dy
    }

    /// The point `dist` units away along `angle`. A pure function: no accumulated error.
    pub fn step(self, angle: Angle, dist: i64) -> V2 {
        let (c, s) = dir(angle);
        V2::new(self.x + ((c as i64 * dist) >> 14) as Fx, self.y + ((s as i64 * dist) >> 14) as Fx)
    }

    pub fn angle_to(self, o: V2) -> Angle {
        atan2(o.y - self.y, o.x - self.x)
    }
}

struct Tables {
    sin: [i16; 4096],
    atan: [u16; 1025],
}

fn tables() -> &'static Tables {
    static T: OnceLock<Tables> = OnceLock::new();
    T.get_or_init(|| {
        let mut sin = [0i16; 4096];
        for (i, v) in sin.iter_mut().enumerate() {
            *v = ((i as f64 * std::f64::consts::TAU / 4096.0).sin() * 16384.0).round() as i16;
        }
        let mut atan = [0u16; 1025];
        for (i, v) in atan.iter_mut().enumerate() {
            *v = ((i as f64 / 1024.0).atan() * 65536.0 / std::f64::consts::TAU).round() as u16;
        }
        Tables { sin, atan }
    })
}

/// Unit direction as (cos, sin) in Q14.
pub fn dir(a: Angle) -> (i32, i32) {
    let t = tables();
    let i = (a >> 4) as usize;
    (t.sin[(i + 1024) & 4095] as i32, t.sin[i] as i32)
}

pub fn atan2(dy: Fx, dx: Fx) -> Angle {
    if dx == 0 && dy == 0 {
        return 0;
    }
    let (ax, ay) = ((dx as i64).abs(), (dy as i64).abs());
    let t = tables();
    let mut a: i32 = if ax >= ay {
        t.atan[(ay * 1024 / ax) as usize] as i32
    } else {
        16384 - t.atan[(ax * 1024 / ay) as usize] as i32
    };
    if dx < 0 {
        a = 32768 - a;
    }
    if dy < 0 {
        a = -a;
    }
    a as u16
}

/// Hash of the trig tables. Must be identical on every platform we ship.
pub fn table_hash() -> u64 {
    let t = tables();
    let mut h = 0u64;
    for &v in t.sin.iter() {
        h = mix(h ^ v as u16 as u64);
    }
    for &v in t.atan.iter() {
        h = mix(h ^ v as u64);
    }
    h
}
