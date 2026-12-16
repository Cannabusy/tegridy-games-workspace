//! The inspectors: one per kind of content. Each draws its fields and edits the working copy
//! of the content pack in place; the caller re-checks the pack after any change.

use crate::kit::*;
use lw_kernel::content::*;
use lw_kernel::monster::*;
use lw_kernel::shot::*;
use std::path::Path as FsPath;

pub const TABS: [&str; 6] = ["Enemies", "Shots", "Skins", "Rigs", "Places", "Dungeons"];
pub const ENEMIES: usize = 0;
pub const SHOTS: usize = 1;
pub const SKINS: usize = 2;
pub const RIGS: usize = 3;
/// Points of interest: prefab places the realm generator stamps onto the map and joins by road.
pub const PLACES: usize = 4;
/// Dungeons' layout overlays (`lw_shared::layout`, EDIT-003): hand edits on generated maps.
pub const DUNGEONS: usize = 5;

/// The pack being edited, and where in it the editor is looking.
pub struct Edit {
    pub content: Content,
    pub tab: usize,
    pub sel: [usize; 6],
    /// The Dungeons stage's tools (`layouts.rs`).
    pub lt: crate::layouts::Tools,
    /// The tile the Places painter lays with the left button: a place in `POI_LEGEND`.
    pub brush: usize,
    pub phase: usize,
    pub attack: usize,
    pub layer: usize,
    pub clip: usize,
    /// The sub-tab of the skin and rig inspectors.
    pub part: usize,
    /// Which clip the preview plays: a place in the rig's list.
    pub preview: usize,
    /// Every folder of sheets under `content/sprites`.
    pub folders: Vec<String>,
    pub sprites_dir: std::path::PathBuf,
    pub import_from: usize,
    pub status: (String, u32),
    pub dirty: bool,
}

/// A number field on any integer: the kit works in `i64`.
macro_rules! num {
    ($ui:expr, $label:expr, $field:expr, $range:expr, $step:expr, $div:expr, $unit:expr) => {{
        let mut v = $field as i64;
        let changed = $ui.number($label, &mut v, $range, $step, $div, $unit);
        $field = v as _;
        changed
    }};
}

/// Folders under `root` that hold PNG sheets, as paths relative to it with `/` between parts.
pub fn scan_folders(root: &FsPath) -> Vec<String> {
    fn walk(dir: &FsPath, rel: &str, out: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        let mut has_png = false;
        let mut subs = Vec::new();
        for e in entries.flatten() {
            let name = e.file_name().to_string_lossy().to_string();
            if e.path().is_dir() {
                subs.push(name);
            } else if name.to_ascii_lowercase().ends_with(".png") {
                has_png = true;
            }
        }
        if has_png && !rel.is_empty() {
            out.push(rel.to_string());
        }
        subs.sort();
        for s in subs {
            walk(&dir.join(&s), &if rel.is_empty() { s.clone() } else { format!("{rel}/{s}") }, out);
        }
    }
    let mut out = Vec::new();
    walk(root, "", &mut out);
    out
}

/// The width of a PNG, read from its header without decoding it.
fn png_width(path: &FsPath) -> Option<u32> {
    use std::io::Read;
    let mut head = [0u8; 24];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    (&head[1..4] == b"PNG").then(|| u32::from_be_bytes([head[16], head[17], head[18], head[19]]))
}

impl Edit {
    pub fn new(content: Content, sprites: &FsPath) -> Edit {
        Edit { content, tab: 0, sel: [0; 6], lt: crate::layouts::Tools::new(sprites), brush: 1, phase: 0, attack: 0, layer: 0, clip: 0, part: 0, preview: 0, folders: scan_folders(sprites), sprites_dir: sprites.to_path_buf(), import_from: 0, status: (String::new(), SOFT), dirty: false }
    }

    pub fn say(&mut self, text: impl Into<String>, color: u32) {
        self.status = (text.into(), color);
    }

    fn count(&self, tab: usize) -> usize {
        [self.content.monsters.len(), self.content.shots.len(), self.content.skins.len(), self.content.rigs.len(), self.content.pois.len(), self.content.dungeons.len()][tab]
    }

    /// Keep every selection inside its list.
    pub fn settle(&mut self) {
        for tab in 0..TABS.len() {
            self.sel[tab] = self.sel[tab].min(self.count(tab).saturating_sub(1));
        }
        if let Some(m) = self.content.monsters.get(self.sel[ENEMIES]) {
            self.phase = self.phase.min(m.phases.len().saturating_sub(1));
            self.attack = self.attack.min(m.phases.get(self.phase).map_or(0, |p| p.attacks.len().saturating_sub(1)));
        }
        if let Some(k) = self.content.skins.get(self.sel[SKINS]) {
            self.layer = self.layer.min(k.layers.len().saturating_sub(1));
        }
        if let Some(r) = self.content.rigs.get(self.sel[RIGS]) {
            self.clip = self.clip.min(r.clips.len().saturating_sub(1));
        }
    }

