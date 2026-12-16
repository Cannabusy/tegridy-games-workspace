//! Item instances: which copy someone owns (ARCHITECTURE-SPEC section 3.2).
//!
//! A `Gear` says what an item is and what was rolled on it; two equal ones cannot be told
//! apart. An instance id names one owned copy of a piece of gear (weapon, ability, armour,
//! ring; stackables have none). It is 64 bits: the design number in the top twenty, a serial
//! below, so an id can never drift onto another design unnoticed.
//!
//! Ids are not carried by the code that moves items. They sit beside every slot that can
//! hold gear (worn, pack, bank, loot bags) with the `Gear` last seen there, and once a tick
//! `settle_instances` looks at the slots that changed: a copy that left one slot and turned
//! up in another, bit for bit, is the same copy (a move, a trade, a pickup, a deposit); a
//! copy whose slot now holds the same design with other rolls was reworked in place (forge,
//! enchanting table); what turned up from nowhere is new and gets an id; what is left over
//! is gone. So no item code can forget an id, and nothing can be duplicated without a new
//! id being minted for it, on the record.
//!
//! The Market holds no instances: a listed item loses its rarity and enchantments and stacks
//! with every other (Austin's rule), so a copy's identity ends when it is listed and a
//! bought one gets a new id.

use super::*;
use crate::item::DefId;

/// Worn slots, then the pack.
pub const HELD: usize = EQUIP_SLOTS + PACK_SLOTS;
const SERIAL_BITS: u32 = 44;

/// What sits beside a slot: the `Gear` last seen in it and that copy's id (0: none).
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Tag {
    pub seen: Gear,
    pub id: u64,
}

