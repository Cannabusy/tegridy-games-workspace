//! Daily missions, the battle pass, the login calendar, and world events: the authority.
//! The rules and reward tables are shared with the client in `lw_shared::journey`.
//!
//! A journey is the account's, like pets and stations: it lives with the character that
//! plays (`move_journey` on purse moves). The kernel has no clock: the server says what day
//! it is (`set_today`), and missions roll over, and the pass and calendar start again with
//! the month, from that.

use super::*;
use crate::journey::{self as jn, EventView, Journey, Mission, Reward};

// Roll purposes, apart from every other kind of decision.
const P_MISSION: u32 = 1900;
const P_EVENT: u32 = 1901;

/// World events: the first a while after the server starts, then one every so often, each
/// lasting until its boss falls or it leaves.
pub const EVENT_FIRST_SECS: u32 = 10 * 60;
pub const EVENT_EVERY_SECS: u32 = 45 * 60;
pub const EVENT_LIFE_SECS: u32 = 20 * 60;
/// When no realm has a player in it, look again this much later.
const EVENT_RETRY_SECS: u32 = 60;
/// The ring it comes down in, and its tier.
const EVENT_RING: u8 = 4;
const EVENT_TIER: u8 = 6;
/// The ordinary event bosses (content enemy ids), taken in turn, and each season's own.
pub const EVENT_BOSSES: [&str; 3] = ["rift-titan", "dread-sovereign", "golem-prime"];
pub const SEASON_BOSSES: [&str; 6] = ["", "frost-tyrant", "heartrender", "bloom-warden", "sun-wyrm", "hollow-harvester"];

/// The world event's state.
#[derive(Clone, Copy, Debug, Default)]
pub struct WorldEvent {
    /// The monster slot event bosses use (kept for the next, so the list does not grow).
    pub idx: Option<u32>,
    pub active: bool,
    pub realm: u8,
    pub season: u8,
    pub ends_at: u32,
    /// The tick the next one starts (0: not planned yet).
    pub next_at: u32,
    /// How many have run: which ordinary boss comes next.
    pub count: u32,
    /// Goes up when anything players are shown changes (start, end, every 5% of its health).
    pub rev: u32,
    pub hp_step: u8,
}

impl World {
    // ---- The account's journey ------------------------------------------------------------

    pub fn journey(&self, id: u32) -> Journey {
        self.journeys.get(id as usize).copied().unwrap_or_default()
    }

    fn journey_mut(&mut self, id: u32) -> &mut Journey {
        if self.journeys.len() <= id as usize {
            self.journeys.resize(id as usize + 1, Journey::default());
        }
        &mut self.journeys[id as usize]
    }

    /// Put a saved journey back.
    pub fn restore_journey(&mut self, id: u32, j: Journey) {
        let rev = self.journey(id).rev + 1;
        *self.journey_mut(id) = Journey { rev, ..j };
    }

    /// The server's clock: today's UTC day (days since 1970). Missions, the pass and the
    /// calendar go by it; so does the holiday season.
    pub fn set_today(&mut self, day: u32) {
        if self.today != day {
            self.today = day;
            self.season = jn::season_of(day);
        }
    }

    /// A journey is the account's: the playing character takes the freshest of each part.
    pub fn move_journey(&mut self, from: u32, to: u32) {
        if from == to || self.journey(from).is_plain() {
            return;
        }
        let src = std::mem::take(self.journey_mut(from));
        let dst = self.journey(to);
        let mut out = dst;
        let progress = |j: &Journey| j.missions.iter().map(|m| m.have as u32 + m.claimed as u32 * 1000).sum::<u32>();
        if src.day > dst.day || src.day == dst.day && progress(&src) > progress(&dst) {
            (out.day, out.missions, out.rerolls, out.bonus, out.band, out.kill_points) = (src.day, src.missions, src.rerolls, src.bonus, src.band, src.kill_points);
        }
        if src.season > dst.season || src.season == dst.season && src.points > dst.points {
            (out.season, out.points) = (src.season, src.points);
        }
        if src.season == dst.season {
            out.premium |= src.premium;
            out.free |= src.free;
            out.prem |= src.prem;
        } else if src.season > dst.season {
            (out.premium, out.free, out.prem) = (src.premium, src.free, src.prem);
        }
        if (src.cal_month, src.cal_days) > (dst.cal_month, dst.cal_days) {
            (out.cal_month, out.cal_days) = (src.cal_month, src.cal_days);
        }
        out.cal_last = out.cal_last.max(src.cal_last);
        out.rev = dst.rev.max(src.rev) + 1;
        *self.journey_mut(to) = out;
        self.journey_mut(from).rev = src.rev + 1;
    }

