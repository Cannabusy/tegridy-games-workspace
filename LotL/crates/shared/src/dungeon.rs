//! Dungeons, as data. A dungeon is an instance of its own: a map generated for that one
//! opening, its own monsters and boss, room for fifty players, and no place on the realm's
//! map. A portal that does not last leads in; leaving puts you back where you came in. There are three ways a portal can appear, and
//! each dungeon says which apply to it: dropped by particular monsters when they die, standing
//! at a site the realm's seed chose, or opened by using its key.

use crate::fx::*;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DungeonDef {
    pub id: String,
    pub name: String,
    /// Difficulty of everything inside, on the same scale as the realm's rings.
    pub tier: u8,
    /// Which of the content's enemies fill it, and which is its boss.
    pub minion: u8,
    pub boss: u8,
    /// Enemy kinds that may leave a portal here when killed, and how often, per thousand kills.
    pub dropped_by: Vec<u8>,
    pub drop_per_1000: u32,
    /// The realm's seed places standing portals to it.
    pub in_world: bool,
    pub color: u32,
    /// More kinds that fill it alongside `minion`, taking turns.
    pub minions: Vec<u8>,
    /// Elite demons standing guard in the Abyss's stages (each a boss of its own).
    pub elites: Vec<u8>,
    /// How it is laid out and dressed (`dens::STYLE_IDS`: den, warren, fort, keep, pit; the
    /// old cave when not given).
    pub style: u8,
    /// A stage of the legendary dungeon the realm closes into: no key, portal or site leads
    /// here, only the realm closing (see `World::close_realm`). Beating its boss opens the
    /// way to the `next` stage; the last stage's boss is the final boss.
    pub legendary: bool,
    pub next: Option<u8>,
}

impl DungeonDef {
    /// Which enemy stands at minion place `j` (0..MINIONS).
    pub fn minion_at(&self, j: usize) -> u8 {
        if self.minions.is_empty() { self.minion } else { [self.minion].iter().chain(&self.minions).nth(j % (self.minions.len() + 1)).copied().unwrap_or(self.minion) }
    }
}

/// A dungeon's key is an item, and items are saved by id: so a content pack may hold this
/// many dungeons, and a dungeon keeps its place in the list for as long as its keys exist.
pub const MAX_DUNGEONS: usize = 16;

/// How long a portal stands, in seconds, by how it came to be.
pub const DROPPED_SECS: u32 = 40;
pub const KEYED_SECS: u32 = 60;
pub const STANDING_SECS: u32 = 120;
/// A standing portal's site is quiet for this long between portals.
pub const SITE_REST_SECS: u32 = 60;
/// An instance closes this long after its boss dies, and never lasts longer than the limit.
pub const CLEARED_SECS: u32 = 40;
pub const LIMIT_SECS: u32 = 600;
/// How close a character must stand to a portal to step through it.
pub const PORTAL_REACH: Fx = ONE * 2;

/// Each instance is carved into a slot of its own, this many tiles square, on a grid east of
/// the realm. `ISOLATION` tiles of solid rock lie between any slot and anything else: more
/// than anyone is ever sent (see `VIEW_REACH`), so nothing in one instance can be seen, heard
/// or hit from another, or from the realm.
pub const POCKET: i32 = 40;
pub const ISOLATION: i32 = 24;
pub const POCKET_PITCH: i32 = POCKET + ISOLATION;
/// How many slots stand side by side, and how much wider that makes the map.
pub const COLUMNS: i32 = 3;
pub const STRIP: i32 = COLUMNS * POCKET_PITCH;
/// The farthest anything is replicated from its viewer, in tiles, on either axis: the
/// server's 5 x 5 block of 8-tile cells reaches two whole cells past the viewer's own.
pub const VIEW_REACH: i32 = 23;
pub const MINIONS: usize = 12;
/// The most players one instance holds. A full instance's portal turns the next one away.
pub const PLAYER_CAP: usize = 50;
