//! A resident's mind: a seeded persona and a three-layer brain.
//!
//! A brain receives `Senses` (what a client in its position would be sent) and returns an
//! `Input` plus `Command`s (what a client would send). It has no other access to the world,
//! which is the parity rule enforced by the type system.
//!
//! Layers:
//! - strategic  `pick_hunt`: what to do next with this life (Phase 0: which tier and camp)
//! - tactical   `think`, at 2 Hz: the activity state machine and target choice
//! - reactive   `act`, every tick under fire: dodge and aim, with human reaction delay and error

use crate::class::*;
use crate::config::*;
use crate::fx::*;
use crate::terrain::PORTAL_RADIUS;
use crate::item;
use crate::market::Side;
use crate::town;
use crate::rng::{below, chance, mix, roll, StateHash};
use crate::world::{BulletView, Character, Command, HazardView, Input, MonsterView, Senses, NONE};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Activity {
    /// Standing in town with nothing to do. The only interruptible state.
    Idle,
    ToHunt,
    Hunt,
    Retreat,
    ToTown,
    Bank,
    Workshop,
    Trade,
    /// Ready to leave: the seat manager takes the character offline.
    LogOut,
}

/// Who a resident is. Every field is derived from the account seed and never changes.
#[derive(Clone, Copy, Debug)]
pub struct Persona {
    pub courage: u8,
    pub greed: u8,
    pub diligence: u8,
    pub sociability: u8,
    pub craft: u8,
    pub aim_talent: u8,
    pub dodge_talent: u8,
    pub reaction_talent: u8,
    pub range_pref: u8,
}

impl Persona {
    pub fn from_seed(seed: u64) -> Self {
        let t = |i: u64| (mix(seed ^ i.wrapping_mul(0xD6E8_FEB8_6659_FD93)) >> 56) as u8;
        Self {
            courage: t(1),
            greed: t(2),
            diligence: t(3),
            sociability: t(4),
            craft: t(5),
            aim_talent: t(6),
            dodge_talent: t(7),
            reaction_talent: t(8),
            range_pref: t(9),
        }
    }
}

/// Reusable buffers so thinking allocates nothing after warm-up.
#[derive(Default)]
pub struct Scratch {
    pub monsters: Vec<MonsterView>,
    pub bullets: Vec<BulletView>,
    pub hazards: Vec<HazardView>,
    pub commands: Vec<Command>,
    pub crowd: Vec<(u32, V2)>,
    /// Path search buffers, shared by every brain (see `kernel::nav`).
    pub nav: crate::nav::Nav,
    /// The tick `nav.used` counts searches for: at most `PATHS_PER_TICK` a tick.
    pub nav_tick: u32,
}

pub struct Brain {
    pub seed: u64,
    pub persona: Persona,
    pub activity: Activity,
    pub until: u32,
    pub camp: u32,
    pub target: u32,
    pub wind_down: bool,
    /// When this character last came online, and how many breaks it has taken.
    pub awake_since: u32,
    pub rests: u32,
    /// Practice counters: what experience has taught this resident so far.
    pub shots: u32,
    pub exposure: u32,
    /// Believed price range per item, as (low, high).
    pub belief: [(i64, i64); ITEM_COUNT],
    seen_fills: [u32; ITEM_COUNT * 2],
    /// What the last market visit tried per item: 0 nothing, 1 buy, 2 sell.
    pending: [u8; ITEM_COUNT],
    strafe: bool,
    empty_looks: u8,
    /// The boss lair camp this resident has joined a party for (`NONE` when not in one), the
    /// boss itself, and until when the party holds before it gives up waiting.
    pub party: u32,
    pub party_boss: u32,
    pub party_until: u32,
    /// The party has gathered and gone in.
    pub party_in: bool,
    /// Herbs, ore and essence carried when it last set out: errands are due when this much
    /// more has been gathered, not counting what it keeps for its next upgrade.
    left_with: u32,
    last_mv: Option<Angle>,
    /// Where the last tick left us, and for how many ticks walking has got us nowhere.
    last_pos: V2,
    stuck: u8,
    /// While getting round an obstacle: which way we turn (+1 left, -1 right) and until when.
    detour: i8,
    detour_until: u32,
    /// Where we are walking to get round a wall (see `steer`), and until which tick that
    /// holds before it is planned again.
    way: V2,
    way_until: u32,
    /// Following a planned way round a wall: kept up until the straight line to where it is
    /// heading is open, so it never flips between the plan and walking into a dead end (the
    /// pacing back and forth along a lair wall Austin saw, 2026-12-13).
    routing: bool,
}

/// A skill grows with practice from a third of its talent toward the full talent.
fn skill(talent: u8, practice: u32, half_life: u32) -> u32 {
    let ceiling = talent as u32;
    let start = ceiling / 3;
    start + (ceiling - start) * practice / (practice + half_life)
}

const COMPASS: [Angle; 8] = [0, 8192, 16384, 24576, 32768, 40960, 49152, 57344];

/// How dangerous is standing at `pos` and moving along `mv` for the next few ticks?
fn danger(pos: V2, mv: Option<Angle>, speed: Fx, bullets: &[BulletView], hazards: &[HazardView]) -> i32 {
    let mut score = 0;
    // Ground that hurts or is about to: where would eight ticks of this move leave us, and
    // how far inside? Deeper is worse, so the way out is always the better move.
    if !hazards.is_empty() {
        let p = match mv {
            Some(a) => pos.step(a, (speed * 8) as i64),
            None => pos,
        };
        for h in hazards {
            let depth = h.depth(p, CHAR_RADIUS);
            if depth > 0 {
                score += 16 + depth / tenths(1);
            }
        }
    }
    for (ahead, weight) in [(2i32, 8), (4, 4), (7, 2)] {
        let p = match mv {
            Some(a) => pos.step(a, (speed * ahead) as i64),
            None => pos,
        };
        for b in bullets {
            if b.age as i32 + ahead > b.life as i32 {
                continue;
            }
            let bp = V2::new(b.pos.x + b.vel.x * ahead, b.pos.y + b.vel.y * ahead);
            if p.dist2(bp) <= sq(b.radius + CHAR_RADIUS + tenths(2)) {
                score += weight;
            }
        }
    }
    score
}

