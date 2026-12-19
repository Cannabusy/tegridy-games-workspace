//! The client's picture of the world, and the netcode that keeps it honest.
//!
//! Three timelines are drawn in one frame, and keeping them apart is what stops things
//! appearing to disagree:
//!
//! - **Yourself, now.** Every tick the client sends one numbered input and moves its own
//!   character with the same `walk_step`, over the same generated map, that the server will
//!   run on that input. Each snapshot says which input the server has reached and where that
//!   left you; the client replays the inputs sent since from there. Same code, same map, same
//!   answer: nothing moves. A mismatch is counted and shown, not hidden.
//! - **Hostile bullets, at the moment your input lands.** A bullet is a pure function of its
//!   volley and the tick (`shot_pos`, shared with the server), whatever path it flies. It is
//!   drawn for the server tick on which your newest input will be applied.
//! - **Everyone else, a little in the past.** Other characters and monsters are drawn about a
//!   tenth of a second behind, between two positions the server actually sent, never guessed.

use crate::net::Link;
use lw_protocol::*;
use lw_shared::class::*;
use lw_shared::content::Content;
use lw_shared::dungeon;
use lw_shared::fx::*;
use lw_shared::status;
use lw_shared::item::{self, Gear, BAG_SLOTS, EQUIP_SLOTS, PACK_SLOTS, QUICK_SLOTS};
use lw_shared::shot::{shot_pos, ShotDef};
use lw_shared::terrain::{self, walk_step, Terrain};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

pub const TICK_SECS: f64 = 1.0 / TICK_HZ as f64;
/// How far behind the server other entities are drawn, in ticks.
const DELAY: f64 = 3.5;
pub const UNITS: f32 = ONE as f32;

#[derive(Clone, Copy, Default)]
pub struct Controls {
    pub mv: Option<u16>,
    pub aim: u16,
    pub reach: u8,
    pub fire: bool,
    pub ability: bool,
    /// Drink from each quick slot (whatever it holds).
    pub quick: [bool; QUICK_SLOTS],
}

pub struct Ent {
    pub bits: u16,
    /// A monster's kind (`EntityRec::ext`).
    pub ext: u8,
    /// The last three positions the server sent: (tick, x, y) in tiles, newest last.
    samples: [(f64, f32, f32); 3],
    count: usize,
    cell: (u8, u8),
    seen: u32,
    /// Tick of its last attack, on the delayed timeline.
    pub last_shot: f64,
    /// When it was last hurt, in seconds: for the white flash.
    pub hit_at: f64,
    pub heading: u16,
    pub moving: bool,
}

impl Ent {
    /// A still entity at a spot, as the server would send it (render tests).
    #[cfg(test)]
    pub fn still(bits: u16, ext: u8, x: f32, y: f32, tick: f64) -> Ent {
        Ent { bits, ext, samples: [(tick, x, y); 3], count: 3, cell: (0, 0), seen: 0, last_shot: -1000.0, hit_at: -1000.0, heading: 16384, moving: false }
    }

    /// Which enemy it is, if it is one (see `lw_protocol::monster_bits`).
    pub fn kind(&self) -> u16 {
        self.ext as u16 | (self.bits >> 5 & 127) << 8
    }

    /// Which device it is, if it is one (see `lw_protocol::device_bits`).
    pub fn device_kind(&self) -> u16 {
        (self.bits >> 5 & 127) | (self.bits >> 13 & 3) << 7
    }

    /// Where to draw it at `tick`: between two real samples, or holding the newest.
    pub fn at(&self, tick: f64) -> (f32, f32) {
        let s = &self.samples;
        let (a, b) = if self.count >= 3 && tick < s[1].0 { (s[0], s[1]) } else if self.count >= 2 { (s[1], s[2]) } else { (s[2], s[2]) };
        if b.0 <= a.0 {
            return (b.1, b.2);
        }
        let t = ((tick - a.0) / (b.0 - a.0)).clamp(0.0, 1.0) as f32;
        (a.1 + (b.1 - a.1) * t, a.2 + (b.2 - a.2) * t)
    }

    /// Walking, as of `tick`: an entity nothing has been heard about lately is standing.
    pub fn walking(&self, tick: f64) -> bool {
        self.moving && tick - self.samples[2].0 < 4.0
    }

    fn push(&mut self, tick: f64, x: f32, y: f32) {
        let last = self.samples[2];
        if tick <= last.0 {
            return;
        }
        // A jump of many tiles is a teleport (a portal, a recall): start afresh, do not glide.
        if (x - last.1).abs() + (y - last.2).abs() > 6.0 {
            self.samples = [(tick, x, y); 3];
            self.count = 1;
            return;
        }
        // No record means no change: if this entity was quiet for a while, it stood where it
        // was until the snapshot before this one. Without this it would drift over the gap.
        if last.0 < tick - 4.0 {
            self.samples = [self.samples[2], (tick - 2.0, last.1, last.2), (tick, x, y)];
            self.count = 3;
        } else {
            self.samples = [self.samples[1], last, (tick, x, y)];
            self.count = (self.count + 1).min(3);
        }
        let (dx, dy) = (x - self.samples[1].1, y - self.samples[1].2);
        self.moving = dx * dx + dy * dy > 0.0004;
        if self.moving {
            self.heading = angle_of(dy, dx);
        }
    }
}

/// Another player who appears within this many tiles of us arrived by portal or recall: one
/// walking into view shows at its edge (`VIEW_RADIUS`, 14 tiles).
const ARRIVE_NEAR: f32 = 9.0;

pub fn angle_of(dy: f32, dx: f32) -> u16 {
    ((dy.atan2(dx) / std::f32::consts::TAU).rem_euclid(1.0) * 65536.0) as u32 as u16
}

/// A volley being drawn. Its bullets' positions come from the shared `shot_pos`.
pub struct Vol {
    pub origin: V2,
    pub start: f64,
    pub base: u16,
    pub spread: u16,
    pub count: u8,
    pub shot: u16,
    pub flags: u8,
    pub live: u64,
    /// Drawn on the delayed timeline, with the characters it came from.
    pub delayed: bool,
    pub mine: bool,
    /// Another player's (or their pet's): drawn at the "Other players' shots" opacity.
    pub other: bool,
    /// Its muzzle flash (or cast ring) has been shown.
    pub flashed: bool,
    /// Piercing bullets that have already thrown sparks (once each).
    pub struck: u64,
}

impl Vol {
    pub fn angle(&self, i: u8) -> u16 {
        self.base.wrapping_add(((2 * i as i32 - (self.count as i32 - 1)) * self.spread as i32 / 2) as u16)
    }

    /// Bullet `i` at a fractional age: exact on every tick, and a straight line between ticks.
    pub fn bullet(&self, d: &ShotDef, i: u8, age: f32) -> (f32, f32) {
        let (whole, part) = (age.max(0.0) as u32, age.max(0.0).fract());
        let (a, b) = (shot_pos(d, self.origin, self.angle(i), i, whole), shot_pos(d, self.origin, self.angle(i), i, whole + 1));
        ((a.x as f32 + (b.x - a.x) as f32 * part) / UNITS, (a.y as f32 + (b.y - a.y) as f32 * part) / UNITS)
    }

    pub fn life(&self, content: &Content) -> f32 {
        if self.flags & VF_HEAL != 0 { 10.0 } else { lw_shared::shot::stretched_life(content.shot(self.shot).life, self.flags >> VF_FAR_SHIFT & VF_FAR_MASK) as f32 }
    }
}

pub struct Corpse {
    pub x: f32,
    pub y: f32,
    /// Which skin fell.
    pub skin: usize,
    pub heading: u16,
    pub at: f64,
}

pub struct Float {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: u32,
    pub at: f64,
    /// Small print (a status landing on you), not the big numbers.
    pub small: bool,
}

pub struct Bag {
    pub x: f32,
    pub y: f32,
    pub items: [Gear; BAG_SLOTS],
}

pub struct Portal {
    pub x: f32,
    pub y: f32,
    pub dungeon: u8,
    pub secs: u8,
    /// The instance it leads to: its slot, how many are inside, and its map's seed.
    pub slot: u8,
    pub players: u8,
    pub seed: u32,
}

/// What stepping through here would do.
pub enum Here {
    /// A realm's portal in Pocket Dim.
    Realm(usize),
    /// A dungeon's portal: which dungeon, seconds left, players inside.
    Dungeon { kind: u8, secs: u8, players: u8 },
    /// The way out of the dungeon you are in.
    Exit,
}

#[derive(Default)]
pub struct NetStats {
    pub snapshots: u64,
    pub records: u64,
    /// Times the server's answer differed from what was predicted, and by how much at worst.
    pub corrections: u32,
    pub worst_error: f32,
    pub inputs: u64,
    pub last_gap_ms: f32,
    pub worst_gap_ms: f32,
    last_arrival: f64,
}

