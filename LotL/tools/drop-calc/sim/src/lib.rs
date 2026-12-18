//! Drop rate calculator: the game's own loot rolls, run kill after kill.
//!
//! Built to WebAssembly by `../build.py` and embedded in `drop-calc.html`. The content pack
//! (`LotL/content/*.json`) is compiled in, so a rebuild picks up new enemies, dungeons and
//! loot rows.
//!
//! What is the game's code here, called as is: `item::drop_for`, `potion_drop`, the `loot`
//! module (ring table, chances, mode copies, pools), `world::dungeon_row_item`,
//! `drop_untiered`, `drop_final_boss`, `forge_rarity`, `def_gear`, `bag_color`,
//! `config::boss_materials` and `DROPS`, `pet::egg_chance` and `found_rarity`,
//! `world::loot_category`, `Tune` (knobs, boosts, `mode_pct`) and `Content::parse`.
//!
//! What is mirrored, because it is a private method of `World`: the control flow of
//! `World::roll_loot` (one looter's roll of a kill) and the egg roll of
//! `World::pets_on_kill`, line for line with the same hashes, and the realm portal rolls at
//! the end of `World::hurt_monster`, in `one_kill` below. **When `roll_loot` changes, change
//! `one_kill` the same way.** `tests::exact_match_*` kill monsters in a real `World` and
//! check that `one_kill`, given the same monster index and tick, returns the very same items,
//! materials and portal, kill for kill (since 2026-12-14, audit package).

use lw_kernel::config::{boss_materials, DROPS, ESSENCE, HERB, MAX_TIER, ORE, P_GEAR, P_LOOT};
use lw_kernel::world::journeys::{EVENT_BOSSES, SEASON_BOSSES};
use lw_kernel::world::{dungeon_row_item, loot_category};
use lw_shared::loot;
use lw_shared::class;
use lw_shared::content::{Content, Files};
use lw_shared::item::{self, Gear};
use lw_shared::pet;
use lw_shared::rng::{below, mix, roll};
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
    /// A realm boss: one of the realm's elites when it guards a lair (`camp != NONE`), which
    /// may open a higher dungeon's portal (`DungeonDef::realm_elites`). The page can turn this
    /// off for a boss met outside a lair.
    pub elite: bool,
}

/// `pets.rs::P_PET_FIND` (private there; `tests::exact_match_*` would fail if it moved).
pub const P_PET_FIND: u32 = 1702;

