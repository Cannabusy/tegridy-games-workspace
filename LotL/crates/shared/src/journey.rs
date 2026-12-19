//! An account's daily missions, its monthly battle pass and its login calendar: the rules
//! both sides read. The server (`kernel::world::journeys`) is the authority: it rolls the
//! missions, counts progress, and pays rewards; the client reads the same tables to show them.
//!
//! The kernel has no clock. Days are whole UTC days since 1970 (`day`), handed to the world by
//! the server; months and seasons are worked out from them here, the same on both sides.
//!
//! Every reward is in the tables at the bottom (`mission_reward`, `BONUS`, `pass_reward`,
//! `CALENDAR`), so prices and payouts can be tuned in one place.

use crate::item::{self, Gear};

// ---- Missions --------------------------------------------------------------------------------

/// Missions a day.
pub const MISSIONS: usize = 3;
/// Swaps of an unfinished mission for another, a day.
pub const REROLLS: u8 = 1;

/// Mission kinds. `target` is what the kind names.
pub const M_NONE: u8 = 0;
/// Kill `need` of the realm's monster kind `target` (an index into the content's enemies).
pub const M_KILL: u8 = 1;
/// Slay `need` of the realm's elites (any lair boss).
pub const M_ELITE: u8 = 2;
/// Bring `need` of crafting material `target` (0 herb, 1 ore, 2 essence) to the Wayfinder.
pub const M_BRING: u8 = 3;
/// Bring one piece of gear (weapon, ability, armour or ring) of tier `target` or better.
pub const M_GEAR: u8 = 4;
/// Clear dungeon `target` (its boss falls while you are inside) `need` times.
pub const M_CLEAR: u8 = 5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mission {
    pub kind: u8,
    pub target: u16,
    pub need: u16,
    pub have: u16,
    /// Its reward has been taken.
    pub claimed: bool,
}

impl Mission {
    pub fn ready(&self) -> bool {
        self.kind != M_NONE && self.have >= self.need && !self.claimed
    }

    /// Turned in at the Wayfinder rather than counted as you play.
    pub fn handed_in(&self) -> bool {
        matches!(self.kind, M_BRING | M_GEAR)
    }
}

/// The level band missions are rolled for: the realm ring (1-10) a character of this level
/// hunts in.
pub fn band(level: u16) -> u8 {
    (1 + (level.max(1) - 1) / 2).clamp(1, 10) as u8
}

// ---- Commands (`Command::Journey`, wire `ACT_JOURNEY`) ----------------------------------------

/// Take a finished mission's reward (`a` = mission). At the Wayfinder.
pub const OP_CLAIM: u8 = 1;
/// Hand in what a bring mission asks for (`a` = mission; `b` = pack slot for gear). At the Wayfinder.
pub const OP_TURN_IN: u8 = 2;
/// Swap an unfinished mission for another (`a` = mission). At the Wayfinder.
pub const OP_REROLL: u8 = 3;
/// The bonus for finishing all three. At the Wayfinder.
pub const OP_BONUS: u8 = 4;
/// Take a battle pass tier's reward (`a` = tier, `b` = 0 free, 1 premium). Anywhere safe.
pub const OP_PASS_CLAIM: u8 = 5;
/// Buy this month's premium pass for `PASS_PRICE` gold. Anywhere safe.
pub const OP_PASS_BUY: u8 = 6;
/// Take reward chest slot `a` into the pack (255: everything that fits), at the reward chest.
pub const OP_CHEST_TAKE: u8 = 7;
/// The highest journey op: the server takes `ACT_JOURNEY + 1 ..= ACT_JOURNEY + OP_LAST`.
pub const OP_LAST: u8 = OP_CHEST_TAKE;

// ---- The battle pass ---------------------------------------------------------------------------

