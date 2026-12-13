//! The hideout's training dummies (Austin, 2026-12-13): mannequins and archery targets in the
//! south-west corner of every player's hideout, for trying kits. Type `/dps` and hit them: the
//! meter starts at the first hit and, five seconds later, shows the damage per second above
//! the dummy. If nothing hits them for five seconds it gives up (or shows what it got).
//!
//! The dummies are not monsters: nothing is spawned, nobody else sees your shots on them, and
//! they give no loot, XP, kills, mission progress or life steal. The kernel tests your own
//! bullets against them (`World::step`'s volley loop), rolls the same weapon crits a monster
//! with no Defence would take, and adds the damage to your meter.

use crate::fx::{tenths, tiles, Fx, V2, ONE};
use crate::terrain::Terrain;

/// What each dummy looks like.
pub const MANNEQUIN: u8 = 0;
pub const TARGET: u8 = 1;

/// Where they stand, in tiles from the hideout pocket's corner (see `town::ROOM`): a row along
/// the south wall west of the door, two mannequins between two archery targets, clear of the
/// pillar at (13, 27) so you can shoot them from the open floor to the north.
pub const SPOTS: [(i32, i32, u8); 4] = [(10, 31, TARGET), (12, 31, MANNEQUIN), (15, 31, MANNEQUIN), (17, 31, TARGET)];
/// How big a dummy is to a bullet (added to the bullet's own radius).
pub const RADIUS: Fx = tenths(5);
/// The meter's window, and how long it waits for the first hit, in seconds.
pub const WINDOW_SECS: u32 = 5;
/// The hover tooltip.
pub const HINT: &str = "Type /dps to begin";

/// Meter states, as sent in `S_DPS`.
pub const IDLE: u8 = 0;
/// `/dps` typed, waiting for the first hit.
pub const ARMED: u8 = 1;
/// Counting: the first hit has landed.
pub const COUNTING: u8 = 2;
/// Finished: `dps` holds the result.
pub const DONE: u8 = 3;

/// Where dummy `k` stands.
pub fn spot(t: &Terrain, k: usize) -> V2 {
    let (px, py) = t.pockets[t.hideout_slot()].corner;
    let (x, y, _) = SPOTS[k % SPOTS.len()];
    V2::new(tiles(px + x) + ONE / 2, tiles(py + y) + ONE / 2)
}

/// The dummies' positions, in order.
pub fn spots(t: &Terrain) -> [V2; SPOTS.len()] {
    std::array::from_fn(|k| spot(t, k))
}

/// The meter as the client sees it: `S_DPS, state, tenths of a second counted (u16), hits
/// (u16), damage (u32), damage per second (u32)`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Meter {
    pub state: u8,
    pub tenths: u16,
    pub hits: u16,
    pub damage: u32,
    pub dps: u32,
}

pub const METER_BYTES: usize = 1 + 2 + 2 + 4 + 4;

impl Meter {
    pub fn encode(&self, op: u8, out: &mut Vec<u8>) {
        out.push(op);
        out.push(self.state);
        out.extend_from_slice(&self.tenths.to_le_bytes());
        out.extend_from_slice(&self.hits.to_le_bytes());
        out.extend_from_slice(&self.damage.to_le_bytes());
        out.extend_from_slice(&self.dps.to_le_bytes());
    }

    /// From the bytes after the op.
    pub fn decode(b: &[u8]) -> Option<Meter> {
        if b.len() < METER_BYTES {
            return None;
        }
        let u16_at = |i: usize| u16::from_le_bytes([b[i], b[i + 1]]);
        let u32_at = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        Some(Meter { state: b[0], tenths: u16_at(1), hits: u16_at(3), damage: u32_at(5), dps: u32_at(9) })
    }
}

/// Damage per second from `damage` dealt over `ticks` ticks at `hz` (at least one second, so
/// a single hit right at the end of a short run is not a huge number).
pub fn per_second(damage: i64, ticks: u32, hz: u32) -> u32 {
    (damage.max(0) * hz as i64 / ticks.max(hz) as i64).min(u32::MAX as i64) as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meter_round_trips() {
        let m = Meter { state: DONE, tenths: 50, hits: 31, damage: 12_345, dps: 2_469 };
        let mut b = Vec::new();
        m.encode(0x25, &mut b);
        assert_eq!(b.len(), METER_BYTES + 1);
        assert_eq!(Meter::decode(&b[1..]), Some(m));
        assert_eq!(per_second(1500, 150, 30), 300);
        assert_eq!(per_second(100, 3, 30), 100, "under a second counts as one");
    }

    #[test]
    fn dummies_stand_on_open_floor_in_the_room() {
        let (x0, y0, x1, y1) = crate::town::ROOM;
        for &(x, y, _) in &SPOTS {
            assert!(x >= x0 && x <= x1 && y >= y0 && y <= y1);
            assert_ne!(crate::town::hideout_tile(x, y), crate::terrain::WALL);
            assert_ne!((x, y), crate::town::HIDEOUT_DOOR);
        }
    }
}
