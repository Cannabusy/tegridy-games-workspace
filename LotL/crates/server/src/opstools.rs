//! Offline tools for whoever runs the server (docs/operations.md): they read the data folder,
//! print, and stop, before anything listens. None of them prints a password hash, a salt or a
//! login key: `users.tsv` is never read here.
//!
//! * `--inspect ACCOUNT` (OPS-06): one account as saved, whether or not it is online: who holds
//!   it, when its file was last written, its characters with their gear, pack and bank (item
//!   names and instance ids), gold, Market offers, quarantine, ban and mute. Read-only: safe
//!   beside a running server.
//! * `--item-history ID` (OPS-07): one gear instance id through every world's `items.log`
//!   (with its rotated files), following it where it became another id (a forge upgrade into
//!   another design, a release from quarantine), and across the Market as far as identity
//!   allows: a listing's fills in `market-trades.tsv` name the buyers, and the copies those
//!   buyers collected under the same code are listed as candidates (the Market stacks equal
//!   listings, so which of them was this copy cannot be known). Lines of `admin.log` that name
//!   an id are shown too. Read-only.
//! * `--restore-account ACCOUNT --from BACKUP_DATA` (OPS-13): put one account's file back from
//!   a backup's data folder, with every world on the machine stopped. The backup's file is
//!   checked first (it reads whole, every character line is one this build plays, no gear id
//!   twice in it, none held by another account now); the file it replaces is kept as
//!   `<account>.tsv.bak`; the restore is a line in `admin.log`. Changes one file.

use crate::persist::{self, Saved};
use std::fmt::Write as _;
use std::path::Path;

/// Gear, a stack or coins, as a short label: `Name [id]`, `Copper Ore x12`, `1,500 coins`.
pub fn gear_label(g: u64, id: u64) -> String {
    use lw_kernel::item;
    if let Some(n) = item::coins_of(g) {
        return format!("{} coins", item::group(n));
    }
    let name = item::item(g).map_or_else(|| format!("unknown {g:x}"), |it| it.name());
    let n = item::stack_count(g);
    let mut out = if n > 1 { format!("{name} x{n}") } else { name };
    if id != 0 {
        let _ = write!(out, " [{id:x}]");
    }
    out
}

/// A Market code as a label: a material by its name, a listing by its item.
fn code_label(code: u64) -> String {
    use lw_kernel::town;
    if code & town::STACKABLE != 0 {
        let k = (code & !town::STACKABLE) as usize;
        return lw_kernel::config::ITEM_NAMES.get(k).map_or_else(|| format!("stack {k}"), |n| n.to_string());
    }
    lw_kernel::item::item(code).map_or_else(|| format!("code {code:x}"), |it| it.name())
}

fn hex_list(v: Option<String>) -> Vec<u64> {
    v.map_or(Vec::new(), |v| v.split(',').map(|x| u64::from_str_radix(x, 16).unwrap_or(0)).collect())
}

/// Where the account is online now, from the fresh presence files: (world, character).
fn online(accounts_dir: &Path, account: &str) -> Option<(String, String)> {
    let dir = std::fs::read_dir(accounts_dir.join("presence")).ok()?;
    for e in dir.flatten() {
        let fresh = e.metadata().and_then(|m| m.modified()).ok().is_some_and(|t| t.elapsed().unwrap_or_default() < crate::store::TAKEOVER_AFTER);
        let Ok(text) = std::fs::read_to_string(e.path()) else { continue };
        if !fresh {
            continue;
        }
        let mut lines = text.lines();
        let world = lines.next().and_then(|l| l.strip_prefix("#world\t")).unwrap_or("?").to_string();
        if let Some((_, name)) = lines.filter_map(|l| l.split_once('\t')).find(|(a, _)| a.eq_ignore_ascii_case(account)) {
            return Some((world, name.to_string()));
        }
    }
    None
}

