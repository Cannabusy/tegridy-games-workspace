//! Live dungeon layouts (EDIT-004, step 3 of `docs/design-live-editor-and-fx.md` Part A).
//!
//! An admin standing in an ordinary dungeon instance edits its layout overlay
//! (`lw_shared::layout`) in game: each edit comes as an admin request (`AD_LAYOUT_*`), is
//! checked here and by the kernel (`World::relay_layout`: the map must still work, nobody may
//! end up inside a wall) and is laid at once for everyone inside, who are sent the overlay
//! (`S_LAYOUT`). Save writes it as the dungeon's **live layout**, `layouts/<dungeon-id>.json`
//! beside `users.tsv` (with `tuning.cfg`, so a release, which replaces `content/`, keeps it),
//! after copying the file it replaces to `layouts/backup/<id>.<unix secs>.json`. Revert puts
//! the newest backup back. Every later opening of the dungeon is laid with the live layout
//! instead of the content pack's; to ship it in the pack, copy the file into the repository's
//! `content/layouts/`. Every request is in the admin log (who, what, the answer).

use lw_kernel::content::Content;
use lw_kernel::layout::{place_json, read_place, Edit, Overlay};
use lw_kernel::terrain::PoiDef;
use lw_kernel::world::World;
use std::path::{Path, PathBuf};

pub const DIR: &str = "layouts";
const BACKUP: &str = "backup";

pub struct Store {
    dir: PathBuf,
    /// Each open instance's layouts before its last changes (slot, seed), newest last, for
    /// Undo. Kept in memory only: a restart closes every instance anyway.
    history: std::collections::HashMap<(usize, u32), Vec<Overlay>>,
    /// Realm places (EDIT-009): `places/<id>.json` beside `layouts/`, and each place's cells
    /// before its last changes, for Undo.
    places_dir: PathBuf,
    place_history: std::collections::HashMap<u8, Vec<PoiDef>>,
}

pub const PLACES_DIR: &str = "places";

/// How many changes Undo can take back in one instance.
const UNDO_DEPTH: usize = 200;

fn unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// A backup's name for `id` that no backup holds yet: `<id>.<unix secs>.json`, a second later
/// while that one is taken (two saves in one second keep both revisions, in order).
fn backup_path(backups: &Path, id: &str) -> PathBuf {
    let mut secs = unix_secs();
    loop {
        let p = backups.join(format!("{id}.{secs:012}.json"));
        if !p.exists() {
            return p;
        }
        secs += 1;
    }
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("{}: {e}", path.display()))
}

impl Store {
    pub fn open(accounts_dir: &Path) -> Store {
        Store { dir: accounts_dir.join(DIR), history: Default::default(), places_dir: accounts_dir.join(PLACES_DIR), place_history: Default::default() }
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// Every live layout on disk that fits this content pack. Files that do not (no such
    /// dungeon, unreadable) are skipped and named in the second list.
    pub fn load(&self, content: &Content) -> (Vec<Overlay>, Vec<String>) {
        let (mut ok, mut bad) = (Vec::new(), Vec::new());
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return (ok, bad) };
        let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        paths.sort();
        for p in paths {
            let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Overlay::parse(&t)) {
                // The Abyss's too (EDIT-008), under its first stage's id.
                Ok(o) if o.dungeon == name && content.dungeons.iter().any(|d| d.id == o.dungeon) => ok.push(o),
                Ok(_) => bad.push(format!("{name}: no dungeon of that id, or the file is misnamed")),
                Err(why) => bad.push(format!("{name}: {why}")),
            }
        }
        (ok, bad)
    }

    /// Write `o` as its dungeon's live layout, after backing up the one it replaces.
    pub fn save(&self, o: &Overlay) -> Result<(), String> {
        let backups = self.dir.join(BACKUP);
        std::fs::create_dir_all(&backups).map_err(|e| format!("{}: {e}", backups.display()))?;
        let file = self.file(&o.dungeon);
        if file.exists() {
            let to = backup_path(&backups, &o.dungeon);
            std::fs::copy(&file, &to).map_err(|e| format!("backup {}: {e}", to.display()))?;
        }
        write_atomic(&file, &o.to_json().write())
    }

    /// Put back the live layout saved before the last save of dungeon `id`: the newest backup
    /// becomes the live layout (the replaced one is kept as `<id>.<secs>.replaced.json`). With
    /// no backup, the live layout is taken away (the content pack's applies again). Returns
    /// the live layout now, if any.
    pub fn revert(&self, id: &str) -> Result<Option<Overlay>, String> {
        let backups = self.dir.join(BACKUP);
        let file = self.file(id);
        let prefix = format!("{id}.");
        let mut saved: Vec<PathBuf> = std::fs::read_dir(&backups)
            .map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json") && !n.ends_with(".replaced.json") && n[prefix.len()..n.len() - 5].bytes().all(|b| b.is_ascii_digit())))
            .collect();
        saved.sort();
        if !file.exists() && saved.is_empty() {
            return Err("there is no live layout to revert".into());
        }
        if file.exists() {
            std::fs::create_dir_all(&backups).map_err(|e| e.to_string())?;
            let away = backups.join(format!("{id}.{:012}.replaced.json", unix_secs()));
            std::fs::rename(&file, &away).map_err(|e| format!("{}: {e}", away.display()))?;
        }
        let Some(prev) = saved.pop() else { return Ok(None) };
        let text = std::fs::read_to_string(&prev).map_err(|e| e.to_string())?;
        let o = Overlay::parse(&text)?;
        write_atomic(&file, &text)?;
        std::fs::remove_file(&prev).map_err(|e| e.to_string())?;
        Ok(Some(o))
    }
}

