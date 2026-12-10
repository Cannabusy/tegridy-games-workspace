//! Equipment. Four worn slots (weapon, ability, armour, ring) and an eight-slot pack.
//!
//! An item is one byte. Its slot, kind, tier, name and bonuses are all computed from that
//! byte, so there is no item table to keep in step between server and client.

use crate::class::*;

pub const EQUIP_SLOTS: usize = 4;
pub const PACK_SLOTS: usize = 8;
pub const BAG_SLOTS: usize = 8;
pub const WEAPON: u8 = 0;
pub const ABILITY: u8 = 1;
pub const ARMOR: u8 = 2;
pub const RING: u8 = 3;
/// Not worn: a dungeon key, used up to open a portal.
pub const KEY: u8 = 4;
pub const SLOT_NAMES: [&str; 4] = ["Weapon", "Ability", "Armour", "Ring"];

/// Slot addresses in a move request: worn slots, then the pack, then the bag underfoot.
pub const AT_EQUIP: u8 = 0;
pub const AT_PACK: u8 = 4;
pub const AT_BAG: u8 = 16;

pub const MAX_TIER: u8 = 6;
const WEAPON_BASE: u8 = 1;
const ABILITY_BASE: u8 = 33;
const ARMOR_BASE: u8 = 65;
const RING_BASE: u8 = 89;
const KEY_BASE: u8 = 121;
const END: u8 = KEY_BASE + crate::dungeon::MAX_DUNGEONS as u8;

/// The key to a dungeon.
pub const fn key(dungeon: u8) -> u8 {
    KEY_BASE + dungeon
}

