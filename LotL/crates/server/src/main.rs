//! Barebones world server: one world, one process.
//!
//!   server [--port 7777] [--seats 210] [--seed N] [--web web] [--data data] [--content content] [--workers N] [--mature]
//!          [--worlds worlds.cfg] [--world NAME] [--users data/users.tsv] [--child] [--free-gold]
//!          [--loot-candidate] [--guide-unbounded] [--market-rarity] [--uncapped-values] [--egg-formula-c] [--egg-incubator-top=RARITY] [--egg-hatch-up=live|no-divine|off]
//!          [--rarity-candidate] [--gather-candidate] [--upgrade-candidate]
//!
//! Players sign in with a username and password (`users.tsv`, shared by every world on the
//! machine), pick a world from `worlds.cfg`, then pick or make a character (an account's
//! characters are the same on every world: `store.rs`). A
//! server started by hand also starts the other worlds of `worlds.cfg` that run on this machine
//! (see `worlds.rs`); `--child` marks one started that way, which starts no others.
//!
//! Threads: the kernel thread (this one) owns the world and ticks at 30 Hz; network workers
//! own the sockets and build each client's snapshot from the shared tick frame; one acceptor.
//! It serves the browser test client from `--web`, the game on `/ws`, and numbers on `/status`.

mod admin;
mod characters;
mod claims;
mod crash;
mod clans;
mod dev;
mod frame;
mod game;
mod graveyard;
mod layouts;
mod lease;
mod market_log;
mod memory;
mod net;
mod opstools;
mod persist;
mod petframe;
mod reports;
mod sidedisk;
mod social;
mod store;
mod tickstats;
mod users;
mod worlds;

use lw_kernel::config::WorldConfig;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex};

