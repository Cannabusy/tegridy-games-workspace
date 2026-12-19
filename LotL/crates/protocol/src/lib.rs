//! The game wire protocol: every message a client and the world server exchange.
//!
//! All numbers are little-endian. Positions in snapshots are 1/16 of a tile in a u16 that
//! wraps every 4,096 tiles (`wire16`), read as the value nearest the receiver's own position
//! (`near16`); a client's own position is sent exactly, in kernel fixed-point (4096 units per
//! tile).
//! There are no developer messages here, and there never will be: tooling has its own protocol.
//!
//! Sizes are part of the contract and pinned by tests. Every byte on a common message is
//! multiplied by everyone in view, every snapshot, for every player.

pub mod admin;
pub mod auth;
pub mod chat;
pub mod dev;
pub mod restart;
pub mod trade;
pub mod ws;

pub use trade::*;

/// Protocol 124 (REV-010): the Divine Catalyst resource and craft bit 3 (`--divine-catalyst`).
/// Protocol 126 (REV-019): craft byte bit 4, `--ut-rare` (blueprints take a Divine Catalyst).
/// Protocol 127 (DR-02): craft byte bit 5, `--market-rarity` (the Market keeps rarity on listings;
/// `town::listing` reads saved offers with their rarity whatever the switch says).
/// Protocol 128 (DR-12): two live tuning knobs (`druid_forms_c`, `inspired_dmg`; the tuning
/// table grows), the `form-claw` shot and the `wolf-c`, `bear-c`, `hawk-c` form rows, all off
/// by default.
/// Protocol 129 (EDIT-004, live dungeon editor): `S_LAYOUT` (the overlay an instance is laid
/// with when it is not the content pack's) and the admin layout ops `AD_LAYOUT_*` (27-30).
/// Protocol 130 (Stream B, SB-01..03): three economy flags, all off: `--ut-homes` (dungeon loot
/// rows gain `homes_per_1000`), `--boss-redistribution` and `--forge-f1` (craft bit 64: the
/// client shows the forge's catalyst count from it); the catalyst has its own chance table.
/// Protocol 131 (Austin's D1-D4, ED-01..04): under `--forge-f1` the forge takes catalysts by item
/// tier (`progression::F1_CATALYSTS`; the client shows them from the same table) and catalysts
/// drop twice as often at danger 10-15; `BC_OPEN_PCT` 65 with `BC_BOSS_PCT` resized. All off.
/// Protocol 132 (DUNG-001, EDIT-007): dungeon slots are 64 tiles square (`dungeon::POCKET`)
/// with the 40-tile generated map in their middle, so the map's geometry changed; overlay
/// props may `block` (the tile is laid as rock, `Pocket::solid`).
/// Protocol 133 (EDIT-008): the Abyss takes a layout (`S_LAYOUT` for an Abyss slot, edit
/// lines with `home-N` and `spawn N` past 11, offsets to 255 tiles).
/// Protocol 134 (EDIT-009): `S_PLACE`, a realm place (prefab) an admin changed live; the
/// admin layout ops work on the place the admin stands in out in a realm.
/// Protocol 135 (EDIT-010): realm places carry props (solid ones laid as rock), bare areas and
/// moved camps (`S_PLACE` lines past the rows; place edits `prop`, `bare`, `spawn`).
/// Protocol 136 (DUNG-007): dungeon styles `stronghold` and `bastion` and a pit that varies by
/// opening (`dens.rs`): client and server must carve the same maps.
/// Protocol 137 (PC-02, PC-04; `--older-dungeon-loot`, off): seven forge plans appended
/// (`item::PLANS` 35, blueprint rows 28-34, marked `"candidate"`), dungeon rows `"older_loot"`,
/// and craft bit 7 (`S_WORKSHOP`), which tells the client to list the candidate's blueprints.
/// Protocol 138 (CLASS-008, CRAFT-010, PET-008): a monster's mark carries its Hex in the top
/// byte (`status::mark_hex`); the Mage's orb detonates Hex (shared class rules); workshop op
/// `OP_SCRAP_MANY` (11) and pet op `PET_TAKE_EGG` (7).
/// Protocol 139 (UX-124): the roster carries each character's four worn items (`CharEntry::gear`)
/// in a trailing block, so character select shows their gear.
/// Protocol 140 (DUNG-015): generated dungeon maps 52 tiles square with halls a third bigger
/// each way (Convergence's `keep-classic` keeps its old hall) and a gate into each hall;
/// `S_PORTALS` carries which halls stand shut.
/// Protocol 141 (2026-12-18, Austin's net meter note): `S_PORTALS` carries the lair bitmap
/// only when it changed since that client's last one; clients keep the last bitmap otherwise.
/// Protocol 142 (MON-007): the account journey carries the hideout reward chest (24 slots of
/// item + count, `journey::ChestSlot`); journey op `OP_CHEST_TAKE` (7) takes a slot or all.
/// Protocol 143 (GATH-011): ore veins and fishing spots are finite and shared; `S_GATHER`'s view
/// gains what the node has left and held in all (u16 each), and a working goes on a piece at a
/// time until the node is empty (`DONE`) or the player walks off.
/// Protocol 144 (D-BASE-3, candidate `--ut-forge-categories`, off): `S_WORKSHOP` ends with a
/// second crafting byte (`EconConfig::craft_bits2`, bit 0 the flag); items.json Untiered rows
/// carry `"ut_category"`, which the forge reads under the flag.
/// Protocol 145 (BUG-010, BANK-420): the server takes every journey op up to `journey::OP_LAST`
/// (it dropped `OP_CHEST_TAKE`); the bank holds up to 420 slots (`town::VAULT_MAX`), so
/// `S_TRADE` sends its bank counts as u16 and bank requests carry slot high bytes in
/// `TradeReq.price` (`TradeReq::bank`, `bank_a`, `bank_b`).
/// Protocol 146 (D-BASE-3 tiered option 3, candidate `--forge-low-steps`, off): the second
/// crafting byte's bit 1; a tiered piece's steps to Uncommon and Rare take
/// `progression::FORGE_LOW_STEP_PCT` of their ingots and essence under the flag.
pub const PROTOCOL: u8 = 146;

