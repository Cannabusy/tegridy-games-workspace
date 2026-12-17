//! The Untiered source register (Austin, "Protocol 107 Completion Review" §4, 2026-12-15).
//!
//! For every Untiered design (`item::UT_ITEMS`, and any added later) it lists its acquisition
//! class (`acquisition::class_of`) and every way it can be obtained today, each with its exact
//! chance where one can be worked out from the code's own constants and the content pack:
//!
//! - the **general Untiered pool** (`item::drop_untiered`): world event bosses
//!   (`UT_EVENT_ODDS`, twice as often in a holiday season) and the Abyss's last boss
//!   (`UT_FINAL_ODDS`, for the killer and for everyone else in its room);
//! - **dungeon table rows** (`DungeonDef::loot`), straight or through a content pool;
//! - **content pools** rolled out in the realm (`Content::pool_rolls`);
//! - **Forge recipes** (`Content::blueprints`), learnt from kills or from a plan, with where
//!   the plan drops;
//! - the **shop**, the **battle pass** and the **login calendar** (none gives an Untiered item
//!   today, but each is checked, so one that starts to is listed).
//!
//! Nothing here rolls or changes anything: it reads. `docs/untiered-source-register.md` is its
//! output (`register_markdown`), and the audit package carries the same rows as CSV and JSON.
//! A test (`kernel/tests/source_register.rs`) fails when the document is out of date, with the
//! command that writes it again.

use crate::content::Content;
use crate::item::{self, DefId};
use lw_shared::acquisition::{self, Acq};
use lw_shared::class;
use std::collections::BTreeSet;
use std::fmt::Write as _;

/// One way to obtain an item.
#[derive(Clone, Debug)]
pub struct Source {
    /// general pool, dungeon table, content pool, recipe, shop, battle pass, calendar.
    pub kind: &'static str,
    /// Where: the enemy, dungeon, event or recipe, in words.
    pub place: String,
    /// The exact chance per `unit`, where one can be worked out.
    pub chance: Option<f64>,
    pub unit: &'static str,
    pub note: String,
}

/// One Untiered design's row of the register.
#[derive(Clone, Debug)]
pub struct Row {
    pub def: DefId,
    pub key: String,
    pub name: String,
    pub slot: &'static str,
    pub set: Option<String>,
    pub class: Acq,
    /// Assigned by intent (`acquisition::ASSIGNED`) rather than derived.
    pub assigned: bool,
    pub signature: bool,
    /// Its share of every general-pool Untiered drop, over a killer of every playable class
    /// equally likely, before the six signature uniques left the pool (2026-12-15) and now.
    pub share_before: f64,
    pub share_now: f64,
    /// The highest per-drop share for any one looter class, now.
    pub share_best_class: f64,
    pub sources: Vec<Source>,
    /// A proposed class where today's looks accidental, and why (a proposal only).
    pub flag: Option<(Acq, String)>,
}

