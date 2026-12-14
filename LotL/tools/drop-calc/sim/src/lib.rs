//! Drop rate calculator: the game's own loot rolls, run kill after kill.
//!
//! Built to WebAssembly by `../build.py` and embedded in `drop-calc.html`. The content pack
//! (`LotL/content/*.json`) is compiled in, so a rebuild picks up new enemies, dungeons and
//! loot rows.
//!
//! What is the game's code here, called as is: `item::drop_for`, `potion_drop`,
//! `drop_untiered`, `drop_final_boss`, `forge_rarity`, `def_gear`, `bag_color`,
//! `config::boss_materials` and `DROPS`, `pet::egg_chance` and `found_rarity`,
//! `world::loot_category`, `Tune` (knobs, boosts, `mode_pct`) and `Content::parse`.
//!
//! What is mirrored, because it is a private method of `World`: the control flow of
//! `World::roll_loot` (one looter's roll of a kill) and the egg roll of
//! `World::pets_on_kill`, line for line with the same hashes, in `one_kill` below. **When
//! `roll_loot` changes, change `one_kill` the same way.** `tests::mirror_matches_constants`
//! only pins the constants; the control flow is checked by reading.

use lw_kernel::config::{boss_materials, DROPS, ESSENCE, HERB, ORE};
use lw_kernel::world::journeys::{EVENT_BOSSES, SEASON_BOSSES};
use lw_kernel::world::loot_category;
use lw_shared::class;
use lw_shared::content::{Content, Files};
use lw_shared::item::{self, Gear};
use lw_shared::pet;
use lw_shared::rng::{below, mix};
use lw_shared::tune::{self as tn, Tune};
use std::collections::HashMap;
use std::fmt::Write as _;

/// Where a monster dies, and what that makes its kill (`world::KillLoot`).
#[derive(Clone, Debug)]
pub struct Place {
    pub label: String,
    pub group: String,
    pub kind: u16,
    /// The monster's tier: its realm ring, or its dungeon's tier.
    pub tier: u8,
    /// What its gear goes by: the tier, or the dungeon's danger when that is higher.
    pub danger: u8,
    pub boss: bool,
    /// Inside a dungeon: which one (its own loot table, the Dungeon loot knob).
    pub dungeon: Option<u8>,
    /// Out in the realm, which rings it may stand in (the page lets the ring be picked).
    pub realm: bool,
    pub final_boss: bool,
    /// 1 a world event's boss, 2 a holiday season's.
    pub event: u8,
}

pub struct Sim {
    pub content: Content,
    pub places: Vec<Place>,
    pub tune: Tune,
}

/// One looter's settings.
#[derive(Clone, Copy, Debug)]
pub struct Looter {
    pub class: u8,
    /// `Character::loot_pct`: 100 + Fortunate (capped) + the Elixir of Fortune's 15.
    pub lucky: u32,
    pub soft: bool,
    /// The active pet's Forager, percent.
    pub forager: u32,
}

/// What a kill left that is not an item.
#[derive(Default, Clone, Copy)]
pub struct Extra {
    pub mats: [u32; 3],
    /// A dungeon portal opened where it fell (`dd.dropped_by`), which dungeon.
    pub portal: Option<u8>,
}

impl Sim {
    pub fn new() -> Sim {
        let files = Files {
            items: include_str!("../../../../content/items.json").to_string(),
            shots: include_str!("../../../../content/shots.json").to_string(),
            enemies: include_str!("../../../../content/enemies.json").to_string(),
            skins: include_str!("../../../../content/skins.json").to_string(),
            world: include_str!("../../../../content/world.json").to_string(),
        };
        let content = Content::parse(&files).unwrap_or_else(|e| panic!("content pack: {e}"));
        let places = places(&content);
        Sim { content, places, tune: Tune::default() }
    }