fn angle_gap(a: Angle, b: Angle) -> u32 {
    let d = a.wrapping_sub(b) as u32;
    d.min(65536 - d)
}

/// Pick the safest of ten candidate moves, preferring the one closest to what we wanted.
fn best_move(pos: V2, desired: Option<Angle>, speed: Fx, bullets: &[BulletView], hazards: &[HazardView]) -> Option<Angle> {
    let wanted = danger(pos, desired, speed, bullets, hazards);
    if wanted == 0 {
        return desired;
    }
    let mut best = (wanted, 0u32, desired);
    let mut consider = |mv: Option<Angle>| {
        let gap = match (mv, desired) {
            (Some(a), Some(d)) => angle_gap(a, d),
            (None, None) => 0,
            _ => 20000,
        };
        let cand = (danger(pos, mv, speed, bullets, hazards), gap, mv);
        if (cand.0, cand.1) < (best.0, best.1) {
            best = cand;
        }
    };
    consider(None);
    for a in COMPASS {
        consider(Some(a));
    }
    best.2
}

impl Brain {
    pub fn new(seed: u64) -> Self {
        let jitter = |item: usize, base: i64| base * (75 + below(mix(seed ^ (77 + item as u64)), 51) as i64) / 100;
        // Everyone starts from the default prices (`town::STACK_PRICES`), give or take.
        let d = |item: usize| town::STACK_PRICES[item];
        let belief = [HERB, ORE, ESSENCE, POTION].map(|item| (jitter(item, d(item) * 6 / 10).max(1), jitter(item, d(item) * 14 / 10).max(2)));
        Self {
            seed,
            persona: Persona::from_seed(seed),
            activity: Activity::Idle,
            until: 0,
            camp: 0,
            target: NONE,
            wind_down: false,
            awake_since: 0,
            rests: 0,
            shots: 0,
            exposure: 0,
            belief,
            seen_fills: [0; ITEM_COUNT * 2],
            pending: [0; ITEM_COUNT],
            strafe: false,
            empty_looks: 0,
            party: NONE,
            party_boss: NONE,
            party_until: 0,
            party_in: false,
            left_with: 0,
            last_mv: None,
            last_pos: V2::new(0, 0),
            stuck: 0,
            detour: 1,
            detour_until: 0,
            way: V2::new(0, 0),
            way_until: 0,
            routing: false,
        }
    }

    /// Called when the character comes online: stand in town for a moment, then get going.
    pub fn wake(&mut self, tick: u32) {
        self.activity = Activity::Idle;
        self.until = tick + below(roll(self.seed, tick, P_IDLE), secs(20));
        self.wind_down = false;
        self.awake_since = tick;
        self.target = NONE;
        self.last_mv = None;
    }

    pub fn interruptible(&self) -> bool {
        self.activity == Activity::Idle
    }

    // ---- Skills: seeded talent, improved by practice ------------------------------------------

    /// Ticks before a new bullet registers: 12 (400 ms) for the slowest down to 4 (133 ms).
    pub fn reaction_ticks(&self) -> u16 {
        12 - (skill(self.persona.reaction_talent, self.exposure, 6000) * 8 / 255) as u16
    }

    /// Largest aim error in binary angle units: about 14 degrees unskilled, under 1 at best.
    fn aim_spread(&self) -> u32 {
        150 + 2400 * (255 - skill(self.persona.aim_talent, self.shots, 3000)) / 255
    }

    /// Chance per tick, out of 1024, of not reacting to the bullets at all.
    fn lapse_per_1024(&self) -> u32 {
        360 * (255 - skill(self.persona.dodge_talent, self.exposure, 6000)) / 255
    }

    fn potion_pct(&self) -> i32 {
        35 + (255 - self.persona.courage as i32) / 8
    }

    fn flee_pct(&self) -> i32 {
        20 + (255 - self.persona.courage as i32) / 6
    }

    fn potion_target(&self) -> u32 {
        4 + (255 - self.persona.courage as u32) / 40
    }

    pub fn crafter(&self) -> bool {
        self.persona.craft >= 128
    }

    fn carry_cap(&self) -> u32 {
        16 + self.persona.greed as u32 / 8
    }

    // ---- Tactical layer -------------------------------------------------------------------