/// The whole of one character, as text.
fn character(out: &mut String, s: &Saved) {
    use lw_kernel::item;
    let mut extra = s.extra.clone();
    let mode = match persist::take_field(&mut extra, "soft").as_deref().map(str::trim) {
        Some("2") => "softcore (converted)",
        Some(_) => "softcore",
        None => "permadeath",
    };
    let carried: i64 = s.pack.iter().filter_map(|&g| item::coins_of(g)).sum();
    let waiting: i64 = s.offers.iter().map(|(_, o)| o.gold).sum();
    let class = lw_kernel::class::class(s.class).name;
    let _ = writeln!(out, "character {} ({class}) level {} {mode}", s.name, s.level);
    let _ = writeln!(out, "  gold: bank {} carried {} waiting at the Market {}{}", item::group(s.bank), item::group(carried), item::group(waiting), if s.gold != 0 { format!(" old purse {}", item::group(s.gold)) } else { String::new() });
    if persist::take_field(&mut extra, "god").is_some() || persist::take_field(&mut extra, "test").is_some() {
        let _ = writeln!(out, "  tester (god mode or the free shop)");
    }
    let held = hex_list(persist::take_field(&mut extra, "ids"));
    let vids = hex_list(persist::take_field(&mut extra, "vids"));
    let id_at = |v: &[u64], k: usize| v.get(k).copied().unwrap_or(0);
    const WORN: [&str; 4] = ["weapon", "ability", "armour", "ring"];
    for (k, &g) in s.equip.iter().enumerate() {
        if g != 0 {
            let _ = writeln!(out, "  worn {}: {}", WORN[k], gear_label(g, id_at(&held, k)));
        }
    }
    for (k, &g) in s.pack.iter().enumerate() {
        if g != 0 {
            let _ = writeln!(out, "  pack {}: {}", k + 1, gear_label(g, id_at(&held, s.equip.len() + k)));
        }
    }
    let used = s.vault.iter().filter(|&&g| g != 0).count();
    let _ = writeln!(out, "  bank: {used} of {} slots used", s.vault.len().max(lw_kernel::town::VAULT_START));
    for (k, &g) in s.vault.iter().enumerate() {
        if g != 0 {
            let _ = writeln!(out, "  bank {}: {}", k + 1, gear_label(g, id_at(&vids, k)));
        }
    }
    for (slot, o) in &s.offers {
        let side = if o.buy { "buy" } else { "sell" };
        let _ = writeln!(out, "  market offer {}: {side} {} {}/{} at {} each, waiting {} coins and {} items{}", slot + 1, code_label(o.code), o.done, o.qty, item::group(o.price), item::group(o.gold), o.items, if o.aborted { ", stopped" } else { "" });
    }
    let quar: Vec<(u64, u64)> = persist::take_field(&mut extra, "quar").map_or(Vec::new(), |v| v.split(',').filter_map(|x| x.split_once(':').and_then(|(g, i)| Some((u64::from_str_radix(g, 16).ok()?, u64::from_str_radix(i, 16).ok()?)))).collect());
    for (g, id) in &quar {
        let _ = writeln!(out, "  QUARANTINED: {}", gear_label(*g, *id));
    }
    for (n, bag) in lw_kernel::world::bag_store::parse_bags(&persist::take_field(&mut extra, "bags").unwrap_or_default()).iter().enumerate() {
        let items: Vec<String> = bag.items.iter().zip(&bag.ids).filter(|(&g, _)| g != 0).map(|(&g, &id)| gear_label(g, id)).collect();
        let _ = writeln!(out, "  loot bag {} ({} s left): {}", n + 1, bag.secs, items.join(", "));
    }
}

