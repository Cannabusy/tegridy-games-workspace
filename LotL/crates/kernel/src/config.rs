//! Balance values and tuning constants live here, not in code.

use crate::fx::{tenths, tiles, Fx, ONE};

pub use crate::class::{MAX_LEVEL, MAX_WEAPON, TICK_HZ};

pub const fn secs(s: u32) -> u32 {
    s * TICK_HZ
}

// Items --------------------------------------------------------------------------------------
pub const ITEM_COUNT: usize = 4;
pub const HERB: usize = 0;
pub const ORE: usize = 1;
pub const ESSENCE: usize = 2;
pub const POTION: usize = 3;
pub const ITEM_NAMES: [&str; ITEM_COUNT] = ["herb", "ore", "essence", "potion"];

/// Monster tiers: one per danger ring.
pub const MAX_TIER: u8 = crate::terrain::RINGS as u8;

// World geometry -----------------------------------------------------------------------------
/// The safe zone is the lobby: see `lw_shared::terrain`.
pub const TOWN_RADIUS: Fx = crate::terrain::LOBBY_RADIUS + ONE;
/// What a client is sent, and therefore all a resident may perceive.
pub const VIEW_RADIUS: Fx = tiles(14);
/// How far out a resident tracks hostile bullets.
pub const DANGER_RADIUS: Fx = tiles(6);

// Characters ---------------------------------------------------------------------------------
// Speed, rate of fire, damage and range come from stats and class: see `lw_shared::class`.
/// The hit circle around a character's position, which is the middle of its body.
pub const CHAR_RADIUS: Fx = crate::class::CHAR_HIT_X100 * ONE / 100;
pub const POTION_CD: u16 = 150;
pub use crate::class::{POTION_HEAL_PCT, POTION_MANA_PCT, TINCTURE_SECS};
pub const RESPAWN: u32 = secs(6);
/// After any teleport (home, or to a friend or clan member) the next waits this long: against
/// hopping about, not against danger (Austin, 2026-12-14). The client shows it counting down.
pub const TELEPORT_COOLDOWN: u32 = secs(crate::class::TELEPORT_COOLDOWN_SECS);
/// Players fight one on one: after a player hits another, both are locked to each other
/// this long, and nobody else can hit either of them.
pub const PVP_LOCK: u32 = secs(10);
/// New characters start with no gold (Austin, 2026-12-13: gold comes from luck and the grind).
pub const START_GOLD: i64 = 0;
/// What a resident (bot) starts with: nothing (directive P121 §14, approved correction,
/// 2026-12-16). Residents only gain gold from their own loot and their Market sales; older
/// residents keep the purse they were given (no balance is deleted).
pub const RESIDENT_GOLD: i64 = 0;
/// Gold every player gets once a day for logging in. Residents get none (P121 §14).
pub const DAILY_GOLD: i64 = 25 * crate::town::GOLD_SCALE;
/// The Market's buy limits count over this many ticks: four hours (`town::buy_limit`).
pub const BUY_WINDOW: i64 = secs(4 * 3600) as i64;
/// A player away this long has their Market offers paused until they come back.
pub const OFFERS_PAUSE_AFTER: i64 = secs(3 * 86_400) as i64;
/// How often guide prices drift with demand and stock.
pub const GUIDE_DRIFT_EVERY: u64 = secs(300) as u64;
pub const START_POTIONS: u32 = 5;

// Monsters -----------------------------------------------------------------------------------
pub const MON_RADIUS: Fx = tenths(6);
pub const MON_SPEED: Fx = ONE / 15;
pub const AGGRO: Fx = tiles(9);
pub const LEASH: Fx = tiles(16);
pub const MON_RESPAWN: u32 = secs(20);
/// A monster never appears where a player could see it: not within this of any visitor.
/// (Players are sent what is within `VIEW_RADIUS`; the margin covers a few seconds of walking.)
pub const SPAWN_HIDE: Fx = tiles(18);
/// A respawn that finds no hidden spot tries again this much later.
pub const SPAWN_RETRY: u32 = secs(1);
/// Monsters that roam the danger rings, per square tile of land in a ring (per million).
pub const ROAMERS_PER_MTILE: u32 = 4200;
/// An idle roamer strolls to a new spot about this often.
pub const STROLL_EVERY: u32 = secs(7);
/// Monsters re-plan their way (sight line, path) this often.
pub const PATH_EVERY: u32 = 8;
/// At most this many path searches a tick, so a crowd behind a wall cannot stall the world.
pub const PATHS_PER_TICK: u32 = 48;
/// Drop chance per kill in percent for (herb, ore, essence), by tier. About a quarter of what
/// it once was (Austin, 2026-12-10: materials dropped too often): roughly one kill in five
/// leaves something.
/// Rings 11-20 (2026-12-14) carry on the slope: less ore, more essence. The table itself is
/// `loot::RINGS` (2026-12-15), with every other per-ring loot chance.
pub const DROPS: [(u32, u32, u32); MAX_TIER as usize] = crate::loot::MATERIALS;
pub const HERBS_PER_POTION: u32 = 3;

