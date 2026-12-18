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
    /// How hard its enemies hit and how much they take, on the 1-20 danger scale: the same
    /// as `tier` unless the row says more. `tier` stays 1-10: it is what loot, keys, portals
    /// and experience go by until the world itself reaches past ring 10 (phase 8).
    pub danger: u8,
    /// Which of the content's enemies fill it, and which is its boss.
    pub minion: u16,
    pub boss: u16,
    /// Enemy kinds that may leave a portal here when killed, and how often, per thousand kills.
    pub dropped_by: Vec<u16>,
    pub drop_per_1000: u32,
    /// The realm's seed places standing portals to it.
    pub in_world: bool,
    /// Out in the realm, a lair boss (one of the realm's elites) from this danger ring out may
    /// leave a portal here, this often per thousand kills (Austin, 2026-12-14: the higher
    /// dungeons may also drop from the elites at those levels). World.json `realm_elites`:
    /// `{"from_ring": 11, "per_1000": 6}`.
    pub realm_elites: Option<(u8, u16)>,
    /// A world event boss's own dungeon (Austin, 2026-12-14, Register 3 M5): its portal opens
    /// only where the boss it names in `dropped_by` falls as the world event, for
    /// `EVENT_PORTAL_SECS`. No key, shop, mission or ordinary drop leads there. World.json
    /// `"event": true`.
    pub event: bool,
    pub color: u32,
    /// More kinds that fill it alongside `minion`, taking turns.
    pub minions: Vec<u16>,
    /// Elite demons standing guard in the Abyss's stages (each a boss of its own).
    pub elites: Vec<u16>,
    /// How it is laid out and dressed (`dens::STYLE_IDS`: den, warren, fort, keep, pit; the
    /// old cave when not given).
    pub style: u8,
    /// A stage of the legendary dungeon the realm closes into: no key, portal or site leads
    /// here, only the realm closing (see `World::close_realm`). Beating its boss opens the
    /// way to the `next` stage; the last stage's boss is the final boss.
    pub legendary: bool,
    pub next: Option<u8>,
    /// Which portal art leads in (`PORTAL_THEMES`): picked per dungeon by its enemies and
    /// difficulty (Austin: verdant for low animal dens, tide for the middle, ember for demons
    /// and the high ones, arcane for the highest). Overgrown ones are static: see `overgrown`.
    pub portal: u8,
    /// What must be set right before its boss can be hurt: a device row with `objective`
    /// seconds, and how many stand about the dungeon.
    pub objective: Option<(u16, u8)>,
    /// Its own loot table: what its enemies may leave besides the ordinary drops. Each row
    /// is rolled on its own, for every looter of the kill.
    pub loot: Vec<Loot>,
    /// PC-02/PC-04 candidate rows (world.json `"older_loot"`, the same row syntax as `"loot"`):
    /// rolled like `loot`, but only under `--older-dungeon-loot`. Kept apart so the live table,
    /// its row numbers and everything that reads it stay exactly as they are with the flag off.
    /// A stage of the legendary dungeon rolls its own rows when its own boss falls.
    pub older_loot: Vec<Loot>,
    /// Its own reward rule (`loot::LootRule`: which input picks its rewards, how its gear and
    /// rows come out), and its bosses' (by enemy). World.json `"chances_by"`, `"gear_tier_by"`,
    /// `"gear_finish"`, `"loot_finish"` on the dungeon, and `"boss_loot": [{"enemy", ...the
    /// same fields}]`. All optional: empty, the loot configuration decides (`World::loot`).
    pub rule: crate::loot::LootRule,
    pub boss_rules: Vec<(u16, crate::loot::LootRule)>,
    /// How far it has been proven, on Austin's ladder (`report::STATUS`): set by a person in
    /// the row, never worked out. Without one: content configured.
    pub status: u8,
}