/// How often a general-pool Untiered item drops at all, per looter per kill.
pub fn general_pool_odds() -> [(&'static str, f64); 4] {
    [
        ("world event boss kill", 1.0 / item::UT_EVENT_ODDS as f64),
        ("world event boss kill in a holiday season", 1.0 / (item::UT_EVENT_ODDS / 2) as f64),
        ("the Abyss's last boss, its killer", 1.0 / item::UT_FINAL_ODDS as f64),
        ("the Abyss's last boss, each other player in its room", 1.0 / item::UT_FINAL_ODDS as f64),
    ]
}

/// Each design's share of the general pool's drops, for one looter class `looter`: the
/// looter's own class 3 times in 5, else any playable class (`item::drop_untiered`), uniform
/// within that class's pool (`pool_of`).
fn shares_for(looter: u8, pool_of: &dyn Fn(u8) -> Vec<item::Gear>) -> std::collections::BTreeMap<DefId, f64> {
    let classes = class::PLAYABLE;
    let mut m = std::collections::BTreeMap::new();
    for (k, w) in classes.iter().map(|&k| (k, 0.4 / classes.len() as f64)).chain([(looter, 0.6)]) {
        let pool = pool_of(k);
        for g in &pool {
            *m.entry(item::def_id(*g)).or_insert(0.0) += w / pool.len() as f64;
        }
    }
    m
}

/// Each design's share of the general pool's drops, over a looter of every playable class
/// equally likely, under `pool_of`.
pub fn general_shares(pool_of: &dyn Fn(u8) -> Vec<item::Gear>) -> std::collections::BTreeMap<DefId, f64> {
    let classes = class::PLAYABLE;
    let mut m = std::collections::BTreeMap::new();
    for &looter in classes.iter() {
        for (d, s) in shares_for(looter, pool_of) {
            *m.entry(d).or_insert(0.0) += s / classes.len() as f64;
        }
    }
    m
}

/// The general pool before the six signature uniques left it (2026-12-15): every Untiered
/// item a class could wear, once each (`item::ut_for`).
pub fn pool_before(k: u8) -> Vec<item::Gear> {
    item::ut_for(k)
}

pub fn pool_now(k: u8) -> Vec<item::Gear> {
    item::ut_pool(k).into_iter().map(|e| e.0).collect()
}

fn name_of(d: DefId) -> String {
    item::item(item::def_gear(d)).map_or_else(|| format!("#{d}"), |it| it.name())
}

fn enemy(c: &Content, k: u16) -> String {
    c.monster(k).name.clone()
}

/// The register: every Untiered design, in `UT_ITEMS` order.
pub fn untiered_register(c: &Content) -> Vec<Row> {
    let general: BTreeSet<DefId> = acquisition::general_pool();
    let retired: Vec<DefId> = item::retired_defs();
    let before = general_shares(&pool_before);
    let now = general_shares(&pool_now);
    let best: std::collections::BTreeMap<DefId, f64> = {
        let mut m = std::collections::BTreeMap::new();
        for &k in class::PLAYABLE.iter() {
            for (d, s) in shares_for(k, &pool_now) {
                let e = m.entry(d).or_insert(0.0f64);
                *e = e.max(s);
            }
        }
        m
    };
    let mut rows = Vec::new();
    for def in acquisition::untiered_defs() {
        let Some(it) = item::item(item::def_gear(def)) else { continue };
        let mut sources = Vec::new();
        if general.contains(&def) {
            let s = now.get(&def).copied().unwrap_or(0.0);
            for (what, p) in general_pool_odds() {
                sources.push(Source { kind: "general pool", place: what.to_string(), chance: Some(p * s), unit: "per kill (mean over looter classes)", note: format!("1 in {:.0} Untiered drops; best looter class 1 in {:.0}", 1.0 / s, 1.0 / best.get(&def).copied().unwrap_or(s).max(1e-12)) });
            }
        }
        for (dn, d) in c.dungeons.iter().enumerate() {
            // Rows that roll today: a candidate-only row (`per_1000` 0, SB-01 `--ut-homes`) is
            // reported by tools/valuation/ut_sources.py, not here.
            for (n, l) in d.loot.iter().enumerate().filter(|(_, l)| l.per_1000 > 0) {
                let (hit, weight) = match l.pool {
                    None => (l.def == def, 1.0),
                    Some(p) => {
                        let pool = &c.pools[p as usize];
                        let w: u64 = pool.entries.iter().filter(|e| e.0 == def).map(|e| e.1 as u64).sum();
                        (w > 0, w as f64 / pool.total_weight().max(1) as f64)
                    }
                };
                if !hit {
                    continue;
                }
                let role = if l.from == d.boss { "boss" } else if d.elites.contains(&l.from) { "miniboss" } else if c.monster(l.from).boss { "boss-row enemy" } else { "monster" };
                let per_run = l.from == d.boss || d.elites.contains(&l.from);
                let dups = d.loot.iter().enumerate().filter(|(m, x)| *m != n && x.from == l.from && x.pool.is_none() && x.def == def && l.pool.is_none()).count();
                let finish = crate::loot::LIVE.row_finish(d, l, l.pool.map(|p| c.pools[p as usize].finish), def);
                let mut note = format!("row {} of {} (danger {}, tier {}); {} per 1,000 before loot rate", n + 1, d.id, d.danger.max(d.tier), d.tier, l.per_1000);
                if l.pool.is_some() {
                    let _ = write!(note, "; through pool {}, weight share {:.4}", c.pools[l.pool.unwrap() as usize].id, weight);
                }
                let _ = write!(note, "; live finish {}, candidate {}", crate::loot::finish_words(finish), crate::loot::finish_words(crate::loot::CANDIDATE.row_finish(d, l, l.pool.map(|p| c.pools[p as usize].finish), def)));
                if dups > 0 {
                    let _ = write!(note, "; DUPLICATE: listed {} times for this enemy", dups + 1);
                }
                let _ = dn;
                sources.push(Source { kind: "dungeon table", place: format!("{} ({role}) in {}", enemy(c, l.from), d.name), chance: Some(l.per_1000 as f64 / 1000.0 * weight), unit: if per_run { "per kill (one a run)" } else { "per kill" }, note });
            }
        }
        for (p, pool) in c.pools.iter().enumerate() {
            let w: u64 = pool.entries.iter().filter(|e| e.0 == def).map(|e| e.1 as u64).sum();
            if w == 0 {
                continue;
            }
            let share = w as f64 / pool.total_weight().max(1) as f64;
            for r in c.pool_rolls.iter().filter(|r| r.pool as usize == p) {
                use crate::loot::RollAt;
                let place = match r.at {
                    RollAt::Enemy(k) => format!("kills of {}", enemy(c, k)),
                    RollAt::Region(t) => format!("realm kills in {} regions", lw_shared::zones::THEME_IDS[t as usize]),
                    RollAt::Dungeon(d) => format!("kills in {}", c.dungeon(d).name),
                    RollAt::Event(0) => "world event bosses".into(),
                    RollAt::Event(1) => "ordinary world event bosses".into(),
                    RollAt::Event(_) => "holiday season bosses".into(),
                    RollAt::Anywhere => "every kill".into(),
                };
                sources.push(Source { kind: "content pool", place: format!("{place} ({} pool {})", lw_shared::loot::pool_kind_name(pool.kind), pool.id), chance: Some(r.per_1000 as f64 / 1000.0 * share), unit: if r.bosses_only { "per boss kill" } else { "per kill" }, note: format!("{} per 1,000, weight {w} of {}", r.per_1000, pool.total_weight()) });
            }
        }
        // (A candidate's blueprint, `--older-dungeon-loot`, is not a source of the live game.)
        for (row, b) in c.blueprints.iter().enumerate().filter(|(_, b)| b.def == def && !b.candidate) {
            let cost = format!("{} {} ingots, {} essence{}, Forge tier {}", b.ingots, item::METAL_NAMES.get(b.metal as usize).copied().unwrap_or("?"), b.essence, b.component.map_or(String::new(), |d| format!(", uses up {}", name_of(d))), b.tier);
            let plan = item::plan(row as u8);
            let plan_drops: Vec<String> = plan
                .map(|pg| {
                    let pd = item::def_id(pg);
                    c.dungeons.iter().flat_map(|d| d.loot.iter().filter(move |l| l.pool.is_none() && l.def == pd).map(move |l| format!("{} in {} {} per 1,000", enemy(c, l.from), d.name, l.per_1000))).collect()
                })
                .unwrap_or_default();
            let plan_name = plan.and_then(item::item).map_or("its plan".to_string(), |p| p.name());
            if b.plan_only() {
                sources.push(Source { kind: "recipe", place: format!("Forge, plan only ({plan_name})"), chance: None, unit: "", note: format!("{cost}; the plan drops from {}", if plan_drops.is_empty() { "nothing today".into() } else { plan_drops.join(", ") }) });
            } else {
                sources.push(Source { kind: "recipe", place: format!("Forge, after {} kills of {}", b.kills, enemy(c, b.boss)), chance: None, unit: "", note: format!("{cost}; or learnt early from {plan_name}{}", if plan_drops.is_empty() { String::new() } else { format!(", which drops from {}", plan_drops.join(", ")) }) });
            }
        }
        if lw_shared::town::shop_catalogue(&c.dungeons).iter().any(|&g| item::def_id(g) == def) {
            sources.push(Source { kind: "shop", place: "the town shop".into(), chance: None, unit: "", note: String::new() });
        }
        for premium in [false, true] {
            for t in 1..=lw_shared::journey::PASS_TIERS {
                let r = lw_shared::journey::pass_reward(t, premium);
                if r.item != 0 && item::def_id(r.item) == def {
                    sources.push(Source { kind: "battle pass", place: format!("{} track tier {t}", if premium { "premium" } else { "free" }), chance: None, unit: "", note: format!("{} of it", r.count) });
                }
            }
        }
        for day in 1..=lw_shared::journey::CALENDAR_DAYS {
            let r = lw_shared::journey::calendar_reward(day);
            if r.item != 0 && item::def_id(r.item) == def {
                sources.push(Source { kind: "calendar", place: format!("login day {day}"), chance: None, unit: "", note: String::new() });
            }
        }
        // A retired family's piece (a retired class's weapon or ability): it still loads from
        // old saves, banks and Market offers, but nothing makes it (`item::retired_defs`).
        if sources.is_empty() && retired.contains(&def) {
            sources.push(Source { kind: "retired", place: "a retired class's family (item::retired_defs): old pieces still load, nothing makes it".into(), chance: None, unit: "", note: "kept as legacy by design".into() });
        }
        let class = acquisition::class_of(def, c, &general);
        let a = acquisition::assigned(def);
        let flag = flag_for(class, &sources);
        rows.push(Row {
            def,
            key: item::def_key(def).unwrap_or_default(),
            name: it.name(),
            slot: ["weapon", "ability", "armor", "ring"].get(it.slot as usize).copied().unwrap_or("?"),
            set: lw_shared::set::of(def).map(|s| s.1),
            class,
            assigned: a.is_some(),
            signature: a.is_some_and(|a| a.signature),
            share_before: before.get(&def).copied().unwrap_or(0.0),
            share_now: now.get(&def).copied().unwrap_or(0.0),
            share_best_class: best.get(&def).copied().unwrap_or(0.0),
            sources,
            flag,
        });
    }
    rows
}

/// Where today's class looks accidental: a proposal, never applied.
fn flag_for(class: Acq, sources: &[Source]) -> Option<(Acq, String)> {
    let tables: Vec<&Source> = sources.iter().filter(|s| s.kind == "dungeon table").collect();
    let dup = tables.iter().any(|s| s.note.contains("DUPLICATE"));
    if dup {
        return Some((class, "listed twice for the same enemy in one table: remove the duplicate, or write one row with the summed chance".into()));
    }
    match class {
        Acq::General if !tables.is_empty() => {
            let bosses = tables.iter().all(|s| s.unit.contains("one a run") && s.place.contains("(boss)"));
            let places: BTreeSet<String> = tables.iter().map(|s| s.place.split(" in ").last().unwrap_or("").to_string()).collect();
            let to = if bosses { Acq::BossExclusive } else { Acq::Dungeon };
            Some((to, format!("has its own row in {} but also drops from the general pool (world event bosses, the Abyss), because the pool takes every Untiered item a class can wear: if {} is meant to be where it comes from, {}", places.into_iter().collect::<Vec<_>>().join(" and "), if tables.len() > 1 { "that" } else { "that dungeon" }, if bosses { "boss-exclusive" } else { "dungeon" })))
        }
        Acq::Legacy if sources.iter().any(|s| s.kind == "retired") => None,
        Acq::Legacy => Some((Acq::General, "no source at all today: no class's general pool takes it (no playable class wears its family) and no table, pool or recipe gives it; decide its source, or keep it as legacy".into())),
        _ => None,
    }
}

fn pct(p: f64) -> String {
    if p <= 0.0 {
        "0".into()
    } else {
        format!("{:.4}%", p * 100.0)
    }
}

fn one_in(p: Option<f64>) -> String {
    match p {
        Some(p) if p > 0.0 => {
            let n = 1.0 / p;
            if n >= 100.0 { format!("1 in {:.0}", n) } else { format!("1 in {:.1}", n) }
        }
        _ => String::new(),
    }
}

/// Counts by class.
pub fn counts(rows: &[Row]) -> Vec<(Acq, usize)> {
    acquisition::ACQS.iter().map(|&(_, a)| (a, rows.iter().filter(|r| r.class == a).count())).collect()
}

/// The register as a Markdown document (docs/untiered-source-register.md).
pub fn register_markdown(rows: &[Row]) -> String {
    let mut s = String::new();
    s.push_str("# Untiered source register\n\n");
    s.push_str("**Generated: do not edit by hand.** Written by `lw_kernel::sources` from the code and the content pack:\n\n");
    s.push_str("    LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel --test source_register\n\n");
    s.push_str("(from `LotL/`). The test without the variable fails when this file is out of date, so an Untiered item or loot row added later shows up here. Austin's \"Protocol 107 Completion Review\" §4 (2026-12-15); the classes and rules are in [loot-config.md](loot-config.md) §8.\n\n");
    let _ = writeln!(s, "{} Untiered definitions (`item::UT_ITEMS`).\n", rows.len());
    s.push_str("## Classes\n\n| Class | Items | Meaning |\n|---|---:|---|\n");
    let meaning = |a: Acq| match a {
        Acq::General => "the general Untiered pool (world event bosses, the Abyss's last boss)",
        Acq::Regional => "a region's pool out in the realm",
        Acq::Dungeon => "one dungeon's monsters (table rows or a dungeon pool)",
        Acq::BossExclusive => "named bosses only (their table rows or pools)",
        Acq::Event => "world events (an event pool)",
        Acq::Seasonal => "a holiday season; fixed identity",
        Acq::Megarare => "exceptional drops, each set on its own",
        Acq::CraftedExclusive => "only made at the Forge",
        Acq::Legacy => "no source today (a retired family's piece, still loading from old saves)",
    };
    for (a, n) in counts(rows) {
        let _ = writeln!(s, "| {} | {n} | {} |", acquisition::acq_name(a), meaning(a));
    }
    s.push_str("\nA class is **assigned** (by intent: `acquisition::ASSIGNED`) or **derived** from the sources an item has today (`acquisition::class_of`): in the general pool, general; else a region pool, regional; an event pool, event; an exceptional pool, megarare; a dungeon pool or a row left by a monster that is not a boss, dungeon; rows or pools of bosses only, boss-exclusive; a recipe only, crafted-exclusive; nothing, legacy. An item assigned any class but general is kept out of the general pool.\n\n");
    s.push_str("## How the chances read\n\n");
    s.push_str("- **Per kill, per looter**, before the looter's loot rate (Fortunate, the Elixir of Fortune), the server's Loot boost and the character mode's multiplier for Untiered or set gear. Every looter of a kill rolls for themselves.\n");
    s.push_str("- **General pool**: an Untiered drop happens 1 in 400 world event boss kills (1 in 200 in a holiday season) and 1 in 1,000 for each player rewarded by the Abyss's last boss; the item is then the looter's own class's 3 times in 5, else any playable class's, uniform within that class's pool (`item::drop_untiered`, weight 1 each, `item::ut_pool`). The chance shown is the mean over the 20 playable classes as looter; the note gives the best class.\n");
    s.push_str("- **Dungeon table**: the row's own chance per kill of that enemy in that dungeon (a boss or miniboss once a run). The note gives how the item comes out under the live and the candidate configuration.\n");
    s.push_str("- **Recipe**: no chance; learnt from kills of a boss or from a plan, then made at the Forge for its cost. Every Untiered item can also be bought from another player on the Market (it moves a copy, it makes none); that is not listed per item.\n");
    s.push_str("- **General pool share**: the item's share of all general-pool Untiered drops, before 2026-12-15 (the six signature uniques in the pool) and now.\n\n");
    let flagged: Vec<&Row> = rows.iter().filter(|r| r.flag.is_some()).collect();
    let _ = writeln!(s, "## Flagged: proposed classes ({} items; proposals only, nothing changed)\n", flagged.len());
    s.push_str("| Id | Item | Today | Proposed | Why |\n|---:|---|---|---|---|\n");
    for r in &flagged {
        let (to, why) = r.flag.as_ref().unwrap();
        let _ = writeln!(s, "| {} | {} | {} | {} | {} |", r.def, r.name, acquisition::acq_name(r.class), acquisition::acq_name(*to), why);
    }
    s.push_str("\n## Every item\n\n");
    s.push_str("| Id | Key | Name | Slot | Set | Class | General pool share, before / now | Sources |\n|---:|---|---|---|---|---|---|---|\n");
    for r in rows {
        let srcs: Vec<String> = r
            .sources
            .iter()
            .filter(|x| x.kind != "general pool" || x.place == "world event boss kill")
            .map(|x| {
                if x.kind == "general pool" {
                    format!("general pool: world event boss {} a kill, holiday 1 in {:.0}, Abyss's last boss 1 in {:.0}", one_in(x.chance), 1.0 / (x.chance.unwrap_or(0.0) * 2.0).max(1e-12), 1.0 / (x.chance.unwrap_or(0.0) * item::UT_EVENT_ODDS as f64 / item::UT_FINAL_ODDS as f64).max(1e-12))
                } else if let Some(p) = x.chance {
                    format!("{}: {} {} {}", x.kind, x.place, one_in(Some(p)), x.unit)
                } else {
                    format!("{}: {} ({})", x.kind, x.place, x.note)
                }
            })
            .collect();
        let class = format!("{}{}{}", acquisition::acq_name(r.class), if r.assigned { " (assigned)" } else { "" }, if r.signature { ", signature" } else { "" });
        let _ = writeln!(
            s,
            "| {} | `{}` | {} | {} | {} | {} | {} / {} | {} |",
            r.def,
            r.key,
            r.name,
            r.slot,
            r.set.as_deref().unwrap_or(""),
            class,
            pct(r.share_before),
            pct(r.share_now),
            if srcs.is_empty() { "none".into() } else { srcs.join("<br>") }
        );
    }
    s
}

fn csvq(s: &str) -> String {
    if s.contains(',') || s.contains('"') || s.contains('\n') {
        format!("\"{}\"", s.replace('"', "\"\""))
    } else {
        s.to_string()
    }
}

/// One line per source (an item with none gets one line with empty source fields).
pub fn register_csv(rows: &[Row]) -> String {
    let mut s = String::from("def_id,key,name,slot,set,class,assigned,signature,general_share_before,general_share_now,general_share_best_class,source_kind,source_place,chance,unit,one_in,note,proposed_class,proposal_reason\n");
    for r in rows {
        let (pc, pr) = r.flag.as_ref().map_or((String::new(), String::new()), |(a, w)| (acquisition::acq_name(*a).to_string(), w.clone()));
        let head = format!("{},{},{},{},{},{},{},{},{},{},{}", r.def, csvq(&r.key), csvq(&r.name), r.slot, csvq(r.set.as_deref().unwrap_or("")), acquisition::acq_name(r.class), r.assigned, r.signature, r.share_before, r.share_now, r.share_best_class);
        if r.sources.is_empty() {
            let _ = writeln!(s, "{head},,,,,,,{},{}", csvq(&pc), csvq(&pr));
        }
        for x in &r.sources {
            let _ = writeln!(s, "{head},{},{},{},{},{},{},{},{}", csvq(x.kind), csvq(&x.place), x.chance.map_or(String::new(), |p| p.to_string()), csvq(x.unit), x.chance.filter(|&p| p > 0.0).map_or(String::new(), |p| format!("{:.1}", 1.0 / p)), csvq(&x.note), csvq(&pc), csvq(&pr));
        }
    }
    s
}

fn jq(s: &str) -> String {
    let mut o = String::from("\"");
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

fn jf(x: f64) -> String {
    if x.is_finite() { format!("{x}") } else { "null".into() }
}

/// The register as JSON: counts by class, the general pool's odds, every item.
pub fn register_json(rows: &[Row]) -> String {
    let mut s = String::from("{\"what\":\"Untiered source register: every Untiered definition, its acquisition class and every way to obtain it today, with exact chances per kill per looter before loot rate, Loot boost and character mode (lw_kernel::sources)\",\"counts\":{");
    s.push_str(&counts(rows).iter().map(|(a, n)| format!("{}:{n}", jq(acquisition::acq_name(*a)))).collect::<Vec<_>>().join(","));
    s.push_str("},\"general_pool_odds\":[");
    s.push_str(&general_pool_odds().iter().map(|(w, p)| format!("{{\"where\":{},\"p_untiered_drop\":{}}}", jq(w), jf(*p))).collect::<Vec<_>>().join(","));
    s.push_str("],\"items\":[");
    for (i, r) in rows.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        let srcs: Vec<String> = r.sources.iter().map(|x| format!("{{\"kind\":{},\"place\":{},\"chance\":{},\"unit\":{},\"note\":{}}}", jq(x.kind), jq(&x.place), x.chance.map_or("null".into(), jf), jq(x.unit), jq(&x.note))).collect();
        let flag = r.flag.as_ref().map_or("null".into(), |(a, w)| format!("{{\"proposed_class\":{},\"why\":{}}}", jq(acquisition::acq_name(*a)), jq(w)));
        let _ = write!(
            s,
            "{{\"def_id\":{},\"key\":{},\"name\":{},\"slot\":{},\"set\":{},\"class\":{},\"assigned\":{},\"signature\":{},\"general_share_before\":{},\"general_share_now\":{},\"general_share_best_class\":{},\"sources\":[{}],\"flag\":{}}}",
            r.def,
            jq(&r.key),
            jq(&r.name),
            jq(r.slot),
            r.set.as_deref().map_or("null".into(), jq),
            jq(acquisition::acq_name(r.class)),
            r.assigned,
            r.signature,
            jf(r.share_before),
            jf(r.share_now),
            jf(r.share_best_class),
            srcs.join(","),
            flag
        );
    }
    s.push_str("]}");
    s
}

// ---- The acquisition review (S45) ----------------------------------------------------------
//
// Austin, 2026-12-15 13:39 §1: "Review the 119 proposed acquisition classifications
// individually. Preserve exclusive acquisition paths for genuinely special equipment. Do not
// silently redistribute existing item probabilities." `acquisition_review` takes every flagged
// item of the register, puts it in one batch by fixed rules (written out in
// `docs/acquisition-review.md`), gives it a recommendation and a one-line reason, and works
// out exactly what applying each batch would do to the general pool. Nothing is applied: no
// class, pool or probability changes here.

/// What the review recommends for one item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rec {
    /// Leave it general: it stays in the general pool, its table rows stay as extra paths.
    KeepGeneral,
    /// Assign this class (any class but general takes it out of the general pool).
    Assign(Acq),
}

