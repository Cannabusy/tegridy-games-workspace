//! Status effects: timed conditions on a character or a monster, loosely after RotMG's.
//!
//! Each is a countdown in ticks, one slot per status. The rules live here so the server and
//! the client (which predicts its own movement and fire) apply them the same way; the
//! client learns its own from a bit mask in the snapshot.

use crate::class::TICK_HZ;

pub const COUNT: usize = 36;
pub type Statuses = [u16; COUNT];
/// One bit per effect that is on. Sixty-four fit; the wire sends all of them.
pub type Mask = u64;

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

/// Movement goes a quarter turn off from where the player steers.
pub const CONFUSED: u8 = 26;
/// Like Darkness, but almost nothing is left to see: a tile and a half around the character.
pub const BLIND: u8 = 27;
/// The view sways. Nothing else changes (and nothing at all with reduced screen effects).
pub const DRUNK: u8 = 28;
/// Enemies look like other enemies. Nothing else changes.
pub const HALLUCINATING: u8 = 29;

/// Held in time: cannot move, attack or cast, but takes damage as usual.
pub const TIME_LOCKED: u8 = 30;
/// Time runs slow for it: moves at 60% speed and attacks 60% as often. Monsters: half of each.
pub const TEMPORAL_SLOW: u8 = 31;
/// Out of the fight for a moment: it cannot act, nothing can hurt it, shots pass through
/// where it stood, and a monster forgets who it was fighting.
pub const BANISHED: u8 = 32;
/// Turned into another creature (`form.rs`: the pack's hexed form) for as long as it lasts.
pub const HEXED: u8 = 33;

/// Loses health every second, past Defence. On a monster it is a share of the hit that
/// poisoned it (`MONSTER_DOT`); on a player 10 HP a second, never the last point.
pub const POISONED: u8 = 34;
/// What a monster loses each second, in percent of the hit that left it Bleeding (through
/// its Defence) or Poisoned (past it). The strongest hit counts; they do not add up.
/// A shield stands in front of its health (`class::Ability::ward`): damage empties the
/// shield first. It ends when the shield is used up or its time is.
pub const WARDED: u8 = 35;
pub const MONSTER_DOT: (i32, i32) = (15, 25);

/// What each effect does, in one short line for the status hover (GPL-07). From the rules
/// above, as they act on a player.
pub const ABOUT: [&str; COUNT] = [
    "Defence counts half again",
    "Attacks a quarter faster",
    "Weapon hits a quarter harder",
    "+10 mana a second",
    "+20 health a second",
    "Moves half again as fast",
    "Weapon shots fly a fifth farther",
    "Shots pass through you",
    "Defence counts for nothing",
    "Loses 20 health a second, no regeneration",
    "Takes a quarter more damage",
    "Dexterity counts for nothing",
    "20 less Defence",
    "No mana comes back",
    "No health comes back",
    "No ability",
    "Speed counts for nothing",
    "No weapon",
    "Attack counts for nothing",
    "Cannot move",
    "Enemies cannot see you; bosses can",
    "Cannot move, attack or be hurt",
    "Takes no damage",
    "Cannot act; takes a tenth less damage",
    "Weapon shots fly off at an angle",
    "You see only a small circle around you",
    "Movement turns a quarter off course",
    "You see almost nothing around you",
    "The view sways",
    "Enemies look like other enemies",
    "Cannot move, attack or cast",
    "Moves and attacks at 60%",
    "Cannot act or be hurt",
    "Turned into another creature",
    "Loses 10 health a second",
    "A shield takes damage first",
];