/// Boss materials (Austin, 2026-12-13), on top of the ordinary roll above, until ore veins and
/// pickaxes exist: every boss leaves a handful of each material its ring drops, more the further
/// out it lives, and from `JACKPOT_TIER` out, once in `JACKPOT_ODDS` kills, a big stack of one
/// (ore most often): `10 + 4 x tier`, so 50 ore from a ring 10 boss. Essence, worth six times
/// ore, comes in half stacks. A world event's boss hits it twice as often; the Abyss's last
/// boss four times as often (once in five) and doubles it. Each looter rolls their own.
pub const JACKPOT_TIER: u8 = 3;
pub const JACKPOT_ODDS: u32 = 20;

/// Herb, ore and essence a boss of `tier` leaves one looter, from roll `r`. `event` as in
/// `KillLoot` (0 none, 1 world event, 2 holiday); `final_boss` the Abyss's throne.
pub fn boss_materials(tier: u8, event: u8, final_boss: bool, r: u64) -> [u32; 3] {
    use crate::rng::{below, mix};
    let t = tier.clamp(1, MAX_TIER);
    let (h, o, e) = DROPS[t as usize - 1];
    let pcts = [h, o, e];
    let mut out = [0u32; 3];
    let mut rr = r;
    for m in 0..3 {
        rr = mix(rr ^ (m as u64 + 1));
        // About pct x (tier + 2) / 15, give or take half: ring 1 two herbs and an ore, ring 10
        // about ten ore and fifteen essence.
        let base = (pcts[m] * (t as u32 + 2) + 7) / 15;
        out[m] = base * (50 + below(rr, 101)) / 100;
    }
    if t >= JACKPOT_TIER {
        let odds = if final_boss { JACKPOT_ODDS / 4 } else if event > 0 { JACKPOT_ODDS / 2 } else { JACKPOT_ODDS };
        if below(mix(r ^ 0x1AC4), odds.max(1)) == 0 {
            // Which material: weighted by how often this ring drops each, ore counted double.
            let w = [h, o * 2, e];
            let mut pick = below(mix(r ^ 0x1AC5), w.iter().sum::<u32>().max(1));
            let m = (0..3).find(|&m| if pick < w[m] { true } else { pick -= w[m]; false }).unwrap_or(1);
            let mut n = 10 + 4 * t as u32;
            if m == 2 {
                n /= 2;
            }
            if final_boss {
                n *= 2;
            }
            out[m] += n;
        }
    }
    out
}

/// Gold dropped by a monster of this tier: the main faucet.
pub fn monster_gold(tier: u8) -> i64 {
    10 + 20 * tier as i64
}

/// Up to tier 5 health grows with the square of the tier; past it, by 150 a tier (was 300: Austin found
/// ring 7+ near impossible solo at level 20), so the outer rings are tougher without turning into sponges.
pub fn monster_hp(tier: u8) -> i32 {
    let t = tier as i32;
    if t <= 5 { 50 + 40 * t * t } else { 1050 + 150 * (t - 5) }
}

/// Damage of one monster bullet, before the target's Defence.
/// Past danger 10 it climbs half as fast (3 a level, not 6): Defence is taken off each bullet
/// whole, so the old slope made danger 20 hit a plated character four times as hard as danger
/// 10, and real-damage runs (`tests/dungeon_runs.rs`) had full parties dead in ten seconds.
pub fn monster_dmg(tier: u8) -> i32 {
    let t = tier as i32;
    if t <= 5 {
        10 + 9 * t
    } else if t <= 10 {
        55 + 6 * (t - 5)
    } else {
        85 + 3 * (t - 10)
    }
}