impl Rec {
    pub fn words(self) -> String {
        match self {
            Rec::KeepGeneral => "keep general".into(),
            Rec::Assign(a) => acquisition::acq_name(a).into(),
        }
    }
}

/// A batch Austin can approve at once.
pub struct Batch {
    pub id: &'static str,
    pub title: &'static str,
    pub rule: &'static str,
}

pub const BATCHES: [Batch; 7] = [
    Batch { id: "A", title: "Class sets from one dungeon", rule: "a piece of a class set (one armour) whose every piece has its own table row, all in the same dungeon: the set is that dungeon's" },
    Batch { id: "B", title: "Shared sets from one dungeon", rule: "a piece of a shared set (an armour of each kind and a ring every class can wear) whose every piece has its own table row, all in the same dungeon" },
    Batch { id: "C", title: "Sets from several dungeons, every piece with a row", rule: "a piece of a set whose every piece has its own table row, but in more than one dungeon: the set's home is those bosses" },
    Batch { id: "D", title: "Partly sourced sets", rule: "a piece of a set some of whose pieces have no table row and come only from the general pool" },
    Batch { id: "E", title: "Boss rewards with a boss-taught Forge recipe", rule: "not a set piece; the boss whose row gives it also teaches its Forge recipe" },
    Batch { id: "F", title: "Single-dungeon uniques", rule: "not a set piece and not a ring; its rows are in one dungeon only" },
    Batch { id: "G", title: "Rings outside sets", rule: "a ring outside any set (every class can wear a ring): each is about 2% of all general-pool drops, the largest shares in the pool" },
];