pub const NAMES: [&str; COUNT] = [
    "Armored", "Berserk", "Damaging", "Energized", "Healing", "Speedy", "Inspired", "Invincible", "Armor Broken", "Bleeding", "Cursed", "Dazed", "Exposed", "Quiet", "Sick", "Silenced", "Slowed",
    "Stunned", "Weak", "Paralyzed", "Invisible", "Stasis", "Invulnerable", "Petrified", "Unstable", "Darkness", "Confused", "Blind", "Drunk", "Hallucinating", "Time Locked", "Temporal Slow", "Banished", "Hexed", "Poisoned", "Warded",
];
/// For the HUD: good ones cool, bad ones warm.
pub const COLORS: [u32; COUNT] = [
    0xB8C8DC, 0xFF6A3A, 0xFF3A6A, 0x7AD7FF, 0x6AFF8A, 0xFFE15A, 0xC9A8FF, 0xFFFFFF, 0xA86AFF, 0xFF4040, 0x9A3AFF, 0xD0C060, 0xFF9AC0, 0x7A8AA0, 0x80C040, 0x6070A0, 0x60A0FF,
    0xE0E070, 0x909090, 0xFFF07A, 0xA8B4C8, 0x8AE0E0, 0xF0F0C0, 0xA09080, 0xFF8A4A, 0x6A5A90, 0xE070D0, 0x505468, 0xC8A040, 0x70D0A0, 0x9AB8FF, 0x7890C8, 0x4A4A70, 0xB060E0, 0x70C030, 0x9AE0FF,
];
/// The ids content files use (`"inflict": "slowed"`).
pub const IDS: [&str; COUNT] = [
    "armored", "berserk", "damaging", "energized", "healing", "speedy", "inspired", "invincible", "armor-broken", "bleeding", "cursed", "dazed", "exposed", "quiet", "sick", "silenced", "slowed",
    "stunned", "weak", "paralyzed", "invisible", "stasis", "invulnerable", "petrified", "unstable", "darkness", "confused", "blind", "drunk", "hallucinating", "time-locked", "temporal-slow", "banished", "hexed", "poisoned", "warded",
];

pub const fn positive(s: u8) -> bool {
    s < ARMOR_BROKEN || s == INVISIBLE || s == INVULNERABLE || s == WARDED
}

/// What a boss shrugs off unless its own `"immune"` list in enemies.json says otherwise:
/// nothing that would stop or slow it.
pub const BOSS_IMMUNE: Mask = 1 << STUNNED | 1 << PARALYZED | 1 << SLOWED | 1 << DAZED | 1 << STASIS | 1 << PETRIFIED | 1 << TIME_LOCKED | 1 << TEMPORAL_SLOW | 1 << BANISHED;

pub const fn boss_immune(s: u8) -> bool {
    has(BOSS_IMMUNE, s)
}

/// A monster under one of these does nothing at all this tick.
pub const fn frozen(mask: Mask) -> bool {
    has(mask, STASIS) || has(mask, PETRIFIED) || has(mask, TIME_LOCKED) || has(mask, BANISHED)
}

/// Nothing can hurt it.
pub const fn untouchable(mask: Mask) -> bool {
    has(mask, INVINCIBLE) || has(mask, INVULNERABLE) || has(mask, STASIS) || has(mask, BANISHED)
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

/// How an effect from an enemy lands on a player (Austin's directive, 2026-12-13): the longest
/// it may last, and how long after it wears off it cannot land again (its resistance window).
/// Zero means no limit / no window. Tenths of a second. First values, for playtesting.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rule {
    pub max_x10: u16,
    pub resist_x10: u16,
}

const fn rule(max_x10: u16, resist_x10: u16) -> Rule {
    Rule { max_x10, resist_x10 }
}