fn main() {
    // Big blocks stay mapped and go back to the system when freed (MEM-02, `memory.rs`).
    memory::fix_mmap_threshold();
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // `server.args` in the working directory (the VPS's ~/live): economy candidate switches
    // the reviewer turned on for the private server (docs/REVIEW-CHARTER.md), written by the
    // release workflow. Only candidate flags are taken; the main world forwards them to its
    // child worlds as it does command-line flags. A missing file changes nothing.
    if !args.iter().any(|a| a == "--child") {
        args.extend(args_file_flags(&std::fs::read_to_string("server.args").unwrap_or_default()));
    }
    // `--content-report [--content <dir>]`: every dungeon against the phase 8 standard, as
    // docs/content-status.md is written. Nothing else is printed, nothing is started.
    if args.iter().any(|a| a == "--content-report") {
        let dir = args.iter().position(|a| a == "--content").and_then(|i| args.get(i + 1)).cloned().unwrap_or_else(|| "content".into());
        match lw_kernel::content::Content::load(std::path::Path::new(&dir)) {
            Ok(c) => print!("{}", lw_kernel::report::markdown(&c)),
            Err(e) => {
                eprintln!("the content pack in {dir:?} cannot be used:\n    {e}");
                std::process::exit(2);
            }
        }
        return;
    }
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str, default: u64| value(name).and_then(|v| v.parse().ok()).unwrap_or(default);
    let port = number("--port", 7777);
    // Residents: `--seats N` is the fewest, `--seats N-M` a range; each start picks a count in
    // it at random (Austin, 2026-12-12: 150 to 200 bots a world), never past MAX_SEATS.
    let (seats_lo, seats_hi) = seat_range(value("--seats").as_deref());
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let workers = (number("--workers", (cores as u64).saturating_sub(1).clamp(1, 4)) as usize).max(1);
    let web = PathBuf::from(value("--web").unwrap_or_else(|| "web".into()));

    // Offline checks (`--scan-items`, `--rollback-check`): they read the account store, change
    // nothing and stop, before anything listens, so they are safe beside a running server.
    {
        let data = PathBuf::from(value("--data").unwrap_or_else(|| "data".into()));
        let users_path = value("--users").map(PathBuf::from).unwrap_or_else(|| data.join("users.tsv"));
        let accounts_dir = users_path.parent().map_or_else(|| PathBuf::from("."), |p| p.to_path_buf());
        // `--scan-items`: read every account's save for item instance ids claimed more than once,
        // print them and stop. Changes nothing; safe beside a running server.
        if args.iter().any(|a| a == "--scan-items") {
            let store = store::Store::new(&accounts_dir, "scan");
            let (all, dupes) = (store.instance_ids(), store.duplicate_ids());
            println!("{} item ids in {}", all.len(), accounts_dir.join("characters").display());
            for (id, places) in &dupes {
                println!("DUPLICATE {id:x}: {}", places.join(", "));
            }
            println!("{} claimed more than once", dupes.len());
            std::process::exit(if dupes.is_empty() { 0 } else { 1 });
        }
        // `--inspect ACCOUNT` (OPS-06): one account as saved, online or not. Read-only.
        if let Some(account) = value("--inspect") {
            if lw_kernel::content::Content::load(&PathBuf::from(value("--content").unwrap_or_else(|| "content".into()))).is_err() {
                eprintln!("(no content pack: items show their code names)");
            }
            match opstools::inspect(&accounts_dir, &account, admin::unix_now()) {
                Ok(text) => {
                    print!("{text}");
                    std::process::exit(0);
                }
                Err(e) => {
                    eprintln!("--inspect: {e}");
                    std::process::exit(1);
                }
            }
        }
        // `--restore-account ACCOUNT --from BACKUP_DATA` (OPS-13): one account's file back
        // from a backup, every world stopped (refused otherwise).
        if let Some(account) = value("--restore-account") {
            let Some(from) = value("--from") else {
                eprintln!("--restore-account: give the backup's data folder with --from");
                std::process::exit(2);
            };
            match opstools::restore_account(&data, &accounts_dir, Path::new(&from), &account) {
                Ok(done) => {
                    println!("{done}");
                    std::process::exit(0);
                }
                Err(e) => {
                    eprintln!("--restore-account: {e}");
                    std::process::exit(1);
                }
            }
        }
        // `--item-history ID` (OPS-07): one gear instance id through every world's items.log.
        if let Some(id) = value("--item-history") {
            let Ok(id) = u64::from_str_radix(id.trim().trim_start_matches("0x"), 16) else {
                eprintln!("--item-history: give the id in hex, as items.log and --inspect show it");
                std::process::exit(2);
            };
            print!("{}", opstools::item_history(&data, id));
            std::process::exit(0);
        }
        // `--layouts-export DIR` / `--layouts-import DIR` (EDIT-010): copy every live dungeon
        // layout and realm place that fits the content pack out to DIR, or bring DIR's into the
        // accounts folder (each replaced file backed up first; a running server reads them at its
        // next start). Prints what was skipped and why.
        for (flag, export) in [("--layouts-export", true), ("--layouts-import", false)] {
            if let Some(dir) = value(flag) {
                let content = match lw_kernel::content::Content::load(&PathBuf::from(value("--content").unwrap_or_else(|| "content".into()))) {
                    Ok(c) => c,
                    Err(e) => {
                        eprintln!("content: {e}");
                        std::process::exit(2);
                    }
                };
                let r = if export { layouts::export(&accounts_dir, &content, Path::new(&dir)) } else { layouts::import(&accounts_dir, &content, Path::new(&dir)) };
                match r {
                    Ok((l, p, skipped)) => {
                        println!("{} {l} dungeon layouts and {p} realm places", if export { "exported" } else { "imported" });
                        for s in &skipped {
                            println!("skipped {s}");
                        }
                        std::process::exit(0);
                    }
                    Err(e) => {
                        eprintln!("{flag}: {e}");
                        std::process::exit(1);
                    }
                }
            }
        }
        // `--rollback-check`: may the binary be rolled back to a build whose Market lists plain
        // codes only (protocol 126 and before)? Such a build reads every saved offer as
        // `town::plain(code)`, so an offer whose code is not plain (a rarity-keyed listing,
        // DR-02) would lose what it holds on the way back. Prints each one and exits 1 if there is
        // any. Run it with the live build before swapping in a rollback copy
        // (docs/operations.md).
        if args.iter().any(|a| a == "--rollback-check") {
            let found = rollback_blockers(&accounts_dir.join("characters"), &data);
            for f in &found {
                println!("NOT PLAIN {f}");
            }
            println!("{} saved Market states a plain-listing build would misread", found.len());
            std::process::exit(if found.is_empty() { 0 } else { 1 });
        }
    }

    // From here on a panic on any thread ends the process, with a line in crash.log (SEC-07).
    crash::install(PathBuf::from(value("--data").unwrap_or_else(|| "data".into())));

    let listener = TcpListener::bind(("0.0.0.0", port as u16)).unwrap_or_else(|e| {
        eprintln!("cannot listen on port {port}: {e}");
        std::process::exit(1);
    });
    let shared = Arc::new(game::Shared {
        frame: Mutex::new(Arc::new(frame::TickFrame::empty())),
        fresh: Condvar::new(),
        status: Mutex::new("{}".into()),
        net: game::NetStats::default(),
        chat: Mutex::new(game::ChatLog::default()),
    });

    // Connection caps (SEC-04): per address (loopback exempt, for local bots) and in all.
    let limits = Arc::new(net::Limits::new(number("--conns-per-ip", 16) as u32, number("--max-conns", 4096) as usize));
    let (cmd_tx, cmd_rx) = channel();
    let (auth_tx, auth_rx) = channel();
    let (mut socket_txs, mut reply_txs) = (Vec::new(), Vec::new());
    for idx in 0..workers {
        let (socket_tx, socket_rx) = channel();
        let (reply_tx, reply_rx) = channel();
        socket_txs.push(socket_tx);
        reply_txs.push(reply_tx);
        let (cmd, auth, shared, web, limits) = (cmd_tx.clone(), auth_tx.clone(), shared.clone(), web.clone(), limits.clone());
        std::thread::Builder::new()
            .name(format!("net-{idx}"))
            .spawn(move || net::worker(idx, socket_rx, reply_rx, cmd, auth, shared, web, limits))
            .expect("spawn network worker");
    }
    // Accounts: shared by every world on this machine, checked on their own thread.
    let data = PathBuf::from(value("--data").unwrap_or_else(|| "data".into()));
    let users_path = value("--users").map(PathBuf::from).unwrap_or_else(|| data.join("users.tsv"));
    let users = users::Users::open(&users_path);
    println!("  accounts: {} in {}", users.len(), users_path.display());
    {
        let (cmd, replies) = (cmd_tx.clone(), reply_txs.clone());
        std::thread::Builder::new().name("sign-in".into()).spawn(move || users::run(auth_rx, users, cmd, replies)).expect("spawn sign-in thread");
    }

    // The world list, and the other worlds this server starts.
    let worlds_path = PathBuf::from(value("--worlds").unwrap_or_else(|| "worlds.cfg".into()));
    let mut list = worlds::load(&worlds_path);
    let here = worlds::find_self(&mut list, value("--world").as_deref(), port as u16);
    println!("  world: {} ({} in the list)", list[here as usize].entry.name, list.len());
    let child = args.iter().any(|a| a == "--child");
    let accounts_dir = users_path.parent().map_or_else(|| PathBuf::from("."), |p| p.to_path_buf());
    let mut children: Vec<(String, std::process::Command, std::process::Child)> = Vec::new();
    if !child {
        // Characters are shared by every world: once, before any world starts, the ones each
        // world kept on its own move into the shared store.
        store::migrate(&accounts_dir, &data, &worlds::slug(&list[here as usize].entry.name));
        let me = std::env::current_exe().unwrap_or_else(|_| "server".into());
        for (i, w) in list.iter().enumerate().filter(|(i, w)| *i != here as usize && w.seats > 0 && worlds::local(&w.entry.address)) {
            let Some(p) = worlds::port_of(&w.entry.address) else { continue };
            let mut c = std::process::Command::new(&me);
            c.args(["--child", "--port", &p.to_string(), "--seats", &w.seats_spec, "--world", &w.entry.name]);
            c.arg("--worlds").arg(&worlds_path).arg("--users").arg(&users_path).arg("--data").arg(data.join(worlds::slug(&w.entry.name)));
            for flag in ["--content", "--web", "--workers", "--conns-per-ip", "--max-conns"] {
                if let Some(v) = value(flag) {
                    c.args([flag, &v]);
                }
            }
            if args.iter().any(|a| a == "--mature") {
                c.arg("--mature");
            }
            if args.iter().any(|a| a == "--free-gold") {
                c.arg("--free-gold");
            }
            if args.iter().any(|a| a == "--loot-candidate") {
                c.arg("--loot-candidate");
            }
            for a in args.iter().filter(|a| a.starts_with("--egg-")) {
                c.arg(a);
            }
            if args.iter().any(|a| a == "--guide-unbounded") {
                c.arg("--guide-unbounded");
            }
            if args.iter().any(|a| a == "--uncapped-values") {
                c.arg("--uncapped-values");
            }
            if args.iter().any(|a| a == "--baseline-prices") {
                c.arg("--baseline-prices");
            }
            for a in args.iter().filter(|a| lw_kernel::progression::EconConfig::FLAGS.contains(&a.as_str())) {
                c.arg(a);
            }
            match c.spawn() {
                Ok(child) => {
                    println!("  started world {} ({}) on port {p} with {} seats", i + 1, w.entry.name, w.seats_spec);
                    children.push((w.entry.name.clone(), c, child));
                }
                Err(e) => println!("  could not start world {}: {e}", w.entry.name),
            }
        }
    }
    if !children.is_empty() {
        let data = data.clone();
        std::thread::Builder::new().name("world-watch".into()).spawn(move || watch_children(children, &data)).expect("spawn world watch");
    }
    let world_list: Vec<_> = list.into_iter().map(|w| w.entry).collect();

    {
        let shared = shared.clone();
        std::thread::Builder::new().name("accept".into()).spawn(move || net::acceptor(listener, socket_txs, limits, shared)).expect("spawn acceptor");
    }

    println!("LotL server: {seats_lo}-{seats_hi} seats, {workers} network workers");
    if cfg!(debug_assertions) {
        println!("  note: built without --release. Fine for testing; for playing use run.bat or cargo run --release --bin server");
    }
    println!("  slow ticks (over 50 ms of work, or 100 ms between ticks) are listed here and in data/slow.log; five-minute tick summaries in data/tickstats.log");
    println!("  game    http://localhost:{port}/");
    println!("  status  http://localhost:{port}/status");
    if !web.join("index.html").exists() {
        println!("  note: no index.html in {:?}; run from the repository root or pass --web", web);
    }

    // A new realm every start: with no --seed, the clock picks one.
    let seed = match value("--seed") {
        Some(v) => v.parse().unwrap_or(1),
        None => std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64),
    };
    println!("  seed {seed}");
    let seats = seats_lo + (lw_kernel::rng::mix(seed ^ 0x5EA7) % (seats_hi - seats_lo + 1) as u64) as u32;
    println!("  residents: {seats} (of {seats_lo}-{seats_hi}); {} places in all", lw_kernel::config::WORLD_CAP);
    // The content pack: what the editor writes. A pack with a mistake in it stops the start
    // and says where, rather than running a world nobody intended.
    let dir = PathBuf::from(value("--content").unwrap_or_else(|| "content".into()));
    let content = match lw_kernel::content::Content::load(&dir) {
        Ok(c) => std::sync::Arc::new(c),
        Err(e) => {
            eprintln!("  the content pack in {dir:?} cannot be used:\n    {e}");
            std::process::exit(2);
        }
    };
    println!("  content: {} enemies, {} shots, {} dungeons from {dir:?} (pack {:016x})", content.monsters.len(), content.shots.len(), content.dungeons.len(), content.hash);
    // DR-03 candidate (off): default worths without the 2B ceiling (`town::value_cap`).
    lw_kernel::town::set_uncapped_values(args.iter().any(|a| a == "--uncapped-values"));
    // ECON-BASE (on since 2026-12-18, Austin): the day-zero baseline guide prices. The build
    // ships the table (`pricing::SHIPPED_BASELINE`, the client shows the same); the content
    // folder's copy wins when present, so a table edit needs no rebuild. `--baseline-prices`
    // is still accepted and changes nothing.
    let path = dir.join("economy").join("baseline-prices.tsv");
    if path.exists() {
        match std::fs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| lw_kernel::pricing::set_baseline_prices(&t)) {
            Ok(n) => println!("  baseline prices: {n} Market codes from {path:?}"),
            Err(e) => {
                eprintln!("  baseline prices: {path:?} cannot be used: {e}");
                std::process::exit(2);
            }
        }
    } else {
        println!("  baseline prices: the shipped table ({} Market codes)", lw_kernel::pricing::SHIPPED_BASELINE.lines().filter(|l| !l.starts_with('#') && !l.starts_with("code")).count());
    }
    let cfg = game::Config { content, world: WorldConfig::for_seats(seed, seats), mature: args.iter().any(|a| a == "--mature"), free_gold: args.iter().any(|a| a == "--free-gold"), loot_candidate: args.iter().any(|a| a == "--loot-candidate"), eggs: egg_config(&args), guide_unbounded: args.iter().any(|a| a == "--guide-unbounded"), econ: lw_kernel::progression::EconConfig::from_args(&args), accounts_dir, primary: !child, data, worlds: world_list, here };
    game::run(cfg, cmd_rx, reply_txs, shared);
}