    /// One kill of `p` (at realm ring `ring` where it stands in the realm), rolled by one
    /// looter: the items it gives them after the mode's multipliers, and the rest.
    ///
    /// Mirrors `World::roll_loot` (salt 0, the killer) and the egg of `World::pets_on_kill`.
    pub fn one_kill(&self, p: &Place, ring: u8, who: Looter, g: u64, r: u64, out: &mut Vec<Gear>) -> Extra {
        let tune = self.tune;
        let tier = if p.realm { ring.clamp(1, 10) } else { p.tier };
        let danger = if p.realm { tier } else { p.danger };
        let in_dungeon = p.dungeon.is_some();
        let lucky = who.lucky;
        let mut extra = Extra::default();

        // Materials.
        let (herb, ore, essence) = DROPS[tier as usize - 1];
        let mats_pct = tune.get(tn::MATS) as i64 * tune.boost(tn::B_MATS) as i64 / 100;
        let boss_mats_pct = tune.mode_pct(who.soft, tn::M_BOSS_MATS) as i64;
        let (herb, ore, essence) = (tn::pct(herb as i64, mats_pct as i32) as u32, tn::pct(ore as i64, mats_pct as i32) as u32, tn::pct(essence as i64, mats_pct as i32) as u32);
        let mut mats = [0u32; 3];
        for (item, pct, rr) in [(HERB, herb, r), (ORE, ore, mix(r)), (ESSENCE, essence, mix(mix(r)))] {
            if below(rr, 100) < pct {
                mats[item] += 1;
            }
        }
        if p.boss || p.final_boss {
            let extra_m = boss_materials(tier, p.event, p.final_boss, mix(r ^ 0xB055));
            for m in 0..3 {
                mats[m] += (tn::pct(extra_m[m] as i64, mats_pct as i32) * boss_mats_pct / 100).clamp(0, item::STACK_MAX as i64 * 4) as u32;
            }
        }
        extra.mats = mats;

        let ring_i = (tier as usize).clamp(1, 10) - 1;
        let boost = if in_dungeon { tune.get(tn::DUNGEON_LOOT).max(1) as u32 } else { 100 };
        let luck = tune.boost(tn::B_LOOT) as u32;
        let mut drops: [Gear; 6] = [0; 6];
        if tune.on(tn::POUCH) && below(mix(g ^ 0x9017), (item::GOLD_POUCH_ODDS as u64 * 100 / tune.get(tn::POUCH) as u64).clamp(1, u32::MAX as u64) as u32) == 0 {
            drops[4] = item::GOLD_POUCH as Gear;
        }
        let elixir_odds = item::ELIXIR_ODDS / if p.boss { 10 } else { 1 } * 100 / boost;
        if tune.on(tn::ELIXIRS) && tier >= item::ELIXIR_TIER && below(mix(g ^ 0xE11C), (elixir_odds as u64 * 100 / tune.get(tn::ELIXIRS) as u64).clamp(1, u32::MAX as u64) as u32) == 0 {
            drops[5] = item::elixir(below(mix(g ^ 0xE11D), class::STAT_COUNT as u32) as usize);
        }
        if p.boss && tier >= item::BANK_EXPANSION_TIER && below(mix(g ^ 0xBA4C), item::BANK_EXPANSION_ODDS) == 0 {
            drops[3] = item::BANK_EXPANSION as Gear;
        }
        if p.final_boss {
            let [a, b, c] = item::drop_final_boss(Some(who.class), mix(g));
            (drops[0], drops[1], drops[2]) = (a, b, c);
            if below(mix(g ^ 0x07A0), item::UT_FINAL_ODDS) == 0 {
                drops[4] = item::drop_untiered(Some(who.class), mix(g ^ 0x07A4));
            }
        } else if p.boss {
            drops[0] = item::drop_for(danger, true, Some(who.class), self.loot_theme(p), mix(g));
            if below(mix(g ^ 2), 100) < (50 * lucky / 100).min(100) {
                drops[1] = item::drop_for(danger, true, Some(who.class), self.loot_theme(p), mix(g ^ 3));
            }
            drops[2] = item::potion_drop(tier, mix(g ^ 4));
            if below(mix(g ^ 0xF07E), if p.event > 0 { item::FORTUNE_EVENT_ODDS } else { item::FORTUNE_BOSS_ODDS }) == 0 {
                drops[2] = item::FORTUNE_ELIXIR as Gear;
            }
            if p.event > 0 {
                if drops[1] == 0 {
                    drops[1] = item::drop_for(danger, true, Some(who.class), self.loot_theme(p), mix(g ^ 3));
                }
                if p.event == 2 {
                    drops[0] = item::forge_rarity(drops[0], mix(g ^ 7));
                    drops[1] = item::forge_rarity(drops[1], mix(g ^ 8));
                }
                if below(mix(g ^ 0x07A0), item::UT_EVENT_ODDS / p.event as u32) == 0 {
                    drops[4] = item::drop_untiered(Some(who.class), mix(g ^ 0x07A4));
                }
                let egg = below(mix(g ^ 9), 100);
                if egg < if p.event == 2 { 60 } else { 35 } {
                    let rarity = match below(mix(g ^ 10), 100) {
                        0..=4 => 3,
                        5..=29 => 2,
                        _ => 1,
                    };
                    drops[5] = item::egg_item(rarity);
                }
            }
        } else {
            if below(g, 1000) < (item::GEAR_DROP_PCT[ring_i] * 10 * boost / 100 * lucky / 100) * tune.get(tn::GEAR) as u32 / 100 * luck / 100 {
                drops[0] = item::drop_for(danger, false, Some(who.class), self.loot_theme(p), mix(g));
            }
            if below(mix(g ^ 5), 1000) < (item::POTION_DROP_PCT[ring_i] * 10 * boost / 100 * lucky / 100) * tune.get(tn::POTIONS) as u32 / 100 * luck / 100 {
                drops[2] = item::potion_drop(tier, mix(g ^ 6));
            }
        }
        let mut own: Vec<Gear> = Vec::new();
        if let Some(d) = p.dungeon {
            let table = &self.content.dungeon(d).loot;
            for (n, l) in table.iter().enumerate().filter(|(_, l)| l.from == p.kind) {
                if below(mix(g ^ 0x7AB1E ^ (n as u64 + 1) << 20), 1000) < l.per_1000 as u32 * lucky / 100 * luck / 100 {
                    own.push(item::def_gear(l.def));
                }
            }
        }
        let event = p.event > 0;
        for (n, id) in drops.into_iter().chain(own).enumerate().filter(|&(_, id)| id != 0) {
            let pct = match loot_category(id, event) {
                Some(cat) => tune.mode_pct(who.soft, cat),
                None => 100,
            };
            let copies = pct / 100 + (below(mix(g ^ 0x50F7C0DE ^ (n as u64) << 8), 100) < pct % 100) as u32;
            out.extend(std::iter::repeat(id).take(copies.min(4) as usize));
        }

        // The killer's pet finds an egg now and then (`World::pets_on_kill`; its own roll).
        let pr = mix(r ^ 0x9E7_E66);
        if below(pr, 10_000) < pet::egg_chance(tier, p.boss) * (100 + who.forager) / 100 {
            out.push(item::egg_item(pet::found_rarity(tier, p.boss, mix(pr))));
        }

        // Out in the realm some monsters leave a portal to their dungeon (once a kill).
        if p.dungeon.is_none() {
            for (d, dd) in self.content.dungeons.iter().enumerate() {
                if dd.dropped_by.contains(&p.kind) && below(mix(g ^ 0xD00D ^ (d as u64 + 1) << 24), 1000) < tune.pct(tn::PORTALS, dd.drop_per_1000 as i64) as u32 {
                    extra.portal = Some(d as u8);
                }
            }
        }
        extra
    }