/// Monsters have Defence too: it blunts weapons that fire many light shots.
pub fn monster_def(tier: u8) -> i32 {
    let t = tier as i32;
    if t <= 5 { 3 * (t - 1) } else { 12 + (t - 5) }
}

pub fn monster_fire_cd(tier: u8) -> u16 {
    45 - 3 * tier.min(10) as u16
}

/// Experience to go from `level` to the next. Austin (2026-12-11) found 10 x level squared far
/// too fast (residents' best reached 20 in 7 minutes, most in 15-20): now three times that, so
/// the quickest take about 20 minutes and most well over half an hour
/// (`level_pace_report` in kernel tests measures it).
pub fn xp_need(level: u16) -> u32 {
    30 * level as u32 * level as u32
}

/// Experience for a kill of this tier, before the enemy's reward percentage. Was 8 x tier
/// squared.
pub fn xp_per_kill(tier: u8) -> u32 {
    let t = tier as u32;
    if t <= 5 { 30 * t * t } else { 750 + 200 * (t - 5) }
}

/// Monsters keep this far apart (centre to centre, at least): they spread around a target
/// instead of piling into one sprite.
pub const MON_SPACING: Fx = tenths(9);

/// Level a character should have before hunting a tier.
/// Tiers 1-5 open up every 4 levels; the outer five every level from 17 to the cap of 20.
pub fn tier_level(tier: u8) -> u16 {
    let t = tier as u16;
    if t <= 5 { 4 * (t - 1) + 1 } else { (12 + t).min(MAX_LEVEL) }
}

/// Cost of the next weapon upgrade as (ore, essence, gold fee).
pub fn upgrade_cost(weapon: u8) -> (u32, u32, i64) {
    let w = weapon as u32;
    (6 * (w + 1), 2 * w, 250 * crate::town::GOLD_SCALE * ((w + 1) * (w + 1)) as i64)
}

// Economy ------------------------------------------------------------------------------------
pub const TAX_PCT: i64 = 2;
pub const ORDER_TTL: u32 = secs(600);

// Residents ----------------------------------------------------------------------------------
pub const TACTICAL_EVERY: u32 = 15; // 2 Hz
pub const WIND_DOWN_DEADLINE: u32 = secs(120);
/// A resident back from a break is not picked for another one for this long.
pub const REST_GRACE: u32 = secs(300);
pub const VISITOR_CAP_PCT: u32 = 70;
/// Residents keep at least this far from other characters (centre to centre) instead of
/// standing inside one another.
pub const PERSONAL_SPACE: Fx = tenths(10);

// Roll purposes: one number per kind of decision, so rolls never collide.
/// The most adds one monster has out at once, and how long (ticks) they outlast its fight.
pub const MAX_ADDS: usize = 24;
pub const ADDS_LINGER: u16 = 90;
pub const P_CAMP: u32 = 100;
pub const P_LOOT: u32 = 200;
pub const P_SPAWN: u32 = 300;
pub const P_PICK: u32 = 400;
pub const P_DODGE: u32 = 500;
pub const P_AIM: u32 = 501;
pub const P_STRAFE: u32 = 502;
pub const P_PRICE: u32 = 600;
pub const P_SEAT: u32 = 700;
pub const P_VISIT: u32 = 800;
pub const P_IDLE: u32 = 900;
pub const P_DMG: u32 = 1000;
pub const P_CAST: u32 = 1100;
pub const P_LAND: u32 = 1200;
pub const P_GEAR: u32 = 1300;
pub const P_DETOUR: u32 = 1400;
/// Whether a drunk potion is kept (`set::FX_POTION_SAVE`, Alchemist).
pub const P_POTION: u32 = 1500;

/// How long a loot bag lies on the ground: a minute, two for the best colours (orange, red,
/// white; `item::bag_lasts_long`). Taking from or adding to a bag does not reset it.
/// Loot bag lifetimes (Austin, 2026-12-13): brown 2 minutes, every other colour 5.
pub const BAG_TTL: u32 = secs(120);
pub const BAG_TTL_LONG: u32 = secs(300);
/// The most bags one character has on the ground; past it the one nearest its end gives way.
/// It was 6 (Austin, 2026-12-13: bags vanished seconds after he walked past them: every kill
/// at a new spot makes a bag, so the seventh kill took the first bag away).
pub const BAGS_PER_OWNER: usize = 30;

