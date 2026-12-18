//! Replication frames.
//!
//! After every tick the kernel thread builds one `TickFrame`: every entity encoded once, sorted
//! by area-of-interest cell, plus the volley events of the last few ticks. Network workers then
//! assemble each client's snapshot by copying from the cells around that client. An entity's
//! bytes are never built per viewer, so cost per client does not grow with the size of the world.
//!
//! Only what changed is sent. Inside each cell the entities that changed most recently come
//! first. A client normally receives just that part (a delta). Once a second per cell, and
//! whenever the client crosses into a new cell, it receives the whole cell (a keyframe) and
//! forgets anything it knew there that the keyframe does not list. A monster standing idle
//! therefore costs 8 bytes a second per viewer instead of 120.
//!
//! Distance sets the rate. The 3 x 3 cells round a client (24 tiles across: what can hurt it)
//! update at 15 Hz. The ring outside that, to 40 tiles across, updates at 7.5 Hz.

use lw_kernel::class::*;
use lw_kernel::config::*;
use lw_kernel::fx::*;
use lw_kernel::world::{Kind, Volley, World, V_HEAL, V_PIERCE};
use lw_protocol::*;
use std::sync::Arc;

/// Area-of-interest cells are 8 tiles across. A client is sent the 5 x 5 around it.
pub const AOI_SHIFT: u32 = FX_SHIFT + 3;
pub const CELL_TILES: i32 = 8;
/// Dungeon instances rely on this: nobody is sent anything farther away than the rock
/// between one instance and the next.
const _: () = assert!(3 * CELL_TILES - 1 <= lw_kernel::dungeon::VIEW_REACH);
/// Crowd control: at most this many entity records in one snapshot, nearest ring first.
/// 320 records of 8 bytes at 15 Hz is 38 KB a second: the most a client is ever sent, in the
/// thickest crowd. What the cap cuts is rotated, so everything in view still updates.
pub const VIEW_CAP: usize = 320;
/// How many ticks of volley events a frame carries, so a client that misses a tick loses none.
pub const VOLLEY_TICKS: usize = 4;
/// A cell is sent whole every this many snapshots (one second at 15 Hz), staggered by cell.
const KEYFRAME_EVERY: u64 = 15;

/// Marks a tracked entity as gone, so its removal is announced once and then forgotten.
const GONE: u64 = 1 << 63;

pub struct TickFrame {
    pub tick: u32,
    side: i32,
    /// The cells that hold anything, in order (stage D2, 2026-12-14: a realm of twenty rings
    /// has about 780,000 cells, nearly all empty, and dense per-cell tables cost 16 ms a tick).
    /// Per occupied cell `k`: where its records start, where those changed in the last 2 ticks
    /// end (`near`), and where those changed in the last 4 ticks end (`far`); `start[k + 1]` is
    /// its end. The rest did not change.
    cells: Vec<u32>,
    start: Vec<u32>,
    near: Vec<u32>,
    far: Vec<u32>,
    ents: Vec<u8>,
    /// The same for volleys: occupied cells in order and where each one's records start.
    vol_cells: Vec<u32>,
    vol_start: Vec<u32>,
    vols: Vec<u8>,
    /// Protocol 122: monsters and characters others can see statuses on, by cell (sorted):
    /// (cell, entity id, `lw_shared::status::SHOWN` bits).
    marks: Vec<(u32, u16, u32)>,
    pub selfs: Vec<SelfState>,
    /// Each online visitor's inventory message, ready to send: (revision, start, length) by
    /// character, into `inv_bytes`.
    inv_at: Vec<(u32, u32, u32)>,
    inv_bytes: Vec<u8>,
    /// Every portal standing this tick: position and its wire record.
    /// Where each portal stands, whether everyone hears of it wherever they are (the
    /// legendary dungeon's: players are moved into it with no portal in sight), and its record.
    portals: Vec<(V2, bool, [u8; PORTAL_BYTES])>,
    /// The realm's state, sent after the portals.
    realm: [u8; lw_protocol::REALM_BYTES],
    /// Living lair bosses, a bit per camp (`World::lair_alive`), sent after the realm's state.
    lairs: Vec<u8>,
    /// The shut hall gates (`World::hall_bits`).
    halls: Vec<u8>,
    /// Pet books to send, and the pets following characters.
    pub pets: crate::petframe::PetFrame,
    /// The realms' seeds and camps (`S_REALMS`) and the map revision they are at: sent to a
    /// playing client whenever it has not had this revision.
    pub map: Arc<(u32, Vec<u8>)>,
    /// The live tuning and content edits (`S_LIVE`) and their revision: sent to a playing
    /// client on joining and whenever it changes (set by the kernel thread, `dev.rs`).
    pub live: Arc<(u32, Vec<u8>)>,
    /// Each visitor's trade state while they are somewhere safe: (revision, message).
    trades: Vec<Option<(u32, Arc<Vec<u8>>)>>,
}

/// One entity for this tick's frame: (cell, age class, id, packed record).
/// Age class 0 changed within 2 ticks, 1 within 4, 2 is unchanged.
type Row = (u32, u8, u16, u64);

/// What each entity looked like on the wire last tick, so the next frame knows what changed.
#[derive(Default)]
pub struct Tracker {
    /// The last trade message built for each character, and the revision it was built at.
    trades: Vec<Option<(u32, Arc<Vec<u8>>)>>,
    /// The market board's revision, sampled once a second: residents trade all the time, and
    /// the board and price quotes need not be fresher than that.
    board_seen: u32,
    chars: Vec<(u64, u32)>,
    monsters: Vec<(u64, u32)>,
    devices: Vec<(u64, u32)>,
    rows: Vec<Row>,
    /// Per map cell, its index among this tick's occupied cells while a frame is built
    /// (`u32::MAX` otherwise): kept between ticks so only touched cells are reset.
    slot: Vec<u32>,
    /// The last `S_REALMS` built, and the world's map revision it was built at.
    map: Option<Arc<(u32, Vec<u8>)>>,
    /// Per map cell: within reach of a visitor this tick (`assemble` reads nothing else), and
    /// the cells marked, to unmark next tick. Rows elsewhere are tracked but not written.
    seen: Vec<bool>,
    seen_list: Vec<u32>,
    /// Write every row and work out every record (the reference the tests compare against).
    pub everything: bool,
    /// Per monster: the kernel's nap count (`Dormancy::nap`) when its record was last worked
    /// out while dormant. Same nap, same record: a dormant monster cannot change.
    naps: Vec<u32>,
    /// `World::lair_alive` as of the last tick the portals message went out.
    lairs: Option<Vec<u8>>,
}