    /// The skin the preview shows for the current tab, and its rig.
    pub fn preview_skin(&self) -> Option<usize> {
        match self.tab {
            SKINS => Some(self.sel[SKINS]),
            RIGS => self.content.skins.iter().position(|k| k.rig as usize == self.sel[RIGS]),
            ENEMIES => self.content.monsters.get(self.sel[ENEMIES]).map(|m| m.skin as usize),
            _ => None,
        }
    }

    /// The list on the left, with New, Copy and Delete under it.
    pub fn list(&mut self, ui: &mut Ui, rows: i32) {
        let c = &self.content;
        let (items, marks): (Vec<String>, Vec<u32>) = match self.tab {
            ENEMIES => c.monsters.iter().map(|m| (m.name.clone(), if m.boss { RESIN } else { 0 })).unzip(),
            SHOTS => c.shots.iter().map(|s| (s.name.clone(), s.color | 0x01_000000)).unzip(),
            SKINS => c.skins.iter().map(|k| (k.id.clone(), 0)).unzip(),
            PLACES => c.pois.iter().map(|p| (p.name.clone(), [0, 0, 0, 0, 0xFF9A3A, 0xFF3B30][p.rings.1.min(5) as usize])).unzip(),
            // Marked: has hand edits; greyed: the Abyss, which takes none yet.
            DUNGEONS => c.dungeons.iter().map(|d| (d.name.clone(), if c.layouts.iter().any(|o| o.dungeon == d.id && !o.edits.is_empty()) { ACCENT | 0x01_000000 } else if d.legendary { MUTE | 0x01_000000 } else { 0 })).unzip(),
            _ => c.rigs.iter().map(|r| (r.id.clone(), 0)).unzip(),
        };
        let tab = self.tab;
        ui.scope(900 + tab as u64);
        if ui.list("entries", &items, &marks, &mut self.sel[tab], rows) {
            (self.phase, self.attack, self.layer, self.clip, self.preview) = (0, 0, 0, 0, 0);
            self.lt.home = None;
        }
        // Dungeons are made in world.json; here only their layouts are edited.
        if tab == DUNGEONS {
            return;
        }
        let i = self.sel[tab];
        match ui.buttons(&["New", "Copy", "Delete"]) {
            Some(act @ (0 | 1)) => {
                let c = &mut self.content;
                let copy = act == 1 && i < items.len();
                match tab {
                    ENEMIES => {
                        let mut m = if copy { c.monsters[i].clone() } else { MonsterDef::new("", "New enemy") };
                        m.name = if copy { format!("{} copy", m.name) } else { m.name };
                        m.id = fresh_id(&m.name, c.monsters.iter().map(|m| m.id.as_str()));
                        c.monsters.push(m);
                    }
                    SHOTS => {
                        let mut s = if copy { c.shots[i].clone() } else { ShotDef::new("", "New shot") };
                        s.name = if copy { format!("{} copy", s.name) } else { s.name };
                        s.id = fresh_id(&s.name, c.shots.iter().map(|s| s.id.as_str()));
                        c.shots.push(s);
                    }
                    PLACES => {
                        let mut p = if copy { c.pois[i].clone() } else { lw_kernel::terrain::PoiDef::new("place") };
                        p.name = if copy { format!("{} copy", p.name) } else { "New place".into() };
                        p.id = fresh_id(&p.name, c.pois.iter().map(|p| p.id.as_str()));
                        c.pois.push(p);
                    }
                    SKINS => {
                        let mut k = if copy { c.skins[i].clone() } else { Skin::new("", 0) };
                        k.id = fresh_id(&if copy { k.id.clone() } else { "skin".into() }, c.skins.iter().map(|k| k.id.as_str()));
                        c.skins.push(k);
                    }
                    _ => {
                        let mut r = if copy { c.rigs[i].clone() } else { Rig::new("") };
                        r.id = fresh_id(&if copy { r.id.clone() } else { "rig".into() }, c.rigs.iter().map(|r| r.id.as_str()));
                        c.rigs.push(r);
                    }
                }
                self.sel[tab] = self.count(tab) - 1;
                ui.st.changed = true;
            }
            Some(2) if i < items.len() => {
                let c = &mut self.content;
                let done = match tab {
                    ENEMIES if c.monsters.len() > 1 => c.remove_enemy(i),
                    SHOTS if c.shots.len() > 1 => c.remove_shot(i),
                    SKINS => c.remove_skin(i),
                    PLACES => {
                        c.pois.remove(i);
                        Ok(())
                    }
                    RIGS => c.remove_rig(i),
                    _ => Err("it is the last one".into()),
                };
                match done {
                    Ok(()) => ui.st.changed = true,
                    Err(why) => self.say(format!("Cannot delete \"{}\": {why}.", items[i]), EMBER),
                }
            }
            _ => {}
        }
    }