/// The egg configuration from `--egg-formula-c`, `--egg-incubator-top=<rarity name or 0-4>`
/// and `--egg-hatch-up=<live|no-divine|off>` (Register 3 S46: experimental, each off by
/// default; `pet::EGG_LIVE` without them). An unknown value stops the server.
fn egg_config(args: &[String]) -> lw_kernel::pet::EggConfig {
    use lw_kernel::pet::{EggFormula, EGG_LIVE, HATCH_UPS, RARITY_NAMES};
    let mut cfg = EGG_LIVE;
    for a in args {
        if a == "--egg-formula-c" {
            cfg.formula = EggFormula::C;
        } else if a == "--egg-formula-d" {
            cfg.formula = EggFormula::D;
        } else if let Some(v) = a.strip_prefix("--egg-incubator-top=") {
            let top = v.parse::<u8>().ok().filter(|&n| (n as usize) < RARITY_NAMES.len()).or_else(|| RARITY_NAMES.iter().position(|n| n.eq_ignore_ascii_case(v)).map(|n| n as u8));
            cfg.incubator_top = top.unwrap_or_else(|| {
                eprintln!("--egg-incubator-top: {v:?} is not a rarity (Common .. Divine, or 0-4)");
                std::process::exit(2)
            });
        } else if let Some(v) = a.strip_prefix("--egg-guaranteed-top=") {
            let top = v.parse::<u8>().ok().filter(|&n| (n as usize) < RARITY_NAMES.len()).or_else(|| RARITY_NAMES.iter().position(|n| n.eq_ignore_ascii_case(v)).map(|n| n as u8));
            cfg.guaranteed_top = top.unwrap_or_else(|| {
                eprintln!("--egg-guaranteed-top: {v:?} is not a rarity (Common .. Divine, or 0-4)");
                std::process::exit(2)
            });
        } else if let Some(v) = a.strip_prefix("--egg-hatch-up=") {
            cfg.hatch_up = HATCH_UPS.iter().find(|(n, _)| *n == v).map(|(_, h)| *h).unwrap_or_else(|| {
                eprintln!("--egg-hatch-up: {v:?} is not live, no-divine or off");
                std::process::exit(2)
            });
        } else if a.starts_with("--egg-") {
            eprintln!("unknown flag {a}");
            std::process::exit(2);
        }
    }
    cfg
}