    pub fn think(&mut self, me: &Character, s: &Senses, sc: &mut Scratch) -> Input {
        let tick = s.tick();
        sc.commands.clear();
        if !me.alive() {
            // Killed: once respawned in town, run the errands before heading out again.
            self.activity = Activity::Bank;
            self.until = tick + RESPAWN + secs(3);
            self.target = NONE;
            return Input::default();
        }
        let tactical = tick.wrapping_add(me.id) % TACTICAL_EVERY == 0;
        let in_town = s.in_town(me.pos);
        let hp_pct = me.hp * 100 / me.max_hp();

        // Survival reflex outside town, whatever else is going on.
        if !in_town && me.inv[POTION] > 0 && me.potion_cd == 0 && hp_pct < self.potion_pct() {
            sc.commands.push(Command::UsePotion);
        }

        // Inside a dungeon (the Abyss the realm collapsed into, above all): fight what is
        // close, otherwise walk the way on toward the boss, as a player in there would.
        if let Some(slot) = s.terrain().pocket_at(me.pos).filter(|_| !matches!(self.activity, Activity::ToTown | Activity::Retreat)) {
            if tactical && self.must_flee(me, hp_pct) {
                self.activity = Activity::Retreat;
                self.target = NONE;
                return Input::default();
            }
            self.activity = Activity::Hunt;
            if tactical {
                s.monsters_near(me.pos, &mut sc.monsters);
                // Only what it can see: a wall hides a monster, as it does from a player.
                let map = s.terrain();
                // What can be hurt comes first: a boss behind its guards is left for the guards.
                let near = sc.monsters.iter().filter(|m| m.pos.dist2(me.pos) <= sq(tiles(11)) && map.line_open(me.pos, m.pos, 0, false)).min_by_key(|m| (m.untouchable, m.pos.dist2(me.pos), m.id));
                if self.target == NONE || s.monster(self.target, me.pos).is_none_or(|m| m.untouchable || !map.line_open(me.pos, m.pos, 0, false)) {
                    self.target = near.map_or(NONE, |m| m.id);
                }
            }
            // A sealed boss cannot be hurt: leave it, and go and stand by the nearest control
            // until it is set right (a resident within reach of one does that).
            let control = s.objective(slot, me.pos);
            if control.is_some_and(|(boss, _)| boss == self.target) {
                self.target = NONE;
            }
            let seen = if self.target != NONE { s.monster(self.target, me.pos) } else { None };
            if let (Some((_, at)), None) = (control, seen) {
                let desired = (me.pos.dist2(at) > sq(tiles(3))).then(|| me.pos.angle_to(at));
                return self.act(me, s, sc, tick, desired, None);
            }
            // The boss is down: out through the nearest way out, as a player would, and on to
            // the errands at home.
            if let Some(exit) = s.way_out(slot, me.pos).filter(|_| seen.is_none()) {
                if me.pos.dist2(exit) <= sq(PORTAL_RADIUS) {
                    sc.commands.push(Command::EnterRealm);
                    (self.activity, self.until) = (Activity::ToTown, tick);
                    return Input::default();
                }
                return self.act(me, s, sc, tick, Some(me.pos.angle_to(exit)), None);
            }
            let desired = match seen {
                Some(m) => Some(self.keep_range(me, m.pos, s.content())),
                None => s.terrain().pockets.get(slot).and_then(|p| p.onward(me.pos)).filter(|&to| to.dist2(me.pos) > sq(ONE / 2)).map(|to| me.pos.angle_to(to)),
            };
            return self.act(me, s, sc, tick, desired, seen);
        }

        if self.party != NONE {
            if in_town || matches!(self.activity, Activity::ToTown | Activity::Retreat | Activity::Bank) || tick >= self.party_until || !s.monster_alive(self.party_boss) {
                self.party = NONE;
                if !in_town && matches!(self.activity, Activity::Hunt | Activity::ToHunt) {
                    self.pick_hunt(me, s, tick);
                }
            } else {
                return self.raid(me, s, sc, tick, hp_pct, tactical);
            }
        }

        match self.activity {
            Activity::Idle => {
                if self.wind_down {
                    self.activity = Activity::LogOut;
                } else if tick >= self.until {
                    self.pick_hunt(me, s, tick);
                }
                self.stand(me, s, sc, tick)
            }
            Activity::LogOut => Input::default(),
            Activity::Bank => {
                if tick >= self.until {
                    sc.commands.push(Command::Deposit);
                    if self.wind_down {
                        self.activity = Activity::Idle;
                    } else {
                        self.enter_workshop(me, sc, tick);
                    }
                }
                self.stand(me, s, sc, tick)
            }
            Activity::Workshop => {
                if tick >= self.until {
                    self.enter_trade(me, s, sc, tick);
                }
                self.stand(me, s, sc, tick)
            }
            Activity::Trade => {
                if tick >= self.until {
                    // Orders may have filled while we stood here: try the upgrade once more.
                    sc.commands.push(Command::Upgrade);
                    self.activity = Activity::Idle;
                    // A short chat in town at most, then off to the portal again.
                    let lazy = self.persona.sociability as u32 * (255 - self.persona.diligence as u32) / 255;
                    self.until = tick + secs(2) + lazy * secs(8) / 255;
                }
                self.stand(me, s, sc, tick)
            }
            Activity::ToTown | Activity::Retreat => {
                // Home is one recall away, exactly as it is for a player with a hand on the key.
                if in_town {
                    self.activity = Activity::Bank;
                    self.until = tick + secs(3);
                } else {
                    sc.commands.push(Command::Recall);
                }
                Input::default()
            }
            Activity::ToHunt => {
                if in_town && !self.wind_down && s.realm_portal().is_none() {
                    // The realm has collapsed: wait about Pocket Dim, as a player would, and
                    // look again in a while.
                    self.activity = Activity::Idle;
                    self.until = tick + secs(20);
                    return self.stand(me, s, sc, tick);
                }
                if in_town && !self.wind_down {
                    // Walk to the portal and step through, as a player would; the walk to the
                    // camp starts from the glade.
                    let portal = s.realm_portal().unwrap_or(s.portal());
                    if me.pos.dist2(portal) <= sq(PORTAL_RADIUS) {
                        self.left_with = me.inv[HERB] + me.inv[ORE] + me.inv[ESSENCE];
                        sc.commands.push(Command::EnterRealm);
                        return Input::default();
                    }
                    let mv = self.steer(me, s, sc, tick, Some(me.pos.angle_to(portal)));
                    return Input { mv, ..Input::default() };
                }
                let camp = s.camps()[self.camp as usize].pos;
                if s.realm_of(camp) != s.realm_of(me.pos) {
                    // Landed in another realm than the one this hunt was planned for.
                    self.pick_hunt(me, s, tick);
                    return Input::default();
                }
                if tactical && (self.wind_down || self.must_flee(me, hp_pct)) {
                    self.activity = if self.wind_down { Activity::ToTown } else { Activity::Retreat };
                } else if me.pos.dist2(camp) < sq(tiles(9)) {
                    self.activity = Activity::Hunt;
                    self.empty_looks = 0;
                }
                self.act(me, s, sc, tick, Some(me.pos.angle_to(camp)), None)
            }
            Activity::Hunt => {
                if tactical {
                    if self.must_flee(me, hp_pct) {
                        self.activity = Activity::Retreat;
                        self.target = NONE;
                    } else if self.wind_down || self.errands_due(me, hp_pct) {
                        self.activity = Activity::ToTown;
                        self.target = NONE;
                    } else {
                        self.choose_target(me, s, sc, tick);
                    }
                }
                let seen = if self.target != NONE { s.monster(self.target, me.pos) } else { None };
                if seen.is_none() {
                    self.target = NONE;
                }
                let desired = match seen {
                    Some(m) => Some(self.keep_range(me, m.pos, s.content())),
                    None => {
                        let camp = s.camps()[self.camp as usize].pos;
                        (me.pos.dist2(camp) > sq(tiles(3))).then(|| me.pos.angle_to(camp))
                    }
                };
                self.act(me, s, sc, tick, desired, seen)
            }
        }
    }