/// Shared loot (Austin, 2026-12-12): everyone who dealt at least this share of an enemy's
/// health, and is still near it when it dies, rolls its whole loot table for themselves, into
/// their own bag. The killer always rolls. Dealing more past the line does not raise the odds.
pub const LOOT_SHARE_PCT: i32 = 5;
/// Support counts too (Austin, 2026-12-14): health given back to others, buffs and cleanses
/// on others, debuffs laid on enemies by a device, and objectives set right are points; a
/// character near a kill with `SUPPORT_LOOT` points earned in the last `SUPPORT_SECS` rolls
/// its loot as a damage dealer would. (Minion and turret damage is its owner's damage.)
pub const SUPPORT_LOOT: u32 = 100;
pub const SUPPORT_SECS: u32 = 20;
/// Points: `SUPPORT_HEAL` for each hundredth of someone else's full health actually given
/// back (a quarter of a health bar is the line); these for each other character buffed or
/// cleansed and each enemy debuffed; and for an objective set right (which also makes its
/// boss's loot the helper's, whenever it dies).
pub const SUPPORT_HEAL: u32 = 4;
pub const SUPPORT_BUFF: u32 = 25;
pub const SUPPORT_DEBUFF: u32 = 15;
pub const SUPPORT_OBJECTIVE: u32 = 100;
/// How near (in tiles) a helper must be to an enemy when it dies to share its loot or XP.
pub const SHARE_RANGE: Fx = tiles(16);
/// Shared XP: the killer gets the whole kill's XP; everyone else who hurt it, or stood within
/// `XP_NEAR_RANGE` tiles of it, gets this percent.
pub const XP_SHARE_PCT: u32 = 50;
pub const XP_NEAR_RANGE: Fx = tiles(12);

/// The realm's side is this many tiles per square root of the seat count.
/// The realm closes once this many of its elites (lair bosses) have fallen since it opened:
/// a warning, `CLOSE_WARNING_SECS` to get ready, then every player in it is dragged into the
/// legendary dungeon (the Abyssal Throne). It stays shut until that is over, at most
/// `REALM_SHUT_SECS`.
pub const ELITES_TO_CLOSE: u32 = 90;
/// Only elites from this ring out count toward a collapse: the easy ones near the glade don't.
pub const ELITE_RING: u8 = 2;
/// Residents take on a boss lair in parties of this many to `PARTY_MAX` (Austin, 2026-12-10):
/// the director gathers residents hunting near a living boss, and they go in together.
pub const PARTY_MIN: usize = 5;
pub const PARTY_MAX: usize = 10;
/// How far from a lair the director looks for residents to party up, and how long a party
/// waits for enough of itself to gather before it gives up.
pub const PARTY_REACH: i32 = 48;
pub const PARTY_WAIT_SECS: u32 = 150;
/// A dungeon boss fights whoever is within this of its home on either axis: its arena. Every
/// dungeon hall fits inside it (checked in `dens`); it was 14 tiles, narrower than the
/// stronghold and keep halls, then 16 until the halls grew (DUNG-015, 2026-12-18).
pub const DUNGEON_ROOM_HALF: Fx = tiles(lw_shared::dens::BOSS_HALL_HALF) + ONE / 2;
/// The Abyss's arenas did not grow with the dungeon halls: its bosses keep the 16-tile room.
pub const ABYSS_ROOM_HALF: Fx = tiles(16) + ONE / 2;

/// The room a boss of `pocket` guards (255: a realm lair; below `REALMS`: the Abyss).
pub fn room_half(pocket: u8) -> Fx {
    if pocket == 255 {
        lw_shared::terrain::LAIR_HALF
    } else if (pocket as usize) < lw_shared::terrain::REALMS {
        ABYSS_ROOM_HALF
    } else {
        DUNGEON_ROOM_HALF
    }
}
/// A boss guarding a room (lair or dungeon hall) keeps its target until the player is this far
/// outside the room: stepping into a doorway or onto the wall line is not leaving (Austin,
/// 2026-12-13). It still never walks out of the room itself.
pub const BOSS_LEASH_SLACK: Fx = tiles(3);
/// A boss that has lost its target only starts to heal after this long without one, so a
/// player who steps out and straight back in finds it as hurt as they left it.
pub const BOSS_CALM_SECS: u32 = 8;
/// A realm instance holds at most this many (players and residents); the next one opens beside
/// it in Pocket Dim as it fills (Austin, 2026-12-12: 200 per realm, 1000 per world).
pub const REALM_CAP: usize = 200;
/// Residents settle at most this many to a realm, so a realm is half players and bots spread
/// out: 150 residents fill two realms, and the third opens as players fill those.
pub const RESIDENT_SHARE: usize = 75;
/// A second or third realm closes after standing empty this long.
pub const REALM_IDLE_SECS: u32 = 120;
/// Bytes of each realm's state on the wire (`World::realm_status`).
pub const REALM_STATE: usize = 6;
pub const CLOSE_WARNING_SECS: u32 = 30;
pub const REALM_SHUT_SECS: u32 = 900;