/// `--seats`: "N" means N up to `MAX_SEATS`, "N-M" means N to M; none means `MIN_SEATS` up to
/// `MAX_SEATS`. Both ends are kept within `MAX_SEATS`.
fn seat_range(arg: Option<&str>) -> (u32, u32) {
    use lw_kernel::config::{MAX_SEATS, MIN_SEATS};
    let parse = |s: &str| s.trim().parse::<u32>().ok().map(|n| n.min(MAX_SEATS));
    match arg {
        Some(a) => match a.split_once('-') {
            Some((lo, hi)) => {
                let (lo, hi) = (parse(lo).unwrap_or(MIN_SEATS), parse(hi).unwrap_or(MAX_SEATS));
                (lo.min(hi), hi.max(lo))
            }
            None => (parse(a).unwrap_or(MIN_SEATS), MAX_SEATS),
        },
        None => (MIN_SEATS, MAX_SEATS),
    }
}

/// The child worlds this world started: one that stops (a panic ends a world's process,
/// SEC-07) is noted in this world's crash.log and started again after 5 s, as systemd does
/// for this one. Nothing else ends a world, so a stop is never planned.
fn watch_children(mut children: Vec<(String, std::process::Command, std::process::Child)>, data: &Path) {
    loop {
        std::thread::sleep(std::time::Duration::from_secs(2));
        for (name, cmd, child) in children.iter_mut() {
            let Ok(Some(status)) = child.try_wait() else { continue };
            let text = format!("world {name} stopped ({status}); starting it again in 5 s");
            eprintln!("  {text}");
            crash::note(data, &text);
            std::thread::sleep(std::time::Duration::from_secs(5));
            match cmd.spawn() {
                Ok(c) => *child = c,
                Err(e) => crash::note(data, &format!("world {name} could not be started again: {e}")),
            }
        }
    }
}