/// Tiers a season (a calendar month).
pub const PASS_TIERS: usize = 30;
/// Pass points per tier.
pub const PASS_STEP: u32 = 500;
/// The premium pass, in gold (burned). Real money comes later with Steam (Austin, 2026-12-12).
pub const PASS_PRICE: i64 = 10_000_000;
/// Pass points: per finished mission, the three-mission bonus, logging in, a dungeon cleared,
/// an elite slain, a world event boss, and a realm kill (up to `PASS_KILL_CAP` a day).
pub const PASS_MISSION: u32 = 100;
pub const PASS_BONUS: u32 = 200;
pub const PASS_LOGIN: u32 = 100;
pub const PASS_CLEAR: u32 = 40;
pub const PASS_ELITE: u32 = 25;
pub const PASS_EVENT: u32 = 300;
pub const PASS_KILL: u32 = 1;
pub const PASS_KILL_CAP: u16 = 150;

/// The tier reached with these points (0 to `PASS_TIERS`).
pub fn pass_tier(points: u32) -> usize {
    ((points / PASS_STEP) as usize).min(PASS_TIERS)
}

// ---- The reward chest (Austin 2026-12-18) ------------------------------------------------------

/// Item rewards (missions, the daily bonus, the pass, the calendar, events) wait here, in a chest
/// beside the bank in the hideout, until the player takes them; they are not thrown into the
/// pack or the bank. Gold still goes straight to the bank. Nothing in it exists yet as an item:
/// it is made (and counted in the ledger) when it is taken out.
pub const CHEST_SLOTS: usize = 24;

/// One chest slot: a base item (a material is `item::material(kind, 1)`) and how many.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChestSlot {
    pub item: Gear,
    pub count: u16,
}

/// Add `n` of `item` to a chest: onto a slot of the same item, else into an empty one.
/// False (and nothing changed) if there is no room.
pub fn chest_add(chest: &mut [ChestSlot; CHEST_SLOTS], item: Gear, n: u32) -> bool {
    if n == 0 || item == 0 {
        return true;
    }
    let mut copy = *chest;
    let mut left = n;
    for s in copy.iter_mut().filter(|s| s.count > 0 && s.item == item) {
        let k = left.min(u16::MAX as u32 - s.count as u32);
        s.count += k as u16;
        left -= k;
    }
    for s in copy.iter_mut().filter(|s| s.count == 0) {
        if left == 0 {
            break;
        }
        let k = left.min(u16::MAX as u32);
        *s = ChestSlot { item, count: k as u16 };
        left -= k;
    }
    if left > 0 {
        return false;
    }
    *chest = copy;
    true
}

/// Would reward `r`'s materials and item fit in `chest`? A key for your level (`KEY_FOR_LEVEL`,
/// picked by the server) is counted as needing a slot of its own.
pub fn chest_room(chest: &[ChestSlot; CHEST_SLOTS], r: &Reward) -> bool {
    let mut copy = *chest;
    let mats = r.mats.iter().enumerate().all(|(k, &n)| chest_add(&mut copy, crate::item::material(k as u8, 1), n as u32));
    mats && match r.item {
        0 => true,
        KEY_FOR_LEVEL => copy.iter().any(|s| s.count == 0),
        item => chest_add(&mut copy, item, r.count.max(1) as u32),
    }
}

/// Close the gaps left by emptied slots, keeping the order.
pub fn chest_compact(chest: &mut [ChestSlot; CHEST_SLOTS]) {
    let full: Vec<ChestSlot> = chest.iter().copied().filter(|s| s.count > 0).collect();
    *chest = [ChestSlot::default(); CHEST_SLOTS];
    chest[..full.len()].copy_from_slice(&full);
}

/// Where the reward chest stands, in tiles from the hideout pocket's corner: beside the bank
/// chest (`town::CHESTS`), far enough apart that their reaches never overlap.
pub const REWARD_CHEST_SPOT: (i32, i32) = (23, 13);
/// How near one must stand to open it: under a tile, so its reach and the bank chest's
/// (`town::STATION_REACH`, three tiles away) never meet.
pub const REWARD_CHEST_REACH: crate::fx::Fx = crate::fx::tenths(9);

pub fn reward_chest(t: &crate::terrain::Terrain) -> crate::fx::V2 {
    let (px, py) = t.pockets[t.hideout_slot()].corner;
    crate::fx::V2::new(crate::fx::tiles(px + REWARD_CHEST_SPOT.0) + crate::fx::ONE / 2, crate::fx::tiles(py + REWARD_CHEST_SPOT.1) + crate::fx::ONE / 2)
}