pub struct Sim {
    pub content: Content,
    pub places: Vec<Place>,
    pub tune: Tune,
    /// The loot configuration kills roll by (`World::loot`): live, or the candidate.
    pub cfg: &'static loot::LootConfig,
    /// Count realm bosses as lair elites (portal rolls of `realm_elites`).
    pub elites: bool,
    /// The S59 rarity candidate (`World::econ_cfg.rarity`, `--rarity-candidate`): none, live.
    pub rarity: Option<&'static lw_shared::progression::RarityTable>,
    /// REV-012 Abyss finale row (`World::econ_cfg.finale`, `--abyss-finale`): off, live.
    pub finale: bool,
    /// LOOT-011/014 candidate (`--ut-exclusive`): these Untiered items roll a blank in the
    /// general pool (`sources::exclusive_candidates`); None off, live.
    pub ut_blank: Option<std::collections::BTreeSet<lw_shared::item::DefId>>,
    /// REV-019 candidate (`--ut-rare`): Untiered table rows `UT_ROW_DIV` times rarer.
    pub ut_rare: bool,
    /// The PC-02/PC-04 candidate (`--older-dungeon-loot`): the older dungeons' own rows and
    /// plans, and one piece from each Abyss stage boss before the throne.
    pub older: bool,
    /// The ECON-BASE candidate (`--fewer-drops`): `FEWER_DROPS_OPEN_PCT` (open world) or
    /// `FEWER_DROPS_DUNGEON_PCT` percent of ordinary pieces by danger, Legendary and Divine per kill kept. Only on
    /// a rarity table, as in `World::roll_loot`; found eggs thinned as `World::pets_on_kill`.
    pub fewer: bool,
    /// The egg rules (`World::egg_cfg`; the server sets them from `--egg-formula-*`).
    pub eggs: lw_shared::pet::EggConfig,
    /// SB-02 (`--boss-redistribution`, deployed): with rarity B, an ordinary dungeon's boss at
    /// danger 10-20 draws more Legendary and Divine.
    pub boss_redistribution: bool,
    /// S62 (`--kill-ore-candidate`, deployed): Iron Ore from kills at this percent.
    pub kill_ore: Option<u32>,
    /// ECON-010 (`--dungeon-coins`, deployed): no gold pouches from kills (clears pay coins).
    pub dungeon_coins: bool,
    /// SB-01 (`--ut-homes`, deployed): Untiered home rows at Austin's categories.
    pub ut_homes: bool,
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
    /// A dungeon portal opened where it fell, which dungeon (`dd.dropped_by`, a realm
    /// elite's `realm_elites` roll, or a world event boss's own dungeon). The game opens it
    /// only while a dungeon pocket is free; the calculator does not model pockets.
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
            // Loot does not read dungeon layout overlays (EDIT-002).
            layouts: Vec::new(),
        };
        let content = Content::parse(&files).unwrap_or_else(|e| panic!("content pack: {e}"));
        let places = places(&content);
        Sim { content, places, tune: Tune::default(), cfg: &loot::LIVE, elites: true, rarity: None, finale: false, ut_blank: None, ut_rare: false, older: false, fewer: false, eggs: lw_shared::pet::EGG_LIVE, boss_redistribution: false, kill_ore: None, dungeon_coins: false, ut_homes: false }
    }

    /// The calculator as a server runs with these flags (`deploy/server.args` for the deployed
    /// game): every loot flag the calculator mirrors.
    pub fn with_args(args: &[String]) -> Sim {
        let e = lw_shared::progression::EconConfig::from_args(args);
        let on = |f: &str| args.iter().any(|a| a == f);
        let mut s = Sim::new();
        s.rarity = e.rarity;
        s.boss_redistribution = e.boss_redistribution;
        s.kill_ore = e.kill_ore_pct;
        s.dungeon_coins = e.dungeon_coins;
        s.ut_homes = e.ut_homes;
        s.ut_rare = e.ut_rare;
        s.older = e.older_dungeon_loot;
        s.fewer = e.fewer_drops;
        s.finale = e.finale;
        if e.ut_exclusive {
            s.ut_blank = Some(lw_kernel::sources::exclusive_candidates(&s.content));
        }
        if on("--egg-formula-d") {
            s.eggs.formula = lw_shared::pet::EggFormula::D;
        } else if on("--egg-formula-c") {
            s.eggs.formula = lw_shared::pet::EggFormula::C;
        }
        s
    }

    /// Where a kill of `kind` in dungeon `d` reads its `older_loot` rows from, and the stage
    /// piece's rarity row when `kind` is an Abyss stage boss before the throne. The Abyss is
    /// one instance of its first stage, so only a stage's boss reads that stage's rows.
    fn older_from(&self, d: u8, kind: u16) -> (u8, Option<lw_shared::progression::Ppm>) {
        let dd = self.content.dungeon(d);
        if !dd.legendary {
            return (d, None);
        }
        let (mut head, mut stage) = (d, 0usize);
        while let Some(prev) = self.content.dungeons.iter().position(|x| x.legendary && x.next == Some(head)).filter(|_| stage < 8) {
            head = prev as u8;
            stage += 1;
        }
        if dd.boss != kind {
            return (head, None);
        }
        let rows = &lw_shared::progression::ABYSS_STAGE_PIECE;
        (d, dd.next.map(|_| rows[stage.min(rows.len() - 1)]))
    }

    /// The scale an `older_loot` row rolls against (`EconConfig::table_scale`).
    fn older_scale(&self, def: item::DefId) -> u64 {
        if self.ut_rare { lw_shared::progression::EconConfig { ut_rare: true, ..lw_shared::progression::EconConfig::LIVE }.table_scale(def) } else { 1000 }
    }

    /// One kill of `p` (at realm ring `ring` where it stands in the realm), rolled by one
    /// looter: the items it gives them after the mode's multipliers, and the rest.
    ///
    /// `key` is the game's `cfg.seed ^ (monster index << 8)` and `tick` the tick it died on:
    /// with those the rolls are the game's own, bit for bit (`roll(key, tick, P_GEAR)` and so
    /// on). Mirrors `World::roll_loot` (salt 0, the killer), the egg of `World::pets_on_kill`
    /// and the portal rolls of `World::hurt_monster`.
    /// The share of general-pool picks that still drop (1 off; mean over looter classes).
    fn ut_keep(&self) -> f64 {
        match &self.ut_blank {
            None => 1.0,
            Some(b) => 1.0 - lw_kernel::sources::general_shares(&lw_kernel::sources::pool_now).iter().filter(|(d, _)| b.contains(d)).map(|(_, v)| v).sum::<f64>(),
        }
    }

    /// `World::general_untiered`: the pool's pick, or a blank under `--ut-exclusive`.
    fn general_untiered(&self, class: u8, r: u64) -> Gear {
        let g = item::drop_untiered(Some(class), r);
        match &self.ut_blank {
            Some(b) if b.contains(&item::def_id(g)) => 0,
            _ => g,
        }
    }

    pub fn one_kill(&self, p: &Place, ring: u8, who: Looter, key: u64, tick: u32, out: &mut Vec<Gear>) -> Extra {
        let tune = self.tune;
        let g = roll(key, tick, P_GEAR);
        let r = roll(key, tick, P_LOOT);
        let tier = if p.realm { ring.clamp(1, MAX_TIER) } else { p.tier };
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
            let hit = match self.kill_ore.filter(|_| item == ORE) {
                Some(keep) => below(rr, 10_000) < pct * keep,
                None => below(rr, 100) < pct,
            };
            if hit {
                mats[item] += 1;
            }
        }
        if p.boss || p.final_boss {
            let extra_m = boss_materials(tier, p.event, p.final_boss, mix(r ^ 0xB055));
            for m in 0..3 {
                let mut n = (tn::pct(extra_m[m] as i64, mats_pct as i32) * boss_mats_pct / 100).clamp(0, item::STACK_MAX as i64 * 4) as u32;
                if let Some(keep) = self.kill_ore.filter(|_| m == ORE) {
                    n = n * keep / 100;
                }
                mats[m] += n;
            }
        }
        extra.mats = mats;

        let rules = self.cfg.kill_rules(p.dungeon.map(|d| self.content.dungeon(d)), p.kind, p.boss, tier, danger);
        let (gear_bp, potion_bp) = self.cfg.kill_bp(&rules);
        let boost = if in_dungeon { tune.get(tn::DUNGEON_LOOT).max(1) as u32 } else { 100 };
        let luck = tune.boost(tn::B_LOOT) as u32;
        let mut drops: [Gear; 6] = [0; 6];
        if tune.on(tn::POUCH) && !self.dungeon_coins && below(mix(g ^ 0x9017), (item::GOLD_POUCH_ODDS as u64 * 100 / tune.get(tn::POUCH) as u64).clamp(1, u32::MAX as u64) as u32) == 0 {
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
            let [a, b, c] = item::drop_final_boss_with(Some(who.class), self.finale, mix(g));
            (drops[0], drops[1], drops[2]) = (a, b, c);
            if below(mix(g ^ 0x07A0), item::UT_FINAL_ODDS) == 0 {
                drops[4] = self.general_untiered(who.class, mix(g ^ 0x07A4));
            }
        } else if p.boss {
            // `--rarity-b` (deployed) sets the boss table with the kill table
            // (`EconConfig::boss_rarity`); `--boss-redistribution` (deployed) leans an ordinary
            // dungeon's danger 10-20 boss towards Legendary and Divine (`World::roll_loot`).
            let boss_tab = self.rarity.filter(|t| std::ptr::eq(*t, &lw_shared::progression::RARITY_B) && rules.gear.q == loot::Q_BOSS).map(|_| &lw_shared::progression::RARITY_B_BOSS);
            let redistribute = self.boss_redistribution && p.event == 0 && p.dungeon.is_some_and(|d| !self.content.dungeon(d).legendary);
            let boss_piece = |r: u64| match boss_tab {
                Some(t) => {
                    let row = t.row(rules.gear_danger);
                    let row = if redistribute { lw_shared::progression::redistributed(row, rules.gear_danger, true) } else { row };
                    item::drop_for_ppm(rules.gear_danger, true, Some(who.class), self.loot_theme(p), row, rules.gear.e, r)
                }
                None => item::drop_for_q(rules.gear_danger, true, Some(who.class), self.loot_theme(p), rules.gear, r),
            };
            drops[0] = boss_piece(mix(g));
            if below(mix(g ^ 2), 100) < (50 * lucky / 100).min(100) {
                drops[1] = boss_piece(mix(g ^ 3));
            }
            drops[2] = item::potion_drop(tier, mix(g ^ 4));
            if below(mix(g ^ 0xF07E), if p.event > 0 { item::FORTUNE_EVENT_ODDS } else { item::FORTUNE_BOSS_ODDS }) == 0 {
                drops[2] = item::FORTUNE_ELIXIR as Gear;
            }
            if p.event > 0 {
                if drops[1] == 0 {
                    drops[1] = boss_piece(mix(g ^ 3));
                }
                if p.event == 2 {
                    drops[0] = item::forge_rarity(drops[0], mix(g ^ 7));
                    drops[1] = item::forge_rarity(drops[1], mix(g ^ 8));
                }
                if below(mix(g ^ 0x07A0), item::UT_EVENT_ODDS / p.event as u32) == 0 {
                    drops[4] = self.general_untiered(who.class, mix(g ^ 0x07A4));
                }
                let egg = below(mix(g ^ 9), 100);
                if egg < if p.event == 2 { 60 } else { 35 } {
                    let rarity = if self.eggs.formula == lw_shared::pet::EggFormula::D {
                        lw_shared::pet::d_found_rarity(danger.max(tier), true, mix(g ^ 10))
                    } else {
                        match below(mix(g ^ 10), 100) {
                            0..=4 => 3,
                            5..=29 => 2,
                            _ => 1,
                        }
                    };
                    // Each egg carries a family (UX-139), drawn as `World::roll_loot` does.
                    drops[5] = item::egg_item_of(rarity, below(mix(g ^ 11), lw_shared::pet::EGG_FAMILIES as u32) as u8);
                }
            }
        } else {
            let keep = match (self.fewer, self.rarity.is_some() && rules.gear.q == loot::Q_ORDINARY) {
                (true, true) if !in_dungeon => lw_shared::progression::fewer_drops_keep(&lw_shared::progression::FEWER_DROPS_OPEN_PCT, rules.gear_danger),
                (true, true) => lw_shared::progression::fewer_drops_keep(&lw_shared::progression::FEWER_DROPS_DUNGEON_PCT, rules.gear_danger),
                _ => 100,
            };
            if below(g, 1_000_000) < loot::chance_per_10000(gear_bp, boost, lucky, tune.get(tn::GEAR) as u32, luck) * keep {
                drops[0] = match self.rarity.filter(|_| rules.gear.q == loot::Q_ORDINARY) {
                    Some(t) => item::drop_for_ppm(rules.gear_danger, false, Some(who.class), self.loot_theme(p), lw_shared::progression::thin_top(t.row(rules.gear_danger), keep), rules.gear.e, mix(g)),
                    None => item::drop_for_q(rules.gear_danger, false, Some(who.class), self.loot_theme(p), rules.gear, mix(g)),
                };
            }
            if below(mix(g ^ 5), 10_000) < loot::chance_per_10000(potion_bp, boost, lucky, tune.get(tn::POTIONS) as u32, luck) {
                drops[2] = item::potion_drop(tier, mix(g ^ 6));
            }
        }
        let mut own: Vec<Gear> = Vec::new();
        if let Some(d) = p.dungeon {
            let table = &self.content.dungeon(d).loot;
            for (n, l) in table.iter().enumerate().filter(|(_, l)| l.from == p.kind) {
                let scale = if l.pool.is_none() && self.ut_rare { lw_shared::progression::EconConfig { ut_rare: true, ..lw_shared::progression::EconConfig::LIVE }.table_scale(l.def) } else { 1000 };
                let per = match l.homes_per_1000 {
                    Some(h) if self.ut_homes => h,
                    _ => l.per_1000,
                };
                if below(mix(g ^ 0x7AB1E ^ (n as u64 + 1) << 20), scale as u32) < loot::table_per_1000(per, lucky, luck) {
                    own.push(dungeon_row_item(&self.content, self.cfg, d, l, mix(g ^ 0x7AB2E ^ (n as u64 + 1) << 20)));
                }
            }
        }
        // PC-02/PC-04 candidate (`World::roll_loot`): the dungeon's `older_loot` rows on rolls of
        // their own, and one piece from an Abyss stage boss before the throne.
        if let Some(d) = p.dungeon.filter(|_| self.older && !p.final_boss) {
            let (from, stage) = self.older_from(d, p.kind);
            for (n, l) in self.content.dungeon(from).older_loot.iter().enumerate().filter(|(_, l)| l.from == p.kind) {
                let scale = if l.pool.is_none() { self.older_scale(l.def) } else { 1000 };
                if below(mix(g ^ 0x01DE_7AB1E ^ (n as u64 + 1) << 20), scale as u32) < loot::table_per_1000(l.per_1000, lucky, luck) {
                    own.push(dungeon_row_item(&self.content, self.cfg, from, l, mix(g ^ 0x01DE_7AB2E ^ (n as u64 + 1) << 20)));
                }
            }
            if let Some(row) = stage.filter(|_| p.boss) {
                own.push(item::drop_stage_piece(Some(who.class), row, mix(g ^ 0x57A6_E01D)));
            }
        }
        // The content's pools (none in the pack yet). The calculator does not place a realm
        // kill in a region, so region pools are left out here.
        if !self.content.pool_rolls.is_empty() {
            let place = loot::KillPlace { kind: p.kind, boss: p.boss || p.final_boss, region: None, dungeon: p.dungeon, event: p.event };
            loot::pool_drops(self.cfg, &self.content.pools, &self.content.pool_rolls, &place, lucky, luck, g, &mut own);
        }
        let event = p.event > 0;
        for (n, id) in drops.into_iter().chain(own).enumerate().filter(|&(_, id)| id != 0) {
            let pct = match loot_category(id, event) {
                Some(cat) => tune.mode_pct(who.soft, cat),
                None => 100,
            };
            let copies = loot::mode_copies(pct, mix(g ^ 0x50F7C0DE ^ (n as u64) << 8));
            out.extend(std::iter::repeat(id).take(copies as usize));
        }

        // The killer's pet finds an egg now and then (`World::pets_on_kill`; its own roll).
        let pr = roll(key, tick, P_PET_FIND);
        let keep = match (self.fewer, p.boss) {
            (true, false) if !in_dungeon => lw_shared::progression::fewer_drops_keep(&lw_shared::progression::FEWER_DROPS_OPEN_PCT, danger.max(tier)),
            (true, false) => lw_shared::progression::fewer_drops_keep(&lw_shared::progression::FEWER_DROPS_DUNGEON_PCT, danger.max(tier)),
            _ => 100,
        };
        if let Some(rarity) = self.eggs.kill_egg_thinned(tier, danger.max(tier), p.boss, who.forager, keep, pr) {
            out.push(item::egg_item_of(rarity, below(mix(pr ^ 0xFA3), lw_shared::pet::EGG_FAMILIES as u32) as u8));
        }

        // Out in the realm some monsters leave a portal to their dungeon, and a lair's elite far
        // enough out may open a higher one (`World::hurt_monster`, after the loot). The game
        // opens each one that rolls; the last is kept here.
        if p.event > 0 {
            // A world event's boss always opens its own dungeon (`World::event_slain`).
            if let Some(d) = self.content.dungeons.iter().position(|d| d.event && d.dropped_by.contains(&p.kind)) {
                extra.portal = Some(d as u8);
            }
        } else if p.dungeon.is_none() {
            let elite = p.elite && self.elites;
            for (d, dd) in self.content.dungeons.iter().enumerate().filter(|(_, dd)| !dd.event) {
                if dd.dropped_by.contains(&p.kind) && below(roll(key, tick, P_GEAR + 1 + d as u32), 1000) < tune.pct(tn::PORTALS, dd.drop_per_1000 as i64) as u32 {
                    extra.portal = Some(d as u8);
                } else if let Some(per) = dd.realm_elites.filter(|&(ring, _)| elite && tier >= ring).map(|(_, per)| per) {
                    if below(roll(key ^ 0xE117E, tick, P_GEAR + 1 + d as u32), 1000) < tune.pct(tn::PORTALS, per as i64) as u32 {
                        extra.portal = Some(d as u8);
                    }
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
                boss: def.boss_loot, // DUNG-007: a loot-neutral miniboss rolls as an ordinary monster
                dungeon: Some(d as u8),
                realm: false,
                final_boss: final_stage && k == dd.boss,
                event: 0,
                elite: false,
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
            elite: def.boss,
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
                    elite: false,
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
    /// Kills that left at least one of it (for "chance of at least one a kill").
    pub kills_with: u64,
    last: u64,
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
    pub seed: u64,
    /// Kills that left any of each material.
    pub kills_with_mats: [u64; 3],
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
            // A monster key and a tick per kill, as a world full of monsters would give.
            let key = mix(seed ^ mix(n.wrapping_mul(0x9E37_79B9_7F4A_7C15)));
            let ex = self.one_kill(p, ring, who, key, (n & 0xFFFF_FFFF) as u32, &mut out);
            for m in 0..3 {
                t.mats[m] += ex.mats[m] as u64;
                t.kills_with_mats[m] += (ex.mats[m] > 0) as u64;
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
                if e.last != n + 1 {
                    e.last = n + 1;
                    e.kills_with += 1;
                }
                if is_gear {
                    e.rarity[(it.mods.rarity as usize).min(4)] += 1;
                }
            }
            t.kills_with_gear += gear as u64;
        }
        t.kills = kills;
        t.seed = seed;
        t
    }
}