    fn must_flee(&self, me: &Character, hp_pct: i32) -> bool {
        me.inv[POTION] == 0 && hp_pct < self.flee_pct()
    }

    fn errands_due(&self, me: &Character, hp_pct: i32) -> bool {
        // What it brought out with it (kept for an upgrade, say) doesn't count: only what it
        // has gathered since. Otherwise a resident saving ore would turn back at once.
        let carried = (me.inv[HERB] + me.inv[ORE] + me.inv[ESSENCE]).saturating_sub(self.left_with);
        carried >= self.carry_cap() || (me.inv[POTION] == 0 && hp_pct < 70)
    }

    fn choose_target(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32) {
        s.monsters_near(me.pos, &mut sc.monsters);
        // Walls hide monsters from residents as they do from players: only what is in sight.
        let map = s.terrain();
        // A boss lair is for a party: alone, a resident leaves it be, as a sensible player would.
        sc.monsters.retain(|m| !m.lair && map.line_open(me.pos, m.pos, 0, false));
        let nearest = sc.monsters.iter().min_by_key(|m| (m.pos.dist2(me.pos), m.id));
        match nearest {
            Some(m) => {
                // Stick with the current target while it lives and is in sight; otherwise take
                // the nearest.
                if self.target == NONE || s.monster(self.target, me.pos).is_none_or(|t| !map.line_open(me.pos, t.pos, 0, false)) {
                    self.target = m.id;
                }
                self.empty_looks = 0;
            }
            None => {
                self.target = NONE;
                self.empty_looks += 1;
                if self.empty_looks >= 3 {
                    self.pick_hunt(me, s, tick);
                }
            }
        }
        if chance(roll(self.seed, tick, P_STRAFE), 256) {
            self.strafe = !self.strafe;
        }
    }

    /// In a party for a boss lair: gather outside its room until enough of the party is there
    /// (or someone has already gone in), then go in together and fight what is in there.
    fn raid(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32, hp_pct: i32, tactical: bool) -> Input {
        if tactical && self.must_flee(me, hp_pct) {
            (self.party, self.activity, self.target) = (NONE, Activity::Retreat, NONE);
            return Input::default();
        }
        self.activity = Activity::Hunt;
        let lair = s.camps()[self.party as usize].pos;
        let room = crate::terrain::LAIR_HALF;
        let inside = |p: V2| (p.x - lair.x).abs() <= room && (p.y - lair.y).abs() <= room;
        let rally = lair.step(lair.angle_to(me.pos), (room + tiles(3)) as i64 * 14 / 10);
        if tactical {
            let map = s.terrain();
            // Ready: the party has gathered here, or the fight has already started.
            s.chars_near(me.id, lair, room * 2 + tiles(6), &mut sc.crowd);
            let started = sc.crowd.iter().any(|&(_, p)| inside(p));
            let ready = started || sc.crowd.len() + 1 >= PARTY_MIN;
            s.monsters_near(me.pos, &mut sc.monsters);
            let fight = |m: &MonsterView| map.line_open(me.pos, m.pos, 0, false) && (ready || !m.lair) && m.pos.dist2(me.pos) <= sq(tiles(9));
            if self.target == NONE || s.monster(self.target, me.pos).is_none_or(|m| !fight(&m)) {
                self.target = sc.monsters.iter().filter(|m| fight(m)).min_by_key(|m| (!m.lair as u8, m.pos.dist2(me.pos), m.id)).map_or(NONE, |m| m.id);
            }
            if ready && self.target == NONE && inside(me.pos) {
                // In the room and nothing left to fight here but the boss out of sight: on to it.
                self.target = if s.monster(self.party_boss, me.pos).is_some() { self.party_boss } else { NONE };
            }
            self.party_in |= ready;
        }
        let seen = if self.target != NONE { s.monster(self.target, me.pos) } else { None };
        let going_in = self.party_in;
        let desired = match seen {
            Some(m) => Some(self.keep_range(me, m.pos, s.content())),
            None if going_in => (me.pos.dist2(lair) > sq(tiles(2))).then(|| me.pos.angle_to(lair)),
            None => (me.pos.dist2(rally) > sq(ONE)).then(|| me.pos.angle_to(rally)),
        };
        self.act(me, s, sc, tick, desired, seen)
    }