/// Does the portals message (portals near, realm state, halls, lairs) go out on this tick?
/// Once a second.
#[inline]
pub fn portals_due(tick: u32) -> bool {
    (tick / 2) % 15 == 0
}

#[inline]
fn cell_of(side: i32, x: Fx, y: Fx) -> usize {
    let cx = (x >> AOI_SHIFT).clamp(0, side - 1);
    let cy = (y >> AOI_SHIFT).clamp(0, side - 1);
    (cy * side + cx) as usize
}

/// Sort cell numbers (all under 2^22) in two passes of 11 bits: an occupied realm has tens of
/// thousands of them a tick, and a comparison sort of those was a third of the frame's time.
fn radix_sort(v: &mut Vec<u32>) {
    let mut tmp = vec![0u32; v.len()];
    for shift in [0u32, 11] {
        let mut count = [0u32; 2049];
        for &x in v.iter() {
            count[((x >> shift) & 2047) as usize + 1] += 1;
        }
        for i in 1..2049 {
            count[i] += count[i - 1];
        }
        for &x in v.iter() {
            let d = ((x >> shift) & 2047) as usize;
            tmp[count[d] as usize] = x;
            count[d] += 1;
        }
        std::mem::swap(v, &mut tmp);
    }
}

#[inline]
fn wire(v: Fx) -> u16 {
    wire16(v)
}

/// An entity's record as one number: x, y in 1/16 tile, then its 16 state bits; byte 6 is
/// the ninth wire byte. Bits 56-61 keep what the 16-bit wire position drops (three high bits
/// each of x and y), so the record is filed in the cell it is really in: on a full-sized world
/// the eastern realms and the dungeon strip lie past tile 4,096, where the wire position wraps
/// (live bug 2026-12-15: enemies in dungeons were filed far from the player and never sent).
/// The wire carries only the low 16 bits; clients read them nearest their own position.
#[inline]
fn pack(pos: V2, bits: u16) -> u64 {
    debug_assert!(pos.x >> (24 + HIGH_BITS) == 0 && pos.y >> (24 + HIGH_BITS) == 0, "a position past what a record files");
    let high = |v: Fx| ((v >> 24) as u64) & HIGH_MASK;
    wire(pos.x) as u64 | (wire(pos.y) as u64) << 16 | (bits as u64) << 32 | high(pos.x) << 56 | high(pos.y) << (56 + HIGH_BITS)
}

/// How many bits above the wire position a record keeps, per axis: maps up to 32,768 tiles.
const HIGH_BITS: u32 = 3;
const HIGH_MASK: u64 = (1 << HIGH_BITS) - 1;
/// A record's position bits: the wire's x and y, and the high bits kept beside them.
const POS_BITS: u64 = 0xFFFF_FFFF | ((1 << (2 * HIGH_BITS)) - 1) << 56;

/// Health in 31sts, rounded up, so only the dead read as zero.
#[inline]
fn hp31(hp: i32, max: i32) -> u8 {
    ((hp.max(0) * 31 + max - 1) / max.max(1)).clamp(1, 31) as u8
}

#[inline]
fn cell_of_packed(side: i32, rec: u64) -> u32 {
    let x = (rec & 0xFFFF) as Fx | ((rec >> 56 & HIGH_MASK) as Fx) << 16;
    let y = (rec >> 16 & 0xFFFF) as Fx | ((rec >> (56 + HIGH_BITS) & HIGH_MASK) as Fx) << 16;
    cell_of(side, x << 8, y << 8) as u32
}

/// Track one entity for this tick. Emits a row if it is present, or if it just went away:
/// a record with zero health, which tells clients to remove it. `away`: it left alive (a
/// portal, the hideout, logging out), so the record carries `GONE_AWAY` and nobody sees a
/// corpse; otherwise it died.
fn note(slot: &mut (u64, u32), rows: &mut Vec<Row>, side: i32, tick: u32, id: u16, now: Option<u64>, away: bool) {
    match now {
        Some(rec) => {
            if slot.0 != rec {
                *slot = (rec, tick);
            }
            let class = match tick.wrapping_sub(slot.1) {
                0..=1 => 0,
                2..=3 => 1,
                _ => 2,
            };
            rows.push((cell_of_packed(side, rec), class, id, rec));
        }
        None => {
            if slot.0 != 0 && slot.0 & GONE == 0 {
                // Keep the last position, zero the health, and remember when it left.
                let bits = if away { (GONE_AWAY as u64) << 32 } else { 0 };
                *slot = ((slot.0 & POS_BITS) | bits | GONE, tick);
            }
            if slot.0 & GONE != 0 && tick.wrapping_sub(slot.1) <= 3 {
                let rec = slot.0 & !GONE;
                rows.push((cell_of_packed(side, rec), (tick.wrapping_sub(slot.1) > 1) as u8, id, rec));
            }
        }
    }
}