/// Protocol 125 (REV-016): the trade state ends with the last refusal (why, count).

/// Protocol 123 (REV-011): `S_WORKSHOP` ends with the egg byte after the craft byte (`pet::EggConfig::client_byte`).

/// Protocol 122 (S58 review, 2026-12-16): after a snapshot's volleys, its marks: a count (u8)
/// and that many records of `MARK_BYTES`: entity id (u16) and the statuses others see on it
/// (u32, `lw_shared::status::SHOWN` bits). Every snapshot lists the marks near the player
/// afresh; an entity not listed shows none.
pub const MARK_BYTES: usize = 6;
/// The most marks in one snapshot.
pub const MARK_CAP: usize = 120;

pub fn write_mark(out: &mut Vec<u8>, id: u16, bits: u32) {
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
}

/// The marks at the end of a snapshot (`rest` starts at the count), as (id, bits).
pub fn read_marks(rest: &[u8]) -> Vec<(u16, u32)> {
    let Some(&n) = rest.first() else { return Vec::new() };
    rest[1..].chunks_exact(MARK_BYTES).take(n as usize).map(|r| (u16::from_le_bytes([r[0], r[1]]), u32::from_le_bytes([r[2], r[3], r[4], r[5]]))).collect()
}

/// A kernel position (4,096 units a tile) as it goes on the wire in snapshots and volleys:
/// 1/16 tile in a u16 that wraps every 4,096 tiles (protocol 98). Nothing is sent farther
/// than a few cells from its viewer, so the receiver can always tell which wrap is meant
/// (`near16`), and no map or realm size limits positions any more.
#[inline]
pub const fn wire16(v: i32) -> u16 {
    (v >> 8) as u16
}

/// Read a `wire16` position as the one, in 1/16 tile, nearest `anchor` (a kernel position:
/// the receiver's own, exact from the snapshot head). Right for anything within 2,048 tiles.
#[inline]
/// A kernel position as 1/16 tile in a u32, absolute: for the few positions sent outside
/// the snapshot (loot bags, portals), which may be anywhere on a map of any size.
pub const fn wire32(v: i32) -> u32 {
    (v >> 8) as u32
}

pub const fn near16(w: u16, anchor: i32) -> i32 {
    let a = anchor >> 8;
    a + w.wrapping_sub(a as u16) as i16 as i32
}

// Client to server.
/// Retired: joining by name alone, before accounts. Servers refuse it as another version.
/// Sign in with `auth::C_LOGIN`, then pick a character with `auth::C_PLAY`.
pub const C_JOIN: u8 = 1;
pub const C_INPUT: u8 = 2;
pub const C_ACTION: u8 = 3;