/// `--inspect ACCOUNT`: the account as saved, as text. Err: no such account file.
pub fn inspect(accounts_dir: &Path, account: &str, now: u64) -> Result<String, String> {
    let account = account.to_ascii_lowercase();
    if !crate::store::file_safe(&account) {
        return Err(format!("{account:?} is not an account name"));
    }
    let path = accounts_dir.join("characters").join(format!("{account}.tsv"));
    let text = std::fs::read_to_string(&path).map_err(|e| format!("no saved characters for {account} ({e})"))?;
    let a = crate::store::parse(&text);
    let mut out = String::new();
    let _ = writeln!(out, "account {account}");
    let running = crate::store::Store::alive_in(accounts_dir, &a.holder);
    let _ = writeln!(out, "held by world {} ({})", if a.holder.is_empty() { "-" } else { &a.holder }, if running { "running" } else { "not running" });
    if let Some(t) = std::fs::metadata(&path).and_then(|m| m.modified()).ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()) {
        let secs = t.as_secs();
        let _ = writeln!(out, "file last written {} UTC ({} ago)", crate::reports::stamp_at(secs as i64), ago(now.saturating_sub(secs)));
    }
    match online(accounts_dir, &account) {
        Some((world, name)) => {
            let _ = writeln!(out, "online now on {world} as {name}");
        }
        None => {
            let _ = writeln!(out, "not online (last seen: when the file was last written, above)");
        }
    }
    let _ = writeln!(out, "starter kit had: {}, login gold last paid on day {}", if a.kit || !a.chars.is_empty() { "yes" } else { "no" }, a.daily);
    let _ = writeln!(out, "ban: {}", crate::admin::ban_words(accounts_dir, &account, now));
    let mut mutes = crate::admin::MuteList::open(accounts_dir);
    let _ = writeln!(out, "mute: {}", mutes.left(&account).map_or_else(|| "none".to_string(), |s| format!("muted {}", crate::admin::mute_words(s))));
    let fallen = crate::graveyard::read(accounts_dir, &account);
    let _ = writeln!(out, "graveyard: {} fallen{}", fallen.len(), if fallen.len() >= crate::graveyard::SHOWN { " or more" } else { "" });
    let mut total = 0i64;
    for s in &a.chars {
        character(&mut out, s);
        total += s.bank + s.gold + s.pack.iter().filter_map(|&g| lw_kernel::item::coins_of(g)).sum::<i64>() + s.offers.iter().map(|(_, o)| o.gold).sum::<i64>();
    }
    let _ = writeln!(out, "{} characters, {} gold in all", a.chars.len(), lw_kernel::item::group(total));
    Ok(out)
}

/// A log and its rotated files, oldest first: `name.2`, `name.1`, `name`.
fn rotated(dir: &Path, name: &str) -> Vec<String> {
    let mut out = Vec::new();
    for k in (1..=4).rev() {
        if let Ok(t) = std::fs::read_to_string(dir.join(format!("{name}.{k}"))) {
            out.extend(t.lines().map(String::from));
        }
    }
    if let Ok(t) = std::fs::read_to_string(dir.join(name)) {
        out.extend(t.lines().map(String::from));
    }
    out
}

/// The world data folders under `data`: itself, and each folder in it that has an
/// `items.log` (child worlds keep theirs in `data/<world>/`). (label, folder).
fn world_dirs(data: &Path) -> Vec<(String, std::path::PathBuf)> {
    let mut out = vec![("main".to_string(), data.to_path_buf())];
    let mut subs: Vec<_> = std::fs::read_dir(data).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.is_dir() && (p.join("items.log").exists() || p.join("items.log.1").exists())).collect()).unwrap_or_default();
    subs.sort();
    for p in subs {
        out.push((p.file_name().map_or_else(String::new, |n| n.to_string_lossy().into_owned()), p));
    }
    out
}

/// One `items.log` line, split: (unix, tick, id, design, what, where, cause, link).
struct ItemLine {
    world: String,
    unix: i64,
    id: u64,
    design: String,
    what: String,
    at: String,
    cause: String,
    link: u64,
}

fn parse_item_line(world: &str, l: &str) -> Option<ItemLine> {
    let f: Vec<&str> = l.split('\t').collect();
    if f.len() < 6 {
        return None;
    }
    Some(ItemLine {
        world: world.to_string(),
        unix: f[0].parse().ok()?,
        id: u64::from_str_radix(f[2], 16).ok()?,
        design: f[3].to_string(),
        what: f[4].to_string(),
        at: f[5].to_string(),
        cause: f.get(6).copied().unwrap_or("-").to_string(),
        link: f.get(7).and_then(|x| u64::from_str_radix(x, 16).ok()).unwrap_or(0),
    })
}

/// The account in an `items.log` place (`held:acct#3`, `bank:acct#3`, `bag:acct`).
fn place_account(at: &str) -> &str {
    let s = at.split_once(':').map_or(at, |(_, r)| r);
    s.split('#').next().unwrap_or(s)
}