/// Is `p` in the hideout and in reach of the reward chest?
pub fn at_reward_chest(t: &crate::terrain::Terrain, p: crate::fx::V2) -> bool {
    t.in_hideout(p) && p.dist2(reward_chest(t)) <= crate::fx::sq(REWARD_CHEST_REACH)
}

// ---- One account's state ----------------------------------------------------------------------

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Journey {
    /// Goes up on every change (what the server sends on).
    pub rev: u32,
    /// The day the missions are for (0: none rolled yet).
    pub day: u32,
    pub missions: [Mission; MISSIONS],
    pub rerolls: u8,
    /// The three-mission bonus was taken today.
    pub bonus: bool,
    /// The level band the missions were rolled for.
    pub band: u8,
    /// Pass points from realm kills today.
    pub kill_points: u16,
    /// The month (`month_index`) the pass is for.
    pub season: u32,
    pub points: u32,
    pub premium: bool,
    /// Tiers taken, a bit each (bit 0 = tier 1), on each track.
    pub free: u32,
    pub prem: u32,
    /// The month the calendar is for, days taken in it, and the day last taken.
    pub cal_month: u32,
    pub cal_days: u8,
    pub cal_last: u32,
    /// The reward chest (`CHEST_SLOTS`).
    pub chest: [ChestSlot; CHEST_SLOTS],
}

impl Journey {
    pub fn is_plain(&self) -> bool {
        *self == Journey { rev: self.rev, ..Journey::default() }
    }

    /// All three missions are claimed and the bonus is waiting.
    pub fn bonus_ready(&self) -> bool {
        !self.bonus && self.day != 0 && self.missions.iter().all(|m| m.claimed)
    }