/// One flagged item, reviewed.
#[derive(Clone, Debug)]
pub struct Reviewed {
    pub row: Row,
    pub batch: &'static str,
    pub proposed: Acq,
    pub rec: Rec,
    pub reason: String,
}

/// `def`'s plain table rows: (dungeon, enemy, the enemy is the dungeon's boss or a boss, per 1,000).
fn table_rows(c: &Content, def: DefId) -> Vec<(u8, u16, bool, u16)> {
    let mut v = Vec::new();
    for (i, d) in c.dungeons.iter().enumerate() {
        for l in d.loot.iter().filter(|l| l.pool.is_none() && l.def == def && l.per_1000 > 0) {
            v.push((i as u8, l.from, l.from == d.boss || (c.monster(l.from).boss && !d.elites.contains(&l.from)), l.per_1000));
        }
    }
    v
}

fn dungeon_words(c: &Content, d: u8) -> String {
    let dd = c.dungeon(d);
    format!("{} (danger {}{})", dd.name, dd.danger.max(dd.tier), if dd.event { ", an event dungeon" } else { "" })
}

fn row_words(c: &Content, r: &(u8, u16, bool, u16)) -> String {
    format!("{} {} 1 in {:.0}", c.monster(r.1).name, if r.2 { "(boss)" } else { "(miniboss)" }, 1000.0 / r.3.max(1) as f64)
}

