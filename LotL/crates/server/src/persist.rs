//! Saved characters: one line each, in the account's file `data/characters/<account>.tsv`
//! (`store.rs`; the old per-world `data/accounts.tsv` was moved into it once).
//!
//! The format is built so that the game can grow without ever costing a player their
//! character:
//!
//! - **Fields are named.** A line is tab-separated `key=value` pairs, in any order. A field
//!   this version does not write is given its default when read, so adding one never
//!   invalidates an old save.
//! - **Unknown fields are kept.** A field this version does not know (written by a newer one)
//!   is carried through and written back untouched, so rolling the server back loses nothing.
//! - **Older formats are read, not rejected.** Version 2 and 3 files (positional columns) are
//!   converted as they load, and the old file is copied to `accounts.tsv.vN.bak` first.
//! - **Item numbers never change.** Worn and carried items are saved as their ids, which are
//!   pinned by a test in `lw_shared::item`: new items take new numbers.
//! - **Nothing is trusted.** What is read is checked by the kernel as it is restored: an item
//!   that no longer exists, or that the class cannot wear, comes off rather than breaking.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};

const VERSION: u32 = 4;
/// The economy a save's gold amounts belong to: 2 since gold became coins (2026-12-12, prices
/// on the new scale). A save without `econ=2` has old gold, scaled by `town::GOLD_SCALE` as
/// it loads (`migrate_economy`).
const ECONOMY: u32 = 2;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Saved {
    pub name: String,
    /// The account it belongs to, in lowercase. A save from before accounts belongs to the
    /// account named like the character: whoever makes that account first gets it.
    pub account: String,
    pub class: u8,
    pub level: u16,
    pub xp: u32,
    pub gold: i64,
    pub bank: i64,
    pub inv: [u32; 4],
    /// Worn and carried items as whole `Gear` values (base id and enchantments). Old saves
    /// hold plain base ids, which read as Common items.
    pub equip: [u64; 4],
    pub pack: [u64; lw_kernel::item::PACK_SLOTS],
    /// The quick slots, (consumable kind, count) each: `quick=kind:count,...`. Empty in a
    /// save from before them, which held `mana=` and `tinct=` counts instead (see `quick_slots`).
    pub quick: Vec<(u8, u8)>,
    /// Old saves: mana potions in the quick slot (health potions were `inv[3]`).
    pub mana: u32,
    /// Old saves: tinctures of Fury and of Warding.
    pub tinct: [u32; 2],
    /// The bank chests, slot by slot (empty when there is nothing banked).
    pub vault: Vec<u64>,
    /// Market offers, by slot: they keep their place and what waits in them.
    pub offers: Vec<(usize, lw_kernel::exchange::Offer)>,
    /// Fields this version does not know, exactly as read: `\tkey=value` repeated.
    pub extra: String,
}

impl Saved {
    /// The quick slots to restore. A save from before free quick slots had one stack per
    /// kind (health in `inv[3]`): those fill the slots in kind order, up to the stack limit.
    pub fn quick_slots(&self) -> [(u8, u8); lw_kernel::item::QUICK_SLOTS] {
        let mut out = [(0u8, 0u8); lw_kernel::item::QUICK_SLOTS];
        if !self.quick.is_empty() {
            for (slot, &q) in out.iter_mut().zip(&self.quick) {
                *slot = q;
            }
            return out;
        }
        let max = lw_kernel::item::QUICK_MAX;
        let mut at = 0;
        for (kind, n) in [self.inv[3], self.mana, self.tinct[0], self.tinct[1]].into_iter().enumerate() {
            let mut left = n;
            while left > 0 && at < out.len() {
                let k = left.min(max);
                out[at] = (kind as u8, k as u8);
                left -= k;
                at += 1;
            }
        }
        out
    }
}

fn list<T: ToString>(v: &[T]) -> String {
    v.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",")
}

fn parse_list<T: std::str::FromStr + Default + Copy, const N: usize>(v: &str) -> [T; N] {
    let mut out = [T::default(); N];
    for (slot, part) in out.iter_mut().zip(v.split(',')) {
        *slot = part.parse().unwrap_or_default();
    }
    out
}