    /// Wire: `S_JOURNEY` body after the message byte.
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.day.to_le_bytes());
        for m in &self.missions {
            out.push(m.kind);
            out.extend_from_slice(&m.target.to_le_bytes());
            out.extend_from_slice(&m.need.to_le_bytes());
            out.extend_from_slice(&m.have.to_le_bytes());
            out.push(m.claimed as u8);
        }
        out.extend_from_slice(&[self.rerolls, self.bonus as u8, self.band]);
        out.extend_from_slice(&self.kill_points.to_le_bytes());
        out.extend_from_slice(&self.season.to_le_bytes());
        out.extend_from_slice(&self.points.to_le_bytes());
        out.push(self.premium as u8);
        out.extend_from_slice(&self.free.to_le_bytes());
        out.extend_from_slice(&self.prem.to_le_bytes());
        out.extend_from_slice(&self.cal_month.to_le_bytes());
        out.push(self.cal_days);
        out.extend_from_slice(&self.cal_last.to_le_bytes());
        // Protocol 141: the reward chest.
        for c in &self.chest {
            out.extend_from_slice(&c.item.to_le_bytes());
            out.extend_from_slice(&c.count.to_le_bytes());
        }
    }

    /// Reads what `encode` wrote; returns it and the bytes used.
    pub fn decode(b: &[u8]) -> Option<(Journey, usize)> {
        let mut r = Reader { b, at: 0 };
        let mut j = Journey { day: r.u32()?, ..Journey::default() };
        for m in j.missions.iter_mut() {
            *m = Mission { kind: r.u8()?, target: r.u16()?, need: r.u16()?, have: r.u16()?, claimed: r.u8()? != 0 };
        }
        j.rerolls = r.u8()?;
        j.bonus = r.u8()? != 0;
        j.band = r.u8()?;
        j.kill_points = r.u16()?;
        j.season = r.u32()?;
        j.points = r.u32()?;
        j.premium = r.u8()? != 0;
        j.free = r.u32()?;
        j.prem = r.u32()?;
        j.cal_month = r.u32()?;
        j.cal_days = r.u8()?;
        j.cal_last = r.u32()?;
        for c in j.chest.iter_mut() {
            *c = ChestSlot { item: r.u64()?, count: r.u16()? };
        }
        Some((j, r.at))
    }

    /// The `journey=` save field (without the name).
    pub fn save(&self) -> String {
        let ms: Vec<String> = self.missions.iter().map(|m| format!("{}:{}:{}:{}:{}", m.kind, m.target, m.need, m.have, m.claimed as u8)).collect();
        // The reward chest, last: `item:count` in hex/decimal, slot by slot, `/` between.
        let chest: Vec<String> = self.chest.iter().filter(|c| c.count > 0).map(|c| format!("{:x}:{}", c.item, c.count)).collect();
        format!(
            "{},{},{},{},{};{};{},{},{},{},{};{},{},{};{}",
            self.day, self.band, self.rerolls, self.bonus as u8, self.kill_points, ms.join("/"), self.season, self.points, self.premium as u8, self.free, self.prem, self.cal_month, self.cal_days, self.cal_last, chest.join("/")
        )
    }

    /// Reads `save`'s text leniently: anything unreadable is left at its default.
    pub fn load(s: &str) -> Journey {
        let mut j = Journey::default();
        let parts: Vec<&str> = s.split(';').collect();
        let nums = |i: usize| -> Vec<u64> { parts.get(i).map(|p| p.split(',').map(|v| v.trim().parse().unwrap_or(0)).collect()).unwrap_or_default() };
        let n = |v: &Vec<u64>, k: usize| v.get(k).copied().unwrap_or(0);
        let a = nums(0);
        (j.day, j.band, j.rerolls, j.bonus, j.kill_points) = (n(&a, 0) as u32, n(&a, 1) as u8, n(&a, 2) as u8, n(&a, 3) != 0, n(&a, 4) as u16);
        for (k, m) in parts.get(1).map(|p| p.split('/').collect::<Vec<_>>()).unwrap_or_default().iter().take(MISSIONS).enumerate() {
            let f: Vec<u64> = m.split(':').map(|v| v.trim().parse().unwrap_or(0)).collect();
            j.missions[k] = Mission { kind: n(&f, 0) as u8, target: n(&f, 1) as u16, need: n(&f, 2) as u16, have: n(&f, 3) as u16, claimed: n(&f, 4) != 0 };
        }
        let p = nums(2);
        (j.season, j.points, j.premium, j.free, j.prem) = (n(&p, 0) as u32, n(&p, 1) as u32, n(&p, 2) != 0, n(&p, 3) as u32, n(&p, 4) as u32);
        let c = nums(3);
        (j.cal_month, j.cal_days, j.cal_last) = (n(&c, 0) as u32, n(&c, 1) as u8, n(&c, 2) as u32);
        // The reward chest (2026-12-18); older saves have none. Unreadable slots are dropped.
        let mut k = 0;
        for e in parts.get(4).map(|p| p.split('/').collect::<Vec<_>>()).unwrap_or_default() {
            let Some((g, n)) = e.split_once(':') else { continue };
            let (Ok(item), Ok(count)) = (u64::from_str_radix(g.trim(), 16), n.trim().parse::<u16>()) else { continue };
            if k < CHEST_SLOTS && item != 0 && count > 0 {
                j.chest[k] = ChestSlot { item, count };
                k += 1;
            }
        }
        j
    }
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let v = self.b.get(self.at..self.at + N)?.try_into().ok()?;
        self.at += N;
        Some(v)
    }
    fn u8(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn u16(&mut self) -> Option<u16> {
        self.take().map(u16::from_le_bytes)
    }
    fn u32(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn u64(&mut self) -> Option<u64> {
        self.take().map(u64::from_le_bytes)
    }
}

// ---- Dates ---------------------------------------------------------------------------------------

/// (year, month 1-12, day of month 1-31) of a day counted from 1970-01-01.
pub fn civil(day: u32) -> (i32, u32, u32) {
    // Howard Hinnant's days-to-civil.
    let z = day as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let y = (yoe + era * 400 + (m <= 2) as i64) as i32;
    (y, m, d)
}

/// A month as one number: year x 12 + month - 1. The pass and the calendar run by it.
pub fn month_index(day: u32) -> u32 {
    let (y, m, _) = civil(day);
    (y.max(0) as u32) * 12 + m - 1
}

pub const MONTH_NAMES: [&str; 12] = ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"];

/// "December 2026" for a `month_index`.
pub fn month_name(index: u32) -> String {
    format!("{} {}", MONTH_NAMES[(index % 12) as usize], index / 12)
}

/// Days left in the month of `day`, counting it.
pub fn days_left_in_month(day: u32) -> u32 {
    let m = month_index(day);
    (day..day + 32).take_while(|&d| month_index(d) == m).count() as u32
}

// ---- Seasons (holiday events) -------------------------------------------------------------------

pub const SEASON_NONE: u8 = 0;
pub const SEASON_FROSTFALL: u8 = 1;
pub const SEASON_HEARTS: u8 = 2;
pub const SEASON_BLOOM: u8 = 3;
pub const SEASON_SUNFIRE: u8 = 4;
pub const SEASON_HOLLOW: u8 = 5;
pub const SEASON_NAMES: [&str; 6] = ["", "Frostfall", "Heartsong", "Bloomtide", "Sunfire", "Hollow Moon"];
/// Each season's colour on the event banner.
pub const SEASON_COLORS: [u32; 6] = [0xE0B85A, 0x9FD8FF, 0xFF7FA8, 0x8FE07A, 0xFFB347, 0xB07CFF];

/// The holiday season on a day, if any: (month, first day) to (month, last day), inclusive.
/// Frostfall runs over the new year.
const SEASONS: [(u8, (u32, u32), (u32, u32)); 6] = [
    (SEASON_FROSTFALL, (12, 10), (12, 31)),
    (SEASON_FROSTFALL, (1, 1), (1, 6)),
    (SEASON_HEARTS, (2, 7), (2, 21)),
    (SEASON_BLOOM, (3, 20), (4, 20)),
    (SEASON_SUNFIRE, (6, 21), (7, 20)),
    (SEASON_HOLLOW, (10, 15), (11, 5)),
];

pub fn season_of(day: u32) -> u8 {
    let (_, m, d) = civil(day);
    SEASONS.iter().find(|(_, from, to)| (m, d) >= *from && (m, d) <= *to).map_or(SEASON_NONE, |s| s.0)
}

// ---- World events -------------------------------------------------------------------------------

/// What everyone is told about the world event: a boss out in a realm, for a while.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EventView {
    pub active: bool,
    /// The boss (content enemy index), its realm, and where it is in tiles.
    pub boss: u16,
    pub realm: u8,
    pub x: u16,
    pub y: u16,
    /// Seconds until it leaves, when active; its health, in percent.
    pub secs_left: u16,
    pub hp_pct: u8,
    /// The holiday season it belongs to (`SEASON_NONE` for an ordinary one).
    pub season: u8,
    /// Seconds until the next one, when none is active.
    pub next_secs: u32,
}