impl Store {
    fn place_file(&self, id: &str) -> PathBuf {
        self.places_dir.join(format!("{id}.json"))
    }

    /// Every live place on disk that fits this content pack (index, place). Files that do not
    /// are skipped and named in the second list.
    pub fn load_places(&self, content: &Content) -> (Vec<(u8, PoiDef)>, Vec<String>) {
        let (mut ok, mut bad) = (Vec::new(), Vec::new());
        let Ok(rd) = std::fs::read_dir(&self.places_dir) else { return (ok, bad) };
        let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        paths.sort();
        for p in paths {
            let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
            let Some(i) = content.pois.iter().position(|d| d.id == name) else {
                bad.push(format!("{name}: no place of that id"));
                continue;
            };
            let base = &content.pois[i];
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| read_place(&t, base)).and_then(|d| lw_kernel::layout::check_place(base, &d).map(|_| d)) {
                Ok(d) => ok.push((i as u8, d)),
                Err(why) => bad.push(format!("{name}: {why}")),
            }
        }
        (ok, bad)
    }

    /// Write `d` as its place's live cells, after backing up the file it replaces.
    pub fn save_place(&self, d: &PoiDef) -> Result<(), String> {
        let backups = self.places_dir.join(BACKUP);
        std::fs::create_dir_all(&backups).map_err(|e| format!("{}: {e}", backups.display()))?;
        let file = self.place_file(&d.id);
        if file.exists() {
            let to = backup_path(&backups, &d.id);
            std::fs::copy(&file, &to).map_err(|e| format!("backup {}: {e}", to.display()))?;
        }
        write_atomic(&file, &place_json(d))
    }

    /// Put back the save before the last one of place `base` (the newest backup), or with none
    /// take the live file away (the content pack's place applies again). Returns the place now.
    pub fn revert_place(&self, base: &PoiDef) -> Result<PoiDef, String> {
        let backups = self.places_dir.join(BACKUP);
        let file = self.place_file(&base.id);
        let prefix = format!("{}.", base.id);
        let mut saved: Vec<PathBuf> = std::fs::read_dir(&backups)
            .map(|rd| rd.flatten().map(|e| e.path()).collect::<Vec<_>>())
            .unwrap_or_default()
            .into_iter()
            .filter(|p| p.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with(&prefix) && n.ends_with(".json") && !n.ends_with(".replaced.json") && n[prefix.len()..n.len() - 5].bytes().all(|b| b.is_ascii_digit())))
            .collect();
        saved.sort();
        if !file.exists() && saved.is_empty() {
            return Err("this place has no live save to revert".into());
        }
        if file.exists() {
            std::fs::create_dir_all(&backups).map_err(|e| e.to_string())?;
            let away = backups.join(format!("{}.{:012}.replaced.json", base.id, unix_secs()));
            std::fs::rename(&file, &away).map_err(|e| format!("{}: {e}", away.display()))?;
        }
        let Some(prev) = saved.pop() else { return Ok(base.clone()) };
        let text = std::fs::read_to_string(&prev).map_err(|e| e.to_string())?;
        let d = read_place(&text, base)?;
        write_atomic(&file, &text)?;
        std::fs::remove_file(&prev).map_err(|e| e.to_string())?;
        Ok(d)
    }
}