    pub fn inspector(&mut self, ui: &mut Ui) {
        self.settle();
        match self.tab {
            ENEMIES => self.enemy(ui),
            SHOTS => self.shot(ui),
            SKINS => self.skin(ui),
            PLACES => self.place(ui),
            DUNGEONS => self.dungeon_layout(ui),
            _ => self.rig(ui),
        }
    }

    fn dungeon_layout(&mut self, ui: &mut Ui) {
        use crate::layouts::*;
        let i = self.sel[DUNGEONS];
        let Some(d) = self.content.dungeons.get(i).cloned() else { return };
        ui.scope(8000 + i as u64);
        ui.heading("Dungeon layout");
        ui.note(&format!("{}  ({})", d.name, d.id), SOFT);
        if d.legendary {
            ui.note("The Abyss's stages take no overlay yet.", MUTE);
            return;
        }
        let n_edits = self.content.layouts.iter().find(|o| o.dungeon == d.id).map_or(0, |o| o.edits.len());
        ui.number("Preview seed", &mut self.lt.seed, (0, 9999), 1, 1, "");
        ui.heading("Tool");
        let mut tool = self.lt.tool;
        if ui.choice("Left button", &mut tool, &TOOLS) {
            self.lt.home = None;
        }
        self.lt.tool = tool;
        match self.lt.tool {
            GROUND => {
                let kinds: Vec<&str> = lw_kernel::layout::KINDS.iter().map(|(id, _)| *id).collect();
                ui.choice("Ground", &mut self.lt.kind, &kinds);
            }
            PROP => {
                let names = self.lt.prop_names(d.style);
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                ui.choice("Prop", &mut self.lt.prop, &names);
            }
            _ => {}
        }
        if matches!(self.lt.tool, GROUND | BARE) {
            let sizes: Vec<String> = SIZES.iter().map(|s| format!("{s} x {s}")).collect();
            let sizes: Vec<&str> = sizes.iter().map(String::as_str).collect();
            ui.choice("Brush", &mut self.lt.size, &sizes);
        }
        let mut anchor = self.lt.corner as usize;
        ui.choice("Count from", &mut anchor, &["Nearest room", "Map corner"]);
        self.lt.corner = anchor == 1;
        ui.heading("Edits");
        ui.note(&format!("{n_edits} edit(s) on this dungeon"), SOFT);
        match ui.buttons(&["Undo", "Remove all"]) {
            Some(0) => self.undo_layout(ui),
            Some(1) if n_edits > 0 => {
                if let Some(o) = self.content.layouts.iter_mut().find(|o| o.dungeon == d.id) {
                    o.edits.clear();
                    ui.st.changed = true;
                }
            }
            _ => {}
        }
        for line in [
            "Edits are laid on every opening's fresh map,",
            "counted from the nearest room, so they follow",
            "it on other seeds. A map an edit would break",
            "(entrance, boss or a spawn walled in, the way",
            "through blocked) gets the plain map instead.",
            "Props are looks only; walls and lava block.",
        ] {
            ui.note(line, MUTE);
        }
    }

    /// Take back the last edit on the selected dungeon's layout.
    pub fn undo_layout(&mut self, ui: &mut Ui) {
        let Some(id) = self.content.dungeons.get(self.sel[DUNGEONS]).map(|d| d.id.clone()) else { return };
        if let Some(o) = self.content.layouts.iter_mut().find(|o| o.dungeon == id) {
            if o.edits.pop().is_some() {
                ui.st.changed = true;
            }
        }
    }