pub const RULES: [Rule; COUNT] = {
    let mut r = [rule(0, 0); COUNT];
    r[STUNNED as usize] = rule(15, 30);
    r[PARALYZED as usize] = rule(30, 30);
    r[SILENCED as usize] = rule(40, 20);
    r[PETRIFIED as usize] = rule(20, 40);
    r[DAZED as usize] = rule(50, 0);
    r[SLOWED as usize] = rule(60, 0);
    r[WEAK as usize] = rule(60, 0);
    r[SICK as usize] = rule(50, 0);
    r[BLEEDING as usize] = rule(80, 0);
    r[EXPOSED as usize] = rule(60, 0);
    r[UNSTABLE as usize] = rule(40, 0);
    r[DARKNESS as usize] = rule(60, 0);
    r[CONFUSED as usize] = rule(30, 40);
    r[BLIND as usize] = rule(40, 0);
    r[DRUNK as usize] = rule(80, 0);
    r[HALLUCINATING as usize] = rule(80, 0);
    r[TIME_LOCKED as usize] = rule(20, 40);
    r[TEMPORAL_SLOW as usize] = rule(60, 0);
    r[BANISHED as usize] = rule(20, 40);
    r[HEXED as usize] = rule(40, 40);
    r[POISONED as usize] = rule(80, 0);
    r
};

/// The effects that stop a player moving or attacking. One landing starts the resistance
/// window of all of them, so different ones can never be chained into a lock.
pub const LOCKS: [u8; 5] = [STUNNED, PARALYZED, PETRIFIED, TIME_LOCKED, BANISHED];
/// The effects with a resistance window (`RULES`): they never refresh while on.
pub const HARD: [u8; 7] = [STUNNED, PARALYZED, SILENCED, PETRIFIED, TIME_LOCKED, BANISHED, HEXED];

/// An effect from an enemy's hit on a player. `guard` holds the ticks left during which each
/// cannot land again. Effects with a resistance window do not refresh while on or resisted;
/// the others take the longer of what is left and what is new, up to their limit.
pub fn give_player(s: &mut Statuses, guard: &mut Statuses, which: u8, secs_x10: u32) {
    let w = which as usize;
    if w >= COUNT || which == STASIS {
        return;
    }
    let r = RULES[w];
    let t = ticks(if r.max_x10 > 0 { secs_x10.min(r.max_x10 as u32) } else { secs_x10 });
    if r.resist_x10 == 0 {
        give(s, which, t);
        return;
    }
    if guard[w] > 0 || s[w] > 0 {
        return;
    }
    s[w] = t;
    guard[w] = t + ticks(r.resist_x10 as u32);
    if LOCKS.contains(&which) {
        for &other in LOCKS.iter().filter(|&&o| o != which) {
            let o = other as usize;
            guard[o] = guard[o].max(t + ticks(RULES[o].resist_x10 as u32));
        }
    }
}

pub fn step(s: &mut Statuses) {
    for t in s.iter_mut() {
        *t = t.saturating_sub(1);
    }
}

/// Which are on, one bit each.
pub fn mask(s: &Statuses) -> Mask {
    s.iter().enumerate().filter(|(_, &t)| t > 0).fold(0, |m, (i, _)| m | 1 << i)
}

#[inline]
pub const fn has(mask: Mask, s: u8) -> bool {
    mask & 1 << s != 0
}

// ---- What they do (shared by server and client) ------------------------------------------

/// The Speed a character moves with.
pub fn spd(spd: u16, mask: Mask) -> u16 {
    if has(mask, SLOWED) { 0 } else { spd }
}

/// A move speed after Speedy and Paralyzed.
pub fn move_speed(base: crate::fx::Fx, mask: Mask) -> crate::fx::Fx {
    let base = if has(mask, TEMPORAL_SLOW) { base * 3 / 5 } else { base };
    if has(mask, PARALYZED) || has(mask, PETRIFIED) || has(mask, TIME_LOCKED) || has(mask, BANISHED) {
        0
    } else if has(mask, SPEEDY) && !has(mask, SLOWED) {
        base * 3 / 2
    } else {
        base
    }
}

/// Dexterity for the fire rate, and the rate itself in percent.
pub fn fire(dex: u16, rate_pct: u32, mask: Mask) -> (u16, u32) {
    let rate_pct = if has(mask, TEMPORAL_SLOW) { rate_pct * 3 / 5 } else { rate_pct };
    if has(mask, DAZED) {
        (0, rate_pct)
    } else if has(mask, BERSERK) {
        (dex, rate_pct * 5 / 4)
    } else {
        (dex, rate_pct)
    }
}

