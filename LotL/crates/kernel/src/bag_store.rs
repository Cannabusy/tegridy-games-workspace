//! Loot bags that outlive a restart or a hand-over (D4, decision response DR-05/DR-10).
//!
//! A character's own loot bags are saved with it, in the same account snapshot as its pack
//! (`bags=` in the save line, written by the server). The snapshot is one tick for every
//! account a world holds, written as one batch through the store's journal, so a crash brings
//! back each item either in the bag or in the pack it was picked up into, never both and
//! never neither. That is the whole of exactly-once pickup across a crash: pickup itself is a
//! single-writer kernel move (`move_item`), so two pickups of one slot in one tick find it
//! empty the second time.
//!
//! The world is new on every start (realms and dungeons are carved again), so a saved bag
//! cannot go back where it lay. It waits, with the time it had left, until its owner is next
//! online, and is then put down where they appear, with at least `RESTORED_MIN_SECS` to
//! open it. While it waits it is still a bag of the world: its coins count in the ledger audit,
//! its gear keeps its instance ids, and it is saved again with its owner.
//!
//! A permadeath's `PUBLIC` bags belong to no account and are not saved: a restart ends them
//! as their five minutes would.

use super::*;

/// A restored bag gets at least this long, from the moment its owner is back, to be opened.
pub const RESTORED_MIN_SECS: u32 = 60;

/// One saved bag: the seconds it had left, and each slot's item and instance id (0: none).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SavedBag {
    pub secs: u32,
    pub items: [Gear; BAG_SLOTS],
    pub ids: [u64; BAG_SLOTS],
}

impl SavedBag {
    /// The save field's text for one bag: `secs:item/id,item/id,...`, hex, eight slots.
    pub fn text(&self) -> String {
        let slots: Vec<String> = self.items.iter().zip(&self.ids).map(|(g, id)| format!("{g:x}/{id:x}")).collect();
        format!("{}:{}", self.secs, slots.join(","))
    }

    /// Read one bag back; `None` for text that is not one (it is dropped, never guessed at).
    pub fn parse(t: &str) -> Option<SavedBag> {
        let (secs, slots) = t.split_once(':')?;
        let mut b = SavedBag { secs: secs.trim().parse().ok()?, ..Default::default() };
        for (k, s) in slots.split(',').enumerate().take(BAG_SLOTS) {
            let (g, id) = s.split_once('/')?;
            b.items[k] = u64::from_str_radix(g.trim(), 16).ok()?;
            b.ids[k] = u64::from_str_radix(id.trim(), 16).ok()?;
        }
        Some(b)
    }
}

/// The `bags=` field: bags separated by `;`.
pub fn bags_text(bags: &[SavedBag]) -> String {
    bags.iter().map(SavedBag::text).collect::<Vec<_>>().join(";")
}

pub fn parse_bags(v: &str) -> Vec<SavedBag> {
    v.split(';').filter(|t| !t.trim().is_empty()).filter_map(SavedBag::parse).take(BAGS_PER_OWNER).collect()
}

impl World {
    /// `id`'s own bags as they are to be saved: what each holds, its ids, and its time left.
    /// Empty bags are left out.
    pub fn saved_bags(&self, id: u32) -> Vec<SavedBag> {
        let tick = self.tick;
        self.bags
            .iter()
            .filter(|b| b.owner == id && b.items.iter().any(|&g| g != 0))
            .map(|b| {
                let secs = if b.waiting > 0 { b.waiting } else { b.expires.saturating_sub(tick).div_ceil(TICK_HZ).max(1) };
                let ids = std::array::from_fn(|k| if b.tags[k].seen == b.items[k] { b.tags[k].id } else { 0 });
                SavedBag { secs, items: b.items, ids }
            })
            .collect()
    }

    /// Take `id`'s own bags out of this world: it is going to another (`evict`), or a save is
    /// about to replace them (`restore_bags`). Coins leave through the ledger as a restore's
    /// do, eggs through the egg books; gear ids end here and the save carries them on.
    pub(super) fn take_bags(&mut self, id: u32) {
        let mut i = 0;
        while i < self.bags.len() {
            if self.bags[i].owner != id {
                i += 1;
                continue;
            }
            let b = self.bags.swap_remove(i);
            let coins: i64 = b.items.iter().filter_map(|&g| item::coins_of(g)).sum();
            self.burn_gold(econ::B_RESTORED, coins);
            let eggs = pet_econ::eggs_in(b.items.iter());
            self.pets_evicted(id, &eggs, &[0; crate::pet::RARITIES]);
        }
        if let Some(c) = self.chars.get_mut(id as usize) {
            c.inv_rev += 1;
        }
    }

