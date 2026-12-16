//! Which effect art a shot gets where it leaves its owner and where it strikes (S58 review,
//! 2026-12-16: no drawn sparks or rings). Worked out from the shot row, so new shots are
//! covered: guns (ids ending "-round", the shotgun's pellets) flash at the muzzle and strike
//! with a bullet's spark; blades and arrows strike with a spark and need no cast flash (the
//! swing or the arrow is the art); spells flash at the caster and strike with the impact of
//! their element, read from the shot's colour.

use lw_shared::shot::{Shape, ShotDef};

/// A spell's element, by colour.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Element {
    Fire,
    Ice,
    Water,
    Nature,
    Lightning,
    Holy,
    Arcane,
    Shadow,
}

/// What a shot is, for its effects.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind {
    Bullet,
    /// A blade, an arrow, a thrown or swung thing: physical.
    Physical,
    Spell(Element),
}

pub fn kind(s: &ShotDef) -> Kind {
    if s.id.ends_with("-round") || s.id.contains("pellet") {
        return Kind::Bullet;
    }
    match s.shape {
        Shape::Slash | Shape::Blade | Shape::Arrow | Shape::Rock => Kind::Physical,
        _ if s.id == "shuriken" || s.id == "dagger" => Kind::Physical,
        _ => Kind::Spell(element(s.color)),
    }
}

/// A colour's element: hue picks it; pale gold is holy, dark or pale violet arcane or shadow.
pub fn element(color: u32) -> Element {
    let (r, g, b) = ((color >> 16 & 255) as f32 / 255.0, (color >> 8 & 255) as f32 / 255.0, (color & 255) as f32 / 255.0);
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let sat = if max > 0.0 { d / max } else { 0.0 };
    if sat < 0.2 {
        return if max > 0.6 { Element::Holy } else { Element::Shadow };
    }
    let h = if max == r {
        60.0 * ((g - b) / d).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / d + 2.0)
    } else {
        60.0 * ((r - g) / d + 4.0)
    };
    match h {
        h if !(15.0..340.0).contains(&h) => Element::Fire,
        h if h < 45.0 => Element::Fire,
        h if h < 62.0 => if sat < 0.5 { Element::Holy } else { Element::Lightning },
        h if h < 165.0 => Element::Nature,
        h if h < 200.0 => Element::Ice,
        h if h < 235.0 => Element::Water,
        h if h < 300.0 => if max < 0.45 { Element::Shadow } else { Element::Arcane },
        _ => Element::Arcane,
    }
}

/// The burst (`props::BURSTS`) where it strikes.
pub fn impact(s: &ShotDef) -> u8 {
    use crate::props::FX_HIT_0;
    match kind(s) {
        Kind::Physical => FX_HIT_0,
        Kind::Bullet => FX_HIT_0 + 1,
        Kind::Spell(e) => FX_HIT_0 + 2 + e as u8,
    }
}

/// The burst where it leaves its owner, if any: a spell's cast (guns flash at the muzzle;
/// a swing or an arrow is its own art).
pub fn cast(s: &ShotDef) -> Option<u8> {
    match kind(s) {
        Kind::Spell(e) => Some(crate::props::FX_CAST_0 + e as u8),
        _ => None,
    }
}

#[test]
fn elements_read_from_colours() {
    assert_eq!(element(0xFF7A2A), Element::Fire);
    assert_eq!(element(0x8FE4FF), Element::Ice);
    assert_eq!(element(0x6FD26A), Element::Nature);
    assert_eq!(element(0xC79BFF), Element::Arcane);
    assert_eq!(element(0xFFE9A0), Element::Holy);
    assert_eq!(element(0x3A9AFF), Element::Water);
    assert_eq!(crate::props::BURSTS[(crate::props::FX_HIT_0 + 2 + Element::Shadow as u8) as usize].0, "fx-hit-shadow");
    assert_eq!(crate::props::BURSTS[(crate::props::FX_CAST_0 + Element::Shadow as u8) as usize].0, "fx-cast-shadow");
}
