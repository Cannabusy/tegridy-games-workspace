//! Devices: things a character leaves standing in the world for a while.
//!
//! One implementation for every such thing (directive of 2026-12-13, phase 2): a summoned
//! minion, a turret, a decoy, a trap, a thrown and fused explosive, a totem, an aura. A device
//! is a row of `world.json`'s `devices`, built from a few independent parts; what a class
//! ability or an item places is only a choice of row. The kernel (`kernel::world::devices`)
//! runs them; clients are sent them as entities and draw them from the same row.
//!
//! Parts, all optional and freely combined:
//! - `motion`: stays where it was put, follows its owner, flies to where it was thrown, or
//!   seeks the nearest enemy (homing).
//! - `taunt`: enemies fighting nearby turn on it instead of on players (a decoy).
//! - `fire`: shoots a volley at the nearest enemy every so often (a minion, a turret).
//! - `pulse`: every so often, everything within a radius is healed, hurt or given a status
//!   effect (a totem, an aura, a burning patch).
//! - `trigger`: once armed, an enemy stepping near sets it off (a trap, a mine).
//! - `burst`: the volley it fires when set off, or when its time runs out (`fuse`).
//!
//! A device belongs to its owner: its shots and pulses are the owner's for damage, loot and
//! experience. It goes when its time is up, when its health is gone, when the owner has more
//! of its kind than `limit`, and (unless `keeps`) when the owner dies, leaves, or takes off or
//! swaps the ability item that placed it.

use crate::fx::*;

pub const MOTION_NAMES: [&str; 4] = ["fixed", "follow", "thrown", "seek"];
pub const FIXED: u8 = 0;
pub const FOLLOW: u8 = 1;
pub const THROWN: u8 = 2;
/// Flies from its owner the way it was sent and turns toward the nearest enemy it can see:
/// a homing missile. With a `trigger` it goes off on reaching one; a wall ends it.
pub const SEEK: u8 = 3;

/// A volley a device fires. `dmg_pct` is of the power it was placed with.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Fire {
    pub shot: u16,
    pub shots: u8,
    /// Degrees between neighbouring shots; 0 with several shots is a full ring.
    pub spread_deg: u16,
    pub dmg_pct: u16,
    /// Ticks between volleys, and how far away it picks a target (tenths of a tile).
    pub period: u16,
    pub range_x10: u16,
    /// A status effect its bullets give (`status::*`; 255: none), in tenths of a second.
    pub inflict: (u8, u8),
}

/// What a device does to everything round it every `period` ticks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Pulse {
    pub period: u16,
    pub radius_x10: u16,
    /// Healing to allies and damage to enemies, in percent of the power it was placed with.
    pub heal_pct: u16,
    pub dmg_pct: u16,
    /// Status effects (`status::*`; 255: none) and tenths of a second, for allies and enemies.
    pub ally: (u8, u8),
    pub enemy: (u8, u8),
    /// Allies in reach also lose every harmful effect (a cleanse).
    pub cleanse: bool,
    /// A second status for enemies in reach (255: none): one an enemy is immune to is
    /// skipped, so a control effect and a weakness can go together and a boss takes the one
    /// it can.
    pub enemy2: (u8, u8),
    /// Bosses are not given `enemy` (a control effect for the others), only `enemy2`.
    pub spare_bosses: bool,
    /// Enemies in reach (not bosses) are drawn this far toward its middle each pulse, in
    /// tenths of a tile, never through a wall (0: none).
    pub pull_x10: u16,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DeviceDef {
    pub id: String,
    pub name: String,
    /// Which skin it is drawn with (`skins.json`), or none: a plain marker in `color`.
    pub skin: Option<u16>,
    pub color: u32,
    pub motion: u8,
    /// How long it lasts, in ticks. A thrown one flies for `flight` of them first.
    pub life: u16,
    pub flight: u16,
    /// Health: enemy bullets that reach it wear it down. 0: nothing can hit it.
    pub hp: u16,
    pub radius_x10: u8,
    /// How many of this kind one owner may have out; placing one more removes the oldest.
    pub limit: u8,
    /// Stays when its owner dies, leaves or changes the ability item that placed it.
    pub keeps: bool,
    pub taunt: bool,
    /// How far from its owner a follower lets itself fall behind, in tenths of a tile.
    pub follow_x10: u8,
    /// A seeker's speed (tenths of a tile a second), how fast it can turn (degrees a second)
    /// and how far away it notices an enemy (tenths of a tile).
    pub seek: (u16, u16, u16),
    pub fire: Option<Fire>,
    pub pulse: Option<Pulse>,
    /// Ticks until it is armed, and how near an enemy sets it off (tenths of a tile).
    pub trigger: Option<(u16, u16)>,
    pub burst: Option<Fire>,
    /// Its burst also goes off when its time runs out.
    pub fuse: bool,
    /// What it leaves when it goes off: a device kind (an earlier row), how many, how far
    /// round it they land (tenths of a tile) and their power in percent of its own. A cluster
    /// bomb's bomblets, the fire a fire bomb leaves burning.
    pub leaves: Option<(u16, u8, u8, u16)>,
    /// A dungeon objective (`DungeonDef.objective`): seconds a player must stand by it
    /// holding the interact key to set it right. 0: not an objective.
    pub objective: u8,
    /// Ticks after it is placed before its pulse starts: the warning players get. Until
    /// then it is not armed, and is drawn as an outline filling up.
    pub delay: u16,
    /// A telegraph: it does nothing but show, for its whole life, where an enemy's attack
    /// is about to land (`Attack.warn`). Drawn on the ground in its shape.
    pub mark: Option<Mark>,
    /// A look of an earlier row (`"look_of"`), worn by whoever places that row holding one of
    /// `"look_items"` (items.json keys): same in every rule, only its art differs (checked in
    /// `Content::link`). Austin's turret sheet gives the Sentry a turret per Grenade.
    pub look: Option<(u16, Vec<String>)>,
    /// The row as written, so a pack saved by a tool keeps it word for word.
    pub src: String,
}

/// The shape a telegraph draws on the ground, from where its enemy stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Mark {
    pub shape: u8,
    /// How far it reaches, in tenths of a tile (a ring's radius).
    pub len_x10: u8,
    /// A cone's whole arc in degrees; a line's whole width in tenths of a tile.
    pub width: u16,
}

pub const MARK_RING: u8 = 0;
pub const MARK_CONE: u8 = 1;
pub const MARK_LINE: u8 = 2;
pub const MARK_NAMES: [&str; 3] = ["ring", "cone", "line"];

impl DeviceDef {
    pub fn radius(&self) -> Fx {
        tenths(self.radius_x10 as i32)
    }
}

/// The most devices in one world, and of one owner (whatever the rows allow).
pub const MAX_DEVICES: usize = 1024;
pub const MAX_PER_OWNER: usize = 12;
