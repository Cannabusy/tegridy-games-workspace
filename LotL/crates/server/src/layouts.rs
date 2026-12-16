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
use lw_kernel::layout::{Edit, Overlay};
use lw_kernel::world::World;
use std::path::{Path, PathBuf};

pub const DIR: &str = "layouts";
const BACKUP: &str = "backup";

pub struct Store {
    dir: PathBuf,
    /// Each open instance's layouts before its last changes (slot, seed), newest last, for
    /// Undo. Kept in memory only: a restart closes every instance anyway.
    history: std::collections::HashMap<(usize, u32), Vec<Overlay>>,
}

/// How many changes Undo can take back in one instance.
const UNDO_DEPTH: usize = 200;

fn unix_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

fn write_atomic(path: &Path, text: &str) -> Result<(), String> {
    let tmp = path.with_extension("json.tmp");
    std::fs::write(&tmp, text).and_then(|_| std::fs::rename(&tmp, path)).map_err(|e| format!("{}: {e}", path.display()))
}

impl Store {
    pub fn open(accounts_dir: &Path) -> Store {
        Store { dir: accounts_dir.join(DIR), history: Default::default() }
    }

    fn file(&self, id: &str) -> PathBuf {
        self.dir.join(format!("{id}.json"))
    }

    /// Every live layout on disk that fits this content pack. Files that do not (no such
    /// dungeon, the Abyss, unreadable) are skipped and named in the second list.
    pub fn load(&self, content: &Content) -> (Vec<Overlay>, Vec<String>) {
        let (mut ok, mut bad) = (Vec::new(), Vec::new());
        let Ok(rd) = std::fs::read_dir(&self.dir) else { return (ok, bad) };
        let mut paths: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "json")).collect();
        paths.sort();
        for p in paths {
            let name = p.file_stem().and_then(|n| n.to_str()).unwrap_or("").to_string();
            match std::fs::read_to_string(&p).map_err(|e| e.to_string()).and_then(|t| Overlay::parse(&t)) {
                Ok(o) if o.dungeon == name && content.dungeons.iter().any(|d| d.id == o.dungeon && !d.legendary) => ok.push(o),
                Ok(_) => bad.push(format!("{name}: no ordinary dungeon of that id, or the file is misnamed")),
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
            let to = backups.join(format!("{}.{:012}.json", o.dungeon, unix_secs()));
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

/// An admin's layout request (`AD_LAYOUT_*`) for the instance their character `ch` stands in.
/// Returns the note shown to the admin (and kept in the admin log).
pub fn request(world: &mut World, store: &mut Store, ch: u32, op: u8, arg: u32, text: &str) -> String {
    use lw_protocol::admin::*;
    let Some(c) = world.chars.get(ch as usize) else { return String::new() };
    let Some(slot) = world.terrain.pocket_at(c.pos).filter(|&s| world.instances.get(s).is_some_and(|i| i.open)) else { return "Layout: stand in a dungeon to edit it.".into() };
    let inst = world.instances[slot];
    let d = world.content.dungeon(inst.dungeon).clone();
    if d.legendary {
        return "Layout: the Abyss can't be edited yet.".into();
    }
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
        let _ = std::fs::remove_dir_all(&dir);
    }
}