#[cfg(test)]
mod seat_tests {
    #[test]
    fn seat_ranges() {
        assert_eq!(super::seat_range(None), (150, 200));
        assert_eq!(super::seat_range(Some("150")), (150, 200));
        assert_eq!(super::seat_range(Some("100-100")), (100, 100));
        assert_eq!(super::seat_range(Some("150-900")), (150, 200));
    }
}

/// The candidate flags in a `server.args` file: whitespace-separated, `#` starts a comment.
/// Anything that is not an economy, loot or egg candidate switch is ignored with a warning.
fn args_file_flags(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    for tok in text.lines().map(|l| l.split('#').next().unwrap_or("")).flat_map(|l| l.split_whitespace()) {
        let ok = lw_kernel::progression::EconConfig::FLAGS.contains(&tok) || tok == "--loot-candidate" || tok == "--uncapped-values" || tok == "--baseline-prices" || tok.starts_with("--egg-");
        if ok {
            out.push(tok.to_string());
        } else {
            eprintln!("server.args: ignoring {tok:?} (only candidate switches are read from the file)");
        }
    }
    out
}

#[cfg(test)]
mod args_file_tests {
    #[test]
    fn only_candidate_flags_are_taken() {
        let got = super::args_file_flags("--rarity-b --egg-formula-d # loot and eggs\n--wipe --seats 9\n--gather-candidate\n");
        assert_eq!(got, ["--rarity-b", "--egg-formula-d", "--gather-candidate"]);
        assert!(super::args_file_flags("").is_empty());
    }
}

