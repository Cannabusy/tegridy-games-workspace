//! ECON-BASE (Austin's day-zero economy directive, 2026-12-18, section 2 point 6 "Reconcile
//! production chains"): every conversion the game offers, as data, under the live server's
//! economy flags (`deploy/server.args`). `tools/valuation/chains.py` prices the rows with a
//! price table and reports margins, dead conversions, free value and loops.
//!
//! ```text
//! LOTL_OUT=/tmp/day_zero_chains.tsv LOTL_PRICES_OUT=/tmp/day_zero_live_prices.csv \
//!   cargo test --release -p lw-kernel --test day_zero_chains -- --ignored --nocapture
//! ```
//!
//! One row per conversion, tab separated:
//! `op, station, output_key, output_rarity, output_qty, inputs, hours, notes, more_outputs`.
//! - Keys are `day_zero_loot.rs`'s: a gear design's registry key, `material-<k>` (0 Ditch Weed,
//!   1 Iron Ore, 2 Essence), anything else by its item name, coins as `gold`. One exception:
//!   every dungeon's key is named "Key", so a key goes by its registry key (`key-<dungeon>`).
//! - `inputs` and `more_outputs` are `key:qty;key:qty`; gear and eggs carry their rarity as
//!   `key@rarity:qty` (0 Common .. 4 Divine). A scrap gives several things: the first is the
//!   output columns, the rest are `more_outputs`.
//! - A row with no output key is a service: what it buys cannot be traded (a station tier, a
//!   reroll, a pet level, bank slots).
//! - `hours` is the station's own timer (an upgrade, the incubator), 0 for everything done at
//!   once. `notes` are `name=value; ...`: the tier, the station tier needed and, for bars and
//!   essence, `model_hours`: the hours `progression.rs` itself counts for the player who pays
//!   (`bar_hours`, `payer_essence_h`), catalysts and plans not counted.
//!
//! Every number comes from the function the kernel charges with (`EconConfig::forge_cost`,
//! `bench`, `station`, `blueprint`, `tool`, `scrap_back`, `workshop::BREWS` ...). The rows are then
//! run in a real `World` with exactly their inputs (`cross_check`): the station must take all of
//! them and leave exactly the outputs, so a row that misreads the code fails the test.
//!
//! `LOTL_PRICES_OUT` (optional) writes `key,rarity,value` for every thing the rows mention at
//! the live guide (`pricing::initial_guide`), so the tool can be tried before a new table exists.

use lw_kernel::config::WorldConfig;
use lw_kernel::item::{self, DefId, Gear, Mods};
use lw_kernel::pet;
use lw_kernel::progression::{self as prog, EconConfig};
use lw_kernel::town;
use lw_kernel::workshop::{self as ws, Workshop};
use lw_kernel::world::{Command, Kind, World};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::sync::Arc;

fn live_args() -> Vec<String> {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../deploy/server.args")).expect("deploy/server.args");
    let mut v: Vec<String> = text.lines().map(str::trim).filter(|l| l.starts_with("--")).map(String::from).collect();
    // Candidates on top of live, e.g. LOTL_EXTRA="--ut-forge-categories".
    v.extend(std::env::var("LOTL_EXTRA").unwrap_or_default().split_whitespace().map(String::from));
    v
}

/// The server's `egg_config` (crates/server/src/main.rs), which the kernel has no copy of: the
/// same flags read the same way.
fn egg_config(args: &[String]) -> pet::EggConfig {
    let rarity = |v: &str| v.parse::<u8>().ok().filter(|&n| (n as usize) < pet::RARITIES).or_else(|| pet::RARITY_NAMES.iter().position(|n| n.eq_ignore_ascii_case(v)).map(|n| n as u8)).expect("a rarity");
    let mut cfg = pet::EGG_LIVE;
    for a in args {
        if a == "--egg-formula-c" {
            cfg.formula = pet::EggFormula::C;
        } else if a == "--egg-formula-d" {
            cfg.formula = pet::EggFormula::D;
        } else if let Some(v) = a.strip_prefix("--egg-incubator-top=") {
            cfg.incubator_top = rarity(v);
        } else if let Some(v) = a.strip_prefix("--egg-guaranteed-top=") {
            cfg.guaranteed_top = rarity(v);
        } else if let Some(v) = a.strip_prefix("--egg-hatch-up=") {
            cfg.hatch_up = pet::HATCH_UPS.iter().find(|(n, _)| *n == v).map(|(_, h)| *h).expect("live, no-divine or off");
        }
    }
    cfg
}

/// Something a conversion takes or gives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Thing {
    Gold,
    /// Ditch Weed, Iron Ore, Essence.
    Mat(u8),
    /// A gear design at a rarity.
    Gear(DefId, u8),
    /// Any other item, by its plain code.
    Item(Gear),
    /// A pet egg of a rarity.
    Egg(u8),
}
use Thing::{Egg, Gold, Mat};

