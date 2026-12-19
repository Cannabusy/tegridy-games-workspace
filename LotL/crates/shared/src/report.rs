//! The content report: every dungeon measured against the standard phase 8 content is held to
//! (Austin's integration review 2: "validate each dungeon individually before considering it
//! complete"), and how many dungeons stand at each danger level.
//!
//! `server --content-report [--content <dir>]` prints it; `docs/content-status.md` is that
//! output, and a test keeps the file equal to what the pack says. A dungeon's `status` is
//! the one thing a person sets (world.json dungeon row, `STATUS_IDS`): the rest is counted.

use crate::content::Content;
use crate::dungeon::DungeonDef;

/// The status ladder, lowest first (Austin, 2026-12-14). A dungeon row's `status` is one of
/// `STATUS_IDS`; without one it is "content-configured", which is all the pack can know.
pub const STATUS: [&str; 8] = ["Not implemented", "Engine foundation", "Content configured", "Automated tests passed", "Client rendering verified", "Multiplayer verified", "Human playtested", "Production ready"];
pub const STATUS_IDS: [&str; 8] = ["not-implemented", "engine-foundation", "content-configured", "automated-tests-passed", "client-rendering-verified", "multiplayer-verified", "human-playtested", "production-ready"];
pub const CONFIGURED: u8 = 2;

/// What one dungeon has, counted from the pack.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Check {
    /// Different enemy kinds that fill it (not the boss, not the guards).
    pub cast: usize,
    /// Minibosses or guards: `elites`, and enemies its loot table names besides the boss.
    pub minibosses: usize,
    pub boss_phases: usize,
    /// Boss attacks, and how many of them show a mark first.
    pub boss_attacks: usize,
    pub telegraphed: usize,
    /// The boss has a phase mechanic: a shield, adds, a hazard, a guard, enrage or stagger.
    pub mechanic: bool,
    pub objective: bool,
    pub loot_rows: usize,
    /// A forge plan drops here.
    pub plan: bool,
    /// A feat counts its clears or its boss.
    pub feat: bool,
    /// A way in besides its key: a portal dropped by an enemy, a standing portal, or the
    /// realm closing.
    pub way_in: bool,
}

pub fn check(content: &Content, k: usize) -> Check {
    let d: &DungeonDef = &content.dungeons[k];
    let boss = content.monster(d.boss);
    let mut cast: Vec<u16> = d.minions.clone();
    cast.push(d.minion);
    cast.sort_unstable();
    cast.dedup();
    let mut minis: Vec<u16> = d.elites.clone();
    // Rows that roll today: a candidate-only row (`per_1000` 0, SB-01 `--ut-homes`) is not
    // part of the dungeon until its flag is on.
    minis.extend(d.loot.iter().filter(|l| l.per_1000 > 0).map(|l| l.from).filter(|&f| f != d.boss));
    minis.sort_unstable();
    minis.dedup();
    let attacks: Vec<&crate::monster::Attack> = boss.phases.iter().flat_map(|p| p.attacks.iter()).collect();
    let is_plan = |def| crate::item::item(crate::item::def_gear(def)).is_some_and(|it| it.slot == crate::item::PLAN);
    Check {
        cast: cast.len(),
        minibosses: minis.len(),
        boss_phases: boss.phases.len(),
        boss_attacks: attacks.len(),
        telegraphed: attacks.iter().filter(|a| a.warn != 0).count(),
        mechanic: boss.enrage.is_some() || boss.stagger.is_some() || boss.phases.iter().any(|p| p.shield.is_some() || p.adds.is_some() || p.hazard.is_some() || p.guard_x10 > 0 || p.becomes.is_some()),
        objective: d.objective.is_some(),
        // A table of its own is equipment or plans: the boss's stat elixirs (ECON-BASE-15, every
        // dungeon has two) do not count towards it.
        loot_rows: d.loot.iter().filter(|l| l.per_1000 > 0 && !crate::item::item(crate::item::def_gear(l.def)).is_some_and(|i| i.slot == crate::item::ELIXIR)).count(),
        plan: d.loot.iter().any(|l| is_plan(l.def)),
        feat: content.feats.iter().any(|f| f.kind == crate::feat::DUNGEON && f.of as usize == k || f.kind == crate::feat::BOSS && f.of == d.boss),
        way_in: d.in_world || d.realm_elites.is_some() || d.event && !d.dropped_by.is_empty() || d.legendary || d.overgrown() || !d.dropped_by.is_empty() && d.drop_per_1000 > 0 || content.dungeons.iter().any(|o| o.next == Some(k as u8)),
    }
}