    /// Close in, back off, or circle, depending on this resident's preferred range.
    fn keep_range(&self, me: &Character, target: V2, content: &crate::content::Content) -> Angle {
        // Never prefer to stand further off than the weapon reaches: a knight must close in.
        let reach = item::weapon_reach(content, me.class, me.equip[0]) * 3 / 4;
        // A long weapon is used at length: never nearer than three fifths of what it reaches.
        let long = if reach > tiles(4) { reach * 4 / 5 } else { 0 };
        let pref = (tiles(4) + self.persona.range_pref as i32 * tiles(5) / 255).max(long).min(reach);
        let me = me.pos;
        let to = me.angle_to(target);
        let d2 = me.dist2(target);
        if d2 > sq(pref + ONE) {
            to
        } else if d2 < sq(pref - ONE) {
            to.wrapping_add(HALF)
        } else if self.strafe {
            to.wrapping_add(QUARTER)
        } else {
            to.wrapping_sub(QUARTER)
        }
    }

    // ---- Strategic layer ------------------------------------------------------------------

    /// Decide where to hunt next. Among the tiers this character can handle, pick the one
    /// whose hour is believed to be worth most: loot at believed prices for the greedy,
    /// experience for the rest. This is what makes supply follow price.
    /// An admin brought this resident to where it now stands (`Harness::summon_residents`):
    /// drop the old plan. In a dungeon the dungeon rule takes over; in a realm it hunts there.
    pub fn summoned(&mut self, me: &Character, s: &Senses, tick: u32) {
        self.party = NONE;
        self.target = NONE;
        self.wind_down = false;
        if s.terrain().pocket_at(me.pos).is_none() {
            self.pick_hunt(me, s, tick);
        } else {
            self.activity = Activity::Hunt;
        }
    }

    /// An admin sent this resident home: one recall, then its errands in Pocket Dim.
    pub fn send_home(&mut self) {
        self.party = NONE;
        self.target = NONE;
        self.activity = Activity::ToTown;
    }

    fn pick_hunt(&mut self, me: &Character, s: &Senses, tick: u32) {
        let bold = (self.persona.courage > 190) as u8;
        let mut cap = 1;
        for t in 2..=MAX_TIER {
            if me.level >= tier_level(t) && me.weapon + bold >= t - 1 {
                cap = t;
            }
        }
        if me.inv[POTION] == 0 && cap > 1 {
            cap -= 1; // out of potions: play it safer
        }
        let mid = |item: usize| (self.belief[item].0 + self.belief[item].1) / 2;
        let greed = self.persona.greed as i64;
        let (mut tier, mut best_score) = (1, i64::MIN);
        for t in 1..=cap {
            let (herb, ore, essence) = DROPS[t as usize - 1];
            let loot = (herb as i64 * mid(HERB) + ore as i64 * mid(ORE) + essence as i64 * mid(ESSENCE)) / 100;
            let xp = 80 * t as i64 * t as i64;
            let ticks = monster_hp(t) as i64 * TICK_HZ as i64 / me.dps().max(1) + 60;
            let score = (greed * loot + (255 - greed) * xp) / ticks;
            if score >= best_score {
                (tier, best_score) = (t, score);
            }
        }
        let r = roll(self.seed, tick, P_PICK);
        if tier > 1 && chance(r, 100) {
            tier -= 1; // an easy run now and then
        }
        // Hunting grounds in the realm it is in, or is about to take the portal to.
        let realm = if s.in_town(me.pos) { s.realm_portal().and_then(|p| (0..crate::terrain::REALMS).find(|&k| s.terrain().realm_portal(k) == p)) } else { s.realm_of(me.pos) }.unwrap_or(0) as u8;
        let all = s.camps();
        let mut ids: Vec<u32> = (0..all.len() as u32).filter(|&i| all[i as usize].realm == realm && !all[i as usize].boss).collect();
        if ids.is_empty() {
            ids = (0..all.len() as u32).collect();
        }
        let camps: Vec<&crate::world::Camp> = ids.iter().map(|&i| &all[i as usize]).collect();
        let n = camps.len() as u32;
        let mut best = NONE;
        let mut best_d = i64::MAX;
        for k in 0..6 {
            let idx = below(roll(self.seed, tick, P_PICK + 1 + k), n);
            let camp = &camps[idx as usize];
            let d = camp.pos.dist2(me.pos);
            if camp.tier == tier && d < best_d {
                best = idx;
                best_d = d;
            }
        }
        if best == NONE {
            let start = below(r, n);
            best = (0..n).map(|i| (start + i) % n).find(|&i| camps[i as usize].tier == tier).unwrap_or(start);
        }
        self.camp = ids[best as usize];
        self.target = NONE;
        self.empty_looks = 0;
        self.activity = Activity::ToHunt;
    }

    // ---- Town errands ---------------------------------------------------------------------

    fn enter_workshop(&mut self, me: &Character, sc: &mut Scratch, tick: u32) {
        self.activity = Activity::Workshop;
        self.until = tick + secs(2);
        // Brewing is a trade: only residents with the affinity for it can do it.
        let potions = if self.crafter() { me.inv[HERB] / HERBS_PER_POTION } else { 0 };
        if potions > 0 {
            sc.commands.push(Command::Craft { potions });
        }
        sc.commands.push(Command::Upgrade);
    }