    fn place(&mut self, ui: &mut Ui) {
        use lw_kernel::terrain::{POI_KEEP, POI_LEGEND, POI_MAX_SIDE};
        let i = self.sel[PLACES];
        let Some(p) = self.content.pois.get_mut(i) else {
            ui.note("No places yet. New makes one.", MUTE);
            return;
        };
        ui.scope(7000 + i as u64);
        ui.heading("Point of interest");
        ui.text("Name", &mut p.name);
        ui.text("Id", &mut p.id);
        let (mut lo, mut hi) = (p.rings.0 as i64, p.rings.1 as i64);
        ui.number("Nearest ring", &mut lo, (1, 5), 1, 1, "(1 safe .. 5 hardest)");
        ui.number("Farthest ring", &mut hi, (lo, 5), 1, 1, "");
        p.rings = (lo as u8, hi.max(lo) as u8);
        num!(ui, "How many", p.count, (0, 50), 1, 1, "per realm (tries)");
        let (mut w, mut h) = (p.w as i64, p.h as i64);
        let resized = ui.number("Width", &mut w, (1, POI_MAX_SIDE as i64), 1, 1, "tiles") | ui.number("Height", &mut h, (1, POI_MAX_SIDE as i64), 1, 1, "tiles");
        if resized {
            // Keep what was painted where it still fits.
            let (w, h) = (w as usize, h as usize);
            let mut cells = vec![POI_KEEP; w * h];
            for y in 0..h.min(p.h as usize) {
                for x in 0..w.min(p.w as usize) {
                    cells[y * w + x] = p.cells[y * p.w as usize + x];
                }
            }
            p.camps.retain(|&(x, y)| (x as usize) < w && (y as usize) < h);
            (p.w, p.h, p.cells) = (w as u8, h as u8, cells);
        }
        ui.heading("Brush");
        let names: Vec<String> = POI_LEGEND.iter().map(|&(ch, t)| match ch {
            '.' => "Keep the ground".to_string(),
            'M' => "Monster camp".to_string(),
            _ => lw_kernel::terrain::TILE_NAMES[t as usize].to_string(),
        }).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        ui.choice("Paint with", &mut self.brush, &names);
        for line in [
            "Left button paints, right button clears back",
            "to whatever ground the place lands on.",
            "Walls block movement and bullets.",
            "A camp fills with monsters of the ring it lands in.",
            "",
            "The realm generator places each one in its rings,",
            "on dry land, apart from the others,",
            "then runs a road to it.",
        ] {
            ui.note(line, MUTE);
        }
    }

    fn enemy(&mut self, ui: &mut Ui) {
        let (shots, skins): (Vec<String>, Vec<String>) = (self.content.shots.iter().map(|s| s.name.clone()).collect(), self.content.skins.iter().map(|k| k.id.clone()).collect());
        let (shots, skins): (Vec<&str>, Vec<&str>) = (shots.iter().map(String::as_str).collect(), skins.iter().map(String::as_str).collect());
        let i = self.sel[ENEMIES];
        let Some(m) = self.content.monsters.get_mut(i) else { return };
        ui.scope(i as u64);
        ui.heading("Enemy");
        ui.text("Name", &mut m.name);
        ui.text("Id", &mut m.id);
        let mut skin = m.skin as usize;
        ui.choice("Skin", &mut skin, &skins);
        m.skin = skin as u16;
        ui.toggle("Boss", &mut m.boss);
        num!(ui, "Health", m.hp_pct, (1, 1_000_000), 10, 1, "% of its tier");
        num!(ui, "Reward", m.reward_pct, (0, 1_000_000), 10, 1, "% of its tier");
        num!(ui, "Hit size", m.radius_x10, (1, 60), 1, 10, "tiles radius");
        num!(ui, "Notices at", m.aggro, (1, 40), 1, 1, "tiles");

        ui.heading("Phases: what it does as its health falls");
        let labels: Vec<String> = m.phases.iter().enumerate().map(|(k, p)| format!("{}: {}%", k + 1, p.below_pct)).collect();
        if ui.tabs(&labels, &mut self.phase, (m.phases.len() < 6).then_some("+")) {
            let last = m.phases.last().cloned().unwrap_or(Phase::new());
            m.phases.push(Phase { below_pct: (last.below_pct / 2).max(1), ..last });
            (self.phase, self.attack) = (m.phases.len() - 1, 0);
            ui.st.changed = true;
        }
        let pi = self.phase.min(m.phases.len() - 1);
        ui.scope((i * 16 + pi + 1) as u64);
        let (above, below_next) = (if pi > 0 { m.phases[pi - 1].below_pct as i64 - 1 } else { 100 }, m.phases.get(pi + 1).map_or(1, |n| n.below_pct as i64 + 1));
        let p = &mut m.phases[pi];
        if pi == 0 {
            ui.note("Phase 1 starts at full health.", MUTE);
        } else {
            num!(ui, "Starts below", p.below_pct, (below_next.min(above), above), 1, 1, "% health");
        }
        let (mut kind, mut dist) = (p.movement.index(), p.movement.distance().max(1) as i64);
        ui.choice("Movement", &mut kind, &["Close in and hold", "Circle the target", "Stand still", "Keep away", "Hold, then rush", "Blink round the target"]);
        if kind != 2 {
            ui.number("Distance", &mut dist, (0, 40), 1, 1, "tiles");
            num!(ui, "Speed", p.speed_pct, (0, 1000), 10, 1, "% of normal");
        }
        p.movement = Move::of(kind, dist as i32);
        if m.phases.len() > 1 && ui.buttons(&["Remove this phase"]).is_some() {
            m.phases.remove(pi);
            m.phases[0].below_pct = 100;
            (self.phase, self.attack) = (pi.saturating_sub(1), 0);
            ui.st.changed = true;
            return;
        }

        ui.heading("Attacks in this phase");
        let p = &mut m.phases[pi];
        let labels: Vec<String> = p.attacks.iter().enumerate().map(|(k, a)| format!("{} {}", k + 1, shots.get(a.shot as usize).copied().unwrap_or("?").split(' ').next().unwrap_or(""))).collect();
        if ui.tabs(&labels, &mut self.attack, (p.attacks.len() < 6).then_some("+")) {
            p.attacks.push(p.attacks.last().cloned().unwrap_or(Attack::new(0)));
            self.attack = p.attacks.len() - 1;
            ui.st.changed = true;
        }
        let ai = self.attack.min(p.attacks.len().saturating_sub(1));
        let Some(a) = p.attacks.get_mut(ai) else {
            ui.note("No attacks: it only moves.", MUTE);
            return;
        };
        ui.scope((i * 4096 + pi * 64 + ai + 1) as u64);
        let mut shot = a.shot as usize;
        ui.choice("Shot", &mut shot, &shots);
        a.shot = shot as u16;
        num!(ui, "Bullets", a.count, (1, 64), 1, 1, "");
        num!(ui, "Spread", a.spread_x10, (0, 3600), 10, 10, if a.count > 1 && a.spread_x10 == 0 { "0 = a full ring" } else { "degrees apart" });
        let every = format!("ticks  ({:.2} s)", a.period as f32 / 30.0);
        num!(ui, "Every", a.period, (1, 6000), 1, 1, &every);
        num!(ui, "Delay", a.offset, (0, 6000), 1, 1, "ticks into the cycle");
        let (mut aim, mut angle) = (a.aim.index(), a.aim.angle() as i64);
        ui.choice("Aim", &mut aim, &["At the target", "Spinning", "Fixed direction", "Random"]);
        ui.number(["Offset", "Turn", "Direction", "Arc"][aim.min(3)], &mut angle, (-3600, 3600), 10, 10, ["degrees off target", "degrees each volley", "degrees on the compass", "degrees round the target"][aim.min(3)]);
        a.aim = Aim::of(aim, angle as i32);
        num!(ui, "Damage", a.dmg_pct, (0, 5000), 10, 1, "% of its tier");
        if ui.buttons(&["Remove this attack"]).is_some() {
            p.attacks.remove(ai);
            self.attack = ai.saturating_sub(1);
            ui.st.changed = true;
        }
    }