// Server to client.
pub const S_WELCOME: u8 = 1;
pub const S_SNAP: u8 = 2;
pub const S_REFUSED: u8 = 3;
/// What the player wears and carries, and their loot bags on the ground. Sent when it changes.
/// `op, worn[4], pack[20], quick slots[3] (consumable kind u8: `item::consumable`, 0-3 the
/// potions and tinctures, 4 the Potion of Recall since protocol 121; count u8), bags, then per bag:
/// x, y (u32, 1/16 tile, `wire32`), items[8]`, then the prestige picks per stat (u8 x 8; an older server
/// sends none), the elixirs drunk (u8 x 8), the Elixir of Fortune's seconds left (u16) and the
/// insured items (count u8, then Gear each), the food eaten (u8, u16 seconds), the mode byte and,
/// since stream A batch 5 (2026-12-16, PERSIST-008), the instance id of each worn and pack slot
/// (u64 x 24, 0: none; an older server sends none, an older client reads past them). Every item
/// is a u64 `Gear`: base id and enchantments.
pub const S_INV: u8 = 4;
pub const INV_HEAD: usize = 1 + 8 * (4 + 20) + 2 * 3;
pub const BAG_BYTES: usize = 8 + 8 * 8;
/// The dungeon portals near the player, once a second.
/// `op, count, then per portal: x, y (u32, 1/16 tile, `wire32`), dungeon, seconds left, instance slot,
/// players inside, and the seed (u32) the instance's map is generated from`; then each
/// realm's state (`REALM_BYTES` in all, `REALM_STATE` each): flags (1 up, 2 shut),
/// population, elites slain, elites that collapse it, seconds until it collapses (0: not
/// collapsing), and the gates of its Abyss standing open (a bit each); then (since protocol
/// 140) the dungeon halls whose gate stands shut: a byte count, then a bit per instance slot
/// (bit `k % 8` of byte `k / 8`); then which lairs have their boss alive, a bit per camp of the
/// welcome's list (bit `k % 8` of byte `k / 8`).
pub const S_PORTALS: u8 = 5;
pub const PORTAL_BYTES: usize = 16;
pub const REALM_STATE: usize = 6;
pub const REALM_BYTES: usize = 5 * REALM_STATE;
/// A realm holds this many before the next one opens (`kernel::config::REALM_CAP`).
pub const REALM_CAP: usize = 200;
/// Pets near the player, once a second: `op, count, then per pet: owner id (u16), species,
/// rarity << 4 | level`. Only characters with a pet following them are listed.
pub const S_PETS: u8 = 0x20;
pub const PET_BYTES: usize = 4;
/// The player's own eggs, incubator and pets, sent when they change: see `lw_shared::pet::Book::encode`.
pub const S_PETBOOK: u8 = 0x21;
/// The player's crafting stations, sent when they change: see `lw_shared::workshop::Workshop::encode`.
pub const S_WORKSHOP: u8 = 0x22;
/// The realms as they stand: every realm is an instance, a new island from a new seed each time
/// it opens. Sent after the welcome and whenever a realm is rebuilt: `op, the seed of each
/// realm's island (u64 x REALMS), camp count (u16), then the camps as in the welcome`.
pub const S_REALMS: u8 = 0x23;
pub const REALMS_HEAD: usize = 1 + 8 * 5 + 2;
/// The player's daily missions, battle pass and login calendar, then the world event:
/// `S_JOURNEY`, `lw_shared::journey::Journey::encode`, `EventView::encode`. Sent when either changes.
pub const S_JOURNEY: u8 = 0x24;
/// The player's `/dps` meter at the hideout's training dummies, sent when it changes:
/// `S_DPS`, then `lw_shared::dummy::Meter::encode`.
pub const S_DPS: u8 = 0x25;
/// The player's gathering at an ore vein or fishing spot, sent when it changes: `S_GATHER`,
/// then `lw_shared::gather::View::encode`.
pub const S_GATHER: u8 = 0x26;
/// The account's permanent record (collection log, bosses, dungeons, class mastery), sent
/// when the player asks (`ACT_RECORD`): `lw_shared::legacy::Legacy::encode`.
pub const S_LEGACY: u8 = 0x27;
/// The player's own latest Market fills (protocol 127 bundle), sent after each fill and when
/// they ask (`ACT_MARKET_HISTORY`, on opening the Market): `trade::MarketHistory::encode`.
pub const S_MARKET_HISTORY: u8 = 0x2A;
/// The layout overlay a dungeon instance is laid with, when it is not the content pack's (a
/// live layout an admin saved, or edits made in this opening): `S_LAYOUT, slot u8, seed u32`,
/// then the dungeon's id and each edit (`layout::Edit::to_line`) as lines of text. Sent to
/// everyone in that instance when they arrive and whenever it changes (EDIT-004).
pub const S_LAYOUT: u8 = 0x2B;
pub const LAYOUT_HEAD: usize = 6;

/// `S_LAYOUT`'s bytes.
pub fn encode_layout(slot: u8, seed: u32, dungeon: &str, lines: &[String]) -> Vec<u8> {
    let mut b = vec![S_LAYOUT, slot];
    b.extend_from_slice(&seed.to_le_bytes());
    b.extend_from_slice(dungeon.as_bytes());
    for l in lines {
        b.push(b'\n');
        b.extend_from_slice(l.as_bytes());
    }
    b
}

/// Read `S_LAYOUT`: slot, seed, dungeon id and the edit lines.
pub fn decode_layout(b: &[u8]) -> Option<(u8, u32, String, Vec<String>)> {
    if b.len() < LAYOUT_HEAD || b[0] != S_LAYOUT {
        return None;
    }
    let text = std::str::from_utf8(&b[LAYOUT_HEAD..]).ok()?;
    let mut lines = text.split('\n');
    let id = lines.next()?.to_string();
    Some((b[1], u32::from_le_bytes([b[2], b[3], b[4], b[5]]), id, lines.filter(|l| !l.is_empty()).map(str::to_string).collect()))
}

/// A realm place (prefab) whose cells are not the content pack's (EDIT-009): `S_PLACE, def u8`,
/// then its rows and, since protocol 135, its props and bare areas (`layout::place_lines`) as
/// lines of text. Sent on arrival and whenever an
/// admin changes one; the client lays it again at every site and builds new islands with it.
pub const S_PLACE: u8 = 0x2C;

/// `S_PLACE`'s bytes.
pub fn encode_place(def: u8, rows: &[String]) -> Vec<u8> {
    let mut b = vec![S_PLACE, def];
    b.extend_from_slice(rows.join("\n").as_bytes());
    b
}