/// Hard crowd control: a hit that takes away moving, shooting, casting or the player's own
/// controls. A boss attack that gives one shows a mark first (audit GPL-04, 2026-12-19).
pub const HARD_CC: [u8; 10] = [
    crate::status::DAZED,
    crate::status::SILENCED,
    crate::status::STUNNED,
    crate::status::PARALYZED,
    crate::status::PETRIFIED,
    crate::status::STASIS,
    crate::status::CONFUSED,
    crate::status::TIME_LOCKED,
    crate::status::BANISHED,
    crate::status::HEXED,
];

/// A ground hazard: a device that hurts or hinders whoever stands in it (a pulse with damage
/// or a status for its enemies, or a trap that goes off).
pub fn is_ground_hazard(d: &crate::device::DeviceDef) -> bool {
    d.pulse.is_some_and(|p| p.dmg_pct > 0 || p.enemy.0 != u8::MAX || p.enemy2.0 != u8::MAX) || d.trigger.is_some() || d.burst.is_some()
}

/// Ticks between a device being laid and its first harm: its `delay_ticks`, or a trap's arming.
pub fn warning_ticks(d: &crate::device::DeviceDef) -> u16 {
    d.delay.max(d.trigger.map_or(0, |t| t.0))
}

/// What a boss row does that a player is given no warning of (audit GPL-12, 2026-12-19):
/// an attack giving hard crowd control (`HARD_CC`) without a mark, or a phase's ground hazard
/// that hurts from the moment it is laid (`warning_ticks` 0). In words, one a line; empty:
/// everything it does is telegraphed.
pub fn unwarned(content: &Content, kind: u16) -> Vec<String> {
    let def = content.monster(kind);
    let mut out = Vec::new();
    for (p, ph) in def.phases.iter().enumerate() {
        for (k, a) in ph.attacks.iter().enumerate() {
            if a.warn == 0 && HARD_CC.contains(&a.inflict) {
                out.push(format!("phase {} attack {}: {} without a mark", p + 1, k + 1, crate::status::NAMES[a.inflict as usize]));
            }
        }
        if let Some(h) = ph.hazard {
            let d = content.device(h.device);
            if is_ground_hazard(d) && warning_ticks(d) == 0 {
                out.push(format!("phase {} hazard {}: harms with no delay", p + 1, d.id));
            }
        }
    }
    out
}

impl Check {
    /// What the phase 8 standard asks for that this dungeon lacks, in words. Empty: it meets it.
    pub fn missing(&self) -> Vec<&'static str> {
        let mut m = Vec::new();
        if self.cast < 3 {
            m.push("three enemy kinds");
        }
        if self.minibosses == 0 {
            m.push("a miniboss");
        }
        if self.boss_phases < 2 {
            m.push("boss phases");
        }
        if self.telegraphed == 0 {
            m.push("a telegraphed attack");
        }
        if !self.mechanic {
            m.push("a boss mechanic");
        }
        if !self.objective {
            m.push("an objective");
        }
        if self.loot_rows == 0 {
            m.push("its own loot table");
        }
        if !self.plan {
            m.push("a forge plan");
        }
        if !self.feat {
            m.push("a feat");
        }
        if !self.way_in {
            m.push("a portal source (key only)");
        }
        m
    }
}