const WEAPON_KINDS: [&str; 4] = ["Wand", "Sword", "Rifle", "Bow"];
const ABILITY_KINDS: [&str; 4] = ["Tome", "Shield", "Grenade", "Quiver"];
const ARMOR_KINDS: [&str; 3] = ["Robe", "Plate", "Leather"];
const TIER_WORDS: [&str; 7] = ["Worn", "Iron", "Steel", "Runed", "Gilded", "Storm", "Ancient"];
const RING_WORDS: [&str; 4] = ["Copper", "Silver", "Gold", "Star"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Item {
    pub id: u8,
    pub slot: u8,
    pub kind: u8,
    pub tier: u8,
}

pub const fn weapon(class: u8, tier: u8) -> u8 {
    WEAPON_BASE + (class & 3) * 8 + tier
}

pub const fn ability(class: u8, tier: u8) -> u8 {
    ABILITY_BASE + (class & 3) * 8 + tier
}

/// Priests wear robes, knights plate, archers and soldiers leather.
pub const fn armor_kind(class: u8) -> u8 {
    match class & 3 {
        1 => 1,
        2 | 3 => 2,
        _ => 0,
    }
}

pub const fn armor(class: u8, tier: u8) -> u8 {
    ARMOR_BASE + armor_kind(class) * 8 + tier
}

pub const fn ring(stat: u8, tier: u8) -> u8 {
    RING_BASE + (stat & 7) * 4 + (tier & 3)
}

pub fn item(id: u8) -> Option<Item> {
    let (slot, base, per) = match id {
        WEAPON_BASE..ABILITY_BASE => (WEAPON, WEAPON_BASE, 8),
        ABILITY_BASE..ARMOR_BASE => (ABILITY, ABILITY_BASE, 8),
        ARMOR_BASE..RING_BASE => (ARMOR, ARMOR_BASE, 8),
        RING_BASE..KEY_BASE => (RING, RING_BASE, 4),
        KEY_BASE..END => return Some(Item { id, slot: KEY, kind: id - KEY_BASE, tier: 0 }),
        _ => return None,
    };
    let (kind, tier) = ((id - base) / per, (id - base) % per);
    (slot == RING || tier <= MAX_TIER).then_some(Item { id, slot, kind, tier })
}

impl Item {
    pub fn name(&self) -> String {
        match self.slot {
            WEAPON => format!("{} {}", TIER_WORDS[self.tier as usize], WEAPON_KINDS[self.kind as usize]),
            ABILITY => format!("{} {}", TIER_WORDS[self.tier as usize], ABILITY_KINDS[self.kind as usize]),
            ARMOR => format!("{} {}", TIER_WORDS[self.tier as usize], ARMOR_KINDS[self.kind as usize]),
            RING => format!("{} Ring of {}", RING_WORDS[self.tier as usize], STAT_NAMES[self.kind as usize]),
            // Which dungeon a key opens is content: whoever shows it adds that name.
            _ => "Key".to_string(),
        }
    }

    /// What it adds to each stat while worn.
    pub fn bonus(&self) -> [i16; STAT_COUNT] {
        let t = self.tier as i16;
        let mut b = [0i16; STAT_COUNT];
        match (self.slot, self.kind) {
            (ARMOR, 0) => {
                b[DEF] = 1 + t;
                b[WIS] = t;
                b[MP] = 5 * t;
            }
            (ARMOR, 1) => {
                b[DEF] = 3 + 2 * t;
                b[HP] = 10 * t;
            }
            (ARMOR, _) => {
                b[DEF] = 2 + 3 * t / 2;
                b[DEX] = t;
            }
            (RING, k) => b[k as usize] = if k as usize <= MP { 20 << t } else { 2 * (t + 1) },
            _ => {}
        }
        b
    }

    /// What it does, for a tooltip.
    pub fn describe(&self) -> String {
        match self.slot {
            WEAPON => format!("Tier {}. Damage +{}%", self.tier, 35 * self.tier as u32),
            ABILITY => format!("Tier {}. Power +{}%", self.tier, 20 * self.tier as u32),
            KEY => "Double-click to open a portal".to_string(),
            _ => self.bonus().iter().enumerate().filter(|(_, &v)| v != 0).map(|(i, v)| format!("+{} {}", v, STAT_NAMES[i])).collect::<Vec<_>>().join("  "),
        }
    }

    /// May this class wear it in this worn slot?
    pub fn fits(&self, class: u8, slot: u8) -> bool {
        self.slot == slot
            && self.slot != KEY
            && match self.slot {
                WEAPON | ABILITY => self.kind == class & 3,
                ARMOR => self.kind == armor_kind(class),
                _ => true,
            }
    }
}

/// What a new character wears.
pub fn starter(class: u8) -> [u8; EQUIP_SLOTS] {
    [weapon(class, 0), ability(class, 0), armor(class, 0), 0]
}

/// What a monster of this tier drops when it drops anything: a random slot, for a random
/// class, at the tier's level of gear or one below. Bosses drop one tier better.
pub fn drop_for(tier: u8, boss: bool, r: u64) -> u8 {
    let t = ((tier.max(1) - 1) + boss as u8 + (r >> 20 & 1) as u8).min(MAX_TIER);
    let class = crate::class::PLAYABLE[(r >> 8) as usize % crate::class::PLAYABLE.len()];
    match r % 10 {
        0..=3 => weapon(class, t),
        4..=5 => ability(class, t.min(5)),
        6..=8 => ARMOR_BASE + ((r >> 12) % 3) as u8 * 8 + t,
        _ => ring((r >> 14 & 7) as u8, (t / 2).min(3)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_fit_their_class() {
        for class in 0..4 {
            for tier in 0..=MAX_TIER {
                for (id, slot) in [(weapon(class, tier), WEAPON), (ability(class, tier), ABILITY), (armor(class, tier), ARMOR)] {
                    let it = item(id).unwrap();
                    assert_eq!((it.slot, it.tier), (slot, tier));
                    assert!(it.fits(class, slot));
                    assert!(!it.fits(class, (slot + 1) % 4));
                    assert!(!it.name().is_empty());
                }
            }
            assert!(!item(weapon(class, 0)).unwrap().fits((class + 1) % 4, WEAPON));
        }
        // Saved characters hold these numbers. They are never renumbered: new items take new ids.
        assert_eq!((weapon(0, 0), ability(0, 0), armor(0, 0), ring(0, 0), key(0)), (1, 33, 65, 89, 121));
        assert_eq!((weapon(3, 6), ability(3, 5), armor(3, 6), ring(7, 3), key(4)), (31, 62, 87, 120, 125));
        assert_eq!(item(0), None);
        assert_eq!(item(200), None);
        assert_eq!(item(ring(ATT as u8, 2)).unwrap().bonus()[ATT], 6);
        for r in 0..2000u64 {
            assert!(item(drop_for((r % 5) as u8 + 1, r % 7 == 0, crate::rng::mix(r))).is_some());
        }
    }
}