    fn shot(&mut self, ui: &mut Ui) {
        let i = self.sel[SHOTS];
        let Some(d) = self.content.shots.get_mut(i) else { return };
        ui.scope(i as u64);
        ui.heading("Shot");
        ui.text("Name", &mut d.name);
        ui.text("Id", &mut d.id);
        num!(ui, "Speed", d.speed_x10, (1, 600), 5, 10, "tiles a second");
        let life = format!("ticks  ({:.2} s)", d.life as f32 / 30.0);
        num!(ui, "Lives for", d.life, (1, 600), 1, 1, &life);
        num!(ui, "Size", d.radius_x10, (1, 50), 1, 10, "tiles radius");
        ui.note(&format!("Reaches {:.1} tiles.", d.range() as f32 / lw_kernel::fx::ONE as f32), MUTE);
        ui.heading("Look");
        let mut shape = SHAPES.iter().position(|s| *s == d.shape).unwrap_or(0);
        ui.choice("Shape", &mut shape, &SHAPE_NAMES);
        d.shape = SHAPES[shape];
        ui.color("Colour", &mut d.color);
        ui.toggle("Spins", &mut d.spin);
        ui.heading("Flight");
        ui.toggle("Pierces", &mut d.pierce);
        let mut kind = d.path.index();
        if ui.choice("Path", &mut kind, &["Straight", "Wave", "Boomerang", "Speeds up or slows", "Curves", "Figure of eight", "Orbits"]) {
            d.path = Path::of(kind);
        }
        match &mut d.path {
            Path::Wave { amp_x100, period, stagger } => {
                num!(ui, "Width", *amp_x100, (0, 1000), 5, 100, "tiles to each side");
                num!(ui, "Period", *period, (2, 600), 1, 1, "ticks a weave");
                let mut deg = (*stagger as u32 * 360 / 65536) as u16;
                num!(ui, "Stagger", deg, (0, 359), 15, 1, "degrees later in the weave, each bullet");
                *stagger = (deg as u32 * 65536 / 360) as u16;
                ui.note("Every other bullet weaves the opposite way.", MUTE);
            }
            Path::Accel { x10, delay, cap_x10 } => {
                num!(ui, "Change", *x10, (-2000, 2000), 5, 10, "tiles/s each second");
                num!(ui, "Starts after", *delay, (0, 600), 1, 1, "ticks");
                num!(ui, "Speed limit", *cap_x10, (0, 600), 5, 10, "tiles/s (0: none)");
                ui.note("Negative slows it to the limit, or to a stop.", MUTE);
            }
            Path::Curve { deg_x10, delay, stop } => {
                num!(ui, "Turns", *deg_x10, (-7200, 7200), 50, 10, "degrees a second");
                num!(ui, "Starts after", *delay, (0, 600), 1, 1, "ticks");
                num!(ui, "Turns for", *stop, (0, 6000), 1, 1, "ticks (0: for good)");
                ui.note("Every other bullet turns the opposite way.", MUTE);
            }
            Path::Loop { size_x100, period } => {
                num!(ui, "Size", *size_x100, (10, 6000), 10, 100, "tiles");
                num!(ui, "Period", *period, (2, 600), 1, 1, "ticks a loop");
            }
            Path::Orbit { deg_x10, radius_x100 } => {
                num!(ui, "Turns", *deg_x10, (-7200, 7200), 50, 10, "degrees a second");
                num!(ui, "Radius", *radius_x100, (10, 6000), 10, 100, "tiles");
            }
            Path::Beam { length_x100, every } => {
                num!(ui, "Length", *length_x100, (50, 4000), 50, 100, "tiles");
                num!(ui, "Hurts every", *every, (2, 600), 1, 1, "ticks");
                ui.note("A line that stays for the shot's life. Radius is half its width.", MUTE);
            }
            Path::Boomerang => ui.note("Flies out for half its life, then back.", MUTE),
            Path::Straight => {}
        }
    }

