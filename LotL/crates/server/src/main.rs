//! Barebones world server: one world, one process.
//!
//!   server [--port 7777] [--seats 210] [--seed N] [--web web] [--data data] [--content content] [--workers N] [--mature]
//!
//! Threads: the kernel thread (this one) owns the world and ticks at 30 Hz; network workers
//! own the sockets and build each client's snapshot from the shared tick frame; one acceptor.
//! It serves the browser test client from `--web`, the game on `/ws`, and numbers on `/status`.

mod frame;
mod game;
mod net;
mod persist;
mod petframe;

use lw_kernel::config::WorldConfig;
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::sync::{Arc, Condvar, Mutex};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let value = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned();
    let number = |name: &str, default: u64| value(name).and_then(|v| v.parse().ok()).unwrap_or(default);
    let port = number("--port", 7777);
    let seats = number("--seats", 210) as u32;
    let cores = std::thread::available_parallelism().map_or(2, |n| n.get());
    let workers = (number("--workers", (cores as u64).saturating_sub(1).clamp(1, 4)) as usize).max(1);
    let web = PathBuf::from(value("--web").unwrap_or_else(|| "web".into()));

    let listener = TcpListener::bind(("0.0.0.0", port as u16)).unwrap_or_else(|e| {
        eprintln!("cannot listen on port {port}: {e}");
        std::process::exit(1);
    });
    let shared = Arc::new(game::Shared {
        frame: Mutex::new(Arc::new(frame::TickFrame::empty())),
        fresh: Condvar::new(),
        status: Mutex::new("{}".into()),
        net: game::NetStats::default(),
    });

    let (cmd_tx, cmd_rx) = channel();
    let (mut socket_txs, mut reply_txs) = (Vec::new(), Vec::new());
    for idx in 0..workers {
        let (socket_tx, socket_rx) = channel();
        let (reply_tx, reply_rx) = channel();
        socket_txs.push(socket_tx);
        reply_txs.push(reply_tx);
        let (cmd, shared, web) = (cmd_tx.clone(), shared.clone(), web.clone());
        std::thread::Builder::new()
            .name(format!("net-{idx}"))
            .spawn(move || net::worker(idx, socket_rx, reply_rx, cmd, shared, web))
            .expect("spawn network worker");
    }
    std::thread::Builder::new().name("accept".into()).spawn(move || net::acceptor(listener, socket_txs)).expect("spawn acceptor");

    println!("livingworld server: {seats} seats, {workers} network workers");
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
    println!("  realm: {} (seed {seed})", lw_kernel::terrain::realm_name(seed));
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
    let cfg = game::Config { content, world: WorldConfig::for_seats(seed, seats), mature: args.iter().any(|a| a == "--mature"), data: PathBuf::from(value("--data").unwrap_or_else(|| "data".into())) };
    game::run(cfg, cmd_rx, reply_txs, shared);
}