/// Where a copy is: on a character (worn or carried), in a character's bank, or in a loot
/// bag (`NONE`-owned bags are anyone's).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Place {
    Held(u32),
    Vault(u32),
    Bag(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum What {
    /// A new copy: dropped, crafted, bought, given, or first seen in an old save.
    Made,
    /// The same copy somewhere else.
    Moved { from: Place },
    /// Scrapped, listed, lost with a death, left in a bag that ran out.
    Gone,
    /// A save brought an id that is on something else (in this world, or in another save:
    /// `Instances::suspect`): the copy was taken out of play into its owner's quarantine.
    /// Never destroyed: a person decides (`release_quarantined`).
    Quarantined,
    /// An admin put a quarantined copy back in its owner's pack; it got the id `new_id`.
    Released { new_id: u64 },
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct ItemEvent {
    pub tick: u32,
    pub id: u64,
    pub what: What,
    pub at: Place,
}

/// The design an instance id was minted for.
pub const fn instance_def(id: u64) -> DefId {
    (id >> SERIAL_BITS) as DefId
}

/// Does this item get an instance id? Gear does; everything that stacks or is used up does
/// not.
pub fn bears_instance(g: Gear) -> bool {
    g != 0 && item::item(g).is_some_and(|it| it.slot <= item::RING)
}

#[derive(Clone, Debug)]
pub struct Instances {
    /// Beside each character's worn and pack slots, and each bank slot.
    pub held: Vec<[Tag; HELD]>,
    pub vaults: Vec<Vec<Tag>>,
    /// The next serial. The server starts it from the clock and the world's number, so ids
    /// stay unique across restarts and across the worlds of one machine.
    next: u64,
    /// What happened to copies in a player's hands, bank or bags, oldest first; the server
    /// drains it into `items.log`. Residents' gear has ids but leaves no events.
    pub events: Vec<ItemEvent>,
    /// How many ids were minted, events or not.
    pub minted: u64,
    /// Ids the saves on disk hold more than once (the server's scan at start, sorted): every
    /// copy that arrives with one is quarantined, since none can be told from the other.
    pub suspect: Vec<u64>,
    /// Each character's quarantined copies: the gear and the id it claimed. Saved with the
    /// character (`quar=`); out of play until an admin releases them.
    pub quarantine: Vec<Vec<(Gear, u64)>>,
}

impl Default for Instances {
    fn default() -> Self {
        Instances { held: Vec::new(), vaults: Vec::new(), next: 1, events: Vec::new(), minted: 0, suspect: Vec::new(), quarantine: Vec::new() }
    }
}

/// The most events kept between drains: the oldest half goes when it fills.
const EVENTS_MAX: usize = 8192;

impl Instances {
    /// Start serials at `unix_secs` (since 2026-12-01) and this world's number: 28 bits of
    /// seconds, 4 of world, 12 counted within the second (and on into the next when a burst
    /// needs more).
    pub fn start_at(&mut self, unix_secs: i64, world: u8) {
        const EPOCH: i64 = 1_796_083_200;
        let secs = (unix_secs - EPOCH).max(1) as u64 & 0xFFF_FFFF;
        self.next = self.next.max(secs << 16 | ((world & 15) as u64) << 12 | 1);
    }

    fn mint(&mut self, g: Gear) -> u64 {
        let id = (item::def_id(g) as u64) << SERIAL_BITS | (self.next & ((1 << SERIAL_BITS) - 1));
        self.next += 1;
        self.minted += 1;
        id
    }
}

/// A changed slot, by where it is.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Loc {
    place: Place,
    /// The bag's index for a bag (owners repeat), else 0.
    bag: usize,
    slot: usize,
}

impl World {
    /// The copy in one of a character's worn or pack slots (`AT_EQUIP..AT_BAG`), if any.
    pub fn instance_at(&self, id: u32, at: u8) -> u64 {
        self.inst.held.get(id as usize).and_then(|h| h.get(at as usize)).map_or(0, |t| t.id)
    }

    /// Is this id on anything in the world?
    pub fn holds_instance(&self, id: u64) -> bool {
        id != 0 && (self.inst.held.iter().any(|h| h.iter().any(|t| t.id == id)) || self.inst.vaults.iter().any(|v| v.iter().any(|t| t.id == id)) || self.bags.iter().any(|b| b.tags.iter().any(|t| t.id == id)))
    }

    /// A character's instance ids as saved: worn and pack, then the bank.
    pub fn instances_of(&self, id: u32) -> (Vec<u64>, Vec<u64>) {
        let i = id as usize;
        let ok = |t: &Tag, g: Gear| if t.seen == g { t.id } else { 0 };
        let c = &self.chars[i];
        let held = self.inst.held.get(i).map_or(Vec::new(), |h| (0..HELD).map(|k| ok(&h[k], if k < EQUIP_SLOTS { c.equip[k] } else { c.pack[k - EQUIP_SLOTS] })).collect());
        let vault = self.inst.vaults.get(i).map_or(Vec::new(), |v| v.iter().zip(&self.vaults[i]).map(|(t, &g)| ok(t, g)).collect());
        (held, vault)
    }

    /// Put a saved character's ids back, after its items (`restore_character`,
    /// `restore_trade`). An id is kept when the slot holds gear of the id's design and the
    /// world does not hold that id already; a second copy of an id is the mark of a
    /// duplicated item, so it is recorded and the copy goes into the character's quarantine
    /// (never destroyed, never left in play). Slots without a saved id (an old save) get
    /// theirs at the next tick.
    pub fn restore_instances(&mut self, id: u32, held: &[u64], vault: &[u64]) {
        let i = id as usize;
        self.size_instances();
        // Whatever sat beside this seat's slots belonged to the save that was here before.
        self.inst.held[i] = [Tag::default(); HELD];
        self.inst.vaults[i].iter_mut().for_each(|t| *t = Tag::default());
        let c = self.chars[i];
        let tick = self.tick;
        let mut seen_here: Vec<u64> = Vec::new();
        for k in 0..HELD + self.vaults[i].len() {
            let (g, saved, place) = if k < HELD {
                (if k < EQUIP_SLOTS { c.equip[k] } else { c.pack[k - EQUIP_SLOTS] }, held.get(k).copied().unwrap_or(0), Place::Held(id))
            } else {
                (self.vaults[i][k - HELD], vault.get(k - HELD).copied().unwrap_or(0), Place::Vault(id))
            };
            if !bears_instance(g) {
                let tag = Tag { seen: g, id: 0 };
                if k < HELD { self.inst.held[i][k] = tag } else { self.inst.vaults[i][k - HELD] = tag }
                continue;
            }
            let mut tag = Tag { seen: g, id: 0 };
            if saved != 0 && instance_def(saved) == item::def_id(g) {
                if seen_here.contains(&saved) || self.inst.suspect.binary_search(&saved).is_ok() || self.holds_instance(saved) {
                    self.inst.events.push(ItemEvent { tick, id: saved, what: What::Quarantined, at: place });
                    self.inst.quarantine[i].push((g, saved));
                    if k < EQUIP_SLOTS {
                        self.chars[i].equip[k] = 0;
                    } else if k < HELD {
                        self.chars[i].pack[k - EQUIP_SLOTS] = 0;
                    } else {
                        self.vaults[i][k - HELD] = 0;
                    }
                    self.chars[i].inv_rev += 1;
                    tag = Tag::default();
                } else {
                    tag.id = saved;
                    seen_here.push(saved);
                }
            } else {
                // No id, or one for another design: a new copy, minted here so the save that
                // follows has it.
                tag.id = self.inst.mint(g);
                seen_here.push(tag.id);
                if self.chars[i].kind == Kind::Visitor {
                    self.inst.events.push(ItemEvent { tick, id: tag.id, what: What::Made, at: place });
                }
            }
            if k < HELD { self.inst.held[i][k] = tag } else { self.inst.vaults[i][k - HELD] = tag }
        }
    }

    /// A saved character's quarantined copies (`quar=`), put back before its ids are: always
    /// called, so a seat never keeps the last character's.
    pub fn restore_quarantine(&mut self, id: u32, saved: Vec<(Gear, u64)>) {
        self.size_instances();
        self.inst.quarantine[id as usize] = saved.into_iter().filter(|&(g, _)| bears_instance(g)).collect();
    }

    pub fn quarantined(&self, id: u32) -> &[(Gear, u64)] {
        self.inst.quarantine.get(id as usize).map_or(&[], |q| &q[..])
    }

    /// An admin's decision: put a character's quarantined copy `n` back in its pack. It gets
    /// a new id (the old one stays on the record as the disputed one). Err: no such copy, or
    /// no room.
    pub fn release_quarantined(&mut self, id: u32, n: usize) -> Result<Gear, &'static str> {
        let i = id as usize;
        let Some(&(g, old)) = self.inst.quarantine.get(i).and_then(|q| q.get(n)) else { return Err("No such quarantined item.") };
        let Some(slot) = self.chars[i].pack.iter().position(|&p| p == 0) else { return Err("Their pack is full.") };
        self.inst.quarantine[i].remove(n);
        let new_id = self.inst.mint(g);
        self.chars[i].pack[slot] = g;
        self.chars[i].inv_rev += 1;
        self.inst.held[i][EQUIP_SLOTS + slot] = Tag { seen: g, id: new_id };
        self.inst.events.push(ItemEvent { tick: self.tick, id: old, what: What::Released { new_id }, at: Place::Held(id) });
        Ok(g)
    }

    /// An admin's other decision: the quarantined copy is the false one and goes for good.
    pub fn discard_quarantined(&mut self, id: u32, n: usize) -> Result<Gear, &'static str> {
        let Some(q) = self.inst.quarantine.get_mut(id as usize).filter(|q| n < q.len()) else { return Err("No such quarantined item.") };
        let (g, old) = q.remove(n);
        self.inst.events.push(ItemEvent { tick: self.tick, id: old, what: What::Gone, at: Place::Held(id) });
        Ok(g)
    }

    pub(super) fn size_instances(&mut self) {
        self.inst.quarantine.resize(self.chars.len(), Vec::new());
        self.inst.held.resize(self.chars.len(), [Tag::default(); HELD]);
        self.inst.vaults.resize(self.vaults.len(), Vec::new());
        for (tags, v) in self.inst.vaults.iter_mut().zip(&self.vaults) {
            tags.resize(v.len(), Tag::default());
        }
    }

    /// Whether what happens at `p` goes on the record: a player's, not a resident's.
    fn recorded(&self, p: Place) -> bool {
        match p {
            Place::Held(c) | Place::Vault(c) => self.chars.get(c as usize).is_some_and(|c| c.kind == Kind::Visitor),
            Place::Bag(owner) => owner >= PUBLIC || self.chars.get(owner as usize).is_some_and(|c| c.kind == Kind::Visitor),
        }
    }

    /// Once a tick: give every copy of gear its id, following copies that moved.
    pub(super) fn settle_instances(&mut self) {
        self.size_instances();
        // 1. The slots that changed: what left them goes to `limbo`, what they hold now and
        //    needs an id to `want`.
        let mut limbo: Vec<(Tag, Loc)> = Vec::new();
        let mut want: Vec<(Gear, Loc)> = Vec::new();
        let mut look = |tag: &mut Tag, g: Gear, loc: Loc| {
            if tag.seen == g {
                return;
            }
            if tag.id != 0 {
                limbo.push((*tag, loc));
            }
            *tag = Tag { seen: g, id: 0 };
            if bears_instance(g) {
                want.push((g, loc));
            }
        };
        for (i, c) in self.chars.iter().enumerate() {
            let tags = &mut self.inst.held[i];
            for k in 0..HELD {
                look(&mut tags[k], if k < EQUIP_SLOTS { c.equip[k] } else { c.pack[k - EQUIP_SLOTS] }, Loc { place: Place::Held(i as u32), bag: 0, slot: k });
            }
        }
        for (i, v) in self.vaults.iter().enumerate() {
            for (k, &g) in v.iter().enumerate() {
                look(&mut self.inst.vaults[i][k], g, Loc { place: Place::Vault(i as u32), bag: 0, slot: k });
            }
        }
        for (b, bag) in self.bags.iter_mut().enumerate() {
            for k in 0..BAG_SLOTS {
                look(&mut bag.tags[k], bag.items[k], Loc { place: Place::Bag(bag.owner), bag: b, slot: k });
            }
        }
        if limbo.is_empty() && want.is_empty() {
            return;
        }
        let tick = self.tick;
        let mut events: Vec<ItemEvent> = Vec::new();
        // 2. The same copy, bit for bit, somewhere else: it moved. 3. The same design in the
        //    same slot with other rolls: it was reworked where it was. 4. Otherwise it is new.
        let mut given: Vec<(Loc, u64)> = Vec::with_capacity(want.len());
        for pass in 0..3 {
            want.retain(|&(g, loc)| {
                let found = match pass {
                    0 => limbo.iter().position(|(t, _)| t.seen == g),
                    1 => limbo.iter().position(|(t, at)| *at == loc && instance_def(t.id) == item::def_id(g)),
                    _ => None,
                };
                let id = match (found, pass) {
                    (Some(n), _) => {
                        let (t, from) = limbo.swap_remove(n);
                        if from.place != loc.place {
                            events.push(ItemEvent { tick, id: t.id, what: What::Moved { from: from.place }, at: loc.place });
                        }
                        t.id
                    }
                    (None, 2) => {
                        let id = self.inst.mint(g);
                        events.push(ItemEvent { tick, id, what: What::Made, at: loc.place });
                        id
                    }
                    _ => return true,
                };
                given.push((loc, id));
                false
            });
        }
        for (t, from) in limbo {
            events.push(ItemEvent { tick, id: t.id, what: What::Gone, at: from.place });
        }
        for (loc, id) in given {
            match loc.place {
                Place::Held(c) => self.inst.held[c as usize][loc.slot].id = id,
                Place::Vault(c) => self.inst.vaults[c as usize][loc.slot].id = id,
                Place::Bag(_) => self.bags[loc.bag].tags[loc.slot].id = id,
            }
        }
        // Only what touches a player is kept.
        for e in events {
            let touches = self.recorded(e.at) || matches!(e.what, What::Moved { from } if self.recorded(from));
            if touches {
                if self.inst.events.len() >= EVENTS_MAX {
                    self.inst.events.drain(..EVENTS_MAX / 2);
                }
                self.inst.events.push(e);
            }
        }
    }
}

