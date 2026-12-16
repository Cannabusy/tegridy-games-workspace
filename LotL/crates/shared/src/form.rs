//! Forms: a character turned into another creature for a while.
//!
//! One implementation for every transformation (directive of 2026-12-13, question 6): a
//! Druid's animal forms, Hexed, an equipment set's form, anything later. A form is a row of
//! `world.json`'s `forms`. A character is in at most one; entering another replaces it.
//!
//! What a form overrides: the look (`skin`), move speed, rate of fire, weapon damage, Defence,
//! what the weapon fires (`weapon`), whether the ability can be used (`casts`), and which
//! status effects cannot land (`immune`). It lasts as long as whatever gave it says.
//!
//! What a form never does (the exploit rules): it does not change health or mana, their
//! maximums, any cooldown, or what is worn; entering or leaving it heals nothing and resets
//! nothing. Its numbers apply on top of the character's own stats, once, while it lasts.

use crate::status::Mask;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct FormDef {
    pub id: String,
    pub name: String,
    /// The skin the character wears (`skins.json`), or none: it keeps its own look.
    pub skin: Option<u16>,
    pub speed_pct: u16,
    pub rate_pct: u16,
    pub dmg_pct: u16,
    /// Added to Defence (may be negative).
    pub def_add: i16,
    pub casts: bool,
    pub immune: Mask,
    /// The form Hexed turns a player into (one row of the pack).
    pub hexed: bool,
    /// What its attack fires instead of the weapon's shot: the shot, how many, and the angle
    /// between neighbours in degrees. Damage is still the worn weapon's, times `dmg_pct`.
    pub weapon: Option<(u16, u8, u16)>,
    /// What its own attack inflicts on what it hits, and for how long (tenths of a second):
    /// `"inflict": {"status": "dazed", "secs": 1}`. `u8::MAX` for none. Only a form with its own
    /// attack (`weapon`) inflicts it (DR-12: the candidate Bear's close-range control).
    pub inflict: (u8, u8),
    /// The row as written, so a pack saved by a tool keeps it word for word.
    pub src: String,
}

/// A move speed in a form.
pub fn speed(base: crate::fx::Fx, f: Option<&FormDef>) -> crate::fx::Fx {
    f.map_or(base, |f| base * f.speed_pct as crate::fx::Fx / 100)
}

/// Ticks between attacks (in 256ths) in a form: a faster form waits less.
pub fn fire_period(q8: u16, f: Option<&FormDef>) -> u16 {
    f.map_or(q8, |f| (q8 as u32 * 100 / f.rate_pct.max(1) as u32).clamp(256, u16::MAX as u32) as u16)
}
