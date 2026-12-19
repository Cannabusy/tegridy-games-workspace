//! Player-to-player trades, in Pocket Dim, the way RuneScape does them.
//!
//! One player asks another (right-click them, or their name in chat); when the other asks
//! back, a trade opens between the two. Each puts pack items (up to `BARTER_SLOTS`) on the
//! table. Gold is not traded: it is not an item (Austin, 2026-12-12). Any change to either offer clears both accepts, and an item taken off
//! or swapped is flagged so the other side's window pulses red on it for the rest of the
//! trade. An accept names the offer revision it saw, so nothing can be slipped in between
//! looking and clicking. When both have accepted the same offers, everything changes hands
//! at once, or nothing does. Walking more than `BARTER_REACH` apart, leaving Pocket Dim or
//! logging out ends it.
//!
//! Nothing is minted or burned: items move between packs.

use super::*;

/// Items each side can offer.
pub const BARTER_SLOTS: usize = 12;
/// A trade ends when the two are farther apart than this.
pub const BARTER_REACH: Fx = tiles(3);
/// How far away someone can be asked (about a screen).
pub const ASK_REACH: Fx = tiles(16);
/// How long an ask waits for an answer.
pub const ASK_TICKS: u32 = 30 * TICK_HZ;
/// An empty offer position.
pub const NO_SLOT: u8 = 255;

// Why a character's last trade ended (`World::barter_end`).
pub const END_NONE: u8 = 0;
pub const END_DONE: u8 = 1;
/// The other side declined or closed the window.
pub const END_THEY_CANCELLED: u8 = 2;
pub const END_YOU_CANCELLED: u8 = 3;
pub const END_FAR: u8 = 4;
/// One of the two left Pocket Dim, logged out or died.
pub const END_LEFT: u8 = 5;

// A note on an open trade, for both windows.
pub const NOTE_NONE: u8 = 0;
/// The first side (`sides[0]`) has no room for what it would get.
pub const NOTE_ROOM_0: u8 = 1;
pub const NOTE_ROOM_1: u8 = 2;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BarterSide {
    pub who: u32,
    /// The pack slot at each offer position (`NO_SLOT`: empty).
    pub slots: [u8; BARTER_SLOTS],
    /// What was in that pack slot when it was offered.
    pub gear: [Gear; BARTER_SLOTS],
    pub accepted: bool,
    /// Offer positions whose item was taken back or swapped (a bit each).
    pub changed: u16,
}

/// A finished trade, as the server logs it (OPS-08): both sides, and what each gave, with
/// each gear copy's instance id (0 for stackables: coins, materials, keys, food).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Done {
    pub tick: u32,
    pub who: [u32; 2],
    /// What side 0 gave and what side 1 gave: (item, instance id).
    pub gave: [Vec<(Gear, u64)>; 2],
}

/// Finished trades kept between drains at most; the oldest half goes when it fills.
pub const DONE_MAX: usize = 1024;

impl BarterSide {
    fn new(who: u32) -> Self {
        BarterSide { who, slots: [NO_SLOT; BARTER_SLOTS], gear: [0; BARTER_SLOTS], accepted: false, changed: 0 }
    }