/// Export every live layout and realm place that fits `content` into `out` (`out/layouts/`,
/// `out/places/`, the same form as the accounts folder), for keeping or for moving to another
/// server (EDIT-010). Reads the accounts folder, changes nothing there. Returns how many
/// layouts and places were written, and the files skipped with why.
pub fn export(accounts_dir: &Path, content: &Content, out: &Path) -> Result<(usize, usize, Vec<String>), String> {
    let store = Store::open(accounts_dir);
    let ((layouts, mut skipped), (places, bad)) = (store.load(content), store.load_places(content));
    skipped.extend(bad);
    for (dir, files) in [(DIR, layouts.iter().map(|o| (o.dungeon.clone(), o.to_json().write())).collect::<Vec<_>>()), (PLACES_DIR, places.iter().map(|(_, d)| (d.id.clone(), place_json(d))).collect())] {
        let to = out.join(dir);
        std::fs::create_dir_all(&to).map_err(|e| format!("{}: {e}", to.display()))?;
        for (id, text) in files {
            write_atomic(&to.join(format!("{id}.json")), &text)?;
        }
    }
    Ok((layouts.len(), places.len(), skipped))
}

/// Import an export (or any folder of the same form) into the accounts folder: each layout and
/// place that fits `content` and passes its checks is saved as the live one, the file it
/// replaces backed up first (so Revert walks back to it). A running server reads them at its
/// next start. Returns how many were imported, and the files skipped with why.
pub fn import(accounts_dir: &Path, content: &Content, from: &Path) -> Result<(usize, usize, Vec<String>), String> {
    let bundle = Store::open(from);
    let ((layouts, mut skipped), (places, bad)) = (bundle.load(content), bundle.load_places(content));
    skipped.extend(bad);
    let store = Store::open(accounts_dir);
    for o in &layouts {
        store.save(o)?;
    }
    for (_, d) in &places {
        store.save_place(d)?;
    }
    Ok((layouts.len(), places.len(), skipped))
}

/// An admin's edit request for the realm place (prefab) their character stands in (EDIT-009):
/// the place changes at every site of it in every realm, and in every new realm.
fn place_request(world: &mut World, store: &mut Store, def: u8, op: u8, arg: u32, text: &str) -> String {
    use lw_protocol::admin::*;
    let now = world.places[def as usize].clone();
    let base = world.content.pois[def as usize].clone();
    let name = base.name.clone();
    let remember = |store: &mut Store, r: Result<String, String>| {
        if r.is_ok() {
            let h = store.place_history.entry(def).or_default();
            h.push(now.clone());
            if h.len() > UNDO_DEPTH {
                h.remove(0);
            }
        }
        r
    };
    let answer = match op {
        AD_LAYOUT_EDIT => match lw_kernel::layout::edit_place(&now, text) {
            Ok(d) => {
                let r = world.set_place(def, d).map(|_| String::new());
                remember(store, r)
            }
            Err(why) => Err(why),
        },
        AD_LAYOUT_UNDO if arg == LAYOUT_LAST => {
            let Some(prev) = store.place_history.get_mut(&def).and_then(|h| h.pop()) else { return "Layout: nothing to undo.".into() };
            world.set_place(def, prev).map(|_| String::new())
        }
        AD_LAYOUT_UNDO => return String::new(),
        AD_LAYOUT_SAVE => match store.save_place(&now) {
            Ok(()) => Ok(format!("Layout saved for {name}: every realm has it now, and every new one.")),
            Err(why) => Err(format!("not saved: {why}")),
        },
        AD_LAYOUT_REVERT if arg == 0 => {
            let saved = std::fs::read_to_string(store.place_file(&base.id)).ok().and_then(|t| read_place(&t, &base).ok()).unwrap_or(base);
            let r = world.set_place(def, saved).map(|_| "Layout: back to the saved place.".to_string());
            remember(store, r)
        }
        AD_LAYOUT_REVERT => match store.revert_place(&base) {
            Ok(d) => {
                let r = world.set_place(def, d).map(|_| "Layout: put back the save before.".to_string());
                remember(store, r)
            }
            Err(why) => Err(why),
        },
        _ => return String::new(),
    };
    match answer {
        Ok(note) => note,
        Err(why) => format!("Layout: {why}."),
    }
}