impl Tracker {
    pub fn build(&mut self, world: &World, acks: &[(u16, u8)], recent: &[Vec<Volley>; VOLLEY_TICKS]) -> TickFrame {
        let side = (world.side >> AOI_SHIFT) + 1;
        let cells = (side * side) as usize;
        let tick = world.tick;
        self.chars.resize(world.chars.len(), (0, 0));
        self.monsters.resize(world.monsters.len(), (0, 0));
        self.rows.clear();
        // The cells some visitor can be sent (the 5 x 5 round each, as `assemble` reads them).
        if self.seen.len() != cells {
            self.seen = vec![false; cells];
            self.seen_list.clear();
        }
        for &k in &self.seen_list {
            self.seen[k as usize] = false;
        }
        self.seen_list.clear();
        for c in world.chars.iter().filter(|c| c.kind == Kind::Visitor) {
            let cx = (c.pos.x >> AOI_SHIFT).clamp(0, side - 1);
            let cy = (c.pos.y >> AOI_SHIFT).clamp(0, side - 1);
            for y in (cy - 2).max(0)..=(cy + 2).min(side - 1) {
                for x in (cx - 2).max(0)..=(cx + 2).min(side - 1) {
                    let k = (y * side + x) as usize;
                    if !self.seen[k] {
                        self.seen[k] = true;
                        self.seen_list.push(k as u32);
                    }
                }
            }
        }

        let mut marks: Vec<(u32, u16, u32)> = Vec::new();
        for (c, slot) in world.chars.iter().zip(self.chars.iter_mut()) {
            // Nobody in the hideout is sent to anybody: every player has it to themselves.
            let now = (c.online && c.alive() && !world.terrain.in_hideout(c.pos)).then(|| {
                pack(c.pos, char_bits(hp31(c.hp, c.max_hp()), c.class, c.shot_count, c.input.aim))
            });
            if let Some(rec) = now {
                let bits = lw_kernel::status::shown_bits(c.smask());
                if bits != 0 {
                    marks.push((cell_of_packed(side, rec), c.id as u16, bits));
                }
            }
            note(slot, &mut self.rows, side, tick, c.id as u16, now, c.alive());
        }
        let tags = world.monster_tags();
        self.naps.resize(world.monsters.len(), u32::MAX);
        for (i, (m, slot)) in world.monsters.iter().zip(self.monsters.iter_mut()).enumerate() {
            // A dormant monster whose record was worked out since it last fell dormant: the
            // same record (nothing about it can change while it sleeps). Out of everyone's
            // reach that is nearly every monster in a big world.
            // Asleep (a realm not open, a spent slot: most monsters in a big world) and already
            // written off as gone, or never seen: `note` would do nothing, so the monster itself
            // is not read (PERF-001: reading each one was most of an idle world's frame build).
            if !self.everything && world.dorm.parked(i) && (slot.0 == 0 || slot.0 & GONE != 0 && tick.wrapping_sub(slot.1) > 3) {
                self.naps[i] = u32::MAX;
                continue;
            }
            let nap = world.dorm.nap(i);
            if !self.everything && nap.is_some_and(|n| n == self.naps[i]) && slot.0 != 0 && slot.0 & GONE == 0 {
                let class = match tick.wrapping_sub(slot.1) {
                    0..=1 => 0,
                    2..=3 => 1,
                    _ => 2,
                };
                let cell = cell_of_packed(side, slot.0);
                if self.seen[cell as usize] {
                    self.rows.push((cell, class, MONSTER_BIT | tags.tag(i), slot.0));
                }
                continue;
            }
            self.naps[i] = nap.unwrap_or(u32::MAX);
            let now = (m.respawn_at == 0).then(|| {
                let target = world.chars.get(m.target as usize);
                let facing = target.map_or(0, |t| m.pos.angle_to(t.pos));
                pack(m.pos, monster_bits(hp31(m.hp, m.max_hp(&world.content)), target.is_some(), tick < m.stun_until || lw_kernel::status::frozen(lw_kernel::status::mask(&m.status)), facing, m.state(&world.content, tick), m.kind)) | (m.kind as u64 & 255) << 48
            });
            if let Some(rec) = now {
                let bits = lw_kernel::status::mark_with_hex(lw_kernel::status::shown_bits(lw_kernel::status::mask(&m.status)), m.hex(tick));
                if bits != 0 {
                    marks.push((cell_of_packed(side, rec), MONSTER_BIT | tags.tag(i), bits));
                }
            }
            note(slot, &mut self.rows, side, tick, MONSTER_BIT | tags.tag(i), now, false);
        }

        // Devices: slots come and go, so a slot is tracked for as long as it was ever used.
        if self.devices.len() < world.devices.len() {
            self.devices.resize(world.devices.len(), (0, 0));
        }
        for (i, slot) in self.devices.iter_mut().enumerate() {
            let now = world.devices.get(i).filter(|d| d.live && !world.terrain.in_hideout(d.pos)).map(|d| {
                let def = world.content.device(d.kind);
                // A telegraph's "health" is how far it has filled (1-31), and every device's
                // ninth byte is the way it points.
                let hp = if def.mark.is_some() {
                    (1 + tick.wrapping_sub(d.born) * 30 / def.life.max(1) as u32).min(31) as u8
                } else if def.hp == 0 {
                    31
                } else {
                    hp31(d.hp, def.hp as i32)
                };
                pack(d.pos, device_bits(hp, d.kind, d.armed(def, tick))) | ((d.heading >> 8) as u64) << 48
            });
            note(slot, &mut self.rows, side, tick, DEVICE_BASE + i as u16, now, true);
        }

        // Rows nobody can be sent are dropped: every entity was still tracked above, so a row
        // reads the same whichever tick a visitor first comes near it.
        if !self.everything {
            let seen = &self.seen;
            self.rows.retain(|r| seen[r.0 as usize]);
            marks.retain(|r| seen[r.0 as usize]);
        }
        marks.sort_unstable_by_key(|m| m.0);

        // Counting sort by occupied cell, most recently changed first within each cell.
        if self.slot.len() != cells {
            self.slot = vec![u32::MAX; cells];
        }
        let occupied = |slot: &mut Vec<u32>, cells_of: &mut dyn Iterator<Item = u32>| {
            let mut list = Vec::new();
            for c in cells_of {
                if slot[c as usize] == u32::MAX {
                    slot[c as usize] = 0;
                    list.push(c);
                }
            }
            radix_sort(&mut list);
            for (k, &c) in list.iter().enumerate() {
                slot[c as usize] = k as u32;
            }
            list
        };
        let ent_cells = occupied(&mut self.slot, &mut self.rows.iter().map(|r| r.0));
        let n = ent_cells.len();
        let mut start = vec![0u32; n + 1];
        let mut class_count = vec![[0u32; 2]; n];
        for &(cell, class, ..) in &self.rows {
            let k = self.slot[cell as usize] as usize;
            start[k + 1] += 1;
            if class < 2 {
                class_count[k][class as usize] += 1;
            }
        }
        for i in 1..=n {
            start[i] += start[i - 1];
        }
        let near: Vec<u32> = (0..n).map(|k| start[k] + class_count[k][0]).collect();
        let far: Vec<u32> = (0..n).map(|k| near[k] + class_count[k][1]).collect();
        let mut cursors = [start[..n].to_vec(), near.clone(), far.clone()];
        let mut ents = vec![0u8; self.rows.len() * ENTITY_BYTES];
        let mut rec = Vec::with_capacity(VOLLEY_BYTES);
        for &(cell, class, id, r) in &self.rows {
            let cursor = &mut cursors[class as usize][self.slot[cell as usize] as usize];
            rec.clear();
            write_entity(&mut rec, id, r as u16, (r >> 16) as u16, (r >> 32) as u16, (r >> 48) as u8);
            let at = *cursor as usize * ENTITY_BYTES;
            ents[at..at + ENTITY_BYTES].copy_from_slice(&rec);
            *cursor += 1;
        }
        for &c in &ent_cells {
            self.slot[c as usize] = u32::MAX;
        }

        // Volley events from the last few ticks, sorted the same way.
        let shown = |v: &&Volley| !world.terrain.in_hideout(v.origin);
        let vol_cells = occupied(&mut self.slot, &mut recent.iter().flatten().filter(shown).map(|v| cell_of(side, v.origin.x, v.origin.y) as u32));
        let mut vol_start = vec![0u32; vol_cells.len() + 1];
        for v in recent.iter().flatten().filter(shown) {
            vol_start[self.slot[cell_of(side, v.origin.x, v.origin.y)] as usize + 1] += 1;
        }
        for i in 1..=vol_cells.len() {
            vol_start[i] += vol_start[i - 1];
        }
        let mut cursor: Vec<u32> = vol_start[..vol_cells.len()].to_vec();
        let mut vols = vec![0u8; vol_start[vol_cells.len()] as usize * VOLLEY_BYTES];
        for v in recent.iter().flatten().filter(shown) {
            rec.clear();
            VolleyMsg {
                x: wire(v.origin.x),
                y: wire(v.origin.y),
                age: tick.wrapping_sub(v.start) as u8,
                count: v.count,
                base: v.base,
                spread: v.spread,
                shot: v.shot,
                flags: v.hostile as u8 * VF_HOSTILE
                    | (v.flags & V_PIERCE != 0) as u8 * VF_PIERCE
                    | (v.flags & V_HEAL != 0) as u8 * VF_HEAL
                    | (v.far & VF_FAR_MASK) << VF_FAR_SHIFT
                    | (v.flags & lw_kernel::world::pets::V_PET != 0) as u8 * VF_PET
                    | (v.flags & lw_kernel::world::devices::V_DEVICE != 0) as u8 * VF_DEVICE,
                who: if v.hostile { 0 } else { world.chars.get(v.owner as usize).map_or(0, |c| c.class + 1) },
            }
            .encode(&mut rec);
            let k = self.slot[cell_of(side, v.origin.x, v.origin.y)] as usize;
            let at = cursor[k] as usize * VOLLEY_BYTES;
            vols[at..at + VOLLEY_BYTES].copy_from_slice(&rec);
            cursor[k] += 1;
        }
        for &c in &vol_cells {
            self.slot[c as usize] = u32::MAX;
        }

        let selfs = world
            .chars
            .iter()
            .map(|c| SelfState {
                x: c.pos.x,
                y: c.pos.y,
                hp: c.hp.max(0) as u16,
                max_hp: c.max_hp() as u16,
                level: c.level as u8,
                weapon: c.weapon,
                potions: c.inv[POTION].min(255) as u8,
                flags: (if c.alive() { 0 } else { SELF_DEAD })
                    | (if world.in_town(c.pos) { SELF_SAFE } else { 0 })
                    | (if world.tick < c.foe_until { SELF_PVP } else { 0 })
                    | ((c.tp_ready.saturating_sub(world.tick).div_ceil(TICK_HZ)).min(15) as u8) << SELF_TP_SHIFT,
                // The account's gold: the playing character holds all of it (`World::move_purse`).
                gold: c.purse().max(0) as u64,
                xp_pct: if c.level >= MAX_LEVEL { 100 } else { (c.xp * 100 / xp_need(c.level)).min(100) as u8 },
                ack: acks.get(c.id as usize).map_or(0, |a| a.0),
                queue: acks.get(c.id as usize).map_or(0, |a| a.1),
                mp: c.mp.max(0) as u16,
                max_mp: c.max_mp() as u16,
                class: c.class,
                stats: [ATT, DEF, SPD, DEX, VIT, WIS].map(|i| c.stats[i].min(255) as u8),
                status: c.smask(),
                form: c.form,
            })
            .collect();

        // Inventories: worn items, the pack, and the owner's loot bags. Bags are grouped by
        // owner once, so this stays linear however many there are.
        let mut by_owner: Vec<usize> = (0..world.bags.len()).collect();
        by_owner.sort_by_key(|&i| world.bags[i].owner);
        let public_at = by_owner.partition_point(|&i| world.bags[i].owner < lw_kernel::world::PUBLIC);
        let mut inv_at = vec![(0u32, 0u32, 0u32); world.chars.len()];
        let mut inv_bytes = Vec::new();
        for c in world.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor) {
            let from = inv_bytes.len();
            inv_bytes.push(S_INV);
            for g in c.equip.iter().chain(&c.pack) {
                inv_bytes.extend_from_slice(&g.to_le_bytes());
            }
            // The quick slots: consumable kind, then count.
            for q in c.quick {
                inv_bytes.extend_from_slice(&[q.0, q.1]);
            }
            // Its own bags, then the bags anyone may open (a permadeath's), up to 255 in all.
            let first = by_owner.partition_point(|&i| world.bags[i].owner < c.id);
            let mine = by_owner[first..].iter().take_while(|&&i| world.bags[i].owner == c.id);
            let open = by_owner[public_at..].iter();
            let mine = mine.chain(open).take(255);
            inv_bytes.push(mine.clone().count() as u8);
            for &i in mine {
                let bag = &world.bags[i];
                inv_bytes.extend_from_slice(&wire32(bag.pos.x).to_le_bytes());
                inv_bytes.extend_from_slice(&wire32(bag.pos.y).to_le_bytes());
                for g in &bag.items {
                    inv_bytes.extend_from_slice(&g.to_le_bytes());
                }
            }
            inv_bytes.extend_from_slice(&c.prestige);
            inv_bytes.extend_from_slice(&c.elixirs);
            // Then the Elixir of Fortune's seconds left (u16) and the insured items (count, gear).
            inv_bytes.extend_from_slice(&(c.luck.div_ceil(TICK_HZ).min(u16::MAX as u32) as u16).to_le_bytes());
            let insured = world.insured.get(c.id as usize).map_or(&[][..], |l| &l[..l.len().min(255)]);
            inv_bytes.push(insured.len() as u8);
            for g in insured {
                inv_bytes.extend_from_slice(&g.to_le_bytes());
            }
            // Last, the food eaten (its kind plus one; 0 none) and its seconds left (u16).
            inv_bytes.push(if c.food_ticks > 0 { c.food } else { 0 });
            inv_bytes.extend_from_slice(&(c.food_ticks.div_ceil(TICK_HZ).min(u16::MAX as u32) as u16).to_le_bytes());
            // Then the mode: bit 0 softcore, bit 1 the account's one switch is used.
            inv_bytes.push(c.soft as u8 | (world.mode_swapped(c.id) as u8) << 1);
            // Last, the instance id of each worn and pack slot (u64 x 24, 0: none), for the
            // owner only (ARCHITECTURE-SPEC 3, PERSIST-008).
            for id in world.instances_of(c.id).0.iter().chain(std::iter::repeat(&0)).take(lw_kernel::world::copies::HELD) {
                inv_bytes.extend_from_slice(&id.to_le_bytes());
            }
            inv_at[c.id as usize] = (c.inv_rev.wrapping_add(world.public_rev), from as u32, (inv_bytes.len() - from) as u32);
        }