    fn loot_theme(&self, p: &Place) -> u8 {
        self.content.monster(p.kind).loot
    }
}

impl Default for Sim {
    fn default() -> Self {
        Sim::new()
    }
}

/// Every place a monster can die, from the content pack: the realm's enemies (by ring, picked
/// on the page), each dungeon's cast, the world event bosses.
pub fn places(c: &Content) -> Vec<Place> {
    let mut out = Vec::new();
    let name = |k: u16| c.monster(k).name.clone();
    // Dungeons, in pack order.
    for (d, dd) in c.dungeons.iter().enumerate() {
        let mut kinds: Vec<u16> = Vec::new();
        for &k in std::iter::once(&dd.minion).chain(&dd.minions).chain(&dd.elites).chain(dd.loot.iter().map(|l| &l.from)).chain(std::iter::once(&dd.boss)) {
            if !kinds.contains(&k) {
                kinds.push(k);
            }
        }
        // The boss last, whatever the order above found it in.
        kinds.retain(|&k| k != dd.boss);
        kinds.push(dd.boss);
        let final_stage = dd.legendary && dd.next.is_none();
        for k in kinds {
            let def = c.monster(k);
            let role = if k == dd.boss { if final_stage { "final boss" } else { "boss" } } else if def.boss { "miniboss" } else { "" };
            let label = if role.is_empty() { name(k) } else { format!("{} ({role})", name(k)) };
            out.push(Place {
                label,
                group: format!("Dungeon: {} (T{} danger {})", dd.name, dd.tier, dd.danger.max(dd.tier)),
                kind: k,
                tier: dd.tier.clamp(1, 10),
                danger: dd.danger.max(dd.tier),
                boss: def.boss,
                dungeon: Some(d as u8),
                realm: false,
                final_boss: final_stage && k == dd.boss,
                event: 0,
            });
        }
    }
    // The realm: every enemy that can stand in it. The ring is picked on the page.
    let mut realm: Vec<u16> = Vec::new();
    for &k in c.tiers.iter().flatten().chain(&c.lairs).chain(c.regions.iter().flat_map(|r| r.enemies.iter().chain(&r.boss))).chain(c.pois.iter().flat_map(|p| &p.kinds)) {
        if !realm.contains(&k) {
            realm.push(k);
        }
    }
    for k in realm {
        let def = c.monster(k);
        let first_ring = c.tiers.iter().position(|t| t.contains(&k)).map_or(1, |r| r as u8 + 1);
        out.push(Place {
            label: if def.boss { format!("{} (boss)", name(k)) } else { name(k) },
            group: if def.boss { "Realm bosses (pick the ring)".into() } else { "Realm enemies (pick the ring)".into() },
            kind: k,
            tier: first_ring,
            danger: first_ring,
            boss: def.boss,
            dungeon: None,
            realm: true,
            final_boss: false,
            event: 0,
        });
    }
    // World event bosses: tier 6 in the realm (`World::event_tick`).
    for (ids, event) in [(&EVENT_BOSSES[..], 1u8), (&SEASON_BOSSES[..], 2u8)] {
        for id in ids.iter().filter(|id| !id.is_empty()) {
            if let Some(k) = c.monsters.iter().position(|m| m.id == *id) {
                out.push(Place {
                    label: name(k as u16),
                    group: if event == 1 { "World event bosses".into() } else { "Holiday event bosses".into() },
                    kind: k as u16,
                    tier: EVENT_TIER,
                    danger: EVENT_TIER,
                    boss: true,
                    dungeon: None,
                    realm: false,
                    final_boss: false,
                    event,
                });
            }
        }
    }
    out
}