fn gear_code(d: DefId, rarity: u8) -> Gear {
    item::def_gear(d) | Mods { rarity, ..Mods::default() }.pack()
}

impl Thing {
    fn item(g: Gear) -> Thing {
        Thing::Item(item::gear_of(item::base(g)))
    }

    /// What an item code in a pack is.
    fn of(g: Gear) -> Thing {
        if let Some(k) = item::material_of(g) {
            return Mat(k);
        }
        let it = item::item(g).unwrap_or_else(|| panic!("no item {g:x}"));
        if let Some(r) = it.egg_rarity() {
            return Egg(r);
        }
        if it.slot <= item::RING {
            return Thing::Gear(item::def_id(g), it.mods.rarity);
        }
        Thing::item(g)
    }

    /// `day_zero_loot.rs`'s `thing_key`.
    fn key(self) -> String {
        match self {
            Gold => "gold".to_string(),
            Mat(k) => format!("material-{k}"),
            Thing::Gear(d, _) => item::def_key(d).expect("a gear design has a key"),
            // Every dungeon's key is named "Key": those go by their registry key (`key-<dungeon>`).
            Thing::Item(g) => match item::item(g) {
                Some(it) if it.slot == item::KEY => item::def_key(item::def_id(g)).expect("a key has a registry key"),
                Some(it) => it.name(),
                None => format!("code-{g:x}"),
            },
            Egg(r) => item::item(item::egg_item(r)).expect("an egg item").name(),
        }
    }

    /// The rarity the key goes with, for gear and eggs.
    fn rarity(self) -> Option<u8> {
        match self {
            Thing::Gear(_, r) | Egg(r) => Some(r),
            _ => None,
        }
    }

    /// `key` or `key@rarity`.
    fn text(self) -> String {
        match self.rarity() {
            Some(r) => format!("{}@{r}", self.key()),
            None => self.key(),
        }
    }

    /// The live guide of one (`pricing::initial_guide`): gear by its rarity's Market book, an
    /// egg by the egg book (`town::egg_code`), materials by their stackable code.
    fn guide(self, dungeons: &[lw_kernel::dungeon::DungeonDef]) -> i64 {
        let g = |code| lw_kernel::pricing::initial_guide(code, dungeons);
        match self {
            Gold => 1,
            Mat(k) => g(town::stackable(k as usize)),
            Thing::Gear(d, r) => g(town::listing(gear_code(d, r))),
            Thing::Item(code) => g(code),
            Egg(r) => g(town::egg_code(r)),
        }
    }
}

/// How `cross_check` runs a row in a world.
#[derive(Clone, Copy, Debug)]
enum Check {
    /// Not run: nothing a player's command reaches, or nothing a pack shows.
    None,
    /// A station job with every station at `tiers`, as `class`.
    Workshop { op: u8, a: u8, b: u8, class: u8, tiers: u8 },
    Shop(u64),
    EggBuy(u8),
    Vault,
}

struct Row {
    op: &'static str,
    station: &'static str,
    /// What comes out: the first is the output columns.
    outs: Vec<(Thing, u64)>,
    ins: Vec<(Thing, u64)>,
    secs: u32,
    notes: Vec<String>,
    /// A piece that must be worn for the job: the forge's input, the enchanting table's piece.
    wear: Option<Thing>,
    check: Check,
}

impl Row {
    fn new(op: &'static str, station: &'static str) -> Row {
        Row { op, station, outs: Vec::new(), ins: Vec::new(), secs: 0, notes: Vec::new(), wear: None, check: Check::None }
    }

    fn take(mut self, t: Thing, n: u64) -> Row {
        if n > 0 {
            self.ins.push((t, n));
        }
        self
    }

    fn give(mut self, t: Thing, n: u64) -> Row {
        if n > 0 {
            self.outs.push((t, n));
        }
        self
    }

    fn note(mut self, s: String) -> Row {
        self.notes.push(s);
        self
    }

    /// Herb, ore, essence and bars in.
    fn cost(self, cost: ws::Cost, bars: Option<(u8, u32)>) -> Row {
        let r = (0..3).fold(self, |r, k| r.take(Mat(k as u8), cost[k] as u64));
        match bars {
            Some((metal, n)) => r.take(Thing::item(item::ingot(metal, 1)), n as u64),
            None => r,
        }
    }
}

const STATION: [&str; ws::STATIONS] = ws::NAMES;

fn list(v: &[(Thing, u64)]) -> String {
    v.iter().map(|(t, n)| format!("{}:{n}", t.text())).collect::<Vec<_>>().join(";")
}

fn tier_label(g: Gear) -> String {
    item::item(g).map_or(String::new(), |it| it.tier_label())
}