/// Weapon shots' extra range, in tenths (the volley's `far`), after Inspired.
pub fn far(far: u8, mask: Mask) -> u8 {
    if has(mask, INSPIRED) { (far + 2).min(7) } else { far }
}

/// Where a character really walks: Confused turns the steering a quarter turn. Shared, so
/// the client predicts the same step the server takes.
pub fn steer(mv: Option<crate::fx::Angle>, mask: Mask) -> Option<crate::fx::Angle> {
    if has(mask, CONFUSED) { mv.map(|a| a.wrapping_add(crate::fx::QUARTER)) } else { mv }
}

/// Half the widest angle an Unstable shot strays by (30 degrees).
pub const UNSTABLE_SPAN: u32 = 65536 / 12;

/// Where a weapon volley really goes. Unstable throws it off by up to 30 degrees either way;
/// the offset comes from the aim alone, so the client draws exactly what the server fires.
pub fn aim(aim: crate::fx::Angle, mask: Mask) -> crate::fx::Angle {
    if !has(mask, UNSTABLE) {
        return aim;
    }
    let off = (crate::rng::mix(aim as u64 ^ 0x5EED_AB1E) % (2 * UNSTABLE_SPAN as u64 + 1)) as i32 - UNSTABLE_SPAN as i32;
    aim.wrapping_add(off as u16)
}

/// Seconds after a hit during which Vitality heals at half speed.
pub const IN_COMBAT_SECS: u32 = 7;

pub fn can_fire(mask: Mask) -> bool {
    !has(mask, STUNNED) && !has(mask, PETRIFIED) && !has(mask, TIME_LOCKED) && !has(mask, BANISHED)
}

pub fn can_cast(mask: Mask) -> bool {
    !has(mask, SILENCED) && !has(mask, PETRIFIED) && !has(mask, TIME_LOCKED) && !has(mask, BANISHED)
}