pub const EVENT_BYTES: usize = 16;

impl EventView {
    pub fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.active as u8);
        out.extend_from_slice(&self.boss.to_le_bytes());
        out.push(self.realm);
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.extend_from_slice(&self.secs_left.to_le_bytes());
        out.extend_from_slice(&[self.hp_pct, self.season]);
        out.extend_from_slice(&self.next_secs.to_le_bytes());
    }

    pub fn decode(b: &[u8]) -> Option<EventView> {
        let mut r = Reader { b, at: 0 };
        Some(EventView { active: r.u8()? != 0, boss: r.u16()?, realm: r.u8()?, x: r.u16()?, y: r.u16()?, secs_left: r.u16()?, hp_pct: r.u8()?, season: r.u8()?, next_secs: r.u32()? })
    }
}

// ---- Rewards ----------------------------------------------------------------------------------

/// What a mission, a pass tier or a calendar day pays. Gold goes to the bank, materials to
/// the pack, an item to the pack (else the bank), XP is a percentage of the character's
/// current level, and points go on the pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Reward {
    pub gold: i64,
    /// Herb, ore, essence.
    pub mats: [u16; 3],
    /// An item (a base id, or `KEY_FOR_LEVEL`), and how many.
    pub item: Gear,
    pub count: u16,
    pub xp_pct: u8,
    pub points: u32,
}