    /// A new day rolls new missions; a new month starts the pass again.
    fn journey_fresh(&mut self, id: u32) {
        let today = self.today;
        if today == 0 || self.chars.get(id as usize).is_none_or(|c| c.kind != Kind::Visitor) {
            return;
        }
        let j = self.journey(id);
        let month = jn::month_index(today);
        if j.day == today && j.season == month {
            return;
        }
        let mut j = j;
        if j.day != today {
            let band = jn::band(self.chars[id as usize].level);
            j.band = band;
            j.missions = [Mission::default(); jn::MISSIONS];
            for k in 0..jn::MISSIONS {
                let taken: Vec<Mission> = j.missions[..k].to_vec();
                j.missions[k] = self.roll_mission(id, band, today, k as u32, &taken);
            }
            (j.day, j.rerolls, j.bonus, j.kill_points) = (today, 0, false, 0);
        }
        if j.season != month {
            (j.season, j.points, j.premium, j.free, j.prem) = (month, 0, false, 0, 0);
        }
        j.rev += 1;
        *self.journey_mut(id) = j;
    }

    /// One mission for a band of difficulty, unlike those already `taken`.
    fn roll_mission(&self, id: u32, band: u8, day: u32, salt: u32, taken: &[Mission]) -> Mission {
        let seed = self.chars[id as usize].seed;
        // The realm's ordinary monsters near this band, and the dungeons it can take on.
        let mut kinds: Vec<u16> = Vec::new();
        for m in self.monsters.iter().filter(|m| m.pocket == 255 && m.camp != NONE && m.tier + 1 >= band && m.tier <= band) {
            if !self.content.monster(m.kind).boss && !kinds.contains(&m.kind) {
                kinds.push(m.kind);
            }
        }
        kinds.sort_unstable();
        let dungeons: Vec<u8> = (0..self.content.dungeons.len() as u8).filter(|&d| self.content.dungeon(d).tier <= band + 1 && !self.content.dungeon(d).legendary && !self.content.dungeon(d).event).collect();
        let b = band as u16;
        for attempt in 0..24u32 {
            let r = mix(roll(seed ^ (day as u64) << 20, salt * 64 + attempt, P_MISSION));
            let pick = below(r, 9);
            let m = match pick {
                0..=2 if !kinds.is_empty() => {
                    let kind = kinds[below(mix(r), kinds.len() as u32) as usize];
                    Mission { kind: jn::M_KILL, target: kind, need: 12 + 3 * b + below(mix(r ^ 1), 9) as u16, ..Mission::default() }
                }
                3 if band >= 3 => Mission { kind: jn::M_ELITE, target: 0, need: 1 + b / 5, ..Mission::default() },
                4 | 5 => {
                    let mat = below(mix(r), if band >= 3 { 3 } else { 2 }) as u8;
                    let need = [20 + 5 * b, 15 + 4 * b, 3 + b][mat as usize];
                    Mission { kind: jn::M_BRING, target: mat as u16, need, ..Mission::default() }
                }
                6 => Mission { kind: jn::M_GEAR, target: band.div_ceil(2).clamp(1, item::MAX_TIER) as u16, need: 1, ..Mission::default() },
                _ if !dungeons.is_empty() => {
                    // The harder end of what it can take on, most of the time.
                    let top = dungeons.len() as u32;
                    let k = top - 1 - below(mix(r), top.min(3));
                    let d = dungeons[k as usize];
                    let easy = self.content.dungeon(d).tier + 3 <= band;
                    Mission { kind: jn::M_CLEAR, target: d as u16, need: 1 + below(mix(r ^ 2), 2) as u16 + easy as u16, ..Mission::default() }
                }
                _ => continue,
            };
            if !taken.iter().any(|t| t.kind == m.kind && t.target == m.target) {
                return m;
            }
        }
        Mission { kind: jn::M_BRING, target: 0, need: 20 + 5 * b, ..Mission::default() }
    }