    /// Put a saved character's bags back (after `restore_instances`, so an id the character
    /// already holds is seen). Whatever bags this seat had are replaced. Items that no longer
    /// exist are dropped; coins are minted through the ledger as a restored purse is; an id
    /// that is already on something, or that the disk holds twice, sends that copy to the
    /// owner's quarantine as `restore_instances` does.
    pub fn restore_bags(&mut self, id: u32, saved: &[SavedBag]) {
        if id as usize >= self.chars.len() || id >= PUBLIC {
            return;
        }
        self.take_bags(id);
        let online = self.chars[id as usize].online;
        let tick = self.tick;
        let mut seen_here: Vec<u64> = Vec::new();
        for s in saved.iter().take(BAGS_PER_OWNER) {
            let mut bag = Bag { pos: self.spawn_point(id), items: [0; BAG_SLOTS], owner: id, expires: u32::MAX, tags: Default::default(), waiting: s.secs.max(1) };
            for k in 0..BAG_SLOTS {
                let g = s.items[k];
                if g == 0 || item::item(g).is_none() {
                    continue;
                }
                let g = match item::coins_of(g) {
                    Some(n) if n > item::COIN_MAX => item::coins(item::COIN_MAX),
                    Some(n) if n <= 0 => continue,
                    _ => g,
                };
                let mut tag = copies::Tag { seen: g, id: 0 };
                if copies::bears_instance(g) {
                    let saved = s.ids[k];
                    if saved != 0 && copies::instance_def(saved) == item::def_id(g) {
                        if seen_here.contains(&saved) || self.inst.suspect.binary_search(&saved).is_ok() || self.holds_instance(saved) {
                            self.inst.events.push(copies::ItemEvent::new(tick, saved, copies::What::Quarantined, copies::Place::Bag(id), copies::Cause::Load));
                            self.size_instances();
                            self.inst.quarantine[id as usize].push((g, saved));
                            continue;
                        }
                        tag.id = saved;
                        self.inst.past_saved([saved]);
                    } else {
                        // An old or broken id: the next tick's settle gives it a new one.
                        tag = copies::Tag::default();
                    }
                    if tag.id != 0 {
                        seen_here.push(tag.id);
                    }
                }
                bag.items[k] = g;
                bag.tags[k] = tag;
            }
            if bag.items.iter().all(|&g| g == 0) {
                continue;
            }
            let coins: i64 = bag.items.iter().filter_map(|&g| item::coins_of(g)).sum();
            self.ledger.gold_minted += coins;
            self.econ.flow[econ::F_RESTORED] += coins;
            let eggs = pet_econ::eggs_in(bag.items.iter());
            self.pets_restored(id, &eggs, &[0; crate::pet::RARITIES]);
            self.bags.push(bag);
        }
        if online {
            self.place_waiting_bags(id);
        }
        self.chars[id as usize].inv_rev += 1;
    }

    /// `id` is back: its restored bags are put down where it stands, side by side, each with
    /// the time it had left (at least `RESTORED_MIN_SECS`).
    pub(super) fn place_waiting_bags(&mut self, id: u32) {
        let pos = self.chars[id as usize].pos;
        let tick = self.tick;
        let mut n: Fx = 0;
        for b in self.bags.iter_mut().filter(|b| b.owner == id && b.waiting > 0) {
            // Within reach of where they stand (`bag_under` looks two tiles out), a third of a
            // tile apart so the client can tell them apart.
            b.pos = V2::new(pos.x + (n % 3 - 1) * (ONE / 3), pos.y + (n / 3 % 3 - 1) * (ONE / 3));
            b.expires = tick + secs(b.waiting.max(RESTORED_MIN_SECS));
            b.waiting = 0;
            n += 1;
        }
        if n > 0 {
            self.chars[id as usize].inv_rev += 1;
            if self.chars[id as usize].kind == Kind::Visitor {
                self.bags_returned.push((id, n.min(255) as u8));
            }
        }
    }
}