/// Read `S_PLACE`: the place's index and its rows.
pub fn decode_place(b: &[u8]) -> Option<(u8, Vec<String>)> {
    if b.len() < 2 || b[0] != S_PLACE {
        return None;
    }
    let text = std::str::from_utf8(&b[2..]).ok()?;
    Some((b[1], text.split('\n').map(str::to_string).collect()))
}

pub const REFUSED_FULL: u8 = 1;
pub const REFUSED_ONLINE: u8 = 2;
pub const REFUSED_BUSY: u8 = 3;
pub const REFUSED_VERSION: u8 = 4;
/// Sent in play, just before the server closes the connection on purpose: an admin removed the
/// player. The client goes back to the login screen and does not reconnect by itself.
pub const REFUSED_KICKED: u8 = 5;
/// As `REFUSED_KICKED`, because the same character was signed in again from another place
/// (or the account went to play on another world). Reconnecting would only take it back.
pub const REFUSED_REPLACED: u8 = 6;

/// Town actions: `C_ACTION, kind, item, quantity (u16)`. The server checks every one.
/// Swap two item slots: `a` and `b` are slot addresses (see `lw_shared::item`).
pub const ACT_MOVE: u8 = 1;
/// Leave for the lobby.
pub const ACT_RECALL: u8 = 2;
/// Step through the portal you are standing at.
pub const ACT_ENTER: u8 = 3;
/// Use the item in pack slot `a`.
pub const ACT_USE: u8 = 4;
/// Retired (the lobby's Smith): the forge is a hideout station now (`ACT_WORKSHOP`).
pub const ACT_FORGE: u8 = 5;
/// The Ascendant, in the lobby: prestige at the highest level, raising stat `a` (`lw_shared::class::STAT_NAMES`).
pub const ACT_PRESTIGE: u8 = 6;
/// Split coins off the coin stack in pack slot `a` into a free pack slot: `b` picks how many
/// (`SPLIT_AMOUNTS`; 0 is half the stack).
pub const ACT_SPLIT: u8 = 7;
/// The Fatekeeper, in the lobby: insure the item at worn/pack address `a` against the
/// next death (`lw_shared::town::insurance_cost`).
pub const ACT_INSURE: u8 = 8;
/// Work the ore vein or fishing spot you stand by (F).
pub const ACT_GATHER: u8 = 9;
/// Ask for the account's permanent record (`S_LEGACY`): the Record window does, when open.
pub const ACT_RECORD: u8 = 10;
/// The Fatekeeper: convert this permadeath character to softcore, for good
/// (`World::switch_mode`). The server checks that the character stands by the Fatekeeper and
/// answers a refusal with a chat notice giving the reason (S47).
pub const ACT_MODE: u8 = 11;
/// Teleport to waystone `a` of the realm you are out in (`lw_kernel::world::Command::Waystone`;
/// it must have been reached there, and the teleport cooldown must be over).
pub const ACT_WAYSTONE: u8 = 12;
/// Ask for your Market history (`S_MARKET_HISTORY`): the Market window does, when it opens.
pub const ACT_MARKET_HISTORY: u8 = 13;
pub const SPLIT_AMOUNTS: [i64; 6] = [0, 1_000, 10_000, 100_000, 1_000_000, 10_000_000];
/// Pets: `a` is what to do (`lw_kernel::world::pets::PET_*`), `b` which egg, pet or rarity.
pub const ACT_PET: u8 = 0x20;
/// The hideout's crafting stations: `ACT_WORKSHOP + op` (`lw_shared::workshop::OP_*`), with
/// that op's two arguments.
pub const ACT_WORKSHOP: u8 = 0x30;
/// Daily missions and the battle pass: `ACT_JOURNEY + op` (`lw_shared::journey::OP_*`), with
/// that op's two arguments.
pub const ACT_JOURNEY: u8 = 0x40;
pub const ACTION_BYTES: usize = 5;

pub const IN_MOVE: u8 = 1;
pub const IN_FIRE: u8 = 2;
pub const IN_POTION: u8 = 4;
pub const IN_ABILITY: u8 = 8;
pub const IN_MANA: u8 = 16;
/// Drink from the third and fourth quick slots: a Tincture of Fury, of Warding.
pub const IN_FURY: u8 = 32;
pub const IN_WARD: u8 = 64;

pub const SELF_DEAD: u8 = 1;
pub const SELF_SAFE: u8 = 2;
// Bit 4 (once "in a fight in the Wilderness") is free since protocol 102: no Wilderness.
/// The top four bits of the flags: whole seconds (rounded up, at most 15) until the next
/// teleport (home or to a friend) is allowed, `TELEPORT_COOLDOWN` after the last. 0: now.
pub const SELF_TP_SHIFT: u8 = 4;
/// Locked in a one-on-one fight with another player.
pub const SELF_PVP: u8 = 8;

/// Entity ids with this bit set are monsters; without it, characters. The wire never says
/// whether a character is a resident or a visitor.
pub const MONSTER_BIT: u16 = 0x8000;
/// Character ids from here up are devices (`lw_shared::device`): what characters have left
/// standing. The id is this plus the device's slot. A world never has this many characters.
pub const DEVICE_BASE: u16 = 0x7C00;

