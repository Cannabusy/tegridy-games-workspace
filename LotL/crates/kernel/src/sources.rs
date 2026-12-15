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
            for (n, l) in d.loot.iter().enumerate() {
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
        for (row, b) in c.blueprints.iter().enumerate().filter(|(_, b)| b.def == def) {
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