/// Stands for a key to a dungeon that fits the character's level.
pub const KEY_FOR_LEVEL: Gear = 0xFFFF_FFFF;

/// Reward gold is written in Austin's old numbers and scaled to coins (`town::GOLD_SCALE`).
const fn gold(n: i64) -> Reward {
    Reward { gold: n * crate::town::GOLD_SCALE, mats: [0; 3], item: 0, count: 0, xp_pct: 0, points: 0 }
}
const fn mats(h: u16, o: u16, e: u16) -> Reward {
    Reward { gold: 0, mats: [h, o, e], item: 0, count: 0, xp_pct: 0, points: 0 }
}
const fn thing(item: Gear, count: u16) -> Reward {
    Reward { gold: 0, mats: [0; 3], item, count, xp_pct: 0, points: 0 }
}
const fn with_gold(r: Reward, n: i64) -> Reward {
    Reward { gold: n * crate::town::GOLD_SCALE, ..r }
}

/// Gold for a finished mission (15 on the old scale).
/// Daily missions pay at most 500K a month in all (Austin, 2026-12-13): 3 x 4K + a 4K bonus is
/// 16K a day, 496K in a 31-day month.
pub const MISSION_GOLD: i64 = 4 * crate::town::GOLD_SCALE;
pub const MISSIONS_GOLD_MONTH: i64 = 500 * crate::town::GOLD_SCALE;

/// A finished mission's reward, by kind and the band it was rolled for.
pub fn mission_reward(m: &Mission, band: u8) -> Reward {
    let b = band.max(1) as u16;
    let mats = match m.kind {
        M_KILL | M_ELITE => [0, 4 + 2 * b, 1 + b / 2],
        M_CLEAR => [0, 0, 2 + b],
        // Bring missions pay back in what you did not bring.
        M_BRING => [if m.target == 0 { 0 } else { 6 + 2 * b }, if m.target == 1 { 0 } else { 4 + b }, if m.target == 2 { 0 } else { 1 + b / 2 }],
        _ => [0, 0, 1 + b / 2],
    };
    Reward { gold: MISSION_GOLD, mats, item: 0, count: 0, xp_pct: 25, points: PASS_MISSION }
}

/// All three missions done: a key that fits your level, more gold and pass points.
pub const BONUS: Reward = Reward { gold: 4 * crate::town::GOLD_SCALE, mats: [0; 3], item: KEY_FOR_LEVEL, count: 1, xp_pct: 0, points: PASS_BONUS };

/// A guaranteed reward with its egg no rarer than `top` (REV-011, `pet::EggConfig::guaranteed_top`):
/// a rarer egg comes as a `top` egg; everything else is unchanged.
pub fn cap_egg(r: Reward, top: u8) -> Reward {
    match item::item(r.item).and_then(|it| it.egg_rarity()) {
        Some(e) if e > top => Reward { item: item::egg_item(top), ..r },
        _ => r,
    }
}

/// A battle pass tier's reward (`tier` 1-30) on the free or the premium track. Gold over a
/// month (Austin, 2026-12-13: 1M for the pass): 400K on the free track, 600K on premium.
pub fn pass_reward(tier: usize, premium: bool) -> Reward {
    let t = tier.clamp(1, PASS_TIERS);
    if !premium {
        match t {
            10 => thing(item::egg_item(1), 1),
            20 => thing(item::egg_item(2), 1),
            30 => with_gold(thing(item::egg_item(3), 1), 80),
            _ if t % 5 == 0 => thing(KEY_FOR_LEVEL, 1),
            _ if t % 3 == 0 => gold(25 + t as i64),
            _ if t % 2 == 0 => mats(10 + t as u16, 6 + t as u16 / 2, 1 + t as u16 / 6),
            _ => thing(item::consumable(1), 3),
        }
    } else {
        match t {
            10 => thing(item::egg_item(3), 1),
            15 => thing(item::BANK_EXPANSION as Gear, 1),
            20 => with_gold(thing(item::egg_item(3), 1), 90),
            25 => thing(item::BANK_EXPANSION as Gear, 1),
            30 => with_gold(thing(item::egg_item(4), 1), 150),
            _ if t % 5 == 0 => thing(KEY_FOR_LEVEL, 2),
            _ if t % 3 == 0 => gold(30 + t as i64),
            _ if t % 2 == 0 => mats(20 + 2 * t as u16, 12 + t as u16, 3 + t as u16 / 4),
            _ if t % 4 == 1 => thing(item::consumable(2), 3),
            _ => thing(item::consumable(3), 3),
        }
    }
}

