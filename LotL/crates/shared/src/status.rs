//! Status effects: timed conditions on a character or a monster, loosely after RotMG's.
//!
//! Each is a countdown in ticks, one slot per status. The rules live here so the server and
//! the client (which predicts its own movement and fire) apply them the same way; the
//! client learns its own from a bit mask in the snapshot.

use crate::class::TICK_HZ;

pub const COUNT: usize = 26;
pub type Statuses = [u16; COUNT];

// Positive.
/// Defence counts half again in damage taken.
pub const ARMORED: u8 = 0;
/// Attacks a quarter faster.
pub const BERSERK: u8 = 1;
/// Weapon hits a quarter harder.
pub const DAMAGING: u8 = 2;
/// +10 MP a second.
pub const ENERGIZED: u8 = 3;
/// +20 HP a second.
pub const HEALING: u8 = 4;
/// Moves half again as fast.
pub const SPEEDY: u8 = 5;
/// Weapon shots fly a fifth further.
pub const INSPIRED: u8 = 6;
/// Shots pass through harmlessly (a moment after arriving somewhere new).
pub const INVINCIBLE: u8 = 7;
// Negative.
/// Defence counts for nothing (overrides Armored).
pub const ARMOR_BROKEN: u8 = 8;
/// Loses 20 HP a second (never the last point) and Vitality stops healing.
pub const BLEEDING: u8 = 9;
/// Takes a quarter more damage, after Defence.
pub const CURSED: u8 = 10;
/// Dexterity counts for nothing when attacking (overrides Berserk). Monsters: half the shots.
pub const DAZED: u8 = 11;
/// 20 less Defence, which can go below zero.
pub const EXPOSED: u8 = 12;
/// No mana comes back.
pub const QUIET: u8 = 13;
/// No health comes back, from anything.
pub const SICK: u8 = 14;
/// No ability.
pub const SILENCED: u8 = 15;
/// Speed counts for nothing (overrides Speedy). Monsters: half speed.
pub const SLOWED: u8 = 16;
/// No weapon. (Monsters keep their own stun timer.)
pub const STUNNED: u8 = 17;
/// Attack counts for nothing. Monsters: a tenth less damage.
pub const WEAK: u8 = 18;
/// Cannot move.
pub const PARALYZED: u8 = 19;

/// Monsters cannot see or target the character (a Rogue's cloak). Bosses see through it.
/// Positive, though it sits after the negative ones (ids are never renumbered).
pub const INVISIBLE: u8 = 20;

/// Monsters only: held outside the world. It cannot move, attack or be hurt (a Mage's orb).
pub const STASIS: u8 = 21;
/// Takes no damage, but still acts (a boss between phases).
pub const INVULNERABLE: u8 = 22;
/// Turned to stone: cannot move, attack or cast, and takes a tenth less damage.
pub const PETRIFIED: u8 = 23;
/// Weapon shots fly off at an angle that changes with every aim.
pub const UNSTABLE: u8 = 24;
/// The player sees only a small circle around the character. Nothing else changes.
pub const DARKNESS: u8 = 25;

pub const NAMES: [&str; COUNT] = [
    "Armored", "Berserk", "Damaging", "Energized", "Healing", "Speedy", "Inspired", "Invincible", "Armor Broken", "Bleeding", "Cursed", "Dazed", "Exposed", "Quiet", "Sick", "Silenced", "Slowed",
    "Stunned", "Weak", "Paralyzed", "Invisible", "Stasis", "Invulnerable", "Petrified", "Unstable", "Darkness",
];
/// For the HUD: good ones cool, bad ones warm.
pub const COLORS: [u32; COUNT] = [
    0xB8C8DC, 0xFF6A3A, 0xFF3A6A, 0x7AD7FF, 0x6AFF8A, 0xFFE15A, 0xC9A8FF, 0xFFFFFF, 0xA86AFF, 0xFF4040, 0x9A3AFF, 0xD0C060, 0xFF9AC0, 0x7A8AA0, 0x80C040, 0x6070A0, 0x60A0FF,
    0xE0E070, 0x909090, 0xFFF07A, 0xA8B4C8, 0x8AE0E0, 0xF0F0C0, 0xA09080, 0xFF8A4A, 0x6A5A90,
];
/// The ids content files use (`"inflict": "slowed"`).
pub const IDS: [&str; COUNT] = [
    "armored", "berserk", "damaging", "energized", "healing", "speedy", "inspired", "invincible", "armor-broken", "bleeding", "cursed", "dazed", "exposed", "quiet", "sick", "silenced", "slowed",
    "stunned", "weak", "paralyzed", "invisible", "stasis", "invulnerable", "petrified", "unstable", "darkness",
];

pub const fn positive(s: u8) -> bool {
    s < ARMOR_BROKEN || s == INVISIBLE || s == INVULNERABLE
}