/// The tier a world event's boss comes down at (`World::start_event`).
pub const EVENT_TIER: u8 = 6;

/// One entry of the results grid: a design (gear grouped by name and tier) or a thing.
#[derive(Default, Clone)]
pub struct Entry {
    pub name: String,
    pub what: &'static str,
    pub tier: String,
    pub bag: u8,
    pub fits: bool,
    pub count: u64,
    pub rarity: [u64; 5],
    pub first: u64,
}

/// What `kills` kills gave one looter.
#[derive(Default)]
pub struct Tally {
    pub kills: u64,
    pub entries: Vec<Entry>,
    index: HashMap<String, usize>,
    pub mats: [u64; 3],
    pub kills_with_gear: u64,
    pub portals: Vec<u64>,
}

pub fn category_name(g: Gear, event: bool) -> &'static str {
    match loot_category(g, event) {
        Some(tn::M_GEAR) => "Ordinary gear",
        Some(tn::M_RARE) => "Rare gear (T7+)",
        Some(tn::M_UT) => "Untiered",
        Some(tn::M_SET) => "Set piece",
        Some(tn::M_ELIXIR) => "Stat elixir",
        Some(tn::M_PLAN) => "Forge plan",
        Some(tn::M_EVENT) => "Event gear",
        Some(tn::M_GOLD) => "Currency",
        _ => match item::item(g).map(|it| it.slot) {
            Some(item::POTION) => "Potion",
            Some(item::ELIXIR) => "Elixir of Fortune",
            Some(item::KEY) => "Key",
            _ if g == item::BANK_EXPANSION as Gear => "Token",
            _ => "Egg",
        },
    }
}