/// The hours `progression.rs` counts for bars and essence paid by the player of `payer_tier`'s
/// gear (its own model: `bar_hours`, `payer_essence_h`), under the candidates that model is for.
fn model_hours(bars: Option<(u8, u32)>, essence: u32, essence_h: f64) -> String {
    let h = bars.map_or(0.0, |(m, n)| n as f64 * prog::bar_hours(m)) + essence as f64 / essence_h;
    format!("model_hours={h:.2}")
}

fn rows(content: &lw_kernel::content::Content, econ: &EconConfig, eggs: &pet::EggConfig) -> Vec<Row> {
    let mut out: Vec<Row> = Vec::new();
    let essence = Mat(2);
    let catalyst = Thing::item(item::resource(item::RES_CATALYST, 1));
    let modelled = econ.upgrade_bars && econ.recipes;
    let knight = lw_kernel::class::KNIGHT;
    let job = |op, a, b| Check::Workshop { op, a, b, class: knight, tiers: ws::MAX_TIER };

    // ---- Smelting: ore (and coal) into a bar ----------------------------------------------------
    for m in 0..item::METALS as u8 {
        let r = Row::new("smelt", STATION[ws::FORGE as usize])
            .take(Thing::of(item::ore(m, 1)), ws::SMELT_ORE as u64)
            .take(Thing::item(item::resource(item::RES_COAL, 1)), ws::smelt_coal(m) as u64)
            .give(Thing::item(item::ingot(m, 1)), 1)
            .note(format!("forge_tier={}", ws::metal_tier(m)));
        out.push(Row { check: job(ws::OP_SMELT, m, 1), ..r });
    }

    // ---- The workbench: a Common piece for the class that asks -----------------------------------
    // (tier asked, slot, design made) -> the classes it is made for.
    let mut bench: BTreeMap<(u8, u8, DefId), Vec<u8>> = BTreeMap::new();
    for tier in 0..=item::MAX_TIER {
        for slot in [item::WEAPON, item::ABILITY, item::ARMOR] {
            for &class in &lw_kernel::class::PLAYABLE {
                let made = ws::bench_item(class, slot, tier).expect("a worn slot");
                bench.entry((tier, slot, item::def_id(made))).or_default().push(class);
            }
        }
    }
    for (&(tier, slot, def), classes) in &bench {
        let made = item::item(item::def_gear(def)).expect("the piece");
        // An ability stops at T8: asked for T9 or T10 the bench makes the T8 and charges T8
        // (REV-103 fix 2; it used to charge the tier asked for).
        let (cost, bars) = econ.bench(made.tier.min(tier));
        let over = made.tier != tier;
        let names: Vec<&str> = classes.iter().map(|&c| lw_kernel::class::class(c).name).collect();
        let bench_tier = (1..=ws::MAX_TIER).find(|&t| ws::bench_cap(t) >= tier).unwrap_or(ws::MAX_TIER);
        let mut r = Row::new(if over { "bench_overtier" } else { "bench" }, STATION[ws::BENCH as usize])
            .cost(cost, bars)
            .give(Thing::Gear(def, 0), 1)
            .note(format!("tier={}", made.tier_label()))
            .note(format!("bench_tier={bench_tier}"))
            .note(format!("classes={}", names.join("|")));
        if over {
            r = r.note(format!("asked=T{tier}: makes and charges the {}", made.tier_label()));
        }
        if modelled {
            r = r.note(model_hours(bars, cost[2], prog::payer_essence_h(tier)));
        }
        out.push(Row { check: Check::Workshop { op: ws::OP_CRAFT, a: slot, b: tier, class: classes[0], tiers: ws::MAX_TIER }, ..r });
    }

    // ---- Every gear design: each forge step, and scrapping at each rarity ------------------------
    let gear: Vec<DefId> = item::all_defs().into_iter().filter(|&d| item::item(item::def_gear(d)).is_some_and(|it| it.slot <= item::RING)).collect();
    {
        let keys: BTreeSet<String> = gear.iter().map(|&d| Thing::Gear(d, 0).key()).collect();
        assert_eq!(keys.len(), gear.len(), "every gear design has its own key");
    }
    for &d in &gear {
        let it = item::item(item::def_gear(d)).expect("gear");
        for to in 1..=item::MAX_RARITY {
            let from = gear_code(d, to - 1);
            let (went, cost, bars) = econ.forge_cost(from, ws::MAX_TIER).expect("a tier 3 forge raises every rarity");
            assert_eq!(went, to);
            let mut r = Row::new("forge", STATION[ws::FORGE as usize])
                .take(Thing::Gear(d, to - 1), 1)
                .cost(cost, bars)
                .take(catalyst, econ.forge_catalysts(from) as u64)
                .give(Thing::Gear(d, to), 1)
                .note(format!("tier={}", it.tier_label()))
                .note(format!("forge_tier={}", ws::forge_tier_for(to)));
            if modelled {
                r = r.note(model_hours(bars, cost[2], prog::payer_essence_h(it.tier)));
            }
            out.push(Row { wear: Some(Thing::Gear(d, to - 1)), check: job(ws::OP_FORGE, it.slot, 0), ..r });
        }
    }
    for &d in &gear {
        let it = item::item(item::def_gear(d)).expect("gear");
        for rarity in 0..=item::MAX_RARITY {
            let (back, bars) = econ.scrap_back(gear_code(d, rarity), &content.blueprints).expect("gear scraps");
            let mut r = Row::new("scrap", STATION[ws::FORGE as usize]).take(Thing::Gear(d, rarity), 1);
            for (metal, n) in bars.into_iter().flatten() {
                r = r.give(Thing::item(item::ingot(metal, 1)), n as u64);
            }
            for k in [2, 1, 0] {
                r = r.give(Mat(k as u8), back[k] as u64);
            }
            let from = if content.blueprints.iter().any(|b| b.def == d && econ.blueprint_on(b)) { "blueprint" } else { "bench" };
            r = r.note(format!("tier={}", it.tier_label())).note(format!("recipe={from}"));
            // The piece is the first thing put in the pack: slot 0.
            out.push(Row { check: job(ws::OP_SCRAP, 0, 0), ..r });
        }
    }

    // ---- Blueprints: an Untiered piece from bars, essence, a component and (`--ut-rare`) its plan --
    for (n, bp) in content.blueprints.iter().enumerate().filter(|(_, bp)| econ.blueprint_on(bp)) {
        let (ingots, ess) = econ.blueprint(bp);
        let plan = item::plan(n as u8).map(Thing::item);
        let used_up = plan.filter(|_| econ.blueprint_takes_plan());
        let boss = &content.monster(bp.boss).name;
        let mut r = Row::new("blueprint", STATION[ws::FORGE as usize]).take(Thing::item(item::ingot(bp.metal, 1)), ingots as u64).take(essence, ess as u64);
        if let Some(c) = bp.component {
            r = r.take(Thing::Gear(c, 0), 1).note("component=any rarity, priced as Common".to_string());
        }
        if let Some(p) = used_up {
            r = r.take(p, 1).note("known=holding the plan, which is used up; no kills needed".to_string());
        } else if bp.plan_only() {
            r = r.note("known=only by reading its plan once".to_string());
        } else {
            r = r.note(format!("known={} kills of {boss}{}", bp.kills, if plan.is_some() { ", or by reading its plan once" } else { "" }));
        }
        r = r.give(Thing::Gear(bp.def, 0), 1).note("tier=UT".to_string()).note(format!("forge_tier={}", bp.tier));
        if modelled {
            r = r.note(model_hours(Some((bp.metal, ingots)), ess, prog::payer_essence_h(item::MAX_TIER)));
        }
        out.push(Row { check: job(ws::OP_BLUEPRINT, n as u8, 0), ..r });
        // Without `--ut-rare` a plan is read once and gone: the account then knows the blueprint.
        if let (Some(p), None) = (plan, used_up) {
            out.push(Row::new("plan_read", "anywhere").take(p, 1).note(format!("teaches={}", Thing::Gear(bp.def, 0).key())));
        }
    }

    // ---- Station tiers -----------------------------------------------------------------------------
    for station in 0..ws::STATIONS as u8 {
        for to in 2..=ws::MAX_TIER {
            let (cost, bars) = econ.station(station, to);
            let mut r = Row::new("station_upgrade", STATION[station as usize]).cost(cost, bars).note(format!("to_tier={to}")).note(format!("secs={}", ws::upgrade_secs(to)));
            r.secs = ws::upgrade_secs(to);
            r = r.note(match station {
                ws::FORGE => format!("unlocks=forge to {}, smelt {}", item::RARITY_NAMES[ws::forge_cap(to) as usize], (0..item::METALS as u8).filter(|&m| ws::metal_tier(m) == to).map(|m| item::METAL_NAMES[m as usize]).collect::<Vec<_>>().join("|")),
                ws::BENCH => format!("unlocks=bench to T{}", ws::bench_cap(to)),
                ws::ENCHANT => "unlocks=better enchantment grades".to_string(),
                _ => format!("unlocks={}", ws::BREWS.iter().filter(|b| b.tier == to).map(|b| item::POTION_NAMES[b.kind as usize]).chain(ws::COOKS.iter().filter(|c| c.tier == to).map(|c| item::FOODS[c.food as usize].name)).collect::<Vec<_>>().join("|")),
            });
            if modelled {
                r = r.note(model_hours(bars, cost[2], prog::essence_h(prog::STATION_PAYER_RING[(to - 2) as usize], prog::PAYER_KILLS_H)));
            }
            out.push(Row { check: Check::Workshop { op: ws::OP_UPGRADE, a: station, b: 0, class: knight, tiers: to - 1 }, ..r });
        }
    }

    // ---- The alchemy table: potions and food ---------------------------------------------------------
    for (n, b) in ws::BREWS.iter().enumerate() {
        let r = Row::new("brew", STATION[ws::ALCHEMY as usize]).cost([b.herbs, 0, b.essence], None).give(Thing::item(item::consumable(b.kind)), 1).note(format!("alchemy_tier={}", b.tier));
        out.push(Row { check: job(ws::OP_BREW, n as u8, 1), ..r });
    }
    for (n, c) in ws::COOKS.iter().enumerate() {
        let mut r = Row::new("cook", STATION[ws::ALCHEMY as usize]);
        for (kind, each) in c.takes() {
            r = r.take(Thing::item(item::resource(kind, 1)), each as u64);
        }
        let r = r.cost([c.herbs, 0, c.essence], None).give(Thing::item(item::food(c.food, 1)), 1).note(format!("alchemy_tier={}", c.tier)).note(format!("food={}", item::FOODS[c.food as usize].label()));
        out.push(Row { check: job(ws::OP_COOK, n as u8, 1), ..r });
    }

    // ---- Gathering tools, at the workbench -------------------------------------------------------------
    for kind in [item::PICKAXE, item::ROD] {
        for tier in 0..item::TOOL_TIERS {
            let (cost, bars) = econ.tool(kind, tier);
            let r = Row::new("tool", STATION[ws::BENCH as usize]).cost(cost, bars).give(Thing::item(item::tool(kind, tier)), 1).note(format!("bench_tier={}", ws::metal_tier(tier)));
            out.push(Row { check: job(ws::OP_TOOL, kind, tier), ..r });
        }
    }

    // ---- The enchanting table: a reroll of a worn piece (Uncommon or better), by its tier --------------
    let mut by_tier: BTreeMap<u8, DefId> = BTreeMap::new();
    for &d in &gear {
        by_tier.entry(item::item(item::def_gear(d)).expect("gear").tier).or_insert(d);
    }
    for (&tier, &d) in &by_tier {
        let it = item::item(item::def_gear(d)).expect("gear");
        let r = Row::new("enchant_gold", STATION[ws::ENCHANT as usize]).take(Gold, ws::enchant_gold(tier) as u64).note(format!("tier={}", it.tier_label())).note("rerolls=the worn piece's enchantments; any rarity from Uncommon".to_string());
        out.push(Row { wear: Some(Thing::Gear(d, 1)), check: job(ws::OP_ENCHANT, it.slot, 0), ..r });
        for rarity in 1..=item::MAX_RARITY {
            let r = Row::new("enchant_essence", STATION[ws::ENCHANT as usize]).take(essence, ws::enchant_essence(tier, rarity) as u64).note(format!("tier={}", it.tier_label())).note(format!("rarity={rarity}"));
            out.push(Row { wear: Some(Thing::Gear(d, rarity)), check: job(ws::OP_ENCHANT, it.slot, 1), ..r });
        }
    }

    // ---- The Pocket Dim shop: gold in, never out (it buys nothing) ---------------------------------------
    for code in town::shop_catalogue(&content.dungeons) {
        let cost = town::shop_cost(code, &content.dungeons).expect("the shop prices what it lists");
        let thing = if code == town::stackable(3) { Thing::item(item::consumable(0)) } else { Thing::of(code) };
        let mut r = Row::new("shop_buy", "Shop").take(Gold, cost as u64).give(thing, 1);
        if let Some(d) = item::item(code).filter(|it| code & town::STACKABLE == 0 && it.slot == item::KEY).and_then(|it| content.dungeons.get(it.kind as usize)) {
            r = r.note(format!("dungeon={}", d.id)).note(format!("danger={}", d.danger.max(d.tier)));
        }
        if let Thing::Gear(..) = thing {
            r = r.note(format!("tier={}", tier_label(code)));
            // `town::shop_cost`: twice the plain worth, rounded up to 100. `chains.py --shop-reprice`
            // reads this to follow a new price table.
            if cost == (thing.guide(&content.dungeons) * 2 + 99) / 100 * 100 {
                r = r.note("gold=2x_out".to_string());
            }
        }
        out.push(Row { check: Check::Shop(code), ..r });
    }

    // ---- Pets: eggs bought and hatched, levels and rerolls ---------------------------------------------
    let hatch_up = pet::HATCH_UPS.iter().find(|(_, h)| *h == eggs.hatch_up).map_or("?", |(n, _)| n);
    for r in 0..pet::RARITIES as u8 {
        if eggs.sells(r) {
            out.push(Row { check: Check::EggBuy(r), ..Row::new("egg_buy", "Pet Sitter").take(Gold, pet::EGG_PRICE[r as usize] as u64).give(Egg(r), 1) });
        }
        // Which rarities it can hatch at under the live rule (`pet::hatched_rarity`, every roll in twelve).
        let hatches: BTreeSet<u8> = (0..12u64).map(|x| pet::hatched_rarity(r, x, eggs.hatch_up)).collect();
        let mut row = Row::new("egg_hatch", "Incubator").take(Egg(r), 1).note(format!("secs={}", pet::HATCH_SECS)).note(format!("pet_rarity={}", hatches.iter().map(|&h| pet::RARITY_NAMES[h as usize]).collect::<Vec<_>>().join("|"))).note(format!("hatch_up={hatch_up}")).note("a pet cannot be traded".to_string());
        row.secs = pet::HATCH_SECS;
        out.push(row);
    }
    for r in 0..pet::RARITIES as u8 {
        for level in 1..pet::MAX_LEVEL {
            out.push(Row::new("pet_level", "Pet Sitter").take(Gold, pet::upgrade_price(r, level) as u64).note(format!("pet_rarity={}", pet::RARITY_NAMES[r as usize])).note(format!("level={level} to {}", level + 1)));
        }
        out.push(Row::new("pet_reroll", "Pet Sitter").take(Gold, pet::reroll_price(r) as u64).note(format!("pet_rarity={}", pet::RARITY_NAMES[r as usize])));
    }

    // ---- The bank, and things used from the pack that turn into something ---------------------------
    out.push(Row { check: Check::Vault, ..Row::new("vault_upgrade", "Bank").take(Gold, town::VAULT_UPGRADE_PRICE as u64).note(format!("gives={} bank slots, to {} at most", town::VAULT_STEP, town::VAULT_MAX)) });
    out.push(Row::new("use_bank_expansion", "anywhere").take(Thing::Item(item::BANK_EXPANSION as Gear), 1).note(format!("gives={} bank slots, to {} at most", town::VAULT_STEP, town::VAULT_MAX)));
    out.push(
        Row::new("open_pouch", "anywhere")
            .take(Thing::Item(item::GOLD_POUCH as Gear), 1)
            .give(Gold, ((item::GOLD_POUCH_MIN + item::GOLD_POUCH_MAX) / 2) as u64)
            .note(format!("gold={} to {}, even odds; the output is the mean", item::GOLD_POUCH_MIN, item::GOLD_POUCH_MAX))
            .note(if econ.dungeon_coins { "pouches no longer drop (--dungeon-coins); ones already owned still open".to_string() } else { "drops from kills".to_string() }),
    );

    // ---- The old town commands (`Command::Craft`, `Command::Upgrade`): only residents send them ------
    let residents = "residents only: the server passes no player message to this command";
    out.push(Row::new("resident_brew", "Town").take(Mat(0), lw_kernel::config::HERBS_PER_POTION as u64).give(Thing::item(item::consumable(0)), 1).note(residents.to_string()));
    for w in 0..lw_kernel::config::MAX_WEAPON {
        let (ore, ess, fee) = lw_kernel::config::upgrade_cost(w);
        out.push(Row::new("resident_smith", "Town").take(Mat(1), ore as u64).take(essence, ess as u64).take(Gold, fee as u64).note(format!("worn weapon T{w} to T{}, armour to at least T{}", w + 1, w + 1)).note(residents.to_string()));
    }
    out
}

