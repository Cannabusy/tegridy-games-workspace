//! Enemies and bosses, as data.
//!
//! An enemy is a list of phases. Each phase applies below a share of its health, and has a
//! way of moving and a set of attacks. An attack names a shot type, how many, how spread, how
//! often, and how it is aimed. A boss is simply an enemy with several phases and more health:
//! nothing in the engine is special-cased for one.
//!
//! Every number is in the units the content files and the editor use (tiles, ticks, tenths of
//! a degree, percent); the accessors turn them into fixed point where the simulation needs it.

use crate::fx::*;

/// Tenths of a degree as a binary angle.
#[inline]
pub fn deg_x10(d: i32) -> Angle {
    (d as i64 * 65536 / 3600) as Angle
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Aim {
    /// At its target, offset by this angle (tenths of a degree).
    Target(i32),
    /// A direction that turns by this much each time the attack fires: spirals and sweeps.
    Spin(i32),
    /// Always this compass direction (tenths of a degree), wherever its target is: walls of
    /// bullets, lanes, crosses.
    Fixed(i32),
    /// Somewhere within this arc (tenths of a degree) centred on its target, new every
    /// volley; 3600 is anywhere at all.
    Random(i32),
}

impl Aim {
    pub fn index(&self) -> usize {
        match self {
            Aim::Target(_) => 0,
            Aim::Spin(_) => 1,
            Aim::Fixed(_) => 2,
            Aim::Random(_) => 3,
        }
    }

    /// The one number each kind carries (tenths of a degree).
    pub fn angle(&self) -> i32 {
        match *self {
            Aim::Target(d) | Aim::Spin(d) | Aim::Fixed(d) | Aim::Random(d) => d,
        }
    }

    pub fn of(index: usize, angle: i32) -> Aim {
        match index {
            0 => Aim::Target(angle),
            1 => Aim::Spin(angle),
            2 => Aim::Fixed(angle),
            _ => Aim::Random(angle),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// Close to this many tiles and hold there.
    Chase(i32),
    /// Circle the target at this many tiles.
    Circle(i32),
    Still,
    /// Keep at least this many tiles away: back off when the target comes closer.
    Flee(i32),
    /// Hold at this many tiles, then rush the target: two seconds waiting, one second at
    /// three times its speed (`CHARGE_CYCLE`, `CHARGE_RUSH`).
    Charge(i32),
    /// Stand still, and every three seconds appear this many tiles from the target, on a
    /// side of its own choosing (`BLINK_EVERY`).
    Blink(i32),
}

pub const MOVE_NAMES: [&str; 6] = ["chase", "circle", "still", "flee", "charge", "blink"];
pub const AIM_NAMES: [&str; 4] = ["target", "spin", "fixed", "random"];
/// A charger's cycle and how much of its end is the rush; a blinker's beat. In ticks.
pub const CHARGE_CYCLE: u32 = 90;
pub const CHARGE_RUSH: u32 = 30;
pub const BLINK_EVERY: u32 = 90;

impl Move {
    pub fn index(&self) -> usize {
        match self {
            Move::Chase(_) => 0,
            Move::Circle(_) => 1,
            Move::Still => 2,
            Move::Flee(_) => 3,
            Move::Charge(_) => 4,
            Move::Blink(_) => 5,
        }
    }

    pub fn distance(&self) -> i32 {
        match *self {
            Move::Chase(d) | Move::Circle(d) | Move::Flee(d) | Move::Charge(d) | Move::Blink(d) => d,
            Move::Still => 0,
        }
    }

    pub fn of(index: usize, distance: i32) -> Move {
        match index {
            0 => Move::Chase(distance),
            1 => Move::Circle(distance),
            3 => Move::Flee(distance),
            4 => Move::Charge(distance),
            5 => Move::Blink(distance),
            _ => Move::Still,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Attack {
    /// Which of the content's shots it fires.
    pub shot: u16,
    pub count: u8,
    /// Tenths of a degree between neighbouring bullets. 0 with a count over 1 is an even ring.
    pub spread_x10: i32,
    /// Ticks between volleys, and where in that cycle this attack fires.
    pub period: u16,
    pub offset: u16,
    pub aim: Aim,
    /// Damage as a percentage of the standard for the enemy's tier.
    pub dmg_pct: u16,
    /// A status effect a hit gives (`status::*`, or `class::NO_STATUS`), for this many
    /// tenths of a second.
    pub inflict: u8,
    pub inflict_x10: u8,
    /// A telegraph: a device row with a `mark`, plus one (0: none). The mark shows for its
    /// life before the attack fires, where the attack will go; the aim is fixed when the
    /// mark appears, and the enemy stands still until it has fired. An attack whose mark
    /// could not be shown does not fire.
    pub warn: u16,
}

impl Attack {
    pub fn new(shot: u16) -> Attack {
        Attack { shot, count: 1, spread_x10: 0, period: 40, offset: 0, aim: Aim::Target(0), dmg_pct: 100, inflict: crate::class::NO_STATUS, inflict_x10: 0, warn: 0 }
    }

    #[inline]
    pub fn spread(&self) -> Angle {
        deg_x10(self.spread_x10)
    }
}

/// A shield a phase starts with: it takes the damage first. Break it before its time runs
/// out and the enemy is staggered (stunned and Exposed); fail and it heals.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shield {
    /// Its size, in percent of the enemy's full health.
    pub hp_pct: u16,
    /// How long the players have, and how long the stagger lasts (tenths of a second).
    pub secs_x10: u16,
    pub stagger_x10: u16,
    /// What it heals if the shield outlasts the clock, in percent of full health.
    pub heal_pct: u8,
}

/// Helpers a phase calls in when it starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Adds {
    /// Which enemy, how many, and how far round it they appear (tenths of a tile).
    pub kind: u16,
    pub count: u8,
    pub radius_x10: u8,
    /// While any of them lives, nothing hurts the one that called them.
    pub guarded: bool,
}

/// Something an enemy leaves on the ground while a phase lasts: a device row (`device.rs`)
/// that works against players. Arena hazards.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Hazard {
    pub device: u16,
    /// How many each time, how far from the enemy at most (tenths of a tile), and how often
    /// (ticks; 0: once, when the phase starts).
    pub count: u8,
    pub radius_x10: u8,
    pub period: u16,
    /// Dropped on its target instead of round itself.
    pub on_target: bool,
    /// Damage as a percentage of the standard for the enemy's tier.
    pub dmg_pct: u16,
}

/// A stagger meter (`"stagger"` on an enemy row): damage fills it, and filled within its
/// window the enemy is staggered (stunned, a boss too, and Exposed), then cannot be for a rest.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Stagger {
    /// The damage that fills it, in percent of the enemy's full health.
    pub hp_pct: u16,
    /// Tenths of a second: the meter empties this long after its first hit, the stagger
    /// lasts this long, and nothing fills the meter for this long after a stagger ends.
    pub window_x10: u16,
    pub secs_x10: u16,
    pub rest_x10: u16,
}

/// What an enemy becomes when a fight drags on.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Enrage {
    /// Seconds of fighting before it happens.
    pub secs: u16,
    pub dmg_pct: u16,
    pub speed_pct: u16,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Phase {
    /// This phase applies while health is at or below this percentage.
    pub below_pct: u8,
    pub movement: Move,
    pub speed_pct: u16,
    pub attacks: Vec<Attack>,
    /// Status effects it also shrugs off during this phase, one bit each.
    pub immune: crate::status::Mask,
    /// Tenths of a second nothing can hurt it when the phase starts: a survival phase.
    pub guard_x10: u16,
    pub shield: Option<Shield>,
    pub adds: Option<Adds>,
    pub hazard: Option<Hazard>,
    /// An enemy form: when this phase starts the enemy becomes this other enemy row (its
    /// look, phases, attacks and size), keeping the share of health it had. It turns back
    /// when the fight starts over.
    pub becomes: Option<u16>,
}

impl Phase {
    pub fn new() -> Phase {
        Phase { below_pct: 100, movement: Move::Chase(4), speed_pct: 100, attacks: Vec::new(), immune: 0, guard_x10: 0, shield: None, adds: None, hazard: None, becomes: None }
    }
}

impl Default for Phase {
    fn default() -> Phase {
        Phase::new()
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MonsterDef {
    pub id: String,
    pub name: String,
    /// Which of the content's skins it is drawn with.
    pub skin: u16,
    pub boss: bool,
    /// Does its death roll a boss's rewards (gear, materials, eggs, elixirs)? Every boss row
    /// does unless it says `"boss_loot": false`: the minibosses DUNG-007 added to the older
    /// dungeons fight as bosses but loot as the minion that stood there before (REV, economy
    /// observation 2026-12-17). Not a boss: always false.
    pub boss_loot: bool,
    /// Health, and experience and gold, as a percentage of the standard for its tier.
    pub hp_pct: u32,
    pub reward_pct: u32,
    /// Tenths of a tile: how big a target it is.
    pub radius_x10: i32,
    /// Tiles: how far away it notices a player.
    pub aggro: i32,
    /// What its loot leans toward: an index into `item::LOOT_THEMES`.
    pub loot: u8,
    /// Status effects that never land on it, one bit each (`"immune"` in enemies.json; a
    /// boss without the list gets `status::BOSS_IMMUNE`).
    pub immune: crate::status::Mask,
    pub enrage: Option<Enrage>,
    pub stagger: Option<Stagger>,
    /// The most of its own bullets in the air at once; a volley that would pass it is not
    /// fired. 0: the world's own limit only (`config::ENCOUNTER_BULLETS`).
    pub budget: u16,
    pub phases: Vec<Phase>,
}

impl MonsterDef {
    pub fn new(id: &str, name: &str) -> MonsterDef {
        let phase = Phase { attacks: vec![Attack::new(0)], ..Phase::new() };
        MonsterDef { id: id.into(), name: name.into(), skin: 0, boss: false, boss_loot: false, hp_pct: 100, reward_pct: 100, radius_x10: 6, aggro: 9, loot: crate::item::loot_theme_for(id), immune: 0, enrage: None, stagger: None, budget: 0, phases: vec![phase] }
    }

    #[inline]
    pub fn radius(&self) -> Fx {
        tenths(self.radius_x10)
    }

    #[inline]
    pub fn aggro(&self) -> Fx {
        tiles(self.aggro)
    }

    /// Does this effect fail to land on it in this phase?
    pub fn immune_to(&self, phase: usize, status: u8) -> bool {
        crate::status::has(self.immune | self.phases.get(phase).map_or(0, |p| p.immune), status)
    }

    /// The most of its own bullets that can be in the air at once: for each phase, every
    /// attack's bullets times the volleys that overlap (`life` is a shot's life in ticks).
    /// Bullets are pure functions of the schedule, so this is exact, not a guess.
    pub fn peak_bullets(&self, life: impl Fn(u16) -> u16) -> u32 {
        self.phases.iter().map(|p| p.attacks.iter().map(|a| a.count as u32 * (life(a.shot) as u32 / a.period.max(1) as u32 + 1)).sum::<u32>()).max().unwrap_or(0)
    }

    /// Which phase applies at this share of health: the last one whose threshold is met.
    pub fn phase_at(&self, hp_pct: i32) -> usize {
        self.phases.iter().rposition(|p| hp_pct <= p.below_pct as i32).unwrap_or(0)
    }

    /// What is wrong with it, if anything: the rules the simulation relies on.
    pub fn check(&self, shots: usize) -> Result<(), String> {
        if self.phases.is_empty() || self.phases[0].below_pct != 100 {
            return Err("its first phase must start at 100% health".into());
        }
        if !self.phases.windows(2).all(|w| w[0].below_pct > w[1].below_pct) {
            return Err("each phase must start at lower health than the one before".into());
        }
        for (i, p) in self.phases.iter().enumerate() {
            for (j, a) in p.attacks.iter().enumerate() {
                if a.period == 0 || a.count == 0 || a.count > 64 {
                    return Err(format!("phase {} attack {}: needs a period above 0 and 1 to 64 bullets", i + 1, j + 1));
                }
                if a.shot as usize >= shots {
                    return Err(format!("phase {} attack {}: its shot does not exist", i + 1, j + 1));
                }
            }
        }
        Ok(())
    }
}