pub struct Game {
    /// Statuses drawn as if on, for UI screenshots only (`--fixture-status`); never sent.
    pub fixture_status: u64,
    /// The content pack: the same one the server runs, checked at the welcome, with the
    /// server's live projectile and enemy edits made on it (`S_LIVE`).
    pub content: Arc<Content>,
    /// The pack as it was read, which live edits are made on.
    pub base_content: Arc<Content>,
    /// The server's live tuning (`S_LIVE`): what this client predicts with (move speed, fire
    /// rate, mana cost, cooldown) and shows (Market tax).
    pub tune: lw_shared::tune::Tune,
    /// The live edits last applied, and a count that goes up whenever `content` changes
    /// (the renderer rebuilds shot pictures then).
    pub live_edits: std::collections::BTreeMap<String, String>,
    pub content_rev: u32,
    pub name: String,
    pub id: u16,
    pub class: u8,
    pub map: Terrain,
    pub realm_name: String,
    /// Every realm's name, by index (the first is `realm_name`).
    pub realm_names: Vec<String>,
    pub camps: Vec<(f32, f32, u8)>,
    /// Realms being rebuilt from a new seed on a thread of their own (`S_REALMS`).
    islands: Vec<(usize, std::sync::mpsc::Receiver<terrain::Island>)>,
    pub seats: u16,
    pub me: SelfState,
    pub have_state: bool,
    /// Predicted position after the newest input, and after the one before it.
    pub pos: V2,
    pub prev: V2,
    /// What is left of a correction, in tiles, eased away over a few frames.
    pub nudge: (f32, f32),
    pending: VecDeque<(u16, Option<u16>)>,
    seq: u16,
    pub ticks: u64,
    was_dead: bool,
    /// When we last arrived somewhere (a portal, a recall, respawning, logging in): for a
    /// moment after, everyone around is new to us, and none of them gets an arrival beam.
    settled_at: f64,
    pub ents: HashMap<u16, Ent>,
    /// Devices in view (turrets, traps, decoys, totems...), by entity id: kept apart from
    /// `ents`, which is players and monsters.
    pub devices: HashMap<u16, Ent>,
    pub vols: Vec<Vol>,
    pub corpses: Vec<Corpse>,
    /// What statuses others can see on the monsters and players near (protocol 122): entity
    /// id to `lw_shared::status::SHOWN` bits, as the last snapshot listed them.
    pub marks: std::collections::HashMap<u16, u32>,
    /// Kinds of the monsters seen dying since the frame last took them (voice lines).
    pub slain: Vec<u16>,
    pub floats: Vec<Float>,
    /// Warp beams and sparkles (see `vfx.rs`).
    pub vfx: Vec<crate::vfx::Vfx>,
    /// Portals opening and closing (see `gates.rs`).
    pub gates: crate::gates::Gates,
    /// Chat heard on this world, oldest first (see `chat.rs`).
    pub chat: Vec<crate::chat::Line>,
    /// The friends list, as the server last sent it.
    pub friends: Vec<lw_protocol::chat::Friend>,
    /// Your clan (its members and where they are) and the clans inviting you (S_CLAN).
    pub clan: lw_protocol::chat::ClanView,
    /// Names ignored by this account: their chat is not shown (whispers the server drops).
    pub ignored: Vec<String>,
    /// Every character's name on this world, by entity id (the server's S_NAMES).
    pub names: std::collections::HashMap<u16, String>,
    /// The titles worn on this world, by entity id (S_TITLES; `feat::title`'s number).
    pub titles: std::collections::HashMap<u16, (u8, u8)>,
    /// Friends and clan members out in the realm you are in, wherever they are in it (S_MATES):
    /// entity id, tile position, `MATE_*` flags. Drawn on the minimap when out of view.
    pub mates: Vec<(u16, f32, f32, u8)>,
    /// When (on the arrival clock) you may teleport again: one cooldown after any map teleport.
    pub tp_ready_at: f64,
    /// The waystones of the realm you are in that you have reached (bit i: its i-th), from `S_MATES`.
    pub waystones: u64,
    /// This character's mode: softcore, and whether the account's one switch is used.
    pub soft: bool,
    pub mode_swapped: bool,
    /// The mouse, in canvas pixels: the name of a character under it shows.
    pub mouse: (i32, i32),
    /// The admin panel's contents, when the server has sent them (admin accounts only), and a
    /// count of how many times it has: a new one opens the panel.
    /// The top-of-view announcements: a restart the server has warned of (the countdown) and
    /// server announcements.
    pub restart: crate::restart::Restart,
    /// The server closed this session on purpose (`REFUSED_KICKED`, `REFUSED_REPLACED`):
    /// the client must not reconnect by itself.
    pub kicked: Option<u8>,
    pub admin: Option<lw_protocol::admin::Panel>,
    pub admin_rev: u32,
    pub equip: [Gear; EQUIP_SLOTS],
    pub pack: [Gear; PACK_SLOTS],
    /// The quick slots: (consumable kind, how many). Any kind can sit in any slot.
    pub quick: [(u8, u8); QUICK_SLOTS],

    /// When a consumable was last drunk, in seconds, and its kind (0 health, 1 mana, 2 Fury,
    /// 3 Warding): for the glow.
    pub drank: (f64, u8),
    /// Local tick a drink was last asked for, per quick slot: a stack that shrinks soon after
    /// was drunk from (and not dragged out of).
    asked_drink: [u64; QUICK_SLOTS],
    pub bags: Vec<Bag>,
    /// Prestige picks per stat (`lw_shared::class::Prestige`), with what you wear.
    pub prestige: lw_shared::class::Prestige,
    /// The Elixir of Fortune's seconds left when last told, and when that was.
    pub luck: (u16, f64),
    /// The food eaten (`item::FOODS` index plus one; 0 none), its seconds left and when that was heard.
    pub food: (u8, u16, f64),
    /// Insured items (the Fatekeeper), matched by value against what you hold.
    pub insured: Vec<u64>,
    /// Your latest Market fills (`S_MARKET_HISTORY`), oldest first; empty until the server
    /// sends them (after a fill, or when asked with `ACT_MARKET_HISTORY`).
    pub market_history: Vec<lw_protocol::MarketFill>,
    /// The instance id of each worn slot, then each pack slot (0: none, or an older server).
    pub ids: [u64; EQUIP_SLOTS + PACK_SLOTS],
    /// Elixirs drunk per stat (`class::ELIXIR_CAP`).
    pub elixirs: lw_shared::class::Elixirs,
    /// An inventory has come since joining (changes after it are things you did).
    inv_seen: bool,
    /// Set when this character died for good (every death now): the death screen says so.
    pub fell_for_good: bool,
    pub portals: Vec<Portal>,
    /// The realm's state, from the server once a second: elites slain, elites that close it,
    /// seconds until it collapses (0: not collapsing), and 1 while it is shut.
    pub realm: [u8; lw_protocol::REALM_BYTES],
    /// Lairs whose boss is alive, a bit per camp (see `S_PORTALS`); empty until heard.
    pub lairs: Vec<u8>,
    /// Dungeon halls whose gate stands shut, a bit per instance slot (DUNG-015, `S_PORTALS`).
    pub halls: Vec<u8>,
    /// Bank, offers and market prices, while in a safe place (see `trade.rs`).
    pub trade: Option<TradeState>,
    /// The open player-to-player trade (`barter.rs`), if any.
    pub barter: Option<BarterState>,
    /// How the last trade ended (why, with whom, when), for the window's closing note.
    pub barter_ended: Option<(u8, u16, f64)>,
    /// Players who asked to trade: their character, name, and when they asked.
    pub barter_asks: Vec<(u16, String, f64)>,
    /// Every instance a portal has told us about: slot -> (its map's seed, which dungeon).
    routes: HashMap<u8, (u32, u8)>,
    /// The instance whose map is carved here now: (slot, seed).
    carved: Option<(u8, u32)>,
    /// Which dungeon that is.
    pub dungeon: Option<u8>,
    /// The layout the server says an instance is laid with, when it is not the content
    /// pack's (`S_LAYOUT`, EDIT-004): (slot, seed, overlay). Laid instead of the pack's.
    pub live_layout: Option<(u8, u32, lw_shared::layout::Overlay)>,
    /// The realm places (prefabs) as the server has them (`S_PLACE`, EDIT-009): the content
    /// pack's, with any an admin changed live. Islands are built with these.
    pub places: Vec<terrain::PoiDef>,
    /// Has the server sent any place (`S_PLACE`) yet?
    places_got: bool,
    /// What the places add to the drawing (props, bare areas, ground under solid props).
    pub place_decor: terrain::PlaceDecor,
    /// Server time: seconds on the local clock at which server tick 0 would have arrived.
    clock: Option<f64>,
    /// Server tick the newest local input lands on, minus the local tick count.
    lead: Option<f64>,
    serial: u32,
    /// Where the server last said we stand (kernel units): records' wrapped positions are read
    /// nearest it (`near16`, protocol 98).
    anchor: (i32, i32),
    fire_cd: u16,
    pub ability_cd: u16,
    pub channeling: bool,
    /// Ticks the ability key has been held (an ability that is held and released).
    pub held: u16,
    /// Local tick of the last attack and the last ability, for animation.
    pub last_shot: f64,
    pub last_cast: f64,
    /// Where the last attack or ability was aimed: you keep facing it after you stop.
    pub struck: u16,
    pub aim: u16,
    pub heading: u16,
    pub moving: bool,
    casts: Vec<(f64, f32, f32)>,
    pub hurt_at: f64,
    pub stats: NetStats,
    /// Your eggs and pets, the pets around you, and the Pets window.
    pub pets: crate::pets::Pets,
    /// Your crafting stations in the hideout.
    pub workshop: crate::workshop::Shop,
    /// The hideout's training dummies and your `/dps` meter.
    pub dummies: crate::dummies::Dummies,
    /// Ore veins and fishing spots: your work and the nodes spent for you.
    pub gathering: crate::gather::Gathering,
    /// The account's permanent record, once asked for (`ACT_RECORD`), and how many came.
    pub record: lw_shared::legacy::Legacy,
    pub records: u32,
    /// Daily missions, the battle pass, the login calendar and the world event.
    pub journal: crate::missions::Journal,
}

fn tiles_f(v: Fx) -> f32 {
    v as f32 / UNITS
}

/// Camps as the welcome and `S_REALMS` carry them: x, y (tiles) and tier (or `LAIR_MARK`).
fn camps_of(b: &[u8]) -> Vec<(f32, f32, u8)> {
    b.chunks_exact(CAMP_BYTES).map(|c| (u16::from_le_bytes([c[0], c[1]]) as f32, u16::from_le_bytes([c[2], c[3]]) as f32, c[4])).collect()
}


/// The last world map made, as made (before any gate opened). Making one takes a second or
/// more; entering the same world again (switching character, a reconnect) copies this instead.
static MAP_KEPT: std::sync::Mutex<Option<((u64, [u64; terrain::REALMS], i32, u64), Terrain)>> = std::sync::Mutex::new(None);

fn world_map(seed: u64, seeds: [u64; terrain::REALMS], island: i32, content: &Content) -> Terrain {
    let key = (seed, seeds, island, content.hash);
    if let Some((k, map)) = MAP_KEPT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if *k == key {
            return map.clone();
        }
    }
    let map = Terrain::generate_with(seed, seeds, island, &content.pois);
    *MAP_KEPT.lock().unwrap_or_else(|e| e.into_inner()) = Some((key, map.clone()));
    map
}

impl Game {
    /// The dungeon instance whose map is carved here now: (slot, seed).
    /// An Abyss just carved (or laid again with a live layout) gets back the gates its stage
    /// bosses have opened, as the realm state says, without waiting for the next portal list.
    /// A dungeon's hall gate stands shut while its boss is sealed (DUNG-015), as heard.
    fn reopen_gates(&mut self, slot: usize) {
        if slot < terrain::REALMS {
            let open = self.realm_state(slot)[5];
            for gate in 0..self.map.pockets[slot].gates.len() {
                self.map.set_gate(slot, gate, open >> gate & 1 != 0);
            }
        } else if slot < self.map.pockets.len() && !self.map.pockets[slot].gates.is_empty() {
            let shut = self.halls.get(slot / 8).is_some_and(|b| b >> (slot % 8) & 1 != 0);
            if self.map.gate_shut(slot, 0) != shut {
                self.map.set_gate(slot, 0, !shut);
            }
        }
    }

    pub fn carved(&self) -> Option<(u8, u32)> {
        self.carved
    }

