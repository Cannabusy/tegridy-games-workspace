//! What the frame carries about pets: each online visitor's own pet book, ready to send when
//! it changes (and its crafting stations), and every pet following a character, for the once-a-second "pets near you".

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
    /// Each online visitor's crafting stations: (revision, start, length) into `bytes`.
    shops: Vec<(u32, u32, u32)>,
    /// Each online visitor's player-to-player trade, once they have had one: (revision,
    /// start, length) into `bytes`.
    barters: Vec<(u32, u32, u32)>,
    /// Each online visitor's missions, pass and calendar, with the world event.
    journeys: Vec<(u32, u32, u32)>,
    /// Each online visitor's `/dps` meter, once they have used it.
    meters: Vec<(u32, u32, u32)>,
    /// Each online visitor's gathering, once they have tried it.
    gathers: Vec<(u32, u32, u32)>,
    /// Each online visitor's permanent record, for a few ticks after they ask for it.
    legacies: Vec<(u32, u32, u32)>,
    /// Each online visitor's own latest Market fills, once they have one or asked.
    histories: Vec<(u32, u32, u32)>,
}

pub fn build(world: &World) -> PetFrame {
    let mut f = PetFrame { histories: vec![(0, 0, 0); world.chars.len()], legacies: vec![(0, 0, 0); world.chars.len()], gathers: vec![(0, 0, 0); world.chars.len()], at: vec![(0, 0, 0); world.pets.len()], shops: vec![(0, 0, 0); world.chars.len()], barters: vec![(0, 0, 0); world.chars.len()], journeys: vec![(0, 0, 0); world.chars.len()], meters: vec![(0, 0, 0); world.chars.len()], ..PetFrame::default() };
    let event = world.event_view();
    for c in world.chars.iter().filter(|c| c.online && c.kind == Kind::Visitor) {
        let rev = world.barter_rev_of(c.id);
        if rev != 0 {
            let from = f.bytes.len();
            barter_state(world, c.id, rev).encode(&mut f.bytes);
            f.barters[c.id as usize] = (rev, from as u32, (f.bytes.len() - from) as u32);
        }
        let j = world.journey(c.id);
        let from = f.bytes.len();
        f.bytes.push(S_JOURNEY);
        j.encode(&mut f.bytes);
        event.encode(&mut f.bytes);
        f.journeys[c.id as usize] = (j.rev.wrapping_add(world.event.rev.wrapping_mul(0x9E37_79B9)), from as u32, (f.bytes.len() - from) as u32);
        let (rev, meter) = world.dps_meter(c.id);
        if rev != 0 {
            let from = f.bytes.len();
            meter.encode(S_DPS, &mut f.bytes);
            f.meters[c.id as usize] = (rev, from as u32, (f.bytes.len() - from) as u32);
        }
        let (rev, view) = world.gather_view(c.id);
        if rev != 0 {
            let from = f.bytes.len();
            view.encode(S_GATHER, &mut f.bytes);
            f.gathers[c.id as usize] = (rev, from as u32, (f.bytes.len() - from) as u32);
        }
        // Market history: ticks become the server's clock, counted back from now.
        let rev = world.exchange.recent_rev.get(c.id as usize).copied().unwrap_or(0);
        if rev != 0 {
            let now = crate::game::unix_now();
            let fills = world.exchange.recent[c.id as usize]
                .iter()
                .map(|r| MarketFill { code: r.code, qty: r.qty, price: r.price.max(0) as u64, buy: r.buy, unix: (now - (world.tick as i64 - r.tick).max(0) / lw_kernel::config::TICK_HZ as i64).clamp(0, u32::MAX as i64) as u32 })
                .collect();
            let from = f.bytes.len();
            MarketHistory { fills }.encode(&mut f.bytes);
            f.histories[c.id as usize] = (rev, from as u32, (f.bytes.len() - from) as u32);
        }
        if let Some((rev, l)) = world.legacy_asked(c.id) {
            let from = f.bytes.len();
            l.encode(S_LEGACY, &mut f.bytes);
            f.legacies[c.id as usize] = (rev, from as u32, (f.bytes.len() - from) as u32);
        }
        let w = world.workshop(c.id);
        let from = f.bytes.len();
        w.encode(S_WORKSHOP, world.workshop_secs(c.id), &mut f.bytes);
        // The world's crafting switches, so the client shows what the server will charge
        // (`EconConfig::craft_bits`; older clients stop reading before it).
        f.bytes.push(world.econ_cfg.craft_bits());
        // Protocol 123: what the Pet Sitter sells and the rarest guaranteed egg
        // (`EggConfig::client_byte`), sent on joining like the craft byte.
        f.bytes.push(world.egg_cfg.client_byte());
        // D-BASE-3: the second crafting byte (`EconConfig::craft_bits2`); older clients stop
        // reading before it.
        f.bytes.push(world.econ_cfg.craft_bits2());
        f.shops[c.id as usize] = (w.rev, from as u32, (f.bytes.len() - from) as u32);
    }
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

/// What `id` sees of their player-to-player trade (or how the last one ended).
pub fn barter_state(world: &World, id: u32, rev: u32) -> BarterState {
    use lw_kernel::world::barter as b;
    let offer = |s: &b::BarterSide| BarterOffer { accepted: s.accepted, changed: s.changed, slots: s.slots, items: s.gear };
    match world.barter_of(id) {
        Some(t) => {
            let me = t.side_of(id).unwrap_or(0);
            let note = match t.note {
                b::NOTE_ROOM_0 | b::NOTE_ROOM_1 if (t.note == b::NOTE_ROOM_0) == (me == 0) => BARTER_NOTE_YOUR_ROOM,
                b::NOTE_ROOM_0 | b::NOTE_ROOM_1 => BARTER_NOTE_THEIR_ROOM,
                _ => 0,
            };
            BarterState { rev, offer_rev: t.offer_rev, partner: t.sides[1 - me].who as u16, ended: BARTER_OPEN, note, open: true, mine: offer(&t.sides[me]), theirs: offer(&t.sides[1 - me]) }
        }
        None => {
            let (why, partner) = world.barter_end_of(id);
            BarterState { rev, partner: partner as u16, ended: why, ..BarterState::default() }
        }
    }
}

impl PetFrame {
    /// A character's player-to-player trade message and its revision.
    pub fn barter(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.barters.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// A character's pet book message and its revision, if it has one.
    pub fn book(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.at.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// A character's missions/pass/event message and its revision.
    pub fn journey(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.journeys.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// A character's `/dps` meter message and its revision.
    pub fn meter(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.meters.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// A character's permanent record message and the number of the asking.
    /// A character's Market history message and its revision.
    pub fn history(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.histories.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    pub fn legacy(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.legacies.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// A character's gathering message and its revision.
    pub fn gather(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.gathers.get(ch as usize)?;
        (len > 0).then(|| (rev, &self.bytes[at as usize..(at + len) as usize]))
    }

    /// A character's crafting stations message and its revision.
    pub fn workshop(&self, ch: u32) -> Option<(u32, &[u8])> {
        let &(rev, at, len) = self.shops.get(ch as usize)?;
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