/// `--item-history ID`: the copy's history, as text (oldest first).
pub fn item_history(data: &Path, id: u64) -> String {
    let dirs = world_dirs(data);
    let lines: Vec<ItemLine> = dirs.iter().flat_map(|(w, d)| rotated(d, "items.log").into_iter().filter_map(|l| parse_item_line(w, &l)).collect::<Vec<_>>()).collect();
    let mut out = String::new();
    let mut follow = vec![id];
    let mut seen: Vec<u64> = Vec::new();
    let mut listed: Vec<(i64, String, u64)> = Vec::new();
    while let Some(id) = follow.pop() {
        if seen.contains(&id) || seen.len() >= 64 {
            continue;
        }
        seen.push(id);
        let mut mine: Vec<&ItemLine> = lines.iter().filter(|l| l.id == id).collect();
        mine.sort_by_key(|l| l.unix);
        let _ = writeln!(out, "== {id:x} ({})", mine.first().map_or("no lines", |l| l.design.as_str()));
        for l in &mine {
            let link = if l.link == 0 { String::new() } else { format!(" -> {:x}", l.link) };
            let _ = writeln!(out, "{}  {}  {}  {}  {}{link}", crate::reports::stamp_at(l.unix), l.world, l.what, l.at, l.cause);
            if l.cause == "forge" && l.what == "gone" && l.link != 0 {
                follow.push(l.link);
            }
            if let Some(new) = l.what.strip_prefix("released from quarantine as ").and_then(|x| u64::from_str_radix(x.trim(), 16).ok()) {
                follow.push(new);
            }
            if l.cause == "market-list" && l.what == "gone" && l.link != 0 {
                listed.push((l.unix, place_account(&l.at).to_string(), l.link));
            }
        }
    }
    // Across the Market: fills of the listing's code sold by the lister, and what each buyer
    // collected under that code afterwards.
    for (t, seller, code) in &listed {
        let _ = writeln!(out, "== listed on the Market as {code:x} by {seller}: fills since then");
        let mut buyers: Vec<(i64, String)> = Vec::new();
        for (w, d) in &dirs {
            for l in rotated(d, "market-trades.tsv") {
                let f: Vec<&str> = l.split('\t').collect();
                if f.len() < 10 || u64::from_str_radix(f[2], 16).ok() != Some(*code) || f[9] != seller {
                    continue;
                }
                let Ok(when) = f[0].parse::<i64>() else { continue };
                if when + 1 < *t {
                    continue;
                }
                let _ = writeln!(out, "{}  {w}  sold {} to {} at {} each", crate::reports::stamp_at(when), f[4], f[8], f[5]);
                buyers.push((when, f[8].to_string()));
            }
        }
        for (when, buyer) in buyers {
            for l in lines.iter().filter(|l| l.cause == "market-collect" && l.link == *code && l.unix + 1 >= when && place_account(&l.at) == buyer).take(8) {
                let _ = writeln!(out, "  candidate {:x}: {}  {}  collected by {buyer}", l.id, crate::reports::stamp_at(l.unix), l.world);
            }
        }
    }
    // Admin actions that name an id (quarantine releases and discards).
    for (w, d) in &dirs {
        for l in rotated(d, "admin.log") {
            if seen.iter().any(|id| l.split(|c: char| !c.is_ascii_hexdigit()).any(|word| u64::from_str_radix(word, 16).ok() == Some(*id) && word.len() >= 8)) {
                let _ = writeln!(out, "admin ({w}): {l}");
            }
        }
    }
    out
}