    /// A role's clip as a choice: the first option is "leave it to the rig" (or "none").
    fn role_rows(ui: &mut Ui, roles: &mut Roles, clips: &[Clip], first: impl Fn(usize) -> String) {
        for (r, role) in ROLES.iter().enumerate() {
            let options: Vec<String> = std::iter::once(first(r)).chain(clips.iter().map(|c| c.name.clone())).collect();
            let options: Vec<&str> = options.iter().map(String::as_str).collect();
            let mut pick = roles[r].map_or(0, |c| c as usize + 1).min(clips.len());
            ui.choice(role, &mut pick, &options);
            roles[r] = pick.checked_sub(1).map(|c| c as u8);
        }
    }

    fn skin(&mut self, ui: &mut Ui) {
        let rigs: Vec<String> = self.content.rigs.iter().map(|r| r.id.clone()).collect();
        let rigs: Vec<&str> = rigs.iter().map(String::as_str).collect();
        let folders: Vec<&str> = self.folders.iter().map(String::as_str).collect();
        let i = self.sel[SKINS];
        let Some(k) = self.content.skins.get_mut(i) else { return };
        ui.scope(i as u64);
        ui.heading("Skin: how something looks");
        ui.text("Id", &mut k.id);
        let mut rig = k.rig as usize;
        if ui.choice("Rig", &mut rig, &rigs) {
            // Another rig has other clips: the overrides no longer mean anything.
            k.roles = [None; ROLES.len()];
            self.preview = 0;
        }
        k.rig = rig as u16;
        num!(ui, "Size", k.scale_pct, (5, 2000), 5, 100, "x its natural size");
        num!(ui, "Bobs", k.bob_x100, (0, 200), 1, 100, "tiles up and down");
        let mut part = self.part.min(1);
        ui.gap(6);
        ui.tabs(&["Layers".to_string(), "Clips for roles".to_string()], &mut part, None);
        self.part = part;
        let rig_def = self.content.rigs.get(rig).cloned();
        let k = &mut self.content.skins[i];
        if part == 1 {
            ui.note("Blank leaves the choice to the rig.", MUTE);
            let clips = rig_def.as_ref().map_or(&[][..], |r| &r.clips);
            let named = |r: usize| rig_def.as_ref().and_then(|d| d.roles[r].and_then(|c| d.clips.get(c as usize))).map_or("(rig: none)".to_string(), |c| format!("(rig: {})", c.name));
            Edit::role_rows(ui, &mut k.roles, clips, named);
            return;
        }
        ui.heading("Layers, drawn bottom first");
        let labels: Vec<String> = k.layers.iter().enumerate().map(|(n, l)| format!("{} {}", n + 1, l.folder.rsplit('/').next().unwrap_or(""))).collect();
        let mut row_start = 0;
        // Four tabs a row, so their names can be read.
        while row_start < labels.len().max(1) {
            let end = (row_start + 4).min(labels.len());
            let mut local = self.layer.wrapping_sub(row_start);
            let add = end == labels.len() && k.layers.len() < 16;
            if ui.tabs(&labels[row_start..end], &mut local, add.then_some("+")) {
                k.layers.push(Layer { folder: folders.first().copied().unwrap_or("").to_string(), tint: 0xFFFFFF, gain_pct: 100 });
                self.layer = k.layers.len() - 1;
                ui.st.changed = true;
            } else if local < end - row_start {
                self.layer = row_start + local;
            }
            row_start += 4;
        }
        let li = self.layer.min(k.layers.len().saturating_sub(1));
        let Some(l) = k.layers.get_mut(li) else {
            ui.note("No layers yet: press + to add one.", MUTE);
            return;
        };
        ui.scope((i * 64 + li + 1) as u64);
        let mut folder = folders.iter().position(|f| *f == l.folder).unwrap_or(usize::MAX);
        if ui.choice("Sheets", &mut folder, &folders) {
            l.folder = folders.get(folder).copied().unwrap_or("").to_string();
        }
        if folder == usize::MAX {
            ui.note(&format!("\"{}\" is not under content/sprites.", l.folder), EMBER);
        }
        ui.color("Tint", &mut l.tint);
        num!(ui, "Brightness", l.gain_pct, (0, 400), 5, 100, "x");
        ui.note("Grey art takes its colour from the tint.", MUTE);
        match ui.buttons(&["Move down", "Move up", "Remove"]) {
            Some(0) if li > 0 => {
                k.layers.swap(li, li - 1);
                self.layer = li - 1;
                ui.st.changed = true;
            }
            Some(1) if li + 1 < k.layers.len() => {
                k.layers.swap(li, li + 1);
                self.layer = li + 1;
                ui.st.changed = true;
            }
            Some(2) => {
                k.layers.remove(li);
                self.layer = li.saturating_sub(1);
                ui.st.changed = true;
            }
            _ => {}
        }
    }