// ---- Running a row in a world -------------------------------------------------------------------

/// Everything a character holds that a row can name: the pack, the quick slots, its gold, and
/// the worn piece in `worn` if a slot is given.
fn holdings(w: &World, id: u32, worn: Option<u8>) -> BTreeMap<Thing, u64> {
    let c = &w.chars[id as usize];
    let mut h: BTreeMap<Thing, u64> = BTreeMap::new();
    for &g in c.pack.iter().filter(|&&g| g != 0) {
        match item::coins_of(g) {
            Some(n) => *h.entry(Gold).or_default() += n as u64,
            None => *h.entry(Thing::of(g)).or_default() += item::stack_count(g).max(1) as u64,
        }
    }
    for q in c.quick.iter().filter(|q| q.1 > 0) {
        *h.entry(Thing::item(item::consumable(q.0))).or_default() += q.1 as u64;
    }
    if c.bank > 0 {
        *h.entry(Gold).or_default() += c.bank as u64;
    }
    if let Some(g) = worn.map(|s| c.equip[s as usize]).filter(|&g| g != 0) {
        *h.entry(Thing::of(g)).or_default() += 1;
    }
    h
}

fn put(w: &mut World, id: u32, t: Thing, n: u64) {
    let c = &mut w.chars[id as usize];
    let mut free = |g: Gear| {
        let slot = c.pack.iter().position(|&x| x == 0).expect("room in the pack");
        c.pack[slot] = g;
    };
    match t {
        Gold => c.bank += n as i64,
        Mat(k) => assert_eq!(c.give_stock(k as usize, n as u32), n as u32, "room for the material"),
        Thing::Gear(d, r) => (0..n).for_each(|_| free(gear_code(d, r))),
        Egg(r) => (0..n).for_each(|_| free(item::egg_item(r))),
        Thing::Item(g) if item::bank_stack(g).is_some() => assert_eq!(item::stack_id_into(&mut c.pack, item::base(g), n as u32), n as u32, "room for the stack"),
        Thing::Item(g) => (0..n).for_each(|_| free(g)),
    }
}