        let mut inside = vec![0u8; world.instances.len()];
        for c in world.chars.iter().filter(|c| c.online) {
            if let Some(slot) = world.terrain.pocket_at(c.pos) {
                inside[slot] = inside[slot].saturating_add(1);
            }
        }
        let portals = world
            .portals
            .iter()
            .map(|p| {
                let (x, y) = (wire32(p.pos.x).to_le_bytes(), wire32(p.pos.y).to_le_bytes());
                let seed = world.instances[p.pocket as usize].seed.to_le_bytes();
                let secs = (p.expires.saturating_sub(tick) / TICK_HZ).min(255) as u8;
                let everywhere = world.content.dungeon(p.dungeon).legendary;
                (p.pos, everywhere, [x[0], x[1], x[2], x[3], y[0], y[1], y[2], y[3], p.dungeon, secs, p.pocket, inside[p.pocket as usize], seed[0], seed[1], seed[2], seed[3]])
            })
            .collect();

        // Trade state: rebuilt only for a visitor in a safe place whose bank, offers, or the
        // market they watch has changed; otherwise the last message is shared, not copied.
        self.trades.resize(world.chars.len(), None);
        let ex = &world.exchange;
        if tick % TICK_HZ == 0 {
            self.board_seen = ex.board_rev;
        }
        for c in world.chars.iter() {
            let slot = &mut self.trades[c.id as usize];
            if !(c.online && c.kind == Kind::Visitor && world.in_town(c.pos)) {
                *slot = None;
                continue;
            }
            let i = c.id as usize;
            let refused = world.trade_refused.get(i).copied().unwrap_or((0, 0));
            let rev = ex.rev[i].wrapping_mul(0x9E37_79B9) ^ self.board_seen.wrapping_mul(0x85EB_CA6B) ^ (c.bank as u32).wrapping_mul(0xC2B2_AE35) ^ (refused.1 as u32).wrapping_mul(0x27D4_EB2F);
            if slot.as_ref().is_some_and(|(r, _)| *r == rev) {
                continue;
            }
            let q = |q: lw_kernel::exchange::Quote| QuoteRec {
                code: q.code,
                bid: q.bid.max(0) as u64,
                bid_qty: q.bid_qty,
                ask: q.ask.max(0) as u64,
                ask_qty: q.ask_qty,
                last: q.last.max(0) as u64,
                volume: q.volume.min(u32::MAX as u64) as u32,
                guide: world.guide(q.code).max(0) as u64,
                limit: 0,
            };
            let watched = world.watching[i];
            let limit = ex.buy_room(c.id, watched, tick as i64, lw_kernel::config::BUY_WINDOW, lw_kernel::town::buy_limit(watched));
            let st = TradeState {
                bank: c.bank.max(0) as u64,
                vault: world.vaults[i].to_vec(),
                vault_ids: world.instances_of(c.id).1,
                offers: ex.offers[i]
                    .iter()
                    .map(|o| OfferRec { code: o.code, buy: o.buy, aborted: o.aborted, qty: o.qty, done: o.done, price: o.price.max(0) as u64, value: o.value.max(0) as u64, gold: o.gold.max(0) as u64, items: o.items })
                    .collect(),
                quote: QuoteRec { limit, ..q(ex.quote(watched)) },
                board: ex.board(16).into_iter().map(q).collect(),
                refused,
            };
            let mut bytes = Vec::with_capacity(1024);
            st.encode(&mut bytes);
            *slot = Some((rev, Arc::new(bytes)));
        }
        let trades = self.trades.clone();