/// LOOT-011/014 candidate (`--ut-exclusive`): every item the review recommends for a class
/// (batches A, B, C, E, F), which then rolls a blank in the general pool.
pub fn exclusive_candidates(c: &Content) -> BTreeSet<DefId> {
    let rows = untiered_register(c);
    acquisition_review(c, &rows).into_iter().filter(|r| r.rec != Rec::KeepGeneral).map(|r| r.row.def).collect()
}

/// Every flagged item of `rows`, reviewed, in register order.
pub fn acquisition_review(c: &Content, rows: &[Row]) -> Vec<Reviewed> {
    let sets = lw_shared::set::all();
    let mut out = Vec::new();
    for r in rows.iter().filter(|r| r.flag.is_some()) {
        let (proposed, _) = r.flag.clone().unwrap();
        let mine = table_rows(c, r.def);
        let dungeons: BTreeSet<u8> = mine.iter().map(|x| x.0).collect();
        let here = dungeons.iter().map(|&d| dungeon_words(c, d)).collect::<Vec<_>>().join(" and ");
        let rows_words = mine.iter().map(|x| row_words(c, x)).collect::<Vec<_>>().join(", ");
        let recipe = c.blueprints.iter().find(|b| b.def == r.def && mine.iter().any(|x| x.1 == b.boss));
        let set = lw_shared::set::of(r.def).map(|(i, name, _)| (name, sets[i as usize].pieces.clone()));
        let (batch, rec, reason) = if proposed == r.class {
            ("D", Rec::KeepGeneral, "a data fix, not a class: see the register's note".to_string())
        } else if let Some((name, pieces)) = &set {
            let per: Vec<(DefId, Vec<(u8, u16, bool, u16)>)> = pieces.iter().map(|&p| (p, table_rows(c, p))).collect();
            let homes: BTreeSet<u8> = per.iter().flat_map(|(_, v)| v.iter().map(|x| x.0)).collect();
            let bare: Vec<String> = per.iter().filter(|(_, v)| v.is_empty()).map(|(p, _)| name_of(*p)).collect();
            let shared = pieces.iter().filter(|&&p| item::item(item::def_gear(p)).is_some_and(|it| it.slot == item::ARMOR)).count() > 1;
            if !bare.is_empty() {
                ("D", Rec::KeepGeneral, format!("{name}: {} of its {} pieces ({}) have no table row and come only from the general pool; moving this piece alone ({rows_words} in {here}) would leave the set half in the pool: decide the set's home as a whole first", bare.len(), pieces.len(), bare.join(", ")))
            } else if homes.len() == 1 {
                (if shared { "B" } else { "A" }, Rec::Assign(proposed), format!("all {} pieces of {name} drop in {here} (this one: {rows_words}); the set is that dungeon's, so keep its path exclusive{}", pieces.len(), if shared { "; a shared set, so its ring and armours are among the larger shares of the pool" } else { "" }))
            } else {
                let names = homes.iter().map(|&d| c.dungeon(d).name.clone()).collect::<Vec<_>>().join(", ");
                ("C", Rec::Assign(proposed), format!("every piece of {name} has its own row, in {} dungeons ({names}); this one: {rows_words} in {here}; the set's home is those bosses (boss-exclusive allows several)", homes.len()))
            }
        } else if let Some(b) = recipe {
            ("E", Rec::Assign(proposed), format!("{} also teaches its Forge recipe ({} kills): it is that boss's reward ({rows_words} in {here}); the recipe stays as the approved second path", c.monster(b.boss).name, b.kills))
        } else if r.slot == "ring" {
            ("G", Rec::KeepGeneral, format!("a ring outside any set, {:.2}% of all general-pool drops (every class can wear it): its row ({rows_words} in {here}) reads as an extra targeted path, and moving it would shift {:.2}% onto everything else", r.share_now * 100.0, r.share_now * 100.0))
        } else if dungeons.len() == 1 {
            ("F", Rec::Assign(proposed), format!("one home, {here}: {rows_words}; the general-pool copy is a side effect of the pool taking every item a class can wear"))
        } else {
            ("D", Rec::KeepGeneral, format!("rows in {} dungeons ({here}): no single home to make exclusive", dungeons.len()))
        };
        out.push(Reviewed { row: r.clone(), batch, proposed, rec, reason });
    }
    out
}