/// Run every row that has a check with exactly its inputs: the game must take all of them and
/// leave exactly its outputs. Returns how many rows were run.
fn cross_check(rows: &[Row], econ: EconConfig, eggs: pet::EggConfig) -> usize {
    let content = Arc::new(lw_kernel::content::Content::shipped());
    let mut w = World::new(WorldConfig::for_seats(0xC4A1, 16), content.clone());
    w.econ_cfg = econ;
    w.egg_cfg = eggs;
    let id = w.add_character(Kind::Visitor, 21, lw_kernel::class::KNIGHT);
    w.set_online(id, true);
    let i = id as usize;
    let mut run = 0;
    for (n, row) in rows.iter().enumerate() {
        if matches!(row.check, Check::None) {
            continue;
        }
        let what = format!("row {n} {} -> {} from {}", row.op, list(&row.outs), list(&row.ins));
        let tiers = if let Check::Workshop { tiers, .. } = row.check { tiers } else { 1 };
        {
            let c = &mut w.chars[i];
            (c.pack, c.equip, c.quick, c.bank) = ([0; item::PACK_SLOTS], [0; item::EQUIP_SLOTS], Default::default(), 0);
            c.inv = Default::default();
        }
        w.restore_workshop(id, Workshop { tiers: [tiers; ws::STATIONS], ..Workshop::default() }, 0);
        let worn = row.wear.map(|t| {
            let Thing::Gear(d, r) = t else { panic!("{what}: only gear is worn") };
            let slot = item::item(item::def_gear(d)).expect("gear").slot;
            w.chars[i].equip[slot as usize] = gear_code(d, r);
            slot
        });
        for &(t, q) in &row.ins {
            if Some(t) != row.wear {
                put(&mut w, id, t, q);
            }
        }
        // A blueprint that takes no plan is known by its kills.
        if let Check::Workshop { op: ws::OP_BLUEPRINT, a, .. } = row.check {
            let bp = &content.blueprints[a as usize];
            let mut l = lw_kernel::legacy::Legacy::default();
            l.bosses.insert(bp.boss, bp.kills as u32);
            if bp.plan_only() && !econ.blueprint_takes_plan() {
                l.plans.insert(bp.def);
            }
            w.restore_legacy(id, l);
        }
        let mut want: BTreeMap<Thing, u64> = BTreeMap::new();
        for &(t, q) in &row.outs {
            *want.entry(t).or_default() += q;
        }
        if let Some(t) = row.wear.filter(|t| !row.ins.iter().any(|x| x.0 == *t)) {
            *want.entry(t).or_default() += 1;
        }
        match row.check {
            Check::Workshop { op, a, b, class, .. } => {
                let station = match op {
                    ws::OP_UPGRADE => a,
                    ws::OP_ENCHANT => ws::ENCHANT,
                    ws::OP_CRAFT | ws::OP_TOOL => ws::BENCH,
                    ws::OP_BREW | ws::OP_COOK => ws::ALCHEMY,
                    _ => ws::FORGE,
                };
                w.chars[i].class = class;
                w.chars[i].pos = ws::spot(&w.terrain, station);
                // One short of any input, the station does nothing at all.
                if let Some(&(t, _)) = row.ins.iter().find(|x| Some(x.0) != row.wear) {
                    let before = holdings(&w, id, worn);
                    let mut c = w.chars[i];
                    match t {
                        Gold => c.bank -= 1,
                        Mat(k) => assert_eq!(c.take_stock(k as usize, 1), 1),
                        Thing::Item(g) if item::bank_stack(g).is_some() => assert_eq!(item::id_out(&mut c.pack, item::base(g), 1), 1),
                        _ => {
                            let code = c.pack.iter().position(|&g| g != 0 && Thing::of(g) == t).expect("the input is in the pack");
                            c.pack[code] = 0;
                        }
                    }
                    let full = std::mem::replace(&mut w.chars[i], c);
                    let short = holdings(&w, id, worn);
                    w.command(id, Command::Workshop { op, a, b });
                    w.step();
                    assert_eq!(holdings(&w, id, worn), short, "{what}: one {} short, nothing happens", t.text());
                    assert_eq!(w.workshop(id).upgrading, None, "{what}: one short, no upgrade");
                    w.chars[i] = full;
                    assert_eq!(holdings(&w, id, worn), before);
                }
                w.command(id, Command::Workshop { op, a, b });
                w.step();
                if op == ws::OP_UPGRADE {
                    assert_eq!(w.workshop(id).upgrading, Some(a), "{what}: the upgrade starts");
                    // One tick of the timer has run.
                    assert!(w.workshop_secs(id) == row.secs || w.workshop_secs(id) + 1 == row.secs, "{what}: {} s", w.workshop_secs(id));
                }
            }
            Check::Shop(code) => {
                w.chars[i].pos = w.town;
                w.command(id, Command::ShopBuy { code, qty: 1 });
                w.step();
            }
            Check::EggBuy(r) => {
                w.chars[i].pos = pet::sitter(&w.terrain);
                let had = w.pet_book(id).map_or(0, |b| b.eggs.iter().filter(|e| e.rarity == r).count());
                w.command(id, Command::Pet { op: lw_kernel::world::pets::PET_BUY, arg: r });
                w.step();
                assert_eq!(w.pet_book(id).map_or(0, |b| b.eggs.iter().filter(|e| e.rarity == r).count()), had + 1, "{what}: the egg is in the basket");
                want.clear();
            }
            Check::Vault => {
                w.chars[i].pos = w.town;
                let had = w.vaults[i].len();
                w.command(id, Command::VaultUpgrade);
                w.step();
                assert_eq!(w.vaults[i].len(), had + town::VAULT_STEP, "{what}: the bank grew");
            }
            Check::None => unreachable!(),
        }
        assert_eq!(holdings(&w, id, worn), want, "{what}: exactly the outputs are left");
        run += 1;
    }
    run
}