    /// Build the world from the welcome: the realm is generated here from the seed it carries.
    pub fn new(welcome: &[u8], name: &str, content: Arc<Content>) -> Result<Game, String> {
        if welcome.len() < WELCOME_HEAD || welcome[0] != S_WELCOME || welcome[1] != PROTOCOL {
            return Err("The server speaks another version of the protocol. Update the client.".into());
        }
        // Both sides simulate from the content pack, so they must hold the same one.
        if welcome[20..28] != content.hash.to_le_bytes() {
            return Err("This client's content folder is not the server's. Copy the server's content folder beside the client.".into());
        }
        let u = |i: usize| u16::from_le_bytes([welcome[i], welcome[i + 1]]);
        let seed = u64::from_le_bytes(welcome[10..18].try_into().unwrap_or_default());
        // Each realm's island has its own seed: a realm is made new every time it opens.
        let seeds: [u64; terrain::REALMS] = std::array::from_fn(|k| welcome.get(WELCOME_HEAD + 8 * k..WELCOME_HEAD + 8 * k + 8).map_or(terrain::realm_seed(seed, k), |b| u64::from_le_bytes(b.try_into().unwrap_or_default())));
        let map = world_map(seed, seeds, u(5) as i32, &content);
        crate::boot::mark(&format!("  world map ready ({} tiles a side, {} realms)", u(5), terrain::REALMS));
        let camps = camps_of(welcome.get(WELCOME_HEAD + WELCOME_SEEDS..).unwrap_or_default());
        let home = map.lobby();
        let places = content.pois.clone();
        let place_decor = map.place_decor(&places);
        Ok(Game {
            fixture_status: 0,
            base_content: content.clone(),
            tune: Default::default(),
            live_edits: Default::default(),
            content_rev: 0,
            content,
            name: name.to_string(),
            id: u(2),
            class: welcome[9],
            realm_name: terrain::realm_name(seeds[0]),
            realm_names: seeds.iter().map(|&s| terrain::realm_name(s)).collect(),
            map,
            camps,
            islands: Vec::new(),
            seats: u(7),
            me: SelfState::default(),
            have_state: false,
            pos: home,
            prev: home,
            nudge: (0.0, 0.0),
            pending: VecDeque::new(),
            seq: 0,
            ticks: 0,
            was_dead: false,
            settled_at: f64::MAX,
            ents: HashMap::new(),
            devices: HashMap::new(),
            vols: Vec::new(),
            corpses: Vec::new(),
            marks: Default::default(),
            slain: Vec::new(),
            floats: Vec::new(),
            vfx: Vec::new(),
            gates: Default::default(),
            chat: Vec::new(),
            friends: Vec::new(),
            clan: Default::default(),
            ignored: Vec::new(),
            names: std::collections::HashMap::new(),
            titles: std::collections::HashMap::new(),
            mates: Vec::new(),
            tp_ready_at: 0.0,
            waystones: 0,
            soft: false,
            mode_swapped: false,
            mouse: (-1000, -1000),
            restart: Default::default(),
            kicked: None,
            admin: None,
            admin_rev: 0,
            equip: [0; EQUIP_SLOTS],
            pack: [0; PACK_SLOTS],
            quick: [(0, 0); QUICK_SLOTS],
            drank: (-1000.0, 0),
            asked_drink: [0; QUICK_SLOTS],

            bags: Vec::new(),
            prestige: [0; lw_shared::class::STAT_COUNT],
            luck: (0, 0.0),
            food: (0, 0, 0.0),
            insured: Vec::new(),
            ids: [0; EQUIP_SLOTS + PACK_SLOTS],
            market_history: Vec::new(),
            elixirs: [0; lw_shared::class::STAT_COUNT],
            inv_seen: false,
            fell_for_good: false,
            trade: None,
            barter: None,
            barter_ended: None,
            barter_asks: Vec::new(),
            portals: Vec::new(),
            realm: [0; lw_protocol::REALM_BYTES],
            lairs: Vec::new(),
            halls: Vec::new(),
            routes: HashMap::new(),
            carved: None,
            dungeon: None,
            live_layout: None,
            places,
            places_got: false,
            place_decor,
            clock: None,
            lead: None,
            serial: 0,
            anchor: (0, 0),
            fire_cd: 0,
            ability_cd: 0,
            channeling: false,
            held: 0,
            last_shot: -1000.0,
            last_cast: -1000.0,
            struck: 16384,
            aim: 0,
            heading: 16384,
            moving: false,
            casts: Vec::new(),
            hurt_at: -1000.0,
            stats: NetStats::default(),
            pets: Default::default(),
            workshop: Default::default(),
            dummies: Default::default(),
            gathering: Default::default(),
            record: Default::default(),
            records: 0,
            journal: Default::default(),
        })
    }

    /// The account's gold for comparisons with prices (`i64`): the wire's `u64` capped, so an
    /// amount past `i64::MAX` never reads as negative (PRR-005 UIA-03: it showed -1 and every
    /// price as unaffordable).
    pub fn gold(&self) -> i64 {
        self.me.gold.min(i64::MAX as u64) as i64
    }

    pub fn alive(&self) -> bool {
        self.me.flags & SELF_DEAD == 0
    }

    pub fn in_lobby(&self) -> bool {
        self.map.in_lobby(self.pos)
    }

    pub fn in_dungeon(&self) -> bool {
        self.map.pocket_at(self.pos).is_some()
    }

    /// Seconds before the next teleport (R home, or to a friend): the server counts down
    /// `TELEPORT_COOLDOWN` from the last one. 0 when you can go now.
    pub fn teleport_wait(&self) -> u8 {
        if self.in_lobby() {
            return 0;
        }
        self.me.flags >> SELF_TP_SHIFT
    }

    pub fn dex(&self) -> u16 {
        self.me.stats[3] as u16
    }

    /// Status effects on this character, as the last snapshot had them.
    pub fn smask(&self) -> u64 {
        self.me.status | self.fixture_status
    }

    fn speed(&self) -> Fx {
        let m = self.smask();
        lw_shared::form::speed(self.tune.move_speed(status::move_speed(move_speed(status::spd(self.me.stats[2] as u16, m)), m)), self.form())
    }

    /// The form this character is in, as the last snapshot had it.
    pub fn form(&self) -> Option<&lw_shared::form::FormDef> {
        self.content.form(self.me.form)
    }

    /// Dexterity and rate of fire after Berserk and Dazed.
    fn fire_q8(&self, rate_pct: u32) -> u16 {
        let (dex, rate) = status::fire(self.dex(), rate_pct, self.smask());
        lw_shared::form::fire_period(self.tune.fire_period(self.class, fire_period_q8(dex, rate)), self.form())
    }

    /// Ticks between this character's attacks.
    pub fn fire_period(&self) -> f64 {
        self.fire_q8(item::fire_spec(self.class, self.equip[0]).rate_pct) as f64 / 256.0
    }

    /// The delayed timeline: the server tick other entities are drawn at.
    pub fn past_tick(&self, now: f64) -> f64 {
        self.clock.map_or(0.0, |c| (now - c) / TICK_SECS - DELAY)
    }

    /// The server tick the newest input lands on.
    fn landing_tick(&self) -> f64 {
        self.lead.unwrap_or(0.0) + self.ticks as f64
    }

    /// The present timeline: the server tick that matches where you are drawn right now,
    /// which is between the previous input's result and the newest one's.
    pub fn present_tick(&self, alpha: f64) -> f64 {
        self.landing_tick() - 1.0 + alpha
    }

    /// Is this other player one of yours (a friend or clan member)? They are drawn solid like
    /// you instead of at the "other players" opacity, and show their health bar by default.
    pub fn ally(&self, id: u16) -> bool {
        self.friend(id) || self.clanmate(id)
    }

    /// Is this character a friend of yours?
    pub fn friend(&self, id: u16) -> bool {
        self.names.get(&id).is_some_and(|n| self.friends.iter().any(|f| f.name.eq_ignore_ascii_case(n)))
    }

    /// Is this character in your clan (not you)?
    pub fn clanmate(&self, id: u16) -> bool {
        id != self.id && self.names.get(&id).is_some_and(|n| self.clan.members.iter().any(|(m, _)| m.name.eq_ignore_ascii_case(n)))
    }

    /// Is the player called `name` on this account's ignore list?
    pub fn is_ignored(&self, name: &str) -> bool {
        self.ignored.iter().any(|n| n.eq_ignore_ascii_case(name))
    }

    /// The realm place (prefab site, an index into `map.pois`) the player stands in, out in a
    /// realm: what the live editor changes there (EDIT-009).
    pub fn place_here(&self) -> Option<usize> {
        if self.map.pocket_at(self.pos).is_some() || self.in_lobby() {
            return None;
        }
        self.map.site_of_tile(self.pos.x >> lw_shared::fx::FX_SHIFT, self.pos.y >> lw_shared::fx::FX_SHIFT, &self.places)
    }

    pub fn me_at(&self, alpha: f64) -> (f32, f32) {
        let a = alpha as f32;
        (
            tiles_f(self.prev.x) + (tiles_f(self.pos.x) - tiles_f(self.prev.x)) * a + self.nudge.0,
            tiles_f(self.prev.y) + (tiles_f(self.pos.y) - tiles_f(self.prev.y)) * a + self.nudge.1,
        )
    }

    /// The bag underfoot, if any: the nearest of yours within reach.
    pub fn bag_here(&self) -> Option<&Bag> {
        let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
        self.bags.iter().filter(|b| (b.x - x).hypot(b.y - y) <= 2.0).min_by(|a, b| (a.x - x).hypot(a.y - y).total_cmp(&(b.x - x).hypot(b.y - y)))
    }

    /// The instance this character is inside, if any.
    /// Realm `k`'s state from the server: flags (1 up, 2 shut), population, elites slain,
    /// elites that collapse it, seconds to collapse, Abyss gates open.
    /// Is lair `k`'s boss alive (true until the server has said).
    pub fn lair_alive(&self, k: usize) -> bool {
        self.lairs.is_empty() || self.lairs.get(k / 8).is_some_and(|b| b & 1 << (k % 8) != 0)
    }

    pub fn realm_state(&self, k: usize) -> [u8; lw_protocol::REALM_STATE] {
        let mut out = [0; lw_protocol::REALM_STATE];
        out.copy_from_slice(&self.realm[k * lw_protocol::REALM_STATE..(k + 1) * lw_protocol::REALM_STATE]);
        out
    }

    /// The name of the realm you are in (or the first, elsewhere).
    pub fn realm_here(&self) -> &str {
        &self.realm_names[self.map.realm_of(self.pos).unwrap_or(0)]
    }

    pub fn inside(&self) -> Option<usize> {
        self.map.pocket_at(self.pos)
    }

    /// The boss whose health bar shows across the top: the world event's boss when it is in
    /// sight, otherwise any other boss in sight.
    pub fn boss_bar(&self) -> Option<EntityRec> {
        let bosses = || self.ents.iter().filter(|(id, _)| **id & MONSTER_BIT != 0).map(|(id, e)| EntityRec { id: *id, x: 0, y: 0, bits: e.bits, ext: e.ext }).filter(|r| self.content.monster(r.kind()).boss);
        let ev = &self.journal.event;
        bosses().find(|r| ev.active && r.kind() == ev.boss).or_else(|| bosses().next())
    }