impl Sim {
    /// Run `kills` kills of place `place` for one looter.
    pub fn run(&self, place: usize, ring: u8, who: Looter, kills: u64, seed: u64) -> Tally {
        let p = &self.places[place.min(self.places.len() - 1)];
        let mut t = Tally { portals: vec![0; self.content.dungeons.len()], ..Tally::default() };
        let mut out = Vec::new();
        for n in 0..kills {
            out.clear();
            let base = mix(seed ^ mix(n.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            let ex = self.one_kill(p, ring, who, mix(base ^ 0x6EA2), mix(base ^ 0x1007), &mut out);
            for m in 0..3 {
                t.mats[m] += ex.mats[m] as u64;
            }
            if let Some(d) = ex.portal {
                t.portals[d as usize] += 1;
            }
            let mut gear = false;
            for &g in &out {
                let Some(it) = item::item(g) else { continue };
                let is_gear = it.slot <= item::RING;
                gear |= is_gear;
                let name = item::item(item::plain_gear(g)).map_or_else(|| it.name(), |pl| if is_gear { pl.name() } else { it.name() });
                let tier = if is_gear { it.tier_label() } else { String::new() };
                let key = format!("{name}|{tier}|{}", it.slot);
                let i = *t.index.entry(key).or_insert_with(|| {
                    t.entries.push(Entry {
                        name: name.clone(),
                        what: category_name(g, p.event > 0),
                        tier: tier.clone(),
                        bag: item::bag_color_of(&item::Item { mods: item::Mods::default(), ..it }),
                        fits: is_gear && it.fits(who.class, it.slot),
                        first: n + 1,
                        ..Entry::default()
                    });
                    t.entries.len() - 1
                });
                let e = &mut t.entries[i];
                e.count += 1;
                if is_gear {
                    e.rarity[(it.mods.rarity as usize).min(4)] += 1;
                }
            }
            t.kills_with_gear += gear as u64;
        }
        t.kills = kills;
        t
    }
}

// ---- JSON out ------------------------------------------------------------------------------

fn esc(s: &str) -> String {
    let mut o = String::with_capacity(s.len() + 2);
    o.push('"');
    for ch in s.chars() {
        match ch {
            '"' => o.push_str("\\\""),
            '\\' => o.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(o, "\\u{:04x}", c as u32);
            }
            c => o.push(c),
        }
    }
    o.push('"');
    o
}

impl Sim {
    /// What the page needs to draw its pickers: places, classes, knobs, the loot constants.
    pub fn catalogue_json(&self) -> String {
        let mut s = String::from("{\"places\":[");
        for (i, p) in self.places.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let table: Vec<String> = p.dungeon.map_or(Vec::new(), |d| {
                self.content.dungeon(d).loot.iter().filter(|l| l.from == p.kind).map(|l| format!("{{\"name\":{},\"per_1000\":{}}}", esc(&item::item(item::def_gear(l.def)).map_or("?".into(), |it| it.name())), l.per_1000)).collect()
            });
            let _ = write!(
                s,
                "{{\"label\":{},\"group\":{},\"id\":{},\"tier\":{},\"danger\":{},\"boss\":{},\"realm\":{},\"dungeon\":{},\"final\":{},\"event\":{},\"theme\":{},\"table\":[{}]}}",
                esc(&p.label),
                esc(&p.group),
                esc(&self.content.monster(p.kind).id),
                p.tier,
                p.danger,
                p.boss,
                p.realm,
                p.dungeon.map_or(-1, |d| d as i32),
                p.final_boss,
                p.event,
                esc(item::LOOT_THEMES[(self.content.monster(p.kind).loot as usize).min(item::LOOT_THEMES.len() - 1)]),
                table.join(",")
            );
        }
        s.push_str("],\"classes\":[");
        for (i, &c) in class::PLAYABLE.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "{{\"id\":{c},\"name\":{}}}", esc(class::class(c).name));
        }
        s.push_str("],\"dungeons\":[");
        for (i, d) in self.content.dungeons.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&esc(&d.name));
        }
        s.push_str("],\"knobs\":[");
        let mut first = true;
        for (i, k) in tn::KNOBS.iter().enumerate() {
            if !matches!(k.tab, tn::T_LOOT | tn::T_PERMADEATH | tn::T_SOFTCORE) || matches!(k.key, "bag_secs" | "loot_share" | "xp_share") {
                continue;
            }
            if !first {
                s.push(',');
            }
            first = false;
            let tab = match k.tab {
                tn::T_LOOT => "Loot",
                tn::T_PERMADEATH => "Permadeath",
                _ => "Softcore",
            };
            let _ = write!(s, "{{\"i\":{i},\"key\":{},\"tab\":\"{tab}\",\"label\":{},\"def\":{},\"min\":{},\"max\":{},\"step\":{}}}", esc(k.key), esc(k.label), k.def, k.min, k.max, k.step);
        }
        let _ = write!(
            s,
            "],\"fortunate\":[3,5,8,{}],\"fortune_pct\":{},\"loot_cap\":{},\"share_pct\":{},\"bags\":[{}]}}",
            item::LOOT_ENCHANT_MAX,
            item::LOOT_BOOST_PCT,
            item::capped(item::Effect::Loot, 1000),
            tn::KNOBS[tn::LOOT_SHARE].def,
            item::BAG_NAMES.iter().map(|b| esc(b)).collect::<Vec<_>>().join(",")
        );
        s
    }
}