    fn enter_trade(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32) {
        self.activity = Activity::Trade;
        self.until = tick + secs(4);
        sc.commands.push(Command::CancelOrders);
        self.learn_prices(me, s);

        let crafter = self.crafter();
        let want = self.potion_target();
        // Brewing pays when a potion is believed to sell for more than the herbs in it.
        let brewing_pays = self.belief[POTION].0 > HERBS_PER_POTION as i64 * self.belief[HERB].1;
        let (ore_need, essence_need, fee) =
            if me.weapon < MAX_WEAPON { upgrade_cost(me.weapon) } else { (0, 0, 0) };
        self.pending = [0; ITEM_COUNT];

        let _ = (brewing_pays, fee);
        // Sell what this character has no use for, at the Market's guide price. Residents
        // never buy anything there (Austin): they only bring goods for players.
        let surplus = [
            if crafter { 0 } else { me.inv[HERB] },
            me.inv[ORE].saturating_sub(ore_need),
            me.inv[ESSENCE].saturating_sub(essence_need),
            me.inv[POTION].saturating_sub(want + 2),
        ];
        for (item, &qty) in surplus.iter().enumerate() {
            if qty > 0 {
                let price = s.price(town::stackable(item));
                sc.commands.push(Command::Place { item, side: Side::Sell, qty, price });
                self.pending[item] = 2;
            }
        }
        let placed = self.pending.iter().filter(|&&p| p != 0).count();
        self.trade_goods(me, s, sc, tick, placed);
    }

    /// Goods at the Market. Residents never buy gear (they wear what they loot); they bring
    /// the realm's goods to market for players: loot from their pack they have no use for
    /// (realm drops, old gear, keys, bank tokens) and pet eggs, each at its guide price.
    fn trade_goods(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32, placed: usize) {
        let mut free = town::OFFER_SLOTS.saturating_sub(placed);
        let greed = self.persona.greed as i64;
        // At the Market's guide price (which follows what sells).
        let _ = (greed, tick);
        let ask = |code: u64, _n: u32| s.price(code).max(1);
        for (r, &n) in s.eggs(me.id).iter().enumerate() {
            if free > 0 && n > 0 {
                let code = town::egg_code(r as u8);
                sc.commands.push(Command::Offer { slot: 255, code, buy: false, qty: n, price: ask(code, 20 + r as u32) });
                free -= 1;
            }
        }
        for (k, &code) in me.pack.iter().enumerate() {
            if free == 0 {
                break;
            }
            if item::item(code).is_none() || !town::tradeable(code) {
                continue;
            }
            sc.commands.push(Command::Offer { slot: 255, code, buy: false, qty: 1, price: ask(code, k as u32) });
            free -= 1;
        }
    }

    /// Update price beliefs from what happened to the last orders and from the public ticker.
    fn learn_prices(&mut self, me: &Character, s: &Senses) {
        let fills = s.fills(me.id);
        for item in 0..ITEM_COUNT {
            let (mut lo, mut hi) = self.belief[item];
            let bought = fills[item] != self.seen_fills[item];
            let sold = fills[ITEM_COUNT + item] != self.seen_fills[ITEM_COUNT + item];
            match self.pending[item] {
                // A fill says the belief was about right: tighten it.
                1 if bought => (lo, hi) = (lo + (hi - lo) / 10, hi - (hi - lo) / 10),
                2 if sold => (lo, hi) = (lo + (hi - lo) / 10, hi - (hi - lo) / 10),
                // A miss says the market is elsewhere: bid higher, or ask lower.
                1 => (lo, hi) = (lo + lo / 12 + 1, hi + hi / 12 + 1),
                2 => (lo, hi) = (lo - lo / 12, hi - hi / 12),
                _ => {}
            }
            let last = s.quote(item).last;
            if last > 0 {
                let drift = (last - (lo + hi) / 2) / 4;
                lo += drift;
                hi += drift;
            }
            lo = lo.max(1);
            self.belief[item] = (lo, hi.max(lo + 1));
        }
        self.seen_fills = fills;
    }


    // ---- Reactive layer -------------------------------------------------------------------