/// The login calendar: one reward per day logged in this month, in order (miss a day and
/// nothing is lost but that day). Every day has some gold: 500K over the month (Austin,
/// 2026-12-13), and nothing past day 28.
pub const CALENDAR_DAYS: usize = 28;
pub const LOGIN_GOLD: i64 = 15 * crate::town::GOLD_SCALE;
/// All the gold the calendar gives in a month, and all the battle pass gives (both tracks).
pub const CALENDAR_GOLD_MONTH: i64 = 500 * crate::town::GOLD_SCALE;
pub const PASS_GOLD_MONTH: i64 = 1_000 * crate::town::GOLD_SCALE;

pub fn calendar_reward(day: usize) -> Reward {
    let d = day.clamp(1, CALENDAR_DAYS);
    let extra = match d {
        7 => thing(KEY_FOR_LEVEL, 1),
        14 => thing(item::egg_item(1), 1),
        21 => thing(KEY_FOR_LEVEL, 2),
        28 => thing(item::egg_item(2), 1),
        _ if d % 7 == 3 => mats(15, 10, 2),
        _ if d % 7 == 5 => thing(item::consumable(2 + (d as u8 / 7) % 2), 2),
        _ => Reward::default(),
    };
    let bonus_gold = match d {
        14 => 30 * crate::town::GOLD_SCALE,
        28 => 50 * crate::town::GOLD_SCALE,
        _ => 0,
    };
    Reward { gold: LOGIN_GOLD + bonus_gold, points: PASS_LOGIN, ..extra }
}