    pub fn count(&self) -> usize {
        self.slots.iter().filter(|&&s| s != NO_SLOT).count()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Barter {
    pub sides: [BarterSide; 2],
    /// Goes up whenever either offer changes: an accept must name it.
    pub offer_rev: u32,
    pub note: u8,
}

impl Barter {
    /// Which side `id` is (0 or 1).
    pub fn side_of(&self, id: u32) -> Option<usize> {
        self.sides.iter().position(|s| s.who == id)
    }
}

/// A pending ask: from, to, the tick it lapses.
pub type Ask = (u32, u32, u32);

impl World {
    /// Pocket Dim itself (not a hideout).
    fn in_pocket_dim(&self, p: V2) -> bool {
        in_safe(self.town, p) && !self.terrain.in_hideout(p)
    }

    /// The trade `id` is in, by index.
    pub fn barter_index(&self, id: u32) -> Option<usize> {
        self.barters.iter().position(|b| b.side_of(id).is_some())
    }

    /// The trade `id` is in.
    pub fn barter_of(&self, id: u32) -> Option<&Barter> {
        self.barter_index(id).map(|i| &self.barters[i])
    }

    /// Whether `from` may ask `to` to trade now, and if so whether the trade would open at once
    /// (`to` asked first and they stand close enough). The server uses this to word its notices;
    /// the command checks it again when it runs.
    pub fn barter_check(&self, from: u32, to: u32) -> Result<bool, &'static str> {
        let (Some(a), Some(b)) = (self.chars.get(from as usize), self.chars.get(to as usize)) else { return Err("they are not here.") };
        if from == to {
            return Err("you can't trade with yourself.");
        }
        if a.kind != Kind::Visitor || !a.online || !a.alive() {
            return Err("you can't trade right now.");
        }
        if !self.in_pocket_dim(a.pos) {
            return Err("trades happen in Pocket Dim.");
        }
        if b.kind != Kind::Visitor || !b.online || !b.alive() || !self.in_pocket_dim(b.pos) {
            return Err("they are not taking trades.");
        }
        if a.pos.dist2(b.pos) > sq(ASK_REACH) {
            return Err("they are too far away.");
        }
        if self.barter_index(from).is_some() {
            return Err("you are already trading.");
        }
        if self.barter_index(to).is_some() {
            return Err("they are busy trading.");
        }
        let asked_me = self.barter_asks.iter().any(|&(f, t, until)| f == to && t == from && until > self.tick);
        Ok(asked_me && a.pos.dist2(b.pos) <= sq(BARTER_REACH))
    }

    fn barter_touch(&mut self, id: u32) {
        let i = id as usize;
        if self.barter_rev.len() <= i {
            self.barter_rev.resize(i + 1, 0);
            self.barter_end.resize(i + 1, (END_NONE, NONE));
        }
        self.barter_rev[i] = self.barter_rev[i].wrapping_add(1);
    }

    /// The trade state's revision for `id`: goes up whenever anything they see changes.
    pub fn barter_rev_of(&self, id: u32) -> u32 {
        self.barter_rev.get(id as usize).copied().unwrap_or(0)
    }

    /// How `id`'s last trade ended, and with whom (`NONE` if never).
    pub fn barter_end_of(&self, id: u32) -> (u8, u32) {
        self.barter_end.get(id as usize).copied().unwrap_or((END_NONE, NONE))
    }

    fn barter_changed(&mut self, k: usize) {
        let b = &mut self.barters[k];
        b.offer_rev = b.offer_rev.wrapping_add(1);
        b.sides[0].accepted = false;
        b.sides[1].accepted = false;
        b.note = NOTE_NONE;
        let (a, c) = (b.sides[0].who, b.sides[1].who);
        self.barter_touch(a);
        self.barter_touch(c);
    }

    /// End trade `k`: `why` for the side `by` (the one who caused it), `other` for the other.
    fn barter_close(&mut self, k: usize, by: usize, why: u8, other: u8) {
        let b = self.barters.swap_remove(k);
        for (s, side) in b.sides.iter().enumerate() {
            self.barter_touch(side.who);
            let partner = b.sides[1 - s].who;
            self.barter_end[side.who as usize] = (if s == by { why } else { other }, partner);
        }
    }

    pub(super) fn barter_command(&mut self, id: u32, cmd: Command) {
        match cmd {
            Command::BarterAsk { target } => {
                match self.barter_check(id, target) {
                    Ok(true) => {
                        self.barter_asks.retain(|&(f, t, _)| !(f == target && t == id) && f != id);
                        self.barters.push(Barter { sides: [BarterSide::new(target), BarterSide::new(id)], offer_rev: 1, note: NOTE_NONE });
                        self.barter_touch(id);
                        self.barter_touch(target);
                    }
                    Ok(false) => {
                        // Waits for them to ask back. One ask at a time each.
                        self.barter_asks.retain(|&(f, _, _)| f != id);
                        self.barter_asks.push((id, target, self.tick + ASK_TICKS));
                    }
                    Err(_) => {}
                }
            }
            Command::BarterOffer { pack } => {
                let Some(k) = self.barter_index(id) else { return };
                let s = self.barters[k].side_of(id).unwrap();
                let p = pack as usize;
                if p >= PACK_SLOTS {
                    return;
                }
                let side = &mut self.barters[k].sides[s];
                if let Some(at) = side.slots.iter().position(|&x| x == pack) {
                    // Taken back: the position stays empty, and flagged.
                    side.slots[at] = NO_SLOT;
                    side.gear[at] = 0;
                    side.changed |= 1 << at;
                } else {
                    let g = self.chars[id as usize].pack[p];
                    if g == 0 {
                        return;
                    }
                    let Some(at) = side.slots.iter().position(|&x| x == NO_SLOT) else { return };
                    // Something new where something was taken back is a swap: it stays flagged.
                    side.slots[at] = pack;
                    side.gear[at] = g;
                }
                self.barter_changed(k);
            }
            Command::BarterAccept { rev } => {
                let Some(k) = self.barter_index(id) else { return };
                if self.barters[k].offer_rev != rev {
                    return;
                }
                let s = self.barters[k].side_of(id).unwrap();
                self.barters[k].sides[s].accepted = true;
                let (a, b) = (self.barters[k].sides[0].who, self.barters[k].sides[1].who);
                self.barter_touch(a);
                self.barter_touch(b);
                if self.barters[k].sides.iter().all(|x| x.accepted) {
                    self.barter_finish(k);
                }
            }
            Command::BarterCancel => {
                self.barter_asks.retain(|&(f, t, _)| f != id && t != id);
                if let Some(k) = self.barter_index(id) {
                    let s = self.barters[k].side_of(id).unwrap();
                    self.barter_close(k, s, END_YOU_CANCELLED, END_THEY_CANCELLED);
                }
            }
            _ => {}
        }
    }

    /// Both accepted: swap everything, or nothing if it no longer fits.
    fn barter_finish(&mut self, k: usize) {
        let b = self.barters[k];
        let [x, y] = b.sides;
        // What was offered must still be where it was offered: an item moved out of its slot
        // (and another put there) in the same tick as the last accept comes off the offer and
        // both must accept again, so nobody is ever handed a substitute (economy audit
        // finding 5). `barter_step` does the same between ticks.
        let mut moved = false;
        for s in 0..2 {
            let side = b.sides[s];
            for at in 0..BARTER_SLOTS {
                let p = side.slots[at];
                if p != NO_SLOT && self.chars[side.who as usize].pack[p as usize] != side.gear[at] {
                    let side = &mut self.barters[k].sides[s];
                    side.slots[at] = NO_SLOT;
                    side.gear[at] = 0;
                    side.changed |= 1 << at;
                    moved = true;
                }
            }
        }
        if moved {
            return self.barter_changed(k);
        }
        // Room: the empty pack slots, plus the ones the offer frees.
        for (s, (me, them)) in [(&x, &y), (&y, &x)].into_iter().enumerate() {
            let free = self.chars[me.who as usize].pack.iter().filter(|&&g| g == 0).count();
            if free + me.count() < them.count() {
                self.barters[k].note = if s == 0 { NOTE_ROOM_0 } else { NOTE_ROOM_1 };
                return self.barter_unaccept(k);
            }
        }
        let take = |w: &mut World, side: &BarterSide| -> Vec<Gear> {
            let c = &mut w.chars[side.who as usize];
            side.slots.iter().zip(&side.gear).filter(|(&p, _)| p != NO_SLOT).map(|(&p, &g)| {
                assert_eq!(c.pack[p as usize], g, "checked above");
                std::mem::take(&mut c.pack[p as usize])
            }).collect()
        };
        // The record (OPS-08), before the items leave their slots: each copy's id is beside
        // its pack slot until the next settle.
        let gave = |w: &World, side: &BarterSide| -> Vec<(Gear, u64)> {
            side.slots.iter().zip(&side.gear).filter(|(&p, _)| p != NO_SLOT).map(|(&p, &g)| (g, w.inst.held.get(side.who as usize).map(|h| h[item::EQUIP_SLOTS + p as usize]).filter(|t| t.seen == g).map_or(0, |t| t.id))).collect()
        };
        let done = Done { tick: self.tick, who: [x.who, y.who], gave: [gave(self, &x), gave(self, &y)] };
        if self.barters_done.len() >= DONE_MAX {
            self.barters_done.drain(..DONE_MAX / 2);
        }
        self.barters_done.push(done);
        let (to_y, to_x) = (take(self, &x), take(self, &y));
        // Egg items changing hands (S46 telemetry).
        let (ey, ex) = (crate::world::pet_econ::eggs_in(to_y.iter()), crate::world::pet_econ::eggs_in(to_x.iter()));
        self.eggs_traded(x.who, y.who, &ey);
        self.eggs_traded(y.who, x.who, &ex);
        self.watch_barter(x.who, &to_y, y.who, &to_x);
        for (who, goods) in [(y.who, to_y), (x.who, to_x)] {
            let c = &mut self.chars[who as usize];
            for g in goods {
                if let Some(free) = c.pack.iter().position(|&p| p == 0) {
                    c.pack[free] = g;
                }
            }
            // Coins received join the coin stack already carried.
            c.merge_coins();
            c.inv_rev += 1;
        }
        for who in [x.who, y.who] {
            self.sync_stock(who);
        }
        self.barter_close(k, 0, END_DONE, END_DONE);
    }

    fn barter_unaccept(&mut self, k: usize) {
        let b = &mut self.barters[k];
        b.sides[0].accepted = false;
        b.sides[1].accepted = false;
        let (a, c) = (b.sides[0].who, b.sides[1].who);
        self.barter_touch(a);
        self.barter_touch(c);
    }

    /// Once a tick: asks lapse, and trades end when the two walk apart, leave or log out. An
    /// offered item that left its pack slot comes off the offer, flagged.
    pub(super) fn barter_step(&mut self) {
        let tick = self.tick;
        self.barter_asks.retain(|&(_, _, until)| until > tick);
        let mut k = 0;
        while k < self.barters.len() {
            let b = self.barters[k];
            let gone = |w: &World, id: u32| {
                let c = &w.chars[id as usize];
                !c.online || !c.alive() || !w.in_pocket_dim(c.pos)
            };
            if let Some(s) = (0..2).find(|&s| gone(self, b.sides[s].who)) {
                self.barter_close(k, s, END_LEFT, END_LEFT);
                continue;
            }
            let (pa, pb) = (self.chars[b.sides[0].who as usize].pos, self.chars[b.sides[1].who as usize].pos);
            if pa.dist2(pb) > sq(BARTER_REACH) {
                self.barter_close(k, 0, END_FAR, END_FAR);
                continue;
            }
            let mut moved = false;
            for s in 0..2 {
                let who = b.sides[s].who as usize;
                for at in 0..BARTER_SLOTS {
                    let p = b.sides[s].slots[at];
                    if p != NO_SLOT && self.chars[who].pack[p as usize] != b.sides[s].gear[at] {
                        let side = &mut self.barters[k].sides[s];
                        side.slots[at] = NO_SLOT;
                        side.gear[at] = 0;
                        side.changed |= 1 << at;
                        moved = true;
                    }
                }
            }
            if moved {
                self.barter_changed(k);
            }
            k += 1;
        }
    }
}