    /// Add pass points (counting toward this month's pass).
    pub fn add_pass_points(&mut self, id: u32, n: u32) {
        self.journey_fresh(id);
        if self.today == 0 || self.chars.get(id as usize).is_none_or(|c| c.kind != Kind::Visitor) {
            return;
        }
        let j = self.journey_mut(id);
        j.points = j.points.saturating_add(n);
        j.rev += 1;
    }

    /// A kill: count it for whoever shared it (`ids`, the killer first).
    pub(super) fn journey_kill(&mut self, ids: &[u32], kind: u16, elite: bool) {
        for &id in ids {
            if self.chars[id as usize].kind != Kind::Visitor || self.today == 0 {
                continue;
            }
            self.journey_fresh(id);
            let j = self.journey_mut(id);
            let mut changed = false;
            for m in j.missions.iter_mut().filter(|m| !m.claimed && m.have < m.need) {
                if m.kind == jn::M_KILL && m.target == kind || m.kind == jn::M_ELITE && elite {
                    m.have += 1;
                    changed = true;
                }
            }
            let mut points = 0;
            if j.kill_points < jn::PASS_KILL_CAP {
                j.kill_points += jn::PASS_KILL as u16;
                points += jn::PASS_KILL;
            }
            if elite {
                points += jn::PASS_ELITE;
            }
            j.points = j.points.saturating_add(points);
            if changed || points > 0 {
                j.rev += 1;
            }
        }
    }