    pub fn boss_in_sight(&self) -> bool {
        self.boss_bar().is_some()
    }

    /// How many characters are in Pocket Dim, counting yourself (all of it is in view there).
    pub fn pocket_dim_count(&self) -> usize {
        let others = self.ents.iter().filter(|(&id, e)| id & MONSTER_BIT == 0 && id != self.id && e.count > 0 && {
            let (_, x, y) = e.samples[e.count.min(3) - 1];
            self.map.in_lobby(V2::new((x * ONE as f32) as i32, (y * ONE as f32) as i32))
        });
        others.count() + 1
    }

    /// The instance the player is in (a realm, Pocket Dim, a dungeon): all that is drawn.
    pub fn space(&self) -> lw_shared::terrain::Space {
        self.map.space_at(self.pos)
    }

    /// Dungeons whose monsters may be met soon: the one you are in, and those whose portals
    /// are within `tiles` of you (none at all for a negative `tiles`). Their rosters are built
    /// ahead (`Art::want_dungeon`).
    pub fn dungeons_near(&self, tiles: f32) -> Vec<u8> {
        let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
        let mut out: Vec<u8> = self.portals.iter().filter(|p| (p.x - x).hypot(p.y - y) <= tiles).map(|p| p.dungeon).collect();
        if let Some(d) = self.inside().and(self.dungeon).filter(|_| tiles >= 0.0) {
            out.push(d);
        }
        out
    }

    fn portal_in_reach(&self) -> Option<&Portal> {
        let (x, y, reach) = (tiles_f(self.pos.x), tiles_f(self.pos.y), tiles_f(dungeon::PORTAL_REACH));
        self.portals.iter().find(|p| (p.x - x).hypot(p.y - y) <= reach)
    }

    /// What stepping through here would do, if there is anything to step through.
    pub fn portal_here(&self) -> Option<Here> {
        if self.in_lobby() {
            // A dungeon opened here with a key comes first; otherwise the realm portals.
            if let Some(p) = self.portal_in_reach() {
                return Some(Here::Dungeon { kind: p.dungeon, secs: p.secs, players: p.players });
            }
            return (0..terrain::REALMS).filter(|&k| self.realm_state(k)[0] & 1 != 0 || k == 0).find(|&k| self.pos.dist2(self.map.realm_portal(k)) <= sq(dungeon::PORTAL_REACH)).map(Here::Realm);
        }
        if let Some(slot) = self.inside() {
            // The entrance, or the way out that opened where the boss fell.
            let (x, y, reach) = (tiles_f(self.pos.x), tiles_f(self.pos.y), tiles_f(dungeon::PORTAL_REACH));
            let exit = self.portals.iter().any(|p| p.slot as usize == slot && (p.x - x).hypot(p.y - y) <= reach);
            return (exit || self.pos.dist2(self.map.pockets[slot].entrance) <= sq(dungeon::PORTAL_REACH)).then_some(Here::Exit);
        }
        self.portal_in_reach().map(|p| Here::Dungeon { kind: p.dungeon, secs: p.secs, players: p.players })
    }

    /// Seconds left on an Elixir of Fortune, counted down since the server last said.
    /// The food eaten and its seconds left, if any.
    pub fn fed(&self, now: f64) -> Option<(&'static item::Food, u32)> {
        let left = (self.food.1 as f64 - (now - self.food.2)).max(0.0).ceil() as u32;
        item::FOODS.get((self.food.0 as usize).wrapping_sub(1)).filter(|_| left > 0).map(|f| (f, left))
    }

    pub fn luck_left(&self, now: f64) -> u32 {
        (self.luck.0 as f64 - (now - self.luck.1)).max(0.0).ceil() as u32
    }


    // ---- Messages from the server ---------------------------------------------------------