pub fn line(s: &Saved) -> String {
    let mut trade = String::new();
    if s.quick.is_empty() && s.tinct != [0; 2] {
        trade += &format!("\ttinct={}", list(&s.tinct));
    }
    if !s.quick.is_empty() {
        trade += &format!("\tquick={}", s.quick.iter().map(|(k, n)| format!("{k}:{n}")).collect::<Vec<_>>().join(","));
    }
    if s.vault.iter().any(|&v| v != 0) || s.vault.len() > lw_kernel::town::VAULT_START {
        trade += &format!("\tvault={}", list(&s.vault));
    }
    if !s.offers.is_empty() {
        trade += "\toffers=";
        trade += &s.offers.iter().map(|(slot, o)| format!("{slot}@{}", lw_kernel::exchange::offer_text(o))).collect::<Vec<_>>().join(";");
    }
    format!(
        "name={}\taccount={}\tclass={}\tlevel={}\txp={}\tgold={}\tbank={}\tmats={}\tworn={}\tpack={}\tmana={}\tecon={ECONOMY}{}{}\n",
        s.name.replace(['\t', '\n', '\r'], " "),
        s.account.replace(['\t', '\n', '\r'], " "),
        s.class,
        s.level,
        s.xp,
        s.gold,
        s.bank,
        list(&s.inv),
        list(&s.equip),
        list(&s.pack),
        s.mana,
        trade,
        s.extra
    )
}

#[cfg(test)]
pub fn header() -> String {
    format!("# livingworld accounts v{VERSION}: one character per line, tab-separated key=value. Unknown keys are kept.\n")
}

/// Take a field this version keeps among the unknown ones out of `extra`: the value of the
/// first `\tkey=value` there, removed. Lets a feature save itself without a column here.
pub fn take_field(extra: &mut String, key: &str) -> Option<String> {
    let mut found = None;
    let kept: String = extra
        .split('\t')
        .filter(|f| !f.is_empty())
        .filter(|f| match f.split_once('=') {
            Some((k, v)) if k == key && found.is_none() => {
                found = Some(v.to_string());
                false
            }
            _ => true,
        })
        .map(|f| format!("\t{f}"))
        .collect();
    *extra = kept;
    found
}

/// The `prestige=` field: picks per stat, comma-separated. Anything unreadable is a 0.
pub fn parse_prestige(v: &str) -> lw_kernel::class::Prestige {
    parse_list(v)
}

/// Read one line of any version this server has ever written.
fn parse(l: &str) -> Option<Saved> {
    let f: Vec<&str> = l.split('\t').collect();
    let n = |i: usize| f.get(i)?.parse::<i64>().ok();
    if l.starts_with("name=") {
        let mut s = Saved { level: 1, ..Saved::default() };
        let mut econ = 1;
        for field in f {
            let (key, value) = field.split_once('=')?;
            match key {
                "name" => s.name = value.to_string(),
                "account" => s.account = value.to_string(),
                "class" => s.class = value.parse().ok()?,
                "level" => s.level = value.parse().ok()?,
                "xp" => s.xp = value.parse().unwrap_or(0),
                "gold" => s.gold = value.parse().unwrap_or(0),
                "bank" => s.bank = value.parse().unwrap_or(0),
                "mats" => s.inv = parse_list(value),
                "worn" => s.equip = parse_list(value),
                "pack" => s.pack = parse_list(value),
                "mana" => s.mana = value.parse().unwrap_or(0),
                "econ" => econ = value.parse().unwrap_or(1),
                "tinct" => s.tinct = parse_list(value),
                "quick" => s.quick = value.split(',').filter_map(|q| q.split_once(':')).map(|(k, n)| (k.parse().unwrap_or(0), n.parse().unwrap_or(0))).take(4).collect(),
                "vault" => s.vault = value.split(',').map(|v| v.parse().unwrap_or(0)).take(lw_kernel::town::VAULT_MAX).collect(),
                "offers" => {
                    s.offers = value
                        .split(';')
                        .filter_map(|o| o.split_once('@'))
                        .filter_map(|(slot, o)| Some((slot.parse().ok()?, lw_kernel::exchange::offer_parse(o)?)))
                        .collect()
                }
                _ => s.extra += &format!("\t{field}"),
            }
        }
        if s.account.is_empty() {
            s.account = s.name.to_ascii_lowercase();
        }
        if econ < ECONOMY {
            migrate_economy(&mut s);
        }
        return (!s.name.is_empty()).then_some(s);
    }
    let mut s = parse_positional(&f, n)?;
    migrate_economy(&mut s);
    Some(s)
}

