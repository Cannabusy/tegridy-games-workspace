//! What the frame carries about pets: each online visitor's own pet book, ready to send when
//! it changes, and every pet following a character, for the once-a-second "pets near you".

use lw_kernel::fx::{sq, tiles, V2};
use lw_kernel::world::{Kind, World};
use lw_protocol::*;

/// How far around a player other players' pets are listed.
const PETS_REACH: i32 = tiles(24);
/// At most this many pets in one message.
const PETS_MAX: usize = 60;

#[derive(Default)]
pub struct PetFrame {
    /// (revision, start, length) by character, into `bytes`.
    at: Vec<(u32, u32, u32)>,
    bytes: Vec<u8>,
    /// Every pet following an online, living character: where, and its wire record.
    near: Vec<(V2, [u8; PET_BYTES])>,
}

pub fn build(world: &World) -> PetFrame {
    let mut f = PetFrame { at: vec![(0, 0, 0); world.pets.len()], ..PetFrame::default() };
    for (id, book) in world.pets.iter().enumerate() {
        let Some(c) = world.chars.get(id) else { break };
        if !c.online || c.kind != Kind::Visitor {
            continue;
        }
        if let Some(p) = book.active_pet().filter(|_| c.alive()) {
            let id = (id as u16).to_le_bytes();
            f.near.push((c.pos, [id[0], id[1], p.species, p.rarity << 4 | p.level.min(15)]));
        }
        let from = f.bytes.len();
        book.encode(S_PETBOOK, world.pet_hatch_secs(c.id).min(u16::MAX as u32) as u16, &mut f.bytes);
        f.at[id] = (book.rev, from as u32, (f.bytes.len() - from) as u32);
    }
    f
}

impl PetFrame {
    /// A character's pet book message and its revision, if it has one.
    pub fn book(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.at.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// The pets around `me`, as one message (none: nothing is written).
    pub fn near_msg(&self, me: V2, out: &mut Vec<u8>) {
        out.extend_from_slice(&[S_PETS, 0]);
        for (_, rec) in self.near.iter().filter(|(pos, _)| pos.dist2(me) <= sq(PETS_REACH)).take(PETS_MAX) {
            out.extend_from_slice(rec);
            out[1] += 1;
        }
    }
}