    pub fn on_message(&mut self, b: &[u8], arrival: f64) {
        match b.first() {
            Some(&S_SNAP) => self.on_snapshot(b, arrival),
            Some(&S_REFUSED) => self.kicked = b.get(1).copied(),
            Some(&S_INV) if b.len() > INV_HEAD => {
                let gear = |at: usize| u64::from_le_bytes(b[at..at + 8].try_into().unwrap());
                self.equip = std::array::from_fn(|i| gear(1 + 8 * i));
                self.pack = std::array::from_fn(|i| gear(1 + 8 * (EQUIP_SLOTS + i)));
                let q = 1 + 8 * (EQUIP_SLOTS + PACK_SLOTS);
                // A kind this client does not know shows as an empty slot.
                let quick: [(u8, u8); QUICK_SLOTS] = std::array::from_fn(|k| if b[q + 2 * k] < item::QUICK_KINDS { (b[q + 2 * k], b[q + 2 * k + 1]) } else { (0, 0) });
                // One fewer in a stack soon after asking to drink: it was drunk. (A Potion of
                // Recall shows as the warp it makes, not as a drink.)
                for k in 0..QUICK_SLOTS {
                    if quick[k].1 + 1 == self.quick[k].1 && self.ticks.saturating_sub(self.asked_drink[k]) < 45 && self.quick[k].0 != item::RECALL_KIND {
                        let kind = self.quick[k].0 as usize & 3;
                        self.drank = (arrival, kind as u8);
                        let color = crate::vfx::DRINK_COLORS[kind];
                        self.vfx.push(crate::vfx::Vfx::on_me(crate::vfx::VfxKind::Sparkle(color), arrival));
                        crate::audio::sip();
                    }
                }
                self.quick = quick;
                // After the bags, the prestige picks (none from an older server).
                let tail = INV_HEAD + 1 + b[INV_HEAD] as usize * BAG_BYTES;
                if let Some(p) = b.get(tail..tail + lw_shared::class::STAT_COUNT) {
                    self.prestige.copy_from_slice(p);
                }
                // Then the elixirs drunk.
                let n = lw_shared::class::STAT_COUNT;
                if let Some(e) = b.get(tail + n..tail + 2 * n) {
                    // One more drunk than before (not the first inventory): a sip.
                    let had: u32 = self.elixirs.iter().map(|&x| x as u32).sum();
                    if self.inv_seen && e.iter().map(|&x| x as u32).sum::<u32>() > had {
                        crate::audio::sip();
                    }
                    self.elixirs.copy_from_slice(e);
                }
                // Then the Elixir of Fortune's seconds and the insured items.
                let at = tail + 2 * n;
                if let Some(l) = b.get(at..at + 2) {
                    let secs = u16::from_le_bytes([l[0], l[1]]);
                    // More time than was left: one was just drunk.
                    let left = self.luck.0 as f64 - (arrival - self.luck.1);
                    if self.inv_seen && secs as f64 > left + 30.0 {
                        crate::audio::sip();
                    }
                    self.luck = (secs, arrival);
                }
                let count = b.get(at + 2).copied().unwrap_or(0) as usize;
                self.insured = b.get(at + 3..at + 3 + 8 * count).map_or(Vec::new(), |r| r.chunks_exact(8).map(|c| u64::from_le_bytes(c.try_into().unwrap())).collect());
                if let Some(f) = b.get(at + 3 + 8 * count..at + 6 + 8 * count) {
                    self.food = (f[0], u16::from_le_bytes([f[1], f[2]]), arrival);
                }
                if let Some(&m) = b.get(at + 6 + 8 * count) {
                    (self.soft, self.mode_swapped) = (m & 1 != 0, m & 2 != 0);
                }
                // Then the instance ids of the worn and pack slots (none from an older server).
                let ids_at = at + 7 + 8 * count;
                self.ids = match b.get(ids_at..ids_at + 8 * (EQUIP_SLOTS + PACK_SLOTS)) {
                    Some(r) => std::array::from_fn(|k| u64::from_le_bytes(r[8 * k..8 * k + 8].try_into().unwrap())),
                    None => [0; EQUIP_SLOTS + PACK_SLOTS],
                };
                self.inv_seen = true;
                self.bags = b[INV_HEAD + 1..]
                    .chunks_exact(BAG_BYTES)
                    .take(b[INV_HEAD] as usize)
                    .map(|r| Bag { x: u32_at(r, 0) as f32 / 16.0, y: u32_at(r, 4) as f32 / 16.0, items: std::array::from_fn(|i| u64::from_le_bytes(r[8 + 8 * i..16 + 8 * i].try_into().unwrap())) })
                    .collect();
            }
            Some(&lw_protocol::S_LAYOUT) => {
                if let Some((slot, seed, id, lines)) = lw_protocol::decode_layout(b) {
                    let edits: Result<Vec<_>, _> = lines.iter().map(|l| lw_shared::layout::Edit::from_line(l)).collect();
                    if let Ok(edits) = edits {
                        let o = lw_shared::layout::Overlay { dungeon: id, edits };
                        // Inside it now: lay it at once, as the server just did.
                        if let (Some((s, sd)), Some(kind)) = (self.carved, self.dungeon) {
                            if (s, sd) == (slot, seed) {
                                self.map.carve_with(slot as usize, seed as u64, self.content.dungeon(kind).style, Some(&o));
                                self.reopen_gates(slot as usize);
                            }
                        }
                        self.live_layout = Some((slot, seed, o));
                    }
                }
            }
            Some(&lw_protocol::S_PLACE) => {
                if let Some((def, lines)) = lw_protocol::decode_place(b) {
                    self.places_got = true;
                    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                    if let Some(next) = self.content.pois.get(def as usize).and_then(|base| lw_shared::layout::read_place_lines(base, &lines).ok()) {
                        if self.places[def as usize] != next {
                            self.places[def as usize] = next;
                            self.map.relay_place(def, &self.places[def as usize]);
                            self.place_decor = self.map.place_decor(&self.places);
                        }
                    }
                }
            }
            Some(&S_MARKET_HISTORY) => {
                if let Some(h) = lw_protocol::MarketHistory::decode(b) {
                    self.market_history = h.fills;
                }
            }
            Some(&S_BARTER) => {
                if let Some(st) = BarterState::decode(b) {
                    if st.open {
                        self.barter_asks.retain(|a| a.0 != st.partner);
                        self.barter = Some(st);
                    } else if self.barter.take().is_some() {
                        self.barter_ended = Some((st.ended, st.partner, arrival));
                        if let Some(text) = crate::barter::Barter::ended_text(self) {
                            self.chat.push(crate::chat::Line { name: String::new(), class: 0, text, at: arrival, kind: lw_protocol::chat::KIND_NOTICE, id: lw_protocol::chat::NOBODY });
                        }
                    }
                }
            }
            Some(&S_TRADE) => {
                if let Some(st) = TradeState::decode(b) {
                    self.trade = Some(st);
                }
            }
            Some(&lw_protocol::dev::S_LIVE) => {
                let live = lw_shared::live::Live::from_text(&String::from_utf8_lossy(&b[1..]));
                self.tune = live.tune;
                if live.edits != self.live_edits {
                    self.content = Arc::new(live.apply(&self.base_content));
                    self.live_edits = live.edits;
                    self.content_rev = self.content_rev.wrapping_add(1);
                }
            }
            Some(&S_REALMS) if b.len() >= REALMS_HEAD => {
                // A realm was rebuilt: its new island is made on the side, then put in place.
                self.camps = camps_of(&b[REALMS_HEAD..]);
                for k in 0..terrain::REALMS {
                    let seed = u64::from_le_bytes(b[1 + 8 * k..9 + 8 * k].try_into().unwrap_or_default());
                    if seed != self.map.realm_seeds[k] && !self.islands.iter().any(|(j, _)| *j == k) {
                        let (tx, rx) = std::sync::mpsc::channel();
                        let (island, places) = (self.map.island, self.places.clone());
                        std::thread::spawn(move || {
                            let _ = tx.send(Terrain::island(seed, island, &places));
                        });
                        self.islands.push((k, rx));
                    }
                }
            }
            Some(&S_PORTALS) if b.len() >= 2 => {
                let old = std::mem::take(&mut self.portals);
                self.portals = b[2..]
                    .chunks_exact(PORTAL_BYTES)
                    .take(b[1] as usize)
                    .map(|r| Portal { x: u32_at(r, 0) as f32 / 16.0, y: u32_at(r, 4) as f32 / 16.0, dungeon: r[8], secs: r[9], slot: r[10], players: r[11], seed: u32_at(r, 12) })
                    .collect();
                self.routes.extend(self.portals.iter().map(|p| (p.slot, (p.seed, p.dungeon))));
                let at = 2 + b[1] as usize * PORTAL_BYTES;
                if let Some(r) = b.get(at..at + lw_protocol::REALM_BYTES) {
                    self.realm.copy_from_slice(r);
                    let rest = &b[at + lw_protocol::REALM_BYTES..];
                    let n = rest.first().map_or(0, |&n| n as usize).min(rest.len().saturating_sub(1));
                    self.halls = rest.get(1..1 + n).unwrap_or(&[]).to_vec();
                    // The lair bitmap comes only when it changed (protocol 141): keep the last.
                    if rest.len() > 1 + n {
                        self.lairs = rest[1 + n..].to_vec();
                    }
                    // The hall gate of the dungeon we are in, as the server has it now.
                    if let Some((slot, _)) = self.carved {
                        self.reopen_gates(slot as usize);
                    }
                    // The Abyss gates its bosses' deaths have opened (or a new Abyss's shut).
                    for k in 0..terrain::REALMS {
                        let open = self.realm_state(k)[5];
                        for gate in 0..2 {
                            self.map.set_gate(k, gate, open >> gate & 1 != 0);
                        }
                    }
                    let realms = std::array::from_fn(|k| {
                        let st = self.realm_state(k);
                        (st[0] & 2 == 0 && st[4] == 0, k == 0 || st[0] & 1 != 0)
                    });
                    let inside = self.inside();
                    self.gates.update(&self.content, &old, &self.portals, inside, realms, arrival);
                }
            }
            Some(&lw_protocol::chat::S_CHAT) => {
                if let Some(l) = lw_protocol::chat::decode_line(b) {
                    // A server announcement goes across the top of the view, not into chat.
                    if l.kind == lw_protocol::chat::KIND_ANNOUNCE {
                        self.restart.announce(l.text, arrival);
                        return;
                    }
                    // Ignored players say nothing, to you.
                    if l.kind != lw_protocol::chat::KIND_NOTICE && l.kind != lw_protocol::chat::KIND_TO && self.is_ignored(&l.name) {
                        return;
                    }
                    if l.kind == lw_protocol::chat::KIND_TRADE {
                        self.barter_asks.retain(|a| a.0 != l.id);
                        self.barter_asks.push((l.id, l.name.clone(), arrival));
                    }
                    self.chat.push(crate::chat::Line { name: l.name, class: l.class, text: l.text, at: arrival, kind: l.kind, id: l.id });
                    if self.chat.len() > crate::chat::KEEP {
                        self.chat.remove(0);
                    }
                }
            }
            Some(&lw_protocol::restart::S_RESTART) => self.restart.on_message(b, arrival),
            Some(&lw_protocol::admin::S_ADMIN) => {
                if let Some(p) = lw_protocol::admin::Panel::decode(b) {
                    self.admin = Some(p);
                    self.admin_rev += 1;
                }
            }
            Some(&lw_protocol::chat::S_IGNORES) => {
                if let Some(list) = lw_protocol::chat::decode_ignores(b) {
                    self.ignored = list;
                }
            }
            Some(&lw_protocol::chat::S_NAMES) => {
                if let Some(list) = lw_protocol::chat::decode_names(b) {
                    self.names = list.into_iter().collect();
                }
            }
            Some(&lw_protocol::chat::S_TITLES) => {
                if let Some(list) = lw_protocol::chat::decode_titles(b) {
                    self.titles = list.into_iter().map(|(id, t, m)| (id, (t, m))).collect();
                }
            }
            Some(&lw_protocol::chat::S_MATES) => {
                if let Some((wait, reached, list)) = lw_protocol::chat::decode_mates(b) {
                    (self.tp_ready_at, self.waystones) = (arrival + wait as f64, reached);
                    use lw_protocol::chat::near_tile;
                    let (ax, ay) = (self.anchor.0 >> FX_SHIFT, self.anchor.1 >> FX_SHIFT);
                    self.mates = list.into_iter().map(|m| (m.id, near_tile(m.x, ax) as f32 + 0.5, near_tile(m.y, ay) as f32 + 0.5, m.flags)).collect();
                }
            }
            Some(&lw_protocol::chat::S_CLAN) => {
                if let Some(v) = lw_protocol::chat::ClanView::decode(b) {
                    // A new invite is said in chat, so it is not missed.
                    for inv in v.invites.iter().filter(|i| !self.clan.invites.contains(i)) {
                        let text = format!("You are invited to join the clan {inv}. Social > Clan to answer.");
                        self.chat.push(crate::chat::Line { name: String::new(), class: 0, text, at: arrival, kind: lw_protocol::chat::KIND_NOTICE, id: lw_protocol::chat::NOBODY });
                    }
                    self.clan = v;
                }
            }
            Some(&lw_protocol::chat::S_FRIENDS) => {
                if let Some(list) = lw_protocol::chat::decode_friends(b) {
                    self.friends = list;
                }
            }
            Some(&S_WORKSHOP) => {
                if let Some(text) = self.workshop.on_message(b, arrival) {
                    let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
                    self.floats.push(Float { x, y, text, color: 0x9DFF7A, at: arrival, small: false });
                }
                self.journal.egg_top = Some(self.workshop.eggs.guaranteed_top);
            }
            Some(&S_DPS) => self.dummies.on_message(b, arrival),
            Some(&S_LEGACY) => {
                if let Some(l) = lw_shared::legacy::Legacy::decode(b) {
                    self.record = l;
                    self.records += 1;
                }
            }
            Some(&S_GATHER) => {
                if let Some((text, color)) = self.gathering.on_message(b, arrival, &self.map) {
                    let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
                    self.floats.push(Float { x, y, text, color, at: arrival, small: false });
                }
            }
            Some(&S_JOURNEY) => {
                if let Some(text) = self.journal.on_message(b, arrival) {
                    let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
                    self.floats.push(Float { x, y, text, color: 0xFFD36A, at: arrival, small: false });
                }
            }
            Some(&S_PETBOOK) | Some(&S_PETS) => {
                let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
                for (text, color) in self.pets.on_message(b, arrival) {
                    self.floats.push(Float { x, y, text, color, at: arrival, small: false });
                }
            }
            _ => {}
        }
    }

    /// Standing by the Pet Sitter or her incubator in the hideout: where eggs are bought,
    /// hatched and pets trained.
    pub fn at_sitter(&self) -> bool {
        lw_shared::pet::at_pets(&self.map, self.pos)
    }