    fn act(
        &mut self,
        me: &Character,
        s: &Senses,
        sc: &mut Scratch,
        tick: u32,
        desired: Option<Angle>,
        target: Option<MonsterView>,
    ) -> Input {
        let ability = me.ability();
        let mut desired = desired;
        // A healer goes to whoever is badly hurt and out of its reach.
        let mend = if ability.heal_radius > 0 { ability.heal_radius } else { tiles(4) };
        let hurt = if ability.blesses() && !s.in_town(me.pos) { s.wounded_near(me.id, me.pos, tiles(9)) } else { None };
        if let Some((at, pct)) = hurt {
            if ability.heal > 0 && pct < 50 && me.pos.dist2(at) > sq(mend * 3 / 4) {
                desired = Some(me.pos.angle_to(at));
            }
        }
        let mut mv = desired;
        s.bullets_near(me.pos, &mut sc.bullets);
        s.hazards_near(me.pos, &mut sc.hazards);
        // Something of the enemy's that shots can break, in reach: it goes first.
        let weapon = item::weapon_reach(s.content(), me.class, me.equip[0]);
        let breakable = sc.hazards.iter().filter(|h| h.breakable && h.pos.dist2(me.pos) <= sq(weapon) && s.terrain().line_open(me.pos, h.pos, 0, false)).min_by_key(|h| h.pos.dist2(me.pos)).map(|h| h.pos);
        // A bullet or a warning younger than the reaction delay has not registered yet.
        let react = self.reaction_ticks();
        sc.bullets.retain(|b| b.age >= react);
        sc.hazards.retain(|h| h.len > 0 && h.age >= react);
        if !sc.bullets.is_empty() || !sc.hazards.is_empty() {
            self.exposure += !sc.bullets.is_empty() as u32;
            mv = if chance(roll(self.seed, tick, P_DODGE), self.lapse_per_1024()) {
                self.last_mv // a lapse: keep doing whatever we were doing
            } else {
                best_move(me.pos, desired, me.speed(), &sc.bullets, &sc.hazards)
            };
        }
        let pressed = !sc.bullets.is_empty();
        let mv = self.steer(me, s, sc, tick, mv);
        self.last_mv = mv;

        let mut input = Input { mv, ..Input::default() };
        let ready = me.ability_cd == 0 && me.mp >= ability.cost as i32 && !s.in_town(me.pos);
        // A healer mends when it is hurt or someone in its reach is, with or without a target.
        let ally_hurt = hurt.is_some_and(|(at, pct)| pct < 65 && me.pos.dist2(at) <= sq(mend));
        if ready && ability.blesses() && (me.hp * 100 < me.max_hp() * 65 || ally_hurt) {
            input.ability = true;
        }
        // A shield goes up when shots are coming and it is down, not on a whim.
        if ready && ability.ward > 0 && me.ward == 0 && pressed && me.hp * 100 < me.max_hp() * 90 {
            input.ability = true;
        }
        if let Some(m) = target {
            let d2 = me.pos.dist2(m.pos);
            // Offensive abilities: used when in reach, on a seeded whim rather than on cooldown.
            let reach = if ability.reach > 0 { ability.reach } else { s.content().shot(ability.shot_in(s.content())).range() };
            if ready && ability.shots > 0 && d2 <= sq(reach) && chance(roll(self.seed, tick, P_CAST), 40) {
                input.ability = true;
                input.reach = (d2.isqrt() * 4 / ONE as i64).min(255) as u8;
            }
            // A blessing on yourself (Berserk, Speedy, Armored...): when a fight is on.
            if ready && ability.shots == 0 && !ability.blesses() && d2 <= sq(item::weapon_reach(s.content(), me.class, me.equip[0])) && chance(roll(self.seed, tick, P_CAST), 20) {
                input.ability = true;
            }
            if d2 <= sq(item::weapon_reach(s.content(), me.class, me.equip[0])) || input.ability {
                let spread = self.aim_spread();
                let error = below(roll(self.seed, tick, P_AIM), 2 * spread + 1) as i32 - spread as i32;
                input.aim = me.pos.angle_to(m.pos).wrapping_add(error as u16);
                input.fire = d2 <= sq(item::weapon_reach(s.content(), me.class, me.equip[0]));
                if me.can_fire() {
                    self.shots += 1;
                }
            }
        }
        if let Some(at) = breakable {
            input.aim = me.pos.angle_to(at);
            input.fire = true;
        }
        input
    }

    // ---- Steering: personal space, walls, corners --------------------------------------------

    /// Standing still, apart from stepping out of anyone we are standing on.
    fn stand(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32) -> Input {
        Input { mv: self.steer(me, s, sc, tick, None), ..Input::default() }
    }

    /// Turn a wanted move into one that keeps out of other characters, steers round walls
    /// and gets out of corners. Sees only what a client sees: nearby characters and the map.
    fn steer(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32, mv: Option<Angle>) -> Option<Angle> {
        let pos = me.pos;
        let moved = pos.dist2(self.last_pos);
        self.last_pos = pos;

        // Walls in the way: find a way round them (the same path search monsters use) toward
        // a point far along where we want to go, and follow it. Re-planned twice a second, or
        // as soon as the waypoint is reached.
        if sc.nav_tick != tick {
            (sc.nav_tick, sc.nav.used) = (tick, 0);
        }
        let mv = mv.map(|want| {
            let mut a = want;
            let map = s.terrain();
            // A wall a few tiles ahead starts a detour; only a clear line all the way to the
            // point it plans for ends it. Ending it as soon as the next few tiles were open
            // sent a resident at a lair's doorway straight back into the lair (open floor
            // ahead, but a dead end), then the plan brought it back to the door, and so on.
            let goal = pos.step(want, tiles(20) as i64);
            if !map.line_open(pos, pos.step(want, tiles(4) as i64), tenths(3), true) {
                self.routing = true;
            } else if self.routing && map.line_open(pos, goal, tenths(3), true) {
                self.routing = false;
            }
            let has_way = pos.dist2(self.way) > sq(ONE / 3);
            if !self.routing {
                self.way_until = 0;
            } else if tick < self.way_until && has_way {
                a = pos.angle_to(self.way);
            } else if sc.nav.used < PATHS_PER_TICK {
                match sc.nav.route(map, pos, goal, tenths(3)) {
                    Some(w) => {
                        (self.way, self.way_until) = (w, tick + 15);
                        a = pos.angle_to(w);
                    }
                    None => (self.way_until, self.routing) = (0, false),
                }
            } else if has_way && self.way_until != 0 {
                // No search left this tick: keep to the old way a little longer.
                self.way_until = tick + 3;
                a = pos.angle_to(self.way);
            }
            a
        });

        // Personal space: every neighbour closer than PERSONAL_SPACE pushes us away, harder
        // the closer it is.
        s.chars_near(me.id, pos, PERSONAL_SPACE, &mut sc.crowd);
        let want = PERSONAL_SPACE as i64;
        let (mut px, mut py) = (0i64, 0i64);
        for &(id, p) in &sc.crowd {
            let (dx, dy) = ((pos.x - p.x) as i64, (pos.y - p.y) as i64);
            let d = (dx * dx + dy * dy).isqrt();
            if d == 0 {
                // Exactly on top of each other: part along a direction picked from the ids.
                let a = (mix((me.id as u64) << 32 | id as u64) & 0xFFFF) as Angle;
                let v = V2::new(0, 0).step(a, want);
                (px, py) = (px + v.x as i64, py + v.y as i64);
            } else if d < want {
                (px, py) = (px + dx * (want - d) / d, py + dy * (want - d) / d);
            }
        }
        let crowded = px * px + py * py > sq(PERSONAL_SPACE / 4);
        let mut out = match mv {
            Some(a) if px != 0 || py != 0 => {
                let v = V2::new(0, 0).step(a, ONE as i64);
                let (x, y) = (v.x as i64 + px * 2, v.y as i64 + py * 2);
                Some(if x == 0 && y == 0 { a } else { atan2(y as Fx, x as Fx) })
            }
            Some(a) => Some(a),
            None if crowded => Some(atan2(py as Fx, px as Fx)),
            None => None,
        };
        let Some(mut a) = out else {
            self.stuck = 0;
            return None;
        };

        // Stuck: trying to walk but hardly moving, so we are pressed into a wall or a corner.
        // Pick a side and go round for a while.
        if moved < sq(me.speed() / 4) {
            self.stuck = self.stuck.saturating_add(1);
        } else {
            self.stuck = 0;
        }
        if self.stuck >= 8 && tick >= self.detour_until {
            self.detour = if chance(roll(self.seed, tick, P_DETOUR), 512) { 1 } else { -1 };
            self.detour_until = tick + secs(1) + below(roll(self.seed, tick, P_DETOUR + 1), secs(1));
            self.stuck = 0;
        }
        if tick < self.detour_until {
            a = a.wrapping_add((self.detour as i32 * (QUARTER as i32 + QUARTER as i32 / 2)) as Angle);
        }

        // Walls: look a tile ahead and turn toward the nearest open way, on the detour side
        // first.
        let open = |a: Angle| s.walkable(pos.step(a, (ONE / 2) as i64)) && s.walkable(pos.step(a, ONE as i64));
        if !open(a) {
            let side = self.detour as i32;
            let found = (1..=12).flat_map(|k| [side * k, -side * k]).map(|k| a.wrapping_add((k * 2048) as Angle)).find(|&c| open(c));
            if let Some(c) = found {
                a = c;
            }
        }
        out = Some(a);
        out
    }

