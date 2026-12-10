//! Short effects drawn in the world: a beam when someone warps out or in (portals, recalls,
//! respawns), sparkles when a potion is drunk. Client-only: nothing here is on the wire.
//!
//! Anything may add one: `g.vfx.push(Vfx::new(kind, x, y, now))`. `render.rs` draws them
//! with the art in `props.rs`, and `Game::frame` ages them out.

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum VfxKind {
    /// Leaving: the beam lifts away.
    WarpOut,
    /// Arriving: the beam comes down and settles.
    WarpIn,
    /// Sparkles rising, in a colour: red for health, blue for mana, anything else.
    Sparkle(u32),
}

pub const WARP_COLOR: u32 = 0x7FE4FF;
pub const HEALTH_COLOR: u32 = 0xFF5A6A;
#[allow(dead_code)]
pub const MANA_COLOR: u32 = 0x5A9CFF;

#[derive(Clone, Copy, Debug)]
pub struct Vfx {
    pub kind: VfxKind,
    pub x: f32,
    pub y: f32,
    pub at: f64,
    /// Follows the local player (a potion drunk on the move).
    pub on_me: bool,
}

impl Vfx {
    pub fn new(kind: VfxKind, x: f32, y: f32, at: f64) -> Vfx {
        Vfx { kind, x, y, at, on_me: false }
    }

    pub fn on_me(kind: VfxKind, at: f64) -> Vfx {
        Vfx { kind, x: 0.0, y: 0.0, at, on_me: true }
    }

    pub fn secs(&self) -> f64 {
        match self.kind {
            VfxKind::WarpOut | VfxKind::WarpIn => 0.65,
            VfxKind::Sparkle(_) => 0.6,
        }
    }

    /// 0 to 1 through its life at `now`.
    pub fn t(&self, now: f64) -> f32 {
        ((now - self.at) / self.secs()).clamp(0.0, 1.0) as f32
    }
}