/// Attack for weapon damage, and the percent the hit is scaled by.
pub fn attack(att: u16, mask: Mask) -> (u16, i32) {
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
pub fn damage_taken(dmg: i32, def: i32, mask: Mask) -> i32 {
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
    let after = crate::class::after_defense(dmg, d);
    let after = if has(mask, PETRIFIED) { (after * 9 / 10).max(1) } else { after };
    if has(mask, CURSED) { after * 5 / 4 } else { after }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn statuses_do_what_they_say() {
        let m = |s: &[u8]| s.iter().fold(0 as Mask, |m, &x| m | 1 << x);
        // Control on a player: capped per effect, then resisted for its window.
        let (mut s, mut g) = ([0u16; COUNT], [0u16; COUNT]);
        give_player(&mut s, &mut g, PARALYZED, 90);
        assert_eq!(s[PARALYZED as usize], ticks(30), "capped at its limit");
        // Another lock cannot be chained on top of it or straight after it.
        give_player(&mut s, &mut g, STUNNED, 10);
        give_player(&mut s, &mut g, PETRIFIED, 10);
        assert_eq!((s[STUNNED as usize], s[PETRIFIED as usize]), (0, 0), "no chain of different locks");
        for _ in 0..ticks(30) {
            step(&mut s);
            step(&mut g);
        }
        give_player(&mut s, &mut g, PARALYZED, 10);
        give_player(&mut s, &mut g, STUNNED, 10);
        assert_eq!((s[PARALYZED as usize], s[STUNNED as usize]), (0, 0), "resisted after it wears off");
        for _ in 0..ticks(40) {
            step(&mut g);
        }
        give_player(&mut s, &mut g, PARALYZED, 10);
        assert!(s[PARALYZED as usize] > 0);
        // A whole minute of every lock thrown at a player every tick: free to act for at
        // least half of it, and never locked for longer than the longest single effect.
        let (mut s, mut g) = ([0u16; COUNT], [0u16; COUNT]);
        let (mut locked, mut run, mut worst) = (0u32, 0u32, 0u32);
        for i in 0..ticks(600) as u32 {
            give_player(&mut s, &mut g, LOCKS[i as usize % 3], 100);
            let on = LOCKS.iter().any(|&l| s[l as usize] > 0);
            run = if on { run + 1 } else { 0 };
            worst = worst.max(run);
            locked += on as u32;
            step(&mut s);
            step(&mut g);
        }
        assert!(worst <= ticks(30) as u32 && locked * 2 <= ticks(600) as u32, "locked {locked} ticks, worst run {worst}");
        // Slowed is capped but has no window.
        give_player(&mut s, &mut g, SLOWED, 200);
        assert_eq!(s[SLOWED as usize], ticks(60));
        s[SLOWED as usize] = 0;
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
        assert_eq!(steer(Some(100), 0), Some(100));
        assert_eq!(steer(Some(100), m(&[CONFUSED])), Some(100 + crate::fx::QUARTER));
        assert_eq!(steer(None, m(&[CONFUSED])), None);
        assert!(RULES[CONFUSED as usize].resist_x10 > 0 && !positive(BLIND));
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

    /// The whole damage pipeline against a second, plainly written model of the rules in
    /// docs/ARCHITECTURE-SPEC.md ("Damage pipeline"): every combination of the effects that
    /// touch damage, over a spread of hits and defences. Deterministic: no rolls.
    #[test]
    fn the_damage_pipeline_matches_its_written_order() {
        let touching = [INVINCIBLE, INVULNERABLE, STASIS, ARMORED, ARMOR_BROKEN, EXPOSED, CURSED, PETRIFIED];
        let model = |dmg: i32, def: i32, on: &dyn Fn(u8) -> bool| -> i32 {
            // 1. Untouchable targets take nothing.
            if on(INVINCIBLE) || on(INVULNERABLE) || on(STASIS) {
                return 0;
            }
            // 2. Defence: Armor Broken removes it (and beats Armored); Armored is half again.
            let mut d = def;
            if on(ARMOR_BROKEN) {
                d = d.min(0);
            } else if on(ARMORED) {
                d = d * 3 / 2;
            }
            // 3. Exposed takes 20 more off, below zero if need be.
            if on(EXPOSED) {
                d -= 20;
            }
            // 4. Subtract, but a tenth (rounded up) always lands, and never less than 1.
            let floor = (dmg + 9) / 10;
            let mut out = (dmg - d).max(floor).max(1);
            // 5. Petrified takes a tenth less, 6. Cursed a quarter more. Rounded down.
            if on(PETRIFIED) {
                out = (out * 9 / 10).max(1);
            }
            if on(CURSED) {
                out = out * 5 / 4;
            }
            out
        };
        let mut checked = 0;
        for bits in 0..1u32 << touching.len() {
            let mask = touching.iter().enumerate().filter(|(i, _)| bits >> i & 1 != 0).fold(0 as Mask, |m, (_, &s)| m | 1 << s);
            for dmg in [1, 2, 9, 10, 11, 37, 100, 250, 999, 5000] {
                for def in [0, 1, 5, 19, 20, 21, 40, 75, 100, 400] {
                    let want = model(dmg, def, &|s| has(mask, s));
                    assert_eq!(damage_taken(dmg, def, mask), want, "dmg {dmg} def {def} mask {mask:#x}");
                    // Bounds that must hold whatever is on: never negative, never more than
                    // the raw hit with every worsening effect (Exposed's 20, then Curse).
                    assert!(want >= 0 && want <= (dmg + 20) * 5 / 4);
                    checked += 1;
                }
            }
        }
        assert_eq!(checked, 256 * 100);
        // The named cases of the directive's checklist.
        let m = |s: &[u8]| s.iter().fold(0 as Mask, |m, &x| m | 1 << x);
        assert_eq!(damage_taken(100, 30, 0), 70, "defence");
        assert_eq!(damage_taken(100, 500, 0), 10, "the floor");
        assert_eq!(damage_taken(5, 500, 0), 1, "the floor rounds up");
        assert_eq!(damage_taken(100, 0, 0), 100, "armour piercing passes DEF 0");
        assert_eq!(damage_taken(100, 40, m(&[ARMORED])), 40);
        assert_eq!(damage_taken(100, 40, m(&[ARMOR_BROKEN])), 100);
        assert_eq!(damage_taken(100, 40, m(&[ARMORED, ARMOR_BROKEN])), 100, "broken beats armored");
        assert_eq!(damage_taken(100, 40, m(&[EXPOSED])), 80);
        assert_eq!(damage_taken(100, 10, m(&[EXPOSED])), 110, "exposed goes below zero");
        assert_eq!(damage_taken(100, 40, m(&[CURSED])), 75, "curse after defence");
        assert_eq!(damage_taken(100, 40, m(&[ARMORED, EXPOSED, CURSED])), 75, "60 - 20 = 40 DEF, 60 lands, x1.25");
        // The attacker's side: Weak and Dazed zero the stat, they do not halve the result.
        assert_eq!(attack(50, m(&[WEAK])), (0, 100));
        assert_eq!(attack(50, m(&[WEAK, DAMAGING])), (0, 100), "weak beats damaging");
        assert_eq!(attack(50, m(&[DAMAGING])), (50, 125));
        assert_eq!(fire(50, 100, m(&[DAZED])), (0, 100));
        assert_eq!(crate::class::attack_pct(0), 50);
        assert_eq!(crate::class::attack_pct(50), 150);
        // A weapon hit end to end, no rolls: 40 base at ATT 50 is 60; Damaging 75; against
        // DEF 20 Armored (30) it is 45; Cursed 56.
        let raw = 40 * crate::class::attack_pct(50) / 100;
        let (_, pct) = attack(50, m(&[DAMAGING]));
        assert_eq!(damage_taken(raw * pct / 100, 20, m(&[ARMORED, CURSED])), 56);
    }
}

/// The statuses other players see on a monster or character (protocol 122, S58 review): the
/// bits of a snapshot's mark record, in this order. Everything else stays private to its owner.
pub const SHOWN: [u8; 17] = [SLOWED, CURSED, WEAK, EXPOSED, ARMOR_BROKEN, BLEEDING, PARALYZED, POISONED, STASIS, TEMPORAL_SLOW, TIME_LOCKED, DAMAGING, ARMORED, BERSERK, HEALING, SPEEDY, INSPIRED];

/// A status mask as the shown bits (`SHOWN` order).
pub fn shown_bits(mask: Mask) -> u32 {
    let mut out = 0;
    for (i, &s) in SHOWN.iter().enumerate() {
        if has(mask, s) {
            out |= 1 << i;
        }
    }
    out
}

/// A mark record's top byte (protocol 138): the Hex a monster carries, 0-100
/// (`class::HEX_*`). The low bits stay the `SHOWN` statuses.
pub const MARK_HEX_SHIFT: u32 = 24;
pub const MARK_STATUS_BITS: u32 = (1 << MARK_HEX_SHIFT) - 1;

pub fn mark_with_hex(bits: u32, hex: u8) -> u32 {
    bits & MARK_STATUS_BITS | (hex.min(127) as u32) << MARK_HEX_SHIFT
}

pub fn mark_hex(bits: u32) -> u8 {
    (bits >> MARK_HEX_SHIFT) as u8 & 127
}

/// The statuses in shown bits, in `SHOWN` order.
pub fn shown_list(bits: u32) -> impl Iterator<Item = u8> {
    SHOWN.iter().enumerate().filter(move |(i, _)| bits & 1 << i != 0).map(|(_, &s)| s)
}

#[test]
fn shown_bits_round_trip() {
    let m = (1 << SLOWED) | (1 << INSPIRED) | (1 << INVISIBLE);
    let b = shown_bits(m);
    assert_eq!(shown_list(b).collect::<Vec<_>>(), vec![SLOWED, INSPIRED]);
}
