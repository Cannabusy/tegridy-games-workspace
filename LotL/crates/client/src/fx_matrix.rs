//! The visual effects coverage matrix (S58, amendment P121-A section 8), worked out from the
//! code and content rather than written by hand: for each class and each of its abilities
//! (the base ability and its three styles), what each visual stage draws, or PLACEHOLDER
//! where nothing fitting is drawn, or PROCEDURAL where shapes stand in for art.
//!
//! `LOTL_FX_MATRIX=path cargo test --release -p lw-client fx_matrix` writes it as Markdown
//! (`docs/fx-coverage-matrix.md`); otherwise it only checks that no physical object (a thrown
//! thing, a summon, a deployed device) is drawn as a plain circle.

use lw_shared::class::{Ability, ABILITY_STYLES, CLASSES, CLASS_COUNT, NO_STATUS, STYLES, STYLE_NAMES};
use lw_shared::content::Content;
use lw_shared::device::{DeviceDef, FOLLOW, THROWN};
use lw_shared::status;
use std::path::Path;

const PH: &str = "PLACEHOLDER";
const PROC: &str = "PROCEDURAL";

struct Pack {
    content: Content,
    props: crate::props::Props,
    icons: String,
}

fn pack() -> Pack {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content");
    Pack {
        content: Content::load(&dir).unwrap(),
        props: crate::props::Props::load(&dir.join("sprites")),
        icons: std::fs::read_to_string(dir.join("sprites/items/index.json")).unwrap(),
    }
}

/// A shot in flight: its sprite sheet, or the shape the client draws for it.
fn shot_art(p: &Pack, sid: u16) -> String {
    let s = p.content.shot(sid);
    match &s.sprite {
        Some(sp) => format!("{} ({})", s.id, sp.file),
        None => format!("{PROC}: {} drawn as a {:?} shape", s.id, s.shape),
    }
}

/// The flash where an attack leaves its owner (`game.rs`, the volley's first frame).
fn cast_art(p: &Pack, sid: u16) -> String {
    let s = p.content.shot(sid);
    match s.id.as_str() {
        id if id.ends_with("-round") => "fx-muzzle (scifi/muzzle-flash, turned to the shot)".into(),
        "shield-wave" => "holy-shield effect".into(),
        "spell-spark" => "dark-burst effect".into(),
        _ => match crate::fxpick::cast(s) {
            Some(b) => crate::props::BURSTS[b as usize].0.to_string(),
            None => "none: the swing or arrow is its own art".into(),
        },
    }
}

/// Where a shot strikes.
fn impact_art(p: &Pack, sid: u16) -> String {
    let s = p.content.shot(sid);
    if s.id == "wand-bolt" { "smite effect".into() } else { crate::props::BURSTS[crate::fxpick::impact(s) as usize].0.to_string() }
}

fn device_art(p: &Pack, d: &DeviceDef) -> String {
    if let Some(s) = d.skin {
        return format!("character skin {s}");
    }
    if d.mark.is_some() {
        return "telegraph shape (intended)".into();
    }
    match p.props.device(&d.id) {
        Some((_, true)) => format!("dv-{}.png (fitted over its reach, see-through)", d.id),
        Some((pr, false)) => format!("dv-{}.png (upright, {:.2} tiles)", d.id, pr.rise()),
        None => format!("{PH}: plain bead"),
    }
}

/// Which stage a device fills: the thing itself.
fn device_stage(d: &DeviceDef) -> &'static str {
    if d.motion == THROWN {
        "thrown object"
    } else if d.skin.is_some() || (d.motion == FOLLOW && d.hp > 0) || (d.hp > 0 && d.fire.is_none() && d.taunt) {
        "summon"
    } else if d.trigger.is_some() || d.hp > 0 || d.fire.is_some() {
        "deployed device"
    } else {
        "persistent effect"
    }
}

fn telegraph(d: &DeviceDef) -> String {
    let mut t = vec![];
    if d.trigger.is_some() {
        t.push("trigger ring once armed");
    }
    if d.pulse.is_some() && d.delay > 0 {
        t.push("filling disc until it goes off");
    } else if d.pulse.is_some() && d.trigger.is_none() {
        t.push("reach ring beating outward");
    }
    if d.motion == THROWN && d.fuse && d.burst.is_some() {
        t.push("blast reach ring filling as the fuse burns");
    }
    if t.is_empty() { "-".into() } else { format!("geometric (kept): {}", t.join("; ")) }
}