/// The general pool's shares with `moved` taken out (as if each were assigned a class but
/// general): each class's pool shrinks, every other item's share rises by its pools'.
pub fn shares_without(moved: &BTreeSet<DefId>) -> std::collections::BTreeMap<DefId, f64> {
    let f = |k: u8| -> Vec<item::Gear> { pool_now(k).into_iter().filter(|g| !moved.contains(&item::def_id(*g))).collect() };
    general_shares(&f)
}

/// What taking `moved` out of the general pool does, exactly: (the share they held, the
/// smallest and largest factor by which another item's share rises, the item with the largest
/// rise in points, the smallest and largest class pool before and after).
pub fn move_effect(moved: &BTreeSet<DefId>) -> (f64, f64, f64, (DefId, f64, f64), (usize, usize, usize, usize)) {
    let now = general_shares(&pool_now);
    let after = shares_without(moved);
    let held: f64 = moved.iter().map(|d| now.get(d).copied().unwrap_or(0.0)).sum();
    let (mut lo, mut hi, mut top) = (f64::MAX, 0.0f64, (0, 0.0, 0.0));
    for (d, &s) in &now {
        if moved.contains(d) || s <= 0.0 {
            continue;
        }
        let a = after.get(d).copied().unwrap_or(0.0);
        lo = lo.min(a / s);
        hi = hi.max(a / s);
        if a - s > top.2 - top.1 {
            top = (*d, s, a);
        }
    }
    let sizes: Vec<(usize, usize)> = class::PLAYABLE.iter().map(|&k| (pool_now(k).len(), pool_now(k).iter().filter(|g| !moved.contains(&item::def_id(**g))).count())).collect();
    let pools = (sizes.iter().map(|x| x.0).min().unwrap_or(0), sizes.iter().map(|x| x.0).max().unwrap_or(0), sizes.iter().map(|x| x.1).min().unwrap_or(0), sizes.iter().map(|x| x.1).max().unwrap_or(0));
    (held, if lo == f64::MAX { 1.0 } else { lo }, hi, top, pools)
}