/// Every persisted Market state a plain-listing build (protocol 126 and before) would misread
/// (`--rollback-check`, DR-02): a saved offer whose code is not its plain listing code, in
/// every account file of `characters` and in an unfinished save batch there (`journal/`,
/// which the next start writes out); and a guide price kept for a rarity-keyed code in
/// `data/guides.tsv` or a world folder's (an older build files it under the plain code, over
/// the Common guide). Market logs (market-trades, market-stats) are append-only and an older
/// build only writes them, so they are not read here.
fn rollback_blockers(characters: &std::path::Path, data: &std::path::Path) -> Vec<String> {
    let mut out = Vec::new();
    let offers = |out: &mut Vec<String>, at: &str, text: &str| {
        for c in store::parse(text).chars {
            for (slot, o) in &c.offers {
                if o.code != 0 && lw_kernel::town::plain(o.code) != o.code {
                    out.push(format!("{at}/{} slot {slot} code {:#x}", c.name, o.code));
                }
            }
        }
    };
    let files = |dir: &std::path::Path, ext: &str| -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = std::fs::read_dir(dir).map(|d| d.flatten().map(|e| e.path()).filter(|p| p.extension().and_then(|x| x.to_str()) == Some(ext)).collect()).unwrap_or_default();
        v.sort();
        v
    };
    for path in files(characters, "tsv") {
        if let (Some(account), Ok(text)) = (path.file_stem().and_then(|s| s.to_str()), std::fs::read_to_string(&path)) {
            offers(&mut out, account, &text);
        }
    }
    // An unfinished batch: `@@account\t<name>\t<bytes>\n<file>` blocks.
    for path in files(&characters.join("journal"), "batch") {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        let mut rest = text.as_str();
        while let Some(head) = rest.strip_prefix("@@account\t") {
            let Some((line, after)) = head.split_once('\n') else { break };
            let Some((account, len)) = line.split_once('\t').and_then(|(a, l)| Some((a, l.parse::<usize>().ok()?))) else { break };
            let Some(body) = after.get(..len) else { break };
            offers(&mut out, &format!("journal {account}"), body);
            rest = &after[len..];
        }
    }
    // Guide prices: the data folder's own file and each world folder's.
    let mut guides = vec![data.join("guides.tsv")];
    if let Ok(d) = std::fs::read_dir(data) {
        let mut sub: Vec<PathBuf> = d.flatten().map(|e| e.path().join("guides.tsv")).filter(|p| p.is_file()).collect();
        sub.sort();
        guides.extend(sub);
    }
    for path in guides {
        let Ok(text) = std::fs::read_to_string(&path) else { continue };
        for line in text.lines() {
            if let Some(code) = line.split_once('\t').and_then(|(c, _)| c.trim().parse::<u64>().ok()) {
                if lw_kernel::town::plain(code) != code && lw_kernel::town::tradeable(lw_kernel::town::plain(code)) {
                    out.push(format!("{} guide for code {code:#x}", path.display()));
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod rollback_tests {
    /// DR-02 rollback guard: plain offers and guides pass; an offer keyed by rarity (in an
    /// account file or an unfinished save batch) or a guide kept for one blocks a binary
    /// rollback to a plain-listing build.
    #[test]
    fn rarity_keyed_market_states_block_a_binary_rollback() {
        use crate::persist::{self, Saved};
        use lw_kernel::item::{self, Mods};
        let dir = std::env::temp_dir().join(format!("lotl-rollback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let plain = item::weapon(lw_kernel::class::KNIGHT, 3);
        let rare = plain | Mods { rarity: 2, ..Mods::default() }.pack();
        let offer = |code| lw_kernel::exchange::Offer { code, qty: 1, price: 100, ..Default::default() };
        let write = |name: &str, code| {
            let s = Saved { name: name.into(), account: name.to_lowercase(), class: lw_kernel::class::KNIGHT, level: 3, offers: vec![(0, offer(code))], ..Saved::default() };
            std::fs::write(dir.join(format!("{}.tsv", name.to_lowercase())), crate::store::header("w1", 0) + &persist::line(&s)).unwrap();
        };
        let data = dir.join("data");
        std::fs::create_dir_all(data.join("us-north-east-2")).unwrap();
        write("Ann", plain);
        std::fs::write(data.join("guides.tsv"), format!("{}\t5000\n", lw_kernel::town::plain(plain))).unwrap();
        assert!(super::rollback_blockers(&dir, &data).is_empty(), "plain offers and guides roll back fine");
        write("Bo", rare);
        let found = super::rollback_blockers(&dir, &data);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("bo/Bo slot 0"));
        std::fs::remove_file(dir.join("bo.tsv")).unwrap();
        // The same offer only in an unfinished save batch.
        std::fs::create_dir_all(dir.join("journal")).unwrap();
        let s = Saved { name: "Cy".into(), account: "cy".into(), class: lw_kernel::class::KNIGHT, level: 3, offers: vec![(2, offer(rare))], ..Saved::default() };
        let body = crate::store::header("w1", 0) + &persist::line(&s);
        std::fs::write(dir.join("journal").join("w1.batch"), format!("@@account\tcy\t{}\n{body}@@end\n", body.len())).unwrap();
        let found = super::rollback_blockers(&dir, &data);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].starts_with("journal cy/Cy slot 2"), "{found:?}");
        std::fs::remove_dir_all(dir.join("journal")).unwrap();
        // A guide kept for a rarity-keyed code, in a world's folder.
        std::fs::write(data.join("us-north-east-2").join("guides.tsv"), format!("{rare}\t9000\n")).unwrap();
        let found = super::rollback_blockers(&dir, &data);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("guide for code"), "{found:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