pub const fn is_device(id: u16) -> bool {
    id & MONSTER_BIT == 0 && id >= DEVICE_BASE
}

/// A device's record: health in 31sts (31 for one nothing can hit), which row of the pack's
/// devices it is (7 bits), and whether it is armed (a trap that is ready; anything at work).
pub fn device_bits(hp31: u8, kind: u16, armed: bool) -> u16 {
    (hp31 as u16 & 31) | (kind & 127) << 5 | (armed as u16) << 12 | (kind >> 7 & 3) << 13
}

/// The most device kinds a record can name: nine bits (protocol 89; seven before).
pub const DEVICE_KINDS: usize = 512;
/// The most enemy kinds a record can name: fifteen bits (protocol 89; a byte before).
pub const ENEMY_KINDS: usize = 32_768;
/// The most shot kinds a volley can name: ten bits (protocol 89; a byte before).
pub const SHOT_KINDS: usize = 1024;

pub const VF_HOSTILE: u8 = 1;
pub const VF_PIERCE: u8 = 2;
/// Not bullets: a healing ring that grows by `speed` a tick for `life` ticks.
pub const VF_HEAL: u8 = 4;
/// Bits 3-5: a weapon's range enchantment, in tenths of extra shot life (`stretched_life`).
pub const VF_FAR_SHIFT: u8 = 3;
pub const VF_FAR_MASK: u8 = 7;
/// A pet's attack or ring: drawn from the pet, a ring coloured by `shot` (1 health, 2 mana).
pub const VF_PET: u8 = 0x40;
/// A device's volley or ring: never one of the receiving player's own casts.
pub const VF_DEVICE: u8 = 0x80;

pub const INPUT_BYTES: usize = 9;
pub const ENTITY_BYTES: usize = 9;
pub const VOLLEY_BYTES: usize = 13;
pub const SNAP_HEAD: usize = 57;
/// The head, then the seed of each realm's island (u64 x 5), then the camps.
pub const WELCOME_HEAD: usize = 28;
pub const WELCOME_SEEDS: usize = 8 * 5;
/// After the snapshot head comes one byte, the number of cell segments. Each segment is
/// `cell x, cell y, flags, record count (u16)` followed by its entity records.
pub const SEG_HEAD: usize = 5;
/// The segment lists every entity in its cell: forget any other entity known there.
pub const SEG_KEY: u8 = 1;
/// The crowd cap cut this segment short: do not forget anything on its account.
pub const SEG_PARTIAL: u8 = 2;
pub const CAMP_BYTES: usize = 5;
/// The tier byte of a camp that is a boss lair (other camps carry their danger ring, 1-10).
pub const LAIR_MARK: u8 = 255;

/// One tick of a player's intent. The client sends exactly one per simulation tick, numbered.
/// The server applies each one once, in order, one per tick, and reports the number of the
/// last one it applied (`ack`) beside the position that resulted. The client replays whatever
/// it has sent since through the same movement code, so its own character is never eased or
/// guessed: it is computed.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct InputMsg {
    pub seq: u16,
    pub flags: u8,
    pub mv: u16,
    pub aim: u16,
    /// Distance to the cursor in quarter tiles: where a placed ability lands.
    pub reach: u8,
}

impl InputMsg {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(C_INPUT);
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.push(self.flags);
        out.extend_from_slice(&self.mv.to_le_bytes());
        out.extend_from_slice(&self.aim.to_le_bytes());
        out.push(self.reach);
    }

    pub fn decode(b: &[u8]) -> Option<Self> {
        (b.len() == INPUT_BYTES && b[0] == C_INPUT).then(|| Self {
            seq: u16::from_le_bytes([b[1], b[2]]),
            flags: b[3],
            mv: u16::from_le_bytes([b[4], b[5]]),
            aim: u16::from_le_bytes([b[6], b[7]]),
            reach: b[8],
        })
    }
}

/// A player's own state, sent in full with every snapshot.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct SelfState {
    pub x: i32,
    pub y: i32,
    pub hp: u16,
    pub max_hp: u16,
    pub level: u8,
    pub weapon: u8,
    pub potions: u8,
    pub flags: u8,
    /// The account's gold: the bank's coins and the coins carried (a u32 at byte 23, its high
    /// half at the end of the head).
    pub gold: u64,
    pub xp_pct: u8,
    /// Number of the last input the server applied; `x, y` is where that left the character.
    pub ack: u16,
    pub mp: u16,
    pub max_mp: u16,
    pub class: u8,
    /// ATT, DEF, SPD, DEX, VIT, WIS. (Maximum HP and MP are above.)
    pub stats: [u8; 6],
    /// Inputs waiting on the server: its jitter buffer for this player.
    pub queue: u8,
    /// Status effects on the player, one bit each (`lw_shared::status`).
    pub status: u64,
    /// The form the player is in (`lw_shared::form`: 0 none, else the row plus one).
    pub form: u8,
}