// ---- Exact chances --------------------------------------------------------------------------

/// The mode multiplier as the game applies it (`World::roll_loot`): `pct / 100` copies and one
/// more with chance `pct % 100` percent, never more than 4. Returns (chance of at least one
/// copy, expected copies) for one dropped thing.
pub fn mode_copies(pct: u32) -> (f64, f64) {
    if pct >= 400 {
        return (1.0, 4.0);
    }
    let whole = (pct / 100) as f64;
    let frac = (pct % 100) as f64 / 100.0;
    (if pct >= 100 { 1.0 } else { frac }, whole + frac)
}

impl Sim {
    /// The chances a kill's top-level rolls come up, worked out from the same integer
    /// arithmetic as `one_kill` (exact, given a uniform hash), before the character mode's
    /// copies. What drops inside a gear roll (tier, slot, class, rarity) is `item::drop_for`'s
    /// and is counted by `run`; `realm_dangers.json` in the audit package gives its spread.
    pub fn exact_json(&self, place: usize, ring: u8, who: Looter) -> String {
        let p = &self.places[place.min(self.places.len() - 1)];
        let tune = self.tune;
        let tier = if p.realm { ring.clamp(1, MAX_TIER) } else { p.tier };
        let danger = if p.realm { tier } else { p.danger };
        let lucky = who.lucky;
        let boost = if p.dungeon.is_some() { tune.get(tn::DUNGEON_LOOT).max(1) as u32 } else { 100 };
        let luck = tune.boost(tn::B_LOOT) as u32;
        let rules = self.cfg.kill_rules(p.dungeon.map(|d| self.content.dungeon(d)), p.kind, p.boss, tier, danger);
        let (gear_bp, potion_bp) = self.cfg.kill_bp(&rules);
        let mut rows: Vec<String> = Vec::new();
        let mut add = |what: &str, p: f64, per: &str, note: &str| {
            rows.push(format!("{{\"roll\":{},\"p\":{},\"one_in\":{},\"unit\":{},\"note\":{}}}", esc(what), p, if p > 0.0 { format!("{}", 1.0 / p) } else { "null".into() }, esc(per), esc(note)));
        };
        let mats_pct = tune.get(tn::MATS) as i64 * tune.boost(tn::B_MATS) as i64 / 100;
        let (h, o, e) = DROPS[tier as usize - 1];
        for (n, v) in [("herb", h), ("ore", o), ("essence", e)] {
            let p = tn::pct(v as i64, mats_pct as i32).clamp(0, 100) as f64 / 100.0;
            match self.kill_ore.filter(|_| n == "ore") {
                Some(keep) => add(&format!("material: {n} (1)"), p * keep as f64 / 100.0, "per kill", &format!("never scaled by character mode; kill ore at {keep}% (--kill-ore-candidate)")),
                None => add(&format!("material: {n} (1)"), p, "per kill", "never scaled by character mode"),
            }
        }
        if p.boss || p.final_boss {
            add("boss materials (extra stacks)", 1.0, "per kill", "config::boss_materials; sizes are random, see run's materials a kill");
        }
        let pouch = if tune.on(tn::POUCH) && !self.dungeon_coins { 1.0 / (item::GOLD_POUCH_ODDS as u64 * 100 / tune.get(tn::POUCH) as u64).clamp(1, u32::MAX as u64) as f64 } else { 0.0 };
        add("gold pouch", pouch, "per kill", "opens for 1,000 to 100,000 coins; mode: Gold");
        let elixir_odds = item::ELIXIR_ODDS / if p.boss { 10 } else { 1 } * 100 / boost;
        let ex = if tune.on(tn::ELIXIRS) && tier >= item::ELIXIR_TIER { 1.0 / (elixir_odds as u64 * 100 / tune.get(tn::ELIXIRS) as u64).clamp(1, u32::MAX as u64) as f64 } else { 0.0 };
        add("stat elixir", ex, "per kill", "from tier 6; mode: Elixirs");
        add("bank expansion", if p.boss && tier >= item::BANK_EXPANSION_TIER { 1.0 / item::BANK_EXPANSION_ODDS as f64 } else { 0.0 }, "per kill", "bosses from tier 9; never scaled");
        if p.final_boss {
            add("gear pieces (3, T8)", 1.0, "per kill", if self.finale { "item::drop_final_boss_with: REV-012 finale row (--abyss-finale)" } else { "item::drop_final_boss" });
            let (l, d) = if self.finale {
                lw_shared::progression::finale_per_clear()
            } else {
                let (o, t) = (lw_shared::progression::chain_ppm(loot::Q_FINAL_OWN_BEST), lw_shared::progression::chain_ppm(loot::Q_FINAL_OTHER));
                ((o[3] + 2 * t[3]) as f64 / 1e6, (o[4] + 2 * t[4]) as f64 / 1e6)
            };
            add("  Legendary pieces (expected of the 3)", l, "per kill", "own piece + two others");
            add("  Divine pieces (expected of the 3)", d, "per kill", "own piece + two others");
            add("untiered piece", self.ut_keep() / item::UT_FINAL_ODDS as f64, "per kill", if self.ut_blank.is_some() { "--ut-exclusive: the review's exclusives roll a blank" } else { "" });
        } else if p.boss {
            add("gear piece 1", 1.0, "per kill", &format!("item::drop_for_q(danger {}, boss, {})", rules.gear_danger, quality_note(rules.gear)));
            let second = if p.event > 0 { 1.0 } else { (50 * lucky / 100).min(100) as f64 / 100.0 };
            add("gear piece 2", second, "per kill", "50% x loot rate, max 100%; world event bosses always");
            let fortune = 1.0 / if p.event > 0 { item::FORTUNE_EVENT_ODDS } else { item::FORTUNE_BOSS_ODDS } as f64;
            add("Elixir of Fortune (instead of the potion)", fortune, "per kill", "");
            add("potion", 1.0 - fortune, "per kill", "");
            if p.event > 0 {
                add("untiered piece", self.ut_keep() / (item::UT_EVENT_ODDS / p.event as u32) as f64, "per kill", if self.ut_blank.is_some() { "--ut-exclusive: the review's exclusives roll a blank" } else { "" });
                add("event egg", if p.event == 2 { 0.60 } else { 0.35 }, "per kill", "Legendary 5%, Rare 25%, Uncommon 70%");
            }
        } else {
            let gear = loot::chance_per_10000(gear_bp, boost, lucky, tune.get(tn::GEAR) as u32, luck);
            let pot = loot::chance_per_10000(potion_bp, boost, lucky, tune.get(tn::POTIONS) as u32, luck);
            add("gear piece", (gear.min(10_000)) as f64 / 10_000.0, "per kill", &format!("item::drop_for_q(danger {}, {}); ring {} row; {gear} in 10,000", rules.gear_danger, quality_note(rules.gear), rules.ring));
            add("potion", (pot.min(10_000)) as f64 / 10_000.0, "per kill", &format!("ring {} row; {pot} in 10,000", rules.potion_ring));
        }
        if let Some(d) = p.dungeon {
            let dd = self.content.dungeon(d);
            for l in dd.loot.iter().filter(|l| l.from == p.kind) {
                let per = match l.homes_per_1000 {
                    Some(h) if self.ut_homes => h,
                    _ => l.per_1000,
                };
                let c = loot::table_per_1000(per, lucky, luck).min(1000);
                let (name, finish) = match l.pool {
                    Some(pool) => (format!("pool {}", self.content.pools[pool as usize].id), finish_note(if l.finish == loot::Finish::Auto { self.content.pools[pool as usize].finish } else { l.finish })),
                    None => (item::item(item::def_gear(l.def)).map_or("?".into(), |it| it.name()), finish_note(self.cfg.row_finish(dd, l, None, l.def))),
                };
                let scale = if l.pool.is_none() && self.ut_rare { lw_shared::progression::EconConfig { ut_rare: true, ..lw_shared::progression::EconConfig::LIVE }.table_scale(l.def) } else { 1000 };
                add(&format!("table: {name}"), c as f64 / scale as f64, "per kill", &format!("own row; {finish}{}", if scale > 1000 { "; --ut-rare: /25" } else { "" }));
            }
        }
        if let Some(d) = p.dungeon.filter(|_| self.older && !p.final_boss) {
            let (from, stage) = self.older_from(d, p.kind);
            let fd = self.content.dungeon(from);
            for l in fd.older_loot.iter().filter(|l| l.from == p.kind) {
                let c = loot::table_per_1000(l.per_1000, lucky, luck).min(1000);
                let name = match l.pool {
                    Some(pool) => format!("pool {}", self.content.pools[pool as usize].id),
                    None => item::item(item::def_gear(l.def)).map_or("?".into(), |it| it.name()),
                };
                let scale = if l.pool.is_none() { self.older_scale(l.def) } else { 1000 };
                add(&format!("candidate row: {name}"), c as f64 / scale as f64, "per kill", &format!("--older-dungeon-loot; own row{}", if scale > 1000 { "; --ut-rare scale" } else { "" }));
            }
            if let Some(row) = stage.filter(|_| p.boss) {
                add("stage piece (your class)", 1.0, "per kill", &format!("--older-dungeon-loot; Uncommon {}%, Rare {}%, no Legendary or Divine", row[1] / 10_000, row[2] / 10_000));
            }
        }
        let egg = (pet::egg_chance(tier, p.boss) * (100 + who.forager) / 100).min(10_000);
        add("pet egg (killer's pet find)", egg as f64 / 10_000.0, "per kill", "x (100 + Forager) / 100");
        if p.event > 0 {
            if let Some(d) = self.content.dungeons.iter().position(|d| d.event && d.dropped_by.contains(&p.kind)) {
                add(&format!("portal: {}", self.content.dungeons[d].name), 1.0, "per kill", "while a dungeon pocket is free");
            }
        } else if p.dungeon.is_none() {
            let elite = p.elite && self.elites;
            for dd in self.content.dungeons.iter().filter(|dd| !dd.event) {
                let a = if dd.dropped_by.contains(&p.kind) { (tune.pct(tn::PORTALS, dd.drop_per_1000 as i64).clamp(0, 1000)) as f64 / 1000.0 } else { 0.0 };
                let b = match dd.realm_elites.filter(|&(ring, _)| elite && tier >= ring) {
                    Some((_, per)) => tune.pct(tn::PORTALS, per as i64).clamp(0, 1000) as f64 / 1000.0,
                    None => 0.0,
                };
                let pt = a + (1.0 - a) * b;
                if pt > 0.0 {
                    add(&format!("portal: {}", dd.name), pt, "per kill", if b > 0.0 { "includes the realm elite roll" } else { "" });
                }
            }
        }
        let cats: Vec<String> = [tn::M_GEAR, tn::M_RARE, tn::M_UT, tn::M_SET, tn::M_ELIXIR, tn::M_PLAN, tn::M_EVENT, tn::M_GOLD]
            .iter()
            .map(|&c| {
                let pct = tune.mode_pct(who.soft, c);
                let (atl, exp) = mode_copies(pct);
                format!("{{\"category\":{},\"pct\":{pct},\"p_kept\":{atl},\"expected_copies\":{exp}}}", esc(category_label(c)))
            })
            .collect();
        format!(
            "{{\"place\":{},\"config\":{},\"tier\":{tier},\"effective_danger\":{danger},\"ring_row\":{},\"gear_danger\":{},\"loot_rate_pct\":{lucky},\"soft\":{},\"rolls\":[{}],\"mode_copies\":[{}]}}",
            esc(&p.label),
            esc(self.cfg.id),
            rules.ring,
            rules.gear_danger,
            who.soft,
            rows.join(","),
            cats.join(",")
        )
    }
}