    fn on_snapshot(&mut self, b: &[u8], arrival: f64) {
        let Some((tick, me, _, volleys)) = read_snap_head(b) else { return };
        let t = tick as f64;
        self.serial += 1;
        self.stats.snapshots += 1;
        if self.stats.last_arrival > 0.0 {
            self.stats.last_gap_ms = ((arrival - self.stats.last_arrival) * 1000.0) as f32;
            if self.stats.snapshots > 30 {
                self.stats.worst_gap_ms = self.stats.worst_gap_ms.max(self.stats.last_gap_ms);
            }
        }
        self.stats.last_arrival = arrival;

        // Server time: the earliest a tick has ever arrived, relative to its number, is the
        // best estimate of zero delay. It creeps later very slowly so clock drift is followed.
        let candidate = arrival - t * TICK_SECS;
        self.clock = Some(self.clock.map_or(candidate, |c| (c + 0.0002).min(candidate)));

        self.reconcile(&me, arrival);

        // The tick the newest input lands on: one input a tick after the acknowledged one.
        let ahead = self.seq.wrapping_sub(me.ack).min(30) as f64;
        let target = t + ahead - self.ticks as f64;
        self.lead = Some(match self.lead {
            Some(l) if (l - target).abs() < 4.0 => l + (target - l) * 0.1,
            _ => target,
        });

        // Records' positions are read nearest the server's own record of where we stand.
        self.anchor = (me.x, me.y);

        // Entity records, cell by cell.
        let mut keyed: Vec<(u8, u8)> = Vec::new();
        let segs = b.get(SNAP_HEAD).copied().unwrap_or(0);
        let mut at = SNAP_HEAD + 1;
        for _ in 0..segs {
            if b.len() < at + SEG_HEAD {
                return;
            }
            let (cell, flags) = ((b[at], b[at + 1]), b[at + 2]);
            let n = u16::from_le_bytes([b[at + 3], b[at + 4]]) as usize;
            at += SEG_HEAD;
            if b.len() < at + n * ENTITY_BYTES {
                return;
            }
            for rec in b[at..at + n * ENTITY_BYTES].chunks_exact(ENTITY_BYTES) {
                self.on_entity(read_entity(rec), cell, t, arrival);
            }
            self.stats.records += n as u64;
            at += n * ENTITY_BYTES;
            if flags & SEG_KEY != 0 && flags & SEG_PARTIAL == 0 {
                keyed.push(cell);
            }
        }
        // A keyframe lists everything in its cell: whatever it did not list has gone.
        if !keyed.is_empty() {
            let serial = self.serial;
            self.ents.retain(|_, e| e.seen == serial || !keyed.contains(&e.cell));
            self.devices.retain(|_, e| e.seen == serial || !keyed.contains(&e.cell));
        }
        // And anything far outside the area the server sends is forgotten.
        let (mx, my) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
        self.ents.retain(|_, e| (e.samples[2].1 - mx).abs() < 30.0 && (e.samples[2].2 - my).abs() < 30.0);
        self.devices.retain(|_, e| (e.samples[2].1 - mx).abs() < 30.0 && (e.samples[2].2 - my).abs() < 30.0);

        // Protocol 122: after the volleys, the statuses others can see on what is near.
        let marks_at = (at + volleys * VOLLEY_BYTES).min(b.len());
        self.marks = read_marks(&b[marks_at..]).into_iter().collect();
        for rec in b[at.min(b.len())..].chunks_exact(VOLLEY_BYTES).take(volleys) {
            let v = VolleyMsg::decode(rec);
            let (wx, wy) = (near16(v.x, self.anchor.0), near16(v.y, self.anchor.1));
            let (x, y) = (wx as f32 / 16.0, wy as f32 / 16.0);
            let hostile = v.flags & VF_HOSTILE != 0;
            // An ability this client already drew when the key was pressed.
            self.pets.on_volley(x, y, v.flags, v.base, arrival);
            if !hostile && v.who == self.class + 1 && v.flags & (VF_PET | VF_DEVICE) == 0 {
                if let Some(i) = self.casts.iter().position(|c| (c.1 - x).abs() < 1.5 && (c.2 - y).abs() < 1.5) {
                    self.casts.swap_remove(i);
                    continue;
                }
            }
            // An enemy's volley is also its attack: whoever stands where it came from swings.
            if hostile {
                let near = self.ents.iter_mut().filter(|(id, _)| **id & MONSTER_BIT != 0).map(|(_, e)| ((e.samples[2].1 - x).hypot(e.samples[2].2 - y), e)).filter(|(d, _)| *d < 1.5).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, e)) = near {
                    e.last_shot = t - v.age as f64;
                }
            }
            self.vols.push(Vol {
                origin: V2::new(wx << 8, wy << 8),
                start: t - v.age as f64,
                base: v.base,
                spread: v.spread,
                count: v.count,
                shot: v.shot,
                flags: v.flags,
                live: if v.count >= 64 { !0 } else { (1u64 << v.count) - 1 },
                delayed: !hostile,
                mine: false,
                // Not an enemy's, and not yours (your abilities were matched to your casts
                // above; your pet shoots from where you stand).
                other: !hostile && (v.flags & VF_PET == 0 || (x - tiles_f(self.pos.x)).hypot(y - tiles_f(self.pos.y)) > 1.5),
                flashed: false,
                struck: 0,
            });
        }
        self.casts.retain(|c| arrival - c.0 < 1.5);
    }

    /// Compare the server's answer with what was predicted, and replay what it has not seen.
    fn reconcile(&mut self, me: &SelfState, now: f64) {
        let before = self.me;
        let first = !self.have_state;
        if first {
            self.settled_at = now;
        }
        self.me = *me;
        self.have_state = true;
        self.class = me.class;
        // A level gained: a pillar of light, and the news over your head.
        if !first && me.level > before.level && me.class == before.class {
            self.vfx.push(crate::vfx::Vfx::on_me(crate::vfx::VfxKind::Burst(crate::props::HEAVENS_FURY), now));
            self.floats.push(Float { x: tiles_f(me.x), y: tiles_f(me.y), text: format!("Level {}!", me.level), color: 0xFFE066, at: now, small: false });
        }
        // A status landing on you: its name, small, over your head (each new one a little
        // higher, so two at once do not overlap).
        if !first {
            let fresh = me.status & !before.status;
            let mut n = 0;
            for st in (0..lw_shared::status::COUNT as u8).filter(|&s| fresh >> s & 1 != 0 && s != lw_shared::status::INVINCIBLE) {
                let col = if lw_shared::status::positive(st) { 0x9DFF7A } else { 0xFF5A4A };
                self.floats.push(Float { x: tiles_f(me.x), y: tiles_f(me.y), text: lw_shared::status::NAMES[st as usize].to_string(), color: col, at: now + n as f64 * 0.25, small: true });
                n += 1;
            }
        }
        let dead = me.flags & SELF_DEAD != 0;
        while self.pending.front().is_some_and(|p| me.ack.wrapping_sub(p.0) < 32768) {
            self.pending.pop_front();
        }
        let speed = self.speed();
        let mut p = V2::new(me.x, me.y);
        // Arriving in an instance: its map does not exist here until now. It is generated
        // from the seed its portal carried, the same way the server generated it on opening.
        if let Some(slot) = self.map.pocket_at(p) {
            let route = self.routes.get(&(slot as u8)).copied();
            if let Some((seed, kind)) = route.filter(|&(seed, _)| self.carved != Some((slot as u8, seed))) {
                let live = self.live_layout.as_ref().filter(|(s, sd, _)| (*s as usize, *sd) == (slot, seed)).map(|(_, _, o)| o);
                self.map.carve_with(slot, seed as u64, self.content.dungeon(kind).style, live.or(self.content.layout(kind)));
                self.reopen_gates(slot);
                (self.carved, self.dungeon) = (Some((slot as u8, seed)), Some(kind));
            }
        }
        if !dead {
            for &(_, mv) in &self.pending {
                p = walk_step(p, status::steer(mv, self.smask()), speed, &self.map);
            }
        }
        if p != self.pos {
            let (ex, ey) = (tiles_f(self.pos.x) - tiles_f(p.x), tiles_f(self.pos.y) - tiles_f(p.y));
            let err = ex.hypot(ey);
            // Dying, respawning, portals, recalling and the first snapshot move the character
            // on purpose: those are not mispredictions, and nothing glides across the map.
            // A step of your own (a blink or dash, within your class's reach) moves you on
            // purpose too, but stays where you are: no beam, nothing forgotten (S58 part 3).
            let (reach, dash) = step_reach(self.class);
            let stepped = !first && !dead && !self.was_dead && reach > 0.0 && err >= 3.0 && err <= reach + 1.5;
            if stepped {
                let (ox, oy) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
                step_fx(&mut self.vfx, dash, (ox, oy), (tiles_f(p.x), tiles_f(p.y)), now);
            }
            let moved_on_purpose = first || dead || self.was_dead || err >= 3.0 || stepped;
            if !moved_on_purpose {
                self.stats.corrections += 1;
                self.stats.worst_error = self.stats.worst_error.max(err);
                self.nudge = (self.nudge.0 + ex, self.nudge.1 + ey);
            }
            self.prev = V2::new(self.prev.x + p.x - self.pos.x, self.prev.y + p.y - self.pos.y);
            self.pos = p;
            if moved_on_purpose && err >= 3.0 && !first && !dead && !self.was_dead && !stepped {
                // A portal or a recall: a beam lifts you away and sets you down.
                use crate::vfx::{Vfx, VfxKind};
                let (ox, oy) = (tiles_f(self.pos.x) + ex, tiles_f(self.pos.y) + ey);
                self.vfx.push(Vfx::new(VfxKind::WarpOut, ox, oy, now));
                self.vfx.push(Vfx::new(VfxKind::WarpIn, tiles_f(p.x), tiles_f(p.y), now));
            }
            if moved_on_purpose {
                self.prev = p;
                self.nudge = (0.0, 0.0);
                if err >= 3.0 && !stepped {
                    self.vols.clear();
                    self.ents.clear();
                    self.devices.clear();
                }
                self.settled_at = now;
            }
        }
        if !first {
            let (x, y) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
            let delta = me.hp as i32 - before.hp as i32;
            if dead && !self.was_dead {
                // A Permadeath character's death is for good (Austin, 2026-12-13): the server
                // starts it again at level 1. A Softcore one keeps worn gear and level (NPE-01).
                self.fell_for_good = !self.soft;
                self.corpses.push(Corpse { x, y, skin: self.content.class_skins[self.class as usize % lw_shared::class::CLASS_COUNT] as usize, heading: self.heading, at: now });
            } else if delta < 0 && !dead {
                self.hurt_at = now;
                self.floats.push(Float { x, y, text: format!("{delta}"), color: 0xFF6A4A, at: now, small: false });
            } else if delta >= 12 && !self.was_dead && me.level == before.level && me.max_hp == before.max_hp {
                self.floats.push(Float { x, y, text: format!("+{delta}"), color: 0x9DFF7A, at: now, small: false });
            }
            if dead != self.was_dead && !dead {
                self.vfx.push(crate::vfx::Vfx::new(crate::vfx::VfxKind::WarpIn, x, y, now));
            }
            // A status taking hold on you, or a change of form: a burst of its own (S58 part 3,
            // the abilities that drew nothing when cast).
            if !dead {
                use crate::props::{FX_BERSERK, FX_HASTE, FX_POWER, FX_FORM, FX_VANISH};
                use crate::vfx::{Vfx, VfxKind};
                let gained = me.status & !before.status;
                for (st, fx) in [(status::SPEEDY, FX_HASTE), (status::INVISIBLE, FX_VANISH), (status::DAMAGING, FX_POWER), (status::BERSERK, FX_BERSERK)] {
                    if gained & 1 << st != 0 {
                        self.vfx.push(Vfx::on_me(VfxKind::Burst(fx), now));
                    }
                }
                if me.form != before.form {
                    self.vfx.push(Vfx::on_me(VfxKind::Burst(FX_FORM), now));
                }
                // Invisible (Austin 2026-12-16): you show faintly, and kick up dust that stays
                // behind you as you move.
                if me.status & 1 << status::INVISIBLE != 0 && self.moving && self.ticks % 5 == 0 {
                    self.vfx.push(Vfx::new(VfxKind::Burst(crate::props::FX_DUST), tiles_f(self.pos.x), tiles_f(self.pos.y), now));
                }
            }
        }
        self.was_dead = dead;
    }

    fn on_entity(&mut self, r: EntityRec, cell: (u8, u8), tick: f64, now: f64) {
        if r.id == self.id {
            return;
        }
        let (wx, wy) = (near16(r.x, self.anchor.0), near16(r.y, self.anchor.1));
        let (x, y) = (wx as f32 / 16.0, wy as f32 / 16.0);
        if r.is_device() {
            // A device is no player and no monster: it only stands (or flies) and is drawn.
            if r.hp31() == 0 {
                // Gone (run out or destroyed): what it leaves, a puff or a wreck (S58 part 3).
                // One that goes off shows its explosion instead.
                if let Some(e) = self.devices.remove(&r.id) {
                    let kind = EntityRec { bits: e.bits, ext: e.ext, ..r }.kind();
                    if self.content.device(kind).burst.is_none() {
                        self.vfx.push(crate::vfx::Vfx::new(crate::vfx::VfxKind::Gone(kind), x, y, now));
                    }
                }
                return;
            }
            let serial = self.serial;
            let e = self.devices.entry(r.id).or_insert_with(|| Ent { bits: r.bits, ext: r.ext, samples: [(tick, x, y); 3], count: 1, cell, seen: serial, last_shot: tick, hit_at: -1000.0, heading: 16384, moving: false });
            e.push(tick, x, y);
            if r.hp31() < (EntityRec { bits: e.bits, ext: e.ext, ..r }).hp31() {
                e.hit_at = now;
            }
            (e.cell, e.seen, e.bits, e.ext) = (cell, serial, r.bits, r.ext);
            return;
        }
        if r.hp31() == 0 {
            // A player who went away alive (a portal, the hideout, a recall, logging out):
            // the beam lifts them away. No corpse: only a death leaves one.
            if r.gone_away() {
                if self.ents.remove(&r.id).is_some() {
                    self.vfx.push(crate::vfx::Vfx::new(crate::vfx::VfxKind::WarpOut, x, y, now));
                }
                return;
            }
            if let Some(e) = self.ents.remove(&r.id) {
                let old = EntityRec { bits: e.bits, ext: e.ext, ..r };
                let (skin, heading) = if r.is_monster() { (self.content.monster(old.kind()).skin, old.facing()) } else { (self.content.class_skins[old.class() as usize % lw_shared::class::CLASS_COUNT], e.heading) };
                if r.is_monster() && self.slain.len() < 64 {
                    self.slain.push(old.kind());
                }
                self.corpses.push(Corpse { x, y, skin: skin as usize, heading, at: now });
            }
            return;
        }
        // Another player stepping through a portal or recalling: a beam where they were and
        // where they are. One who appears close by, out of nowhere, has just arrived (through
        // a portal, out of the hideout, respawning): walking in, they would show at the edge
        // of the view. Not just after we moved ourselves: then everyone here is new to us.
        if !r.is_monster() {
            use crate::vfx::{Vfx, VfxKind};
            if let Some(e) = self.ents.get(&r.id) {
                let (ox, oy) = (e.samples[2].1, e.samples[2].2);
                let jump = (x - ox).hypot(y - oy);
                let (reach, dash) = step_reach(r.class());
                if reach > 0.0 && jump > 2.5 && jump <= reach + 1.5 {
                    // A step (the Witch's, the Samurai's dash): where it starts and ends.
                    step_fx(&mut self.vfx, dash, (ox, oy), (x, y), now);
                } else if (x - ox).abs() + (y - oy).abs() > 6.0 {
                    self.vfx.push(Vfx::new(VfxKind::WarpOut, ox, oy, now));
                    self.vfx.push(Vfx::new(VfxKind::WarpIn, x, y, now));
                }
            } else if now - self.settled_at > 1.0 {
                let (mx, my) = (tiles_f(self.pos.x), tiles_f(self.pos.y));
                if (x - mx).hypot(y - my) < ARRIVE_NEAR {
                    self.vfx.push(Vfx::new(VfxKind::WarpIn, x, y, now));
                }
            }
        }
        let serial = self.serial;
        let e = self.ents.entry(r.id).or_insert_with(|| Ent {
            bits: r.bits,
            ext: r.ext,
            samples: [(tick, x, y); 3],
            count: 1,
            cell,
            seen: serial,
            last_shot: -1000.0,
            hit_at: -1000.0,
            heading: 16384,
            moving: false,
        });
        e.push(tick, x, y);
        (e.cell, e.seen) = (cell, serial);
        let old = EntityRec { bits: e.bits, ext: e.ext, ..r };
        e.bits = r.bits;
        e.ext = r.ext;
        if r.hp31() < old.hp31() {
            e.hit_at = now;
        }
        if !r.is_monster() && r.shots() != old.shots() {
            // Its attack counter moved: draw the volley, from where and when it was fired.
            e.last_shot = tick;
            // Another player standing still keeps facing where they attacked.
            if !e.moving {
                e.heading = r.aim();
            }
            let w = &class(r.class()).weapon;
            self.vols.push(Vol {
                origin: V2::new(wx << 8, wy << 8),
                start: tick,
                base: r.aim(),
                spread: w.spread,
                count: w.shots,
                shot: w.shot_in(&self.content),
                flags: self.content.shot(w.shot_in(&self.content)).pierce as u8 * VF_PIERCE,
                live: (1u64 << w.shots) - 1,
                delayed: true,
                mine: false,
                other: true,
                flashed: false,
                struck: 0,
            });
        }
    }

    /// The first quick slot holding this consumable kind.
    pub fn quick_slot_of(&self, kind: u8) -> Option<usize> {
        self.quick.iter().position(|q| q.1 > 0 && q.0 == kind)
    }

    // ---- The local tick ---------------------------------------------------------------------

    /// One simulation tick: send one input, and predict what the server will do with it.
    pub fn tick(&mut self, c: Controls, link: &mut Link) -> bool {
        self.ticks += 1;
        let alive = self.alive() && self.have_state;
        self.seq = self.seq.wrapping_add(1);
        let mut msg = InputMsg { seq: self.seq, flags: 0, mv: 0, aim: c.aim, reach: c.reach };
        if alive {
            if let Some(mv) = c.mv {
                msg.flags |= IN_MOVE;
                msg.mv = mv;
            }
            msg.flags |= c.fire as u8 * IN_FIRE | c.ability as u8 * IN_ABILITY;
            for (&on, bit) in c.quick.iter().zip([IN_POTION, IN_MANA, IN_FURY, IN_WARD]) {
                msg.flags |= on as u8 * bit;
            }
            for (k, asked) in c.quick.into_iter().enumerate() {
                if asked {
                    self.asked_drink[k] = self.ticks;
                }
            }
        }
        let mut b = Vec::with_capacity(INPUT_BYTES);
        msg.encode(&mut b);
        self.stats.inputs += 1;
        let sent = link.send(&b);

        let mv = (msg.flags & IN_MOVE != 0).then_some(msg.mv);
        self.pending.push_back((self.seq, mv));
        if self.pending.len() > 120 {
            self.pending.pop_front();
        }
        self.prev = self.pos;
        self.aim = c.aim;
        self.moving = mv.is_some();
        // Moving faces the way you go; standing after an attack or ability (or during one)
        // faces where it was aimed, and keeps facing there once you stop.
        if let Some(mv) = mv {
            self.heading = mv;
        } else if self.ticks as f64 - self.last_shot.max(self.last_cast) < 15.0 {
            self.heading = self.struck;
        }
        if !alive {
            return sent;
        }
        self.pos = walk_step(self.pos, status::steer(mv, self.smask()), self.speed(), &self.map);

        // The same attack and ability timing the server runs, so they show the instant they
        // are pressed. These bullets are for the eye: the server alone decides what was hit.
        let safe = self.in_lobby();
        let now_tick = self.landing_tick();
        self.fire_cd = self.fire_cd.saturating_sub(256);
        self.ability_cd = self.ability_cd.saturating_sub(1);
        if c.fire && self.fire_cd < 256 && !safe && self.equip[0] != 0 && status::can_fire(self.smask()) {
            let w = lw_shared::class::wielded(self.class, self.equip[0]);
            let spec = item::fire_spec(self.class, self.equip[0]);
            self.fire_cd += self.fire_q8(spec.rate_pct);
            self.last_shot = self.ticks as f64;
            self.struck = c.aim;
            // Your own attacks only: nobody else's ever make a sound.
            // Its own shot's sound (weapons with their own projectile look have their own slot),
            // else the family's. Austin: the Paladin, Archer and Hunter sound like the Riot
            // Officer whatever they wield.
            let own = w.shot_in(&self.content);
            if matches!(self.class, PALADIN | ARCHER | HUNTER) {
                let riot = &self.content.shot(class(RIOT).weapon.shot_in(&self.content)).id;
                crate::audio::attack(riot, riot);
            } else {
                crate::audio::attack(&self.content.shot(self.content.weapon_shot(self.equip[0], own)).id, &self.content.shot(own).id);
            }
            let far = status::far(((spec.life_pct - 100) / 10).min(VF_FAR_MASK as u32) as u8, self.smask());
            // A weapon with its own pattern fires its own projectile.
            let fired = spec.shot.unwrap_or_else(|| self.content.weapon_shot(self.equip[0], w.shot_in(&self.content)));
            // A form with its own attack is drawn from the server's event, like anyone's.
            if self.form().and_then(|f| f.weapon).is_none() {
            // Another family than the class's own comes back as an event for everyone else's
            // sake: remember this one, so its echo is dropped like a cast's.
            if item::fires_as_event(self.class, self.equip[0]) {
                self.casts.push((self.stats.last_arrival, tiles_f(self.pos.x), tiles_f(self.pos.y)));
            }
            self.vols.push(Vol {
                origin: self.pos,
                start: now_tick,
                base: status::aim(c.aim, self.smask()),
                spread: spec.spread,
                count: spec.shots,
                shot: fired,
                flags: (self.content.shot(fired).pierce || spec.pierce) as u8 * VF_PIERCE | far << VF_FAR_SHIFT,
                live: (1u64 << spec.shots) - 1,
                delayed: false,
                mine: true,
                other: false,
                flashed: false,
                struck: 0,
            });
            }
        }
        let a = item::worn_ability(self.class, self.equip[1]);
        let (cost, cooldown) = self.tune.ability_cost(item::ability_cost(self.class, self.equip[1]));
        lw_shared::class::channel_step(c.ability, &mut self.channeling, &mut self.ability_cd, cooldown);
        let ready = self.ability_cd == 0 && !safe && self.me.mp >= cost && self.equip[1] != 0 && status::can_cast(self.smask()) && self.form().map_or(true, |f| f.casts);
        if lw_shared::class::charge_step(a, c.ability, ready, &mut self.held).is_some() {
            self.ability_cd = lw_shared::class::cast_wait(a, &mut self.channeling, cooldown);
            self.me.mp -= cost;
            self.last_cast = self.ticks as f64;
            self.struck = c.aim;
            let origin = ability_origin(a, self.pos, c.aim, c.reach);
            self.casts.push((self.stats.last_arrival, tiles_f(origin.x), tiles_f(origin.y)));
            let heal = a.blesses();
            crate::audio::cast((a.shots > 0).then(|| self.content.shot(a.shot_in(&self.content)).id.as_str()));
            self.vols.push(Vol {
                origin,
                start: now_tick,
                base: c.aim,
                spread: ring_spread(a.shots, a.spread),
                count: a.shots,
                shot: a.shot_in(&self.content),
                flags: heal as u8 * VF_HEAL | self.content.shot(a.shot_in(&self.content)).pierce as u8 * VF_PIERCE,
                live: if heal { 0 } else { (1u64 << a.shots) - 1 },
                delayed: false,
                mine: true,
                other: false,
                flashed: false,
                struck: 0,
            });
        }
        sent
    }

    /// Once a frame: age out effects, and stop cosmetic bullets where they visibly hit.
    pub fn frame(&mut self, now: f64, alpha: f64, dt: f32) {
        // New realms built on the side go in as soon as they are ready.
        let mut k = 0;
        while k < self.islands.len() {
            match self.islands[k].1.try_recv() {
                Ok(isl) => {
                    let realm = self.islands.remove(k).0;
                    self.realm_names[realm] = terrain::realm_name(isl.seed);
                    if realm == 0 {
                        self.realm_name = self.realm_names[0].clone();
                    }
                    self.map.install(realm, isl);
                    // A place changed while it was being built: lay it again.
                    if self.places_got {
                        for (i, d) in self.places.iter().enumerate() {
                            self.map.relay_place(i as u8, d);
                        }
                    }
                    self.place_decor = self.map.place_decor(&self.places);
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => k += 1,
                Err(_) => {
                    self.islands.remove(k);
                }
            }
        }
        let fade = (1.0 - dt * 14.0).max(0.0);
        self.nudge = (self.nudge.0 * fade, self.nudge.1 * fade);
        self.corpses.retain(|c| now - c.at < 2.5);
        self.floats.retain(|f| now - f.at < 1.0);
        self.vfx.retain(|v| now - v.at < v.secs());

        let (past, present) = (self.past_tick(now), self.present_tick(alpha));
        let me = self.me_at(alpha);
        let alive = self.alive();
        let monsters: Vec<(u16, f32, f32, f32)> = self
            .ents
            .iter()
            .filter(|(id, _)| **id & MONSTER_BIT != 0)
            .map(|(id, e)| {
                let p = e.at(past);
                (*id, p.0, p.1, tiles_f(self.content.monster(e.kind()).radius()))
            })
            .collect();
        // Other players, for bullets that may hit them (only with PvP on, which it is not).
        let my_id = self.id;
        let players: Vec<(u16, f32, f32)> = self.ents.iter().filter(|(id, _)| **id & MONSTER_BIT == 0 && **id != my_id).map(|(id, e)| {
            let p = e.at(past);
            (*id, p.0, p.1)
        }).collect();
        let mut flashed: Vec<u16> = Vec::new();
        // The hideout's training dummies stop your shots (the server counts what lands).
        let dummies = crate::dummies::places(self);
        let dummy_r = crate::dummies::radius();
        let mut dummy_hits: Vec<(usize, f32, f32)> = Vec::new();
        use crate::vfx::{Vfx, VfxKind};
        let mut sparks: Vec<Vfx> = Vec::new();
        let (map, content) = (&self.map, self.content.clone());
        self.vols.retain_mut(|v| {
            let age = ((if v.delayed { past } else { present }) - v.start) as f32;
            if age > v.life(&content) {
                return false;
            }
            if age <= 0.0 {
                return true;
            }
            let hostile = v.flags & VF_HOSTILE != 0;
            let def = content.shot(v.shot);
            // A heal (the Paladin's Mend): a holy nova on the ground and light rising.
            if v.flags & VF_HEAL != 0 {
                if !v.flashed && age < 3.0 {
                    v.flashed = true;
                    let (ox, oy) = (tiles_f(v.origin.x), tiles_f(v.origin.y));
                    sparks.push(Vfx::new(VfxKind::Burst(crate::props::HOLY_NOVA), ox, oy, now));
                    sparks.push(Vfx::new(VfxKind::Burst(crate::props::HEAL), ox, oy, now));
                }
                return true;
            }
            let radius = tiles_f(def.radius());
            // A grenade going off where it lands, whoever threw it.
            if !v.flashed && def.id == "frag-shard" {
                v.flashed = true;
                if age < 3.0 {
                    sparks.push(Vfx::new(VfxKind::Burst(crate::props::GRENADE_BLAST), tiles_f(v.origin.x), tiles_f(v.origin.y), now));
                }
            }
            // The attack leaving its owner: a muzzle flash for guns, a spell's cast for spells.
            if !v.flashed {
                v.flashed = true;
                // Other players' attacks only flash at a gun's muzzle, to keep crowds readable.
                if !hostile && age < 3.0 && (!v.other || def.id.ends_with("-round")) {
                    let (ox, oy) = (tiles_f(v.origin.x), tiles_f(v.origin.y));
                    let kind = match def.id.as_str() {
                        id if id.ends_with("-round") => Some(VfxKind::Muzzle(def.color, v.base)),
                        "shield-wave" => Some(VfxKind::Burst(crate::props::HOLY_SHIELD)),
                        "spell-spark" => Some(VfxKind::Burst(crate::props::DARK_BURST)),
                        // A spell's cast by its element; a swing or an arrow is its own art.
                        _ => crate::fxpick::cast(def).map(VfxKind::Burst),
                    };
                    if let Some(kind) = kind {
                        sparks.push(Vfx::new(kind, ox, oy, now));
                    }
                }
            }
            // A beam is a line, not bullets: nothing to stop. It stays for its life.
            if matches!(def.path, lw_shared::shot::Path::Beam { .. }) {
                return true;
            }
            for i in 0..v.count.min(64) {
                if v.live & 1 << i == 0 {
                    continue;
                }
                let (bx, by) = v.bullet(def, i, age);
                let was = v.live;
                if !def.passes_cover && map.tile(bx as i32, by as i32) == terrain::WALL {
                    v.live &= !(1 << i);
                } else if hostile {
                    // Enemy bullets pierce (the kernel hurts each character once): they fly on.
                } else if let Some(m) = monsters.iter().find(|m| (bx - m.1).hypot(by - m.2) < radius + m.3) {
                    if v.mine {
                        flashed.push(m.0);
                    }
                    if v.flags & VF_PIERCE == 0 {
                        v.live &= !(1 << i);
                    } else if v.struck & 1 << i == 0 && !v.other {
                        v.struck |= 1 << i;
                        sparks.push(Vfx::new(VfxKind::Burst(crate::fxpick::impact(def)), bx, by, now));
                    }
                } else if let Some(&(k, dx, dy)) = dummies.iter().find(|d| v.mine && v.flags & VF_HEAL == 0 && (bx - d.1).hypot(by - d.2) < radius + dummy_r) {
                    v.live &= !(1 << i);
                    dummy_hits.push((k, dx - tiles_f(v.origin.x), dy - tiles_f(v.origin.y)));
                } else if lw_shared::class::PVP_ENABLED {
                    let near = |x: f32, y: f32| (bx - x).hypot(by - y) < radius + lw_shared::class::CHAR_HIT_TILES;
                    if v.mine {
                        if let Some(p) = players.iter().find(|p| near(p.1, p.2)) {
                            flashed.push(p.0);
                            v.live &= !(1 << i);
                        }
                    } else if (alive && near(me.0, me.1)) || players.iter().any(|p| near(p.1, p.2)) {
                        v.live &= !(1 << i);
                    }
                }
                // It stopped against something: sparks where it struck. Enemy bullets only
                // spark on you, so a screen full of them stays readable.
                if v.live != was && (if hostile { (bx - me.0).hypot(by - me.1) < 1.5 } else { !v.other }) {
                    // Holy bolts land as a smite: a cross of light.
                    let kind = if def.id == "wand-bolt" { VfxKind::Burst(crate::props::SMITE) } else { VfxKind::Burst(crate::fxpick::impact(def)) };
                    sparks.push(Vfx::new(kind, bx, by, now));
                }
            }
            v.live != 0 || age < 1.0
        });
        self.vfx.extend(sparks);
        for (k, dx, dy) in dummy_hits {
            self.dummies.struck(k, dx, dy, now);
        }
        for id in flashed {
            if let Some(e) = self.ents.get_mut(&id) {
                e.hit_at = now;
            }
        }
    }

    pub fn trade_req(&mut self, link: &mut Link, req: &TradeReq) {
        let mut out = Vec::with_capacity(TRADE_BYTES);
        req.encode(&mut out);
        link.send(&out);
    }

    pub fn action(&mut self, link: &mut Link, kind: u8, a: u8, b: u8) {
        link.send(&[C_ACTION, kind, a, b, 0]);
    }
}