pub fn write_snap_head(out: &mut Vec<u8>, tick: u32, s: &SelfState, entities: u16, volleys: u16) {
    out.push(S_SNAP);
    out.extend_from_slice(&tick.to_le_bytes());
    out.extend_from_slice(&s.ack.to_le_bytes());
    out.extend_from_slice(&s.x.to_le_bytes());
    out.extend_from_slice(&s.y.to_le_bytes());
    out.extend_from_slice(&s.hp.to_le_bytes());
    out.extend_from_slice(&s.max_hp.to_le_bytes());
    out.extend_from_slice(&[s.level, s.weapon, s.potions, s.flags]);
    out.extend_from_slice(&(s.gold as u32).to_le_bytes());
    out.push(s.xp_pct);
    out.extend_from_slice(&entities.to_le_bytes());
    out.extend_from_slice(&volleys.to_le_bytes());
    out.extend_from_slice(&s.mp.to_le_bytes());
    out.extend_from_slice(&s.max_mp.to_le_bytes());
    out.push(s.class);
    out.extend_from_slice(&s.stats);
    out.push(s.queue);
    out.extend_from_slice(&(s.status as u32).to_le_bytes());
    out.extend_from_slice(&((s.gold >> 32) as u32).to_le_bytes());
    out.extend_from_slice(&((s.status >> 32) as u32).to_le_bytes());
    out.push(s.form);
}

/// Returns (tick, own state, entity count, volley count).
pub fn read_snap_head(b: &[u8]) -> Option<(u32, SelfState, usize, usize)> {
    if b.len() < SNAP_HEAD || b[0] != S_SNAP {
        return None;
    }
    let u16at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
    let i32at = |i: usize| i32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
    let s = SelfState {
        ack: u16at(5),
        x: i32at(7),
        y: i32at(11),
        hp: u16at(15),
        max_hp: u16at(17),
        level: b[19],
        weapon: b[20],
        potions: b[21],
        flags: b[22],
        gold: i32at(23) as u32 as u64 | (i32at(48) as u32 as u64) << 32,
        xp_pct: b[27],
        mp: u16at(32),
        max_mp: u16at(34),
        class: b[36],
        stats: [b[37], b[38], b[39], b[40], b[41], b[42]],
        queue: b[43],
        status: i32at(44) as u32 as u64 | (i32at(52) as u32 as u64) << 32,
        form: b[56],
    };
    Some((i32at(1) as u32, s, u16at(28) as usize, u16at(30) as usize))
}

/// Walk a snapshot's entity records, across all of its cell segments.
pub fn for_each_entity(snap: &[u8], mut f: impl FnMut(EntityRec)) -> usize {
    let Some(&segs) = snap.get(SNAP_HEAD) else { return SNAP_HEAD };
    let mut at = SNAP_HEAD + 1;
    for _ in 0..segs {
        if snap.len() < at + SEG_HEAD {
            break;
        }
        let n = u16::from_le_bytes([snap[at + 3], snap[at + 4]]) as usize;
        at += SEG_HEAD;
        for rec in snap[at..].chunks_exact(ENTITY_BYTES).take(n) {
            f(read_entity(rec));
        }
        at += n * ENTITY_BYTES;
    }
    at.min(snap.len())
}

/// One entity in view, 8 bytes: id, position in 1/16 tile, and 16 bits of state.
///
/// The low bits are health, rounded up; 0 means the entity is gone: remove it. A monster's
/// is 5 bits (31sts), a character's 4 (15ths).
/// A character then has class (4 bits: sixteen ids), a wrapping count of its attacks (2 bits: a client
/// draws one volley each time it changes), and its aim in 64ths of a turn (6 bits).
/// A monster has tier (3 bits), has-a-target, stunned, and facing in 16ths of a turn (4 bits).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EntityRec {
    pub id: u16,
    pub x: u16,
    pub y: u16,
    pub bits: u16,
    /// A monster's kind (which row of the pack's enemies: all 256 values); 0 for anything else.
    pub ext: u8,
}

/// The state bits of a record with zero health that says the entity went away alive (stepped
/// through a portal, into the hideout, recalled out of sight, logged out) rather than died.
/// A plain zero-health record (bits 0 above the health) is a death: clients drop a corpse.
pub const GONE_AWAY: u16 = 1 << 15;

/// A monster's encounter state: behind a shield, untouchable (a survival phase, or guarded
/// by its adds), enraged, staggered (its shield was broken in time).
pub const MS_SHIELDED: u8 = 1;
pub const MS_UNTOUCHABLE: u8 = 2;
pub const MS_ENRAGED: u8 = 3;
pub const MS_STAGGERED: u8 = 4;

pub fn char_bits(hp31: u8, class: u8, shots: u8, aim: u16) -> u16 {
    // Health in 15ths, rounded up (a monster's is in 31sts), class in five bits (protocol 51:
    // thirty-two class ids), the volley counter in two, and the aim's top five bits.
    ((hp31 as u16 & 31) * 15).div_ceil(31) | (class as u16 & 31) << 4 | (shots as u16 & 3) << 9 | (aim >> 11) << 11
}