/// The burst a status taking hold on yourself plays (`game.rs`, S58 part 3), if any.
fn onset(s: u8) -> Option<&'static str> {
    match s {
        status::SPEEDY => Some("fx-haste (wind/air-burst)"),
        status::INVISIBLE => Some("fx-vanish (smoke/smoke-bomb)"),
        status::DAMAGING => Some("fx-power (status/power-up-aura)"),
        status::BERSERK => Some("fx-berserk (status/berserk)"),
        _ => None,
    }
}

/// Where each `MARK_FX` loop comes from (PVFX Foundry), in `status::SHOWN` order.
const MARK_SRC: [&str; 17] = [
    "status/slowed", "shadow/hex-sigil", "ui/debuff-arrow (amber, over the head)", "status/target-mark", "ui/guard-break", "status/bleeding",
    "status/electrified", "status/poisoned", "status/frozen-chill", "arcane/time-stop", "status/petrified",
    "status/power-up-aura", "ice/frost-armor", "status/berserk", "holy/regen-aura", "status/haste", "status/blessed",
];

/// The art a status shows on someone else (a protocol 122 mark), if it is one that is sent.
fn mark(s: u8) -> Option<String> {
    let i = status::SHOWN.iter().position(|&x| x == s)?;
    Some(format!("{} ({}) over them, sent as a protocol 122 mark", crate::props::MARK_FX[i].0, MARK_SRC[i]))
}

/// Statuses protocol 122 does not send to others (`status::SHOWN` leaves them out).
const NOT_SENT: &str = "(not sent to others: not in status::SHOWN)";

fn statuses(a: &Ability) -> String {
    let mut out = vec![];
    for (who, (s, _)) in [("self", a.on_self), ("allies", a.on_allies)] {
        if s == NO_STATUS {
            continue;
        }
        let name = status::NAMES[s as usize];
        out.push(match (s, who) {
            (status::DAMAGING, "self") => format!("{name} on self: sf-power (status/power-up-aura) at your feet"),
            (status::BERSERK, "self") => format!("{name} on self: sf-berserk (status/berserk) at your feet"),
            (status::HEALING, "self") => format!("{name} on self: sf-regen (holy/regen-aura) at your feet"),
            (status::ARMORED, "self") => format!("{name} on self: sf-armor (ice/frost-armor) round you"),
            (status::SPEEDY, "self") => format!("{name} on self: sf-haste (status/haste) at your feet, seen by you"),
            (status::INVISIBLE, "self") => format!("{name} on self: you drawn at 20% with fx-dust (smoke/dust-puff) left behind as you move, seen by you only"),
            _ => match mark(s) {
                Some(m) => format!("{name} on {who}: {m}"),
                None => format!("{name} on {who}: {PH} {NOT_SENT}"),
            },
        });
    }
    if a.on_hit.0 != NO_STATUS {
        let name = status::NAMES[a.on_hit.0 as usize];
        out.push(if a.on_hit.0 == status::STUNNED {
            format!("{name} on enemies: sf-stun (status/stun-stars)")
        } else {
            match mark(a.on_hit.0) {
                Some(m) => format!("{name} on enemies: {m}"),
                None => format!("{name} on enemies: {PH} {NOT_SENT}"),
            }
        });
    }
    if a.stun > 0 {
        out.push("Stunned on enemies: sf-stun (status/stun-stars)".to_string());
    }
    if a.ward > 0 {
        out.push("Warded: sf-ward (holy/shield-bubble) round you".to_string());
    }
    if out.is_empty() { "-".into() } else { out.join("; ") }
}