        if self.map.as_ref().is_none_or(|m| m.0 != world.map_rev) {
            self.map = Some(Arc::new((world.map_rev, crate::game::realms_msg(world))));
        }
        let map = self.map.clone().unwrap_or_default();
        // Which boss lairs stand: a walk over every monster, read only by the portals message,
        // so it is worked out only on the ticks that message goes out (PERF-001).
        if self.everything || portals_due(tick) || self.lairs.is_none() {
            self.lairs = Some(world.lair_alive());
        }
        let lairs = self.lairs.clone().unwrap_or_default();
        TickFrame { tick, side, cells: ent_cells, start, near, far, ents, vol_cells, vol_start, vols, marks, selfs, inv_at, inv_bytes, portals, realm: world.realm_status(), lairs, halls: world.hall_bits(), trades, pets: crate::petframe::build(world), map, live: Default::default() }
    }
}

impl TickFrame {
    pub fn empty() -> Self {
        Self { tick: 0, side: 1, cells: Vec::new(), start: vec![0], near: Vec::new(), far: Vec::new(), ents: Vec::new(), vol_cells: Vec::new(), vol_start: vec![0], vols: Vec::new(), marks: Vec::new(), selfs: Vec::new(), inv_at: Vec::new(), inv_bytes: Vec::new(), portals: Vec::new(), realm: [0; lw_protocol::REALM_BYTES], lairs: Vec::new(), halls: Vec::new(), trades: Vec::new(), pets: Default::default(), map: Default::default(), live: Default::default() }
    }

