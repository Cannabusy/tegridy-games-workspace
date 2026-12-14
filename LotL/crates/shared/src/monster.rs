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
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    /// Close to this many tiles and hold there.
    Chase(i32),
    /// Circle the target at this many tiles.
    Circle(i32),
    Still,
}

pub const MOVE_NAMES: [&str; 3] = ["chase", "circle", "still"];
pub const AIM_NAMES: [&str; 2] = ["target", "spin"];

impl Move {
    pub fn index(&self) -> usize {
        match self {
            Move::Chase(_) => 0,
            Move::Circle(_) => 1,
            Move::Still => 2,
        }
    }

    pub fn distance(&self) -> i32 {
        match *self {
            Move::Chase(d) | Move::Circle(d) => d,
            Move::Still => 0,
        }
    }

    pub fn of(index: usize, distance: i32) -> Move {
        match index {
            0 => Move::Chase(distance),
            1 => Move::Circle(distance),
            _ => Move::Still,
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Attack {
    /// Which of the content's shots it fires.
    pub shot: u8,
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
}

impl Attack {
    pub fn new(shot: u8) -> Attack {
        Attack { shot, count: 1, spread_x10: 0, period: 40, offset: 0, aim: Aim::Target(0), dmg_pct: 100, inflict: crate::class::NO_STATUS, inflict_x10: 0 }
    }

    #[inline]
    pub fn spread(&self) -> Angle {
        deg_x10(self.spread_x10)
    }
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
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MonsterDef {
    pub id: String,
    pub name: String,
    /// Which of the content's skins it is drawn with.
    pub skin: u16,
    pub boss: bool,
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
    pub phases: Vec<Phase>,
}

impl MonsterDef {
    pub fn new(id: &str, name: &str) -> MonsterDef {
        let phase = Phase { below_pct: 100, movement: Move::Chase(4), speed_pct: 100, attacks: vec![Attack::new(0)], immune: 0 };
        MonsterDef { id: id.into(), name: name.into(), skin: 0, boss: false, hp_pct: 100, reward_pct: 100, radius_x10: 6, aggro: 9, loot: crate::item::loot_theme_for(id), immune: 0, phases: vec![phase] }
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