struct Row {
    class: &'static str,
    style: &'static str,
    a: &'static Ability,
    cells: Vec<(&'static str, String)>,
}

fn rows(p: &Pack) -> Vec<Row> {
    let mut out = vec![];
    for c in 0..CLASS_COUNT {
        let mut abilities: Vec<(&'static str, &'static Ability)> = vec![("base", &CLASSES[c].ability)];
        for s in 0..STYLES {
            abilities.push((STYLE_NAMES[c][s], &ABILITY_STYLES[c][s]));
        }
        for (style, a) in abilities {
            let mut cells: Vec<(&'static str, String)> = vec![];
            cells.push(("icon", if p.icons.contains(&format!("\"{}/", a.item)) { format!("{} item icons", a.item) } else { format!("{PH}: no item icon") }));
            // A blessing (heal, status to allies, cleanse) sends a ring for clients to draw:
            // `game.rs` draws it as the holy nova and the heal.
            let heal_burst = a.blesses();
            if heal_burst {
                cells.push(("cast", "holy-nova and heal effects".into()));
            }
            if a.shots > 0 {
                let sid = a.shot_in(&p.content);
                cells.push(("cast", cast_art(p, sid)));
                cells.push(("projectile", shot_art(p, sid)));
                cells.push(("impact", impact_art(p, sid)));
            } else if !heal_burst && a.device.is_empty() {
                let burst = onset(a.on_self.0).map(String::from).or_else(|| (!a.form.0.is_empty()).then(|| "fx-shift (nature/nature-cast)".to_string()));
                cells.push(("cast", burst.unwrap_or_else(|| format!("{PH}: nothing drawn when cast"))));
            }
            if a.blink > 0 {
                cells.push(("activation", if a.item == "Sheath" { "fx-dash (smoke/dash-dust) where it starts, fx-dash-in (movement/air-dash-burst) where it ends".to_string() } else { "fx-blink-out (arcane/blink-out) where it starts, fx-blink-in (arcane/teleport-in) where it ends".to_string() }));
            }
            if !a.form.0.is_empty() {
                let skin = p.content.forms.iter().find(|f| f.id == a.form.0).and_then(|f| f.skin);
                cells.push(("form", skin.map_or(format!("{PH}: no form skin"), |s| format!("form {} (skin {s})", a.form.0))));
            }
            if let Some(d) = p.content.devices.iter().find(|d| d.id == a.device) {
                cells.push((device_stage(d), format!("{}: {}", d.id, device_art(p, d))));
                let t = telegraph(d);
                if t != "-" {
                    cells.push(("telegraph", t));
                }
                if let Some(f) = d.fire {
                    cells.push(("projectile", shot_art(p, f.shot)));
                }
                if let Some(b) = d.burst {
                    let s = &p.content.shot(b.shot).id;
                    cells.push(("explosion", if s == "frag-shard" { format!("grenade-blast effect; shards: {}", shot_art(p, b.shot)) } else { format!("{}; {}", cast_art(p, b.shot), shot_art(p, b.shot)) }));
                }
                if let Some((k, ..)) = d.leaves {
                    let l = p.content.device(k);
                    cells.push(("ground object", format!("{}: {}", l.id, device_art(p, l))));
                }
                let gone = p.props.gone(&d.id).map(|b| crate::props::BURSTS[b as usize].0);
                cells.push(("expiry", if d.burst.is_some() { "goes off (explosion above)".into() } else { gone.map_or(format!("{PH}: vanishes"), |g| g.to_string()) }));
                if d.hp > 0 && d.burst.is_none() {
                    cells.push(("destruction", gone.map_or(format!("{PH}: vanishes when destroyed"), |g| g.to_string())));
                }
            }
            let st = statuses(a);
            if st != "-" {
                cells.push(("status", st));
            }
            out.push(Row { class: CLASSES[c].name, style, a, cells });
        }
    }
    out
}

/// Every physical object an ability puts in the world (thrown, summoned, deployed) is drawn
/// as itself, never as the plain bead.
#[test]
fn no_physical_object_is_a_circle() {
    let p = pack();
    let bare: Vec<String> = rows(&p)
        .iter()
        .flat_map(|r| r.cells.iter().filter(|(k, v)| matches!(*k, "thrown object" | "summon" | "deployed device" | "ground object") && v.contains(PH)).map(|(_, v)| format!("{} {}: {v}", r.class, r.a.name)))
        .collect();
    assert!(bare.is_empty(), "{bare:#?}");
}

#[test]
fn fx_matrix() {
    let p = pack();
    let rows = rows(&p);
    let (mut ph, mut pr) = (0, 0);
    let mut tally: std::collections::BTreeMap<String, usize> = Default::default();
    for r in &rows {
        for (k, v) in &r.cells {
            for part in v.split("; ") {
                if part.contains(PH) {
                    ph += 1;
                    let what = part.replace(&format!("{PH}: "), "").replace(&format!("{PH} "), "");
                    // Per device, the kind of gap; per status, the status itself.
                    let what = if matches!(*k, "expiry" | "destruction") { what.split(": ").last().unwrap_or("").to_string() } else { what };
                    *tally.entry(format!("{k}: {what}")).or_default() += 1;
                } else if part.contains(PROC) {
                    pr += 1;
                }
            }
        }
    }
    let Ok(path) = std::env::var("LOTL_FX_MATRIX") else { return };
    let mut md = String::new();
    md += "# Visual effects coverage matrix (S58, amendment P121-A section 8)\n\n";
    md += "Generated from the code and content by `crates/client/src/fx_matrix.rs`\n";
    md += "(`LOTL_FX_MATRIX=docs/fx-coverage-matrix.md cargo test --release -p lw-client fx_matrix`).\n";
    md += "Each ability (the base and its three styles) lists only the stages that apply to it.\n";
    md += "PLACEHOLDER: nothing fitting is drawn. PROCEDURAL: shapes drawn in code stand in for art\n";
    md += "(a cast ring, impact sparks, a status pulse). Telegraphs (reach, blast and warning rings)\n";
    md += "are geometric on purpose and are kept (amendment section 8).\n\n";
    md += &format!("Totals: {} abilities, {ph} PLACEHOLDER stage entries, {pr} PROCEDURAL.\n\n", rows.len());
    md += "## Remaining placeholders, most common first\n\n| Count | Stage: what is missing |\n|---|---|\n";
    let mut t: Vec<_> = tally.into_iter().collect();
    t.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    for (k, n) in t {
        md += &format!("| {n} | {k} |\n");
    }
    let mut last = "";
    for r in &rows {
        if r.class != last {
            md += &format!("\n## {}\n\n| Ability (style) | Item | Stage | Asset |\n|---|---|---|---|\n", r.class);
            last = r.class;
        }
        for (i, (k, v)) in r.cells.iter().enumerate() {
            let head = if i == 0 { format!("{} ({})", r.a.name, r.style) } else { String::new() };
            let item = if i == 0 { r.a.item } else { "" };
            md += &format!("| {head} | {item} | {k} | {} |\n", v.replace('|', "/"));
        }
    }
    md += "\n## Physical objects (part 1)\n\nThe things themselves, upright over their ground ring \
           (`tools/import_vfx.py` `OBJECTS`):\n\n\
           | Device | Art | Source |\n|---|---|---|\n\
           | frag-grenade | dv-frag-grenade.png, tumbles in flight | Grenade item icon (olive pineapple) |\n\
           | cluster-bomb, bomblet | dv-cluster-bomb.png, dv-bomblet.png | Grenade item icon (round bomb) |\n\
           | fire-bomb | dv-fire-bomb.png | Grenade item icon (fire grenade) |\n\
           | decoy | dv-decoy.png | the Hideout's training dummy (mannequin 1), small (Austin, 2026-12-16) |\n\
           | turret | dv-turret.png, 8 facings, turns to the nearest enemy in reach | SmallScaleInt 2D Fantasy Dungeon, Traps/Turret1 (Austin, 2026-12-16) |\n\
           | swarmling, leech-wisp | dv-swarmling.png, dv-leech-wisp.png | ghost wisp effect, violet / crimson |\n\
           | guardian | dv-guardian.png | golem sheet, ally blue, see-through |\n\
           | sentinel-eye | dv-sentinel-eye.png | beholder sheet, gilded |\n\
           \n## Effects (part 3)\n\nPVFX Foundry (CC0), `tools/import_vfx.py` `BURST_FX`, `STATUS_FX`, `GONE`:\n\n\
           | Key | Effect | Played |\n|---|---|---|\n\
           | fx-poof | impacts/death-poof | a summon, decoy or trap going |\n\
           | fx-wreck | explosions/small-explosion | a turret or drone going |\n\
           | fx-dispel | arcane/dispel | an aura running out |\n\
           | fx-blink-out, fx-blink-in | arcane/blink-out, arcane/teleport-in | a magic step's start and end (any player) |\n\
           | fx-dash, fx-dash-in | smoke/dash-dust, movement/air-dash-burst | a blade dash's start and end (any player) |\n\
           | fx-haste, fx-vanish, fx-power, fx-berserk | wind/air-burst, smoke/smoke-bomb, status/power-up-aura, status/berserk | Speedy, Invisible, Damaging, Berserk taking hold on you |\n\
           | fx-shift | nature/nature-cast | changing form |\n\
           | sf-stun | status/stun-stars | over a stunned enemy |\n\
           | sf-haste, sf-ward, sf-cloak | status/haste, holy/shield-bubble, scifi/cloak-shimmer | on you while Speedy, Warded, Invisible |\n";
    std::fs::write(path, md).unwrap();
}