/// Gold from before coins (2026-12-12): carried gold joins the bank, and every amount is
/// multiplied by `town::GOLD_SCALE` (the starting purse, daily reward and prices all grew
/// by that much or more), Market offers' prices and takings included.
fn migrate_economy(s: &mut Saved) {
    use lw_kernel::town::{GOLD_SCALE, MAX_PRICE};
    s.bank = (s.gold.max(0) + s.bank.max(0)).saturating_mul(GOLD_SCALE);
    s.gold = 0;
    for (_, o) in s.offers.iter_mut() {
        if o.price.saturating_mul(GOLD_SCALE) > MAX_PRICE {
            // Too dear to scale: it stays at the highest price.
            o.price = MAX_PRICE;
        } else {
            o.price *= GOLD_SCALE;
        }
        o.value = o.value.saturating_mul(GOLD_SCALE);
        o.gold = o.gold.saturating_mul(GOLD_SCALE);
    }
}

/// Versions 2 and 3: positional columns.
fn parse_positional(f: &[&str], n: impl Fn(usize) -> Option<i64>) -> Option<Saved> {
    match f.len() {
        // Version 3: name class level xp gold bank mats(4) worn(4) pack(8).
        22 => Some(Saved {
            name: f[0].to_string(),
            account: f[0].to_ascii_lowercase(),
            class: n(1)? as u8,
            level: n(2)? as u16,
            xp: n(3)? as u32,
            gold: n(4)?,
            bank: n(5)?,
            inv: std::array::from_fn(|i| n(6 + i).unwrap_or(0) as u32),
            equip: std::array::from_fn(|i| n(10 + i).unwrap_or(0) as u64),
            pack: std::array::from_fn(|i| if i < 8 { n(14 + i).unwrap_or(0) as u64 } else { 0 }),
            quick: Vec::new(),
            mana: 0,
            ..Saved::default()
        }),
        // Version 2, before equipment: name class level xp weapon gold bank mats(4). The
        // weapon tier it had becomes the class's weapon, ability and armour of that tier.
        11 => {
            let (class, tier) = (n(1)? as u8, (n(4)? as u8).min(lw_kernel::item::MAX_TIER));
            Some(Saved {
                name: f[0].to_string(),
                account: f[0].to_ascii_lowercase(),
                class,
                level: n(2)? as u16,
                xp: n(3)? as u32,
                gold: n(5)?,
                bank: n(6)?,
                inv: std::array::from_fn(|i| n(7 + i).unwrap_or(0) as u32),
                equip: [lw_kernel::item::weapon(class, tier), lw_kernel::item::ability(class, (tier / 2).min(5)), lw_kernel::item::armor(class, tier), 0],
                pack: [0; lw_kernel::item::PACK_SLOTS],
                quick: Vec::new(),
                mana: 0,
                ..Saved::default()
            })
        }
        _ => None,
    }
}

/// Load every saved character. A file from an older version is backed up before it is ever
/// overwritten, and lines that cannot be read are reported, never silently dropped.
pub fn load(path: &Path) -> Vec<Saved> {
    let Ok(text) = std::fs::read_to_string(path) else { return Vec::new() };
    let current = text.lines().next().is_some_and(|h| h.contains(&format!("accounts v{VERSION}:")));
    if !current && !text.trim().is_empty() {
        let from = text.lines().next().and_then(|h| h.split("accounts v").nth(1)).and_then(|v| v.split(':').next()).unwrap_or("old").to_string();
        let backup = path.with_extension(format!("tsv.v{from}.bak"));
        match std::fs::copy(path, &backup) {
            Ok(_) => println!("  saves are from format v{from}: converting, original kept at {}", backup.display()),
            Err(e) => println!("  could not back up old saves ({e}); they will still be converted"),
        }
    }
    let mut out = Vec::new();
    for l in text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()) {
        match parse(l) {
            Some(s) => out.push(s),
            None => println!("  a saved line could not be read and was skipped: {:.60}", l),
        }
    }
    out
}

/// The characters in a piece of saved text (comment lines skipped), for the shared store.
/// A character of a retired class (Hunter, Riot Officer) is left out, so it is gone for good
/// at the next save.
pub fn parse_text(text: &str) -> Vec<Saved> {
    text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).filter_map(parse).filter(|s| lw_kernel::class::playable(s.class)).collect()
}