impl Tally {
    pub fn json(&self, sim: &Sim) -> String {
        let mut s = String::new();
        let _ = write!(s, "{{\"kills\":{},\"kills_with_gear\":{},\"mats\":[{},{},{}],\"portals\":[", self.kills, self.kills_with_gear, self.mats[0], self.mats[1], self.mats[2]);
        let mut first = true;
        for (d, &n) in self.portals.iter().enumerate().filter(|(_, &n)| n > 0) {
            if !first {
                s.push(',');
            }
            first = false;
            let _ = write!(s, "{{\"name\":{},\"count\":{n}}}", esc(&sim.content.dungeons[d].name));
        }
        s.push_str("],\"items\":[");
        for (i, e) in self.entries.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(
                s,
                "{{\"name\":{},\"what\":{},\"tier\":{},\"bag\":{},\"fits\":{},\"count\":{},\"rarity\":[{}],\"first\":{}}}",
                esc(&e.name),
                esc(e.what),
                esc(&e.tier),
                e.bag,
                e.fits,
                e.count,
                e.rarity.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(","),
                e.first
            );
        }
        s.push_str("]}");
        s
    }
}

// ---- WebAssembly surface -------------------------------------------------------------------
//
// No bindings crate: the page calls these plain exports and reads strings out of memory.

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::cell::RefCell;

    thread_local! {
        static SIM: RefCell<Option<Sim>> = const { RefCell::new(None) };
        static OUT: RefCell<String> = const { RefCell::new(String::new()) };
    }

    fn with<T>(f: impl FnOnce(&mut Sim) -> T) -> T {
        SIM.with(|s| {
            let mut s = s.borrow_mut();
            f(s.get_or_insert_with(Sim::new))
        })
    }

    fn put(text: String) -> *const u8 {
        OUT.with(|o| {
            *o.borrow_mut() = text;
            o.borrow().as_ptr()
        })
    }

    #[no_mangle]
    pub extern "C" fn out_len() -> u32 {
        OUT.with(|o| o.borrow().len() as u32)
    }

    #[no_mangle]
    pub extern "C" fn catalogue() -> *const u8 {
        put(with(|s| s.catalogue_json()))
    }

    /// Set knob `i` (a `tune::KNOBS` index) to `v`.
    #[no_mangle]
    pub extern "C" fn set_knob(i: u32, v: i32) {
        with(|s| {
            s.tune.set(i as usize, v);
        });
    }

    /// The server-wide loot boost (dev client), percent; 100 is none.
    #[no_mangle]
    pub extern "C" fn set_loot_boost(pct: i32) {
        with(|s| s.tune.boost[tn::B_LOOT] = (pct.clamp(0, tn::BOOST_MAX), if pct == 100 { 0 } else { u64::MAX }));
    }

    #[no_mangle]
    pub extern "C" fn set_mats_boost(pct: i32) {
        with(|s| s.tune.boost[tn::B_MATS] = (pct.clamp(0, tn::BOOST_MAX), if pct == 100 { 0 } else { u64::MAX }));
    }

    /// `fortunate`: the Fortunate total over worn pieces (capped here as the game caps it).
    #[no_mangle]
    pub extern "C" fn run(place: u32, ring: u32, class_id: u32, fortunate: i32, fortune_elixir: u32, soft: u32, forager: u32, kills: u32, seed: u32) -> *const u8 {
        put(with(|s| {
            let lucky = 100 + item::capped(item::Effect::Loot, fortunate.max(0)).max(0) as u32 + if fortune_elixir != 0 { item::LOOT_BOOST_PCT } else { 0 };
            let who = Looter { class: class_id as u8, lucky, soft: soft != 0, forager };
            s.run(place as usize, ring as u8, who, kills as u64, mix(seed as u64 ^ 0xD20C_A1C)).json(s)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constants `one_kill` relies on still mean what they did when it was written.
    #[test]
    fn mirror_matches_constants() {
        assert_eq!(item::GEAR_DROP_PCT.len(), 10);
        assert_eq!(tn::KNOBS[tn::DUNGEON_LOOT].key, "dungeon_loot");
        assert_eq!(tn::KNOBS[tn::GEAR].key, "gear");
        assert_eq!(tn::KNOBS[tn::PORTALS].key, "portals");
    }

    /// Every place rolls, and a boss always leaves gear.
    #[test]
    fn every_place_rolls() {
        let sim = Sim::new();
        assert!(!sim.places.is_empty());
        let who = Looter { class: class::PLAYABLE[0], lucky: 100, soft: false, forager: 0 };
        for (i, p) in sim.places.iter().enumerate() {
            let t = sim.run(i, 5, who, 200, 7);
            if p.boss {
                assert_eq!(t.kills_with_gear, 200, "{}", p.label);
            }
        }
    }

    /// Softcore keeps a quarter of rare gear: a danger 12 boss, T7+ pieces.
    #[test]
    fn softcore_quarters_rare_gear() {
        let sim = Sim::new();
        let Some(i) = sim.places.iter().position(|p| p.boss && p.danger >= 11 && !p.final_boss) else { return };
        let count = |soft| {
            let who = Looter { class: class::PLAYABLE[0], lucky: 100, soft, forager: 0 };
            sim.run(i, 1, who, 20_000, 3).entries.iter().filter(|e| e.what == "Rare gear (T7+)").map(|e| e.count).sum::<u64>() as f64
        };
        let (hard, soft) = (count(false), count(true));
        let ratio = soft / hard;
        assert!((0.2..0.3).contains(&ratio), "softcore/permadeath rare gear {ratio}");
    }
    /// What one kind of thing a list of drops holds: gear, potions, eggs, stat elixirs; and the
    /// gear's tiers and rarities summed.
    #[derive(Default, Debug)]
    struct Counts {
        gear: f64,
        potions: f64,
        eggs: f64,
        elixirs: f64,
        tier_sum: f64,
        common: f64,
    }

    fn count_into(c: &mut Counts, g: Gear) {
        let Some(it) = item::item(g) else { return };
        match it.slot {
            s if s <= item::RING => {
                c.gear += 1.0;
                c.tier_sum += it.tier as f64;
                c.common += (it.mods.rarity == 0) as u8 as f64;
            }
            item::POTION => c.potions += 1.0,
            item::ELIXIR => c.elixirs += 1.0,
            item::TOKEN if it.kind >= 2 => c.eggs += 1.0,
            _ => {}
        }
    }

    /// The mirror against the game itself: the same monster killed in a real `World` and in
    /// the calculator gives the same rates, within what chance allows.
    #[test]
    fn matches_the_real_world() {
        use lw_kernel::config::WorldConfig;
        use lw_kernel::world::{Kind, World};
        let content = std::sync::Arc::new(Content::shipped());
        let sim = Sim::new();
        for (kind, kills, lucky) in [(0u16, 4000u32, false), (10u16, 1500u32, true)] {
            let mut w = World::new(WorldConfig::for_seats(11, 16), content.clone());
            let id = w.add_character(Kind::Visitor, 21, class::KNIGHT);
            w.set_online(id, true);
            if lucky {
                w.chars[id as usize].luck = u32::MAX / 2;
            }
            let out = lw_kernel::fx::V2::new(w.terrain.realm().x - lw_kernel::fx::tiles(8), w.terrain.realm().y);
            w.chars[id as usize].pos = out;
            let mut real = Counts::default();
            for _ in 0..kills {
                let m = w.spawn_monster(kind, 6, lw_kernel::fx::V2::new(out.x + lw_kernel::fx::tiles(1), out.y));
                w.monsters[m as usize].stun_until = u32::MAX;
                w.strike(m, id, 1_000_000);
                w.step();
                for b in &w.bags {
                    for &g in b.items.iter().filter(|&&g| g != 0) {
                        count_into(&mut real, g);
                    }
                }
                w.bags.clear();
                w.chars[id as usize].hp = w.chars[id as usize].max_hp();
            }
            let place = sim.places.iter().position(|p| p.realm && p.kind == kind).expect("in the realm");
            let who = Looter { class: class::KNIGHT, lucky: if lucky { 100 + item::LOOT_BOOST_PCT } else { 100 }, soft: false, forager: 0 };
            let mut ours = Counts::default();
            let p = &sim.places[place];
            let mut out_items = Vec::new();
            for n in 0..kills as u64 * 10 {
                out_items.clear();
                let base = mix(n ^ 0xABCD);
                sim.one_kill(p, 6, who, mix(base ^ 1), mix(base ^ 2), &mut out_items);
                for &g in &out_items {
                    count_into(&mut ours, g);
                }
            }
            let k = kills as f64;
            let per = |x: f64, n: f64| x / n;
            println!("kind {kind}: real {real:?} over {k} kills; ours {ours:?} over {} kills", k * 10.0);
            // Rates per kill, within four standard errors of the real world's count.
            for (name, a, b) in [("gear", real.gear, ours.gear), ("potions", real.potions, ours.potions), ("eggs", real.eggs, ours.eggs)] {
                let (ra, rb) = (per(a, k), per(b, k * 10.0));
                let se = (rb.max(1.0 / k) / k).sqrt();
                assert!((ra - rb).abs() <= 4.0 * se + 0.002, "{name}: real {ra:.4} a kill, calculator {rb:.4}");
            }
            let (ta, tb) = (real.tier_sum / real.gear.max(1.0), ours.tier_sum / ours.gear.max(1.0));
            assert!((ta - tb).abs() < 0.25, "mean gear tier: real {ta:.2}, calculator {tb:.2}");
            let (ca, cb) = (real.common / real.gear.max(1.0), ours.common / ours.gear.max(1.0));
            assert!((ca - cb).abs() < 0.08, "share of Common gear: real {ca:.2}, calculator {cb:.2}");
        }
    }
}