/// An admin's layout request (`AD_LAYOUT_*`) for the instance their character `ch` stands in.
/// Returns the note shown to the admin (and kept in the admin log).
pub fn request(world: &mut World, store: &mut Store, ch: u32, op: u8, arg: u32, text: &str) -> String {
    use lw_protocol::admin::*;
    let Some(c) = world.chars.get(ch as usize) else { return String::new() };
    let Some(slot) = world.terrain.pocket_at(c.pos).filter(|&s| world.instances.get(s).is_some_and(|i| i.open)) else {
        // Out in a realm: the place (prefab) they stand in, if any (EDIT-009).
        let (x, y) = (c.pos.x >> lw_kernel::fx::FX_SHIFT, c.pos.y >> lw_kernel::fx::FX_SHIFT);
        let site = world.terrain.pocket_at(c.pos).is_none().then(|| world.terrain.site_of_tile(x, y, &world.places)).flatten();
        return match site {
            Some(i) => {
                let def = world.terrain.pois[i].def;
                place_request(world, store, def, op, arg, text)
            }
            None => "Layout: stand in a dungeon, the Abyss or a place in a realm to edit it.".into(),
        };
    };
    let inst = world.instances[slot];
    // The Abyss too (EDIT-008): its layout goes by its first stage's dungeon.
    let d = world.content.dungeon(inst.dungeon).clone();
    let mut o = world.layout_in(slot);
    let was = o.clone();
    let key = (slot, inst.seed);
    // Each instance's undo history; an instance that closed has none left.
    store.history.retain(|&(s, seed), _| world.instances.get(s).is_some_and(|i| i.open && i.seed == seed));
    let remember = |store: &mut Store, r: Result<String, String>| {
        if r.is_ok() {
            let h = store.history.entry(key).or_default();
            h.push(was.clone());
            if h.len() > UNDO_DEPTH {
                h.remove(0);
            }
        }
        r
    };
    let answer = match op {
        AD_LAYOUT_EDIT => match Edit::from_line(text) {
            Ok(e) => {
                o.push(e);
                let r = world.relay_layout(slot, o).map(|_| String::new());
                remember(store, r)
            }
            Err(why) => Err(why),
        },
        AD_LAYOUT_UNDO if arg == LAYOUT_LAST => {
            let Some(prev) = store.history.get_mut(&key).and_then(|h| h.pop()) else { return "Layout: nothing to undo.".into() };
            match world.relay_layout(slot, prev.clone()) {
                Ok(()) => Ok(String::new()),
                Err(why) => {
                    store.history.entry(key).or_default().push(prev);
                    Err(why)
                }
            }
        }
        AD_LAYOUT_UNDO => {
            let Some(base) = world.terrain.generated_base(slot, inst.seed as u64, d.style) else { return String::new() };
            let (x, y) = ((arg & 0xFF) as i32, ((arg >> 8) & 0xFF) as i32);
            let wanted = |e: &Edit| match e {
                Edit::Tile { .. } => arg & LAYOUT_PROPS == 0,
                Edit::Prop { .. } | Edit::Bare { .. } => arg & LAYOUT_GROUND == 0,
                Edit::Spawn { .. } => arg & (LAYOUT_GROUND | LAYOUT_PROPS) == 0,
            };
            let before = o.edits.len();
            o.edits.retain(|e| !(wanted(e) && e.footprint(&base).is_some_and(|(x0, y0, x1, y1)| x >= x0 && x <= x1 && y >= y0 && y <= y1)));
            if o.edits.len() == before {
                return String::new();
            }
            let r = world.relay_layout(slot, o).map(|_| String::new());
            remember(store, r)
        }
        AD_LAYOUT_SAVE => match store.save(&o) {
            Ok(()) => {
                let n = o.edits.len();
                world.layouts.retain(|l| l.dungeon != o.dungeon);
                world.layouts.push(o);
                Ok(format!("Layout saved for {} ({n} edits): every new opening uses it.", d.name))
            }
            Err(why) => Err(format!("not saved: {why}")),
        },
        AD_LAYOUT_REVERT if arg == 0 => {
            let saved = world.layouts.iter().find(|l| l.dungeon == d.id).cloned().or_else(|| world.content.layout(inst.dungeon).cloned()).unwrap_or(Overlay { dungeon: d.id.clone(), edits: Vec::new() });
            let r = world.relay_layout(slot, saved).map(|_| "Layout: back to the saved layout.".to_string());
            remember(store, r)
        }
        AD_LAYOUT_REVERT => match store.revert(&d.id) {
            Ok(live) => {
                world.layouts.retain(|l| l.dungeon != d.id);
                let now = live.clone().or_else(|| world.content.layout(inst.dungeon).cloned()).unwrap_or(Overlay { dungeon: d.id.clone(), edits: Vec::new() });
                let what = if live.is_some() { "Layout: put back the save before" } else { "Layout: no earlier save, back to the shipped layout" };
                if let Some(l) = live {
                    world.layouts.push(l);
                }
                match world.relay_layout(slot, now) {
                    Ok(()) => Ok(format!("{what}.")),
                    Err(why) => Ok(format!("{what}; it applies to new openings ({why} here).")),
                }
            }
            Err(why) => Err(why),
        },
        _ => return String::new(),
    };
    match answer {
        Ok(note) => note,
        Err(why) => format!("Layout: {why}."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_back_up_and_revert_walks_back() {
        let dir = std::env::temp_dir().join(format!("lotl-layouts-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir);
        let content = Content::shipped();
        let id = content.dungeons.iter().find(|d| !d.legendary).unwrap().id.clone();
        let o = |n: usize| Overlay { dungeon: id.clone(), edits: (0..n).map(|i| Edit::from_line(&format!("tile rubble corner {} 5 1 1", 2 + i)).unwrap()).collect() };
        store.save(&o(1)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        store.save(&o(2)).unwrap();
        assert_eq!(store.load(&content).0, vec![o(2)]);
        // Revert: the first save is live again; once more: none (the pack's applies).
        assert_eq!(store.revert(&id).unwrap(), Some(o(1)));
        assert_eq!(store.load(&content).0, vec![o(1)]);
        assert_eq!(store.revert(&id).unwrap(), None);
        assert!(store.load(&content).0.is_empty());
        assert!(store.revert(&id).is_err());
        // A file for no dungeon is skipped and named.
        std::fs::write(dir.join(DIR).join("no-such.json"), r#"{ "dungeon": "no-such", "edits": [] }"#).unwrap();
        assert_eq!(store.load(&content).1.len(), 1);
        // The Abyss's layout is kept and loaded like any other (EDIT-008).
        let abyss = content.dungeons.iter().find(|d| d.legendary).unwrap().id.clone();
        let a = Overlay { dungeon: abyss.clone(), edits: vec![Edit::from_line("tile rubble entrance 2 0 1 1").unwrap()] };
        store.save(&a).unwrap();
        assert!(store.load(&content).0.contains(&a), "a saved Abyss layout loads at the next start");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Realm places (EDIT-009): an admin's edits, undo, save, a restart's load, revert.
    #[test]
    fn realm_places_edit_undo_save_load_and_revert() {
        use lw_protocol::admin::*;
        let dir = std::env::temp_dir().join(format!("lotl-places-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = Store::open(&dir);
        let content = Content::shipped();
        let mut w = World::new(lw_kernel::config::WorldConfig::for_seats(0x1A70, 0), std::sync::Arc::new(content.clone()));
        let def = w.terrain.pois.first().expect("a realm place").def;
        let pack = content.pois[def as usize].clone();
        let row = (0..pack.h).find(|&y| pack.camps.iter().all(|c| c.1 != y)).unwrap();
        let wall = format!("tile wall corner 0 {row} 2 1");
        assert_eq!(place_request(&mut w, &mut store, def, AD_LAYOUT_EDIT, 0, &wall), "");
        let edited = w.places[def as usize].clone();
        assert_ne!(edited, pack);
        assert!(place_request(&mut w, &mut store, def, AD_LAYOUT_EDIT, 0, "prop skull corner 99 1").starts_with("Layout: "), "refusals say why");
        assert_eq!(place_request(&mut w, &mut store, def, AD_LAYOUT_UNDO, LAYOUT_LAST, ""), "");
        assert_eq!(w.places[def as usize], pack, "undone");
        assert_eq!(place_request(&mut w, &mut store, def, AD_LAYOUT_EDIT, 0, &wall), "");
        assert!(place_request(&mut w, &mut store, def, AD_LAYOUT_SAVE, 0, "").contains("saved"));
        // A restart: the saved place loads over the pack's.
        assert_eq!(store.load_places(&content), (vec![(def, edited.clone())], vec![]));
        // Revert with no save before it: the file goes, the pack's place is back.
        assert!(place_request(&mut w, &mut store, def, AD_LAYOUT_REVERT, 1, "").contains("back"));
        assert_eq!(w.places[def as usize], pack);
        assert!(store.load_places(&content).0.is_empty());
        // A file of the wrong size, or for no place, is skipped and named.
        let mut wrong = pack.clone();
        wrong.set_rows(&["##"]).unwrap();
        std::fs::write(dir.join(PLACES_DIR).join(format!("{}.json", pack.id)), lw_kernel::layout::place_json(&wrong)).unwrap();
        std::fs::write(dir.join(PLACES_DIR).join("no-such.json"), "{}").unwrap();
        let (ok, bad) = store.load_places(&content);
        assert!(ok.is_empty() && bad.len() == 2, "{bad:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// STAB-015 timing probe (ignored: prints, asserts nothing tight): what one live edit
    /// costs the tick on a world the size of the test server's (165 residents, ~89k monsters).
    /// `cargo test --release -p lw-server editing_cost -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn editing_cost_on_a_full_world() {
        use lw_protocol::admin::*;
        use std::time::Instant;
        let dir = std::env::temp_dir().join(format!("lotl-edit-cost-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut store = Store::open(&dir);
        let content = std::sync::Arc::new(Content::shipped());
        let mut h = lw_kernel::harness::Harness::new(lw_kernel::config::WorldConfig::for_seats(0x51AB, 165), content.clone(), 0);
        for _ in 0..300 {
            h.step();
        }
        println!("world: {} monsters, {} open instances", h.world.monsters.len(), h.world.instances.iter().filter(|i| i.open).count());
        let w = &mut h.world;
        let def = w.terrain.pois.first().expect("a realm place").def;
        let pack = content.pois[def as usize].clone();
        let row = (0..pack.h).find(|&y| pack.camps.iter().all(|c| c.1 != y)).unwrap();
        let mut worst = 0.0f64;
        for i in 0..6 {
            let t = Instant::now();
            let op = if i % 2 == 0 { AD_LAYOUT_EDIT } else { AD_LAYOUT_UNDO };
            let arg = if op == AD_LAYOUT_UNDO { LAYOUT_LAST } else { 0 };
            let _ = place_request(w, &mut store, def, op, arg, &format!("tile wall corner 0 {row} 2 1"));
            worst = worst.max(t.elapsed().as_secs_f64() * 1000.0);
        }
        let t = Instant::now();
        let _ = place_request(w, &mut store, def, AD_LAYOUT_SAVE, 0, "");
        println!("realm place ({} sites): edit/undo worst {worst:.2} ms, save {:.2} ms", w.terrain.pois.iter().filter(|p| p.def == def).count(), t.elapsed().as_secs_f64() * 1000.0);
        if let Some(slot) = (0..w.instances.len()).find(|&s| s >= lw_kernel::terrain::REALMS && w.instances[s].open && s != w.terrain.hideout_slot()) {
            let mut o = w.layout_in(slot);
            o.edits.push(Edit::from_line("tile rubble corner 2 5 1 1").unwrap());
            let t = Instant::now();
            let r = w.relay_layout(slot, o);
            println!("dungeon relay ({}): {:.2} ms ({:?})", content.dungeon(w.instances[slot].dungeon).id, t.elapsed().as_secs_f64() * 1000.0, r.err());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// EDIT-010: two saves in one second keep both revisions; a saved place file that would
    /// seal ground off is refused at load; export and import carry layouts and places from one
    /// accounts folder to another, backing up what an import replaces.
    #[test]
    fn revisions_export_and_import() {
        let root = std::env::temp_dir().join(format!("lotl-export-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (a, b, bundle) = (root.join("a"), root.join("b"), root.join("bundle"));
        let content = Content::shipped();
        let store = Store::open(&a);
        let id = content.dungeons.iter().find(|d| !d.legendary).unwrap().id.clone();
        let o = |n: usize| Overlay { dungeon: id.clone(), edits: (0..n).map(|i| Edit::from_line(&format!("tile rubble corner {} 5 1 1", 2 + i)).unwrap()).collect() };
        for n in 1..=3 {
            store.save(&o(n)).unwrap();
        }
        assert_eq!(std::fs::read_dir(a.join(DIR).join(BACKUP)).unwrap().count(), 2, "both earlier saves kept");
        assert_eq!(store.revert(&id).unwrap(), Some(o(2)));
        assert_eq!(store.revert(&id).unwrap(), Some(o(1)));
        // A place with a solid prop and a moved camp.
        let (i, pack) = content.pois.iter().enumerate().find(|(_, p)| !p.camps.is_empty()).unwrap();
        let mut d = lw_kernel::layout::edit_place(pack, "prop crate_1 corner 0 0 block").unwrap();
        let (cx, cy) = pack.camps[0];
        let free = (0..pack.h as i32).flat_map(|y| (0..pack.w as i32).map(move |x| (x, y))).find(|&(x, y)| (x - cx as i32).abs() + (y - cy as i32).abs() == 1 && lw_kernel::layout::edit_place(&d, &format!("spawn 0 corner {x} {y}")).is_ok());
        if let Some((x, y)) = free {
            d = lw_kernel::layout::edit_place(&d, &format!("spawn 0 corner {x} {y}")).unwrap();
        }
        store.save_place(&d).unwrap();
        assert_eq!(store.load_places(&content).0, vec![(i as u8, d.clone())]);
        // Export from a, import into b: b has the same layout and place, loadable.
        let (l, p, skipped) = export(&a, &content, &bundle).unwrap();
        assert_eq!((l, p, skipped.len()), (1, 1, 0));
        let other = Store::open(&b);
        other.save(&o(3)).unwrap();
        let (l, p, _) = import(&b, &content, &bundle).unwrap();
        assert_eq!((l, p), (1, 1));
        assert_eq!(other.load(&content).0, vec![o(1)]);
        assert_eq!(other.load_places(&content).0, vec![(i as u8, d.clone())]);
        assert_eq!(other.revert(&id).unwrap(), Some(o(3)), "the layout the import replaced is a revision");
        // A place file that walls ground in is skipped at load (and so by import).
        let mut sealed = pack.clone();
        let (w, h) = (pack.w as usize, pack.h as usize);
        for y in 0..h {
            for x in 0..w {
                if (x == 0 || y == 0 || x == w - 1 || y == h - 1) && !pack.camps.contains(&(x as u8, y as u8)) {
                    sealed.cells[y * w + x] = lw_kernel::terrain::WALL;
                }
            }
        }
        std::fs::write(b.join(PLACES_DIR).join(format!("{}.json", pack.id)), place_json(&sealed)).unwrap();
        let (ok, bad) = other.load_places(&content);
        assert!(ok.is_empty() && bad.len() == 1, "{bad:?}");
        let _ = std::fs::remove_dir_all(&root);
    }
}