/// One row of a dungeon's loot table: the enemy that leaves it (in that dungeon only), the
/// item design, and its odds per thousand kills.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Loot {
    pub from: u16,
    pub def: crate::item::DefId,
    pub per_1000: u16,
    /// How the item comes out: a rolled rarity, a fixed one or plain (`loot::Finish`;
    /// world.json `"quality"` (a profile's name, `"plain"`, or four numbers), `"least"`,
    /// `"rarity"`, `"enchants"` on the row). A row that says nothing is `Finish::Auto`: its
    /// boss's or dungeon's `"loot_finish"`, else the loot configuration's profile for what the
    /// item is (`LootConfig::row_finish`): plain under the live configuration, as always.
    pub finish: crate::loot::Finish,
    /// The row gives one item drawn from this pool (`Content::pools`) instead of `def`
    /// (world.json `"pool"` in place of `"item"`).
    pub pool: Option<u16>,
    /// SB-01 (`--ut-homes`, off): the row's chance under Austin's Untiered acquisition
    /// categories (world.json `"homes_per_1000"`), used instead of `per_1000` with the flag on.
    /// A row added only for the candidate has `per_1000` 0.
    pub homes_per_1000: Option<u16>,
}

/// Portal art, by name in world.json's dungeon `portal`. Rift is the realm's gate and the way
/// out of a dungeon (no dungeon asks for it, but nothing stops one).
pub const PORTAL_THEMES: [&str; 6] = ["rift", "verdant", "tide", "ember", "arcane", "overgrown"];
pub const PORTAL_RIFT: u8 = 0;
pub const PORTAL_VERDANT: u8 = 1;
pub const PORTAL_TIDE: u8 = 2;
pub const PORTAL_EMBER: u8 = 3;
pub const PORTAL_ARCANE: u8 = 4;
pub const PORTAL_OVERGROWN: u8 = 5;

/// The portal art a dungeon gets when world.json does not say: by its tier.
pub const fn portal_for_tier(tier: u8) -> u8 {
    match tier {
        0..=2 => PORTAL_VERDANT,
        3..=4 => PORTAL_TIDE,
        5..=7 => PORTAL_EMBER,
        _ => PORTAL_ARCANE,
    }
}

/// Overgrown dungeons stand for good at sites the realm's seed picks past the Wilderness Ditch
/// when the world is made (`OVERGROWN_PER_REALM` a realm), and nothing else leads in: no key,
/// no drop. Their portal never runs out; a fresh instance opens behind it whenever the last
/// one closes.
pub const OVERGROWN_PER_REALM: usize = 2;

impl DungeonDef {
    /// The reward rule this dungeon sets for enemy `kind`, if it sets one.
    pub fn boss_rule(&self, kind: u16) -> Option<&crate::loot::LootRule> {
        self.boss_rules.iter().find(|(k, _)| *k == kind).map(|(_, r)| r)
    }

    /// One of the static dungeons past the Wilderness Ditch.
    pub fn overgrown(&self) -> bool {
        self.portal == PORTAL_OVERGROWN
    }

    /// Can a key lead here (the shop's keys, a reward's "key for your level", missions)? Not
    /// to the legendary dungeon, the Overgrown ones, or a world event boss's own.
    pub fn keyed(&self) -> bool {
        !self.legendary && !self.overgrown() && !self.event
    }

    /// Which of the three Overgrown looks it stands in while nobody is inside (0 overgrown,
    /// 1 torn): the tier-10 one is torn already. With someone inside fighting, the client
    /// shows it a stage further gone (2: torn and crackling).
    pub fn overgrown_stage(&self) -> usize {
        if self.tier >= 10 { 1 } else { 0 }
    }

    /// Which enemy stands at minion place `j` (0..MINIONS).
    pub fn minion_at(&self, j: usize) -> u16 {
        if self.minions.is_empty() { self.minion } else { [self.minion].iter().chain(&self.minions).nth(j % (self.minions.len() + 1)).copied().unwrap_or(self.minion) }
    }
}

/// A dungeon's key is an item, and items are saved by id: so a content pack may hold this
/// many dungeons, and a dungeon keeps its place in the list for as long as its keys exist.
/// The first sixteen keep their first-page key ids; the rest have a block on a later page
/// (`item::key`). It was 16 until protocol 72.
pub const MAX_DUNGEONS: usize = 64;
/// The top of the danger scale (Austin, 2026-12-14: danger runs smoothly 1-20).
pub const MAX_DANGER: u8 = 20;