/// A monster's record: health (5 bits), seven bits kept free (they held the kind until
/// protocol 72; the kind is the record's ninth byte now, `EntityRec::ext`), whether it has a target,
/// and three bits that are where it faces while it has one (eight ways: every enemy rig has
/// eight facings). Without a target nothing faces anything, and the three bits say whether
/// it is stunned (all set). A stunned monster with a target is sent as stunned.
/// Protocol 60: the other values of those three bits without a target are an encounter
/// state (`MS_*`), sent in place of the facing while it lasts.
/// Protocol 89: the seven free bits carry the kind's high bits (`kind >> 8`), the ninth
/// byte its low eight: 32,768 kinds in the same nine bytes.
pub fn monster_bits(hp31: u8, target: bool, stunned: bool, facing: u16, state: u8, kind: u16) -> u16 {
    let (target, face) = if (1..=4).contains(&state) { (false, state as u16) } else if stunned { (false, 7) } else if target { (true, facing >> 13) } else { (false, 0) };
    (hp31 as u16 & 31) | (kind >> 8 & 127) << 5 | (target as u16) << 12 | face << 13
}

impl EntityRec {
    pub fn is_monster(&self) -> bool {
        self.id & MONSTER_BIT != 0
    }
    /// Health in 31sts. A character's is sent in 15ths (`char_bits`) and widened here.
    pub fn hp31(&self) -> u8 {
        if self.is_monster() || self.is_device() { (self.bits & 31) as u8 } else { ((self.bits & 15) * 31 / 15) as u8 }
    }
    pub fn is_device(&self) -> bool {
        is_device(self.id)
    }
    /// A device that is armed (see `device_bits`).
    pub fn armed(&self) -> bool {
        self.bits & 1 << 12 != 0
    }
    /// A zero-health record for something that left alive (see `GONE_AWAY`), not a death.
    pub fn gone_away(&self) -> bool {
        self.hp31() == 0 && self.bits & GONE_AWAY != 0
    }
    pub fn class(&self) -> u8 {
        (self.bits >> 4 & 31) as u8
    }
    pub fn shots(&self) -> u8 {
        (self.bits >> 9 & 3) as u8
    }
    pub fn aim(&self) -> u16 {
        (self.bits >> 11) << 11
    }
    /// Which monster definition it is.
    pub fn kind(&self) -> u16 {
        if self.is_monster() { self.ext as u16 | (self.bits >> 5 & 127) << 8 } else { (self.bits >> 5 & 127) | (self.bits >> 13 & 3) << 7 }
    }
    pub fn has_target(&self) -> bool {
        self.bits & 1 << 12 != 0
    }
    pub fn stunned(&self) -> bool {
        !self.has_target() && (self.bits >> 13 == 7 || self.bits >> 13 == MS_STAGGERED as u16)
    }
    /// A monster's encounter state (`MS_*`), or 0.
    pub fn state(&self) -> u8 {
        let face = (self.bits >> 13) as u8;
        if self.is_monster() && !self.has_target() && (1..=4).contains(&face) { face } else { 0 }
    }
    /// Where it faces while it has a target (see `monster_bits`).
    pub fn facing(&self) -> u16 {
        (self.bits >> 13) << 13
    }
}

/// Append one entity record.
pub fn write_entity(out: &mut Vec<u8>, id: u16, x: u16, y: u16, bits: u16, ext: u8) {
    out.extend_from_slice(&id.to_le_bytes());
    out.extend_from_slice(&x.to_le_bytes());
    out.extend_from_slice(&y.to_le_bytes());
    out.extend_from_slice(&bits.to_le_bytes());
    out.push(ext);
}

pub fn read_entity(b: &[u8]) -> EntityRec {
    EntityRec {
        id: u16::from_le_bytes([b[0], b[1]]),
        x: u16::from_le_bytes([b[2], b[3]]),
        y: u16::from_le_bytes([b[4], b[5]]),
        bits: u16::from_le_bytes([b[6], b[7]]),
        ext: b[8],
    }
}

/// One volley event. The receiver computes every bullet from it:
/// bullet i at age t is `origin + dir(base + (2i - (count-1)) * spread / 2) * speed * t`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VolleyMsg {
    pub x: u16,
    pub y: u16,
    /// Ticks since the volley started, as of the snapshot's tick.
    pub age: u8,
    pub count: u8,
    pub base: u16,
    pub spread: u16,
    /// Which shot type: speed, life, size, path and look all come from the shared table.
    /// Ten bits on the wire (protocol 89): the shot byte and the top two bits of `who`'s.
    pub shot: u16,
    pub flags: u8,
    /// Who fired it, for colour: 0 a monster, otherwise class + 1 (six bits on the wire).
    pub who: u8,
}