    fn rig(&mut self, ui: &mut Ui) {
        let owned = self.folders.clone();
        let folders: Vec<&str> = owned.iter().map(String::as_str).collect();
        let i = self.sel[RIGS];
        if i >= self.content.rigs.len() {
            return;
        }
        ui.scope(i as u64);
        ui.heading("Rig: how a family of sheets is laid out");
        ui.text("Id", &mut self.content.rigs[i].id);
        let mut part = self.part.min(2);
        ui.tabs(&["Layout".to_string(), "Clips".to_string(), "Roles".to_string()], &mut part, None);
        self.part = part;
        let r = &mut self.content.rigs[i];
        match part {
            0 => {
                num!(ui, "Cell width", r.cell.0, (1, 1024), 1, 1, "pixels");
                num!(ui, "Cell height", r.cell.1, (1, 1024), 1, 1, "pixels");
                num!(ui, "Feet at x", r.anchor.0, (-1024, 2048), 1, 1, "pixels into a cell");
                num!(ui, "Feet at y", r.anchor.1, (-1024, 2048), 1, 1, "pixels into a cell");
                const DIRS: [u8; 5] = [1, 4, 8, 16, 32];
                let mut d = DIRS.iter().position(|&n| n == r.dirs).unwrap_or(2);
                ui.choice("Facings", &mut d, &["1 (no facing)", "4", "8", "16", "32"]);
                r.dirs = DIRS[d];
                num!(ui, "Row 1 faces", r.first_deg, (0, 359), 45, 1, "deg: 0 right, 90 down");
                ui.toggle("Clockwise", &mut r.clockwise);
                num!(ui, "One tile is", r.tile_px, (1, 1024), 1, 1, "of its pixels");
                ui.toggle("Smooth", &mut r.smooth);
                ui.note("Smooth for painted art; off keeps pixel art hard.", MUTE);
                ui.note("Each sheet: a row per facing, a column per frame.", MUTE);
            }
            1 => {
                let names: Vec<String> = r.clips.iter().map(|c| format!("{}  ({} frames)", c.name, c.frames)).collect();
                let names: Vec<&str> = names.iter().map(String::as_str).collect();
                let mut ci = self.clip.min(r.clips.len().saturating_sub(1));
                if ui.choice("Clip", &mut ci, &names) {
                    self.preview = ci;
                }
                self.clip = ci;
                if let Some(c) = r.clips.get_mut(ci) {
                    ui.scope((i * 256 + ci + 1) as u64);
                    ui.text("Name", &mut c.name);
                    ui.text("File", &mut c.file);
                    num!(ui, "Frames", c.frames, (1, 256), 1, 1, "columns in the sheet");
                    let secs = format!("a second  ({:.2} s long)", c.frames as f32 / c.fps.max(1) as f32);
                    num!(ui, "Speed", c.fps, (1, 60), 1, 1, &secs);
                    ui.toggle("Loops", &mut c.looping);
                }
                match ui.buttons(&["Add a clip", "Remove this clip"]) {
                    Some(0) => {
                        r.clips.push(Clip { name: format!("Clip{}", r.clips.len() + 1), file: format!("Clip{}.png", r.clips.len() + 1), frames: 1, fps: 12, looping: true });
                        self.clip = r.clips.len() - 1;
                        ui.st.changed = true;
                    }
                    Some(1) if ci < r.clips.len() => {
                        r.clips.remove(ci);
                        // Roles count clips by position: here and in every skin on this rig.
                        let fix = |roles: &mut Roles| roles.iter_mut().for_each(|c| *c = c.filter(|&c| c as usize != ci).map(|c| c - (c as usize > ci) as u8));
                        fix(&mut r.roles);
                        self.content.skins.iter_mut().filter(|k| k.rig as usize == i).for_each(|k| fix(&mut k.roles));
                        (self.clip, self.preview) = (ci.saturating_sub(1), 0);
                        ui.st.changed = true;
                        return;
                    }
                    _ => {}
                }
                ui.heading("Make clips from a folder of sheets");
                ui.scope(7000 + i as u64);
                let mut from = self.import_from.min(folders.len().saturating_sub(1));
                ui.choice("Folder", &mut from, &folders);
                self.import_from = from;
                ui.note("One clip per PNG; frames from its width.", MUTE);
                if ui.buttons(&["Read the folder"]).is_some() {
                    if let Some(folder) = folders.get(from) {
                        let made = self.import_clips(i, folder);
                        self.say(made, LEAF);
                        ui.st.changed = true;
                    }
                }
            }
            _ => {
                ui.note("Which clip plays for what a body is doing.", MUTE);
                let clips = r.clips.clone();
                Edit::role_rows(ui, &mut r.roles, &clips, |_| "(none)".to_string());
            }
        }
    }