/// What bosses shrug off (RotMG's "Immune"): nothing that would stop or slow them.
pub const fn boss_immune(s: u8) -> bool {
    matches!(s, STUNNED | PARALYZED | SLOWED | DAZED | STASIS | PETRIFIED)
}

/// A monster under one of these does nothing at all this tick.
pub const fn frozen(mask: u32) -> bool {
    has(mask, STASIS) || has(mask, PETRIFIED)
}

/// Nothing can hurt it.
pub const fn untouchable(mask: u32) -> bool {
    has(mask, INVINCIBLE) || has(mask, INVULNERABLE) || has(mask, STASIS)
}

/// Seconds to ticks.
pub const fn ticks(secs_x10: u32) -> u16 {
    (secs_x10 * TICK_HZ / 10) as u16
}

/// Start or refresh a status: the longer of what is left and what is new.
pub fn give(s: &mut Statuses, which: u8, ticks: u16) {
    if let Some(t) = s.get_mut(which as usize) {
        *t = (*t).max(ticks);
    }
}

/// The effects that take control away (no moving, no attacking or no casting). On a player
/// they last at most `HARD_MAX_X10` tenths of a second and cannot land again for
/// `HARD_GUARD_X10` tenths after they wear off, so they never chain.
pub const HARD: [u8; 5] = [STUNNED, PARALYZED, SILENCED, DAZED, PETRIFIED];
pub const HARD_MAX_X10: u32 = 10;
pub const HARD_GUARD_X10: u32 = 100;

/// An effect from an enemy's hit on a player: hard ones are capped and then guarded against
/// (`guard` holds the ticks left during which each cannot land again).
pub fn give_player(s: &mut Statuses, guard: &mut Statuses, which: u8, secs_x10: u32) {
    let w = which as usize;
    if w >= COUNT {
        return;
    }
    if HARD.contains(&which) {
        if guard[w] > 0 || s[w] > 0 {
            return;
        }
        let t = ticks(secs_x10.min(HARD_MAX_X10));
        s[w] = t;
        guard[w] = t + ticks(HARD_GUARD_X10);
    } else {
        give(s, which, ticks(secs_x10));
    }
}

pub fn step(s: &mut Statuses) {
    for t in s.iter_mut() {
        *t = t.saturating_sub(1);
    }
}

/// Which are on, one bit each.
pub fn mask(s: &Statuses) -> u32 {
    s.iter().enumerate().filter(|(_, &t)| t > 0).fold(0, |m, (i, _)| m | 1 << i)
}

#[inline]
pub const fn has(mask: u32, s: u8) -> bool {
    mask & 1 << s != 0
}

// ---- What they do (shared by server and client) ------------------------------------------

/// The Speed a character moves with.
pub fn spd(spd: u16, mask: u32) -> u16 {
    if has(mask, SLOWED) { 0 } else { spd }
}

/// A move speed after Speedy and Paralyzed.
pub fn move_speed(base: crate::fx::Fx, mask: u32) -> crate::fx::Fx {
    if has(mask, PARALYZED) || has(mask, PETRIFIED) {
        0
    } else if has(mask, SPEEDY) && !has(mask, SLOWED) {
        base * 3 / 2
    } else {
        base
    }
}

/// Dexterity for the fire rate, and the rate itself in percent.
pub fn fire(dex: u16, rate_pct: u32, mask: u32) -> (u16, u32) {
    if has(mask, DAZED) {
        (0, rate_pct)
    } else if has(mask, BERSERK) {
        (dex, rate_pct * 5 / 4)
    } else {
        (dex, rate_pct)
    }
}

/// Weapon shots' extra range, in tenths (the volley's `far`), after Inspired.
pub fn far(far: u8, mask: u32) -> u8 {
    if has(mask, INSPIRED) { (far + 2).min(7) } else { far }
}

/// Half the widest angle an Unstable shot strays by (30 degrees).
pub const UNSTABLE_SPAN: u32 = 65536 / 12;

/// Where a weapon volley really goes. Unstable throws it off by up to 30 degrees either way;
/// the offset comes from the aim alone, so the client draws exactly what the server fires.
pub fn aim(aim: crate::fx::Angle, mask: u32) -> crate::fx::Angle {
    if !has(mask, UNSTABLE) {
        return aim;
    }
    let off = (crate::rng::mix(aim as u64 ^ 0x5EED_AB1E) % (2 * UNSTABLE_SPAN as u64 + 1)) as i32 - UNSTABLE_SPAN as i32;
    aim.wrapping_add(off as u16)
}

/// Seconds after a hit during which Vitality heals at half speed.
pub const IN_COMBAT_SECS: u32 = 7;

pub fn can_fire(mask: u32) -> bool {
    !has(mask, STUNNED) && !has(mask, PETRIFIED)
}

pub fn can_cast(mask: u32) -> bool {
    !has(mask, SILENCED) && !has(mask, PETRIFIED)
}