/// `--restore-account`: Ok(what was done) or Err(why nothing was).
pub fn restore_account(data: &Path, accounts_dir: &Path, from: &Path, account: &str) -> Result<String, String> {
    let account = account.to_ascii_lowercase();
    if !crate::store::file_safe(&account) {
        return Err(format!("{account:?} is not an account name"));
    }
    // Every world stopped: no fresh presence file (each running world touches its own every
    // second, `lease.rs`).
    if let Ok(dir) = std::fs::read_dir(accounts_dir.join("presence")) {
        let running: Vec<String> = dir.flatten().filter_map(|e| {
            let stem = e.path().file_stem()?.to_str()?.to_string();
            crate::store::Store::alive_in(accounts_dir, &stem).then_some(stem)
        }).collect();
        if !running.is_empty() {
            return Err(format!("world(s) still running on this data folder: {} (stop the server first; a stopped world's lease goes stale within {} s)", running.join(", "), crate::store::TAKEOVER_AFTER.as_secs()));
        }
    }
    // The backup may be a data folder or an accounts folder; its file is characters/<account>.tsv.
    let backup_file = from.join("characters").join(format!("{account}.tsv"));
    let text = std::fs::read_to_string(&backup_file).map_err(|e| format!("no {} ({e})", backup_file.display()))?;
    let lines = text.lines().filter(|l| !l.starts_with('#') && !l.trim().is_empty()).count();
    let backup = crate::store::parse(&text);
    if backup.chars.len() != lines {
        return Err(format!("the backup's file has {lines} character lines but only {} read as characters this build plays: not restored", backup.chars.len()));
    }
    // Gear ids: none twice in the file, none on another account now.
    let ids = crate::store::account_ids(&account, &text);
    let dupes = crate::store::duplicates_in(&{ let mut v = ids.clone(); v.sort(); v });
    if !dupes.is_empty() {
        return Err(format!("the backup's file holds {} gear id(s) twice (first {:x}): not restored", dupes.len(), dupes[0].0));
    }
    let store = crate::store::Store::new(accounts_dir, "restore");
    let elsewhere: Vec<(u64, String)> = store.instance_ids().into_iter().filter(|(id, at)| !at.starts_with(&format!("{account}/")) && ids.iter().any(|(i, _)| i == id)).collect();
    if !elsewhere.is_empty() {
        let list: Vec<String> = elsewhere.iter().take(5).map(|(id, at)| format!("{id:x} at {at}")).collect();
        return Err(format!("{} gear id(s) in the backup are held by other accounts now ({}): restoring would duplicate them; not restored", elsewhere.len(), list.join(", ")));
    }
    if store.in_a_journal(&account) {
        return Err("an unfinished save batch in characters/journal/ names this account: start the server once and stop it (that finishes the batch), then restore".into());
    }
    // The world that holds it now keeps it (so it loads where it was); the login gold day and
    // starter kit never go back (no second payment).
    let live = store.read(&account);
    let holder = live.as_ref().map(|a| a.holder.clone()).filter(|h| !h.is_empty()).unwrap_or(backup.holder.clone());
    let daily = live.as_ref().map_or(backup.daily, |a| a.daily.max(backup.daily));
    let kit = backup.kit || live.as_ref().is_some_and(|a| a.kit || !a.chars.is_empty()) || !backup.chars.is_empty();
    let body: String = text.lines().skip_while(|l| l.starts_with("#holder\t")).map(|l| format!("{l}\n")).collect();
    store.replace_offline(&account, &(crate::store::header_kit(&holder, daily, kit) + &body))?;
    let gold: i64 = backup.chars.iter().map(|s| s.bank + s.gold + s.pack.iter().filter_map(|&g| lw_kernel::item::coins_of(g)).sum::<i64>() + s.offers.iter().map(|(_, o)| o.gold).sum::<i64>()).sum();
    let done = format!("restored {} character(s), {} gear ids, {} gold from the backup; the replaced file is {account}.tsv.bak; held by {}", backup.chars.len(), ids.len(), lw_kernel::item::group(gold), if holder.is_empty() { "-" } else { &holder });
    crate::reports::append_kept(&data.join("admin.log"), &crate::reports::admin_line("-", "shell", "restore-account", &account, "-", &from.display().to_string(), &done), crate::reports::ADMIN_MAX, crate::reports::ADMIN_KEEP);
    Ok(done)
}