/// Start the saver thread. Send it the whole file's text; the newest text wins.
pub fn saver(path: PathBuf) -> Sender<String> {
    let (tx, rx) = channel::<String>();
    std::thread::Builder::new()
        .name("saver".into())
        .spawn(move || {
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let tmp = path.with_extension("tmp");
            while let Ok(mut text) = rx.recv() {
                while let Ok(newer) = rx.try_recv() {
                    text = newer;
                }
                if std::fs::write(&tmp, &text).and_then(|_| std::fs::rename(&tmp, &path)).is_err() {
                    eprintln!("could not save accounts to {}", path.display());
                }
            }
        })
        .expect("spawn saver");
    tx
}

/// A capped log file (Austin's standing rule: every file the server writes is capped or
/// rotated). On its own thread so the game loop never waits on disk; before a write would take the file past `max`
/// bytes it becomes `<name>.1` (the old `.1` becomes `.2`, and so on; past `keep` the oldest is
/// deleted) and a fresh file starts. A non-empty `header` line opens every fresh file, and a file
/// found at start with another header (columns changed by a release) is rotated the same way,
/// so no file mixes two layouts.
pub fn rotating(path: PathBuf, header: &str, max: u64, keep: usize) -> Sender<String> {
    let header = if header.is_empty() || header.ends_with('\n') { header.to_string() } else { format!("{header}\n") };
    let (tx, rx) = channel::<String>();
    std::thread::Builder::new()
        .name("rotating-log".into())
        .spawn(move || {
            use std::io::Write;
            if let Some(dir) = path.parent() {
                let _ = std::fs::create_dir_all(dir);
            }
            let first = std::fs::read_to_string(&path).ok().map(|t| t.lines().next().unwrap_or("").to_string());
            if !header.is_empty() && first.is_some_and(|f| f != header.trim_end()) {
                rotate(&path, keep);
            }
            let mut text_first = true;
            while let Ok(text) = rx.recv() {
                let size = std::fs::metadata(&path).map_or(0, |m| m.len());
                if size > 0 && size + text.len() as u64 > max {
                    rotate(&path, keep);
                }
                let fresh = std::fs::metadata(&path).map_or(true, |m| m.len() == 0);
                let body = if fresh && !header.is_empty() { format!("{header}{text}") } else { text };
                let done = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(body.as_bytes()));
                if done.is_err() && text_first {
                    eprintln!("could not write to {}", path.display());
                    text_first = false;
                }
            }
        })
        .expect("spawn rotating log");
    tx
}