impl VolleyMsg {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.push(self.age);
        out.push(self.count);
        out.extend_from_slice(&self.base.to_le_bytes());
        out.extend_from_slice(&self.spread.to_le_bytes());
        out.extend_from_slice(&[self.shot as u8, self.flags, self.who & 63 | ((self.shot >> 8 & 3) as u8) << 6]);
    }

    pub fn decode(b: &[u8]) -> Self {
        let u = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        Self { x: u(0), y: u(2), age: b[4], count: b[5], base: u(6), spread: u(8), shot: b[10] as u16 | (b[12] as u16 >> 6) << 8, flags: b[11], who: b[12] & 63 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The byte budget. A change here is a protocol change: bump `PROTOCOL` with it.
    #[test]
    fn message_sizes_are_pinned() {
        let mut b = Vec::new();
        InputMsg { seq: 7, flags: IN_MOVE | IN_FIRE, mv: 100, aim: 200, reach: 9 }.encode(&mut b);
        assert_eq!(b.len(), INPUT_BYTES);
        assert_eq!(InputMsg::decode(&b).unwrap().aim, 200);
        // A town action is op, kind, item and a 16-bit quantity. The town message is its
        // op, four inventory counts, the upgrade cost, and bid, ask and last for four items.
        assert_eq!(ACTION_BYTES, 1 + 1 + 1 + 2);
        // An action is op, kind and two operands. A volley names its shot type instead of
        // describing it. A loot bag is a position and eight items; a portal a position, a
        // dungeon and its seconds left.
        assert_eq!(ACTION_BYTES, 5);
        assert_eq!((BAG_BYTES, PORTAL_BYTES), (4 + 4 + 8 * 8, 4 + 4 + 1 + 1 + 1 + 1 + 4));
        assert_eq!(INV_HEAD, 199);

        b.clear();
        write_entity(&mut b, 1, 2, 3, char_bits(31, 21, 2, 0xF800), 0);
        assert_eq!(b.len(), ENTITY_BYTES);
        let e = read_entity(&b);
        assert_eq!((e.hp31(), e.class(), e.shots(), e.aim()), (31, 21, 2, 0xF800));
        let m = EntityRec { id: MONSTER_BIT, x: 0, y: 0, bits: monster_bits(7, true, false, 0xE000, 0, 249 + 256 * 77), ext: 249 };
        assert_eq!((m.hp31(), m.kind(), m.has_target(), m.stunned(), m.facing()), (7, 249 + 256 * 77, true, false, 0xE000));
        let m = EntityRec { id: MONSTER_BIT, x: 0, y: 0, bits: monster_bits(31, true, true, 0x2000, 0, 3), ext: 3 };
        assert_eq!((m.hp31(), m.kind(), m.has_target(), m.stunned()), (31, 3, false, true));
        let m = EntityRec { id: MONSTER_BIT, x: 0, y: 0, bits: monster_bits(31, false, false, 0xE000, 0, 3), ext: 3 };
        assert!(!m.stunned() && !m.has_target());

        b.clear();
        let v = VolleyMsg { x: 1, y: 2, age: 0, count: 5, base: 3, spread: 4, shot: 11, flags: VF_HOSTILE, who: 0 };
        v.encode(&mut b);
        assert_eq!(b.len(), VOLLEY_BYTES);
        assert_eq!(VolleyMsg::decode(&b), v);
        // Protocol 89: a shot past 255 and the highest class still fit the same thirteen bytes.
        b.clear();
        let v = VolleyMsg { x: 1, y: 2, age: 0, count: 5, base: 3, spread: 4, shot: 1023, flags: VF_PIERCE, who: 33 };
        v.encode(&mut b);
        assert_eq!((b.len(), VolleyMsg::decode(&b)), (VOLLEY_BYTES, v));
        // And a device kind past 127 its two bytes of state.
        let d = EntityRec { id: DEVICE_BASE, x: 0, y: 0, bits: device_bits(31, 300, true), ext: 200 };
        assert_eq!((d.kind(), d.hp31(), d.armed(), d.gone_away()), (300, 31, true, false));
        let d = EntityRec { id: DEVICE_BASE, x: 0, y: 0, bits: device_bits(0, 511, false), ext: 0 };
        assert_eq!((d.kind(), d.gone_away()), (511, false));

        b.clear();
        let me = SelfState { form: 3, status: 0x21_0008_0401, x: -5, y: 9, hp: 80, max_hp: 100, level: 3, weapon: 1, potions: 4, flags: SELF_SAFE, gold: 6_000_001_234, xp_pct: 50, ack: 77, mp: 40, max_mp: 120, class: 2, stats: [1, 2, 3, 4, 5, 6], queue: 1 };
        write_snap_head(&mut b, 4242, &me, 12, 3);
        assert_eq!(b.len(), SNAP_HEAD);
        assert_eq!(read_snap_head(&b), Some((4242, me, 12, 3)));
    }
    #[test]
    fn positions_wrap_and_read_back_nearest_the_viewer() {
        // Protocol 98: any map size, as long as what is sent is near the viewer.
        let t = |tiles: i32| tiles * 4096;
        for (me, it) in [(t(10), t(12) + 300), (t(5_000), t(5_010)), (t(4_100), t(4_090)), (t(70_000), t(69_990) + 17), (t(2), 0)] {
            assert_eq!(near16(wire16(it), me), it >> 8, "{me} {it}");
        }
        // Inside 4,096 tiles the bytes are what they always were.
        assert_eq!(wire16(t(3_000) + 2_048), (t(3_000) + 2_048 >> 8) as u16);
    }

}