/// Monsters idle without a turn where no character is within `WARM_REACH` squares of
/// `WARM_CHUNK` tiles: at least 32 tiles off, well past anyone's screen and any aggro range.
pub const WARM_CHUNK: i32 = 16;
pub const WARM_REACH: i32 = 3;
/// Was 80 with ten danger rings; 160 since the open world went to twenty (Austin,
/// 2026-12-14, Register 3 M3 and M8): each ring as wide as before (about 43 tiles), twice as
/// far out, so a realm has four times the land (1,920 tiles across at 150 seats). Positions
/// no longer limit the map's size (ARCHITECTURE-SPEC.md 4b stages B, C1, D1).
pub const TILES_PER_ROOT_SEAT: i32 = 160;
/// A world's residents: each start picks between `MIN_SEATS` and `MAX_SEATS` at random (Austin,
/// 2026-12-12: 150 to 200 bots). Players get the rest of `WORLD_CAP` (1000; maybe 2000 later):
/// `Seats::free`, at least `FREE_SLOTS`. The first `FREE_SLOTS` players take empty slots;
/// each one after that takes a resident's place (players come first). Each realm is sized
/// for the residents: at 150 seats a 1,920-tile island.
pub const MIN_SEATS: u32 = 150;
pub const MAX_SEATS: u32 = 200;
pub const WORLD_CAP: u32 = 1000;
pub const FREE_SLOTS: u32 = WORLD_CAP - MAX_SEATS;
/// One monster camp per this many square tiles of realm (what the old 24-tile sizing gave).
pub const CAMP_AREA: u32 = 1200;

#[derive(Clone, Copy, Debug)]
pub struct WorldConfig {
    pub seed: u64,
    pub seats: u32,
    pub side_tiles: i32,
    pub camps: u32,
}

impl WorldConfig {
    /// A world sized so that character density stays constant as seats grow. The realm is
    /// roomy: `TILES_PER_ROOT_SEAT` was 24, and camps grow with the land so monsters stay as
    /// thick on the ground as before while the characters spread out more.
    pub fn for_seats(seed: u64, seats: u32) -> Self {
        let side_tiles = (seats.isqrt() as i32 * TILES_PER_ROOT_SEAT).max(160);
        let camps = (side_tiles as u32 * side_tiles as u32 / CAMP_AREA).max(seats * 2 / 3).max(8);
        Self { seed, seats, side_tiles, camps }
    }
}

/// Dungeon monsters and bosses get this much more health (percent of their own) for each
/// character in the dungeon past the first, counting up to `PARTY_HP_MAX` characters, so a
/// party of 5 fights 3.8x the health of one player and the most is 7.3x.
pub const PARTY_HP_PCT: u32 = 70;
pub const PARTY_HP_MAX: usize = 10;
/// How often, in ticks, dungeon health is matched to the party (once a second).
pub const PARTY_HP_EVERY: u32 = 30;

/// How many enemy bullets a character remembers passing through it (`Character::pierced_by`).
pub const PIERCE_MEMORY: usize = 16;
/// How many piercing player volleys a monster remembers passing through it, each with the
/// bullets of it that struck (`Monster::struck_by`): a piercing bullet strikes each monster
/// under it once, however many overlap (bug B1, 2026-12-15). Volleys, not bullets (DR-12,
/// 2026-12-16): a memory of eight bullets overflowed on a big body when several piercing
/// weapons fired into it at once (two bows struck a boss-sized body 2.5 times too often), so
/// bullets struck again. Twenty-four volleys cover eight piercing weapons at full fire rate
/// for the ticks a bullet takes to cross the largest body.
pub const MON_PIERCE_MEMORY: usize = 24;