fn category_label(c: usize) -> &'static str {
    match c {
        tn::M_GEAR => "Ordinary gear",
        tn::M_RARE => "Rare gear (T7+)",
        tn::M_UT => "Untiered",
        tn::M_SET => "Set piece",
        tn::M_ELIXIR => "Stat elixir",
        tn::M_PLAN => "Forge plan",
        tn::M_EVENT => "Event gear",
        _ => "Currency",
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
    /// S59 (amendment P121-A): everything the Economy panel needs, as JSON. Per danger 1-20:
    /// the live gear chance, live and candidate rarity shares (ppm), and the mean guide price of
    /// an ordinary piece of each rarity (`n` pieces each, drawn by the game's own
    /// `item::drop_for_ppm` with that rarity forced); the gathering rates and upgrade recipes
    /// from `progression` and `workshop`.
    pub fn economy_json(&self, n: u32) -> String {
        use lw_shared::{pricing, progression as pg, town, workshop as ws};
        let dun = &self.content.dungeons;
        let mut o = String::from("{\"dangers\":[");
        for d in 1..=20u8 {
            let mut mean = [0f64; 5];
            for (k, m) in mean.iter_mut().enumerate() {
                let mut row = [0u32; 5];
                row[k] = 1_000_000;
                let mut sum = 0f64;
                for i in 0..n as u64 {
                    let g = item::drop_for_ppm(d, false, Some((i % 8) as u8), (i % 7) as u8, row, loot::Enchants::Full, mix(i ^ 0xEC0 ^ (d as u64) << 40 ^ (k as u64) << 48));
                    sum += pricing::initial_guide(g, dun) as f64;
                }
                *m = sum / n.max(1) as f64;
            }
            let _ = write!(
                o,
                "{}{{\"danger\":{d},\"gear_bp\":{},\"live\":{:?},\"cand\":{:?},\"b\":{:?},\"boss\":{:?},\"b_boss\":{:?},\"guide\":[{}]}}",
                if d > 1 { "," } else { "" },
                loot::LIVE.ring_bp(d).0,
                pg::chain_ppm(loot::Q_ORDINARY),
                pg::RARITY_P121A.row(d),
                pg::RARITY_B.row(d),
                pg::chain_ppm(loot::Q_BOSS),
                pg::RARITY_B_BOSS.row(d),
                mean.iter().map(|v| format!("{:.0}", v)).collect::<Vec<_>>().join(",")
            );
        }
        let names: Vec<String> = item::METAL_NAMES.iter().map(|n| format!("\"{n}\"")).collect();
        let _ = write!(
            o,
            "],\"metals\":[{}],\"ore_live\":{:?},\"ore_cand\":{:?},\"targets\":{:?},\"gather_secs\":{:?},\"gather_pct\":{:?},\"smelt_ore\":{},\"ore_price\":{:?},\"tiers\":[",
            names.join(","),
            pg::LIVE_ORE_H,
            pg::CANDIDATE_ORE_H,
            pg::ORE_TARGETS.iter().map(|&(a, b)| [a, b]).collect::<Vec<_>>(),
            pg::GATHER_SECS_P121A,
            pg::GATHER_P121A,
            ws::SMELT_ORE,
            (0..item::METALS as u8).map(|m| match m { 0 => town::resource_price(0), 1 => town::STACK_PRICES[1], _ => town::resource_price(m - 1) }).collect::<Vec<_>>()
        );
        for t in 0..=10u8 {
            let _ = write!(
                o,
                "{}{{\"tier\":{t},\"forge_ore\":{:?},\"metal\":{},\"bars\":{:?},\"essence\":{:?},\"weapon\":{},\"ring\":{},\"catalysts\":{}}}",
                if t > 0 { "," } else { "" },
                (1..=4).map(|to| ws::forge_ore(t, to)).collect::<Vec<_>>(),
                pg::upgrade_metal(t),
                (1..=4).map(|to| pg::upgrade_bars(t, to)).collect::<Vec<_>>(),
                (1..=4).map(|to| pg::upgrade_essence(t, to)).collect::<Vec<_>>(),
                town::WEAPON_PRICES[t as usize],
                pg::PAYER_RING[t as usize],
                (1..=4).map(pg::catalysts_for).sum::<u32>()
            );
        }
        // ECON-003: the Divine Catalyst (REV-014), what one is worth and how often it drops.
        let _ = write!(o, "],\"catalyst_x\":{},\"catalyst_price\":{},\"essence_price\":{},\"kill_ore_pct\":{}", pg::CATALYST_X, town::CATALYST_PRICE, town::STACK_PRICES[2], pg::KILL_ORE_PCT);
        // REV-012: the Abyss finale (live chain and candidate rows, per clear per player).
        let (fl, fd) = pg::finale_per_clear();
        let (o1, t1) = (pg::chain_ppm(loot::Q_FINAL_OWN_BEST), pg::chain_ppm(loot::Q_FINAL_OTHER));
        let _ = write!(
            o,
            ",\"finale\":{{\"own\":{:?},\"other\":{:?},\"live_own\":{:?},\"live_other\":{:?},\"legendary\":{fl},\"divine\":{fd},\"live_legendary\":{},\"live_divine\":{},\"b20\":{:?},\"gear_bp20\":{}}}",
            pg::FINALE_OWN,
            pg::FINALE_OTHER,
            o1,
            t1,
            (o1[3] + 2 * t1[3]) as f64 / 1e6,
            (o1[4] + 2 * t1[4]) as f64 / 1e6,
            pg::RARITY_B.row(20),
            loot::LIVE.ring_bp(20).0
        );
        o.push('}');
        o
    }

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
        // The loot configurations (`loot::CONFIGS`): live first; `set_config` picks one.
        s.push_str("],\"configs\":[");
        for (i, c) in loot::CONFIGS.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let _ = write!(s, "{{\"id\":{},\"name\":{}}}", esc(c.id), esc(c.name));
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
            "],\"rings\":{},\"fortunate\":[3,5,8,{}],\"fortune_pct\":{},\"loot_cap\":{},\"share_pct\":{},\"bags\":[{}]}}",
            MAX_TIER,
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
        let _ = write!(s, "{{\"kills\":{},\"seed\":\"{}\",\"kills_with_gear\":{},\"mats\":[{},{},{}],\"kills_with_mats\":[{},{},{}],\"portals\":[", self.kills, self.seed, self.kills_with_gear, self.mats[0], self.mats[1], self.mats[2], self.kills_with_mats[0], self.kills_with_mats[1], self.kills_with_mats[2]);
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
                "{{\"name\":{},\"what\":{},\"tier\":{},\"bag\":{},\"fits\":{},\"count\":{},\"kills_with\":{},\"rarity\":[{}],\"first\":{}}}",
                esc(&e.name),
                esc(e.what),
                esc(&e.tier),
                e.bag,
                e.fits,
                e.count,
                e.kills_with,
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

    /// The loot configuration (`loot::CONFIGS`): 0 live (the game), 1 the candidate.
    #[no_mangle]
    pub extern "C" fn set_config(i: u32) {
        with(|s| s.cfg = loot::CONFIGS[(i as usize).min(loot::CONFIGS.len() - 1)]);
    }

    /// Ordinary equipment rarity by danger: 0 the old tables, 1 the S59 candidate
    /// (`--rarity-candidate`), 2 rarity B (`--rarity-b`, deployed).
    #[no_mangle]
    pub extern "C" fn set_rarity(which: u32) {
        with(|s| {
            s.rarity = match which {
                1 => Some(&lw_shared::progression::RARITY_P121A),
                2 => Some(&lw_shared::progression::RARITY_B),
                _ => None,
            }
        });
    }

    /// Every loot flag at once (`Sim::with_args`): 1 as `deploy/server.args` runs the game, 0
    /// all off; `fewer` adds the ECON-BASE `--fewer-drops` candidate. The other setters still
    /// change single flags afterwards.
    #[no_mangle]
    pub extern "C" fn set_deployed(on: u32, fewer: u32) {
        let mut args: Vec<String> = if on != 0 { include_str!("../../../../deploy/server.args").split_whitespace().filter(|a| a.starts_with("--")).map(String::from).collect() } else { Vec::new() };
        if fewer != 0 {
            args.push("--fewer-drops".into());
        }
        let n = Sim::with_args(&args);
        with(|s| {
            (s.rarity, s.boss_redistribution, s.kill_ore, s.dungeon_coins, s.ut_homes, s.ut_rare, s.older, s.fewer, s.finale, s.eggs) = (n.rarity, n.boss_redistribution, n.kill_ore, n.dungeon_coins, n.ut_homes, n.ut_rare, n.older, n.fewer, n.finale, n.eggs);
            s.ut_blank = n.ut_blank;
        });
    }

    /// The ECON-BASE candidate (`--fewer-drops`): 0 off (live), 1 on.
    #[no_mangle]
    pub extern "C" fn set_fewer(on: u32) {
        with(|s| s.fewer = on != 0);
    }

    /// Found and event eggs by Formula D (`--egg-formula-d`, deployed): 0 the old formula, 1 D.
    #[no_mangle]
    pub extern "C" fn set_egg_d(on: u32) {
        with(|s| s.eggs.formula = if on != 0 { lw_shared::pet::EggFormula::D } else { lw_shared::pet::EggFormula::Live });
    }

    /// The REV-012 Abyss finale row (`--abyss-finale`): 0 off (live), 1 on.
    #[no_mangle]
    pub extern "C" fn set_finale(on: u32) {
        with(|s| s.finale = on != 0);
    }

    /// The REV-019 candidate (`--ut-rare`): 0 off (live), 1 on.
    #[no_mangle]
    pub extern "C" fn set_ut_rare(on: u32) {
        with(|s| s.ut_rare = on != 0);
    }

    /// The PC-02/PC-04 candidate (`--older-dungeon-loot`): 0 off (live), 1 on.
    #[no_mangle]
    pub extern "C" fn set_older(on: u32) {
        with(|s| s.older = on != 0);
    }

    /// The LOOT-011/014 candidate (`--ut-exclusive`): 0 off (live), 1 on.
    #[no_mangle]
    pub extern "C" fn set_ut_exclusive(on: u32) {
        with(|s| s.ut_blank = (on != 0).then(|| lw_kernel::sources::exclusive_candidates(&s.content)));
    }

    /// The Economy panel's data (`Sim::economy_json`).
    #[no_mangle]
    pub extern "C" fn economy() -> *const u8 {
        put(with(|s| s.economy_json(1500)))
    }

    /// Count realm bosses as lair elites (their `realm_elites` portal rolls). On by default.
    #[no_mangle]
    pub extern "C" fn set_elites(on: u32) {
        with(|s| s.elites = on != 0);
    }

    fn looter(class_id: u32, fortunate: i32, fortune_elixir: u32, soft: u32, forager: u32) -> Looter {
        let lucky = 100 + item::capped(item::Effect::Loot, fortunate.max(0)).max(0) as u32 + if fortune_elixir != 0 { item::LOOT_BOOST_PCT } else { 0 };
        Looter { class: class_id as u8, lucky, soft: soft != 0, forager }
    }

    /// The exact chances of a kill's top-level rolls (`Sim::exact_json`).
    #[no_mangle]
    pub extern "C" fn exact(place: u32, ring: u32, class_id: u32, fortunate: i32, fortune_elixir: u32, soft: u32, forager: u32) -> *const u8 {
        put(with(|s| s.exact_json(place as usize, ring as u8, looter(class_id, fortunate, fortune_elixir, soft, forager))))
    }

    /// `fortunate`: the Fortunate total over worn pieces (capped here as the game caps it).
    #[no_mangle]
    pub extern "C" fn run(place: u32, ring: u32, class_id: u32, fortunate: i32, fortune_elixir: u32, soft: u32, forager: u32, kills: u32, seed: u32) -> *const u8 {
        put(with(|s| {
            let who = looter(class_id, fortunate, fortune_elixir, soft, forager);
            s.run(place as usize, ring as u8, who, kills as u64, mix(seed as u64 ^ 0xD20C_A1C)).json(s)
        }))
    }
}

