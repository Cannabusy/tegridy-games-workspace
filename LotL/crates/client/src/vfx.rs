//! Short effects drawn in the world: a beam when someone warps out or in (portals, recalls,
//! respawns), sparkles when a potion is drunk, and the flashes of combat (muzzle flashes,
//! casts, bullets striking). Client-only: nothing here is on the wire.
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
    /// A bullet striking something: a flash, a ring and sparks in the shot's colour.
    Impact(u32),
    /// A gun going off: a flash at the muzzle, along the world angle it fired at.
    Muzzle(u32, u16),
    /// Any other attack leaving its owner: a quick ring in the shot's colour.
    Cast(u32),
    /// A spell burst from the effect packs (`props::BURSTS`): a holy nova, a heal, a smite...
    Burst(u8),
    /// A device going (expired or destroyed), by device kind: its "gone" burst, if its art has
    /// one (`props::Props::gone`), else nothing.
    Gone(u16),
}

/// How long a device's going plays (its burst is stretched or squeezed to it).
pub const GONE_SECS: f64 = 0.9;

pub const WARP_COLOR: u32 = 0x7FE4FF;
pub const HEALTH_COLOR: u32 = 0xFF5A6A;
pub const MANA_COLOR: u32 = 0x5A9CFF;
pub const FURY_COLOR: u32 = 0xFF9A2A;
pub const WARD_COLOR: u32 = 0xC8D6E8;
/// What each quick slot's drink sparkles in.
pub const DRINK_COLORS: [u32; 4] = [HEALTH_COLOR, MANA_COLOR, FURY_COLOR, WARD_COLOR];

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
            VfxKind::Impact(_) => 0.26,
            VfxKind::Muzzle(..) => 0.09,
            VfxKind::Cast(_) => 0.2,
            VfxKind::Burst(k) => crate::props::BURSTS.get(k as usize).map_or(0.5, |b| b.2 as f64),
            VfxKind::Gone(_) => GONE_SECS,
        }
    }

    /// Drawn over everything, not sorted in among the characters. A muzzle flash is sorted, so
    /// one at a weapon aimed away from the camera stays behind its shooter.
    pub fn overlay(&self) -> bool {
        matches!(self.kind, VfxKind::Impact(_) | VfxKind::Cast(_) | VfxKind::Burst(_) | VfxKind::Gone(_))
    }

    /// 0 to 1 through its life at `now`.
    pub fn t(&self, now: f64) -> f32 {
        ((now - self.at) / self.secs()).clamp(0.0, 1.0) as f32
    }
}
