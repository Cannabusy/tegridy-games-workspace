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
use crate::market::Side;
use crate::rng::{below, chance, mix, roll, StateHash};
use crate::world::{BulletView, Character, Command, Input, MonsterView, Senses, NONE};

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
    pub commands: Vec<Command>,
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
    last_mv: Option<Angle>,
}

/// A skill grows with practice from a third of its talent toward the full talent.
fn skill(talent: u8, practice: u32, half_life: u32) -> u32 {
    let ceiling = talent as u32;
    let start = ceiling / 3;
    start + (ceiling - start) * practice / (practice + half_life)
}

const COMPASS: [Angle; 8] = [0, 8192, 16384, 24576, 32768, 40960, 49152, 57344];

/// How dangerous is standing at `pos` and moving along `mv` for the next few ticks?
fn danger(pos: V2, mv: Option<Angle>, speed: Fx, bullets: &[BulletView]) -> i32 {
    let mut score = 0;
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
fn best_move(pos: V2, desired: Option<Angle>, speed: Fx, bullets: &[BulletView]) -> Option<Angle> {
    let wanted = danger(pos, desired, speed, bullets);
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
        let cand = (danger(pos, mv, speed, bullets), gap, mv);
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
        let belief = [
            (jitter(HERB, 20), jitter(HERB, 60)),
            (jitter(ORE, 40), jitter(ORE, 120)),
            (jitter(ESSENCE, 200), jitter(ESSENCE, 600)),
            (jitter(POTION, 90), jitter(POTION, 240)),
        ];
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
            last_mv: None,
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

        match self.activity {
            Activity::Idle => {
                if self.wind_down {
                    self.activity = Activity::LogOut;
                } else if tick >= self.until {
                    self.pick_hunt(me, s, tick);
                }
                Input::default()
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
                Input::default()
            }
            Activity::Workshop => {
                if tick >= self.until {
                    self.enter_trade(me, s, sc, tick);
                }
                Input::default()
            }
            Activity::Trade => {
                if tick >= self.until {
                    // Orders may have filled while we stood here: try the upgrade once more.
                    sc.commands.push(Command::Upgrade);
                    self.activity = Activity::Idle;
                    let lazy = self.persona.sociability as u32 * (255 - self.persona.diligence as u32) / 255;
                    self.until = tick + secs(2) + lazy * secs(40) / 255;
                }
                Input::default()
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
                if in_town && !self.wind_down {
                    // Through the portal first; the walk to the camp starts from the glade.
                    sc.commands.push(Command::EnterRealm);
                    return Input::default();
                }
                let camp = s.camps()[self.camp as usize].pos;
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
        let carried = me.inv[HERB] + me.inv[ORE] + me.inv[ESSENCE];
        carried >= self.carry_cap() || (me.inv[POTION] == 0 && hp_pct < 70)
    }

    fn choose_target(&mut self, me: &Character, s: &Senses, sc: &mut Scratch, tick: u32) {
        s.monsters_near(me.pos, &mut sc.monsters);
        let nearest = sc.monsters.iter().min_by_key(|m| (m.pos.dist2(me.pos), m.id));
        match nearest {
            Some(m) => {
                // Stick with the current target while it lives; otherwise take the nearest.
                if self.target == NONE || s.monster(self.target, me.pos).is_none() {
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

    /// Close in, back off, or circle, depending on this resident's preferred range.
    fn keep_range(&self, me: &Character, target: V2, content: &crate::content::Content) -> Angle {
        // Never prefer to stand further off than the weapon reaches: a knight must close in.
        let reach = me.weapon_def().range(content) * 3 / 4;
        let pref = (tiles(4) + self.persona.range_pref as i32 * tiles(5) / 255).min(reach);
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
            let loot = monster_gold(t)
                + (herb as i64 * mid(HERB) + ore as i64 * mid(ORE) + essence as i64 * mid(ESSENCE)) / 100;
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
        let camps = s.camps();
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
        self.camp = best;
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

        // Sell what this character has no use for.
        let surplus = [
            if crafter { 0 } else { me.inv[HERB] },
            me.inv[ORE].saturating_sub(ore_need),
            me.inv[ESSENCE].saturating_sub(essence_need),
            me.inv[POTION].saturating_sub(want + 2),
        ];
        for (item, &qty) in surplus.iter().enumerate() {
            if qty > 0 {
                let price = self.price(item, Side::Sell, tick);
                sc.commands.push(Command::Place { item, side: Side::Sell, qty, price });
                self.pending[item] = 2;
            }
        }

        // Buy what it needs, keeping the next upgrade fee in reserve.
        let mut budget = (me.bank - fee).max(0) * 8 / 10;
        let needs = [
            if crafter && (brewing_pays || me.inv[POTION] < want) { 9 } else { 0 },
            ore_need.saturating_sub(me.inv[ORE]),
            essence_need.saturating_sub(me.inv[ESSENCE]),
            want.saturating_sub(me.inv[POTION]),
        ];
        for item in [POTION, ORE, ESSENCE, HERB] {
            if needs[item] == 0 || self.pending[item] != 0 {
                continue;
            }
            let price = self.price(item, Side::Buy, tick);
            let qty = needs[item].min((budget / price) as u32);
            if qty > 0 {
                budget -= price * qty as i64;
                sc.commands.push(Command::Place { item, side: Side::Buy, qty, price });
                self.pending[item] = 1;
            }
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

    /// Draw a price from the belief range. Greed leans asks high and bids low.
    fn price(&self, item: usize, side: Side, tick: u32) -> i64 {
        let (lo, hi) = self.belief[item];
        let u = below(roll(self.seed, tick, P_PRICE + item as u32), 1025) as i64;
        let g = self.persona.greed as i64;
        let u = match side {
            Side::Sell => u + (1024 - u) * g / 512,
            Side::Buy => u - u * g / 512,
        };
        (lo + (hi - lo) * u / 1024).max(1)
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
        let mut mv = desired;
        s.bullets_near(me.pos, &mut sc.bullets);
        // A bullet younger than the reaction delay has not registered yet.
        let react = self.reaction_ticks();
        sc.bullets.retain(|b| b.age >= react);
        if !sc.bullets.is_empty() {
            self.exposure += 1;
            mv = if chance(roll(self.seed, tick, P_DODGE), self.lapse_per_1024()) {
                self.last_mv // a lapse: keep doing whatever we were doing
            } else {
                best_move(me.pos, desired, me.speed(), &sc.bullets)
            };
        }
        self.last_mv = mv;

        let mut input = Input { mv, ..Input::default() };
        let ability = &class(me.class).ability;
        let ready = me.ability_cd == 0 && me.mp >= ability.cost as i32 && !s.in_town(me.pos);
        // A healer mends when hurt, with or without a target.
        if ready && ability.heal > 0 && me.hp * 100 < me.max_hp() * 65 {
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
            if d2 <= sq(me.weapon_def().range(s.content())) || input.ability {
                let spread = self.aim_spread();
                let error = below(roll(self.seed, tick, P_AIM), 2 * spread + 1) as i32 - spread as i32;
                input.aim = me.pos.angle_to(m.pos).wrapping_add(error as u16);
                input.fire = d2 <= sq(me.weapon_def().range(s.content()));
                if me.can_fire() {
                    self.shots += 1;
                }
            }
        }
        input
    }

    pub fn hash_into(&self, h: &mut StateHash) {
        h.put(self.activity as u64 | (self.until as u64) << 8 | (self.camp as u64) << 40);
        h.put(self.shots as u64 | (self.exposure as u64) << 32);
        for &(lo, hi) in &self.belief {
            h.put(lo as u64 ^ (hi as u64) << 32);
        }
    }
}