    pub fn hash_into(&self, h: &mut StateHash) {
        h.put(self.activity as u64 | (self.until as u64) << 8 | (self.camp as u64) << 40);
        h.put(self.party as u64 | (self.party_until as u64) << 32);
        h.put(self.shots as u64 | (self.exposure as u64) << 32);
        for &(lo, hi) in &self.belief {
            h.put(lo as u64 ^ (hi as u64) << 32);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::device::{MARK_CONE, MARK_LINE, MARK_RING};

    fn hazard(shape: u8, len: Fx, width: u16, heading: Angle) -> HazardView {
        HazardView { pos: V2::new(tiles(50), tiles(50)), shape, len, width, heading, age: 30, breakable: false }
    }

    /// Walk a resident by `best_move` alone until it is out, or 90 ticks pass.
    fn walk_out(h: HazardView, from: V2, wanted: Option<Angle>) -> (bool, u32) {
        let (mut p, speed) = (from, ONE / 8);
        for t in 0..90 {
            if h.depth(p, CHAR_RADIUS) == 0 {
                return (true, t);
            }
            if let Some(a) = best_move(p, wanted, speed, &[], &[h]) {
                p = p.step(a, speed as i64);
            }
        }
        (false, 90)
    }

    #[test]
    fn a_resident_walks_out_of_warned_ground_by_the_short_way() {
        let c = V2::new(tiles(50), tiles(50));
        // A ring three tiles wide, standing two tiles east of its middle, wanting to stand
        // still: out by the east, a little over a tile, not across the middle.
        let ring = hazard(MARK_RING, tiles(3), 0, 0);
        let (out, ticks) = walk_out(ring, V2::new(c.x + tiles(2), c.y), None);
        assert!(out && ticks <= 16, "out of a ring in {ticks} ticks");
        // A cone of 60 degrees pointing east, standing in it three tiles out: out sideways.
        let cone = hazard(MARK_CONE, tiles(8), 60, 0);
        let (out, ticks) = walk_out(cone, V2::new(c.x + tiles(3), c.y + tenths(5)), None);
        assert!(out && ticks <= 30, "out of a cone in {ticks} ticks");
        assert_eq!(cone.depth(V2::new(c.x - tiles(3), c.y), CHAR_RADIUS), 0, "behind a cone is safe");
        // A line two tiles wide, ten long: standing on it, wanting to walk along it.
        let line = hazard(MARK_LINE, tiles(10), 20, 0);
        let (out, ticks) = walk_out(line, V2::new(c.x + tiles(4), c.y + tenths(3)), Some(0));
        assert!(out && ticks <= 20, "off a line in {ticks} ticks");
        assert_eq!(line.depth(V2::new(c.x + tiles(4), c.y + tiles(3)), CHAR_RADIUS), 0, "beside a line is safe");
        // And nobody walks into one: wanting to go west through the ring from outside it.
        let outside = V2::new(c.x + tiles(3) + CHAR_RADIUS + tenths(2), c.y);
        let mv = best_move(outside, Some(HALF), ONE / 8, &[], &[ring]);
        let after = mv.map_or(outside, |a| outside.step(a, (ONE / 8 * 8) as i64));
        assert_eq!(ring.depth(after, CHAR_RADIUS), 0, "a resident does not walk into warned ground");
    }
}