/// docs/acquisition-review.md.
pub fn review_markdown(c: &Content, rows: &[Row]) -> String {
    let rev = acquisition_review(c, rows);
    let odds = item::UT_EVENT_ODDS as f64;
    let mut s = String::new();
    s.push_str("# Acquisition review: the flagged Untiered items, one by one (S45)\n\n");
    s.push_str("**Generated: do not edit by hand.** Written by `lw_kernel::sources::review_markdown` with the register:\n\n");
    s.push_str("    LOTL_WRITE_REGISTER=1 cargo test --release -p lw-kernel --test source_register\n\n");
    let _ = writeln!(s, "Austin, 2026-12-15 13:39, §1: \"Review the {} proposed acquisition classifications individually. Preserve exclusive acquisition paths for genuinely special equipment. Do not silently redistribute existing item probabilities.\" **Nothing here is applied.** Every item below is still in the general pool, with the share the register gives it; no class, pool, table row or chance changed.\n", rev.len());
    s.push_str("The proposals come from [untiered-source-register.md](untiered-source-register.md) (an item that has its own dungeon table row and also drops from the general pool, because the pool takes every Untiered item a class can wear). Each item is put in one batch by the rules below (a set piece by how its set is sourced; otherwise a boss-taught recipe, then a ring, then one dungeon), and each batch can be approved or refused as a whole.\n\n");
    s.push_str("**What applying a recommendation does.** Assigning any class but general takes the item out of the general Untiered pool (`acquisition::in_general_pool`, `item::ut_pool`), which world event bosses (1 in 400 kills, 1 in 200 in a holiday season) and the Abyss's last boss (1 in 1,000 for each player rewarded) draw from. How often the pool drops *something* does not change; the item's share of those drops goes to 0 and every other item's share rises (its classes' pools are smaller). Its own table rows and recipe are untouched, so its chance from its dungeon does not change. There is no purely-label reclassification among these: every one moves an item out of the pool. \"Keep general\" changes nothing. The shares are exact (`sources::general_shares`: the looter's own class 3 times in 5, else any of the 20 playable classes, uniform within a class's pool; mean over looter classes); figures per world event boss kill are the share divided by 400 (holiday: 200; the Abyss: 1,000).\n\n");
    // Batch summaries.
    s.push_str("## Batches\n\n");
    s.push_str("| Batch | Rule | Items | Recommendation | If applied alone: share of general-pool drops moved out | Every other item's share rises by | Largest rise | Class pool sizes, now / after | Or, with no redistribution: the pool's Untiered chance per world event boss kill |\n|---|---|---:|---|---:|---|---|---|---|\n");
    let mut recommended: BTreeSet<DefId> = BTreeSet::new();
    for b in BATCHES.iter() {
        let items: Vec<&Reviewed> = rev.iter().filter(|r| r.batch == b.id).collect();
        if items.is_empty() {
            continue;
        }
        let assign = items.iter().filter(|r| r.rec != Rec::KeepGeneral).count();
        let recw = if assign == items.len() { "assign the proposed class to every item".to_string() } else if assign == 0 { "keep general (no change)".to_string() } else { format!("assign {assign}, keep {}", items.len() - assign) };
        let all: BTreeSet<DefId> = items.iter().map(|r| r.row.def).collect();
        recommended.extend(items.iter().filter(|r| r.rec != Rec::KeepGeneral).map(|r| r.row.def));
        let (held, lo, hi, top, pools) = move_effect(&all);
        let _ = writeln!(s, "| {} {} | {} | {} | {} | {:.4}% (1 in {:.0} world event boss kills gave one of them; after: never from the pool) | x{:.4} to x{:.4} | {} {:.4}% to {:.4}% | {}-{} / {}-{} | 1 in {:.0} to 1 in {:.0}; every other item unchanged |", b.id, b.title, b.rule, items.len(), recw, held * 100.0, odds / held.max(1e-12), lo, hi, name_of(top.0), top.1 * 100.0, top.2 * 100.0, pools.0, pools.1, pools.2, pools.3, odds, odds / (1.0 - held));
    }
    let (held, lo, hi, top, pools) = move_effect(&recommended);
    let _ = writeln!(s, "| A+B+C+E+F | every item recommended for a class, together | {} | as recommended | {:.4}% (1 in {:.0}) | x{:.4} to x{:.4} | {} {:.4}% to {:.4}% | {}-{} / {}-{} | 1 in {:.0} to 1 in {:.0} |\n", recommended.len(), held * 100.0, odds / held.max(1e-12), lo, hi, name_of(top.0), top.1 * 100.0, top.2 * 100.0, pools.0, pools.1, pools.2, pools.3, odds, odds / (1.0 - held));
    s.push_str("Each batch's figures are for that batch applied alone (an item's own share is its share now; batches applied together compound, the last line). \"Share moved out\" is the combined share of the batch's items in every general-pool Untiered drop today, which goes to the remaining items; \"rises by\" is the smallest and largest factor on another item's share. Batches D and G are recommended to stay general: their figures say what applying the register's proposal there would cost.\n\n");
    s.push_str("**Two ways to apply a batch, for Austin to choose.** *Redistribute* (what `item::ut_pool` does today when an item is assigned a class, as with the six signature uniques): the moved items' share goes to the remaining items, by the factors above. *No redistribution* (not built; it would be a weight of \"nothing\" left in each class's pool where a moved item stood, so `drop_untiered` rolls a blank there): every other item keeps exactly its chance per kill today, and the pool simply drops an Untiered item less often, by the moved share (last column; 1 in 200 and 1 in 1,000 scale the same way). The second is the one that redistributes nothing; it lowers the total Untiered output of world event bosses and the Abyss instead.\n\n");
    let per_item_after = shares_without(&recommended);
    for b in BATCHES.iter() {
        let items: Vec<&Reviewed> = rev.iter().filter(|r| r.batch == b.id).collect();
        if items.is_empty() {
            continue;
        }
        let _ = writeln!(s, "## Batch {}: {} ({} items)\n\n{}.\n", b.id, b.title, items.len(), {
            let mut r = b.rule.to_string();
            if let Some(f) = r.get_mut(0..1) {
                f.make_ascii_uppercase();
            }
            r
        });
        let all: BTreeSet<DefId> = items.iter().map(|r| r.row.def).collect();
        let (held, lo, hi, _, _) = move_effect(&all);
        let _ = writeln!(s, "Applying the whole batch (assigning each item its proposed class) would move {:.4}% of general-pool drops onto the other items (x{lo:.4} to x{hi:.4} each); each item's own share below would become 0.\n", held * 100.0);
        s.push_str("| Id | Item | Set | Class now | Proposed | Sources today | Recommendation | Why | General-pool share now / if every recommended batch is applied |\n|---:|---|---|---|---|---|---|---|---|\n");
        for r in items {
            let srcs: Vec<String> = r.row.sources.iter().filter(|x| x.kind != "general pool").map(|x| match x.chance {
                Some(p) => format!("{} {}", x.place, one_in(Some(p))),
                None => format!("{}: {}", x.kind, x.place),
            }).collect();
            let after = if recommended.contains(&r.row.def) { 0.0 } else { per_item_after.get(&r.row.def).copied().unwrap_or(0.0) };
            let _ = writeln!(s, "| {} | {} | {} | {} | {} | general pool; {} | **{}** | {} | {} / {} |", r.row.def, r.row.name, r.row.set.as_deref().unwrap_or(""), acquisition::acq_name(r.row.class), acquisition::acq_name(r.proposed), srcs.join("; "), r.rec.words(), r.reason, pct(r.row.share_now), pct(after));
        }
        s.push('\n');
    }
    s
}