    /// A dungeon's boss fell: everyone inside it has cleared it.
    pub(super) fn journey_clear(&mut self, pocket: u8, dungeon: u8) {
        let inside: Vec<u32> = self.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor && self.terrain.pocket_at(c.pos) == Some(pocket as usize)).map(|c| c.id).collect();
        let took = (self.tick.saturating_sub(self.instances[pocket as usize].opened) / TICK_HZ) as u64;
        for id in inside {
            if let Some(e) = self.econ_of(id) {
                e.clears += 1;
                e.clear_secs += took;
            }
            self.journey_fresh(id);
            let j = self.journey_mut(id);
            for m in j.missions.iter_mut().filter(|m| m.kind == jn::M_CLEAR && m.target == dungeon as u16 && !m.claimed && m.have < m.need) {
                m.have += 1;
            }
            j.points = j.points.saturating_add(jn::PASS_CLEAR);
            j.rev += 1;
        }
    }

    /// A dungeon cleared: on the permanent record of every player inside, with mastery for
    /// their class.
    pub(super) fn legacy_clear(&mut self, pocket: u8, dungeon: u8) {
        let danger = self.content.dungeon(dungeon).danger as u32;
        let inside: Vec<(u32, u8)> = self.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor && !c.tester && self.terrain.pocket_at(c.pos) == Some(pocket as usize)).map(|c| (c.id, c.class)).collect();
        for (id, class) in inside {
            self.legacy_mut(id).cleared(dungeon as u16, class, danger.max(1) * crate::legacy::MASTERY_CLEAR_BONUS);
            self.sync_mastery(id);
        }
    }

    /// Logging in on a new day: the calendar's next reward (it includes the old daily gold).
    /// The server decides it is a new day for the account; this also refuses a second claim
    /// the same day. Returns the calendar day taken (1-based), if any.
    pub fn login_day(&mut self, id: u32) -> Option<usize> {
        self.journey_fresh(id);
        let today = self.today;
        let j = self.journey(id);
        if today == 0 || j.cal_last >= today {
            return None;
        }
        let month = jn::month_index(today);
        let days = if j.cal_month == month { j.cal_days } else { 0 };
        let day = days as usize + 1;
        let reward = if day <= jn::CALENDAR_DAYS { jn::cap_egg(jn::calendar_reward(day), self.egg_cfg.guaranteed_top) } else { Reward { points: jn::PASS_LOGIN, ..Reward::default() } };
        // A full reward chest only keeps the extra back: the gold and points always come.
        let minted = self.ledger.gold_minted;
        self.reward_flow = crate::world::econ::F_CALENDAR;
        if !self.give_reward(id, &reward, tn::M_SEASON) {
            self.give_reward(id, &Reward { gold: reward.gold, points: reward.points, ..Reward::default() }, tn::M_SEASON);
        }
        // Paid outside `step`, so counted here (finding 1 of the economy audit).
        let paid = self.ledger.gold_minted - minted;
        if let Some(e) = self.econ_of(id) {
            e.gold_made += paid;
            e.calendar_gold += paid;
        }
        let j = self.journey_mut(id);
        (j.cal_month, j.cal_days, j.cal_last) = (month, day.min(255) as u8, today);
        j.rev += 1;
        Some(day)
    }

    /// The dungeon key a reward's "key for your level" means for this character.
    /// Only dungeons a key opens (`DungeonDef::keyed`; finding 14 of the economy audit).
    fn key_for(&self, id: u32) -> Gear {
        let band = jn::band(self.chars[id as usize].level);
        let best = (0..self.content.dungeons.len() as u8).filter(|&d| self.content.dungeon(d).keyed() && self.content.dungeon(d).tier <= band + 1).max_by_key(|&d| (self.content.dungeon(d).tier, std::cmp::Reverse(d)));
        item::key(best.unwrap_or(0))
    }

    /// Take what fits of reward chest slot `k` into the pack; true if anything moved. The items
    /// are made here: materials through the ledger, eggs counted as journey eggs.
    fn chest_take(&mut self, id: u32, k: usize) -> bool {
        let i = id as usize;
        let Some(s) = self.journey(id).chest.get(k).copied().filter(|s| s.count > 0) else { return false };
        let want = s.count as u32;
        let moved = if let Some(m) = item::material_of(s.item) {
            let mut probe = self.chars[i].pack;
            let fits = item::stack_into(&mut probe, m, want);
            let given = self.chars[i].give_stock(m as usize, fits);
            self.ledger.minted[m as usize] += given as u64;
            given
        } else if let Some(sid) = item::bank_stack(s.item) {
            item::stack_id_into(&mut self.chars[i].pack, sid, want)
        } else {
            let mut n = 0;
            for g in self.chars[i].pack.iter_mut().filter(|g| **g == 0) {
                if n == want {
                    break;
                }
                *g = s.item;
                n += 1;
            }
            n
        };
        if moved == 0 {
            return false;
        }
        if let Some(rarity) = crate::world::pet_econ::egg_item_rarity(s.item) {
            self.egg_made(id, rarity, crate::world::pet_econ::Src::Journey, moved as u64);
        }
        self.chars[i].inv_rev += 1;
        self.journey_mut(id).chest[k].count -= moved as u16;
        true
    }

    /// Pay a reward, all of it or nothing: false if the reward chest has no room.
    /// `cat` is the reward's category for the character mode's multiplier (`tune::M_QUEST`,
    /// `M_SEASON`): it scales the amounts (gold, materials, experience) once. An item, a key
    /// and pass points are guaranteed and are never scaled.
    /// Gold goes to the bank, experience and pass points at once; materials and items go into
    /// the reward chest in the hideout (Austin 2026-12-18), made when they are taken out
    /// (`chest_take`).
    fn give_reward(&mut self, id: u32, r: &Reward, cat: usize) -> bool {
        let pct = self.tune.mode_pct(self.chars[id as usize].soft, cat) as u64;
        // Residents receive no mission, calendar or pass gold (P121 §14).
        let gold_pct = if self.chars[id as usize].kind == crate::world::Kind::Resident { 0 } else { pct };
        let scaled = Reward { gold: (r.gold as u64 * gold_pct / 100) as i64, mats: r.mats.map(|n| (n as u64 * pct / 100).min(u16::MAX as u64) as u16), xp_pct: (r.xp_pct as u64 * pct / 100).min(255) as u8, ..*r };
        let r = &scaled;
        let i = id as usize;
        let thing = if r.item == jn::KEY_FOR_LEVEL { self.key_for(id) } else { r.item };
        let mut chest = self.journey(id).chest;
        for (k, &n) in r.mats.iter().enumerate() {
            if !jn::chest_add(&mut chest, item::material(k as u8, 1), n as u32) {
                return false;
            }
        }
        if thing != 0 && !jn::chest_add(&mut chest, thing, r.count.max(1) as u32) {
            return false;
        }
        self.journey_mut(id).chest = chest;
        let c = &mut self.chars[i];
        if r.gold > 0 {
            c.bank += r.gold;
            let f = self.reward_flow;
            self.mint_gold(f, r.gold);
            self.exchange.rev[i] += 1;
        }
        if r.xp_pct > 0 {
            let xp = xp_need(self.chars[i].level) * r.xp_pct as u32 / 100;
            self.give_xp(id, xp);
        }
        if r.points > 0 {
            let j = self.journey_mut(id);
            j.points = j.points.saturating_add(r.points);
        }
        self.journey_mut(id).rev += 1;
        true
    }

    /// Standing by the Wayfinder in Pocket Dim.
    pub fn at_wayfinder(&self, p: V2) -> bool {
        p.dist2(town::station_at(self.terrain.lobby(), town::WAYFINDER)) <= sq(town::STATION_REACH)
    }

    pub(super) fn journey_command(&mut self, id: u32, op: u8, a: u8, b: u8) {
        let i = id as usize;
        let c = self.chars[i];
        if c.kind != Kind::Visitor || !c.alive() || !self.in_town(c.pos) {
            return;
        }
        self.journey_fresh(id);
        let j = self.journey(id);
        let at_npc = self.at_wayfinder(c.pos);
        let slot = a as usize;
        match op {
            jn::OP_CHEST_TAKE if jn::at_reward_chest(&self.terrain, c.pos) => {
                let took = if a == 255 { (0..jn::CHEST_SLOTS).fold(false, |t, k| self.chest_take(id, k) | t) } else { self.chest_take(id, slot) };
                let j = self.journey_mut(id);
                jn::chest_compact(&mut j.chest);
                j.rev += 1;
                if !took && self.journey(id).chest.iter().any(|s| s.count > 0) {
                    self.refuse(i, crate::town::REFUSE_PACK_FULL);
                }
            }
            jn::OP_CLAIM if at_npc => {
                let Some(m) = j.missions.get(slot).filter(|m| m.ready()) else { return };
                self.reward_flow = crate::world::econ::F_MISSIONS;
                if self.give_reward(id, &jn::mission_reward(m, j.band), tn::M_QUEST) {
                    self.journey_mut(id).missions[slot].claimed = true;
                } else {
                    self.refuse(i, crate::town::REFUSE_CHEST_FULL);
                }
            }
            jn::OP_TURN_IN if at_npc => {
                let Some(&m) = j.missions.get(slot).filter(|m| m.handed_in() && !m.claimed && m.have < m.need) else { return };
                match m.kind {
                    jn::M_BRING => {
                        let k = m.target as usize % 3;
                        let taken = self.chars[i].take_stock(k, (m.need - m.have) as u32);
                        self.ledger.burned[k] += taken as u64;
                        self.journey_mut(id).missions[slot].have += taken as u16;
                    }
                    _ => {
                        let fits = |g: Gear| item::item(g).is_some_and(|it| it.slot <= item::RING && it.tier as u16 >= m.target);
                        let pick = if (b as usize) < PACK_SLOTS && fits(c.pack[b as usize]) { Some(b as usize) } else { c.pack.iter().position(|&g| fits(g)) };
                        let Some(p) = pick else {
                            self.refuse(i, crate::town::REFUSE_TOO_FEW);
                            return;
                        };
                        let ch = &mut self.chars[i];
                        ch.pack[p] = 0;
                        ch.inv_rev += 1;
                        self.journey_mut(id).missions[slot].have = m.need;
                    }
                }
            }
            jn::OP_REROLL if at_npc => {
                let Some(m) = j.missions.get(slot) else { return };
                if j.rerolls >= jn::REROLLS || m.claimed || m.have >= m.need {
                    self.refuse(i, if j.rerolls >= jn::REROLLS { crate::town::REFUSE_NO_REROLL } else { crate::town::REFUSE_NOT_FOR });
                    return;
                }
                let others: Vec<Mission> = j.missions.iter().enumerate().filter(|&(k, _)| k != slot).map(|(_, m)| *m).chain(std::iter::once(*m)).collect();
                let fresh = self.roll_mission(id, j.band, j.day, 10 + slot as u32 + 3 * (j.rerolls as u32 + 1), &others);
                let jm = self.journey_mut(id);
                jm.missions[slot] = fresh;
                jm.rerolls += 1;
            }
            jn::OP_BONUS if at_npc => {
                self.reward_flow = crate::world::econ::F_MISSIONS;
                if j.bonus_ready() {
                    if self.give_reward(id, &jn::BONUS, tn::M_QUEST) {
                        self.journey_mut(id).bonus = true;
                    } else {
                        self.refuse(i, crate::town::REFUSE_CHEST_FULL);
                    }
                }
            }
            jn::OP_PASS_CLAIM => {
                let (tier, premium) = (a as usize, b == 1);
                if tier == 0 || tier > jn::PASS_TIERS || jn::pass_tier(j.points) < tier || premium && !j.premium {
                    return;
                }
                let bit = 1u32 << (tier - 1);
                if (if premium { j.prem } else { j.free }) & bit != 0 {
                    return;
                }
                self.reward_flow = if premium { crate::world::econ::F_PASS_PREMIUM } else { crate::world::econ::F_PASS_FREE };
                if self.give_reward(id, &jn::cap_egg(jn::pass_reward(tier, premium), self.egg_cfg.guaranteed_top), tn::M_SEASON) {
                    let jm = self.journey_mut(id);
                    if premium {
                        jm.prem |= bit;
                    } else {
                        jm.free |= bit;
                    }
                } else {
                    self.refuse(i, crate::town::REFUSE_CHEST_FULL);
                }
            }
            jn::OP_PASS_BUY => {
                let price = jn::PASS_PRICE;
                let ch = &mut self.chars[i];
                if j.premium || j.season == 0 {
                    return;
                }
                if !ch.pay(price) {
                    self.refuse(i, crate::town::REFUSE_NO_GOLD);
                    return;
                }
                self.burn_gold(crate::world::econ::B_PASS, price);
                self.exchange.rev[i] += 1;
                self.journey_mut(id).premium = true;
            }
            _ => return,
        }
        self.journey_mut(id).rev += 1;
    }

    /// Once a second: online players see the new day's missions without doing anything.
    pub(super) fn journeys_step(&mut self) {
        if self.tick % TICK_HZ != 0 {
            return;
        }
        if self.today != 0 {
            let ids: Vec<u32> = self.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor).map(|c| c.id).collect();
            for id in ids {
                self.journey_fresh(id);
            }
        }
        self.events_step();
    }

    // ---- World events ---------------------------------------------------------------------

    /// What players are shown of the world event.
    pub fn event_view(&self) -> EventView {
        let e = &self.event;
        let secs = |t: u32| t.saturating_sub(self.tick).div_ceil(TICK_HZ);
        match e.idx.filter(|_| e.active) {
            Some(idx) => {
                let m = &self.monsters[idx as usize];
                let max = m.max_hp(&self.content).max(1);
                EventView {
                    active: true,
                    boss: m.kind,
                    realm: e.realm,
                    x: (m.pos.x / ONE).max(0) as u16,
                    y: (m.pos.y / ONE).max(0) as u16,
                    secs_left: secs(e.ends_at).min(u16::MAX as u32) as u16,
                    hp_pct: (m.hp.max(0) as i64 * 100 / max as i64) as u8,
                    season: e.season,
                    next_secs: 0,
                }
            }
            None => EventView { next_secs: secs(e.next_at), ..EventView::default() },
        }
    }

    /// The boss a new event brings: the season's in a holiday season, else the next ordinary one.
    fn event_boss(&self) -> Option<(u16, u8)> {
        let find = |id: &str| self.content.monsters.iter().position(|m| m.id == id).map(|k| k as u16);
        if self.season != jn::SEASON_NONE {
            if let Some(k) = find(SEASON_BOSSES[self.season as usize]) {
                return Some((k, self.season));
            }
        }
        (0..EVENT_BOSSES.len()).find_map(|n| find(EVENT_BOSSES[(self.event.count as usize + n) % EVENT_BOSSES.len()])).map(|k| (k, jn::SEASON_NONE))
    }

    /// Start a world event now, if a realm has players in it. For the schedule, admins and tests.
    pub fn start_event(&mut self) -> bool {
        let Some((kind, season)) = self.event_boss() else { return false };
        // The open realm with the most players out in it.
        let mut count = [0u32; REALMS];
        for c in self.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor && c.alive()) {
            if let Some(k) = self.terrain.realm_of(c.pos).filter(|_| self.terrain.pocket_at(c.pos).is_none()) {
                count[k] += 1;
            }
        }
        let Some(k) = (0..REALMS).filter(|&k| self.realm_live(k) && self.closing_at[k] == 0 && count[k] > 0).max_by_key(|&k| (count[k], std::cmp::Reverse(k))) else { return false };
        let r = roll(self.cfg.seed, self.tick, P_EVENT);
        let Some(pos) = find_spot(&self.terrain, k, EVENT_RING, r, &[]) else { return false };
        let mut m = Monster::new(NONE, 255, kind, EVENT_TIER, pos, &self.content);
        m.hp = m.max_hp(&self.content);
        let idx = match self.event.idx {
            Some(idx) => {
                self.wake(idx);
                self.monsters[idx as usize] = m;
                idx
            }
            None => {
                self.monsters.push(m);
                self.monsters.len() as u32 - 1
            }
        };
        self.dealt.remove(&idx);
        let life = secs(EVENT_LIFE_SECS);
        self.event = WorldEvent { idx: Some(idx), active: true, realm: k as u8, season, ends_at: self.tick + life, next_at: 0, count: self.event.count + 1, rev: self.event.rev + 1, hp_step: 20 };
        let name = &self.content.monster(kind).name;
        let what = if season != jn::SEASON_NONE { format!("{} event", jn::SEASON_NAMES[season as usize]) } else { "World event".to_string() };
        // The realm by its name, not its number (Austin, 2026-12-13).
        let realm = self.terrain.realm_seeds.get(k).map(|&s| crate::terrain::realm_name(s)).unwrap_or_default();
        self.news.push(format!("{what}: {name} has appeared in {realm}!"));
        true
    }

    /// Once a second: start, follow and end world events.
    fn events_step(&mut self) {
        let tick = self.tick;
        if self.event.next_at == 0 && !self.event.active {
            self.event.next_at = tick + secs(EVENT_FIRST_SECS);
            self.event.rev += 1;
        }
        if !self.event.active {
            if tick >= self.event.next_at {
                let started = self.start_event();
                if !started {
                    self.event.next_at = tick + secs(EVENT_RETRY_SECS);
                    self.event.rev += 1;
                }
            }
            return;
        }
        let Some(idx) = self.event.idx else { return };
        let m = self.monsters[idx as usize];
        let max = m.max_hp(&self.content).max(1);
        let step = (m.hp.max(0) as i64 * 20 / max as i64) as u8;
        if step != self.event.hp_step {
            self.event.hp_step = step;
            self.event.rev += 1;
        }
        if tick >= self.event.ends_at && m.respawn_at == 0 {
            // It leaves: gone from the realm until the next one.
            let name = self.content.monster(m.kind).name.clone();
            self.wake(idx);
            let mm = &mut self.monsters[idx as usize];
            mm.respawn_at = u32::MAX;
            mm.target = NONE;
            self.dealt.remove(&idx);
            self.news.push(format!("{name} has slipped back through the rift."));
            self.end_event();
        }
    }

    /// Realm `k` is gone: an event boss out in it goes with it.
    pub(super) fn event_realm_gone(&mut self, k: usize) {
        let Some(idx) = self.event.idx.filter(|_| self.event.active && self.event.realm as usize == k) else { return };
        self.wake(idx);
        let m = &mut self.monsters[idx as usize];
        (m.respawn_at, m.target) = (u32::MAX, NONE);
        self.dealt.remove(&idx);
        self.end_event();
    }

    fn end_event(&mut self) {
        let e = &mut self.event;
        e.active = false;
        e.next_at = self.tick + secs(EVENT_EVERY_SECS);
        e.rev += 1;
    }

    /// Is this monster the world event's boss, alive and out? (Its loot is richer.)
    pub fn is_event_boss(&self, idx: u32) -> bool {
        self.event.active && self.event.idx == Some(idx)
    }

    /// The event boss fell: pass points for everyone who fought it, and the news.
    pub(super) fn event_slain(&mut self, ids: &[u32]) {
        let Some(idx) = self.event.idx else { return };
        let name = self.content.monster(self.monsters[idx as usize].kind).name.clone();
        for &id in ids {
            self.add_pass_points(id, jn::PASS_EVENT);
        }
        self.news.push(format!("{name} has been slain! {} fighters share its spoils.", ids.len()));
        // Its own dungeon (Register 3 M5): the way it came stays open where it fell.
        let (kind, at) = (self.monsters[idx as usize].kind, self.monsters[idx as usize].pos);
        if let Some(d) = self.content.dungeons.iter().position(|d| d.event && d.dropped_by.contains(&kind)) {
            if self.open_instance(d as u8, at, crate::dungeon::EVENT_PORTAL_SECS, 0) {
                self.news.push(format!("The way into {} stays open where it fell.", self.content.dungeons[d].name));
            }
        }
        self.end_event();
    }
}