fn ago(secs: u64) -> String {
    match secs {
        s if s >= 86_400 => format!("{} d {} h", s / 86_400, s % 86_400 / 3600),
        s if s >= 3600 => format!("{} h {} min", s / 3600, s % 3600 / 60),
        s => format!("{} min {} s", s / 60, s % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn root(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("lotl-ops-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("characters")).unwrap();
        dir
    }

    /// OPS-06: an offline account's characters, gear with instance ids, bank, gold, holder,
    /// ban and mute, from the files alone; nothing from `users.tsv` is shown.
    #[test]
    fn inspect_shows_an_offline_account_and_never_its_password() {
        use lw_kernel::item;
        let dir = root("inspect");
        std::fs::write(dir.join("users.tsv"), "user=Zed\tsalt=abcdef12\thash=deadbeefcafe\titer=1000\tmade=1\n").unwrap();
        let sword = item::weapon(lw_kernel::class::KNIGHT, 3);
        let mut s = Saved { name: "Zed".into(), account: "zed".into(), class: lw_kernel::class::KNIGHT, level: 12, bank: 1500, ..Default::default() };
        s.equip[0] = sword;
        s.pack[0] = item::coins(250);
        s.vault = vec![sword, 0];
        s.extra = format!("\tsoft=1\tids={},0,0,0\tvids=1234abcd,0\tquar={sword:x}:99", "abc123");
        assert!(crate::store::Store::new(&dir, "w1").write("zed", &(crate::store::header("w1", 5) + &persist::line(&s))));
        crate::admin::MuteList::open(&dir).set("zed", Some(60), "staff", "spam");
        let text = inspect(&dir, "ZED", crate::admin::unix_now()).unwrap();
        println!("{text}");
        let name = item::item(sword).unwrap().name();
        for want in ["account zed", "held by world w1 (not running)", "not online", "character Zed (Knight) level 12 softcore", "bank 1,500 carried 250", &format!("worn weapon: {name} [abc123]"), &format!("bank 1: {name} [1234abcd]"), "QUARANTINED", "[99]", "ban: none", "mute: muted for 1 more hour", "1 characters, 1,750 gold in all"] {
            assert!(text.contains(want), "missing {want:?}");
        }
        for secret in ["abcdef12", "deadbeef", "salt", "hash"] {
            assert!(!text.contains(secret), "printed {secret}");
        }
        assert!(inspect(&dir, "nobody", 0).is_err());
        assert!(inspect(&dir, "../etc", 0).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// OPS-13: one account's file comes back from a backup only with every world stopped,
    /// only if it reads whole and duplicates nothing; the old file is kept and the restore
    /// logged. Nothing else changes.
    #[test]
    fn restore_account_checks_the_backup_and_keeps_the_old_file() {
        use lw_kernel::item;
        let (live, backup) = (root("restore-live"), root("restore-backup"));
        let sword = item::weapon(lw_kernel::class::KNIGHT, 3);
        let mut s = Saved { name: "Ann".into(), account: "ann".into(), class: lw_kernel::class::KNIGHT, level: 9, bank: 900, ..Default::default() };
        s.pack[0] = sword;
        s.extra = "\tids=0,0,0,0,aa01".into();
        let old = Saved { level: 2, bank: 5, extra: String::new(), pack: [0; item::PACK_SLOTS], ..s.clone() };
        let other = Saved { name: "Bo".into(), account: "bo".into(), ..old.clone() };
        assert!(crate::store::Store::new(&backup, "w1").write("ann", &(crate::store::header("w1", 3) + &persist::line(&s))));
        assert!(crate::store::Store::new(&live, "w2").write("ann", &(crate::store::header_kit("w2", 9, true) + &persist::line(&old))));
        assert!(crate::store::Store::new(&live, "w2").write("bo", &(crate::store::header("w2", 9) + &persist::line(&other))));
        // A running world: refused, nothing changed.
        std::fs::create_dir_all(live.join("presence")).unwrap();
        std::fs::write(live.join("presence").join("w2.tsv"), "#world\tW2\n").unwrap();
        let err = restore_account(&live, &live, &backup, "Ann").unwrap_err();
        assert!(err.contains("still running") && err.contains("w2"), "{err}");
        assert_eq!(crate::store::Store::new(&live, "x").read("ann").unwrap().chars[0].level, 2);
        std::fs::remove_file(live.join("presence").join("w2.tsv")).unwrap();
        // Another account holds the same gear id now: refused (it would be a duplicate).
        let bo_dup = Saved { extra: "\tids=0,0,0,0,aa01".into(), pack: s.pack, ..other.clone() };
        assert!(crate::store::Store::new(&live, "w2").write("bo", &(crate::store::header("w2", 9) + &persist::line(&bo_dup))));
        let err = restore_account(&live, &live, &backup, "ann").unwrap_err();
        assert!(err.contains("held by other accounts") && err.contains("aa01"), "{err}");
        assert!(crate::store::Store::new(&live, "w2").write("bo", &(crate::store::header("w2", 9) + &persist::line(&other))));
        // An unreadable character line in the backup: refused.
        std::fs::write(backup.join("characters").join("cy.tsv"), "#holder\tw1\tdaily=1\nname=Cy\taccount=cy\tclass=250\tlevel=3\n").unwrap();
        assert!(restore_account(&live, &live, &backup, "cy").unwrap_err().contains("not restored"));
        // Every world stopped and the backup sound: restored, held by the world that held it,
        // login gold day kept, the old file kept, and the restore in admin.log.
        let done = restore_account(&live, &live, &backup, "ann").unwrap();
        assert!(done.contains("restored 1 character(s), 1 gear ids, 900 gold"), "{done}");
        let a = crate::store::Store::new(&live, "x").read("ann").unwrap();
        assert_eq!((a.holder.as_str(), a.daily, a.kit, a.chars[0].level, a.chars[0].bank), ("w2", 9, true, 9, 900));
        assert_eq!(crate::store::parse(&std::fs::read_to_string(live.join("characters").join("ann.tsv.bak")).unwrap()).chars[0].level, 2);
        let log = std::fs::read_to_string(live.join("admin.log")).unwrap();
        assert!(log.contains("restore-account") && log.contains("target ann"), "{log}");
        // The .bak is not an account file: a scan does not see the old copy's ids.
        assert!(crate::store::Store::new(&live, "x").duplicate_ids().is_empty());
        let _ = std::fs::remove_dir_all(&live);
        let _ = std::fs::remove_dir_all(&backup);
    }

    /// OPS-07: one id followed through two worlds' logs, a forge upgrade into another id, and
    /// across the Market to the copies the buyer collected under the listing's code. Old lines
    /// (no cause column) still read.
    #[test]
    fn item_history_follows_an_id_through_the_forge_and_the_market() {
        let dir = root("history");
        std::fs::create_dir_all(dir.join("w2")).unwrap();
        std::fs::write(dir.join("items.log.1"), "100\t1\taa000001\tsword\tmade\tbag:ann\n").unwrap();
        std::fs::write(
            dir.join("items.log"),
            "110\t2\taa000001\tsword\tmoved from bag:ann\theld:ann#0\tpickup\t-\n\
             120\t3\taa000001\tsword\tgone\theld:ann#0\tforge\tbb000002\n\
             120\t3\tbb000002\tsword2\tmade\theld:ann#0\tforge\taa000001\n\
             130\t4\tbb000002\tsword2\tgone\theld:ann#0\tmarket-list\t5c\n\
             131\t4\tcc000003\tother\tmade\theld:ann#0\tadmin\t-\n",
        )
        .unwrap();
        std::fs::write(dir.join("market-trades.tsv"), format!("{}140\t9\t5c\tSword\t1\t500\t500\t10\tbob\tann\n", crate::market_log::TRADES_HEADER)).unwrap();
        std::fs::write(dir.join("w2").join("items.log"), "150\t7\tdd000004\tsword2\tmade\theld:bob#1\tmarket-collect\t5c\n").unwrap();
        std::fs::write(dir.join("admin.log"), "2026-12-19 00:00:00\tW\tstaff\top 21 release\ttarget x\targ 0\t-\tReleased aa000001\n").unwrap();
        let text = item_history(&dir, 0xaa000001);
        println!("{text}");
        for want in ["== aa000001 (sword)", "made  bag:ann", "pickup", "forge -> bb000002", "== bb000002", "market-list -> 5c", "sold 1 to bob at 500", "candidate dd000004", "w2", "admin (main)"] {
            assert!(text.contains(want), "missing {want:?}");
        }
        assert!(!text.contains("cc000003"), "an unrelated copy is not shown");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