/// Attack for weapon damage, and the percent the hit is scaled by.
pub fn attack(att: u16, mask: u32) -> (u16, i32) {
    if has(mask, WEAK) {
        (0, 100)
    } else if has(mask, DAMAGING) {
        (att, 125)
    } else {
        (att, 100)
    }
}

/// Damage taken by something with `def` Defence: Armored, Armor Broken, Exposed and Cursed,
/// then a tenth always lands. Invincible takes nothing.
pub fn damage_taken(dmg: i32, def: i32, mask: u32) -> i32 {
    if untouchable(mask) {
        return 0;
    }
    let mut d = def;
    if has(mask, ARMOR_BROKEN) {
        d = d.min(0);
    } else if has(mask, ARMORED) {
        d = d * 3 / 2;
    }
    if has(mask, EXPOSED) {
        d -= 20;
    }
    let after = (dmg - d).max((dmg + 9) / 10).max(1);
    let after = if has(mask, PETRIFIED) { (after * 9 / 10).max(1) } else { after };
    if has(mask, CURSED) { after * 5 / 4 } else { after }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_do_what_they_say() {
        let m = |s: &[u8]| s.iter().fold(0u32, |m, &x| m | 1 << x);
        // Hard control on a player: capped at a second, then it cannot land again for a while.
        let (mut s, mut g) = ([0u16; COUNT], [0u16; COUNT]);
        give_player(&mut s, &mut g, PARALYZED, 30);
        assert_eq!(s[PARALYZED as usize], ticks(HARD_MAX_X10));
        for _ in 0..ticks(HARD_MAX_X10) {
            step(&mut s);
            step(&mut g);
        }
        give_player(&mut s, &mut g, PARALYZED, 10);
        assert_eq!(s[PARALYZED as usize], 0, "guarded: no chain");
        for _ in 0..ticks(HARD_GUARD_X10) {
            step(&mut g);
        }
        give_player(&mut s, &mut g, PARALYZED, 10);
        assert!(s[PARALYZED as usize] > 0);
        // Others refresh as before.
        give_player(&mut s, &mut g, SLOWED, 20);
        give_player(&mut s, &mut g, SLOWED, 20);
        assert_eq!(s[SLOWED as usize], ticks(20));
        assert_eq!(damage_taken(60, 20, 0), 40);
        assert_eq!(damage_taken(60, 20, m(&[ARMORED])), 30);
        assert_eq!(damage_taken(60, 20, m(&[ARMORED, ARMOR_BROKEN])), 60);
        assert_eq!(damage_taken(60, 20, m(&[EXPOSED])), 60);
        assert_eq!(damage_taken(60, 20, m(&[CURSED])), 50);
        assert_eq!(damage_taken(60, 20, m(&[INVINCIBLE, CURSED])), 0);
        assert_eq!(damage_taken(60, 90, 0), 6);
        assert_eq!(fire(50, 100, m(&[BERSERK])), (50, 125));
        assert_eq!(fire(50, 100, m(&[BERSERK, DAZED])), (0, 100));
        assert_eq!(move_speed(100, m(&[SPEEDY])), 150);
        assert_eq!(move_speed(100, m(&[SPEEDY, SLOWED])), 100);
        assert_eq!(move_speed(100, m(&[PARALYZED])), 0);
        assert_eq!(damage_taken(60, 20, m(&[STASIS])), 0);
        assert_eq!(damage_taken(60, 20, m(&[INVULNERABLE])), 0);
        assert_eq!(damage_taken(60, 20, m(&[PETRIFIED])), 36);
        assert!(!can_fire(m(&[PETRIFIED])) && !can_cast(m(&[PETRIFIED])));
        assert_eq!(move_speed(100, m(&[PETRIFIED])), 0);
        assert!(frozen(m(&[STASIS])) && boss_immune(STASIS) && !positive(UNSTABLE) && positive(INVULNERABLE));
        // Unstable: never further than 30 degrees off, the same every time for one aim, and
        // different aims stray differently.
        assert_eq!(aim(1000, 0), 1000);
        let mut seen = std::collections::BTreeSet::new();
        for a in (0..65536u32).step_by(97) {
            let got = aim(a as u16, m(&[UNSTABLE]));
            assert_eq!(got, aim(a as u16, m(&[UNSTABLE])));
            let off = got.wrapping_sub(a as u16) as i16 as i32;
            assert!(off.unsigned_abs() <= UNSTABLE_SPAN, "{a}: {off}");
            seen.insert(off);
        }
        assert!(seen.len() > 500);
        let mut s = [0; COUNT];
        give(&mut s, WEAK, 30);
        give(&mut s, WEAK, 10);
        assert_eq!(s[WEAK as usize], 30);
        assert_eq!(mask(&s), 1 << WEAK);
    }
}