impl World {
    /// The rule, for tests and the server's own check: every piece of gear anywhere has an
    /// id of its own design, and no id is on two things.
    pub fn check_instances(&self) -> Result<u32, String> {
        let mut ids = std::collections::HashSet::new();
        let mut one = |g: Gear, t: &Tag, at: String| -> Result<(), String> {
            if !bears_instance(g) {
                return if t.id == 0 || t.seen != g { Ok(()) } else { Err(format!("{at}: an id on something that is not gear")) };
            }
            if t.seen != g || t.id == 0 {
                return Err(format!("{at}: gear {g:#x} has no id"));
            }
            if instance_def(t.id) != item::def_id(g) {
                return Err(format!("{at}: id {:#x} is of another design", t.id));
            }
            if !ids.insert(t.id) {
                return Err(format!("{at}: id {:#x} is on two things", t.id));
            }
            Ok(())
        };
        for (i, c) in self.chars.iter().enumerate() {
            for k in 0..HELD {
                one(if k < EQUIP_SLOTS { c.equip[k] } else { c.pack[k - EQUIP_SLOTS] }, &self.inst.held[i][k], format!("character {i} slot {k}"))?;
            }
        }
        for (i, v) in self.vaults.iter().enumerate() {
            for (k, &g) in v.iter().enumerate() {
                one(g, &self.inst.vaults[i][k], format!("bank {i} slot {k}"))?;
            }
        }
        for (b, bag) in self.bags.iter().enumerate() {
            for k in 0..BAG_SLOTS {
                one(bag.items[k], &bag.tags[k], format!("bag {b} slot {k}"))?;
            }
        }
        Ok(ids.len() as u32)
    }
}