/// A gear finish in words.
fn quality_note(g: loot::GearFinish) -> String {
    let name = loot::QUALITIES.iter().find(|(_, q)| *q == g.q).map_or_else(|| format!("{:?} from {}", g.q.odds, g.q.least), |(n, _)| format!("{n} profile"));
    format!("{name}, enchantments {:?}", g.e)
}

/// A dungeon row's finish in words, for the exact-odds table.
fn finish_note(f: loot::Finish) -> String {
    match f {
        loot::Finish::Auto | loot::Finish::Plain => "plain item (Common, unenchanted)".into(),
        loot::Finish::Rolled(q, e) => format!("rarity rolled from {} by {:?}, enchantments {:?}", ["Common", "Uncommon", "Rare", "Legendary", "Divine"][q.least.min(4) as usize], q.odds, e),
        loot::Finish::Fixed(r, e) => format!("fixed rarity {}, enchantments {:?}", ["Common", "Uncommon", "Rare", "Legendary", "Divine"][r.min(4) as usize], e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The constants `one_kill` relies on still mean what they did when it was written.
    #[test]
    fn mirror_matches_constants() {
        assert_eq!(item::GEAR_DROP_PCT.len(), 20);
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
    /// Kill a monster in a real `World` and the same one in the calculator, with the monster's
    /// own key and tick: the bag must hold exactly what `one_kill` says, item for item, and
    /// the materials and portal must match. `who` is the killer, alone and far from others.
    fn kill_both(w: &mut lw_kernel::world::World, sim: &Sim, place: &Place, ring: u8, m: u32, who: u32, lucky: u32) -> (Vec<Gear>, Vec<Gear>, [u32; 3], [u32; 3], Option<u8>, Option<u8>) {
        use lw_kernel::world::Kind;
        let _ = Kind::Visitor;
        w.bags.clear();
        let portals_before = w.portals.len();
        let tick = w.tick;
        let key = w.cfg.seed ^ ((m as u64) << 8);
        w.monsters[m as usize].stun_until = u32::MAX;
        // One blow that kills: bosses' phases and shields only slow a real fight down.
        (w.monsters[m as usize].hp, w.monsters[m as usize].shield) = (1, 0);
        assert_eq!(w.monsters[m as usize].respawn_at, 0, "monster {m} is not up");
        w.monsters[m as usize].status = [0; 36];
        w.strike(m, who, i32::MAX / 4);
        assert!(w.monsters[m as usize].hp <= 0, "monster {m} did not die");
        let mut real: Vec<Gear> = Vec::new();
        let mut real_mats = [0u32; 3];
        for b in &w.bags {
            for &g in b.items.iter().filter(|&&g| g != 0) {
                match item::material_of(g) {
                    Some(k) => real_mats[k as usize] += item::stack_count(g),
                    None => real.push(g),
                }
            }
        }
        let real_portal = w.portals.get(portals_before).map(|p| p.dungeon);
        let looter = Looter { class: w.chars[who as usize].class, lucky, soft: w.chars[who as usize].soft, forager: 0 };
        let mut ours = Vec::new();
        let ex = sim.one_kill(place, ring, looter, key, tick, &mut ours);
        real.sort_unstable();
        ours.sort_unstable();
        (real, ours, real_mats, ex.mats, real_portal, ex.portal)
    }

    fn world() -> (lw_kernel::world::World, u32) {
        use lw_kernel::config::WorldConfig;
        use lw_kernel::world::{Kind, World};
        let content = std::sync::Arc::new(Content::shipped());
        let mut w = World::new(WorldConfig::for_seats(11, 16), content);
        let id = w.add_character(Kind::Visitor, 21, class::KNIGHT);
        w.set_online(id, true);
        (w, id)
    }

    /// Exact, kill for kill: every realm enemy and boss, rings 1 to 20, under every loot
    /// configuration (live and candidate).
    #[test]
    fn economy_json_is_the_game() {
        let s = Sim::new();
        let j = s.economy_json(50);
        assert!(j.starts_with("{\"dangers\":[{\"danger\":1,") && j.ends_with("}}"), "{}", &j[..200.min(j.len())]);
        // REV-012: the finale rows and the danger-20 rarity B row they are compared with.
        assert!(j.contains(&format!("\"own\":{:?}", lw_shared::progression::FINALE_OWN)));
        assert!(j.contains(&format!("\"b20\":{:?}", lw_shared::progression::RARITY_B.row(20))));
        assert_eq!(j.matches("\"danger\":").count(), 20);
        assert_eq!(j.matches("\"tier\":").count(), 11);
        assert!(j.contains(&format!("{:?}", lw_shared::progression::RARITY_P121A.row(20))));
        assert!(j.contains(&format!("{:?}", lw_shared::progression::CANDIDATE_ORE_H)));
    }

    #[test]
    fn exact_match_realm() {
        for cfg in loot::CONFIGS {
            exact_match_realm_in(cfg, None);
        }
        // S59: the rarity candidate, mirrored in `one_kill`.
        exact_match_realm_in(&loot::LIVE, Some(&lw_shared::progression::RARITY_P121A));
    }

    /// The deployed server's flags (`deploy/server.args`), plus `extra`.
    fn deployed_args(extra: &[&str]) -> Vec<String> {
        include_str!("../../../../deploy/server.args").split_whitespace().filter(|a| a.starts_with("--")).map(String::from).chain(extra.iter().map(|a| a.to_string())).collect()
    }

    /// The world's side of `Sim::with_args`: its economy flags and egg rules.
    fn deployed_world(w: &mut lw_kernel::world::World, sim: &Sim, args: &[String]) {
        w.econ_cfg = lw_shared::progression::EconConfig::from_args(args);
        w.egg_cfg = sim.eggs;
    }

    /// Exact, kill for kill, as deployed (`deploy/server.args`: rarity B with its boss table,
    /// boss redistribution, Formula D eggs with their families, kill ore, no pouches, ...) and
    /// with the ECON-BASE `--fewer-drops` candidate on top (REV-103).
    #[test]
    fn exact_match_realm_deployed() {
        for extra in [&[][..], &["--fewer-drops"][..]] {
            let args = deployed_args(extra);
            let mut sim = Sim::with_args(&args);
            sim.elites = false;
            exact_match_realm_sim(&loot::LIVE, sim, |w, s| deployed_world(w, s, &args), if extra.is_empty() { "deployed" } else { "deployed + fewer drops" });
        }
    }

    fn exact_match_realm_in(cfg: &'static loot::LootConfig, rarity: Option<&'static lw_shared::progression::RarityTable>) {
        let sim = {
            let mut s = Sim::new();
            s.elites = false; // spawned here, not guarding a lair
            s.cfg = cfg;
            s.rarity = rarity;
            s
        };
        exact_match_realm_sim(cfg, sim, |w, _| w.econ_cfg.rarity = rarity, if rarity.is_some() { "rarity table" } else { "" });
    }

    fn exact_match_realm_sim(cfg: &'static loot::LootConfig, sim: Sim, setup: impl Fn(&mut lw_kernel::world::World, &Sim), what: &str) {
        let (mut w, id) = world();
        w.loot = cfg;
        setup(&mut w, &sim);
        let at = lw_kernel::fx::V2::new(w.terrain.realm().x - lw_kernel::fx::tiles(8), w.terrain.realm().y);
        let (mut kills, mut items, mut portals) = (0, 0, 0);
        for (pi, p) in sim.places.iter().enumerate().filter(|(_, p)| p.realm) {
            for ring in 1..=MAX_TIER {
                for rep in 0..if p.boss { 6 } else { 3 } {
                    w.chars[id as usize].pos = at;
                    w.chars[id as usize].hp = w.chars[id as usize].max_hp();
                    let m = w.spawn_monster(p.kind, ring, lw_kernel::fx::V2::new(at.x + lw_kernel::fx::tiles(1), at.y));
                    let (real, ours, rm, om, rp, op) = kill_both(&mut w, &sim, p, ring, m, id, 100);
                    assert_eq!(real, ours, "{} (place {pi}) ring {ring} kill {rep}: items", p.label);
                    assert_eq!(rm, om, "{} ring {ring}: materials", p.label);
                    if rp.is_some() {
                        assert_eq!(rp, op, "{} ring {ring}: portal", p.label);
                    }
                    kills += 1;
                    items += real.len();
                    portals += rp.is_some() as u32;
                    w.step();
                }
            }
        }
        println!("{} {what}: {kills} realm kills matched exactly, {items} items, {portals} portals", cfg.id);
        assert!(kills > 1000 && items > 0);
    }

    /// Exact, kill for kill: the realm's own lair elites, where they stand, with their
    /// higher-dungeon portal rolls (`realm_elites`), as a Softcore character.
    #[test]
    fn exact_match_lair_elites() {
        for cfg in loot::CONFIGS {
            exact_match_lair_elites_in(cfg);
        }
    }

    fn exact_match_lair_elites_in(cfg: &'static loot::LootConfig) {
        let sim = Sim { cfg, ..Sim::new() };
        let (mut w, id) = world();
        w.loot = cfg;
        w.chars[id as usize].soft = true; // and the Softcore multipliers, kill for kill
        let elites: Vec<u32> = (0..w.monsters.len() as u32).filter(|&m| {
            let mm = &w.monsters[m as usize];
            mm.pocket == 255 && mm.camp != u32::MAX && w.content.monster(mm.kind).boss && mm.hp > 0 && mm.respawn_at == 0
        }).collect();
        let mut n = 0;
        for m in elites {
            let (kind, tier, pos) = (w.monsters[m as usize].kind, w.monsters[m as usize].tier, w.monsters[m as usize].pos);
            let Some(p) = sim.places.iter().find(|p| p.realm && p.kind == kind) else { continue };
            w.chars[id as usize].pos = lw_kernel::fx::V2::new(pos.x + lw_kernel::fx::tiles(1), pos.y);
            w.chars[id as usize].hp = w.chars[id as usize].max_hp();
            let (real, ours, rm, om, rp, op) = kill_both(&mut w, &sim, p, tier, m, id, 100);
            assert_eq!(real, ours, "elite {} ring {tier}: items", p.label);
            assert_eq!(rm, om, "elite {} ring {tier}: materials", p.label);
            if rp.is_some() {
                assert_eq!(rp, op, "elite {} ring {tier}: portal", p.label);
            }
            n += 1;
        }
        println!("{}: {n} lair elites matched exactly", cfg.id);
        assert!(n > 0, "no lair elites stood in the test world");
    }

    /// Exact, kill for kill: every dungeon's cast inside an opened dungeon (its own table,
    /// the Dungeon loot knob), with the Elixir of Fortune on.
    #[test]
    fn exact_match_dungeons() {
        for cfg in loot::CONFIGS {
            exact_match_dungeons_in(cfg);
        }
    }

    /// REV-019: with `--ut-rare` on both sides, every dungeon kill still matches.
    #[test]
    fn exact_match_dungeons_ut_rare() {
        exact_match_dungeons_with(&loot::LIVE, true, false);
    }

    /// PC-02: with `--older-dungeon-loot` (and `--ut-rare`, as live) on both sides, every
    /// dungeon kill still matches; and an Abyss stage boss gives its piece, the throne none.
    #[test]
    fn exact_match_dungeons_older() {
        exact_match_dungeons_with(&loot::LIVE, true, true);
        let sim = Sim { older: true, ..Sim::new() };
        let who = Looter { class: class::KNIGHT, lucky: 100, soft: false, forager: 0 };
        for (i, p) in sim.places.iter().enumerate().filter(|(_, p)| p.dungeon.is_some_and(|d| sim.content.dungeon(d).legendary) && p.boss) {
            let stage = sim.exact_json(i, 1, who).contains("stage piece");
            assert_eq!(stage, sim.content.dungeon(p.dungeon.unwrap()).boss == p.kind && !p.final_boss, "{}", p.label);
        }
    }

    fn exact_match_dungeons_in(cfg: &'static loot::LootConfig) {
        exact_match_dungeons_with(cfg, false, false);
    }

    /// Exact, kill for kill, in every ordinary dungeon as deployed, and with `--fewer-drops`.
    #[test]
    fn exact_match_dungeons_deployed() {
        for extra in [&[][..], &["--fewer-drops"][..]] {
            let args = deployed_args(extra);
            exact_match_dungeons_sim(&loot::LIVE, Sim::with_args(&args), |w, s| deployed_world(w, s, &args));
        }
    }

    fn exact_match_dungeons_with(cfg: &'static loot::LootConfig, ut_rare: bool, older: bool) {
        let sim = Sim { cfg, ut_rare, older, ..Sim::new() };
        exact_match_dungeons_sim(cfg, sim, |w, _| {
            w.econ_cfg.ut_rare = ut_rare;
            w.econ_cfg.older_dungeon_loot = older;
        });
    }

    fn exact_match_dungeons_sim(cfg: &'static loot::LootConfig, sim: Sim, setup: impl Fn(&mut lw_kernel::world::World, &Sim)) {
        let mut n = 0;
        for (d, dd) in sim.content.dungeons.iter().enumerate() {
            if dd.legendary {
                continue; // the Abyss opens only when a realm closes
            }
            let (mut w, id) = world();
            w.loot = cfg;
            setup(&mut w, &sim);
            w.chars[id as usize].luck = u32::MAX / 2;
            let at = lw_kernel::fx::V2::new(w.terrain.realm().x, w.terrain.realm().y);
            if !w.open_instance(d as u8, at, 600, 0) {
                continue;
            }
            let pocket = w.portals.last().map(|p| p.pocket).unwrap();
            let ms: Vec<u32> = (0..w.monsters.len() as u32).filter(|&m| w.monsters[m as usize].pocket == pocket && w.monsters[m as usize].hp > 0).collect();
            for m in ms {
                let kind = w.monsters[m as usize].kind;
                let kind = if w.monsters[m as usize].forms > 0 { w.monsters[m as usize].first_kind } else { kind };
                let Some(p) = sim.places.iter().find(|p| p.dungeon == Some(d as u8) && p.kind == kind) else { continue };
                assert_eq!(w.monsters[m as usize].tier, p.tier, "{}: tier", p.label);
                let pos = w.monsters[m as usize].pos;
                w.chars[id as usize].pos = lw_kernel::fx::V2::new(pos.x + lw_kernel::fx::tiles(1), pos.y);
                w.chars[id as usize].hp = w.chars[id as usize].max_hp();
                let (real, ours, rm, om, _, _) = kill_both(&mut w, &sim, p, 1, m, id, 100 + item::LOOT_BOOST_PCT);
                assert_eq!(real, ours, "{} in {}: items", p.label, dd.name);
                assert_eq!(rm, om, "{} in {}: materials", p.label, dd.name);
                n += 1;
            }
        }
        println!("{}: {n} dungeon kills matched exactly", cfg.id);
        assert!(n > 50);
    }

    /// The exact chances agree with a long run of the calculator.
    #[test]
    fn exact_agrees_with_runs() {
        let sim = Sim::new();
        let who = Looter { class: class::KNIGHT, lucky: 100, soft: false, forager: 0 };
        let Some(i) = sim.places.iter().position(|p| p.realm && !p.boss) else { return };
        let t = sim.run(i, 14, who, 200_000, 5);
        let gear: u64 = t.entries.iter().filter(|e| !e.tier.is_empty()).map(|e| e.count).sum();
        let exact = sim.exact_json(i, 14, who);
        let p = exact.split("\"roll\":\"gear piece\",\"p\":").nth(1).and_then(|r| r.split(',').next()).and_then(|v| v.parse::<f64>().ok()).expect("gear row");
        let rate = gear as f64 / 200_000.0;
        assert!((rate - p).abs() < 0.004, "gear a kill: runs {rate:.4}, exact {p:.4}");
    }
}