/// A short line for a reward: "15 gold, 8 ore, 2 essence, Key".
pub fn describe(r: &Reward) -> String {
    let mut out = Vec::new();
    if r.gold > 0 {
        out.push(format!("{} gold", item::short_gold(r.gold)));
    }
    for (k, &n) in r.mats.iter().enumerate() {
        if n > 0 {
            out.push(format!("{n} {}", item::MATERIAL_NAMES[k]));
        }
    }
    if r.item != 0 {
        let name = if r.item == KEY_FOR_LEVEL { "Dungeon Key".to_string() } else { item::item(r.item).map_or("Item".to_string(), |i| i.name()) };
        out.push(if r.count > 1 { format!("{} x{}", name, r.count) } else { name });
    }
    if r.xp_pct > 0 {
        out.push(format!("{}% XP", r.xp_pct));
    }
    if r.points > 0 {
        out.push(format!("{} pts", r.points));
    }
    out.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn monthly_gold_is_capped() {
        let cal: i64 = (1..=CALENDAR_DAYS).map(|d| calendar_reward(d).gold).sum();
        assert_eq!(cal, CALENDAR_GOLD_MONTH, "the calendar gives 500K a month");
        let free: i64 = (1..=PASS_TIERS).map(|t| pass_reward(t, false).gold).sum();
        let prem: i64 = (1..=PASS_TIERS).map(|t| pass_reward(t, true).gold).sum();
        assert_eq!(free + prem, PASS_GOLD_MONTH, "the pass gives 1M a month ({free} free, {prem} premium)");
        assert!(31 * (3 * MISSION_GOLD + BONUS.gold) <= MISSIONS_GOLD_MONTH, "missions give at most 500K a month");
    }

    #[test]
    fn gold_reads_short() {
        let s = |n| item::short_gold(n);
        assert_eq!([s(950), s(16_000), s(2_500), s(25_000), s(10_000_000), s(1_250_000), s(150_500)], ["950", "16K", "2.5K", "25K", "10M", "1.25M", "150K"]);
        assert_eq!([s(418_709_673), s(2_400_000), s(160_000), s(1_999), s(1_234_567_890)], ["418M", "2.4M", "160K", "1.99K", "1.23B"]);
    }

    #[test]
    fn dates() {
        assert_eq!(civil(0), (1970, 1, 1));
        // 2026-12-12
        assert_eq!(civil(20_799), (2026, 12, 12));
        assert_eq!(season_of(20_799), SEASON_FROSTFALL);
        assert_eq!(days_left_in_month(20_799), 20);
        assert_eq!(month_name(month_index(20_799)), "December 2026");
        assert_eq!(season_of(20_799 - 55), SEASON_HOLLOW);
    }

    /// The reward chest stands in the hideout room, and no other station's reach meets its own.
    #[test]
    fn the_reward_chest_stands_apart() {
        use crate::fx::{sq, tiles};
        let (x, y) = REWARD_CHEST_SPOT;
        let r = crate::town::ROOM;
        assert!(x > r.0 && x < r.2 && y > r.1 && y < r.3);
        let ws = crate::workshop::SPOTS.iter().chain([&crate::workshop::ANVIL_SPOT]).map(|&p| (p, crate::workshop::REACH));
        let pets = [crate::pet::SITTER_SPOT, crate::pet::INCUBATOR_SPOT].map(|p| (p, crate::pet::SITTER_REACH));
        let bank = crate::town::CHESTS.map(|p| (p, crate::town::STATION_REACH));
        for ((sx, sy), reach) in ws.chain(pets).chain(bank) {
            let d2 = tiles(sx - x) as i64 * tiles(sx - x) as i64 + tiles(sy - y) as i64 * tiles(sy - y) as i64;
            assert!(d2 > sq(reach + REWARD_CHEST_REACH), "({sx}, {sy})");
        }
    }

    #[test]
    fn save_and_wire_round_trip() {
        let mut j = Journey { day: 20_799, band: 3, rerolls: 1, kill_points: 40, season: 24_323, points: 1234, premium: true, free: 0b101, prem: 0b1, cal_month: 24_323, cal_days: 5, cal_last: 20_799, ..Journey::default() };
        j.missions[0] = Mission { kind: M_KILL, target: 7, need: 20, have: 5, claimed: false };
        j.missions[2] = Mission { kind: M_CLEAR, target: 1, need: 2, have: 2, claimed: true };
        assert!(chest_add(&mut j.chest, crate::item::egg_item(2), 1) && chest_add(&mut j.chest, crate::item::material(2, 1), 300));
        assert_eq!(Journey::load(&j.save()), Journey { rev: 0, ..j });
        // A save from before the reward chest loads with it empty.
        let old = j.save().rsplitn(2, ';').nth(1).unwrap().to_string();
        assert_eq!(Journey::load(&old).chest, [ChestSlot::default(); CHEST_SLOTS]);
        let mut b = Vec::new();
        j.encode(&mut b);
        let (back, used) = Journey::decode(&b).unwrap();
        assert_eq!(used, b.len());
        assert_eq!(back, Journey { rev: 0, ..j });
        assert_eq!(Journey::load("garbage"), Journey::default());
        let e = EventView { active: true, boss: 80, realm: 2, x: 400, y: 900, secs_left: 1200, hp_pct: 73, season: SEASON_FROSTFALL, next_secs: 99 };
        let mut b = Vec::new();
        e.encode(&mut b);
        assert_eq!(b.len(), EVENT_BYTES);
        assert_eq!(EventView::decode(&b), Some(e));
    }

    #[test]
    fn every_reward_is_something() {
        for t in 1..=PASS_TIERS {
            assert_ne!(pass_reward(t, false), Reward::default());
            assert_ne!(pass_reward(t, true), Reward::default());
        }
        for d in 1..=CALENDAR_DAYS {
            assert!(calendar_reward(d).gold >= LOGIN_GOLD);
        }
    }
}