    /// Give a rig a clip for every sheet in a folder, and guess which clip suits which role.
    fn import_clips(&mut self, rig: usize, folder: &str) -> String {
        let dir = self.sprites_dir.join(folder);
        let mut files: Vec<String> = std::fs::read_dir(&dir).map(|d| d.flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| n.to_ascii_lowercase().ends_with(".png")).collect()).unwrap_or_default();
        files.sort();
        let r = &mut self.content.rigs[rig];
        let (mut added, mut updated) = (0, 0);
        for file in &files {
            let frames = png_width(&dir.join(file)).map_or(1, |w| (w / r.cell.0.max(1) as u32).clamp(1, 256)) as u16;
            let name = file[..file.len() - 4].to_string();
            if let Some(c) = r.clips.iter_mut().find(|c| c.file.eq_ignore_ascii_case(file)) {
                updated += (c.frames != frames) as u32;
                c.frames = frames;
            } else if r.clips.len() < 250 {
                let once = ["attack", "die", "death", "hit", "damage", "start", "land", "melee", "cast", "kick", "taunt"].iter().any(|w| name.to_ascii_lowercase().contains(w));
                r.clips.push(Clip { name, file: file.clone(), frames, fps: 12, looping: !once });
                added += 1;
            }
        }
        // A role nobody has set takes the first clip whose name fits it.
        const GUESS: [&[&str]; ROLES.len()] = [&["idle"], &["walk"], &["run", "jog"], &["runbackwards", "runback", "back"], &["strafeleft", "left"], &["straferight", "right"], &["attack1", "attack", "melee", "shoot"], &["meleerun", "attackrun"], &["castspell", "cast"], &["takedamage", "hit", "hurt"], &["die", "death"], &["legs"], &["torso"]];
        for (role, words) in GUESS.iter().enumerate() {
            if r.roles[role].is_none() {
                let clean = |n: &str| n.to_ascii_lowercase().replace(['_', ' ', '-'], "");
                r.roles[role] = words.iter().find_map(|w| r.clips.iter().position(|c| clean(&c.name) == *w)).or_else(|| words.iter().find_map(|w| r.clips.iter().position(|c| clean(&c.name).starts_with(w)))).map(|c| c as u8);
            }
        }
        format!("Read {folder}: {added} clips added, {updated} updated, {} sheets in all.", files.len())
    }
}