/// A little-endian u32 at `at` in a record already cut to size.
fn u32_at(r: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([r[at], r[at + 1], r[at + 2], r[at + 3]])
}

impl Game {
    /// How much harder Inspired shots hit in this world (GPL-05): the server's `--inspired-dmg`
    /// from the second crafting byte, else the live knob; the kernel's own rule.
    pub fn inspired_pct(&self) -> i32 {
        self.workshop.econ.inspired_pct(self.tune.get(lw_shared::tune::INSPIRED_DMG))
    }
}

#[cfg(test)]
impl Game {
    /// A game as a small test server's welcome starts it, with nothing heard since.
    pub fn for_test(class: u8) -> Game {
        let content = Arc::new(Content::shipped());
        let mut w = vec![S_WELCOME, PROTOCOL];
        w.extend_from_slice(&1u16.to_le_bytes());
        w.push(30);
        w.extend_from_slice(&160u16.to_le_bytes());
        w.extend_from_slice(&16u16.to_le_bytes());
        w.push(class);
        w.extend_from_slice(&7u64.to_le_bytes());
        w.extend_from_slice(&0u16.to_le_bytes());
        w.extend_from_slice(&content.hash.to_le_bytes());
        assert_eq!(w.len(), WELCOME_HEAD);
        Game::new(&w, "test", content).expect("a test game")
    }
}