/// How long a portal stands, in seconds, by how it came to be.
pub const DROPPED_SECS: u32 = 40;
/// How long the portal a world event boss leaves to its own dungeon stays open: everyone who
/// fought it has time to gather and go in.
pub const EVENT_PORTAL_SECS: u32 = 120;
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
///
/// The generator still carves a `DEN_SIDE` square map, `DEN_AT` tiles in from the slot's
/// corner; the rock round it is room for the live editor to grow the dungeon into (DUNG-001,
/// Austin 2026-12-17: "dungeon expansion"; making dungeons bigger is his layout call, not a
/// generator change). Was 40 (the generated side) until protocol 132. The generated map was
/// 40 square until protocol 140 (DUNG-015: halls a third bigger each way, gated).
pub const POCKET: i32 = 64;
pub const DEN_SIDE: i32 = 52;
pub const DEN_AT: i32 = (POCKET - DEN_SIDE) / 2;
/// The Abyss keeps the size it had with 40-tile slots on a 64-tile pitch (`abyss.rs` lays its
/// set pieces on that map): `ABYSS_W` wide, `abyss_h(rows)` tall.
pub const ABYSS_W: i32 = 40 + (COLUMNS - 1) * 64;
pub const fn abyss_h(rows: i32) -> i32 {
    40 + (rows - 1) * 64
}
pub const ISOLATION: i32 = 24;
pub const POCKET_PITCH: i32 = POCKET + ISOLATION;
/// How many slots stood side by side when a world's slots were counted (`slot_plan`); the
/// strip itself is as many columns wide as it takes to hold them.
pub const COLUMNS: i32 = 3;
/// The slot pitch a world's slots are counted on: the 64 tiles they were laid on before
/// protocol 132. Every open slot holds a dungeon portal somewhere (a matured world keeps
/// nearly all of them open), so the count is part of the game: it did not change when slots
/// grew, nor did the Abyss's rows.
pub const COUNT_PITCH: i32 = 64;

/// A world's dungeon strip, for the realms' width `strip_x` (`Terrain::strip_x`): the Abyss's
/// rows, how many ordinary slots (the hideout among them) and how many columns of
/// `POCKET_PITCH` slots hold them. The rows and the count are what they were on the old pitch;
/// the columns grow until the strip, as tall as the map is wide, holds them.
pub const fn slot_plan(strip_x: i32) -> SlotPlan {
    let realms = crate::terrain::REALMS as i32;
    let counted = strip_x + COLUMNS * COUNT_PITCH;
    let rows = counted / COUNT_PITCH / 2 / realms;
    let abyss_rows = if rows < 1 { 1 } else if rows > 4 { 4 } else { rows };
    let ordinary = COLUMNS * (counted / COUNT_PITCH - realms * abyss_rows);
    let mut columns = COLUMNS;
    loop {
        let side = strip_x + columns * POCKET_PITCH;
        if columns * (side / POCKET_PITCH) >= columns * abyss_rows * realms + ordinary {
            return SlotPlan { abyss_rows, ordinary, columns, side };
        }
        columns += 1;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlotPlan {
    pub abyss_rows: i32,
    pub ordinary: i32,
    pub columns: i32,
    /// The whole map's side, the strip included.
    pub side: i32,
}
/// The farthest anything is replicated from its viewer, in tiles, on either axis: the
/// server's 5 x 5 block of 8-tile cells reaches two whole cells past the viewer's own.
pub const VIEW_REACH: i32 = 23;
pub const MINIONS: usize = 12;
/// The most players one instance holds. A full instance's portal turns the next one away.
pub const PLAYER_CAP: usize = 50;
/// The Abyss (a legendary dungeon) holds a whole collapsed realm: 200 (Austin, 2026-12-12).
pub const ABYSS_CAP: usize = 200;

/// How many one instance of this dungeon holds.
pub fn cap(def: &DungeonDef) -> usize {
    if def.legendary { ABYSS_CAP } else { PLAYER_CAP }
}