/// The whole report, as the markdown of `docs/content-status.md`.
pub fn markdown(content: &Content) -> String {
    let mut out = String::from("# Content status\n\nWritten by `server --content-report`; do not edit by hand. A test fails when this file and the\ncontent pack disagree. \"Lacks\" is measured against the phase 8 standard (`shared/src/report.rs`);\n\"Status\" is the dungeon row's `status` in world.json, set by a person on Austin's ladder.\n\n## Dungeons\n\n");
    out.push_str("| Dungeon | Danger | Loot tier | Cast | Minibosses | Boss phases | Telegraphed | Own loot rows | Status | Lacks |\n|---|---|---|---|---|---|---|---|---|---|\n");
    let mut order: Vec<usize> = (0..content.dungeons.len()).collect();
    order.sort_by_key(|&k| (content.dungeons[k].danger, k));
    for &k in &order {
        let (d, c) = (&content.dungeons[k], check(content, k));
        let lacks = c.missing();
        out.push_str(&format!(
            "| {} | {} | {} | {} | {} | {} | {} of {} | {} | {} | {} |\n",
            d.name,
            d.danger,
            d.tier,
            c.cast,
            c.minibosses,
            c.boss_phases,
            c.telegraphed,
            c.boss_attacks,
            c.loot_rows,
            STATUS[d.status as usize % STATUS.len()],
            if lacks.is_empty() { "nothing".to_string() } else { lacks.join(", ") }
        ));
    }
    // PC-02 candidate rows: listed apart, never counted above, because they roll only under
    // their flag (`DungeonDef::older_loot`, `--older-dungeon-loot`).
    if content.dungeons.iter().any(|d| !d.older_loot.is_empty()) {
        out.push_str("\n## Candidate rows (`--older-dungeon-loot`, off by default)\n\nThese rows roll only on a server started with the flag, so they are not counted above.\n\n| Dungeon | Candidate rows | Of them forge plans |\n|---|---|---|\n");
        let is_plan = |def| crate::item::item(crate::item::def_gear(def)).is_some_and(|it| it.slot == crate::item::PLAN);
        for &k in order.iter().filter(|&&k| !content.dungeons[k].older_loot.is_empty()) {
            let d = &content.dungeons[k];
            out.push_str(&format!("| {} | {} | {} |\n", d.name, d.older_loot.len(), d.older_loot.iter().filter(|l| l.pool.is_none() && is_plan(l.def)).count()));
        }
    }
    out.push_str("\n## Dungeons by danger\n\n| Danger | Dungeons |\n|---|---|\n");
    for danger in 1..=crate::dungeon::MAX_DANGER {
        let names: Vec<&str> = content.dungeons.iter().filter(|d| d.danger == danger).map(|d| d.name.as_str()).collect();
        out.push_str(&format!("| {danger} | {} |\n", if names.is_empty() { "none".to_string() } else { names.join(", ") }));
    }
    // Audit GPL-08/GPL-12 (2026-12-19): the bosses no dungeon's standard measures.
    out.push_str("\n## Bosses outside dungeons\n\nEvery boss row that is not a dungeon's own boss: dungeon elites, region and lair bosses, and the rest (world event and season bosses, which the kernel names in `journeys.rs`, and rows nothing spawns). \"Unwarned\" lists hard crowd control without a mark and ground hazards with no delay (`report::unwarned`, for dungeon bosses too).\n\n| Boss | Where | Phases | Telegraphed | Unwarned |\n|---|---|---|---|---|\n");
    for (k, m) in content.monsters.iter().enumerate().filter(|(k, m)| m.boss && !content.dungeons.iter().any(|d| d.boss as usize == *k)) {
        let k16 = k as u16;
        let mut at: Vec<String> = content.dungeons.iter().filter(|d| d.elites.contains(&k16)).map(|d| format!("{} elite", d.name)).collect();
        at.extend(content.regions.iter().enumerate().filter(|(_, r)| r.boss == Some(k16)).map(|(t, _)| format!("{} region", crate::zones::THEME_NAMES.get(t).copied().unwrap_or("?"))));
        if content.lairs.contains(&k16) {
            at.push("realm lair".to_string());
        }
        at.extend(content.monsters.iter().filter(|o| o.phases.iter().any(|p| p.becomes == Some(k16))).map(|o| format!("a form of {}", o.name)));
        let attacks: Vec<&crate::monster::Attack> = m.phases.iter().flat_map(|p| p.attacks.iter()).collect();
        let bad = unwarned(content, k16);
        out.push_str(&format!(
            "| {} | {} | {} | {} of {} | {} |\n",
            m.name,
            if at.is_empty() { "event, season or unspawned".to_string() } else { at.join(", ") },
            m.phases.len(),
            attacks.iter().filter(|a| a.warn != 0).count(),
            attacks.len(),
            if bad.is_empty() { "nothing".to_string() } else { bad.join("; ") }
        ));
    }
    let dungeon_bad: Vec<String> = content.dungeons.iter().flat_map(|d| unwarned(content, d.boss).into_iter().map(move |w| format!("{}: {w}", d.name))).collect();
    out.push_str(&format!("\nDungeon bosses with an unwarned attack or hazard: {}.\n", if dungeon_bad.is_empty() { "none".to_string() } else { dungeon_bad.join("; ") }));
    let meets = order.iter().filter(|&&k| check(content, k).missing().is_empty()).count();
    let empty = (1..=crate::dungeon::MAX_DANGER).filter(|&x| content.dungeons.iter().all(|d| d.danger != x)).count();
    out.push_str(&format!("\n{} dungeons; {meets} meet the phase 8 standard; {empty} of {} danger levels have no dungeon.\n", content.dungeons.len(), crate::dungeon::MAX_DANGER));
    out
}