#[cfg(test)]
mod death_tests {
    use super::*;

    /// NPE-01: only a Permadeath character's death is "for good"; a Softcore death shows the
    /// Softcore screen.
    fn dies(soft: bool) -> bool {
        let mut g = Game::for_test(2);
        g.soft = soft;
        let mut me = SelfState { hp: 100, max_hp: 100, level: 5, class: 2, ..Default::default() };
        g.reconcile(&me, 0.0);
        me.flags |= SELF_DEAD;
        me.hp = 0;
        g.reconcile(&me, 1.0);
        g.fell_for_good
    }

    #[test]
    fn softcore_death_is_not_for_good() {
        assert!(!dies(true));
        assert!(dies(false));
    }
}

/// How far a class's steps reach, in tiles (the longest blink of its ability and styles), and
/// whether they are dashes (a blade's, the Sheath) rather than magic steps. 0: it has none.
pub fn step_reach(class: u8) -> (f32, bool) {
    use lw_shared::class::{ABILITY_STYLES, CLASSES, CLASS_COUNT, STYLES};
    let c = class as usize % CLASS_COUNT;
    let mut m = CLASSES[c].ability.blink;
    for s in 0..STYLES {
        m = m.max(ABILITY_STYLES[c][s].blink);
    }
    (m as f32 / lw_shared::fx::ONE as f32, CLASSES[c].ability.item == "Sheath")
}

/// A step's look: a magic step fades out where it starts and in where it ends; a dash kicks
/// up dust and ends in a rush of air.
fn step_fx(vfx: &mut Vec<crate::vfx::Vfx>, dash: bool, from: (f32, f32), to: (f32, f32), now: f64) {
    use crate::props::{FX_BLINK_IN, FX_BLINK_OUT, FX_DASH, FX_DASH_IN};
    use crate::vfx::{Vfx, VfxKind};
    let (a, b) = if dash { (FX_DASH, FX_DASH_IN) } else { (FX_BLINK_OUT, FX_BLINK_IN) };
    vfx.push(Vfx::new(VfxKind::Burst(a), from.0, from.1, now));
    vfx.push(Vfx::new(VfxKind::Burst(b), to.0, to.1, now));
}