    /// A hash of the lair bitmap, to send it only when it changes.
    pub fn lairs_hash(&self) -> u64 {
        self.lairs.iter().fold(0xCBF2_9CE4_8422_2325u64 ^ self.lairs.len() as u64, |h, &b| (h ^ b as u64).wrapping_mul(0x100_0000_01B3))
    }

    /// The portals within sight of a character, as one message; the lair bitmap at its end
    /// only with `lairs` (protocol 141: it was over 2 KB, sent to everyone every second
    /// though it seldom changes; Austin 2026-12-18 saw the net meter jump with it).
    pub fn portals_msg(&self, ch: u32, lairs: bool, out: &mut Vec<u8>) {
        let me = self.selfs.get(ch as usize).map_or(V2::new(0, 0), |s| V2::new(s.x, s.y));
        out.extend_from_slice(&[S_PORTALS, 0]);
        for (_, _, rec) in self.portals.iter().filter(|(pos, everywhere, _)| *everywhere || pos.dist2(me) <= sq(tiles(40))).take(40) {
            out.extend_from_slice(rec);
            out[1] += 1;
        }
        out.extend_from_slice(&self.realm);
        let halls = &self.halls[..self.halls.len().min(255)];
        out.push(halls.len() as u8);
        out.extend_from_slice(halls);
        if lairs {
            out.extend_from_slice(&self.lairs);
        }
    }

    /// A visitor's trade state and its revision, while they are somewhere safe.
    pub fn trade(&self, ch: u32) -> Option<(u32, &[u8])> {
        self.trades.get(ch as usize)?.as_ref().map(|(rev, b)| (*rev, b.as_slice()))
    }