fn csv(s: &str) -> String {
    if s.contains([',', '"', '\n']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.to_string() }
}

#[test]
#[ignore]
fn day_zero_chains() {
    let path = std::env::var("LOTL_OUT").unwrap_or_else(|_| "/tmp/day_zero_chains.tsv".into());
    let args = live_args();
    let econ = EconConfig::from_args(&args);
    let eggs = egg_config(&args);
    // The pack's names, values and plans are loaded with the content, as a server does.
    let content = lw_kernel::content::Content::shipped();
    eprintln!("flags: {}", econ.describe());
    eprintln!("eggs: {}", eggs.describe());

    let rows = rows(&content, &econ, &eggs);
    let mut out = String::from("op\tstation\toutput_key\toutput_rarity\toutput_qty\tinputs\thours\tnotes\tmore_outputs\n");
    let mut things: BTreeSet<Thing> = BTreeSet::new();
    let mut by_op: BTreeMap<&str, usize> = BTreeMap::new();
    for r in &rows {
        for &(t, _) in r.ins.iter().chain(&r.outs) {
            let key = t.key();
            assert!(!key.is_empty() && !key.contains(['\t', '\n', ';', '@']), "a key the row format cannot hold: {key:?}");
            things.insert(t);
        }
        let (key, rarity, qty) = match r.outs.first() {
            Some(&(t, q)) => (t.key(), t.rarity().map_or(String::new(), |r| r.to_string()), q),
            None => (String::new(), String::new(), 0),
        };
        let hours = if r.secs == 0 { "0".to_string() } else { format!("{:.4}", r.secs as f64 / 3600.0) };
        let _ = writeln!(out, "{}\t{}\t{key}\t{rarity}\t{qty}\t{}\t{hours}\t{}\t{}", r.op, r.station, list(&r.ins), r.notes.join("; "), list(r.outs.get(1..).unwrap_or(&[])));
        *by_op.entry(r.op).or_default() += 1;
    }
    std::fs::write(&path, out).unwrap();
    let names: BTreeSet<String> = things.iter().map(|t| t.text()).collect();
    assert_eq!(names.len(), things.len(), "no two things share a key and rarity");

    if let Ok(p) = std::env::var("LOTL_PRICES_OUT") {
        let mut prices = String::from("key,rarity,value\n");
        for t in &things {
            let _ = writeln!(prices, "{},{},{}", csv(&t.key()), t.rarity().map_or(String::new(), |r| r.to_string()), t.guide(&content.dungeons));
        }
        std::fs::write(&p, prices).unwrap();
        eprintln!("wrote {p}: {} things at the live guide", things.len());
    }

    let run = cross_check(&rows, econ, eggs);
    eprintln!("wrote {path}: {} conversions, {run} of them run in a world with exactly their inputs", rows.len());
    for (op, n) in &by_op {
        eprintln!("  {op}\t{n}");
    }
}