/// `<name>` -> `<name>.1` -> ... -> `<name>.<keep>`, the oldest deleted.
pub(crate) fn rotate(path: &std::path::Path, keep: usize) {
    let name = |k: usize| {
        let mut p = path.as_os_str().to_owned();
        p.push(format!(".{k}"));
        PathBuf::from(p)
    };
    if keep == 0 {
        let _ = std::fs::remove_file(path);
        return;
    }
    let _ = std::fs::remove_file(name(keep));
    for k in (1..keep).rev() {
        let _ = std::fs::rename(name(k), name(k + 1));
    }
    let _ = std::fs::rename(path, name(1));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The standing rule: a capped log rotates past its size, keeps `keep` old files, opens
    /// each fresh file with its header, and sets aside a file found with another header.
    #[test]
    fn capped_logs_rotate_and_keep_their_header() {
        let dir = std::env::temp_dir().join(format!("lotl-rot-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.tsv");
        std::fs::write(&path, "old\theader\n1\n").unwrap();
        let tx = rotating(path.clone(), "a\tb", 40, 2);
        for k in 0..12 {
            tx.send(format!("{k}\t{k}\n")).unwrap();
        }
        drop(tx);
        // The thread drains and ends when the sender is gone.
        for _ in 0..200 {
            std::thread::sleep(std::time::Duration::from_millis(5));
            if std::fs::read_to_string(&path).is_ok_and(|t| t.contains("11\t11")) {
                break;
            }
        }
        let read = |p: &std::path::Path| std::fs::read_to_string(p).unwrap_or_default();
        let now = read(&path);
        assert!(now.starts_with("a\tb\n") && now.contains("11\t11") && now.len() <= 40, "{now:?}");
        let one = read(&dir.join("t.tsv.1"));
        assert!(one.starts_with("a\tb\n"), "{one:?}");
        assert!(dir.join("t.tsv.2").exists() && !dir.join("t.tsv.3").exists(), "two old files kept");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The compatibility audit (integration review, register item 8): every design the game
    /// has, as a rolled copy or a stack, comes back bit for bit from a save line (worn, pack,
    /// bank), keeps its design number through the forge and a reroll, lists on the Market as
    /// the same design, and names a live row of `items.json`. And every id an old save could
    /// hold still reads as an item with a row.
    #[test]
    fn every_design_survives_a_save_the_bank_the_forge_and_the_market() {
        use lw_kernel::{exchange, item, town};
        let reg = lw_kernel::content::Content::shipped().items;
        let live: Vec<_> = reg.defs.iter().filter(|d| !d.retired).collect();
        assert!(live.len() > 600);
        let (mut rolled, mut stacked, mut listed) = (0, 0, 0);
        for (n, chunk) in live.chunks(item::PACK_SLOTS).enumerate() {
            let mut s = Saved { name: "Audit".into(), account: "audit".into(), class: 1, ..Saved::default() };
            let mut copies = Vec::new();
            for (k, d) in chunk.iter().enumerate() {
                let plain = item::def_gear(d.def);
                let it = item::item(plain).unwrap_or_else(|| panic!("{} is no item", d.key));
                assert_eq!((item::def_id(plain), item::def_key(d.def).as_deref()), (d.def, Some(d.key.as_str())));
                let copy = if it.slot <= item::RING {
                    // Up the rarities at the forge, then a reroll at the table: still this design.
                    let mut g = plain;
                    for r in 0..3 {
                        g = item::forge_rarity(g, 7 + r + d.def as u64);
                        assert_eq!(item::def_id(g), d.def, "{} after the forge", d.key);
                    }
                    g = item::reroll(g, 99 + d.def as u64);
                    rolled += (g != plain) as u32;
                    g
                } else if matches!(it.slot, item::MATERIAL | item::RESOURCE | item::FOOD) {
                    stacked += 1;
                    item::with_stack(plain, 5 + k as u32)
                } else {
                    plain
                };
                assert_eq!(item::def_id(copy), d.def, "{}", d.key);
                s.pack[k] = copy;
                copies.push((d, copy));
            }
            s.equip = std::array::from_fn(|k| copies.get(k).map_or(0, |c| c.1));
            s.vault = copies.iter().map(|c| c.1).chain([0, 0]).collect();
            // What the Market holds for each: the plain thing, the same design; DR-02: with its
            // rarity kept (`town::listing`), which is what a 127+ save may hold.
            for (slot, (d, copy)) in copies.iter().enumerate() {
                let code = if slot % 3 == 0 { town::listing(*copy) } else { town::plain(*copy) };
                if !town::tradeable(code) {
                    continue;
                }
                if code & town::STACKABLE == 0 {
                    assert_eq!(item::def_id(code), d.def, "{} listed", d.key);
                }
                listed += 1;
                let o = exchange::Offer { code, buy: slot % 2 == 0, qty: 3, done: 1, price: 50, value: 50, gold: 0, items: 1, aborted: false, placed: -1 };
                assert_eq!(exchange::offer_parse(&exchange::offer_text(&o)), Some(o));
                if s.offers.len() < 8 {
                    s.offers.push((s.offers.len(), o));
                }
            }
            let back = parse(line(&s).trim_end_matches('\n')).unwrap_or_else(|| panic!("save {n} did not read back"));
            assert_eq!(back, s, "save {n}");
        }
        assert!(rolled > 400 && stacked > 20 && listed > 600, "{rolled} rolled, {stacked} stacked, {listed} listed");
        // Any id an old save could hold: if the game still reads it as an item, its design
        // has a row (old blades read as swords, retired families keep theirs).
        let (mut old, mut retired) = (0, 0);
        for id in 1..=item::MAX_ID {
            let g = item::gear_of(id);
            if let Some(it) = item::item(g) {
                old += 1;
                let d = item::def_id(it.gear());
                let row = reg.get(d).unwrap_or_else(|| panic!("id {id} ({}) reads as design {d}, which has no row", it.name()));
                // Only a retired family's gear has a retired row, and nobody can wear it.
                assert_eq!(row.retired, it.slot < item::RING && it.wearers().is_empty(), "{}", row.key);
                retired += row.retired as u32;
            }
        }
        assert!(old > 400 && retired == 24, "{old} ids read, {retired} retired");
    }

    #[test]
    fn prestige_field_reads_leniently() {
        assert_eq!(parse_prestige("1,2,x,0,0,0,0,3"), [1, 2, 0, 0, 0, 0, 0, 3]);
        assert_eq!(parse_prestige(""), [0; 8]);
    }

    #[test]
    fn saves_survive_new_fields_old_versions_and_round_trips() {
        let s = Saved { name: "Austin".into(), account: "austin".into(), class: 2, level: 7, xp: 40, gold: 12, bank: 300, inv: [1, 2, 3, 4], equip: [18, 50, 66, 0], pack: { let mut p = [0; lw_kernel::item::PACK_SLOTS]; p[0] = 124; p[7] = 9; p }, mana: 0, ..Saved::default() };
        assert_eq!(parse(line(&s).trim_end_matches('\n')), Some(s.clone()));
        // Enchanted gear, a full pack and mana potions round-trip.
        let rich = Saved { equip: [18 | 0x7FFF_FF00, 50, 66, 0], pack: [9; lw_kernel::item::PACK_SLOTS], quick: vec![(1, 6), (0, 2), (3, 1), (0, 0)], ..s.clone() };
        assert_eq!(parse(line(&rich).trim_end_matches('\n')), Some(rich.clone()));
        assert_eq!(rich.quick_slots(), [(1, 6), (0, 2), (3, 1)]);
        // A save from before free quick slots: one stack per kind, in kind order.
        let old = parse("name=Austin\tclass=2\tmats=0,0,0,8\tmana=3\ttinct=0,2").unwrap();
        assert_eq!(old.quick_slots(), [(0, 6), (0, 2), (1, 3)]);
        // A field from a newer version is kept and written back; a missing one is defaulted.
        let newer = parse("name=Austin\tclass=2\tlevel=7\tfame=900\tpets=3,4").unwrap();
        assert_eq!((newer.level, newer.pack, newer.extra.as_str()), (7, [0; lw_kernel::item::PACK_SLOTS], "\tfame=900\tpets=3,4"));
        assert!(line(&newer).contains("\tfame=900\tpets=3,4\n"));
        // Version 3 and version 2 lines still load.
        let v3 = parse("Austin\t2\t7\t40\t12\t300\t1\t2\t3\t4\t18\t50\t66\t0\t124\t0\t0\t0\t0\t0\t0\t9").unwrap();
        assert_eq!(v3, Saved { gold: 0, bank: (12 + 300) * lw_kernel::town::GOLD_SCALE, ..s.clone() }, "old gold is scaled to the coin economy");
        let v2 = parse("Austin\t1\t7\t40\t3\t12\t300\t1\t2\t3\t4").unwrap();
        assert_eq!(v2.equip, [lw_kernel::item::weapon(1, 3), lw_kernel::item::ability(1, 1), lw_kernel::item::armor(1, 3), 0]);
        assert_eq!(parse("garbage"), None);
        // A character saved by an account keeps it; one from before accounts belongs to its name.
        assert_eq!(parse("name=Hero\taccount=austin\tclass=1").unwrap().account, "austin");
        assert_eq!(parse("name=Hero\tclass=1").unwrap().account, "hero");
        // A feature's own field comes out of the unknown ones, the rest stay.
        let mut extra = newer.extra.clone();
        assert_eq!(take_field(&mut extra, "pets").as_deref(), Some("3,4"));
        assert_eq!(extra, "\tfame=900");
        // The bank and exchange offers come back exactly.
        let o = lw_kernel::exchange::Offer { code: 9, buy: true, qty: 3, done: 1, price: 50, value: 50, gold: 0, items: 1, aborted: false, placed: -1 };
        let t = Saved { vault: (0..48).collect(), offers: vec![(2, o), (7, o)], ..s.clone() };
        assert_eq!(parse(line(&t).trim_end_matches('\n')), Some(t.clone()));
        // A save from before coins (no econ=2): carried gold banked, every amount scaled,
        // offers too; and only once (what it is saved as reads back unchanged).
        let k = lw_kernel::town::GOLD_SCALE;
        let before = line(&t).replace("\tecon=2", "");
        let moved = parse(before.trim_end_matches('\n')).unwrap();
        assert_eq!((moved.gold, moved.bank), (0, (12 + 300) * k));
        assert_eq!((moved.offers[0].1.price, moved.offers[0].1.value), (50 * k, 50 * k));
        assert_eq!(parse(line(&moved).trim_end_matches('\n')), Some(moved.clone()));
        // Coins in the pack round-trip at any size.
        let coins = Saved { pack: { let mut p = [0; lw_kernel::item::PACK_SLOTS]; p[3] = lw_kernel::item::coins(lw_kernel::item::COIN_MAX); p }, ..s.clone() };
        assert_eq!(parse(line(&coins).trim_end_matches('\n')), Some(coins));
    }
}