    /// A character's inventory message and its revision, if it is an online visitor.
    pub fn inv(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.inv_at.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.inv_bytes[at as usize..(at + len) as usize]))
    }

    /// Append one client's snapshot to `out`.
    ///
    /// `since` is the tick of the last snapshot this client was sent, so only newer volleys go
    /// out. `home` is the cell the client was in then: a different cell now means keyframes all
    /// round. `serial` staggers the once-a-second keyframes. Returns true if the crowd cap cut
    /// anything.
    pub fn assemble(&self, ch: u32, since: u32, home: &mut Option<(i32, i32)>, serial: u64, out: &mut Vec<u8>, volleys: &mut Vec<u8>) -> bool {
        let Some(me) = self.selfs.get(ch as usize) else { return false };
        let head = out.len();
        write_snap_head(out, self.tick, me, 0, 0);
        out.push(0);
        let cx = (me.x >> AOI_SHIFT).clamp(0, self.side - 1);
        let cy = (me.y >> AOI_SHIFT).clamp(0, self.side - 1);
        let moved_cell = *home != Some((cx, cy));
        volleys.clear();
        *home = Some((cx, cy));

        // Nearest ring first, so in a crowd it is the far cells the cap cuts. Within a ring the
        // starting cell rotates every snapshot, so what is cut still gets its turn: under load
        // far entities update less often instead of not at all. The outer ring is only visited
        // on every other snapshot.
        let turn = (self.tick >> 1) as u64 + serial;
        let outer_turn = turn % 2 == 0;
        let (mut ents, mut segs, mut vols, mut trimmed) = (0usize, 0u8, 0usize, false);
        for ring in 0..=2i32 {
            let width = 2 * ring + 1;
            let offset = (turn % (width * width) as u64) as i32;
            for step in 0..width * width {
                {
                    let at = (step + offset) % (width * width);
                    let (dx, dy) = (at % width - ring, at / width - ring);
                    let (x, y) = (cx + dx, cy + dy);
                    if dx.abs().max(dy.abs()) != ring || x < 0 || y < 0 || x >= self.side || y >= self.side {
                        continue;
                    }
                    let cell = (y * self.side + x) as usize;

                    // Volleys from every cell in range, every snapshot: they are never rate-limited.
                    // Byte 4 is the volley's age: send it only if it started after the last snapshot.
                    let (a, b) = self.vol_cells.binary_search(&(cell as u32)).map_or((0, 0), |k| (self.vol_start[k] as usize, self.vol_start[k + 1] as usize));
                    for rec in self.vols[a * VOLLEY_BYTES..b * VOLLEY_BYTES].chunks_exact(VOLLEY_BYTES) {
                        if self.tick.wrapping_sub(rec[4] as u32) > since {
                            volleys.extend_from_slice(rec);
                            vols += 1;
                        }
                    }

                    let key = moved_cell || ((self.tick >> 1) as u64 + cell as u64 + serial) % KEYFRAME_EVERY == 0;
                    if ring == 2 && !outer_turn && !key {
                        continue;
                    }
                    let (a, b) = match self.cells.binary_search(&(cell as u32)) {
                        Ok(k) => (
                            self.start[k] as usize,
                            if key {
                                self.start[k + 1]
                            } else if ring == 2 {
                                self.far[k]
                            } else {
                                self.near[k]
                            } as usize,
                        ),
                        Err(_) => (0, 0),
                    };
                    if a == b && !key {
                        continue;
                    }
                    let take = (b - a).min(VIEW_CAP - ents);
                    let partial = take < b - a;
                    trimmed |= partial;
                    out.extend_from_slice(&[x as u8, y as u8, key as u8 * SEG_KEY | partial as u8 * SEG_PARTIAL]);
                    out.extend_from_slice(&(take as u16).to_le_bytes());
                    // When the cap cuts a cell short, start somewhere new each snapshot, so every
                    // entity in it is sent in turn instead of the same ones every time.
                    let first = if partial { a + (turn as usize * take.max(1)) % (b - a) } else { a };
                    let run = take.min(b - first);
                    out.extend_from_slice(&self.ents[first * ENTITY_BYTES..(first + run) * ENTITY_BYTES]);
                    out.extend_from_slice(&self.ents[a * ENTITY_BYTES..(a + take - run) * ENTITY_BYTES]);
                    ents += take;
                    segs += 1;
                }
            }
        }
        out.extend_from_slice(volleys);
        // Protocol 122: the statuses others can see on everything near (the 5 x 5 cells).
        let at = out.len();
        out.push(0);
        let mut n = 0u8;
        for &(cell, id, bits) in &self.marks {
            let (x, y) = ((cell as i32) % self.side, (cell as i32) / self.side);
            if (x - cx).abs() > 2 || (y - cy).abs() > 2 || id as u32 == ch {
                continue;
            }
            if n as usize >= MARK_CAP {
                break;
            }
            write_mark(out, id, bits);
            n += 1;
        }
        out[at] = n;
        out[head + 28..head + 30].copy_from_slice(&(ents as u16).to_le_bytes());
        out[head + 30..head + 32].copy_from_slice(&(vols as u16).to_le_bytes());
        out[head + SNAP_HEAD] = segs;
        trimmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lw_kernel::world::Command;

    /// Two players in the hideout are never sent to each other; trade state is sent only in
    /// a safe place.
    #[test]
    fn realm_state_matches_the_wire() {
        assert_eq!(lw_kernel::config::REALM_CAP, lw_protocol::REALM_CAP);
        assert_eq!(lw_kernel::config::REALM_STATE, lw_protocol::REALM_STATE);
        assert_eq!(lw_kernel::config::REALM_STATE * lw_kernel::terrain::REALMS, lw_protocol::REALM_BYTES);
    }

    #[test]
    fn the_hideout_is_private_and_trade_state_stays_in_town() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut w = World::new(WorldConfig::for_seats(3, 16), content);
        let (a, b) = (w.add_character(Kind::Visitor, 1, 1), w.add_character(Kind::Visitor, 2, 3));
        for id in [a, b] {
            w.set_online(id, true);
            w.chars[id as usize].pos = lw_kernel::town::station_at(w.town, lw_kernel::town::HIDEOUT_PORTAL);
            w.command(id, Command::EnterRealm);
        }
        w.step();
        assert!(w.terrain.in_hideout(w.chars[a as usize].pos) && w.terrain.in_hideout(w.chars[b as usize].pos));
        let mut t = Tracker::default();
        let recent: [Vec<Volley>; VOLLEY_TICKS] = Default::default();
        let f = t.build(&w, &[], &recent);
        let (mut out, mut vols) = (Vec::new(), Vec::new());
        f.assemble(a, 0, &mut None, 0, &mut out, &mut vols);
        let mut seen = Vec::new();
        for_each_entity(&out, |e| seen.push(e.id));
        assert!(!seen.contains(&(b as u16)) && !seen.contains(&(a as u16)), "nobody in the hideout is replicated");
        let st = TradeState::decode(f.trade(a).unwrap().1).unwrap();
        assert_eq!((st.vault.len(), st.offers.len()), (lw_kernel::town::VAULT_START, lw_kernel::town::OFFER_SLOTS));
        // Out in the realm: no trade state, and the player is replicated again.
        w.chars[a as usize].pos = w.terrain.realm();
        w.step();
        let f = t.build(&w, &[], &recent);
        assert!(f.trade(a).is_none());
    }

    /// Someone stepping into the hideout leaves with `GONE_AWAY` (a beam, no corpse); someone
    /// dying leaves with a plain zero-health record (a corpse).
    #[test]
    fn leaving_alive_is_not_a_death() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut w = World::new(WorldConfig::for_seats(3, 16), content);
        let ids = [w.add_character(Kind::Visitor, 1, 1), w.add_character(Kind::Visitor, 2, 3), w.add_character(Kind::Visitor, 3, 2)];
        let (a, b, c) = (ids[0], ids[1], ids[2]);
        for id in ids {
            w.set_online(id, true);
            w.chars[id as usize].pos = lw_kernel::town::station_at(w.town, lw_kernel::town::HIDEOUT_PORTAL);
        }
        w.step();
        let mut t = Tracker::default();
        let recent: [Vec<Volley>; VOLLEY_TICKS] = Default::default();
        t.build(&w, &[], &recent);
        w.command(a, Command::EnterRealm);
        w.chars[c as usize].dead_until = w.tick + 100;
        w.step();
        assert!(w.terrain.in_hideout(w.chars[a as usize].pos));
        let f = t.build(&w, &[], &recent);
        let (mut out, mut vols) = (Vec::new(), Vec::new());
        f.assemble(b, 0, &mut None, 0, &mut out, &mut vols);
        let mut got = Vec::new();
        for_each_entity(&out, |e| got.push(e));
        let rec = |id: u32| *got.iter().find(|e| e.id == id as u16).expect("a leaving record");
        assert!(rec(a).hp31() == 0 && rec(a).gone_away(), "into the hideout: gone away, alive");
        assert!(rec(c).hp31() == 0 && !rec(c).gone_away(), "dead: a plain zero-health record");
    }

    /// Live bug, 2026-12-15: enemies inside a dungeon were never sent to the player in it (only
    /// their bullets). On a full-sized world the dungeon strip lies past tile 4,096, where the
    /// 16-bit wire position wraps, and rows were filed in the cell of the wrapped position, far
    /// from the player. Entered from a realm portal and from a key opened in Pocket Dim, every
    /// live enemy near the player is in the snapshot; and so is one in the far east realm.
    #[test]
    fn enemies_in_a_dungeon_are_sent() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let den = content.dungeons.iter().position(|d| d.name == "Wolf Den").expect("Wolf Den") as u8;
        let mut w = World::new(WorldConfig::for_seats(3, 150), content);
        assert!(w.terrain.side * 16 > 65536, "a world big enough to wrap the wire position");
        let me = w.add_character(Kind::Visitor, 1, 1);
        w.set_online(me, true);
        let mut t = Tracker::default();
        let recent: [Vec<Volley>; VOLLEY_TICKS] = Default::default();
        // Every live monster within a cell of `me` is in `me`'s snapshot.
        let check = |w: &World, t: &mut Tracker, what: &str| {
            let f = t.build(w, &[], &recent);
            let (mut out, mut vols) = (Vec::new(), Vec::new());
            f.assemble(me, 0, &mut None, 0, &mut out, &mut vols);
            let mut got = Vec::new();
            for_each_entity(&out, |e| got.push(e.id));
            let at = w.chars[me as usize].pos;
            let tags = w.monster_tags();
            let near: Vec<u16> = w.monsters.iter().enumerate().filter(|(_, m)| m.respawn_at == 0 && (m.pos.x - at.x).abs().max((m.pos.y - at.y).abs()) < tiles(8)).map(|(i, _)| MONSTER_BIT | tags.tag(i)).collect();
            assert!(!near.is_empty(), "{what}: enemies stand near the player");
            for id in &near {
                assert!(got.contains(id), "{what}: enemy {id:#x} is in the snapshot ({} of {} sent)", near.iter().filter(|i| got.contains(i)).count(), near.len());
            }
        };
        for (from, start) in [("from a realm portal", w.terrain.realm()), ("from Pocket Dim", w.terrain.lobby())] {
            w.chars[me as usize].pos = start;
            w.step();
            assert!(w.open_instance(den, start, 120, 0), "{from}: the portal opens");
            let portal = w.portals.last().unwrap().pos;
            w.chars[me as usize].pos = portal;
            w.command(me, Command::EnterRealm);
            w.step();
            let inside = w.terrain.pocket_at(w.chars[me as usize].pos).expect("inside the dungeon");
            assert_ne!(inside, w.terrain.hideout_slot());
            assert!(w.chars[me as usize].pos.x >> FX_SHIFT >= 4096, "{from}: the dungeon lies past the wrap");
            // Stand among its first pack.
            let m = w.monsters.iter().filter(|m| m.respawn_at == 0 && w.terrain.pocket_at(m.pos) == Some(inside)).map(|m| m.pos).next().expect("a monster inside");
            w.chars[me as usize].pos = V2::new(m.x + tiles(1), m.y);
            check(&w, &mut t, from);
        }
        // The east realms lie past the wrap too (they open as the world fills): a monster
        // standing there, seen afresh.
        let east = V2::new(tiles(5000) + ONE / 2, tiles(500) + ONE / 2);
        assert_eq!(w.terrain.realm_of(east), Some(3));
        let i = w.monsters.iter().position(|m| m.respawn_at == 0 && w.terrain.realm_of(m.pos) == Some(0)).expect("a monster in realm 0");
        w.monsters[i].pos = east;
        w.chars[me as usize].pos = V2::new(east.x + tiles(1), east.y);
        check(&w, &mut Tracker::default(), "in the east realm");
    }

    /// Leaving out what no visitor can be sent, and reusing a sleeping monster's record, sends
    /// every client exactly the bytes a full frame would (performance pass, 2026-12-15).
    #[test]
    fn partial_frames_send_the_same() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut h = lw_kernel::harness::Harness::new(WorldConfig::for_seats(9, 60), content, 0);
        h.mature();
        let visitors: Vec<u32> = (0..6).map(|k| h.world.add_character(Kind::Visitor, 100 + k, (k % 4) as u8)).collect();
        for &v in &visitors {
            h.director.add(100 + v as u64);
            h.director.manual[v as usize] = true;
            h.world.set_online(v, true);
        }
        let (mut part, mut full) = (Tracker::default(), Tracker { everything: true, ..Tracker::default() });
        let recent: [Vec<Volley>; VOLLEY_TICKS] = Default::default();
        let mut homes = vec![(None, None); visitors.len()];
        let mut compared = 0;
        for t in 0..900u32 {
            // Each visitor rides along with a resident, changing who every so often: jumps
            // across the map as well as walking.
            for (k, &v) in visitors.iter().enumerate() {
                let r = ((k as u32 * 7 + t / 150) % 60) as usize;
                h.world.chars[v as usize].pos = h.world.chars[r].pos;
            }
            h.step();
            let (a, b) = (part.build(&h.world, &[], &recent), full.build(&h.world, &[], &recent));
            for (k, &v) in visitors.iter().enumerate() {
                let (mut oa, mut ob, mut va, mut vb) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
                let since = h.world.tick.saturating_sub(1 + t % 5);
                a.assemble(v, since, &mut homes[k].0, k as u64, &mut oa, &mut va);
                b.assemble(v, since, &mut homes[k].1, k as u64, &mut ob, &mut vb);
                assert_eq!(oa, ob, "visitor {k} at step {t}");
                compared += oa.len();
                if portals_due(h.world.tick) {
                    let (mut pa, mut pb) = (Vec::new(), Vec::new());
                    a.portals_msg(v, true, &mut pa);
                    b.portals_msg(v, true, &mut pb);
                    assert_eq!(pa, pb, "portals for visitor {k} at step {t}");
                }
            }
        }
        assert!(compared > 100_000, "the visitors saw something ({compared} bytes)");
        assert!(h.world.dorm.count > 0);
    }
}
