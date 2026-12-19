//! The kernel thread: the only writer of world state.
//!
//! Each tick it drains what the network workers queued (logins, logouts, inputs), steps the
//! world, lets resident brains think, applies the seat rule, builds the replication frame and
//! publishes it. It never touches a socket and never waits for one.

use crate::frame::{TickFrame, Tracker, VOLLEY_TICKS};
use crate::characters::Owners;
use crate::persist;
use lw_protocol::auth::*;
use lw_kernel::config::*;
use lw_kernel::fx::FX_SHIFT;
use lw_kernel::harness::Harness;
use lw_kernel::rng::mix;
use lw_kernel::class::CLASS_COUNT;
use lw_kernel::world::{Command, Input, Kind, Volley, V_EVENT};
use lw_protocol::*;
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

pub enum Cmd {
    /// A signed-in player asks for their characters on this world.
    Roster { account: String, display: String, worker: usize, conn: u64 },
    /// Enter the world as a character of `account` (creating it first, by `mode`).
    Join { account: String, name: String, class: u8, mode: u8, worker: usize, conn: u64 },
    Delete { account: String, name: String, class: u8, worker: usize, conn: u64 },
    /// Connection `conn` playing `ch` closed. Ignored if the character has since been taken
    /// over by a newer connection (a re-login after a drop).
    Leave { ch: u32, conn: u64 },
    /// Every input a network worker read in one pass over its sockets: one channel send
    /// for the lot instead of one each.
    Inputs(Vec<(u32, InputMsg)>),
    Action { ch: u32, kind: u8, item: u8, qty: u16 },
    /// A bank, shop or Market request.
    Trade { ch: u32, req: TradeReq },
    /// A line of chat, already cleaned and rate-limited by the network worker.
    Chat { ch: u32, text: String },
    /// An admin panel request. Nothing is trusted: the account is checked here.
    Admin { ch: u32, req: lw_protocol::admin::AdminReq },
    /// A bug report, already limited to one a minute per connection.
    Report { ch: u32, report: lw_protocol::admin::Report },
    /// A dev client request from a signed-in account (no character). Nothing is trusted: the
    /// account is checked against the admin list here.
    Dev { account: String, req: lw_protocol::dev::DevReq, worker: usize, conn: u64 },
}

pub enum Reply {
    Joined { conn: u64, ch: u32, welcome: Vec<u8> },
    Refused { conn: u64, reason: u8 },
    /// `S_ACCOUNT`: signed in (with the account's key), or an answer about characters.
    Account { conn: u64, account: Option<String>, payload: Vec<u8> },
    /// Send `notice`, then close the connection (an admin's kick or ban, or a re-login
    /// elsewhere). `reason` (`REFUSED_KICKED`, `REFUSED_REPLACED`) tells the client not to
    /// reconnect by itself.
    Kick { conn: u64, notice: Vec<u8>, reason: u8 },
    /// `S_DEV` for a dev client.
    Dev { conn: u64, payload: Vec<u8> },
}

#[derive(Default)]
pub struct NetStats {
    pub conns: AtomicI64,
    pub bytes_out: AtomicU64,
    pub bytes_in: AtomicU64,
    pub snaps: AtomicU64,
    pub skipped: AtomicU64,
    pub kicked: AtomicU64,
    /// Connections closed because their client went silent (a dropped network).
    pub silent: AtomicU64,
    pub trimmed: AtomicU64,
    /// Connections closed at accept: past the per-address or total cap (SEC-04).
    pub refused: AtomicU64,
    /// Connections closed past a deadline: no request, no sign-in, idle with no character,
    /// or not reading before a close (SEC-04).
    pub expired: AtomicU64,
}

pub struct Shared {
    pub frame: Mutex<Arc<TickFrame>>,
    pub fresh: Condvar,
    pub status: Mutex<String>,
    pub net: NetStats,
    pub chat: Mutex<ChatLog>,
}

/// The world's recent chat, numbered, ready to send. Network workers send each connection
/// the lines it has not had yet, so none are lost between ticks.
#[derive(Default)]
pub struct ChatLog {
    /// The number of the newest line (0: none yet).
    pub seq: u64,
    /// Each line, and the one character it is for (whispers, friends lists), if not everyone.
    pub lines: std::collections::VecDeque<(u64, Option<u32>, Arc<Vec<u8>>)>,
}

impl ChatLog {
    /// Lines kept for players who join later or whose worker fell behind.
    pub const KEEP: usize = 64;

    pub fn push(&mut self, msg: Vec<u8>) {
        self.push_to(None, msg);
    }

    pub fn push_to(&mut self, to: Option<u32>, msg: Vec<u8>) {
        self.seq += 1;
        self.lines.push_back((self.seq, to, Arc::new(msg)));
        while self.lines.len() > Self::KEEP {
            self.lines.pop_front();
        }
    }
}

pub struct Config {
    pub world: WorldConfig,
    pub content: Arc<lw_kernel::content::Content>,
    pub mature: bool,
    /// `--free-gold`: the Shop's gold packs are granted for nothing (there is no payment
    /// backend yet). Off by default, so a public server's economy cannot be flooded by a
    /// client that just asks for gold.
    pub free_gold: bool,
    /// `--loot-candidate`: kills roll by the experimental candidate loot configuration
    /// (`loot::CANDIDATE`, Austin's Protocol 107 completion review §2-3) instead of the live
    /// one. Off by default: for balancing tests on a test server only, never a public world.
    pub loot_candidate: bool,
    /// `--egg-formula-c`, `--egg-incubator-top`, `--egg-hatch-up`: the experimental egg
    /// configuration (`pet::EggConfig`, Register 3 S46). `pet::EGG_LIVE` by default; for
    /// balancing tests on a test server only, never a public world.
    pub eggs: lw_kernel::pet::EggConfig,
    /// `--guide-unbounded`: the Market's guide prices drift without their band of a quarter to
    /// four times the initial guide (`Exchange::guide_unbounded`, S48 candidate). Off by default.
    pub guide_unbounded: bool,
    /// `--rarity-candidate`, `--gather-candidate`, `--upgrade-candidate`: the S59 candidates
    /// (`progression::EconConfig`). Live by default; for balancing tests on a test server only.
    pub econ: lw_kernel::progression::EconConfig,
    pub data: std::path::PathBuf,
    /// The world list players are shown, and which entry this server is.
    pub worlds: Vec<WorldEntry>,
    pub here: u8,
    /// The accounts folder every world on this machine shares (friends, who is on where).
    pub accounts_dir: std::path::PathBuf,
    /// The world started by hand (not `--child`): it also takes over accounts held by a world
    /// that is no longer in the list.
    pub primary: bool,
}

/// How long a world waits for another to hand over an account before telling the player
/// it is still in play there.
const HANDOVER_WAIT: Duration = Duration::from_secs(6);

/// A play or delete request waiting for another world to hand the account over.
struct Waiting {
    until: Instant,
    account: String,
    cmd: Cmd,
}

/// A player's inputs waiting their turn. The server applies one a tick, in order, so every
/// input moves the character exactly once and the client can replay them and agree.
#[derive(Default)]
struct Pilot {
    queue: VecDeque<InputMsg>,
    /// What the character is doing when no input has arrived for a tick: aiming and firing
    /// carry on, walking does not (the late input will walk when it lands).
    held: Input,
    /// Smallest queue depth seen this second. Two or more means lag has piled inputs up.
    low: usize,
    /// Steps the clock owes this player, in ticks: it grows with real time (a hair faster,
    /// for clock drift) and every applied input spends one. A catch-up step needs a whole one
    /// left over, so lag can be shed but a client that sends inputs faster than real time
    /// (a speed hack) never walks faster than everyone else. Two numbers, no extra work.
    credit: f32,
}

/// How much faster than the server's clock a client may run before its extra inputs are
/// dropped instead of walked: 1%, far above any real clock's drift.
const CLOCK_SLACK: f32 = 1.01;

/// More waiting inputs than this and the oldest are dropped: the player has lagged badly,
/// and replaying a quarter-second of stale movement would be worse than a correction.
const QUEUE_MAX: usize = 6;

/// Logins are refused once the tick uses this share of its budget, so players already
/// online never feel the newcomers.
const LOGIN_LOAD_PCT: f64 = 90.0;

/// The load the login gate reads: the p99 of the world's own work (sim, brains, frame) over the
/// last 10 s, as a share of the budget. The input phase is left out: that is where joins are
/// handled, so a burst of logins (everyone reconnecting after a release) used to push the p99
/// over the line by itself and turn away the tail of the burst while the world was idle.
fn login_load_pct(window: &[[f64; 4]], budget_ms: f64) -> f64 {
    let mut steady: Vec<f64> = window.iter().map(|w| w[1] + w[2] + w[3]).collect();
    steady.sort_by(|a, b| a.total_cmp(b));
    percentile(&steady, 0.99) / budget_ms * 100.0
}

/// A tick that takes longer than this, or starts this long after the last one, is logged.
const SLOW_TICK_MS: f64 = 50.0;
const SLOW_GAP_MS: f64 = 100.0;
/// How often a `tickstats.log` line is written (STAB-015).
const TICKSTATS_SECS: u32 = 300;
/// At most this many slow-tick lines a run, so a server that is just overloaded does not fill the disk.
const SLOW_LOG_MAX: u32 = 500;
/// `currency.tsv`'s "active" human gold: held by characters online within this long (7 days).
const CURRENCY_ACTIVE_SECS: u64 = 7 * 86_400;

/// The `tickstats::KINDS` index of a command.
fn cmd_kind(cmd: &Cmd) -> usize {
    match cmd {
        Cmd::Roster { .. } => 0,
        Cmd::Join { .. } => 1,
        Cmd::Delete { .. } => 2,
        Cmd::Leave { .. } => 3,
        Cmd::Inputs(_) => 4,
        Cmd::Action { .. } => 5,
        Cmd::Trade { .. } => 6,
        Cmd::Chat { .. } => 7,
        Cmd::Admin { req, .. } if (lw_protocol::admin::AD_LAYOUT_EDIT..=lw_protocol::admin::AD_LAYOUT_REVERT).contains(&req.op) => 9,
        Cmd::Admin { .. } => 8,
        Cmd::Report { .. } => 10,
        Cmd::Dev { .. } => 11,
    }
}

/// Dungeon instances open plus realms up: their rise over a kernel step is what the step opened.
fn open_instances(w: &lw_kernel::world::World) -> usize {
    w.instances.iter().filter(|i| i.open).count() + w.realm_up.iter().filter(|&&u| u).count()
}

fn percentile(sorted: &[f64], p: f64) -> f64 {
    if sorted.is_empty() {
        0.0
    } else {
        sorted[((sorted.len() - 1) as f64 * p).round() as usize]
    }
}

pub fn run(cfg: Config, rx: Receiver<Cmd>, replies: Vec<Sender<Reply>>, shared: Arc<Shared>) {
    let mut h = Harness::new(cfg.world, cfg.content.clone(), 0);
    if cfg.loot_candidate {
        h.world.loot = &lw_kernel::loot::CANDIDATE;
        println!("  loot: {} (--loot-candidate: experimental, not for a public world)", h.world.loot.name);
    }
    h.world.egg_cfg = cfg.eggs;
    if !cfg.eggs.is_live() {
        println!("  eggs: {} (--egg-*: experimental, not for a public world)", cfg.eggs.describe());
    }
    h.world.econ_cfg = cfg.econ;
    if !cfg.econ.is_live() {
        println!("  economy: {} (S59 candidates: experimental, not for a public world)", cfg.econ.describe());
    }
    if cfg.guide_unbounded {
        h.world.exchange.guide_unbounded = true;
        println!("  market: guide prices unbounded (--guide-unbounded: experimental)");
    }
    // Live tuning and projectile/enemy edits from the dev client (`dev.rs`), kept on disk.
    let mut live = crate::dev::LiveStore::open(&cfg.accounts_dir, cfg.content.clone()).fed();
    live.install(&mut h.world);
    // Live dungeon layouts saved by admins in game (EDIT-004), kept beside tuning.cfg.
    let mut layout_store = crate::layouts::Store::open(&cfg.accounts_dir);
    let (layouts, skipped) = layout_store.load(&cfg.content);
    if !layouts.is_empty() || !skipped.is_empty() {
        println!("  live dungeon layouts: {} ({})", layouts.len(), layouts.iter().map(|o| o.dungeon.as_str()).collect::<Vec<_>>().join(", "));
        for s in &skipped {
            println!("    skipped layout {s}");
        }
    }
    h.world.layouts = layouts;
    // Live realm places (prefabs) saved by admins in game (EDIT-009).
    let (places, skipped) = layout_store.load_places(&cfg.content);
    if !places.is_empty() || !skipped.is_empty() {
        println!("  live realm places: {} ({})", places.len(), places.iter().map(|(_, d)| d.id.as_str()).collect::<Vec<_>>().join(", "));
        for s in &skipped {
            println!("    skipped place {s}");
        }
    }
    for (i, d) in places {
        if let Err(why) = h.world.set_place(i, d) {
            println!("    skipped place {i}: {why}");
        }
    }
    // Which version of the realm places each player was last sent (`S_PLACE`).
    let mut place_sent: HashMap<u32, u32> = HashMap::new();
    let mut places_touched: Vec<usize> = Vec::new();
    // Which layout each player was last sent (`S_LAYOUT`): instance slot, version, seed.
    let mut layout_sent: HashMap<u32, (usize, u32, u32)> = HashMap::new();
    if live.live.tune.changed() + live.live.edits.len() > 0 {
        println!("  live tuning: {} settings and {} edits from {}", live.live.tune.changed(), live.live.edits.len(), cfg.accounts_dir.join(crate::dev::FILE).display());
    }
    let started = Instant::now();
    // A realm that closes is rebuilt from a new seed on a thread of its own, not in the tick.
    h.world.regen_async = true;
    // A testing aid: drop everyone who enters the realm at one spot, to look at it.
    // Another: `LOTL_CLOSE_REALM=N` closes the realm N seconds after the server starts.
    let close_at = std::env::var("LOTL_CLOSE_REALM").ok().and_then(|v| v.trim().parse::<u32>().ok()).map(|s| s * TICK_HZ);
    h.world.landing_at = std::env::var("LOTL_LANDING").ok().and_then(|v| {
        let (x, y) = v.split_once(',')?;
        Some((x.trim().parse().ok()?, y.trim().parse().ok()?))
    });
    // Another: `LOTL_EVENT_IN=N` brings the first world event N seconds after the start.
    if let Some(n) = std::env::var("LOTL_EVENT_IN").ok().and_then(|v| v.trim().parse::<u32>().ok()) {
        h.world.event.next_at = h.world.tick + n.max(1) * TICK_HZ;
    }
    // Where the Overgrown dungeons stand this time (in tiles), for whoever runs the world.
    for site in h.world.sites.iter().filter(|s| s.fixed) {
        let (x, y) = (site.pos.x / lw_kernel::fx::ONE, site.pos.y / lw_kernel::fx::ONE);
        println!("  overgrown: {} (tier {}) at {x},{y}, ring {}", h.world.content.dungeon(site.dungeon).name, h.world.content.dungeon(site.dungeon).tier, h.world.terrain.ring(site.pos));
    }
    if cfg.mature {
        h.mature();
    }
    let mut accounts: HashMap<String, u32> = HashMap::new();
    let mut acks: Vec<(u16, u8)> = vec![(0, 0); h.world.chars.len()];
    let mut pilots: HashMap<u32, Pilot> = HashMap::new();

    // Fields of a saved character that this version does not know, kept to be written back.
    let mut extras: HashMap<u32, String> = HashMap::new();
    let mut last_names: Vec<u8> = Vec::new();
    let mut last_titles: Vec<u8> = Vec::new();
    let mut social = crate::social::Social::new(cfg.accounts_dir.clone(), &cfg.worlds.get(cfg.here as usize).map_or_else(|| "World".to_string(), |w| w.name.clone()));
    let mut social_due = false;
    let mut clans = crate::clans::Clans::new(cfg.accounts_dir.clone(), &cfg.worlds.get(cfg.here as usize).map_or_else(|| "World".to_string(), |w| w.name.clone()));
    // When each character may next teleport to a friend.
    // The last minimap list of friends and clan members sent to each player (S_MATES).
    let mut last_mates: HashMap<u32, Vec<u8>> = HashMap::new();
    let mut owners = Owners { worlds: cfg.worlds.clone(), here: cfg.here, graveyard: cfg.data.join("deleted.tsv"), ..Owners::default() };
    owners.load_daily(cfg.data.join("daily.tsv"));
    // Set when characters are made or deleted, so the change is on disk at once.
    let mut save_now = false;
    // The admin panel and bug reports: who may use the panel, who is banned, each player's
    // connection (to kick it), the report limits and the logs.
    // Read here once; then the claims thread reads them and their writes go to `admin_disk`
    // (SEC-08), as do `daily.tsv`, `deleted.tsv` and `tuning.cfg`.
    let mut admins = crate::admin::NameList::admins(&cfg.accounts_dir).fed();
    let mut bans = crate::admin::BanList::open(&cfg.accounts_dir).fed();
    let mut mutes = crate::admin::MuteList::open(&cfg.accounts_dir).fed();
    let admin_disk = crate::sidedisk::SideDisk::start("admin");
    let mut links: HashMap<u32, (usize, u64)> = HashMap::new();
    let logs = crate::reports::Logs::start(cfg.data.clone());
    // Refused admin and dev requests, logged once a minute per account (OPS-03).
    let mut denials = crate::reports::Denials::default();
    let mut desk = crate::reports::Desk::new(crate::reports::tail(&cfg.data, "reports", lw_protocol::admin::PANEL_REPORTS).into_iter().map(|l| l.replace('\t', "  ")).collect());
    let world_name = cfg.worlds.get(cfg.here as usize).map_or_else(|| "World".to_string(), |w| w.name.clone());
    // Characters are the account's on every world (see `store.rs`): this world loads the
    // accounts it holds, and is handed others when their players come to play here.
    let me = crate::worlds::slug(&world_name);
    let store = crate::store::Store::new(&cfg.accounts_dir, &me);
    // This world's lease on the accounts it holds (SEC-03, `lease.rs`): renewed from now on,
    // before anything is loaded, so no other world takes an account over while this one starts.
    let lease = crate::lease::Lease::start(&cfg.accounts_dir.join("presence"), &me);
    let mut fence = crate::lease::Fence::new(&lease);
    let mut fenced_at: Option<Instant> = None;
    let known: Vec<String> = cfg.worlds.iter().map(|w| crate::worlds::slug(&w.name)).collect();
    // Characters that went to another world: their empty places here, to fill if they return.
    let mut parked: HashMap<String, u32> = HashMap::new();
    let mut waiting: Vec<Waiting> = Vec::new();
    // Accounts refused for a name clash while a player waits on them (SEC-02).
    let mut clashed: HashSet<String> = HashSet::new();
    // Accounts whose last character was deleted since the last save: written once, empty.
    let mut emptied: Vec<String> = Vec::new();
    let mut ready: VecDeque<Cmd> = VecDeque::new();
    // A batch of saves a crash cut short is finished first; then every save is read for
    // instance ids that more than one of them claims (`copies::Instances::suspect`).
    let recovered = store.recover();
    if recovered > 0 {
        println!("  finished an interrupted save: {recovered} account files put right");
    }
    let saved_ids = store.instance_ids();
    let dupes = crate::store::duplicates_in(&saved_ids);
    if !dupes.is_empty() {
        println!("  {} item ids are claimed by more than one save: those copies go to quarantine (items.log)", dupes.len());
    }
    h.world.inst.suspect = dupes.iter().map(|d| d.0).collect();
    let dupes_text: String = dupes.iter().map(|(id, places)| format!("{}\t0\t{id:x}\t?\tDUPLICATE in saves\t{}\tload\t-\n", unix_now(), places.join(" "))).collect();
    for (account, a) in store.held(|holder| holder == me || (cfg.primary && !known.iter().any(|k| k == holder))) {
        let orphan = a.holder != me;
        // A world gone from the list may have crashed mid-save: finish its batch first.
        let a = if orphan { store.take_over_read(&account).unwrap_or(a) } else { a };
        if !import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, &account, a) {
            // A name clash (SEC-02): not held here, its file left exactly as it is.
            continue;
        }
        if orphan {
            // Its world is gone from the list: this one has it now.
            store.write(&account, &account_text(&h, &accounts, &owners, &extras, &account, &me));
        }
    }
    if !accounts.is_empty() {
        println!("  loaded {} characters from {}", accounts.len(), cfg.accounts_dir.join("characters").display());
    }
    let (refused_tx, refused_rx) = std::sync::mpsc::channel();
    let char_saver = store.saver_fenced(Some(lease.clone()), Some(refused_tx));
    // Claims news read while the world was fenced, handled at its next tick.
    let mut deferred: Vec<crate::claims::News> = Vec::new();
    // Claims, hand-over requests and the release's files, on a thread of their own
    // (`claims.rs`): the tick never waits on the disk for them.
    let mut claims = crate::claims::Claims::start(store.clone());
    // Accounts on their way to another world, waiting for the saver to say the file is
    // written (`Transit`); accounts whose claim answered this tick (let in even with no
    // character loaded yet); what a claim read of an account held elsewhere, to show if the
    // wait runs out; rosters being read, by tag.
    let mut transit: HashMap<String, Transit> = HashMap::new();
    let mut granted: std::collections::HashSet<String> = Default::default();
    let mut seen_saved: HashMap<String, Vec<persist::Saved>> = HashMap::new();
    let mut rosters: HashMap<u64, (usize, u64)> = HashMap::new();
    let mut roster_tag = 0u64;
    let mut files_read: Option<(Option<String>, Option<String>)> = None;
    let mut tuning_text: Option<String> = None;
    // Maintenance mode (OPS-11), as last read: the sign-in thread enforces it; this world logs
    // each change of it to admin.log.
    let mut maintenance: Option<bool> = None;
    let tuning_file = cfg.accounts_dir.join(crate::dev::FILE);
    // The Market's guide prices, one file per world, saved with the characters.
    let guides_path = cfg.data.join("guides.tsv");
    if let Ok(text) = std::fs::read_to_string(&guides_path) {
        h.world.restore_guides(&text);
    }
    // ECON-BASE baseline table (on since 2026-12-18): the first start under a new table starts
    // the saved guides it prices again from it; later starts keep where players moved them.
    if let Some(hash) = lw_kernel::pricing::baseline_hash() {
        let stamp_path = cfg.data.join("baseline-prices.applied");
        let stamp = format!("{hash:016x}");
        if std::fs::read_to_string(&stamp_path).ok().as_deref().map(str::trim) != Some(stamp.as_str()) {
            let n = h.world.reset_guides_to_baseline();
            println!("  baseline prices: {n} saved guides start again from the table {stamp}");
            if let Err(e) = std::fs::create_dir_all(&cfg.data).and_then(|_| std::fs::write(&stamp_path, &stamp)) {
                eprintln!("  baseline prices: cannot write {stamp_path:?}: {e}");
            }
        }
    }
    let guides_saver = persist::saver(guides_path);
    // What the realms' ore veins and fishing spots have given (GATH-011), saved with the
    // characters so a half-mined vein stays half-mined over a restart.
    let nodes_path = cfg.data.join("nodes.tsv");
    if let Ok(text) = std::fs::read_to_string(&nodes_path) {
        h.world.restore_nodes(&text);
    }
    let nodes_saver = persist::saver(nodes_path);
    let mut nodes_saved = h.world.nodes_rev;
    // Item instance ids: serials from the clock and this world's number, so they stay unique
    // across restarts and worlds; what happens to players' copies goes to `items.log`.
    h.world.inst.start_at(unix_now(), cfg.here);
    h.world.inst.past_saved(saved_ids.iter().map(|x| x.0));
    drop(saved_ids);
    // Every log here is capped and rotated (Austin's standing rule; sizes hold several days of
    // history at a busy world's rates, docs/operations.md "Log files"): `persist::rotating`.
    const MB: u64 = 1024 * 1024;
    let items_log = persist::rotating(cfg.data.join("items.log"), "", 8 * MB, 2);
    // Player-to-player trades, both sides with instance ids (OPS-08). Server-side only.
    let barter_log = persist::rotating(cfg.data.join("trades.tsv"), crate::market_log::BARTER_HEADER, 4 * MB, 2);
    // The economy by character mode (`lw_kernel::world::econ`): the running counters, every ten
    // minutes, one line per mode with the time. Rates per hour are differences between lines.
    // The egg and pet columns (`pet_econ.rs`, S46) come after `econ.rs`'s. A file with other
    // columns is rotated aside at start, so no file mixes two layouts.
    let econ_header = format!("unix_time\tworld_secs\t{}\t{}", lw_kernel::world::econ::COLUMNS.join("\t"), lw_kernel::world::pet_econ::PetEcon::header());
    let econ_log = persist::rotating(cfg.data.join("economy.tsv"), &econ_header, 4 * MB, 2);
    // SB-06: dungeon coin rolls by danger and mode (running totals every 10 minutes).
    let coin_log = persist::rotating(cfg.data.join("coins-by-danger.tsv"), &format!("unix_time\tworld_secs\t{}", lw_kernel::world::econ::COIN_DANGER_COLUMNS.join("\t")), 4 * MB, 2);
    // The residents' economy (`lw_kernel::world::watch`, S48): one line every ten minutes, apart
    // from the players' modes; and the abuse signals, each as it is raised. Logging only.
    let res_log = persist::rotating(cfg.data.join("economy-residents.tsv"), &format!("unix_time\tworld_secs\t{}", lw_kernel::world::watch::RESIDENT_COLUMNS.join("\t")), 2 * MB, 2);
    // Currency accounting (ECON-011, P121 §36): every mint and burn by why, from the world's
    // start, then where the gold is now (human carried/bank/escrow/active, residents', testers',
    // on the ground), the supply, and what does not reconcile (0 unless a bug).
    let currency_log = persist::rotating(cfg.data.join("currency.tsv"), &format!("unix_time\tworld_secs\t{}\t{}", lw_kernel::world::econ::FLOWS.join("\t"), lw_kernel::world::econ::HOLDINGS.join("\t")), 4 * MB, 2);
    let abuse_log = persist::rotating(cfg.data.join("abuse.tsv"), &format!("unix_time\tworld_secs\t{}", lw_kernel::world::watch::FLAG_COLUMNS.join("\t")), 4 * MB, 2);
    // The Market's history (`market_log`): every trade, each hour's prices, the 5-minute, hourly
    // and daily statistics (MKT-005/006), and the starts (build and economy flags) to read them
    // against.
    let trades_log = persist::rotating(cfg.data.join("market-trades.tsv"), crate::market_log::TRADES_HEADER, 16 * MB, 2);
    let prices_log = persist::rotating(cfg.data.join("market-prices.tsv"), crate::market_log::PRICES_HEADER, 8 * MB, 2);
    let mut prices = crate::market_log::Prices::default();
    let trade_ctx = crate::market_log::LogCtx { run: unix_now() as u64, world: world_name.clone(), build: lw_protocol::auth::BUILD.to_string(), econ: h.world.econ_cfg.describe() };
    let stats_log = persist::rotating(cfg.data.join("market-stats.tsv"), crate::market_log::STATS_HEADER, 32 * MB, 2);
    let events_log = persist::rotating(cfg.data.join("market-events.tsv"), crate::market_log::EVENTS_HEADER, MB, 1);
    let _ = events_log.send(crate::market_log::start_line(unix_now() as i64, &trade_ctx));
    let mut stats = crate::market_log::Stats::default();
    if !dupes_text.is_empty() {
        let _ = items_log.send(dupes_text);
    }
    let mut recent: [Vec<Volley>; VOLLEY_TICKS] = Default::default();
    let mut tracker = Tracker::default();

    let tick_len = Duration::from_nanos(1_000_000_000 / TICK_HZ as u64);
    let budget_ms = tick_len.as_secs_f64() * 1000.0;
    let mut next = Instant::now() + tick_len;
    // Rolling ten seconds of tick timings, in milliseconds.
    let mut window: Vec<[f64; 4]> = Vec::with_capacity(TICK_HZ as usize * 10);
    // Every tick since the start, for load tests: a histogram in quarter milliseconds (the
    // last bucket is 100 ms and over), the count, the sum and the longest (`RunStats`).
    let mut run = RunStats::default();
    let (mut late, mut worst_p99, mut load_pct, mut gate_pct) = (0u64, 0.0f64, 0.0f64, 0.0f64);
    let (mut last_out, mut last_in, mut last_snaps) = (0u64, 0u64, 0u64);
    // Slow ticks go to the console and data/slow.log, so a freeze on someone's machine says
    // where the time went: in our own work (a phase is big) or outside it (a long gap).
    // Capped like every other server file (500 lines a run, 1 MB, one old file kept).
    let slow_log = persist::rotating(cfg.data.join("slow.log"), "", MB, 1);
    // The file outlives restarts and releases: a start line (build, time) and a time on every
    // slow tick tell old pauses from new ones when the release prints its tail.
    let _ = slow_log.send(format!("started build {} at unix {}\n", if lw_protocol::auth::BUILD.is_empty() { "local" } else { lw_protocol::auth::BUILD }, crate::dev::unix_now()));
    let mut prev_t0: Option<Instant> = None;
    let mut slow_logged = 0u32;
    // STAB-015: every tick's phases and commands, since the start (on /status) and per five
    // minutes (data/tickstats.log, aggregates only, capped like every other file).
    use crate::tickstats::{self, Span, Sys, TickActs, P as NPHASES};
    let tickstats_log = persist::rotating(cfg.data.join("tickstats.log"), tickstats::HEADER, MB, 2);
    let (mut ts_all, mut ts_span) = (Span::default(), Span::default());
    let mut ts_sys = Sys::now();
    let mut ts_started = Instant::now();
    let (mut ts_skipped, mut ts_kicked, mut ts_out) = (0u64, 0u64, 0u64);
    let mut acts = TickActs::default();
    let (mut ts_all_json, mut ts_span_json) = (String::from("{}"), String::from("{}"));
    // A restart announced by the release (see `lw_protocol::restart`): when, when players were
    // last told, and whether everyone has been saved for it.
    let restart_file = cfg.accounts_dir.join(lw_protocol::restart::RESTART_FILE);
    let (mut restart_at, mut restart_told, mut restart_saved): (Option<u64>, u64, bool) = (None, 0, false);
    // The heads-up that a build has started (`lw_protocol::restart::SOON_FILE`): its stamp
    // (players are told once, when it appears).
    let soon_file = cfg.accounts_dir.join(lw_protocol::restart::SOON_FILE);
    let mut soon_at: Option<u64> = None;

    loop {
        let t0 = Instant::now();
        let first_tick = prev_t0.is_none();
        let gap_ms = prev_t0.map_or(0.0, |p| (t0 - p).as_secs_f64() * 1000.0);
        prev_t0 = Some(t0);
        acts.begin();

        // SEC-03: act only while the lease on this world's accounts is unbroken. After a lapse
        // nothing changes (no command, no step, no save) until the files are read again;
        // accounts another world took over meanwhile are let go of, unsaved.
        let mut lost: Vec<String> = Vec::new();
        for r in refused_rx.try_iter() {
            match r {
                crate::store::Refused::Lapsed(epoch) => fence.refused(epoch),
                crate::store::Refused::Lost(a) => lost.extend(a),
            }
        }
        let lease_act = fence.begin(&lease);
        if lease_act != crate::lease::Act::Go {
            if fenced_at.is_none() {
                fenced_at = Some(t0);
                let line = format!("unix {} lease lapsed at tick {}: this world acts again once its account files are read", crate::dev::unix_now(), h.world.tick);
                println!("  {line}");
                let _ = slow_log.send(format!("{line}\n"));
            }
            if let crate::lease::Act::Verify(epoch) = lease_act {
                let mut held: Vec<String> = owners.of.values().cloned().collect();
                held.sort_unstable();
                held.dedup();
                claims.verify(held, epoch);
            }
            for n in claims.news() {
                match n {
                    crate::claims::News::Verified { epoch, lost: gone } => match fence.verified(&lease, epoch, gone) {
                        crate::lease::Verdict::LetGo(gone) => lost.extend(gone),
                        crate::lease::Verdict::Restart(gone) => panic!("SEC-03: {gone:?} were taken over by another world while this one was stopped inside a tick; starting again from the last save"),
                        crate::lease::Verdict::Again => {}
                    },
                    other => deferred.push(other),
                }
            }
        }
        if !lost.is_empty() {
            if let crate::lease::Verdict::Restart(gone) = fence.lost(lost.clone()) {
                panic!("SEC-03: {gone:?} were taken over by another world while this one was stopped inside a tick; starting again from the last save");
            }
            lost.sort_unstable();
            lost.dedup();
            for account in lost {
                for ch in let_go(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, &account) {
                    pilots.remove(&ch);
                    if let Some((w, conn)) = links.remove(&ch) {
                        let note = lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", "Your account was signed in on another world.");
                        let _ = replies[w].send(Reply::Kick { conn, notice: note, reason: REFUSED_REPLACED });
                    }
                }
                println!("  {account} is held by another world now: let go of here, unsaved (SEC-03)");
            }
        }
        if fence.lapsed() {
            std::thread::sleep(tick_len);
            next = Instant::now() + tick_len;
            continue;
        }
        if let Some(at) = fenced_at.take() {
            let line = format!("unix {} lease whole again at tick {} after {:.1} s", crate::dev::unix_now(), h.world.tick, at.elapsed().as_secs_f64());
            println!("  {line}");
            let _ = slow_log.send(format!("{line}\n"));
        }

        // 0. What the claims thread has answered: claims (the player waiting on one is let
        //    in now), hand-over requests, rosters, the release's files. And hand-overs the
        //    saver has finished.
        granted.clear();
        for news in std::mem::take(&mut deferred).into_iter().chain(claims.news()) {
            match news {
                crate::claims::News::Acquired { account, got } => {
                    use crate::claims::Got;
                    let ok = match got {
                        Got::Claimed => true,
                        // A clash refuses the account (SEC-02): the player waits and is told it
                        // is elsewhere, the file stays whole. Refused once per wait, not every
                        // tick the claim is asked again.
                        Got::Have(a) => holds(&owners, &account) || (!clashed.contains(&account) && import_or_mark(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, &mut clashed, &account, a)),
                        Got::TookOver { from, account: a } => {
                            println!("  took over {account} from {from} (not running)");
                            holds(&owners, &account) || (!clashed.contains(&account) && import_or_mark(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, &mut clashed, &account, a))
                        }
                        Got::Asked(chars) => {
                            seen_saved.insert(account.clone(), chars);
                            false
                        }
                        Got::Failed => false,
                    };
                    if ok {
                        claims.unwant(&account);
                        seen_saved.remove(&account);
                        granted.insert(account.clone());
                        let mut i = 0;
                        while i < waiting.len() {
                            if waiting[i].account == account {
                                ready.push_back(waiting.remove(i).cmd);
                            } else {
                                i += 1;
                            }
                        }
                    }
                }
                crate::claims::News::Wants(wants) => {
                    for (account, to, ours) in wants {
                        // Only an account whose file names this world can be handed from here.
                        if to == me || !ours {
                            continue;
                        }
                        // Signing in on another world while a character still plays here (often
                        // a connection that dropped): this world lets go of it, so the handover
                        // goes through at once instead of the player being told to wait.
                        for (ch, _) in owners.mine(&accounts, &account) {
                            if h.world.chars[ch as usize].online {
                                if let Some((w, conn)) = links.remove(&ch) {
                                    let note = lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", "Your account was signed in on another world.");
                                    let _ = replies[w].send(Reply::Kick { conn, notice: note, reason: REFUSED_REPLACED });
                                }
                                pilots.remove(&ch);
                                h.seats.visitor_logout(&mut h.world, &mut h.director, ch);
                                println!("  {account} signed in on {to}: logged out here");
                            }
                        }
                        // Not while a claim of it is out, nor twice at once.
                        if claims.pending(&account) || transit.contains_key(&account) || waiting.iter().any(|w| w.account == account) {
                            continue;
                        }
                        if let Some(t) = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, &me, &char_saver, Some(fence.epoch()), &account, &to) {
                            transit.insert(account, t);
                        }
                    }
                }
                crate::claims::News::Roster { account, tag, saved, fallen } => {
                    owners.set_fallen(&account, fallen);
                    let Some((worker, conn)) = rosters.remove(&tag) else { continue };
                    // Characters another world holds are shown from their save.
                    let payload = match saved {
                        Some(a) if !holds(&owners, &account) => owners.roster_saved(&account, &a.chars, ACC_OK),
                        _ => owners.roster(&h, &accounts, &account, ACC_OK),
                    };
                    let _ = replies[worker].send(Reply::Account { conn, account: Some(account), payload });
                }
                crate::claims::News::Files { restart, soon, tuning, lists } => {
                    files_read = Some((restart, soon));
                    tuning_text = tuning;
                    let mut lists = lists.into_iter();
                    admins.feed(lists.next().flatten());
                    let ban_names = lists.next().flatten();
                    bans.feed(ban_names, lists.next().flatten());
                    mutes.feed(lists.next().flatten());
                    let on = lists.next().flatten().is_some();
                    if maintenance.is_some_and(|was| was != on) || (maintenance.is_none() && on) {
                        let what = if on { "maintenance on: only admins may sign in" } else { "maintenance off: sign-ins open" };
                        println!("  {what}");
                        logs.write(crate::reports::Log::Admin, crate::reports::admin_line(&world_name, "-", "maintenance", "-", "-", crate::admin::MAINTENANCE_FILE, what));
                    }
                    maintenance = Some(on);
                }
                // A read for a lapse that is over (`lease::Fence`).
                crate::claims::News::Verified { .. } => {}
            }
        }
        if !transit.is_empty() {
            let mut finished = Vec::new();
            for (account, t) in &transit {
                match t.ack.try_recv() {
                    Ok(done) => finished.push((account.clone(), done.iter().any(|d| d == account))),
                    Err(std::sync::mpsc::TryRecvError::Empty) => {}
                    // The saver is gone: what is on disk stands (this world's file or the
                    // other world's), so nothing is put back here that could be in two places.
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        eprintln!("  the saver stopped during {account}'s hand-over; the file on disk stands");
                        finished.push((account.clone(), true));
                    }
                }
            }
            for (account, written) in finished {
                let Some(t) = transit.remove(&account) else { continue };
                if written {
                    println!("  {account} went to play on {}", t.to);
                } else {
                    // Not written (the disk refused it): the account stays here as it was.
                    eprintln!("  could not hand {account} to {}: kept here", t.to);
                    handover_undo(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, &me, &account, t);
                }
            }
        }

        // 1. Everything the network queued since the last tick, in arrival order.
        //    Requests whose account has just been handed over go first.
        while let Some(cmd) = ready.pop_front().or_else(|| rx.try_recv().ok()) {
            acts.start(cmd_kind(&cmd), Instant::now());
            // Playing or deleting needs the account's characters here: if another world has
            // them, ask it for them (on the claims thread) and wait. Other players play on.
            if let Cmd::Join { account, .. } | Cmd::Delete { account, .. } = &cmd {
                let account = account.clone();
                if !holds(&owners, &account) && crate::store::file_safe(&account) && !granted.contains(&account) {
                    if !transit.contains_key(&account) {
                        claims.ask(&account, owners.daily.get(&account).copied().unwrap_or(0), &known);
                    }
                    waiting.push(Waiting { until: Instant::now() + HANDOVER_WAIT, account, cmd });
                    continue;
                }
            }
            match cmd {
                Cmd::Roster { account, display, worker, conn } => {
                    owners.display.insert(account.clone(), display);
                    if !crate::store::file_safe(&account) {
                        let payload = owners.roster(&h, &accounts, &account, ACC_OK);
                        let _ = replies[worker].send(Reply::Account { conn, account: Some(account), payload });
                    } else {
                        // Read on the claims thread (the file of an account held elsewhere, and
                        // the Graveyard either way); answered when it comes (`News::Roster`),
                        // from this world's characters when it holds them.
                        roster_tag += 1;
                        rosters.insert(roster_tag, (worker, conn));
                        claims.roster(&account, roster_tag);
                    }
                }
                Cmd::Join { account, name, class, mode, worker, conn } => {
                    let made = accounts.len();
                    let mut resumed = false;
                    let reply = join(&mut h, &mut accounts, &mut acks, &mut owners, &account, &name, class, mode, gate_pct, conn, &mut resumed);
                    save_now |= accounts.len() != made;
                    if let Reply::Joined { ch, .. } = reply {
                        // Signed in again while still in the world (a dropped connection the
                        // server has not noticed yet, or another computer): this connection
                        // takes the character over where it stands, and the old one is closed.
                        if let Some((w, old)) = links.insert(ch, (worker, conn)).filter(|&(_, old)| resumed && old != conn) {
                            let note = lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", "This character was signed in again from somewhere else.");
                            let _ = replies[w].send(Reply::Kick { conn: old, notice: note, reason: REFUSED_REPLACED });
                            println!("  {} took over its character from a stale connection", account);
                        }
                        pilots.insert(ch, Pilot::default());
                        social.joined(ch);
                        clans.joined(ch);
                        last_names.clear();
                        last_titles.clear();
                        social_due = true;
                    }
                    let _ = replies[worker].send(reply);
                }
                Cmd::Delete { account, name, class, worker, conn } => {
                    let code = delete_character(&mut h, &mut accounts, &mut owners, &mut extras, &account, &name, class);
                    if code == ACC_DELETED {
                        save_now = true;
                        // Its last character gone: the account is held by nothing in memory
                        // now, so the next save writes its file once more, empty (and with
                        // `kit=1`), instead of leaving the deleted character in it.
                        if !holds(&owners, &account) {
                            emptied.push(account.clone());
                        }
                    }
                    let _ = replies[worker].send(Reply::Account { conn, account: None, payload: owners.roster(&h, &accounts, &account, code) });
                }
                Cmd::Leave { ch, conn } => {
                    // A connection that was taken over by a re-login leaves nothing behind.
                    if links.get(&ch).is_some_and(|&(_, c)| c == conn) {
                        pilots.remove(&ch);
                        links.remove(&ch);
                        if h.world.chars[ch as usize].online {
                            h.seats.visitor_logout(&mut h.world, &mut h.director, ch);
                        }
                    }
                }
                // The Fatekeeper's conversion is checked here, on the server's own position
                // (S47): a refusal is told to the player with its reason, a conversion goes to
                // the admin log as well as into the character's saved history.
                Cmd::Action { ch, kind: ACT_MODE, .. } if h.world.chars[ch as usize].online && h.world.chars[ch as usize].kind == Kind::Visitor => {
                    let note = match h.world.switch_mode(ch) {
                        Ok(m) => {
                            let account = owners.of.get(&ch).cloned().unwrap_or_default();
                            let c = &h.world.chars[ch as usize];
                            logs.write(crate::reports::Log::Admin, format!("{}	{}	{}	mode	{} L{}	{}", crate::reports::stamp(), world_name, account, lw_kernel::class::class(c.class).name, c.level, m.save()));
                            "You are Softcore now, for good.".to_string()
                        }
                        Err(why) => why.text().to_string(),
                    };
                    shared.chat.lock().unwrap().push_to(Some(ch), lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &note));
                }
                Cmd::Action { ch, kind, item, qty } => act(&mut h, ch, kind, item, qty as u8),
                Cmd::Trade { ch, req } if req.op == TR_BUY_GOLD && !cfg.free_gold => {
                    let note = lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", "Gold purchases are not open yet.");
                    shared.chat.lock().unwrap().push_to(Some(ch), note);
                }
                Cmd::Trade { ch, req } if req.op == TR_P_ASK => {
                    // A trade ask: the other player hears of it (a line they can click, and a
                    // card), unless they ignore the asker; the asker hears why not, if not.
                    use lw_protocol::chat::{encode_line, KIND_NOTICE, KIND_TRADE, NOBODY};
                    let target = req.code as u32;
                    let Some((me, them)) = trade_pair(&h, &accounts, &owners, ch, target) else {
                        let note = encode_line(KIND_NOTICE, 0, NOBODY, "", "They are not taking trades.");
                        shared.chat.lock().unwrap().push_to(Some(ch), note);
                        continue;
                    };
                    let mut log = shared.chat.lock().unwrap();
                    match h.world.barter_check(ch, target) {
                        Err(why) => {
                            let mut why = why.to_string();
                            why[..1].make_ascii_uppercase();
                            log.push_to(Some(ch), encode_line(KIND_NOTICE, 0, NOBODY, "", &format!("Can't trade with {}: {why}", them.name)));
                        }
                        Ok(true) => h.world.command(ch, lw_kernel::world::Command::BarterAsk { target }),
                        Ok(false) => {
                            let near = h.world.chars[ch as usize].pos.dist2(h.world.chars[target as usize].pos) <= lw_kernel::fx::sq(lw_kernel::world::barter::BARTER_REACH);
                            let answer = h.world.barter_asks.iter().any(|&(f, t, until)| f == target && t == ch && until > h.world.tick);
                            let pending = h.world.barter_asks.iter().any(|&(f, t, until)| f == ch && t == target && until > h.world.tick);
                            if pending {
                                // Asked already and still waiting: say nothing twice.
                            } else if answer && !near {
                                log.push_to(Some(ch), encode_line(KIND_NOTICE, 0, NOBODY, "", &format!("Walk up to {} (within 3 tiles) to trade.", them.name)));
                            } else {
                                h.world.command(ch, lw_kernel::world::Command::BarterAsk { target });
                                log.push_to(Some(ch), encode_line(KIND_NOTICE, 0, NOBODY, "", &format!("Sending a trade request to {}.", them.name)));
                                if !social.ignores(&them.account, &me.name) {
                                    log.push_to(Some(target), encode_line(KIND_TRADE, me.class, ch as u16, &me.name, "wants to trade with you."));
                                }
                            }
                        }
                    }
                }
                Cmd::Trade { ch, req } => trade(&mut h, ch, req),
                Cmd::Chat { ch, text } => {
                    // Said under the character's name (its account's username), or a command:
                    // a whisper, or a change to the friends list.
                    use lw_protocol::chat::{command, encode_line, Command, KIND_NOTICE, KIND_WORLD, NOBODY};
                    let online = online_players(&h, &accounts, &owners);
                    if let Some(who) = online.iter().find(|o| o.ch == ch) {
                        let cmd = command(&text);
                        // A muted account says nothing aloud, in whispers or to its clan.
                        let speaks = matches!(cmd, None | Some(Command::Whisper(..) | Command::ClanSay(_)));
                        let muted = if speaks { mutes.left(&who.account) } else { None };
                        let out = match cmd {
                            _ if muted.is_some() => vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &format!("You are muted {}.", crate::admin::mute_words(muted.unwrap_or(0)))))],
                            None => {
                                shared.chat.lock().unwrap().push(encode_line(KIND_WORLD, who.class, ch as u16, &who.name, &text));
                                Vec::new()
                            }
                            Some(Command::Whisper(name, said)) => social.whisper(who, name, said, &online),
                            Some(Command::Add(name)) => social.change(who, name, true, &online),
                            Some(Command::Remove(name)) => social.change(who, name, false, &online),
                            Some(Command::Ignore(name)) => social.ignore(who, name, true),
                            Some(Command::Unignore(name)) => social.ignore(who, name, false),
                            Some(Command::ClanSay(said)) => clans.say(who, said, &online, &social),
                            Some(Command::Clan(verb, arg)) => clans.command(who, verb, arg, &online, &social),
                            Some(Command::Teleport(name)) => {
                                // To a friend out in a realm of this world. Every teleport (this,
                                // R home, a waystone) then waits the kernel's
                                // TELEPORT_COOLDOWN (Austin, 2026-12-14: against spam teleporting).
                                let say = |t: String| vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", &t))];
                                let here = online.iter().find(|o| o.account.eq_ignore_ascii_case(name) || o.name.eq_ignore_ascii_case(name));
                                let wait = tp_wait(&h.world, ch);
                                match here {
                                    _ if !social.is_friend(&who.account, name) && !clans.same(&who.name, name) => say(format!("You can only teleport to friends and clan members. Add {name} first.")),
                                    _ if wait > 0 => say(format!("You can teleport again in {wait} s.")),
                                    Some(to) => match h.world.teleport_check(ch, to.ch) {
                                        Ok(_) => {
                                            h.world.command(ch, lw_kernel::world::Command::TeleportTo { target: to.ch });
                                            say(format!("Teleporting to {}.", to.name))
                                        }
                                        Err(why) => say(format!("Can't teleport to {}: {why}", to.name)),
                                    },
                                    None => match social.world_of(name) {
                                        Some(world) => say(format!("{name} is on {world}. Use Hop to in your friends list.")),
                                        None => say(format!("{name} is not online.")),
                                    },
                                }
                            }
                            Some(Command::Dps) => match h.world.dps_start(ch) {
                                Ok(()) => vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", "DPS meter on: hit a training dummy."))],
                                Err(why) => vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", why))],
                            },
                            // Only an admin account gets the panel; anyone else hears what any
                            // unknown command gets.
                            Some(Command::Admin) if admins.has(&who.account) => vec![(ch, admin_panel(&h, ch, &online, &mut bans, &mut mutes, &mut admins, &desk))],
                            Some(Command::Unknown | Command::Admin) => vec![(ch, encode_line(KIND_NOTICE, 0, NOBODY, "", "Commands: /w name message, /c clan message, /clan, /add name, /del name, /tp friend, /ignore name, /unignore name, /dps."))],
                        };
                        let mut log = shared.chat.lock().unwrap();
                        for (to, msg) in out {
                            log.push_to(Some(to), msg);
                        }
                    }
                }
                Cmd::Admin { ch, req } => {
                    use lw_protocol::admin::*;
                    // Authorised first, from the character alone: a refused request builds
                    // nothing (SEC-06: it listed every character held here first).
                    if admin_of(&h, &owners, &mut admins, ch).is_none() {
                        // Logged, once a minute per account at most (OPS-03).
                        let account = owners.of.get(&ch).cloned().unwrap_or_else(|| format!("ch {ch}"));
                        if denials.first_in_a_minute(&account, Instant::now()) {
                            logs.write(crate::reports::Log::Admin, crate::reports::admin_line(&world_name, &account, &format!("DENIED op {} {}", req.op, op_name(req.op)), &req.target.to_string(), &req.arg.to_string(), &req.text, "not an admin"));
                        }
                        continue;
                    }
                    let online = online_players(&h, &accounts, &owners);
                    let Some(me) = online.iter().find(|o| o.ch == ch) else { continue };
                    let note = match req.op {
                        AD_RENAME => match online.iter().find(|o| o.ch == req.target as u32) {
                            Some(t) => match rename_character(&mut accounts, &owners, t, req.text.trim()) {
                                Ok(old) => {
                                    clans.rename(&old, req.text.trim());
                                    social.rename(&old, req.text.trim());
                                    save_now = true;
                                    shared.chat.lock().unwrap().push_to(Some(t.ch), lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &format!("An admin renamed you to {}.", req.text.trim())));
                                    format!("Renamed {old} to {}.", req.text.trim())
                                }
                                Err(why) => why,
                            },
                            None => "That player is no longer online.".into(),
                        },
                        // Live tuning and portals: the dev client's own requests, for this admin.
                        AD_KNOB | AD_BOOST | AD_RESET | AD_DUNGEON => {
                            use lw_protocol::dev::*;
                            let dev = match req.op {
                                AD_KNOB => DevReq { op: DV_KNOB, a: req.target, b: req.arg as i32, text: String::new() },
                                AD_BOOST => DevReq { op: DV_BOOST, a: req.target, b: req.arg as i32, text: req.text.clone() },
                                AD_RESET => DevReq { op: DV_RESET, a: 0, b: 0, text: req.text.clone() },
                                _ => DevReq { op: DV_DUNGEON, a: req.arg as u16, b: ch as i32, text: String::new() },
                            };
                            dev_request(&mut h, &mut live, &me.account, &dev, &online, &mut bans, &mut mutes, &mut admins, &links, &replies, &shared)
                        }
                        // The live dungeon editor (EDIT-004): the instance the admin stands in.
                        AD_LAYOUT_EDIT | AD_LAYOUT_UNDO | AD_LAYOUT_SAVE | AD_LAYOUT_REVERT => crate::layouts::request(&mut h.world, &mut layout_store, ch, req.op, req.arg, &req.text),
                        _ => admin_request(&mut h, me, &req, &online, &mut bans, &mut mutes, &mut admins, &links, &replies, &shared),
                    };
                    if req.op != AD_REFRESH {
                        // The target as it was when asked (a rename or kick may have changed it).
                        let target = online.iter().find(|o| o.ch == req.target as u32).map_or_else(|| "-".to_string(), |o| format!("{} ({})", o.name, o.account));
                        let note = if note.is_empty() && req.op == AD_ANNOUNCE { "announced".to_string() } else { note.clone() };
                        logs.write(crate::reports::Log::Admin, crate::reports::admin_line(&world_name, &me.account, &format!("op {} {}", req.op, op_name(req.op)), &target, &req.arg.to_string(), &req.text, &note));
                    }
                    // Names may have changed: the panel is built from the list as it is now.
                    // Layout edits change nothing on it (and come a tile at a time while the
                    // panel is shut): their answer is the note and the map itself.
                    let layout_op = (AD_LAYOUT_EDIT..=AD_LAYOUT_REVERT).contains(&req.op);
                    let panel = (!layout_op).then(|| {
                        let online = online_players(&h, &accounts, &owners);
                        admin_panel(&h, ch, &online, &mut bans, &mut mutes, &mut admins, &desk)
                    });
                    let mut log = shared.chat.lock().unwrap();
                    if !note.is_empty() {
                        log.push_to(Some(ch), lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &note));
                    }
                    if let Some(panel) = panel {
                        log.push_to(Some(ch), panel);
                    }
                }
                Cmd::Dev { account, req, worker, conn } => {
                    if !admins.has(&account) {
                        if denials.first_in_a_minute(&account, Instant::now()) {
                            logs.write(crate::reports::Log::Admin, crate::reports::admin_line(&world_name, &account, &format!("DENIED dev {} {}", req.op, lw_protocol::dev::op_name(req.op)), &format!("a={}", req.a), &format!("b={}", req.b), &req.text, "not an admin"));
                        }
                        continue;
                    }
                    let online = online_players(&h, &accounts, &owners);
                    let note = dev_request(&mut h, &mut live, &account, &req, &online, &mut bans, &mut mutes, &mut admins, &links, &replies, &shared);
                    // Every op but the state poll, whatever its answer (OPS-05: an announcement
                    // or a knob answered with no note left no line).
                    if req.op != lw_protocol::dev::DV_STATE {
                        let what = match (req.op, req.text.chars().next()) {
                            (lw_protocol::dev::DV_ADMIN, Some(op)) => format!("dev {} admin, op {} {}", req.op, op as u32, lw_protocol::admin::op_name(op as u32 as u8)),
                            _ => format!("dev {} {}", req.op, lw_protocol::dev::op_name(req.op)),
                        };
                        logs.write(crate::reports::Log::Admin, crate::reports::admin_line(&world_name, &account, &what, &format!("a={}", req.a), &format!("b={}", req.b), &req.text, &note));
                    }
                    let state = dev_state(&h, &live, &world_name, started, load_pct, &online, &accounts, &mut mutes, note);
                    let _ = replies[worker].send(Reply::Dev { conn, payload: state.encode() });
                }
                Cmd::Report { ch, report } => {
                    let online = online_players(&h, &accounts, &owners);
                    let Some(me) = online.iter().find(|o| o.ch == ch) else { continue };
                    let note = match desk.take(&me.account, Instant::now()) {
                        Ok(()) => {
                            let c = &h.world.chars[ch as usize];
                            let (x, y) = (c.pos.x >> FX_SHIFT, c.pos.y >> FX_SHIFT);
                            let line = format!(
                                "{}\t{}\t{}\t{} L{}\t{} ({x}, {y})\t{} fps {} ms {} KB/s\t{}",
                                crate::reports::stamp(),
                                world_name,
                                me.account,
                                lw_kernel::class::class(c.class).name,
                                c.level,
                                place(&h.world, c.pos),
                                report.fps,
                                report.frame_ms,
                                report.kbps,
                                report.text
                            );
                            desk.remember(line.replace('\t', "  "));
                            logs.write(crate::reports::Log::Reports, line);
                            "Thanks! Your bug report was sent.".to_string()
                        }
                        Err(why) => why.message(),
                    };
                    shared.chat.lock().unwrap().push_to(Some(ch), lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &note));
                }
                Cmd::Inputs(batch) => {
                    for (ch, msg) in batch {
                        if let Some(p) = pilots.get_mut(&ch) {
                            p.queue.push_back(msg);
                            if p.queue.len() > QUEUE_MAX {
                                p.queue.pop_front();
                            }
                        }
                    }
                }
            }
        }

        acts.stop(Instant::now());

        // One input per player per tick. With none waiting the character stands for a tick
        // and the input walks when it arrives, so the path is the same, only later. Once a
        // second, a queue that never emptied gives up one input early to shed built-up lag.
        // Real time since the last tick, in ticks (a late tick owes everyone more than one).
        let tick = h.world.tick;
        let owed = (gap_ms as f32 * TICK_HZ as f32 / 1000.0).clamp(1.0, QUEUE_MAX as f32) * CLOCK_SLACK;
        for (&ch, p) in pilots.iter_mut() {
            p.low = p.low.min(p.queue.len());
            p.credit = (p.credit + owed).min(QUEUE_MAX as f32);
            let mut take = 1;
            if tick % TICK_HZ == ch % TICK_HZ {
                if p.low >= 2 && p.credit >= 2.0 {
                    take = 2;
                }
                p.low = usize::MAX;
            }
            let mut applied = false;
            for k in 0..take {
                let Some(msg) = p.queue.pop_front() else { break };
                let input = Input {
                    mv: (msg.flags & IN_MOVE != 0).then_some(msg.mv),
                    aim: msg.aim,
                    fire: msg.flags & IN_FIRE != 0,
                    ability: msg.flags & IN_ABILITY != 0,
                    reach: msg.reach,
                };
                // The quick-slot keys: drink whatever each slot holds.
                for (q, bit) in [IN_POTION, IN_MANA, IN_FURY, IN_WARD].into_iter().enumerate().take(lw_kernel::item::QUICK_SLOTS) {
                    if msg.flags & bit != 0 {
                        h.world.command(ch, Command::UseQuick(q as u8));
                    }
                }
                if k + 1 < take && !p.queue.is_empty() {
                    // The extra input of a catch-up tick walks here, by the tick's own rules
                    // (SEC-09); the tick walks the next.
                    h.world.extra_step(ch, input.mv);
                }
                h.world.set_input(ch, input);
                p.held = Input { mv: None, ability: false, ..input };
                acks[ch as usize].0 = msg.seq;
                applied = true;
                p.credit -= 1.0;
            }
            if !applied {
                h.world.set_input(ch, p.held);
            }
            acks[ch as usize].1 = p.queue.len() as u8;
        }

        // 2. The world, then the residents, then the seat rule.
        let t1 = Instant::now();
        if close_at == Some(h.world.tick) {
            for k in (0..lw_kernel::terrain::REALMS).filter(|&k| h.world.realm_up[k]) {
                h.world.closing_at[k] = h.world.tick + 2;
            }
        }
        // The day (UTC) for missions, the pass, the calendar and holiday events.
        h.world.set_today(utc_day());
        let open_before = open_instances(&h.world);
        h.world.step();
        acts.opened = open_instances(&h.world).saturating_sub(open_before) as u32;
        // A softcore death (or anything else that must not wait for the timed save).
        save_now |= std::mem::take(&mut h.world.save_soon);
        // World event news, for everyone.
        if !h.world.news.is_empty() {
            let mut log = shared.chat.lock().unwrap();
            for line in h.world.news.drain(..) {
                println!("  event: {line}");
                log.push(lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &format!("[Event] {line}")));
            }
        }
        // Loot bags left unopened before a restart or a world change are put down where their
        // owner appears (`bag_store`): say so, or they look like someone else's litter.
        if !h.world.bags_returned.is_empty() {
            let mut log = shared.chat.lock().unwrap();
            for (id, n) in h.world.bags_returned.drain(..) {
                let text = if n == 1 { "A loot bag you left unopened last time is at your feet.".to_string() } else { format!("{n} loot bags you left unopened last time are at your feet.") };
                log.push_to(Some(id), lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &text));
            }
        }
        // Characters that died for good: into their account's Graveyard, and a word to them.
        for f in std::mem::take(&mut h.world.fallen) {
            let Some(account) = owners.of.get(&f.id).cloned() else { continue };
            let entry = lw_protocol::auth::FallenEntry {
                class: f.class,
                level: f.level.min(255) as u8,
                prestige: lw_kernel::class::prestiges(&f.prestige),
                elixirs: lw_kernel::class::elixirs_drunk(&f.elixirs).min(u16::MAX as u32) as u16,
                kills: f.kills,
                when: unix_now(),
                place: place(&h.world, f.pos),
            };
            // On the disk thread: the tick never waits on a file (STAB-012 finding 2).
            social.bury(&cfg.accounts_dir, &account, entry.clone());
            owners.fell(&account, entry.clone());
            let class = lw_kernel::class::class(f.class).name;
            println!("  {account}'s {class} died for good (level {}, {} prestige, {} elixirs) in {}", entry.level, entry.prestige, entry.elixirs, entry.place);
            // What `World::fall_for_good` does: everything worn and carried is destroyed (NPE-02).
            let note = format!("Your {class} fell for good at level {}. Its gear was destroyed. Back to level 1.", entry.level);
            shared.chat.lock().unwrap().push_to(Some(f.id), lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &note));
            save_now = true;
        }
        let t2 = Instant::now();
        h.director.run(&mut h.world);
        h.seats.update(&mut h.world, &mut h.director);
        let t3 = Instant::now();

        // 3. One frame for everyone, published to the network workers.
        let slot = h.world.tick as usize % VOLLEY_TICKS;
        recent[slot].clear();
        // Only what a client cannot work out for itself is an event: monsters' volleys and
        // abilities. A character's ordinary attacks ride on its record's attack counter.
        recent[slot].extend(h.world.new_volleys.iter().filter(|v| v.hostile || v.flags & V_EVENT != 0));
        let mut built = tracker.build(&h.world, &acks, &recent);
        built.live = live.msg.clone();
        let frame: Arc<TickFrame> = Arc::new(built);
        *shared.frame.lock().unwrap() = frame;
        shared.fresh.notify_all();
        let t4 = Instant::now();

        let ms = |a: Instant, b: Instant| (b - a).as_secs_f64() * 1000.0;
        if window.len() == window.capacity() {
            window.remove(0);
        }
        window.push([ms(t0, t4), ms(t1, t2), ms(t2, t3), ms(t3, t4)]);
        run.add(ms(t0, t4), budget_ms);

        // 4. Once a second: the status document.
        if h.world.tick % TICK_HZ == 0 {
            let mut totals: Vec<f64> = window.iter().map(|w| w[0]).collect();
            totals.sort_by(|a, b| a.total_cmp(b));
            let n = window.len() as f64;
            let mean = |i: usize| window.iter().map(|w| w[i]).sum::<f64>() / n;
            let p99 = percentile(&totals, 0.99);
            worst_p99 = worst_p99.max(p99);
            load_pct = p99 / budget_ms * 100.0;
            gate_pct = login_load_pct(&window, budget_ms);
            let (out, inn, snaps) =
                (shared.net.bytes_out.load(Relaxed), shared.net.bytes_in.load(Relaxed), shared.net.snaps.load(Relaxed));
            let awake = h.world.chars.iter().filter(|c| c.kind == Kind::Resident && c.online).count();
            let status = format!(
                concat!(
                    "{{\"tick\":{},\"seats\":{},\"visitors\":{},\"visitorCap\":{},\"residentsAwake\":{},\"resting\":{},\"winding\":{},",
                    "\"tickMs\":{{\"mean\":{:.3},\"p50\":{:.3},\"p99\":{:.3},\"max\":{:.3},\"worstP99\":{:.3}}},",
                    "\"phaseMs\":{{\"sim\":{:.3},\"brains\":{:.3},\"frame\":{:.3}}},",
                    "\"budgetMs\":{:.2},\"loadPct\":{:.1},\"lateTicks\":{},",
                    "\"world\":{{\"monsters\":{},\"engaged\":{},\"bullets\":{},\"volleys\":{}}},",
                    "\"net\":{{\"conns\":{},\"outKBps\":{:.1},\"inKBps\":{:.1},\"snapsPerSec\":{},\"skipped\":{},\"kicked\":{},\"silent\":{},\"trimmed\":{},\"refused\":{},\"expired\":{}}}}}"
                ),
                h.world.tick,
                h.seats.cap,
                h.seats.visitors_online,
                h.seats.visitor_cap,
                awake,
                h.seats.resting(),
                h.seats.winding(),
                mean(0),
                percentile(&totals, 0.5),
                p99,
                totals.last().copied().unwrap_or(0.0),
                worst_p99,
                mean(1),
                mean(2),
                mean(3),
                budget_ms,
                load_pct,
                late,
                h.world.monsters.len(),
                h.world.stats.engaged,
                h.world.stats.bullets,
                h.world.stats.volleys,
                shared.net.conns.load(Relaxed),
                (out - last_out) as f64 / 1024.0,
                (inn - last_in) as f64 / 1024.0,
                snaps - last_snaps,
                shared.net.skipped.load(Relaxed),
                shared.net.kicked.load(Relaxed),
                shared.net.silent.load(Relaxed),
                shared.net.trimmed.load(Relaxed),
                shared.net.refused.load(Relaxed),
                shared.net.expired.load(Relaxed),
            );
            (last_out, last_in, last_snaps) = (out, inn, snaps);
            // STAB-015: whole-tick and gap percentiles since the start, and the last five
            // minutes (`ticks5m`, empty until the first five minutes are up).
            let status = format!("{},\"run\":{},\"ticks\":{},\"ticks5m\":{}}}", &status[..status.len() - 1], run.json(out, inn), ts_all_json, ts_span_json);
            *shared.status.lock().unwrap() = status;
            // Live tuning another world wrote, and boosts that ran out.
            let (news, _) = live.tick_fed(&mut h.world, tuning_text.take());
            if !news.is_empty() {
                let mut log = shared.chat.lock().unwrap();
                for line in news {
                    log.push(lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &format!("[Server] {line}")));
                }
            }
        }

        let t4b = Instant::now();

        // Friends: every few seconds, who is on where; whispers from other worlds twice a second.
        let full = h.world.tick % (TICK_HZ * 3) == 0 || std::mem::take(&mut social_due);
        let half = h.world.tick % (TICK_HZ / 2) == 0;
        acts.social_full = full;
        if full || half {
            let online = online_players(&h, &accounts, &owners);
            let mut out = if half { social.mail(&online) } else { Vec::new() };
            if half {
                out.extend(clans.mail(&online));
            }
            if full {
                out.extend(social.refresh(&online));
                out.extend(clans.refresh(&online, &social));
                // Everyone's names, by entity, when they change: players under their account
                // name, residents under one made from their seed.
                let mut names: Vec<(u16, String)> = online.iter().map(|o| (o.ch as u16, o.name.clone())).collect();
                for (i, c) in h.world.chars.iter().enumerate() {
                    if c.kind == Kind::Resident && c.online {
                        names.push((i as u16, crate::social::resident_name(c.seed)));
                    }
                }
                names.sort_unstable();
                let bytes = lw_protocol::chat::encode_names(&names);
                if bytes != last_names {
                    shared.chat.lock().unwrap().push(bytes.clone());
                    last_names = bytes;
                }
                // And the titles they wear.
                let mut titles: Vec<(u16, u8, u8)> = online.iter().map(|o| (o.ch as u16, h.world.title_of(o.ch), h.world.chars[o.ch as usize].soft as u8 | (h.world.chars[o.ch as usize].converted as u8) << 1)).collect();
                titles.sort_unstable();
                let bytes = lw_protocol::chat::encode_titles(&titles);
                if bytes != last_titles {
                    shared.chat.lock().unwrap().push(bytes.clone());
                    last_titles = bytes;
                }
            }
            // Once a second: each player's friends and clan members out in the same realm, for
            // the minimap, and their teleport cooldown.
            if h.world.tick % TICK_HZ == 0 {
                out.extend(mates_out(&h, &online, &mut social, &clans, &mut last_mates));
            }
            // Twice a second: a player in a dungeon laid with a layout other than the content
            // pack's is sent it (EDIT-004), once for each change.
            if half {
                // A player who left (and may come back with the same character) is sent it again.
                layout_sent.retain(|ch, _| online.iter().any(|o| o.ch == *ch));
                for o in &online {
                    let w = &h.world;
                    let Some(slot) = w.terrain.pocket_at(w.chars[o.ch as usize].pos) else {
                        layout_sent.remove(&o.ch);
                        continue;
                    };
                    let (Some(Some(lay)), Some(inst)) = (w.slot_layout.get(slot), w.instances.get(slot)) else { continue };
                    let key = (slot, w.slot_layout_ver[slot], inst.seed);
                    if inst.open && layout_sent.get(&o.ch) != Some(&key) {
                        layout_sent.insert(o.ch, key);
                        let lines: Vec<String> = lay.edits.iter().map(|e| e.to_line()).collect();
                        out.push((o.ch, lw_protocol::encode_layout(slot as u8, inst.seed, &lay.dungeon, &lines)));
                    }
                }
            }
            // Twice a second: every realm place an admin changed (EDIT-009), to each player
            // whose copy is older; on arrival, every place that is not the content pack's.
            if half {
                place_sent.retain(|ch, _| online.iter().any(|o| o.ch == *ch));
                let w = &h.world;
                // A place an admin ever changed in this run is sent even once it is back to the
                // pack's, so a player who had the changed one gets the pack's again.
                for (i, d) in w.places.iter().enumerate() {
                    if cfg.content.pois.get(i) != Some(d) && !places_touched.contains(&i) {
                        places_touched.push(i);
                    }
                }
                for o in &online {
                    if place_sent.get(&o.ch) == Some(&w.places_ver) {
                        continue;
                    }
                    place_sent.insert(o.ch, w.places_ver);
                    for &i in &places_touched {
                        out.push((o.ch, lw_protocol::encode_place(i as u8, &lw_kernel::layout::place_lines(&w.places[i]))));
                    }
                }
            }
            if !out.is_empty() {
                let mut log = shared.chat.lock().unwrap();
                for (to, msg) in out {
                    log.push_to(Some(to), msg);
                }
            }
        }

        let t5 = Instant::now();

        // Once a second: is a restart coming? Tell everyone every few seconds, and save
        // everyone a few seconds before it, so nothing since the last save is lost.
        if h.world.tick % TICK_HZ == 0 {
            use lw_protocol::restart::*;
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            // The files are read on the claims thread; what it read last time is used now.
            claims.read_files(restart_file.clone(), soon_file.clone(), tuning_file.clone(), {
                let [ban_names, ban_details] = bans.paths();
                vec![admins.path().to_path_buf(), ban_names, ban_details, mutes.path().to_path_buf(), cfg.accounts_dir.join(crate::admin::MAINTENANCE_FILE)]
            });
            let (restart_text, soon_text) = match files_read.take() {
                Some(f) => (f.0, Some(f.1)),
                None => (restart_at.map(|t| t.to_string()), None),
            };
            let at = restart_text.as_deref().and_then(parse_file).filter(|&t| t + 30 > unix);
            if at != restart_at {
                if at.is_none() && restart_at.is_some_and(|t| t > unix) {
                    shared.chat.lock().unwrap().push(encode(0));
                }
                if let Some(t) = at {
                    println!("  restart announced in {} s", t.saturating_sub(unix));
                }
                (restart_at, restart_told, restart_saved) = (at, 0, false);
            }
            // An update on its way: tell everyone once, across the top of the view (not in
            // chat). A stale file (over an hour old) is ignored.
            let soon = match soon_text {
                Some(t) => t.as_deref().and_then(parse_file).filter(|&t| t + 3600 > unix),
                None => soon_at,
            };
            if soon != soon_at {
                if soon.is_some() && restart_at.is_none() {
                    println!("  update heads-up announced");
                    shared.chat.lock().unwrap().push(lw_protocol::chat::encode_line(lw_protocol::chat::KIND_ANNOUNCE, 0, lw_protocol::chat::NOBODY, "", SOON_TEXT));
                }
                soon_at = soon;
            }
            if let Some(t) = restart_at.filter(|&t| t > unix) {
                let left = (t - unix).min(RESTART_MAX_SECS);
                if restart_told == 0 || unix >= restart_told + RESTART_REPEAT_SECS {
                    restart_told = unix;
                    shared.chat.lock().unwrap().push(encode(left as u16));
                }
                if left <= 3 && !restart_saved && !accounts.is_empty() {
                    restart_saved = true;
                    save_now = true;
                }
            }
        }

        // Every 20 seconds, hand the saver thread a snapshot of every account this world holds,
        // one file each. No disk here.
        if (h.world.tick % (TICK_HZ * 20) == 0 && !accounts.is_empty()) || std::mem::take(&mut save_now) {
            let mut held: Vec<String> = owners.of.values().cloned().chain(emptied.drain(..)).collect();
            held.sort_unstable();
            held.dedup();
            let batch = account_texts(&h, &accounts, &owners, &extras, held, &me);
            acts.saved = batch.len() as u32;
            // A saver that is gone can save nothing: playing on would lose every trade from
            // here (SEC-07). Its panic has ended the process already; this is the backstop.
            if char_saver.send(crate::store::SaveJob { batch, ack: None, hand: None, epoch: Some(fence.epoch()) }).is_err() {
                panic!("the saver thread is gone: no save can reach the disk");
            }
            let _ = guides_saver.send(h.world.guides_text());
        }
        if h.world.tick % (TICK_HZ * 20) == 0 && h.world.nodes_rev != nodes_saved {
            nodes_saved = h.world.nodes_rev;
            let _ = nodes_saver.send(h.world.nodes_text());
        }
        let t5a = Instant::now();
        if h.world.tick % TICK_HZ == 0 && !h.world.exchange.trades.is_empty() {
            let trades = std::mem::take(&mut h.world.exchange.trades);
            for t in &trades {
                prices.add(t);
            }
            let kind = |c: u32| match h.world.chars.get(c as usize) {
                Some(ch) if ch.kind != lw_kernel::world::Kind::Visitor => "resident",
                Some(ch) if ch.tester => "admin",
                Some(_) => "human",
                None => "-",
            };
            for t in &trades {
                // A trade with an admin-touched side is administrative; with a resident on
                // either side (residents only sell), resident volume; else human.
                let (b, sl) = (kind(t.buyer), kind(t.seller));
                let k = if b == "admin" || sl == "admin" { "admin" } else if b == "resident" || sl == "resident" { "resident" } else { "human" };
                stats.add(t, TICK_HZ, k);
            }
            let text = crate::market_log::trade_lines(&trades, unix_now(), TICK_HZ, &trade_ctx, |c| owners.of.get(&c).cloned().unwrap_or_else(|| "-".into()), kind);
            let _ = trades_log.send(text);
        }
        for (w, &(_, secs)) in crate::market_log::WINDOWS.iter().enumerate() {
            if h.world.tick > 0 && h.world.tick % (TICK_HZ * secs) == 0 {
                acts.market = true;
                let listed = h.world.exchange.listed_codes();
                let ex = &h.world.exchange;
                let text = stats.take_lines(w, unix_now() as i64, &listed, |c| (ex.quote(c), ex.depth(c)));
                if !text.is_empty() {
                    let _ = stats_log.send(text);
                }
            }
        }
        if h.world.tick % (TICK_HZ * 3600) == 0 && h.world.tick > 0 {
            let text = prices.take_lines(unix_now(), |code| h.world.guide(code));
            if !text.is_empty() {
                let _ = prices_log.send(text);
            }
        }
        if h.world.tick % (TICK_HZ * 600) == 0 && h.world.tick > 0 {
            acts.econ = true;
            let _ = econ_log.send(h.world.economy_lines(&format!("{}\t{}\t", unix_now(), h.world.tick / TICK_HZ)));
            let coins = h.world.econ.coin_danger_lines(&format!("{}\t{}\t", unix_now(), h.world.tick / TICK_HZ));
            if !coins.is_empty() {
                let _ = coin_log.send(coins);
            }
            let _ = currency_log.send(h.world.currency_line(&format!("{}\t{}\t", unix_now(), h.world.tick / TICK_HZ), CURRENCY_ACTIVE_SECS));
            let _ = res_log.send(h.world.watch_report(&format!("{}\t{}\t", unix_now(), h.world.tick / TICK_HZ)));
        }
        if h.world.tick % TICK_HZ == 0 && !h.world.watch.flags.is_empty() {
            let unix = unix_now();
            let world = &h.world;
            let name = |c: u32| owners.of.get(&c).cloned().unwrap_or_else(|| if world.chars.get(c as usize).is_some_and(|ch| ch.kind == Kind::Resident) { format!("resident:{c}") } else { format!("char:{c}") });
            let text: String = world.watch.flags.iter().map(|f| lw_kernel::world::watch::flag_line(f, unix, name)).collect();
            h.world.watch.flags.clear();
            let _ = abuse_log.send(text);
        }
        if h.world.tick % TICK_HZ == 0 && !h.world.inst.events.is_empty() {
            let events = std::mem::take(&mut h.world.inst.events);
            let text = item_log_text(&h.world, &events, &owners.of, unix_now());
            let _ = items_log.send(text);
        }
        // Player-to-player trades (OPS-08), within a second, written by the log's own thread.
        if h.world.tick % TICK_HZ == 0 && !h.world.barters_done.is_empty() {
            let done = std::mem::take(&mut h.world.barters_done);
            let text = crate::market_log::barter_lines(&done, unix_now(), TICK_HZ, &world_name, |c| owners.of.get(&c).cloned().unwrap_or_else(|| "-".into()));
            let _ = barter_log.send(text);
        }

        let t5b = Instant::now();
        // Every `HANDOVER_EVERY` ticks: hand over accounts other worlds ask for (once nobody
        // plays them here), and see whether the ones this world waits for have come. The disk
        // work is on the claims thread, one listing and one claim per account in flight, so a
        // tick never waits on it (STAB-003: this was twice a second, up to 0.5 s each side).
        if h.world.tick % crate::claims::HANDOVER_EVERY == 0 {
            claims.list_wants();
            let mut i = 0;
            while i < waiting.len() {
                let account = waiting[i].account.clone();
                if Instant::now() > waiting[i].until {
                    claims.unwant(&account);
                    let w = waiting.remove(i);
                    if !waiting.iter().any(|w| w.account == account) {
                        clashed.remove(&account);
                    }
                    let (worker, conn) = match w.cmd {
                        Cmd::Join { worker, conn, .. } | Cmd::Delete { worker, conn, .. } => (worker, conn),
                        _ => continue,
                    };
                    let chars = if waiting.iter().any(|w| w.account == account) { seen_saved.get(&account).cloned() } else { seen_saved.remove(&account) }.unwrap_or_default();
                    let _ = replies[worker].send(Reply::Account { conn, account: None, payload: owners.roster_saved(&account, &chars, ACC_ELSEWHERE) });
                } else {
                    // Ask again (the holder may have let go of it), unless a claim is out or
                    // the account is on its way out of this world.
                    if !claims.pending(&account) && !transit.contains_key(&account) {
                        claims.ask(&account, owners.daily.get(&account).copied().unwrap_or(0), &known);
                    }
                    i += 1;
                }
            }
        }
        let t6 = Instant::now();
        let total = ms(t0, t6);
        let phases: [f64; NPHASES] = [ms(t0, t1), ms(t1, t2), ms(t2, t3), ms(t3, t4), ms(t4, t4b), ms(t4b, t5), ms(t5, t5a), ms(t5a, t5b), ms(t5b, t6)];
        // The first tick has no gap (nothing came before it).
        let gap = (!first_tick).then_some(gap_ms);
        ts_all.add(total, gap, &phases, &acts);
        ts_span.add(total, gap, &phases, &acts);
        if (total > SLOW_TICK_MS || gap_ms > SLOW_GAP_MS) && slow_logged < SLOW_LOG_MAX {
            slow_logged += 1;
            // The game thread's own view of the machine at this moment: a long gap with
            // little work means the process was not running (CPU steal, another process, a
            // page fault storm); a big phase names the code path.
            let line = format!(
                "unix {} slow tick {}: {:.0} ms of work (input {:.0}, sim {:.0}, brains {:.0}, frame {:.0}, status {:.0}, social {:.0}, save {:.0}, logs {:.0}, handover {:.0}), {:.0} ms since the last tick began, {} players, {} monsters; did: {}",
                crate::dev::unix_now(), h.world.tick, total, phases[0], phases[1], phases[2], phases[3], phases[4], phases[5], phases[6], phases[7], phases[8], gap_ms, h.seats.visitors_online, h.world.monsters.len(), acts.describe()
            );
            println!("  {line}");
            let _ = slow_log.send(format!("{line}\n"));
        }
        if ts_started.elapsed().as_secs() >= TICKSTATS_SECS as u64 {
            let now_sys = Sys::now();
            let secs = ts_started.elapsed().as_secs_f64();
            let (skipped, kicked, out) = (shared.net.skipped.load(Relaxed), shared.net.kicked.load(Relaxed), shared.net.bytes_out.load(Relaxed));
            let ctx = tickstats::LineCtx {
                unix: crate::dev::unix_now(),
                build: lw_protocol::auth::BUILD,
                secs,
                players: h.seats.visitors_online as usize,
                residents: h.world.chars.iter().filter(|c| c.kind == Kind::Resident && c.online).count(),
                monsters: h.world.monsters.len(),
                conns: shared.net.conns.load(Relaxed) as u64,
                skipped: skipped - ts_skipped,
                kicked: kicked - ts_kicked,
                out_kbps: (out - ts_out) as f64 / 1024.0 / secs.max(0.001),
            };
            let _ = tickstats_log.send(tickstats::line(&ts_span, &ctx, &now_sys, &ts_sys));
            ts_span_json = ts_span.json();
            (ts_skipped, ts_kicked, ts_out) = (skipped, kicked, out);
            ts_span = Span::default();
            ts_sys = now_sys;
            ts_started = Instant::now();
        }
        if h.world.tick % TICK_HZ == TICK_HZ - 1 {
            // Ready for the status document of the next tick.
            ts_all_json = ts_all.json();
        }

        // The small files the tick changed, written by the disk thread (SEC-08).
        if h.world.tick % TICK_HZ == 0 {
            owners.daily_write();
        }
        for job in owners.writes.drain(..).chain(admins.take_writes()).chain(bans.take_writes()).chain(mutes.take_writes()).chain(live.take_writes()) {
            admin_disk.send(job);
        }

        // The lease held through the whole tick, or what it did is not saved (SEC-03).
        fence.end(&lease);

        // 5. Sleep until the next tick. An overrun slides the schedule instead of catching up,
        //    and there is always a gap, so sockets and logins get time even under overload.
        let now = Instant::now();
        if now + tick_len / 10 <= next {
            std::thread::sleep(next - now);
            next += tick_len;
        } else {
            late += 1;
            std::thread::sleep(tick_len / 10);
            next = Instant::now() + tick_len;
        }
    }
}

/// One character's save line, as it stands now.
fn save_line(h: &Harness, ch: u32, name: &str, account: &str, extras: &HashMap<u32, String>) -> String {
    let c = &h.world.chars[ch as usize];
    // Goods and gold held in open market orders still belong to the player: the
    // world starts fresh next run, so they are saved as if the orders were cancelled.
    let (mut bank, mut inv) = (c.bank, c.inv);
    for (item, book) in h.world.market.books.iter().enumerate() {
        bank += book.bids.iter().filter(|o| o.who == ch).map(|o| o.price * o.qty as i64).sum::<i64>();
        inv[item] += book.asks.iter().filter(|o| o.who == ch).map(|o| o.qty).sum::<u32>();
    }
    persist::line(&persist::Saved { name: name.to_string(), account: account.to_string(), class: c.class, level: c.level, xp: c.xp, gold: 0, bank, inv, equip: c.equip, pack: c.pack, quick: c.quick.to_vec(), mana: 0, tinct: [0; 2], vault: h.world.vaults[ch as usize].to_vec(), offers: h.world.exchange.offers[ch as usize].iter().enumerate().filter(|(_, o)| o.code != 0).map(|(i, o)| (i, *o)).collect(), extra: extras.get(&ch).cloned().unwrap_or_default() + &pets_field(&h.world, ch) + &workshop_field(&h.world, ch) + &prestige_field(&h.world, ch) + &elixirs_field(&h.world, ch) + &insurance_field(&h.world, ch) + &journey_field(&h.world, ch) + &legacy_field(&h.world, ch) + &market_field(&h.world, ch) + &ids_field(&h.world, ch) + &bags_field(&h.world, ch) })
}

/// An account's whole file in the shared store: who holds it, then its characters.
/// `account_text` for many accounts at once (the 20-second save, a hand-over's batch): the
/// characters are grouped by account in one pass. `account_text` for each in turn walked every
/// character loaded here for every account, so the save grew with the square of the accounts
/// held (SEC-11: 73 ms of tick at 1,000 accounts, 294 ms at 2,000, 986 ms at 4,000).
fn account_texts(h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners, extras: &HashMap<u32, String>, wanted: Vec<String>, holder: &str) -> Vec<(String, String)> {
    let mut by: HashMap<&str, Vec<(u32, String)>> = HashMap::new();
    for (key, &ch) in accounts {
        if let Some(a) = owners.of.get(&ch) {
            by.entry(a.as_str()).or_default().push((ch, crate::characters::name_of(key).to_string()));
        }
    }
    wanted
        .into_iter()
        .map(|account| {
            let mut text = crate::store::header_kit(holder, owners.daily.get(&account).copied().unwrap_or(0), owners.kit.contains(&account));
            if let Some(mine) = by.get_mut(account.as_str()) {
                mine.sort_unstable();
                for (ch, name) in mine.iter() {
                    text += &save_line(h, *ch, name, &account, extras);
                }
            }
            (account, text)
        })
        .collect()
}

fn account_text(h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners, extras: &HashMap<u32, String>, account: &str, holder: &str) -> String {
    let mut text = crate::store::header_kit(holder, owners.daily.get(account).copied().unwrap_or(0), owners.kit.contains(account));
    for (ch, name) in owners.mine(accounts, account) {
        text += &save_line(h, ch, &name, account, extras);
    }
    text
}

/// Whether this world has the account's characters in play now.
fn holds(owners: &Owners, account: &str) -> bool {
    owners.of.values().any(|a| a == account)
}

/// Put a saved character back into the world as it was.
fn restore_saved(h: &mut Harness, ch: u32, mut s: persist::Saved, extras: &mut HashMap<u32, String>) {
    h.world.restore_character(ch, s.level, s.xp, s.gold, s.bank, s.inv, s.equip, s.pack, s.quick_slots());
    // Wall-clock completions (STAB-010), taken whether or not their timer's field is there,
    // so a leftover never rides along as an unknown field.
    let (hatch_done, ws_done) = (persist::take_field(&mut s.extra, "hatchdone"), persist::take_field(&mut s.extra, "wsdone"));
    if let Some(saved) = persist::take_field(&mut s.extra, "pets") {
        let (book, secs_left) = lw_kernel::pet::Book::load(&saved);
        let secs_left = secs_now(hatch_done, secs_left, unix_now());
        h.world.restore_pets(ch, book, secs_left);
    }
    if let Some(saved) = persist::take_field(&mut s.extra, "workshop") {
        let (w, secs_left) = lw_kernel::workshop::Workshop::load(&saved);
        let secs_left = secs_now(ws_done, secs_left, unix_now());
        h.world.restore_workshop(ch, w, secs_left);
    }
    if let Some(saved) = persist::take_field(&mut s.extra, "elixirs") {
        h.world.restore_elixirs(ch, persist::parse_prestige(&saved));
    }
    {
        let insured = persist::take_field(&mut s.extra, "insured").map_or(Vec::new(), |v| v.split(',').filter_map(|g| u64::from_str_radix(g, 16).ok()).filter(|&g| g != 0).collect());
        let luck = persist::take_field(&mut s.extra, "luck").and_then(|v| v.parse().ok()).unwrap_or(0);
        h.world.restore_insurance(ch, insured, luck);
        if let Some((kind, left)) = persist::take_field(&mut s.extra, "food").and_then(|v| v.split_once(':').and_then(|(k, l)| Some((k.parse::<u8>().ok()?, l.parse::<u32>().ok()?)))) {
            h.world.chars[ch as usize].restore_food(kind, left);
        }
        h.world.chars[ch as usize].god = persist::take_field(&mut s.extra, "god").is_some();
        h.world.chars[ch as usize].tester = persist::take_field(&mut s.extra, "test").is_some() || h.world.chars[ch as usize].god;
        // soft=1: softcore from the start; soft=2: converted from permadeath (never back).
        let mode = persist::take_field(&mut s.extra, "soft");
        let c = &mut h.world.chars[ch as usize];
        (c.soft, c.converted) = (mode.is_some(), mode.as_deref().is_some_and(|m| m.trim() == "2"));
        // The dated conversion history (S47); saves from before have none.
        let history = persist::take_field(&mut s.extra, "modes").map_or(Vec::new(), |v| lw_kernel::world::modes::load_history(&v));
        h.world.restore_mode_history(ch, history);
        // Where its Potion of Recall leads: kept across a login, useless once that place is gone.
        let spot = persist::take_field(&mut s.extra, "recall").and_then(|v| {
            let mut p = v.split(',');
            Some((p.next()?.parse().ok()?, p.next()?.parse().ok()?, u64::from_str_radix(p.next()?, 16).ok()?))
        });
        let c = &mut h.world.chars[ch as usize];
        match spot {
            Some((x, y, tag)) => (c.recall_to, c.recall_tag) = (lw_kernel::fx::V2::new(x, y), tag),
            None => c.recall_tag = 0,
        }
    }
    if let Some(saved) = persist::take_field(&mut s.extra, "prestige") {
        h.world.restore_prestige(ch, persist::parse_prestige(&saved));
    }
    if let Some(saved) = persist::take_field(&mut s.extra, "legacy") {
        h.world.restore_legacy(ch, lw_kernel::legacy::Legacy::load(&saved));
    }
    if let Some(saved) = persist::take_field(&mut s.extra, "journey") {
        h.world.restore_journey(ch, lw_kernel::journey::Journey::load(&saved));
    }
    if let Some(saved) = persist::take_field(&mut s.extra, "market") {
        h.world.restore_market(ch, &saved, unix_now());
    }
    h.world.restore_trade(ch, &s.vault, &s.offers);
    // Instance ids, last: they sit beside the items just put back. A save from before them
    // has none, and its gear gets ids here.
    let ids = |v: Option<String>| v.map_or(Vec::new(), |v| v.split(',').map(|x| u64::from_str_radix(x, 16).unwrap_or(0)).collect::<Vec<u64>>());
    let (held, vault) = (ids(persist::take_field(&mut s.extra, "ids")), ids(persist::take_field(&mut s.extra, "vids")));
    let quar = persist::take_field(&mut s.extra, "quar").map_or(Vec::new(), |v| v.split(',').filter_map(|x| x.split_once(':').and_then(|(g, i)| Some((u64::from_str_radix(g, 16).ok()?, u64::from_str_radix(i, 16).ok()?)))).collect());
    h.world.restore_quarantine(ch, quar);
    h.world.restore_instances(ch, &held, &vault);
    // Its loot bags, after its ids, so a copy in both a bag and the pack is caught (D4).
    let bags = persist::take_field(&mut s.extra, "bags").map_or(Vec::new(), |v| lw_kernel::world::bag_store::parse_bags(&v));
    h.world.restore_bags(ch, &bags);
    extras.remove(&ch);
    if !s.extra.is_empty() {
        extras.insert(ch, s.extra);
    }
}

/// Bring an account's characters into this world from its file. All or nothing: if any of
/// its characters' `name#class` is already here (another account's, or twice in its own
/// file), none of it is loaded and `false` comes back. The account is then not held here,
/// so no save ever rewrites its file without that character (SEC-02); the file stays as
/// it is until an admin renames one of the two.
#[allow(clippy::too_many_arguments)]
fn import(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, owners: &mut Owners, extras: &mut HashMap<u32, String>, parked: &mut HashMap<String, u32>, account: &str, a: crate::store::Account) -> bool {
    let mut keys: Vec<String> = a.chars.iter().map(|s| account_key(&s.name, s.class)).collect();
    if let Some(key) = keys.iter().find(|k| accounts.contains_key(k.as_str())) {
        eprintln!("  REFUSED {account}: its character {key} is already here under another account; nothing of {account} loaded, its file untouched (rename one of them)");
        return false;
    }
    keys.sort_unstable();
    if let Some(w) = keys.windows(2).find(|w| w[0] == w[1]) {
        eprintln!("  REFUSED {account}: its file names {} twice; nothing of {account} loaded, its file untouched", w[0]);
        return false;
    }
    let day = owners.daily.entry(account.to_string()).or_insert(0);
    *day = (*day).max(a.daily);
    // Files from before `kit=` (SEC-01): an account that has a character had its kit.
    if a.kit || !a.chars.is_empty() {
        owners.kit.insert(account.to_string());
    }
    for s in a.chars {
        let key = account_key(&s.name, s.class);
        let ch = match parked.remove(&key) {
            Some(ch) => {
                accounts.insert(key, ch);
                ch
            }
            None => new_visitor(h, accounts, acks, &s.name, s.class),
        };
        owners.of.insert(ch, account.to_string());
        restore_saved(h, ch, s, extras);
    }
    true
}

/// Delete one of the account's characters (not while it plays). Its last state goes to
/// deleted.tsv, then it is gone from the roster and the saves. Its seat in the world stays
/// empty. The account's purse goes to another of its characters, if it has one. Otherwise
/// its Market offers stop and what they hold is kept with it. The reply code.
fn delete_character(h: &mut Harness, accounts: &mut HashMap<String, u32>, owners: &mut Owners, extras: &mut HashMap<u32, String>, account: &str, name: &str, class: u8) -> u8 {
    let key = account_key(name, class);
    match accounts.get(&key) {
        Some(ch) if owners.of.get(ch).map(String::as_str) != Some(account) => ACC_NO_CHAR,
        None => ACC_NO_CHAR,
        Some(&ch) if h.world.chars[ch as usize].online => ACC_ONLINE,
        Some(&ch) => {
            if let Some(&(heir, _)) = owners.mine(accounts, account).iter().find(|(o, _)| *o != ch) {
                h.world.move_purse(ch, heir);
            }
            for slot in 0..lw_kernel::town::OFFER_SLOTS {
                h.world.exchange.abort(ch, slot);
            }
            owners.bury(&save_line(h, ch, name, account, extras));
            extras.remove(&ch);
            accounts.remove(&key);
            owners.of.remove(&ch);
            ACC_DELETED
        }
    }
}

/// `import`, remembering a refused account so the claim asked again every tick does not
/// refuse (and log) it again while its player waits.
#[allow(clippy::too_many_arguments)]
fn import_or_mark(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, owners: &mut Owners, extras: &mut HashMap<u32, String>, parked: &mut HashMap<String, u32>, clashed: &mut HashSet<String>, account: &str, a: crate::store::Account) -> bool {
    let ok = import(h, accounts, acks, owners, extras, parked, account, a);
    if !ok {
        clashed.insert(account.to_string());
    }
    ok
}

/// An account on its way to another world: its file (naming that world) is with the saver,
/// and its characters are out of this world already, so nothing can change them meanwhile (a
/// Market sale, a pet). The game keeps ticking while the disk writes it.
pub(crate) struct Transit {
    pub to: String,
    pub ack: std::sync::mpsc::Receiver<Vec<String>>,
    /// The characters as written, to put back if the write fails.
    pub back: Option<crate::store::Account>,
}

/// Hand an account this world holds to world `to`: its characters' last state goes into the
/// file with `to` as holder, and they leave this world now. Not while one of them plays.
///
/// The file is written through the saver, after every save already sent and in one batch
/// with the newest state of every other account this world holds: what the leaving account
/// just traded away or took in is on disk on both sides, so a crash after the hand-over can
/// never leave it in two files or in none (economy audit, duplication). The saver checks that
/// the file is still this world's. Nothing waits for the write: `Transit::ack` answers, and
/// `handover_undo` puts the characters back if it was not written. A crash before the write
/// leaves the file as last saved, naming this world (loaded again at the next start); after
/// it, naming `to`: in one place either way.
#[allow(clippy::too_many_arguments)]
fn handover_start(h: &mut Harness, accounts: &mut HashMap<String, u32>, owners: &mut Owners, extras: &mut HashMap<u32, String>, parked: &mut HashMap<String, u32>, me: &str, saver: &Sender<crate::store::SaveJob>, epoch: Option<u64>, account: &str, to: &str) -> Option<Transit> {
    if !crate::store::file_safe(account) {
        return None;
    }
    let mine = owners.mine(accounts, account);
    if mine.iter().any(|&(ch, _)| h.world.chars[ch as usize].online) {
        return None;
    }
    let daily = owners.daily.get(account).copied().unwrap_or(0);
    let mut others: Vec<&String> = owners.of.values().filter(|o| o.as_str() != account).collect();
    others.sort_unstable();
    others.dedup();
    let mut batch = account_texts(h, accounts, owners, extras, others.into_iter().cloned().collect(), me);
    let back = if mine.is_empty() {
        // Nothing of it loaded here: the saver makes its text from the file.
        None
    } else {
        let text = account_text(h, accounts, owners, extras, account, to);
        let chars = persist::parse_text(&text);
        batch.push((account.to_string(), text));
        Some(crate::store::Account { holder: me.to_string(), daily, kit: owners.kit.contains(account), chars })
    };
    let (tx, ack) = std::sync::mpsc::channel();
    if saver.send(crate::store::SaveJob { batch, ack: Some(tx), hand: Some((account.to_string(), to.to_string(), daily)), epoch }).is_err() {
        return None;
    }
    for (ch, name) in mine {
        let key = account_key(&name, h.world.chars[ch as usize].class);
        h.world.evict(ch);
        accounts.remove(&key);
        parked.insert(key, ch);
        owners.of.remove(&ch);
        extras.remove(&ch);
    }
    Some(Transit { to: to.to_string(), ack, back })
}

/// Let go of an account another world holds now (SEC-03): its characters are logged out and
/// taken out of this world unsaved, like a hand-over without the write. Returns the
/// characters that were online (their connections are the caller's to close).
fn let_go(h: &mut Harness, accounts: &mut HashMap<String, u32>, owners: &mut Owners, extras: &mut HashMap<u32, String>, parked: &mut HashMap<String, u32>, account: &str) -> Vec<u32> {
    let mut online = Vec::new();
    for (ch, name) in owners.mine(accounts, account) {
        if h.world.chars[ch as usize].online {
            h.seats.visitor_logout(&mut h.world, &mut h.director, ch);
            online.push(ch);
        }
        let key = account_key(&name, h.world.chars[ch as usize].class);
        h.world.evict(ch);
        accounts.remove(&key);
        parked.insert(key, ch);
        owners.of.remove(&ch);
        extras.remove(&ch);
    }
    online
}

/// The saver could not write a hand-over: the characters come back as they left.
#[allow(clippy::too_many_arguments)]
fn handover_undo(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, owners: &mut Owners, extras: &mut HashMap<u32, String>, parked: &mut HashMap<String, u32>, me: &str, account: &str, t: Transit) {
    if let Some(mut a) = t.back {
        if !holds(owners, account) {
            a.holder = me.to_string();
            let _ = import(h, accounts, acks, owners, extras, parked, account, a);
        }
    }
}

/// Seconds since 1970, for timers that must keep counting while the server is down.
pub(crate) fn unix_now() -> i64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

/// A character's Market timers (time away, buy limits) as a save field, or nothing.
fn market_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let f = world.market_field(ch, unix_now());
    if f.is_empty() { f } else { format!("\tmarket={f}") }
}

/// A character's pets as a save field (`\tpets=...`), or nothing if it has never had any.
/// Today, as whole UTC days since 1970.
fn utc_day() -> u32 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| (d.as_secs() / 86_400) as u32)
}

/// The instance ids beside a character's worn and pack slots (`ids=`) and bank (`vids=`), in
/// hex, slot by slot; left out when there are none.
/// A character's own loot bags (D4): `\tbags=secs:item/id,...;...`, or nothing.
fn bags_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let bags = world.saved_bags(ch);
    if bags.is_empty() { String::new() } else { format!("\tbags={}", lw_kernel::world::bag_store::bags_text(&bags)) }
}

fn ids_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let (held, vault) = world.instances_of(ch);
    let list = |key: &str, v: &[u64]| if v.iter().all(|&i| i == 0) { String::new() } else { format!("\t{key}={}", v.iter().map(|i| format!("{i:x}")).collect::<Vec<_>>().join(",")) };
    let quar = world.quarantined(ch);
    let quar = if quar.is_empty() { String::new() } else { format!("\tquar={}", quar.iter().map(|(g, i)| format!("{g:x}:{i:x}")).collect::<Vec<_>>().join(",")) };
    list("ids", &held) + &list("vids", &vault) + &quar
}

/// Lines for `items.log`: `unix time, tick, id, design, what, where, cause, link`, one per
/// event (OPS-07 added the last two: why it happened, and the other copy's id or the Market
/// code it ties to, `-` for none; `server --item-history` follows them).
fn item_log_text(world: &lw_kernel::world::World, events: &[lw_kernel::world::copies::ItemEvent], owners: &HashMap<u32, String>, now: i64) -> String {
    use lw_kernel::world::copies::{instance_def, Place, What};
    let place = |p: Place| match p {
        Place::Held(c) => format!("held:{}#{c}", owners.get(&c).map_or("-", |a| a.as_str())),
        Place::Vault(c) => format!("bank:{}#{c}", owners.get(&c).map_or("-", |a| a.as_str())),
        Place::Bag(c) => format!("bag:{}", owners.get(&c).map_or("-", |a| a.as_str())),
    };
    let mut out = String::new();
    for e in events {
        let design = world.content.items.get(instance_def(e.id)).map_or("?", |d| d.key.as_str());
        let what = match e.what {
            What::Made => "made".to_string(),
            What::Moved { from } => format!("moved from {}", place(from)),
            What::Gone => "gone".to_string(),
            What::Quarantined => "DUPLICATE quarantined".to_string(),
            What::Released { new_id } => format!("released from quarantine as {new_id:x}"),
            What::Reworked => "reworked".to_string(),
        };
        let link = if e.link == 0 { "-".to_string() } else { format!("{:x}", e.link) };
        out += &format!("{now}\t{}\t{:x}\t{design}\t{what}\t{}\t{}\t{link}\n", e.tick, e.id, place(e.at), e.cause.name());
    }
    out
}

fn legacy_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let l = world.legacy(ch);
    if l.is_plain() { String::new() } else { format!("\tlegacy={}", l.save()) }
}

fn journey_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let j = world.journey(ch);
    if j.is_plain() { String::new() } else { format!("\tjourney={}", j.save()) }
}

fn prestige_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let p = world.chars[ch as usize].prestige;
    if p == [0; lw_kernel::class::STAT_COUNT] { String::new() } else { format!("\tprestige={}", p.map(|n| n.to_string()).join(",")) }
}

/// A character's crafting stations as a save field, or nothing while all are at tier 1.
/// Elixirs drunk per stat as a save field (the prestige field's format), or nothing.
fn elixirs_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let e = world.chars[ch as usize].elixirs;
    if e == [0; lw_kernel::class::STAT_COUNT] { String::new() } else { format!("\telixirs={}", e.map(|n| n.to_string()).join(",")) }
}

/// Insured items (hex gear codes) and the Elixir of Fortune's seconds left, as save fields,
/// or nothing.
fn insurance_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let mut out = String::new();
    if let Some(list) = world.insured.get(ch as usize).filter(|l| !l.is_empty()) {
        out += &format!("\tinsured={}", list.iter().map(|g| format!("{g:x}")).collect::<Vec<_>>().join(","));
    }
    let luck = world.chars[ch as usize].luck;
    if luck > 0 {
        out += &format!("\tluck={}", luck.div_ceil(lw_kernel::class::TICK_HZ));
    }
    let c = &world.chars[ch as usize];
    if c.food > 0 && c.food_ticks > 0 {
        out += &format!("\tfood={}:{}", c.food, c.food_ticks.div_ceil(lw_kernel::class::TICK_HZ));
    }
    if c.recall_tag != 0 {
        out += &format!("\trecall={},{},{:x}", c.recall_to.x, c.recall_to.y, c.recall_tag);
    }
    if c.tester {
        out += "\ttest=1";
    }
    if c.soft {
        out += if c.converted { "\tsoft=2" } else { "\tsoft=1" };
    }
    let history = world.mode_history(ch);
    if !history.is_empty() {
        out += &format!("\tmodes={}", lw_kernel::world::modes::save_history(history));
    }
    if c.god {
        out += "\tgod=1";
    }
    out
}

fn workshop_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let w = world.workshop(ch);
    let left = world.workshop_secs(ch);
    if w.is_plain() { String::new() } else { format!("\tworkshop={}{}", w.save(left), done_field("wsdone", left)) }
}

fn pets_field(world: &lw_kernel::world::World, ch: u32) -> String {
    let left = world.pet_hatch_secs(ch);
    world.pet_book(ch).filter(|b| !b.is_empty()).map_or(String::new(), |b| format!("\tpets={}{}", b.save(left), done_field("hatchdone", left)))
}

/// STAB-010: a running timer's completion as a wall-clock time, `\t<key>=<unix>/<secs>`, so
/// it keeps running while the server is down or the account is on its way to another world.
/// The seconds left are written beside it (and in the timer's own field, which older builds
/// read), so a stale copy that an older build carried through untouched is recognised.
fn done_field(key: &str, secs_left: u32) -> String {
    if secs_left == 0 { String::new() } else { format!("\t{key}={}/{secs_left}", unix_now() + secs_left as i64) }
}

/// The seconds a saved timer still needs now: its wall-clock completion (`done_field`) if
/// the save has one that belongs with `saved_secs`, never more than `saved_secs` (a clock
/// set back gives no extra time and takes none), else `saved_secs` as older builds did.
fn secs_now(done: Option<String>, saved_secs: u32, now: i64) -> u32 {
    let Some((at, paired)) = done.as_deref().and_then(|v| v.split_once('/')).and_then(|(a, p)| Some((a.trim().parse::<i64>().ok()?, p.trim().parse::<u32>().ok()?))) else { return saved_secs };
    if paired != saved_secs {
        return saved_secs;
    }
    (at - now).clamp(0, saved_secs as i64) as u32
}

/// Where a position is, in words, for the admin panel and bug reports.
fn place(w: &lw_kernel::world::World, p: lw_kernel::fx::V2) -> String {
    if w.terrain.in_hideout(p) {
        "Hideout".into()
    } else if w.in_town(p) {
        "Pocket Dim".into()
    } else if let Some(k) = w.terrain.pocket_at(p) {
        w.instances.get(k).map_or_else(|| "Dungeon".into(), |i| w.content.dungeon(i.dungeon).name.to_string())
    } else if let Some(k) = w.terrain.realm_of(p) {
        w.terrain.realm_seeds.get(k).map_or_else(|| format!("Realm {}", k + 1), |&s| lw_kernel::terrain::realm_name(s).to_string())
    } else {
        "Elsewhere".into()
    }
}

/// The admin panel for character `me`: who is on, who is banned, the newest bug reports.
fn admin_panel(h: &Harness, me: u32, online: &[crate::social::Online], bans: &mut crate::admin::BanList, mutes: &mut crate::admin::MuteList, admins: &mut crate::admin::NameList, desk: &crate::reports::Desk) -> Vec<u8> {
    use lw_protocol::admin::{Panel, PanelPlayer};
    let mut players: Vec<PanelPlayer> = online
        .iter()
        .map(|o| {
            let c = &h.world.chars[o.ch as usize];
            PanelPlayer { ch: o.ch as u16, class: c.class, level: c.level, name: o.name.clone(), place: place(&h.world, c.pos), muted: mutes.left(&o.account).unwrap_or(0), admin: admins.has(&o.account), god: c.god }
        })
        .collect();
    players.sort_by(|a, b| (a.ch != me as u16, a.name.to_ascii_lowercase()).cmp(&(b.ch != me as u16, b.name.to_ascii_lowercase())));
    let at = h.world.chars[me as usize].pos;
    let (here_count, here_cap) = h.fill_place(at).map_or((0, 0), |(_, n, cap)| (n as u16, cap as u16));
    let bots = h.world.chars.iter().filter(|c| c.online && c.kind == Kind::Resident).count() as u16;
    Panel { me: me as u16, players, bans: bans.names(), mutes: mutes.list(), reports: desk.recent.iter().cloned().collect(), admins: admins.names(), here: place(&h.world, at), here_count, here_cap, bots }.encode()
}

/// Rename the character `t` plays (every class of it on the account) to `new`. Returns the
/// old name, or why not.
fn rename_character(accounts: &mut HashMap<String, u32>, owners: &Owners, t: &crate::social::Online, new: &str) -> Result<String, String> {
    use crate::characters::name_of;
    if !valid_name(new) {
        return Err("Not a valid name.".into());
    }
    if owners.name_taken(accounts, &t.account, new) {
        return Err(format!("{new} is taken."));
    }
    let old = t.name.clone();
    if old == new {
        return Err("That is their name already.".into());
    }
    let keys: Vec<(String, u32)> = accounts.iter().filter(|(k, ch)| name_of(k) == old && owners.of.get(ch).is_some_and(|a| *a == t.account)).map(|(k, &ch)| (k.clone(), ch)).collect();
    let moved: Vec<(String, String, u32)> = keys.into_iter().map(|(k, ch)| (format!("{new}{}", &k[old.len()..]), k, ch)).collect();
    if moved.iter().any(|(to, ..)| accounts.contains_key(to) && !old.eq_ignore_ascii_case(new)) {
        return Err(format!("They already have a character called {new}."));
    }
    for (to, from, ch) in moved {
        accounts.remove(&from);
        accounts.insert(to, ch);
    }
    Ok(old)
}

/// Carry out an admin's request (the caller has checked the account is an admin). Returns
/// what to tell the admin, which also goes in the admin log.
#[allow(clippy::too_many_arguments)]
fn admin_request(
    h: &mut Harness,
    me: &crate::social::Online,
    req: &lw_protocol::admin::AdminReq,
    online: &[crate::social::Online],
    bans: &mut crate::admin::BanList,
    mutes: &mut crate::admin::MuteList,
    admins: &mut crate::admin::NameList,
    links: &HashMap<u32, (usize, u64)>,
    replies: &[Sender<Reply>],
    shared: &Shared,
) -> String {
    use lw_protocol::admin::*;
    use lw_protocol::chat::{encode_line, KIND_NOTICE, NOBODY};
    let notice = |t: &str| encode_line(KIND_NOTICE, 0, NOBODY, "", t);
    let kick = |ch: u32, why: &str| {
        if let Some(&(worker, conn)) = links.get(&ch) {
            let _ = replies[worker].send(Reply::Kick { conn, notice: notice(why), reason: REFUSED_KICKED });
        }
    };
    let target = online.iter().find(|o| o.ch == req.target as u32);
    let needs_target = matches!(req.op, AD_KICK | AD_GOTO | AD_BRING | AD_GOLD | AD_HEAL | AD_ITEM | AD_QUARANTINE | AD_RELEASE | AD_DISCARD | AD_GOD | AD_GIVE);
    let Some(t) = target.or((!needs_target).then_some(me)) else { return "That player is no longer online.".into() };
    let (me_ch, t_ch) = (me.ch as usize, t.ch as usize);
    match req.op {
        AD_REFRESH => String::new(),
        AD_KICK if t.ch == me.ch => "You can't kick yourself.".into(),
        AD_KICK => {
            kick(t.ch, "You were disconnected by an admin.");
            format!("Kicked {}.", t.name)
        }
        AD_BAN => {
            // An online player, or an account named in the text. The text may add a length
            // and a reason (OPS-10): `[account] [30m|12h|7d|perm] [reason...]`; no length is
            // until lifted (or `arg` minutes, when a client sends them).
            let picked = target.is_some() && target.map(|o| o.ch) != Some(me.ch);
            let (named, minutes, reason) = crate::admin::parse_sanction(&req.text, !picked);
            let account = if picked { t.account.clone() } else { named };
            if account.is_empty() {
                return "Pick a player, or type an account name.".into();
            }
            if account == me.account || admins.has(&account) {
                return "Admins can't be banned from the panel.".into();
            }
            if !crate::store::file_safe(&account) {
                return format!("{account} is not an account name.");
            }
            let minutes = minutes.unwrap_or(req.arg.min(60 * 24 * 365));
            bans.ban(&account, minutes, &me.account, &reason);
            for o in online.iter().filter(|o| o.account == account) {
                kick(o.ch, "This account has been banned.");
            }
            let how = if minutes == 0 { "until lifted".to_string() } else { crate::admin::mute_words(minutes * 60).replace(" more", "") };
            let why = if reason.is_empty() { String::new() } else { format!(": {reason}") };
            format!("Banned {account} {how}{why}.")
        }
        AD_MUTE => {
            // An online player, or an account named in the text; the text may add a length
            // (over the button's) and a reason (OPS-10), as for a ban.
            let picked = target.is_some() && target.map(|o| o.ch) != Some(me.ch);
            let (named, length, reason) = crate::admin::parse_sanction(&req.text, !picked);
            let account = if picked { t.account.clone() } else { named };
            if account.is_empty() || account == me.account {
                return "Pick another player to mute.".into();
            }
            if admins.has(&account) {
                return "Admins can't be muted.".into();
            }
            let minutes = length.unwrap_or(req.arg).min(60 * 24 * 365);
            mutes.set(&account, Some(minutes), &me.account, &reason);
            let how = crate::admin::mute_words(if minutes == 0 { MUTE_FOREVER } else { minutes * 60 });
            let mut log = shared.chat.lock().unwrap();
            for o in online.iter().filter(|o| o.account == account) {
                log.push_to(Some(o.ch), notice(&format!("An admin has muted you {}. You can still play, trade and read chat.", how.replace(" more", ""))));
            }
            format!("Muted {account} {}.", how.replace(" more", ""))
        }
        AD_UNMUTE => {
            let account = if req.text.trim().is_empty() { t.account.clone() } else { crate::admin::parse_sanction(&req.text, true).0 };
            if !mutes.set(&account, None, &me.account, "") {
                return format!("{account} was not muted.");
            }
            let mut log = shared.chat.lock().unwrap();
            for o in online.iter().filter(|o| o.account == account) {
                log.push_to(Some(o.ch), notice("An admin has lifted your mute. You can chat again."));
            }
            format!("Unmuted {account}.")
        }
        AD_UNBAN => {
            let account = crate::admin::parse_sanction(&req.text, true).0;
            if bans.unban(&account) { format!("Unbanned {account}.") } else { format!("{account} was not banned.") }
        }
        AD_GOTO | AD_BRING => {
            let (from, to) = if req.op == AD_GOTO { (me_ch, t_ch) } else { (t_ch, me_ch) };
            if from == to {
                return "That's you.".into();
            }
            let pos = h.world.chars[to].pos;
            h.world.chars[from].pos = pos;
            if req.op == AD_GOTO { format!("Went to {}.", t.name) } else { format!("Brought {} here.", t.name) }
        }
        AD_GOLD => {
            let n = req.arg.min(GOLD_MAX) as i64;
            h.world.admin_gold(t_ch as u32, n);
            format!("Gave {} {n} gold (banked).", t.name)
        }
        AD_HEAL => {
            let c = &mut h.world.chars[t_ch];
            if !c.alive() {
                return format!("{} is dead.", t.name);
            }
            (c.hp, c.mp) = (c.max_hp(), c.max_mp());
            format!("Healed {}.", t.name)
        }
        AD_ITEM => {
            use lw_kernel::item::{item, MATERIAL, POTION};
            // The id and the tier byte (T7-T10, Untiered): `item::short_code`.
            let code = lw_kernel::item::from_short_code(req.arg);
            let Some(it) = item(code).filter(|it| it.slot != POTION && it.slot != MATERIAL && req.arg < 1 << 16) else { return "Not an item that can be given.".into() };
            let c = &mut h.world.chars[t_ch];
            let Some(slot) = c.pack.iter().position(|&g| g == 0) else { return format!("{}'s pack is full.", t.name) };
            c.pack[slot] = it.gear();
            c.tester = true;
            c.inv_rev += 1;
            h.world.econ.admin_items += 1;
            h.world.admin_item_made(t_ch as u32, it.gear());
            format!("Gave {} {}.", t.name, it.name())
        }
        AD_GOD => {
            let on = req.arg != 0;
            h.world.chars[t_ch].god = on;
            if on {
                h.world.mark_tester(t_ch as u32);
            }
            format!("God mode {} for {}.", if on { "on" } else { "off" }, t.name)
        }
        AD_GIVE => match h.world.admin_give(t.ch, req.arg & 0xFFFFF, (req.arg >> 20) + 1) {
            Ok(what) => {
                // A made item: its holder is a tester from here on (out of the statistics).
                h.world.mark_tester(t.ch);
                format!("Gave {} {what}.", t.name)
            }
            Err(why) => why.to_string(),
        },
        AD_QUARANTINE => {
            let q = h.world.quarantined(t.ch);
            if q.is_empty() {
                return format!("{} has nothing in quarantine.", t.name);
            }
            let names: Vec<String> = q.iter().enumerate().map(|(n, &(g, id))| format!("{n}: {} ({id:x})", lw_kernel::item::item(g).map_or("?".to_string(), |it| it.name().to_string()))).collect();
            format!("{}'s quarantine: {}", t.name, names.join(", "))
        }
        AD_RELEASE | AD_DISCARD => {
            let done = if req.op == AD_RELEASE { h.world.release_quarantined(t.ch, req.arg as usize) } else { h.world.discard_quarantined(t.ch, req.arg as usize) };
            match done {
                Ok(g) => format!("{} {}'s {}.", if req.op == AD_RELEASE { "Released" } else { "Discarded" }, t.name, lw_kernel::item::item(g).map_or("?".to_string(), |it| it.name().to_string())),
                Err(why) => why.to_string(),
            }
        }
        AD_SPAWN => {
            let kind = (req.arg & 0xFFFF) as usize;
            let tier = ((req.arg >> 16) & 0xFF) as u8;
            if kind >= h.world.content.monsters.len() {
                return "No such enemy.".into();
            }
            let at = h.world.chars[me_ch].pos;
            if h.world.in_town(at) {
                return "Not in a safe place.".into();
            }
            let pos = lw_kernel::fx::V2::new(at.x + lw_kernel::fx::ONE * 2, at.y);
            h.world.spawn_monster(kind as u16, tier.max(1), pos);
            format!("Spawned {}.", h.world.content.monsters[kind].name)
        }
        AD_SET_ADMIN => {
            // An online player, or an account named in the text.
            let account = if target.is_some() && target.map(|o| o.ch) != Some(me.ch) { t.account.clone() } else { req.text.trim().to_ascii_lowercase() };
            let give = req.arg != 0;
            if account.is_empty() {
                return "Pick a player, or type an account name.".into();
            }
            if !give && account == me.account {
                return "You can't take admin from yourself.".into();
            }
            if !admins.set(&account, give) {
                return if give { format!("{account} is an admin already.") } else { format!("{account} was not an admin.") };
            }
            let mut log = shared.chat.lock().unwrap();
            for o in online.iter().filter(|o| o.account == account) {
                log.push_to(Some(o.ch), notice(if give { "You are now an admin. Type /admin." } else { "You are no longer an admin." }));
            }
            if give { format!("{account} is now an admin.") } else { format!("{account} is no longer an admin.") }
        }
        AD_SUMMON => {
            let Some(at) = h.world.chars.get(me_ch).map(|c| c.pos) else { return "Not from the dev client.".into() };
            match h.summon_residents(at, req.arg.min(200) as usize) {
                Ok(n) => {
                    let (_, have, cap) = h.fill_place(at).unwrap_or((lw_kernel::harness::Place::Realm(0), 0, 0));
                    format!("{n} bots came ({have}/{cap}).")
                }
                Err(why) => why.into(),
            }
        }
        AD_SEND_HOME => {
            let Some(at) = h.world.chars.get(me_ch).map(|c| c.pos) else { return "Not from the dev client.".into() };
            format!("Sent {} bots home.", h.send_residents_home(at))
        }
        AD_ANNOUNCE => {
            let text = req.text.trim();
            if text.is_empty() {
                return "Type something to announce.".into();
            }
            // Across the top of everyone's view, not in chat.
            shared.chat.lock().unwrap().push(lw_protocol::chat::encode_line(lw_protocol::chat::KIND_ANNOUNCE, 0, lw_protocol::chat::NOBODY, "", text));
            // No reply line: the announcement itself is the confirmation.
            String::new()
        }
        _ => String::new(),
    }
}

/// Carry out a dev client request (the caller has checked the account is an admin).
/// Returns what to tell the dev client; empty when nothing changed.
#[allow(clippy::too_many_arguments)]
fn dev_request(
    h: &mut Harness,
    live: &mut crate::dev::LiveStore,
    account: &str,
    req: &lw_protocol::dev::DevReq,
    online: &[crate::social::Online],
    bans: &mut crate::admin::BanList,
    mutes: &mut crate::admin::MuteList,
    admins: &mut crate::admin::NameList,
    links: &HashMap<u32, (usize, u64)>,
    replies: &[Sender<Reply>],
    shared: &Shared,
) -> String {
    use lw_protocol::dev::*;
    let announce = |t: &str| shared.chat.lock().unwrap().push(lw_protocol::chat::encode_line(lw_protocol::chat::KIND_NOTICE, 0, lw_protocol::chat::NOBODY, "", &format!("[Server] {t}")));
    let near = |ch: i32| online.iter().find(|o| o.ch == ch as u32).map(|o| (o.name.clone(), h.world.chars[o.ch as usize].pos));
    match req.op {
        DV_STATE => String::new(),
        DV_KNOB | DV_BOOST | DV_EDIT | DV_RESET => {
            let (note, said) = live.handle(&mut h.world, req);
            if let Some(line) = said {
                announce(&line);
            }
            note
        }
        DV_ADMIN => {
            use lw_protocol::admin::*;
            let mut text = req.text.chars();
            let op = text.next().map_or(0, |c| c as u32 as u8);
            // Going to or bringing someone needs a character; the dev client has none.
            if matches!(op, AD_GOTO | AD_BRING | AD_SPAWN | AD_REFRESH | AD_SUMMON | AD_SEND_HOME | AD_RENAME | AD_KNOB | AD_BOOST | AD_RESET | AD_DUNGEON) || op == 0 {
                return "Not from the dev client.".into();
            }
            let me = crate::social::Online { account: account.to_string(), name: account.to_string(), ch: u32::MAX, class: 0 };
            let r = AdminReq { op, target: req.a, arg: req.b.max(0) as u32, text: text.collect() };
            admin_request(h, &me, &r, online, bans, mutes, admins, links, replies, shared)
        }
        DV_REALM => {
            let k = req.a as usize;
            let name = h.world.terrain.realm_seeds.get(k).map(|&s| lw_kernel::terrain::realm_name(s)).unwrap_or_default();
            let done = match req.b {
                RA_OPEN => h.world.dev_open_realm(k),
                RA_CLOSE => h.world.dev_close_realm(k),
                RA_COLLAPSE => h.world.dev_collapse(k),
                _ => false,
            };
            match (done, req.b) {
                (true, RA_OPEN) => format!("Opened {name}"),
                (true, RA_CLOSE) => format!("Closed {name}"),
                (true, _) => format!("{name} is collapsing"),
                (false, _) => "Can't do that to this realm now.".into(),
            }
        }
        DV_DUNGEON => {
            let kind = req.a as usize;
            let Some((who, at)) = near(req.b) else { return "That player is no longer online.".into() };
            if kind >= h.world.content.dungeons.len() {
                return "No such dungeon.".into();
            }
            let secs = h.world.tune.get(lw_kernel::tune::DUNGEON_SECS) as u32;
            if h.world.open_instance(kind as u8, at, secs, 0) { format!("Opened {} beside {who}", h.world.content.dungeons[kind].name) } else { "No free dungeon slot (or it has no portal).".into() }
        }
        DV_SPAWN => {
            let (kind, tier) = (req.a as usize, req.text.trim().parse::<u8>().unwrap_or(1).clamp(1, lw_kernel::config::MAX_TIER));
            let Some((who, at)) = near(req.b) else { return "That player is no longer online.".into() };
            if kind >= h.world.content.monsters.len() {
                return "No such enemy.".into();
            }
            if h.world.in_town(at) {
                return format!("{who} is somewhere safe.");
            }
            h.world.spawn_monster(kind as u16, tier, lw_kernel::fx::V2::new(at.x + lw_kernel::fx::ONE * 3, at.y));
            format!("Spawned {} beside {who}", h.world.content.monsters[kind].name)
        }
        _ => String::new(),
    }
}

/// What the dev client is shown: the world now.
#[allow(clippy::too_many_arguments)]
fn dev_state(h: &Harness, live: &crate::dev::LiveStore, world_name: &str, started: Instant, load_pct: f64, online: &[crate::social::Online], accounts: &HashMap<String, u32>, mutes: &mut crate::admin::MuteList, note: String) -> lw_protocol::dev::DevState {
    use lw_protocol::dev::*;
    let _ = accounts;
    let w = &h.world;
    let secs = |t: u32| t.saturating_sub(w.tick) / TICK_HZ;
    let realms = (0..lw_kernel::terrain::REALMS)
        .map(|k| DevRealm {
            up: w.realm_up[k],
            open: w.realm_open(k),
            players: w.realm_population(k).min(u16::MAX as usize) as u16,
            elites: w.elites[k].min(u16::MAX as u32) as u16,
            closing: if w.closing_at[k] == 0 { 0 } else { secs(w.closing_at[k]) },
            shut: if w.closed_until[k] == 0 { 0 } else { secs(w.closed_until[k]) },
            name: lw_kernel::terrain::realm_name(w.terrain.realm_seeds[k]),
        })
        .collect();
    let dungeons = w
        .instances
        .iter()
        .enumerate()
        .filter(|(_, i)| i.open)
        .map(|(slot, i)| DevDungeon { kind: i.dungeon, players: w.players_in(slot).min(u16::MAX as usize) as u16, secs_left: secs(i.close_at) })
        .collect();
    let mut players: Vec<DevPlayer> = online
        .iter()
        .map(|o| {
            let c = &w.chars[o.ch as usize];
            DevPlayer { ch: o.ch as u16, class: c.class, level: c.level, muted: mutes.left(&o.account).is_some(), name: o.name.clone(), account: o.account.clone(), place: place(w, c.pos) }
        })
        .collect();
    players.sort_by_key(|p| p.name.to_ascii_lowercase());
    DevState {
        world: world_name.to_string(),
        uptime: started.elapsed().as_secs().min(u32::MAX as u64) as u32,
        tick_ms_x100: (load_pct / 100.0 * 1000.0 / TICK_HZ as f64 * 100.0) as u32,
        load_pct: load_pct.round().clamp(0.0, 65535.0) as u16,
        players: online.len().min(u16::MAX as usize) as u16,
        residents: w.chars.iter().filter(|c| c.online && c.kind == Kind::Resident).count().min(u16::MAX as usize) as u16,
        content_hash: w.content.hash,
        note,
        realms,
        dungeons,
        online: players,
        live: live.live.to_text(),
    }
}

/// A name and a class together are one character: the same name can play all four.
fn account_key(name: &str, class: u8) -> String {
    format!("{name}#{class}")
}

/// The real players on this world now, with their accounts and names.
/// Whole seconds (rounded up) until this character may teleport again.
fn tp_wait(w: &lw_kernel::world::World, ch: u32) -> u64 {
    w.chars.get(ch as usize).map_or(0, |c| u64::from(c.tp_ready.saturating_sub(w.tick).div_ceil(TICK_HZ)))
}

/// A player as `mate_lists` sees them: who, their friends (lowercased), their clan, the realm
/// they are out in (None in Pocket Dim, a dungeon or a hideout) and where (kernel units).
struct Seen {
    ch: u32,
    name: String,
    friends: Vec<String>,
    clan: Option<String>,
    realm: Option<usize>,
    at: (i32, i32),
}

/// Each player's friends and clan members out in the same realm as them, anywhere in it.
/// Players not out in a realm get an empty list.
fn mate_lists(seen: &[Seen]) -> Vec<(u32, Vec<lw_protocol::chat::Mate>)> {
    use lw_protocol::chat::{Mate, MATE_CLAN, MATE_FRIEND};
    let mut by_realm: HashMap<usize, Vec<&Seen>> = HashMap::new();
    for s in seen {
        if let Some(k) = s.realm {
            by_realm.entry(k).or_default().push(s);
        }
    }
    seen.iter()
        .map(|me| {
            let here = me.realm.and_then(|k| by_realm.get(&k)).map_or(&[][..], |v| &v[..]);
            let mates = here
                .iter()
                .filter(|p| p.ch != me.ch)
                .filter_map(|p| {
                    let friend = me.friends.iter().any(|f| f.eq_ignore_ascii_case(&p.name));
                    let clan = me.clan.is_some() && p.clan == me.clan;
                    let flags = u8::from(friend) * MATE_FRIEND | u8::from(clan) * MATE_CLAN;
                    (flags != 0).then(|| Mate { id: p.ch as u16, x: lw_protocol::chat::mate_tile(p.at.0), y: lw_protocol::chat::mate_tile(p.at.1), flags })
                })
                .collect();
            (me.ch, mates)
        })
        .collect()
}

/// For each online player, `S_MATES`: `mate_lists` and the seconds left on their teleport
/// cooldown. Only lists that changed since the last are returned; a player who left the realm
/// gets an empty one once.
fn mates_out(h: &Harness, online: &[crate::social::Online], social: &mut crate::social::Social, clans: &crate::clans::Clans, last: &mut HashMap<u32, Vec<u8>>) -> Vec<(u32, Vec<u8>)> {
    let w = &h.world;
    let seen: Vec<Seen> = online
        .iter()
        .map(|o| {
            let p = w.chars[o.ch as usize].pos;
            let realm = w.terrain.realm_of(p).filter(|_| w.terrain.pocket_at(p).is_none());
            // Only someone out in a realm needs their lists looked at.
            let (friends, clan) = if realm.is_some() { (social.friends_lower(&o.account), clans.clan_of(&o.name)) } else { (Vec::new(), None) };
            Seen { ch: o.ch, name: o.name.clone(), friends, clan, realm, at: (p.x, p.y) }
        })
        .collect();
    let mut out = Vec::new();
    for (ch, mates) in mate_lists(&seen) {
        let bytes = lw_protocol::chat::encode_mates(tp_wait(w, ch).min(255) as u8, w.waystones_reached(ch), &mates);
        if last.get(&ch) != Some(&bytes) {
            last.insert(ch, bytes.clone());
            out.push((ch, bytes));
        }
    }
    // Forget whoever went offline, so a return gets its list afresh.
    let here: std::collections::HashSet<u32> = online.iter().map(|o| o.ch).collect();
    last.retain(|ch, _| here.contains(ch));
    out
}

fn online_players(h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners) -> Vec<crate::social::Online> {
    #[cfg(test)]
    SCANS.with(|n| n.set(n.get() + 1));
    accounts
        .iter()
        .filter(|(_, &ch)| h.world.chars[ch as usize].online)
        .filter_map(|(key, &ch)| {
            let account = owners.of.get(&ch)?.clone();
            Some(crate::social::Online { name: crate::characters::name_of(key).to_string(), class: h.world.chars[ch as usize].class, ch, account })
        })
        .collect()
}

#[cfg(test)]
thread_local! {
    /// Lists of everyone built by `online_players` on this thread (SEC-06 tests).
    static SCANS: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// The account of `ch` if it is online here and an admin; `None` otherwise. Decided before any
/// list of players is built (SEC-06).
fn admin_of(h: &Harness, owners: &Owners, admins: &mut crate::admin::NameList, ch: u32) -> Option<String> {
    let account = owners.of.get(&ch)?;
    (h.world.chars.get(ch as usize)?.online && admins.has(account)).then(|| account.clone())
}

/// The asker and the target of a trade ask, if both are players online here. Cheap checks
/// first; then one pass that copies only their two names, never a list of everyone (SEC-06).
fn trade_pair(h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners, ch: u32, target: u32) -> Option<(crate::social::Online, crate::social::Online)> {
    let on = |c: u32| h.world.chars.get(c as usize).is_some_and(|c| c.online) && owners.of.contains_key(&c);
    if !on(ch) || !on(target) {
        return None;
    }
    let one = |c: u32, key: &str| crate::social::Online { name: crate::characters::name_of(key).to_string(), class: h.world.chars[c as usize].class, ch: c, account: owners.of[&c].clone() };
    let (mut me, mut them) = (None, None);
    for (key, &c) in accounts {
        if c == ch {
            me = Some(one(c, key));
        }
        if c == target {
            them = Some(one(c, key));
        }
        if me.is_some() && them.is_some() {
            break;
        }
    }
    Some((me?, them?))
}

fn new_visitor(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, name: &str, class: u8) -> u32 {
    let key = account_key(name, class);
    let seed = key.bytes().fold(h.world.cfg.seed, |s, b| mix(s ^ b as u64));
    let ch = h.world.add_character(Kind::Visitor, seed, class);
    h.director.add(seed);
    h.director.manual[ch as usize] = true;
    acks.push((0, 0));
    accounts.insert(key, ch);
    ch
}

/// A visitor's request. Each becomes an ordinary kernel command, so the kernel's own checks
/// (in the lobby, may wear this, standing on the bag) apply exactly as they do to residents.
fn act(h: &mut Harness, ch: u32, kind: u8, a: u8, b: u8) {
    let c = &h.world.chars[ch as usize];
    if !c.online || c.kind != Kind::Visitor {
        return;
    }
    match kind {
        ACT_MOVE => h.world.command(ch, Command::MoveItem { from: a, to: b }),
        ACT_RECALL => h.world.command(ch, Command::Recall),
        ACT_WAYSTONE => h.world.command(ch, Command::Waystone { index: a }),
        ACT_ENTER => h.world.command(ch, Command::EnterRealm),
        ACT_GATHER => h.world.command(ch, Command::Gather),
        // The record: `a` 0 asks for it; `a` 1 wears the title of feat row `b - 1` (0: none).
        ACT_RECORD if a == 1 => {
            h.world.wear_title(ch, b);
            h.world.ask_legacy(ch);
        }
        ACT_RECORD => h.world.ask_legacy(ch),
        ACT_MARKET_HISTORY => h.world.exchange.ask_recent(ch),
        ACT_USE => h.world.command(ch, Command::UseItem { slot: a }),
        // ACT_MODE is handled where the player can be told a refusal (the command loop).
        ACT_SPLIT => {
            if let Some(&amount) = SPLIT_AMOUNTS.get(b as usize) {
                h.world.command(ch, Command::SplitCoins { slot: a, amount });
            }
        }
        // Every station op, Scrap included (it was missed here, so Scrap did nothing live).
        k if k > ACT_WORKSHOP && k <= ACT_WORKSHOP + lw_kernel::workshop::OP_LAST => h.world.command(ch, Command::Workshop { op: k - ACT_WORKSHOP, a, b }),
        ACT_PRESTIGE => h.world.command(ch, Command::Prestige { stat: a }),
        ACT_INSURE => h.world.command(ch, Command::Insure { at: a }),
        k if k > ACT_JOURNEY && k <= ACT_JOURNEY + lw_kernel::journey::OP_LAST => h.world.command(ch, Command::Journey { op: k - ACT_JOURNEY, a, b }),
        ACT_PET => h.world.command(ch, Command::Pet { op: a, arg: b }),
        _ => {}
    }
}

/// A visitor's trade request, as a kernel command. The kernel checks where they stand and
/// what they hold.
fn trade(h: &mut Harness, ch: u32, r: TradeReq) {
    let c = &h.world.chars[ch as usize];
    if !c.online || c.kind != Kind::Visitor {
        return;
    }
    let cmd = match r.op {
        TR_VAULT => Command::Vault { slot: r.bank_a(), pack: r.b, into_bank: r.qty == 1 },
        TR_COINS => Command::BankCoins { amount: r.code.min(lw_kernel::item::COIN_MAX as u64) as i64 },
        TR_SHOP_BUY => Command::ShopBuy { code: r.code, qty: r.qty },
        TR_OFFER => Command::Offer { slot: r.a, code: r.code, buy: r.b == 1, qty: r.qty, price: r.price.min(i64::MAX as u64) as i64 },
        TR_ABORT => Command::AbortOffer { slot: r.a },
        TR_COLLECT if r.a == 255 => {
            // Only the slots with an offer in them; none at all is refused as "nothing to collect".
            let full: Vec<u8> = (0..lw_kernel::town::OFFER_SLOTS as u8).filter(|&k| h.world.exchange.offers[ch as usize].get(k as usize).is_some_and(|o| o.code != 0)).collect();
            if full.is_empty() {
                h.world.command(ch, Command::Collect { slot: 255 });
            }
            for slot in full {
                h.world.command(ch, Command::Collect { slot });
            }
            return;
        }
        TR_COLLECT => Command::Collect { slot: r.a },
        TR_QUOTE => Command::Quote { code: r.code },
        TR_BUY_GOLD => Command::BuyGold { pack: r.a },
        TR_VAULT_SWAP => Command::VaultSwap { a: r.bank_a(), b: r.bank_b() },
        TR_VAULT_UPGRADE => Command::VaultUpgrade,
        TR_VAULT_SORT => Command::VaultSort,
        TR_VAULT_WEAR => Command::VaultWear { slot: r.bank_a(), worn: r.b },
        TR_P_OFFER => Command::BarterOffer { pack: r.a },
        TR_P_ACCEPT => Command::BarterAccept { rev: r.qty },
        TR_P_CANCEL => Command::BarterCancel,
        _ => return,
    };
    h.world.command(ch, cmd);
}

#[allow(clippy::too_many_arguments)]
fn join(h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, owners: &mut Owners, account: &str, name: &str, class: u8, mode: u8, load_pct: f64, conn: u64, resumed: &mut bool) -> Reply {
    let refuse = |owners: &Owners, h: &Harness, accounts: &HashMap<String, u32>, code: u8| Reply::Account { conn, account: None, payload: owners.roster(h, accounts, account, code) };
    if class as usize >= CLASS_COUNT {
        return Reply::Refused { conn, reason: REFUSED_VERSION };
    }
    if load_pct > LOGIN_LOAD_PCT {
        return Reply::Refused { conn, reason: REFUSED_BUSY };
    }
    // A new character is named after the account: the username is the player's name, so an
    // account has at most one character of each class on a world. (Characters saved before
    // this keep their names.)
    let display = owners.display.get(account).cloned().unwrap_or_else(|| account.to_string());
    let name = if mode == PLAY_EXISTING { name.to_string() } else { owners.mine(accounts, account).into_iter().map(|(_, n)| n).find(|n| accounts.get(&account_key(n, class)).is_some()).unwrap_or(display) };
    let name = name.as_str();
    let ch = match (accounts.get(&account_key(name, class)).copied(), mode) {
        (Some(ch), PLAY_EXISTING | PLAY_ANY) if owners.of.get(&ch).is_some_and(|a| a == account) => ch,
        (Some(ch), PLAY_EXISTING) if owners.of.get(&ch).is_some_and(|a| a != account) => return refuse(owners, h, accounts, ACC_NO_CHAR),
        (Some(_), _) => return refuse(owners, h, accounts, ACC_CHAR_TAKEN),
        (None, PLAY_EXISTING) => return refuse(owners, h, accounts, ACC_NO_CHAR),
        (None, _) => {
            if !h.seats.has_room() {
                return Reply::Refused { conn, reason: REFUSED_FULL };
            }
            // A new character: a fair name, not someone else's, a free slot, a class in play.
            if !valid_name(name) {
                return refuse(owners, h, accounts, ACC_CHAR_BAD_NAME);
            }
            if owners.name_taken(accounts, account, name) {
                return refuse(owners, h, accounts, ACC_CHAR_TAKEN);
            }
            if owners.mine(accounts, account).len() >= SLOTS {
                return refuse(owners, h, accounts, ACC_SLOTS);
            }
            if !lw_kernel::class::playable(class) {
                return Reply::Refused { conn, reason: REFUSED_VERSION };
            }
            let ch = new_visitor(h, accounts, acks, name, class);
            (h.world.chars[ch as usize].soft, h.world.chars[ch as usize].converted) = (mode == PLAY_NEW_SOFT, false);
            h.world.chars[ch as usize].tester = false;
            owners.of.insert(ch, account.to_string());
            // Starting gold and the starting key are the account's, once (SEC-01, D-PRR-08):
            // a second character, or one made after deleting every other, brings neither. Its
            // starter gear and potions it keeps (it needs them to play).
            if !owners.kit.insert(account.to_string()) {
                h.world.forfeit_start_gold(ch);
                h.world.forfeit_start_key(ch);
            }
            ch
        }
    };
    let class = h.world.chars[ch as usize].class;
    acks[ch as usize] = (0, 0);
    // Already in the world (its connection dropped, or it plays on another computer): this
    // sign-in takes it over where it stands; the caller closes the old connection.
    *resumed = h.world.chars[ch as usize].online;
    if !*resumed && !h.seats.has_room() {
        return Reply::Refused { conn, reason: REFUSED_FULL };
    }
    if !*resumed {
        enter(h, owners, accounts, account, ch);
    }
    welcome(h, ch, class, conn)
}

/// A character coming into the world: the account's purse comes with it, a seat is made,
/// and the day's gold is paid.
fn enter(h: &mut Harness, owners: &mut Owners, accounts: &HashMap<String, u32>, account: &str, ch: u32) {
    // Gold, bank chests and Market offers are the account's: they go with whoever plays.
    for (other, _) in owners.mine(accounts, account) {
        if !h.world.chars[other as usize].online {
            h.world.move_purse(other, ch);
        }
    }
    h.seats.visitor_login(&mut h.world, &mut h.director, ch);
    // A testing aid: `LOTL_KEY=<dungeon id>` puts a key to that dungeon in the pack on login,
    // to look inside it (`livingworld --headless --dungeon`).
    if let Some(d) = std::env::var("LOTL_KEY").ok().and_then(|id| h.world.content.dungeons.iter().position(|d| d.id == id.trim())) {
        let c = &mut h.world.chars[ch as usize];
        let is_key = |g: lw_kernel::item::Gear| lw_kernel::item::item(g).is_some_and(|i| i.slot == lw_kernel::item::KEY);
        if let Some(free) = c.pack.iter().position(|&g| is_key(g)).or_else(|| c.pack.iter().position(|&g| g == 0)) {
            c.pack[free] = lw_kernel::item::key(d as u8);
        }
    }
    // Logging in pays the account its login calendar's next day (the daily gold is part of
    // it), once per calendar day (UTC).
    let today = utc_day();
    h.world.set_today(today);
    if owners.claim_daily(account, today as u64) {
        h.world.login_day(ch);
    }
}

/// The welcome: what a client needs to start playing as `ch`.
fn welcome(h: &Harness, ch: u32, class: u8, conn: u64) -> Reply {
    // The static map goes out once, at login. Nothing static is ever in a snapshot.
    // The seed, not the map: the client generates the same realm with the same code.
    let w = &h.world;
    let mut b = Vec::with_capacity(WELCOME_HEAD + w.camps.len() * CAMP_BYTES);
    b.extend_from_slice(&[S_WELCOME, PROTOCOL]);
    b.extend_from_slice(&(ch as u16).to_le_bytes());
    b.push(TICK_HZ as u8);
    b.extend_from_slice(&(w.cfg.side_tiles as u16).to_le_bytes());
    b.extend_from_slice(&(h.seats.cap as u16).to_le_bytes());
    b.push(class);
    b.extend_from_slice(&w.cfg.seed.to_le_bytes());
    b.extend_from_slice(&(w.camps.len() as u16).to_le_bytes());
    // Which content pack this server runs: a client simulating from another must not play.
    b.extend_from_slice(&w.content.hash.to_le_bytes());
    debug_assert_eq!(b.len(), WELCOME_HEAD);
    // Each realm's island: a realm is made new every time it opens, so the seeds move on.
    for s in w.terrain.realm_seeds {
        b.extend_from_slice(&s.to_le_bytes());
    }
    put_camps(w, &mut b);
    Reply::Joined { conn, ch, welcome: b }
}

/// Every camp, as the welcome and `S_REALMS` carry them.
fn put_camps(w: &lw_kernel::world::World, b: &mut Vec<u8>) {
    let tile = |v: i32| ((v >> FX_SHIFT) as u16).to_le_bytes();
    for c in &w.camps {
        b.extend_from_slice(&tile(c.pos.x));
        b.extend_from_slice(&tile(c.pos.y));
        b.push(if c.boss { LAIR_MARK } else { c.tier });
    }
}

/// `S_REALMS`: the realms' seeds and camps, for clients already playing when a realm is rebuilt.
pub fn realms_msg(w: &lw_kernel::world::World) -> Vec<u8> {
    let mut b = Vec::with_capacity(REALMS_HEAD + w.camps.len() * CAMP_BYTES);
    b.push(S_REALMS);
    for s in w.terrain.realm_seeds {
        b.extend_from_slice(&s.to_le_bytes());
    }
    b.extend_from_slice(&(w.camps.len() as u16).to_le_bytes());
    put_camps(w, &mut b);
    b
}

#[cfg(test)]
mod mates_tests {
    use super::*;
    use lw_protocol::chat::{MATE_CLAN, MATE_FRIEND};

    fn seen(ch: u32, name: &str, friends: &[&str], clan: Option<&str>, realm: Option<usize>, tile: i32) -> Seen {
        let one = lw_kernel::fx::ONE;
        Seen { ch, name: name.into(), friends: friends.iter().map(|f| f.to_ascii_lowercase()).collect(), clan: clan.map(String::from), realm, at: (tile * one, 5000 * one) }
    }

    #[test]
    fn friends_and_clan_anywhere_in_your_realm_are_on_your_map() {
        let people = [
            seen(1, "Austin", &["brakka"], Some("lost"), Some(0), 10),
            seen(2, "Brakka", &[], None, Some(0), 3000),       // a friend, far off in the same realm
            seen(3, "Cyra", &[], Some("lost"), Some(0), 20),     // a clanmate
            seen(4, "Dax", &[], None, Some(0), 30),              // a stranger
            seen(5, "Eld", &[], Some("lost"), Some(1), 40),      // clan, but another realm
            seen(6, "Fen", &["austin"], Some("lost"), None, 50), // in Pocket Dim: no list, not listed
        ];
        let lists: HashMap<u32, Vec<lw_protocol::chat::Mate>> = mate_lists(&people).into_iter().collect();
        let a: Vec<(u16, u8)> = lists[&1].iter().map(|m| (m.id, m.flags)).collect();
        assert_eq!(a, vec![(2, MATE_FRIEND), (3, MATE_CLAN)]);
        // Whole tiles, read back near the viewer however far off in the realm.
        let far = lists[&1][0];
        assert_eq!(lw_protocol::chat::near_tile(far.x, 10), 3000);
        // Friendship is one-way: Brakka has no friends listed and no clan.
        assert!(lists[&2].is_empty());
        assert_eq!(lists[&3].iter().map(|m| m.id).collect::<Vec<_>>(), vec![1]);
        assert!(lists[&5].is_empty() && lists[&6].is_empty());
    }

}

#[cfg(test)]
mod handover_tests {
    use super::*;
    use crate::persist::Saved;

    /// DR-02, stream A's change D: a Rare offer (listed under `--market-rarity`) goes through a
    /// real save text and a restart into a world with the switch off, then a hand-over to another
    /// world and back, and is Rare at every step; its seller collects a Rare piece at the end.
    #[test]
    fn a_rare_offer_survives_a_restart_and_a_handover_there_and_back() {
        let root = std::env::temp_dir().join(format!("lotl-rarity-offer-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let fresh = |rarity: bool| {
            let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
            h.world.econ_cfg.market_rarity = rarity;
            h
        };
        let sword = lw_kernel::item::weapon(lw_kernel::class::KNIGHT, 2);
        let rare = sword | lw_kernel::item::Mods { rarity: 2, ..Default::default() }.pack();
        let offer_code = |h: &Harness, ch: u32| h.world.exchange.offers[ch as usize].iter().find(|o| o.code != 0).map(|o| o.code);
        let ch = |a: &str, owners: &Owners| *owners.of.iter().find(|(_, x)| x.as_str() == a).unwrap().0;

        // World 1, switch on: Dana lists a Rare sword.
        let w1 = crate::store::Store::new(&root, "w1");
        let mut h = fresh(true);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        let mut s = Saved { name: "Dana".into(), account: "dana".into(), class: lw_kernel::class::KNIGHT, level: 5, ..Saved::default() };
        s.pack[0] = rare;
        assert!(w1.write("dana", &(crate::store::header("w1", 0) + &persist::line(&s))));
        import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "dana", w1.read("dana").unwrap());
        let dana = ch("dana", &owners);
        h.world.set_online(dana, true);
        let town = h.world.town;
        h.world.chars[dana as usize].pos = lw_kernel::fx::V2 { x: town.x, y: town.y };
        h.world.command(dana, lw_kernel::world::Command::Offer { slot: 2, code: rare, buy: false, qty: 1, price: 4_000 });
        h.world.step();
        assert_eq!(offer_code(&h, dana), Some(rare));
        h.world.set_online(dana, false);
        h.world.step();

        // A restart through the real save text, into a world with the switch off.
        let text = account_text(&h, &accounts, &owners, &extras, "dana", "w1");
        assert!(w1.write("dana", &text));
        let mut h = fresh(false);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "dana", w1.read("dana").unwrap());
        let dana = ch("dana", &owners);
        assert_eq!(offer_code(&h, dana), Some(rare), "Rare after the restart");
        h.world.audit().unwrap();

        // A hand-over to world 2, and back.
        let saver = w1.saver();
        let t = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "w1", &saver, None, "dana", "w2").unwrap();
        assert!(t.ack.recv_timeout(Duration::from_secs(10)).unwrap().iter().any(|d| d == "dana"));
        let w2 = crate::store::Store::new(&root, "w2");
        let mut h2 = fresh(false);
        let (mut accounts2, mut acks2, mut owners2, mut extras2, mut parked2) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        import(&mut h2, &mut accounts2, &mut acks2, &mut owners2, &mut extras2, &mut parked2, "dana", w2.read("dana").unwrap());
        let d2 = ch("dana", &owners2);
        assert_eq!(offer_code(&h2, d2), Some(rare), "Rare in world 2");
        let saver2 = w2.saver();
        let t = handover_start(&mut h2, &mut accounts2, &mut owners2, &mut extras2, &mut parked2, "w2", &saver2, None, "dana", "w1").unwrap();
        assert!(t.ack.recv_timeout(Duration::from_secs(10)).unwrap().iter().any(|d| d == "dana"));
        let mut h3 = fresh(false);
        let (mut accounts3, mut acks3, mut owners3, mut extras3, mut parked3) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        import(&mut h3, &mut accounts3, &mut acks3, &mut owners3, &mut extras3, &mut parked3, "dana", w1.read("dana").unwrap());
        let d3 = ch("dana", &owners3);
        assert_eq!(offer_code(&h3, d3), Some(rare), "Rare back in world 1");

        // The seller takes it down and collects a Rare sword.
        h3.world.set_online(d3, true);
        h3.world.chars[d3 as usize].pos = lw_kernel::fx::V2 { x: h3.world.town.x, y: h3.world.town.y };
        let slot = h3.world.exchange.offers[d3 as usize].iter().position(|o| o.code != 0).unwrap() as u8;
        h3.world.command(d3, lw_kernel::world::Command::AbortOffer { slot });
        h3.world.step();
        h3.world.command(d3, lw_kernel::world::Command::Collect { slot });
        h3.world.step();
        assert!(h3.world.chars[d3 as usize].pack.contains(&rare), "a Rare sword back in the pack");
        h3.world.audit().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SEC-06: a non-admin's admin request and a trade ask build no list of every character
    /// held here (any signed-in player could send either 4 times a tick, each one listing
    /// every character ever loaded). The admin check comes first, from the character alone;
    /// a trade ask looks up its two players only.
    #[test]
    fn unauthorised_requests_build_no_list_of_everyone() {
        let dir = std::env::temp_dir().join(format!("lotl-sec06-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("admins.txt"), "boss\n").unwrap();
        let mut admins = crate::admin::NameList::open(dir.join("admins.txt"), "#");
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners) = (HashMap::new(), Vec::new(), Owners::default());
        let mut held = Vec::new();
        for i in 0..300u32 {
            let ch = new_visitor(&mut h, &mut accounts, &mut acks, &format!("P{i}"), lw_kernel::class::KNIGHT);
            owners.of.insert(ch, if i == 0 { "boss".into() } else { format!("p{i}") });
            held.push(ch);
        }
        for &ch in &held[..3] {
            h.world.set_online(ch, true);
        }
        let scans = || SCANS.with(|n| n.get());
        let before = scans();
        for _ in 0..120 {
            assert!(admin_of(&h, &owners, &mut admins, held[1]).is_none(), "not an admin");
            assert!(admin_of(&h, &owners, &mut admins, held[200]).is_none(), "offline");
        }
        assert_eq!(admin_of(&h, &owners, &mut admins, held[0]).as_deref(), Some("boss"));
        let (me, them) = trade_pair(&h, &accounts, &owners, held[1], held[2]).expect("both online");
        assert_eq!((me.name.as_str(), them.name.as_str(), them.account.as_str()), ("P1", "P2", "p2"));
        for _ in 0..120 {
            assert!(trade_pair(&h, &accounts, &owners, held[1], held[250]).is_none(), "an offline target");
            assert!(trade_pair(&h, &accounts, &owners, held[1], 1_000_000).is_none(), "no such character");
        }
        assert_eq!(scans(), before, "no list of everyone was built");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SEC-01 (P0, mint; D-PRR-08): the starting key and start gold are the account's, once.
    /// Making characters, deleting them (the purse and the key go to the heir) and making
    /// them again never adds a second key; deleting every character and making a new one
    /// pays no second start gold; an old file with characters and no `kit=` counts as having
    /// had it. Starter gear and potions every new character keeps. Deleting the last
    /// character takes it out of the file too (it used to stay there and come back).
    #[test]
    fn recreating_a_character_does_not_mint_a_second_starter_key() {
        let root = std::env::temp_dir().join(format!("lotl-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let key = lw_kernel::item::key(3);
        let fresh = || {
            let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(20, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
            let mut t = h.world.tune.clone();
            assert!(t.set(lw_kernel::tune::START_GOLD, 100));
            h.world.set_tune(t);
            let mut owners = Owners { graveyard: root.join("deleted.tsv"), ..Owners::default() };
            // Today's login gold already paid, so the purse shows start gold alone.
            owners.daily.insert("eve".into(), utc_day() as u64);
            (h, HashMap::new(), Vec::new(), owners, HashMap::<u32, String>::new())
        };
        let (mut h, mut accounts, mut acks, mut owners, mut extras) = fresh();
        // Keys anywhere the account keeps things: packs, banks, Market offers.
        let keys = |h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners| -> usize {
            owners.mine(accounts, "eve").iter().map(|&(ch, _)| {
                let ch = ch as usize;
                h.world.chars[ch].pack.iter().filter(|&&g| g == key).count() + h.world.vaults[ch].iter().filter(|&&g| g == key).count() + h.world.exchange.offers[ch].iter().filter(|o| o.code == key).count()
            }).sum()
        };
        let gold = |h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners| -> i64 { owners.mine(accounts, "eve").iter().map(|&(ch, _)| h.world.chars[ch as usize].purse()).sum() };
        let play = |h: &mut Harness, accounts: &mut HashMap<String, u32>, acks: &mut Vec<(u16, u8)>, owners: &mut Owners, class: u8| -> u32 {
            let mut resumed = false;
            let r = join(h, accounts, acks, owners, "eve", "", class, PLAY_NEW, 0.0, 1, &mut resumed);
            assert!(matches!(r, Reply::Joined { .. }), "a new character is let in");
            let ch = accounts[&account_key("eve", class)];
            let c = &h.world.chars[ch as usize];
            assert_eq!(c.equip, lw_kernel::item::starter(class), "starter gear, every time");
            assert!(c.inv[lw_kernel::config::POTION] > 0, "starter potions, every time");
            h.seats.visitor_logout(&mut h.world, &mut h.director, ch);
            ch
        };
        let (k, a) = (lw_kernel::class::KNIGHT, lw_kernel::class::ARCHER);
        play(&mut h, &mut accounts, &mut acks, &mut owners, k);
        assert_eq!((keys(&h, &accounts, &owners), gold(&h, &accounts, &owners)), (1, 100), "the first character brings the kit");
        // A second character, deleted (its purse to the heir) and made again, three times.
        for _ in 0..3 {
            play(&mut h, &mut accounts, &mut acks, &mut owners, a);
            assert_eq!(keys(&h, &accounts, &owners), 1, "a second character brings no key");
            assert_eq!(delete_character(&mut h, &mut accounts, &mut owners, &mut extras, "eve", "eve", a), ACC_DELETED);
            assert_eq!(keys(&h, &accounts, &owners), 1);
        }
        // Every character deleted, then a new one: no key, no start gold.
        assert_eq!(delete_character(&mut h, &mut accounts, &mut owners, &mut extras, "eve", "eve", k), ACC_DELETED);
        assert!(!holds(&owners, "eve"));
        assert!(store.write("eve", &account_text(&h, &accounts, &owners, &extras, "eve", "w1")));
        let saved = store.read("eve").unwrap();
        assert!(saved.kit && saved.chars.is_empty(), "the file says the kit was had, and holds no deleted character");
        play(&mut h, &mut accounts, &mut acks, &mut owners, k);
        assert_eq!((keys(&h, &accounts, &owners), gold(&h, &accounts, &owners)), (0, 0), "no second kit after deleting everything");
        // Across a restart: the emptied file (kit=1) is read back, and a new character still
        // brings nothing.
        let (mut h, mut accounts, mut acks, mut owners, _) = fresh();
        let mut parked = HashMap::new();
        assert!(import(&mut h, &mut accounts, &mut acks, &mut owners, &mut HashMap::new(), &mut parked, "eve", saved));
        play(&mut h, &mut accounts, &mut acks, &mut owners, a);
        assert_eq!(keys(&h, &accounts, &owners), 0, "kit=1 holds across a restart");
        // A file from before kit= that has a character: counts as having had it.
        let (mut h, mut accounts, mut acks, mut owners, _) = fresh();
        let old = crate::persist::Saved { name: "eve".into(), account: "eve".into(), class: k, level: 3, ..crate::persist::Saved::default() };
        assert!(store.write("eve", &(crate::store::header("w1", 0) + &persist::line(&old))));
        assert!(!store.read("eve").unwrap().kit);
        assert!(import(&mut h, &mut accounts, &mut acks, &mut owners, &mut HashMap::new(), &mut parked, "eve", store.read("eve").unwrap()));
        play(&mut h, &mut accounts, &mut acks, &mut owners, a);
        assert_eq!(keys(&h, &accounts, &owners), 0, "an old account with a character had its kit");
        assert!(account_text(&h, &accounts, &owners, &HashMap::new(), "eve", "w1").lines().next().unwrap().ends_with("kit=1"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SEC-02 (P0, data loss): two account files holding the same `name#class` came to one
    /// world; the second skipped that character and its next save rewrote the file without
    /// it. Now the second account is refused whole: nothing of it is held here and its file
    /// is never rewritten, so both files keep their character.
    #[test]
    fn an_import_name_clash_never_drops_a_character_from_disk() {
        let root = std::env::temp_dir().join(format!("lotl-clash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        for (account, other) in [("amy", "Ann"), ("bob", "Bea")] {
            let zed = Saved { name: "Zed".into(), account: account.into(), class: 1, level: 3, ..Saved::default() };
            let mate = Saved { name: other.into(), account: account.into(), class: 2, level: 4, ..Saved::default() };
            assert!(store.write(account, &(crate::store::header("w1", 0) + &persist::line(&zed) + &persist::line(&mate))));
        }
        assert!(import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "amy", store.read("amy").unwrap()));
        assert!(!import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "bob", store.read("bob").unwrap()), "the clashing account is refused");
        assert!(!holds(&owners, "bob"), "nothing of the refused account is held here");
        assert!(!accounts.contains_key("Bea#2"), "not even its characters that did not clash");
        // The timed save, as the tick builds it: every account this world holds.
        let mut held: Vec<&String> = owners.of.values().collect();
        held.sort_unstable();
        held.dedup();
        for a in held {
            assert!(store.write(a, &account_text(&h, &accounts, &owners, &extras, a, "w1")));
        }
        for account in ["amy", "bob"] {
            let names: Vec<String> = store.read(account).unwrap().chars.iter().map(|c| c.name.clone()).collect();
            assert_eq!(names.len(), 2, "{account} keeps both characters on disk: {names:?}");
            assert!(names.iter().any(|n| n == "Zed"), "{account} keeps Zed on disk");
        }
        // One file naming the same character twice is refused the same way.
        let zed = Saved { name: "Zed".into(), account: "cat".into(), class: 3, ..Saved::default() };
        assert!(store.write("cat", &(crate::store::header("w1", 0) + &persist::line(&zed) + &persist::line(&zed))));
        assert!(!import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "cat", store.read("cat").unwrap()));
        assert_eq!(store.read("cat").unwrap().chars.len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Economy audit (P0, duplication): an account going to another world had its file
    /// written alone, at once, while the accounts it had just traded with were only in
    /// memory until the next timed save. A crash in between left the gold in both files.
    /// A hand-over must reach the disk together with the newest state of everyone else.
    /// SEC-03: world w2 is paused (`kill -STOP`, a frozen disk) longer than another world
    /// waits; w1 takes Xan over and lets his player in. When w2 wakes, its player of Xan is
    /// still connected and could hand Yul 600 gold. Before, w2 played on: Yul's file was saved
    /// with the 600 and Xan's was refused, while w1 had Xan with the 600 too. Now w2 does
    /// nothing until it has read its files again, saves nothing built under the old lease,
    /// lets go of Xan unsaved, and the gold is in one place.
    #[test]
    fn a_world_paused_past_its_lease_lets_go_of_a_taken_account_and_saves_no_copy() {
        use crate::lease::{Act, Fence, Lease, Verdict};
        use crate::store::{Refused, SaveJob, Store};
        let root = std::env::temp_dir().join(format!("lotl-lease-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let (w1, w2) = (Store::new(&root, "w1"), Store::new(&root, "w2"));
        let known = vec!["w1".to_string(), "w2".to_string()];
        let lease = Lease::start(&root.join("presence"), "w2");
        let mut fence = Fence::new(&lease);
        let (refused_tx, refused) = std::sync::mpsc::channel();
        let saver = w2.saver_fenced(Some(lease.clone()), Some(refused_tx));
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        for (name, account, bank) in [("Xan", "xan", 1_000), ("Yul", "yul", 0)] {
            let s = Saved { name: name.into(), account: account.into(), class: lw_kernel::class::KNIGHT, level: 5, bank, ..Saved::default() };
            assert!(w2.write(account, &(crate::store::header("w2", 0) + &persist::line(&s))));
            assert!(import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, account, w2.read(account).unwrap()));
        }
        let ch = |a: &str, owners: &Owners| *owners.of.iter().find(|(_, x)| x.as_str() == a).unwrap().0;
        let (xan, yul) = (ch("xan", &owners), ch("yul", &owners));
        h.seats.visitor_login(&mut h.world, &mut h.director, xan);
        assert_eq!(fence.begin(&lease), Act::Go);
        fence.end(&lease);
        let bank = |a: &str| Store::new(&root, "w3").read(a).unwrap().chars.iter().map(|c| c.bank).sum::<i64>();
        let saved = |job: SaveJob| {
            let (tx, rx) = std::sync::mpsc::channel();
            saver.send(SaveJob { ack: Some(tx), ..job }).unwrap();
            rx.recv_timeout(Duration::from_secs(10)).unwrap()
        };

        // Paused 70 s between two ticks: w1 sees w2 stopped and takes Xan over.
        lease.hold(true);
        lease.backdate(Duration::from_secs(70));
        assert!(matches!(crate::claims::acquire(&w1, "xan", 0, &known), crate::claims::Got::TookOver { .. }));
        lease.hold(false);

        // w2 wakes: its next tick does nothing.
        assert_eq!(fence.begin(&lease), Act::Wait, "no command or step for a world whose lease lapsed");
        // Even a save built in a tick the pause cut in two, after Xan paid Yul, is not written.
        h.world.chars[xan as usize].bank -= 600;
        h.world.chars[yul as usize].bank += 600;
        let batch: Vec<_> = ["xan", "yul"].iter().map(|a| (a.to_string(), account_text(&h, &accounts, &owners, &extras, a, "w2"))).collect();
        h.world.chars[xan as usize].bank += 600;
        h.world.chars[yul as usize].bank -= 600;
        assert!(saved(SaveJob { batch, ack: None, hand: None, epoch: Some(fence.epoch()) }).is_empty());
        assert_eq!(refused.recv_timeout(Duration::from_secs(5)).unwrap(), Refused::Lapsed(fence.epoch()));
        assert_eq!((bank("xan"), bank("yul")), (1_000, 0), "nothing of the stale batch reached the disk");

        // The lease is whole again: the held files are read on the claims thread, Xan is lost.
        lease.renew_now();
        lease.settle_now();
        let Act::Verify(epoch) = fence.begin(&lease) else { panic!("asks for a read") };
        let mut claims = crate::claims::Claims::start(w2.clone());
        claims.verify(vec!["xan".into(), "yul".into()], epoch);
        assert!(claims.settle(Duration::from_secs(10)));
        let lost = claims.news().into_iter().find_map(|n| if let crate::claims::News::Verified { epoch: e, lost } = n { Some((e, lost)) } else { None }).unwrap();
        let Verdict::LetGo(gone) = fence.verified(&lease, lost.0, lost.1) else { panic!("plays on") };
        assert_eq!(gone, vec!["xan".to_string()]);
        assert_eq!(let_go(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "xan"), vec![xan], "Xan's player is logged out here");
        assert!(!h.world.chars[xan as usize].online && !owners.of.contains_key(&xan));
        assert_eq!(fence.begin(&lease), Act::Go);

        // Saves go on, without Xan; one that still named him is refused for him and reported.
        let held: Vec<_> = owners.of.values().map(|a| (a.clone(), account_text(&h, &accounts, &owners, &extras, a, "w2"))).collect();
        assert_eq!(held.len(), 1);
        assert_eq!(saved(SaveJob { batch: held, ack: None, hand: None, epoch: Some(fence.epoch()) }), vec!["yul".to_string()]);
        let stale_xan = vec![("xan".to_string(), crate::store::header("w2", 0))];
        assert!(saved(SaveJob { batch: stale_xan, ack: None, hand: None, epoch: Some(fence.epoch()) }).is_empty());
        assert_eq!(refused.recv_timeout(Duration::from_secs(5)).unwrap(), Refused::Lost(vec!["xan".into()]));
        assert_eq!(w1.read("xan").unwrap().holder, "w1");
        assert_eq!(bank("xan") + bank("yul"), 1_000, "the gold is in one place");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_handover_saves_the_other_side_of_a_trade_with_it() {
        let root = std::env::temp_dir().join(format!("lotl-handover-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        // The last timed save: each has 1,000 in the bank.
        for (name, account) in [("Dana", "dana"), ("Erin", "erin")] {
            let s = Saved { name: name.into(), account: account.into(), class: lw_kernel::class::KNIGHT, level: 5, bank: 1_000, ..Saved::default() };
            assert!(store.write(account, &(crate::store::header("w1", 0) + &persist::line(&s))));
            import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, account, store.read(account).unwrap());
        }
        let ch = |a: &str, owners: &Owners| *owners.of.iter().find(|(_, x)| x.as_str() == a).unwrap().0;
        let (dana, erin) = (ch("dana", &owners), ch("erin", &owners));
        // In play, before the next timed save: Erin pays Dana 600.
        h.world.chars[erin as usize].bank -= 600;
        h.world.chars[dana as usize].bank += 600;
        let saver = store.saver();
        let t = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "w1", &saver, None, "dana", "w2").unwrap();
        assert!(t.ack.recv_timeout(Duration::from_secs(10)).unwrap().iter().any(|d| d == "dana"));
        // The server stops now. What is on disk must still add up.
        let bank = |a: &str| store.read(a).unwrap().chars.iter().map(|c| c.bank).sum::<i64>();
        assert_eq!((bank("dana"), bank("erin")), (1_600, 400), "both sides of the trade are on disk");
        assert_eq!(store.read("dana").unwrap().holder, "w2");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// PERSIST-008 (interruption per transaction type): the server can stop between any two
    /// ticks, and what the next start loads is the last timed save, one snapshot of every
    /// account at one tick. So for every tick of a run through each kind of transaction
    /// (Market sell, buy, fill, collect, cancel; bank; a direct trade; loot pickup; a softcore
    /// death; a station upgrade), the snapshot taken there is restored into a fresh world and
    /// must hold exactly the gold the live world held at that tick, every piece of gear once
    /// (no instance id twice), and pass the ledger audit.
    #[test]
    fn a_crash_at_any_tick_restores_a_whole_economy() {
        use lw_kernel::item;
        use lw_kernel::world::Command;
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        for (name, account, bank) in [("Ann", "ann", 5_000_000), ("Bo", "bo", 9_000_000)] {
            let s = Saved { name: name.into(), account: account.into(), class: lw_kernel::class::KNIGHT, level: 10, bank, ..Saved::default() };
            import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, account, crate::store::Account { holder: "w1".into(), daily: 0, kit: false, chars: vec![s] });
        }
        let ch = |a: &str, owners: &Owners| *owners.of.iter().find(|(_, x)| x.as_str() == a).unwrap().0;
        let (a, b) = (ch("ann", &owners), ch("bo", &owners));
        for id in [a, b] {
            h.world.set_online(id, true);
            h.world.chars[id as usize].pos = h.world.town;
            h.world.chars[id as usize].pack = [0; item::PACK_SLOTS];
        }
        h.world.chars[b as usize].pos.x += lw_kernel::fx::tiles(1);
        for _ in 0..3 {
            h.world.admin_give(a, item::def_id(item::weapon(lw_kernel::class::KNIGHT, 4)), 1).unwrap();
        }
        h.world.admin_give(b, item::def_id(item::armor(lw_kernel::class::KNIGHT, 4)), 1).unwrap();
        h.world.step();
        let sword = h.world.chars[a as usize].pack[0];
        let armor = h.world.chars[b as usize].pack[0];
        let code = lw_kernel::town::plain(sword);
        let price = h.world.guide(code).max(1);
        // Pack slot of the first `g` `id` carries (for steps that name a slot).
        fn at(w: &lw_kernel::world::World, id: u32, g: item::Gear) -> u8 {
            w.chars[id as usize].pack.iter().position(|&x| x == g).unwrap_or(0) as u8
        }
        type Step = Box<dyn Fn(&lw_kernel::world::World) -> Vec<(u32, Command)>>;
        let script: Vec<Step> = vec![
            Box::new(move |_| vec![(a, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price })]),
            Box::new(move |_| vec![(b, Command::Offer { slot: 0, code, buy: true, qty: 1, price })]),
            Box::new(|_| vec![]),
            Box::new(move |_| vec![(a, Command::Collect { slot: 0 }), (b, Command::Collect { slot: 0 })]),
            // A doubled collect: nothing more comes out.
            Box::new(move |_| vec![(b, Command::Collect { slot: 0 }), (b, Command::Collect { slot: 0 })]),
            Box::new(move |_| vec![(a, Command::Offer { slot: 1, code: sword, buy: false, qty: 1, price: price * 50 })]),
            Box::new(move |_| vec![(a, Command::AbortOffer { slot: 1 })]),
            Box::new(move |_| vec![(a, Command::Collect { slot: 1 }), (a, Command::Collect { slot: 1 })]),
            Box::new(move |_| vec![(a, Command::BarterAsk { target: b })]),
            Box::new(move |_| vec![(b, Command::BarterAsk { target: a })]),
            Box::new(move |w| vec![(b, Command::BarterOffer { pack: at(w, b, armor) })]),
            Box::new(move |w| vec![(a, Command::BarterOffer { pack: at(w, a, sword) })]),
        ];
        let mut snapshots = 0;
        let mut check_tick = |h: &Harness, accounts: &HashMap<String, u32>, owners: &Owners, extras: &HashMap<u32, String>, what: &str| {
            let mut h2 = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
            let (mut accounts2, mut acks2, mut owners2, mut extras2, mut parked2) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
            for acc in ["ann", "bo"] {
                let text = account_text(h, accounts, owners, extras, acc, "w1");
                import(&mut h2, &mut accounts2, &mut acks2, &mut owners2, &mut extras2, &mut parked2, acc, crate::store::parse(&text));
            }
            h2.world.step();
            h2.world.audit().unwrap_or_else(|e| panic!("{what}: {e}"));
            let restored = h2.world.check_instances().unwrap_or_else(|e| panic!("{what}: {e}"));
            assert!(h2.world.inst.quarantine.iter().all(|q| q.is_empty()), "{what}: a copy was in two places");
            assert_eq!(h2.world.money_supply(), h.world.money_supply(), "{what}: gold");
            let live = h.world.check_instances().unwrap_or_else(|e| panic!("{what}: live {e}"));
            assert_eq!(restored, live, "{what}: pieces of gear");
            snapshots += 1;
        };
        for (n, step) in script.into_iter().enumerate() {
            for (id, c) in step(&h.world) {
                h.world.command(id, c);
            }
            h.world.step();
            check_tick(&h, &accounts, &owners, &extras, &format!("step {n}"));
        }
        // The direct trade: both accept what they saw.
        if let Some(rev) = h.world.barter_of(a).map(|t| t.offer_rev) {
            h.world.command(a, Command::BarterAccept { rev });
            h.world.step();
            check_tick(&h, &accounts, &owners, &extras, "one accepted");
            h.world.command(b, Command::BarterAccept { rev });
            h.world.step();
            check_tick(&h, &accounts, &owners, &extras, "trade done");
        }
        // The bank: at the hideout chest.
        h.world.chars[a as usize].pos = h.world.terrain.chest(0);
        let slot = at(&h.world, a, sword);
        h.world.command(a, Command::Vault { slot: 0, pack: slot, into_bank: true });
        h.world.step();
        check_tick(&h, &accounts, &owners, &extras, "deposit");
        // Each kind of transaction really happened.
        assert!(h.world.chars[b as usize].pack.contains(&sword) || h.world.chars[a as usize].pack.contains(&armor), "the Market sale and the trade went through");
        assert!(h.world.chars[a as usize].pack.contains(&armor), "the direct trade went through");
        assert!(h.world.vaults[a as usize].contains(&sword), "the deposit went through");
        assert!(h.world.chars[a as usize].bank > 5_000_000, "the sale paid");
        // Crafting: Bo upgrades the forge at the anvil, paying materials (burned through the
        // ledger), and the upgrade's timer starts.
        {
            use lw_kernel::config::{ESSENCE, ORE};
            use lw_kernel::workshop as ws;
            for (k, n) in [(ORE, 400u32), (ESSENCE, 200)] {
                let given = h.world.chars[b as usize].give_stock(k, n);
                h.world.ledger.minted[k] += given as u64;
            }
            h.world.step();
            check_tick(&h, &accounts, &owners, &extras, "materials in");
            h.world.chars[b as usize].pos = ws::anvil(&h.world.terrain);
            h.world.command(b, Command::Workshop { op: ws::OP_UPGRADE, a: ws::FORGE, b: 0 });
            h.world.step();
            assert_eq!(h.world.workshop(b).upgrading, Some(ws::FORGE), "the upgrade started");
            check_tick(&h, &accounts, &owners, &extras, "station upgrade paid");
        }
        // A reward: the login calendar pays Bo.
        h.world.today = 20_000;
        assert!(h.world.login_day(b).is_some(), "the calendar paid");
        h.world.step();
        check_tick(&h, &accounts, &owners, &extras, "calendar reward");
        // A mode conversion at the Fatekeeper.
        h.world.chars[b as usize].pos = lw_kernel::town::station_at(h.world.terrain.lobby(), lw_kernel::town::INSURANCE);
        let converted = h.world.switch_mode(b).is_ok();
        h.world.step();
        check_tick(&h, &accounts, &owners, &extras, "mode conversion");
        h.world.chars[b as usize].pos = h.world.town;
        h.world.step();
        // Loot: a bag with coins and gear at Bo's feet, then picked up.
        h.world.restore_bags(b, &[lw_kernel::world::bag_store::SavedBag { secs: 90, items: [item::weapon(lw_kernel::class::KNIGHT, 6), item::coins(40_000), 0, 0, 0, 0, 0, 0], ids: [0; 8] }]);
        h.world.step();
        check_tick(&h, &accounts, &owners, &extras, "bag down");
        let free = h.world.chars[b as usize].pack.iter().position(|&g| g == 0).unwrap() as u8;
        h.world.command(b, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + free });
        h.world.command(b, Command::MoveItem { from: item::AT_BAG + 1, to: item::AT_PACK + free + 1 });
        h.world.step();
        check_tick(&h, &accounts, &owners, &extras, "bag picked up");
        // Equipment swaps: the picked-up weapon onto Bo's hand (the worn one goes to the pack),
        // then the same swap sent twice in one tick, then back. Every tick, each piece once.
        {
            let picked = h.world.chars[b as usize].pack[free as usize];
            assert_ne!(picked, 0, "the bag's weapon is in the pack");
            let worn = h.world.chars[b as usize].equip[0];
            h.world.command(b, Command::MoveItem { from: item::AT_PACK + free, to: item::AT_EQUIP });
            h.world.step();
            assert_eq!(h.world.chars[b as usize].equip[0], picked, "equipped");
            check_tick(&h, &accounts, &owners, &extras, "weapon swapped on");
            h.world.command(b, Command::MoveItem { from: item::AT_PACK + free, to: item::AT_EQUIP });
            h.world.command(b, Command::MoveItem { from: item::AT_PACK + free, to: item::AT_EQUIP });
            h.world.step();
            check_tick(&h, &accounts, &owners, &extras, "a doubled swap");
            let w = &h.world.chars[b as usize];
            assert!(w.equip[0] == picked && w.pack[free as usize] == worn || w.equip[0] == worn && w.pack[free as usize] == picked, "two swaps in a tick are two swaps, nothing more");
            if h.world.chars[b as usize].equip[0] != worn {
                h.world.command(b, Command::MoveItem { from: item::AT_PACK + free, to: item::AT_EQUIP });
                h.world.step();
                check_tick(&h, &accounts, &owners, &extras, "weapon swapped back");
            }
            // The armour Ann got from Bo in the direct trade, onto Ann.
            let slot = at(&h.world, a, armor);
            assert_eq!(h.world.chars[a as usize].pack[slot as usize], armor);
            h.world.command(a, Command::MoveItem { from: item::AT_PACK + slot, to: item::AT_EQUIP + 2 });
            h.world.step();
            assert_eq!(h.world.chars[a as usize].equip[2], armor, "armour worn");
            check_tick(&h, &accounts, &owners, &extras, "armour swapped on");
        }
        // A station upgrade under way, then a softcore death.
        h.world.restore_workshop(a, lw_kernel::workshop::Workshop::load("1,1,1,1,0,600").0, 600);
        h.world.chars[a as usize].soft = true;
        // Out in the realm (no harm comes in town or the hideout).
        h.world.chars[a as usize].pos = h.world.terrain.realm();
        // Past the two untouchable seconds of arriving somewhere new.
        for _ in 0..70 {
            h.world.step();
        }
        h.world.wound(a, 1_000_000);
        h.world.step();
        check_tick(&h, &accounts, &owners, &extras, "softcore death");
        // STAB-006: the server stops in the same tick as the death (the world asked for a save
        // at once, `save_soon`). What loads is the character after the death: the pack it lost
        // does not come back, what it wore stays.
        assert!(!h.world.chars[a as usize].alive(), "still dead when the server stops");
        let lost_before = h.world.chars[a as usize].pack;
        let mut h3 = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
        let (mut accounts3, mut acks3, mut owners3, mut extras3, mut parked3) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        let text = account_text(&h, &accounts, &owners, &extras, "ann", "w1");
        import(&mut h3, &mut accounts3, &mut acks3, &mut owners3, &mut extras3, &mut parked3, "ann", crate::store::parse(&text));
        let a3 = ch("ann", &owners3);
        assert_eq!(h3.world.chars[a3 as usize].pack, lost_before, "the pack as it was after the death");
        assert!(lost_before.iter().all(|&g| g == 0 || item::coins_of(g).is_some()), "the unequipped pack was lost");
        assert_eq!(h3.world.chars[a3 as usize].equip, h.world.chars[a as usize].equip, "worn gear kept");
        assert!(converted, "the conversion went through");
        assert!(snapshots >= 21);
    }

    /// STAB-010: hatch and station timers are saved as wall-clock completion times, so they
    /// run on while the server is down, never longer than they had, and a stale copy an older
    /// build carried through is ignored.
    #[test]
    fn timers_count_wall_clock_time_while_the_server_is_down() {
        assert_eq!(secs_now(Some("1000/600".into()), 600, 500), 500, "100 s of downtime counted");
        assert_eq!(secs_now(Some("1000/600".into()), 600, 2000), 0, "done while the server was down");
        assert_eq!(secs_now(Some("1000/600".into()), 600, -5000), 600, "a clock set back gives no extra time");
        assert_eq!(secs_now(Some("1000/300".into()), 600, 900), 600, "a completion that is not this timer's is ignored");
        assert_eq!(secs_now(None, 420, 900), 420, "an old save keeps its seconds");
        assert_eq!(secs_now(Some("junk".into()), 420, 900), 420);
        // Through a real save: an upgrade with ten minutes left, saved, then read back after
        // the completion time has passed.
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        let s = Saved { name: "Hal".into(), account: "hal".into(), class: lw_kernel::class::KNIGHT, level: 9, ..Saved::default() };
        import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "hal", crate::store::Account { holder: "w1".into(), daily: 0, kit: false, chars: vec![s] });
        let ch = *owners.of.iter().find(|(_, a)| a.as_str() == "hal").unwrap().0;
        let (w, _) = lw_kernel::workshop::Workshop::load("1,1,1,1,0,600");
        h.world.restore_workshop(ch, w, 600);
        let text = account_text(&h, &accounts, &owners, &extras, "hal", "w1");
        assert!(text.contains("\twsdone="), "{text}");
        let now = unix_now();
        let past = text.replace(&format!("wsdone={}/600", now + 600), &format!("wsdone={}/600", now - 1)).replace(&format!("wsdone={}/600", now + 601), &format!("wsdone={}/600", now - 1));
        let mut h2 = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts2, mut acks2, mut owners2, mut extras2, mut parked2) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        import(&mut h2, &mut accounts2, &mut acks2, &mut owners2, &mut extras2, &mut parked2, "hal", crate::store::parse(&past));
        let ch2 = *owners2.of.iter().find(|(_, a)| a.as_str() == "hal").unwrap().0;
        assert_eq!(h2.world.workshop_secs(ch2), 0, "it finished while the server was down");
        h2.world.step();
        assert_eq!(h2.world.workshop(ch2).tiers[0], 2, "and the station is upgraded at once");
        assert!(!extras2.get(&ch2).is_some_and(|e| e.contains("wsdone")), "the field is read, not carried");
    }

    /// D4: a loot bag lying unopened at the timed save comes back after a restart, from the
    /// account's file on disk, waiting for its owner and then at their feet; and a failed
    /// hand-over brings it back too, once.
    #[test]
    fn unopened_loot_bags_survive_a_restart_and_a_failed_handover() {
        let root = std::env::temp_dir().join(format!("lotl-bags-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let cfg = || lw_kernel::config::WorldConfig::for_seats(5, 0);
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut h = Harness::new(cfg(), content.clone(), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        let s = Saved { name: "Gil".into(), account: "gil".into(), class: lw_kernel::class::KNIGHT, level: 9, ..Saved::default() };
        assert!(store.write("gil", &(crate::store::header("w1", 0) + &persist::line(&s))));
        import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "gil", store.read("gil").unwrap());
        let ch = *owners.of.iter().find(|(_, a)| a.as_str() == "gil").unwrap().0;
        let sword = lw_kernel::item::weapon(lw_kernel::class::KNIGHT, 5);
        h.world.restore_bags(ch, &[lw_kernel::world::bag_store::SavedBag { secs: 90, items: [sword, lw_kernel::item::coins(7_000), 0, 0, 0, 0, 0, 0], ids: [0; 8] }]);
        h.world.step();
        let id = h.world.bags[0].tags[0].id;
        assert_ne!(id, 0);
        // The timed save, then the server stops.
        assert!(store.write("gil", &account_text(&h, &accounts, &owners, &extras, "gil", "w1")));
        let mut h2 = Harness::new(cfg(), content.clone(), 0);
        let (mut accounts2, mut acks2, mut owners2, mut extras2, mut parked2) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        import(&mut h2, &mut accounts2, &mut acks2, &mut owners2, &mut extras2, &mut parked2, "gil", store.read("gil").unwrap());
        h2.world.step();
        let ch2 = *owners2.of.iter().find(|(_, a)| a.as_str() == "gil").unwrap().0;
        let mine: Vec<_> = h2.world.bags.iter().filter(|b| b.owner == ch2).collect();
        assert_eq!(mine.len(), 1);
        assert_eq!((mine[0].items[0], mine[0].tags[0].id), (sword, id), "the same copy");
        assert!(!extras2.get(&ch2).is_some_and(|e| e.contains("bags=")), "the field is read, not carried as unknown");
        h2.world.audit().unwrap();
        h2.world.check_instances().unwrap();
        assert_eq!(h2.world.money_supply(), 7_000);
        // A hand-over the disk refuses puts it back as it left: one bag, not two, none lost.
        let saver = crate::store::Store::new(&root, "w1").saver();
        let blocker = root.join("characters").join("gil.tmp");
        std::fs::create_dir_all(&blocker).unwrap();
        let t = handover_start(&mut h2, &mut accounts2, &mut owners2, &mut extras2, &mut parked2, "w1", &saver, None, "gil", "w2").unwrap();
        assert!(h2.world.bags.iter().all(|b| b.owner != ch2), "out of this world while it travels");
        assert!(!t.ack.recv_timeout(Duration::from_secs(10)).unwrap().iter().any(|d| d == "gil"));
        handover_undo(&mut h2, &mut accounts2, &mut acks2, &mut owners2, &mut extras2, &mut parked2, "w1", "gil", t);
        h2.world.step();
        assert_eq!(h2.world.bags.iter().filter(|b| b.items[0] == sword).count(), 1, "back once");
        h2.world.audit().unwrap();
        h2.world.check_instances().unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Phase A (S57): a hand-over the disk refuses (here a folder where its temporary file
    /// goes) puts the account back here as it left, with what it carried, and the file still
    /// names this world with the last save: nothing in two places, nothing lost. The next try
    /// goes through, once.
    #[test]
    fn an_interrupted_handover_keeps_the_account_whole() {
        let root = std::env::temp_dir().join(format!("lotl-handover-fail-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        let s = Saved { name: "Fay".into(), account: "fay".into(), class: lw_kernel::class::KNIGHT, level: 6, bank: 1_000, ..Saved::default() };
        assert!(store.write("fay", &(crate::store::header("w1", 0) + &persist::line(&s))));
        import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "fay", store.read("fay").unwrap());
        let ch = *owners.of.iter().find(|(_, a)| a.as_str() == "fay").unwrap().0;
        // Played since the last save.
        h.world.chars[ch as usize].bank += 234;
        let saver = store.saver();
        let blocker = root.join("characters").join("fay.tmp");
        std::fs::create_dir_all(&blocker).unwrap();
        let t = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "w1", &saver, None, "fay", "w2").unwrap();
        // Out of the world while the write is under way: nothing can change it meanwhile.
        assert!(!holds(&owners, "fay"));
        let done = t.ack.recv_timeout(Duration::from_secs(10)).unwrap();
        assert!(!done.iter().any(|d| d == "fay"), "the write was refused");
        handover_undo(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "w1", "fay", t);
        let ch = *owners.of.iter().find(|(_, a)| a.as_str() == "fay").expect("back here").0;
        assert_eq!(h.world.chars[ch as usize].bank, 1_234, "what it carried came back");
        let a = store.read("fay").unwrap();
        assert_eq!((a.holder.as_str(), a.chars.len()), ("w1", 1), "the file is this world's, as last saved");
        assert_eq!(owners.of.values().filter(|a| a.as_str() == "fay").count(), 1, "one copy here");
        // The disk is fine again: the next hand-over goes through, and leaves nothing here.
        std::fs::remove_dir_all(&blocker).unwrap();
        let t = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "w1", &saver, None, "fay", "w2").unwrap();
        assert!(t.ack.recv_timeout(Duration::from_secs(10)).unwrap().iter().any(|d| d == "fay"));
        let a = store.read("fay").unwrap();
        assert_eq!((a.holder.as_str(), a.chars.iter().map(|c| c.bank).sum::<i64>()), ("w2", 1_234));
        assert!(!holds(&owners, "fay"));
        let _ = std::fs::remove_dir_all(&root);
    }

    /// Phase A (S57): the server stops while a hand-over is with the saver and before it is
    /// written: the file still names this world with the last save, so the account loads here
    /// at the next start and the other world never takes it. A hand-over the saver finds is no
    /// longer this world's is not written at all.
    #[test]
    fn a_handover_cut_short_leaves_the_last_save_in_one_place() {
        let root = std::env::temp_dir().join(format!("lotl-handover-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        let s = Saved { name: "Gil".into(), account: "gil".into(), class: lw_kernel::class::KNIGHT, level: 3, bank: 500, ..Saved::default() };
        assert!(store.write("gil", &(crate::store::header("w1", 0) + &persist::line(&s))));
        import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "gil", store.read("gil").unwrap());
        // A saver that never runs: the process stops before it writes.
        let (dead, _never) = std::sync::mpsc::channel::<crate::store::SaveJob>();
        let t = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "w1", &dead, None, "gil", "w2").unwrap();
        drop(t);
        drop(_never);
        let a = store.read("gil").unwrap();
        assert_eq!((a.holder.as_str(), a.chars.iter().map(|c| c.bank).sum::<i64>()), ("w1", 500));
        assert!(store.held(|w| w == "w1").iter().any(|(acc, _)| acc == "gil"), "loaded here at the next start");
        // Another world took it meanwhile (it went stale): the saver does not write over it.
        assert!(store.write("gil", &(crate::store::header("w3", 0) + &persist::line(&s))));
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), std::sync::Arc::new(lw_kernel::content::Content::shipped()), 0);
        let (mut accounts, mut owners, mut extras, mut parked) = (HashMap::new(), Owners::default(), HashMap::new(), HashMap::new());
        let saver = store.saver();
        let t = handover_start(&mut h, &mut accounts, &mut owners, &mut extras, &mut parked, "w1", &saver, None, "gil", "w2").unwrap();
        assert!(!t.ack.recv_timeout(Duration::from_secs(10)).unwrap().iter().any(|d| d == "gil"));
        assert_eq!(store.read("gil").unwrap().holder, "w3");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// S47: the mode conversion's dated history is saved with the character (`modes=`) and
    /// comes back on the next load; saves from before it (a converted character, `soft=2`, and
    /// a Permadeath one) load as they were, with no history.
    #[test]
    fn a_conversion_history_is_saved_and_old_saves_load_without_one() {
        let root = std::env::temp_dir().join(format!("lotl-modes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let store = crate::store::Store::new(&root, "w1");
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let fresh = || Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
        let load = |h: &mut Harness| {
            let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
            import(h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, "gale", store.read("gale").unwrap());
            let of = |class: u8| *accounts.get(&account_key("Gale", class)).unwrap();
            (of(lw_kernel::class::KNIGHT), of(lw_kernel::class::ARCHER), extras)
        };
        // As saved before S47.
        let old = Saved { name: "Gale".into(), account: "gale".into(), class: lw_kernel::class::KNIGHT, level: 9, extra: "\tsoft=2".into(), ..Saved::default() };
        let perma = Saved { name: "Gale".into(), account: "gale".into(), class: lw_kernel::class::ARCHER, level: 4, ..Saved::default() };
        assert!(store.write("gale", &(crate::store::header("w1", 0) + &persist::line(&old) + &persist::line(&perma))));
        let mut h = fresh();
        let (knight, archer, extras) = load(&mut h);
        let c = |h: &Harness, ch: u32| (h.world.chars[ch as usize].soft, h.world.chars[ch as usize].converted, h.world.mode_history(ch).to_vec());
        assert_eq!(c(&h, knight), (true, true, vec![]), "converted before histories: still converted, no entry");
        assert_eq!(c(&h, archer), (false, false, vec![]));
        // The Archer converts at the Fatekeeper, and both are saved and loaded again.
        h.world.today = 20_437;
        h.world.chars[archer as usize].pos = lw_kernel::town::station_at(h.world.terrain.lobby(), lw_kernel::town::INSURANCE);
        let m = h.world.switch_mode(archer).expect("by the Fatekeeper");
        let text = crate::store::header("w1", 0) + &save_line(&h, knight, "Gale", "gale", &extras) + &save_line(&h, archer, "Gale", "gale", &extras);
        assert!(text.contains(&format!("\tmodes={}", m.save())) && text.matches("modes=").count() == 1);
        assert!(store.write("gale", &text));
        let mut h = fresh();
        let (knight, archer, _) = load(&mut h);
        assert_eq!(c(&h, knight), (true, true, vec![]));
        assert_eq!(c(&h, archer), (true, true, vec![m]), "the dated entry came back");
        assert_eq!((m.day, m.from, m.to), (20_437, lw_kernel::world::modes::PERMADEATH, lw_kernel::world::modes::SOFTCORE));
        let _ = std::fs::remove_dir_all(&root);
    }
}

/// Tick times since the server started, and what the process has used, for load tests
/// (`bots`): two readings taken apart give exact figures for the time between them.
#[derive(Default)]
struct RunStats {
    hist: Vec<u64>,
    ticks: u64,
    sum_ms: f64,
    max_ms: f64,
    late: u64,
}

impl RunStats {
    const BUCKETS: usize = 401;

    fn add(&mut self, ms: f64, budget: f64) {
        if self.hist.is_empty() {
            self.hist = vec![0; Self::BUCKETS];
        }
        self.hist[((ms * 4.0) as usize).min(Self::BUCKETS - 1)] += 1;
        self.ticks += 1;
        self.sum_ms += ms;
        self.max_ms = self.max_ms.max(ms);
        self.late += (ms > budget) as u64;
    }

    fn json(&self, out_bytes: u64, in_bytes: u64) -> String {
        // Resident memory and processor time, where the system tells (Linux): 0 elsewhere.
        let page_kb = 4;
        let rss_kb = std::fs::read_to_string("/proc/self/statm").ok().and_then(|s| s.split_whitespace().nth(1)?.parse::<u64>().ok()).map_or(0, |p| p * page_kb);
        let cpu_ms = std::fs::read_to_string("/proc/self/stat")
            .ok()
            .and_then(|s| {
                let rest = s.rsplit_once(')')?.1;
                let f: Vec<&str> = rest.split_whitespace().collect();
                Some((f.get(11)?.parse::<u64>().ok()? + f.get(12)?.parse::<u64>().ok()?) * 10)
            })
            .unwrap_or(0);
        let hist: Vec<String> = self.hist.iter().map(|n| n.to_string()).collect();
        format!(
            "{{\"ticks\":{},\"sumMs\":{:.3},\"maxMs\":{:.3},\"late\":{},\"outBytes\":{},\"inBytes\":{},\"rssKB\":{},\"cpuMs\":{},\"hist\":[{}]}}",
            self.ticks,
            self.sum_ms,
            self.max_ms,
            self.late,
            out_bytes,
            in_bytes,
            rss_kb,
            cpu_ms,
            hist.join(",")
        )
    }
}

/// Stream A batch 5 (2026-12-16, Austin's milestone list): equipment swaps under every kind of
/// interruption, item identity through every storage and transaction path, and repeated
/// crashes during recovery. Each check restores the save text of the moment into a fresh world
/// (the crash) and compares it with the live one: gold, every piece of gear by instance id,
/// the ledger audit, and nothing in quarantine.
#[cfg(test)]
mod interruption_tests {
    use super::*;
    use crate::persist::Saved;
    use lw_kernel::item::{self, Gear};
    use lw_kernel::world::Command;
    use std::sync::Arc;

    /// A world with its server-side books, as `game.rs` keeps them.
    struct Sim {
        h: Harness,
        accounts: HashMap<String, u32>,
        acks: Vec<(u16, u8)>,
        owners: Owners,
        extras: HashMap<u32, String>,
        parked: HashMap<String, u32>,
    }

    const ACCOUNTS: [&str; 2] = ["ann", "bo"];

    impl Sim {
        fn empty(content: &Arc<lw_kernel::content::Content>) -> Sim {
            Sim { h: Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0), accounts: HashMap::new(), acks: Vec::new(), owners: Owners::default(), extras: HashMap::new(), parked: HashMap::new() }
        }
        fn new(content: &Arc<lw_kernel::content::Content>) -> Sim {
            let mut s = Sim::empty(content);
            for (name, account, bank) in [("Ann", "ann", 5_000_000), ("Bo", "bo", 9_000_000)] {
                let saved = Saved { name: name.into(), account: account.into(), class: lw_kernel::class::KNIGHT, level: 10, bank, ..Saved::default() };
                s.load(account, crate::store::Account { holder: "w1".into(), daily: 0, kit: false, chars: vec![saved] });
            }
            for a in ACCOUNTS {
                let id = s.ch(a);
                s.h.world.set_online(id, true);
                s.h.world.chars[id as usize].pos = s.h.world.town;
                s.h.world.chars[id as usize].pack = [0; item::PACK_SLOTS];
            }
            let b = s.ch("bo");
            s.h.world.chars[b as usize].pos.x += lw_kernel::fx::tiles(1);
            s.h.world.step();
            s
        }
        fn load(&mut self, account: &str, a: crate::store::Account) {
            import(&mut self.h, &mut self.accounts, &mut self.acks, &mut self.owners, &mut self.extras, &mut self.parked, account, a);
        }
        fn ch(&self, account: &str) -> u32 {
            *self.owners.of.iter().find(|(_, x)| x.as_str() == account).unwrap().0
        }
        /// What a crash now leaves on disk: every account's save text.
        fn snapshot(&self) -> Vec<(String, String)> {
            ACCOUNTS.iter().map(|a| (a.to_string(), account_text(&self.h, &self.accounts, &self.owners, &self.extras, a, "w1"))).collect()
        }
        /// A fresh start from that text, one tick in.
        fn restart(content: &Arc<lw_kernel::content::Content>, snap: &[(String, String)]) -> Sim {
            let mut s = Sim::empty(content);
            for (a, text) in snap {
                s.load(a, crate::store::parse(text));
            }
            for a in ACCOUNTS {
                let id = s.ch(a);
                s.h.world.set_online(id, true);
            }
            s.h.world.step();
            s
        }
        /// Every piece of gear an account owns, wherever it is (worn, pack, bank, its loot
        /// bags), by instance id; and how many pieces have none.
        fn identity(&self, account: &str) -> (Vec<(u64, Gear)>, usize) {
            let w = &self.h.world;
            let id = self.ch(account);
            let c = &w.chars[id as usize];
            let (held, vault) = w.instances_of(id);
            let mut out = Vec::new();
            let mut bare = 0;
            let mut put = |g: Gear, i: u64| {
                if item::item(g).is_some_and(|it| it.slot <= item::RING) && item::coins_of(g).is_none() {
                    if i == 0 {
                        bare += 1;
                    } else {
                        out.push((i, g));
                    }
                }
            };
            for (k, g) in c.equip.iter().chain(&c.pack).enumerate() {
                put(*g, held.get(k).copied().unwrap_or(0));
            }
            for (k, g) in w.vaults[id as usize].iter().enumerate() {
                put(*g, vault.get(k).copied().unwrap_or(0));
            }
            for b in w.saved_bags(id) {
                for k in 0..b.items.len() {
                    put(b.items[k], b.ids[k]);
                }
            }
            out.sort();
            (out, bare)
        }
        /// The crash check: the save text of now, restored, holds what the live world holds.
        fn check(&self, content: &Arc<lw_kernel::content::Content>, what: &str) -> Sim {
            let r = Sim::restart(content, &self.snapshot());
            r.h.world.audit().unwrap_or_else(|e| panic!("{what}: {e}"));
            r.h.world.check_instances().unwrap_or_else(|e| panic!("{what}: {e}"));
            self.h.world.check_instances().unwrap_or_else(|e| panic!("{what}: live {e}"));
            assert!(r.h.world.inst.quarantine.iter().all(|q| q.is_empty()), "{what}: a copy was in two places");
            assert!(self.h.world.inst.quarantine.iter().all(|q| q.is_empty()), "{what}: live quarantine");
            assert_eq!(r.h.world.money_supply(), self.h.world.money_supply(), "{what}: gold");
            for a in ACCOUNTS {
                let (live, bare) = self.identity(a);
                assert_eq!(bare, 0, "{what}: {a} holds gear with no id");
                assert_eq!(r.identity(a), (live, 0), "{what}: {a}'s gear, copy by copy");
            }
            r
        }
        fn give(&mut self, account: &str, g: Gear) {
            let id = self.ch(account);
            self.h.world.admin_give(id, item::def_id(g), 1).unwrap();
        }
        fn run(&mut self, cmds: Vec<(u32, Command)>) {
            for (id, c) in cmds {
                self.h.world.command(id, c);
            }
            self.h.world.step();
        }
        /// Every gear id held anywhere in the world, each once.
        fn all_ids(&self) -> Vec<u64> {
            let mut v: Vec<u64> = ACCOUNTS.iter().flat_map(|a| self.identity(a).0.into_iter().map(|x| x.0)).collect();
            let n = v.len();
            v.sort();
            v.dedup();
            assert_eq!(v.len(), n, "an id held twice");
            v
        }
    }

    fn content() -> Arc<lw_kernel::content::Content> {
        Arc::new(lw_kernel::content::Content::shipped())
    }

    /// PERSIST-009 (equipment swapping): with a full pack, swaps sent together with a Market
    /// listing, a direct-trade offer, a bank deposit, a pickup, a disconnect and a death, each
    /// in the same tick, and the server stopping after every tick.
    #[test]
    fn equipment_swaps_survive_concurrent_operations_full_packs_death_and_disconnects() {
        use lw_kernel::class::KNIGHT;
        let content = content();
        let mut s = Sim::new(&content);
        let (a, b) = (s.ch("ann"), s.ch("bo"));
        // A full pack: twenty pieces Ann can wear.
        for t in 0..10 {
            s.give("ann", item::weapon(KNIGHT, t));
            s.give("ann", item::armor(KNIGHT, t));
        }
        s.h.world.step();
        assert!(s.h.world.chars[a as usize].pack.iter().all(|&g| g != 0), "the pack is full");
        let total = s.all_ids().len();
        s.check(&content, "full pack");
        let pack = |s: &Sim, k: usize| s.h.world.chars[a as usize].pack[k];
        let p = |k: u8| item::AT_PACK + k;

        // 1. A swap with a full pack: the worn weapon takes the pack slot.
        let (worn, held) = (s.h.world.chars[a as usize].equip[0], pack(&s, 4));
        s.run(vec![(a, Command::MoveItem { from: p(4), to: item::AT_EQUIP })]);
        assert_eq!((s.h.world.chars[a as usize].equip[0], pack(&s, 4)), (held, worn), "swapped");
        s.check(&content, "full-pack swap");
        // 2. The swap and its reverse in one tick.
        s.run(vec![(a, Command::MoveItem { from: p(4), to: item::AT_EQUIP }), (a, Command::MoveItem { from: item::AT_EQUIP, to: p(4) })]);
        s.check(&content, "swap and reverse in one tick");
        // 3. A swap and a Market listing of the same slot, both orders.
        for (n, swap_first) in [(0u8, true), (1, false)] {
            let k = 6 + n;
            let g = pack(&s, k as usize);
            let price = s.h.world.guide(lw_kernel::town::plain(g)).max(1);
            let swap = (a, Command::MoveItem { from: p(k), to: item::AT_EQUIP });
            let list = (a, Command::Offer { slot: n, code: g, buy: false, qty: 1, price: price * 100 });
            s.run(if swap_first { vec![swap, list] } else { vec![list, swap] });
            s.check(&content, &format!("swap and Market listing, swap first: {swap_first}"));
            s.run(vec![(a, Command::AbortOffer { slot: n })]);
            s.run(vec![(a, Command::Collect { slot: n })]);
            s.check(&content, "listing taken back");
        }
        // 4. A direct trade: the offered slot is swapped onto Ann in the same tick, then both
        //    accept what they saw.
        s.run(vec![(a, Command::BarterAsk { target: b })]);
        s.run(vec![(b, Command::BarterAsk { target: a })]);
        let k = (0..item::PACK_SLOTS).find(|&k| item::item(pack(&s, k)).is_some_and(|it| it.slot == item::WEAPON)).unwrap() as u8;
        s.run(vec![(a, Command::BarterOffer { pack: k }), (a, Command::MoveItem { from: p(k), to: item::AT_EQUIP })]);
        s.check(&content, "trade offer and swap in one tick");
        if let Some(rev) = s.h.world.barter_of(a).map(|t| t.offer_rev) {
            s.run(vec![(a, Command::BarterAccept { rev }), (b, Command::BarterAccept { rev })]);
            s.check(&content, "trade accepted after a swap");
        }
        // 5. At the bank: a deposit and a swap of the same slot; then wearing straight from the
        //    bank while the pack is full.
        s.h.world.chars[a as usize].pos = s.h.world.terrain.chest(0);
        let k = (0..item::PACK_SLOTS).find(|&k| item::item(pack(&s, k)).is_some_and(|it| it.slot == item::ARMOR)).unwrap() as u8;
        s.run(vec![(a, Command::Vault { slot: 0, pack: k, into_bank: true }), (a, Command::MoveItem { from: p(k), to: item::AT_EQUIP + 2 })]);
        s.check(&content, "deposit and swap in one tick");
        if s.h.world.vaults[a as usize].first().is_some_and(|&g| g != 0) {
            s.run(vec![(a, Command::VaultWear { slot: 0, worn: 2 }), (a, Command::VaultWear { slot: 0, worn: 2 })]);
            s.check(&content, "wear from the bank, twice in one tick");
        }
        // 6. A loot bag at Ann's feet while the pack is full: pick up onto a full pack slot and
        //    swap the picked piece on, in one tick.
        s.h.world.chars[a as usize].pos = s.h.world.town;
        s.h.world.step();
        s.h.world.restore_bags(a, &[lw_kernel::world::bag_store::SavedBag { secs: 90, items: [item::weapon(KNIGHT, 3), 0, 0, 0, 0, 0, 0, 0], ids: [0; 8] }]);
        s.h.world.step();
        s.check(&content, "bag down by a full pack");
        let full = s.h.world.chars[a as usize].pack.iter().all(|&g| g != 0);
        s.run(vec![(a, Command::MoveItem { from: item::AT_BAG, to: p(0) }), (a, Command::MoveItem { from: p(0), to: item::AT_EQUIP })]);
        s.check(&content, &format!("pickup onto a full pack ({full}) and swap"));
        // 7. A disconnect in the tick of a swap: the command is in, then the connection goes.
        s.h.world.command(a, Command::MoveItem { from: p(1), to: item::AT_EQUIP });
        s.h.world.set_online(a, false);
        s.h.world.step();
        s.check(&content, "swap then disconnect");
        s.h.world.set_online(a, true);
        s.h.world.chars[a as usize].pos = s.h.world.town;
        s.h.world.step();
        s.check(&content, "back after the disconnect");
        // 8. A softcore death in the tick of a swap, out in the realm.
        s.h.world.chars[a as usize].soft = true;
        s.h.world.chars[a as usize].pos = s.h.world.terrain.realm();
        for _ in 0..70 {
            s.h.world.step();
        }
        let before = s.all_ids().len();
        s.h.world.command(a, Command::MoveItem { from: p(2), to: item::AT_EQUIP });
        s.h.world.wound(a, 1_000_000);
        s.h.world.step();
        assert!(!s.h.world.chars[a as usize].alive(), "died");
        let r = s.check(&content, "swap and death in one tick");
        let worn: Vec<Gear> = s.h.world.chars[a as usize].equip.to_vec();
        assert_eq!(r.h.world.chars[r.ch("ann") as usize].equip.to_vec(), worn, "worn gear kept through the crash");
        assert!(s.all_ids().len() <= before, "a death makes no gear");
        assert!(total > 0);
    }

    /// PERSIST-008 (identity): one piece followed through every path, its id the same after
    /// each one and after a crash there: worn, pack, bank, back, a direct trade, a loot bag
    /// (dropped by the world with an id, picked up), and a hand-over to another world. The
    /// Market is the one path that ends a copy's identity by design (listings stack): a bought
    /// piece carries a new id, minted once.
    #[test]
    fn a_piece_keeps_its_instance_id_through_every_storage_and_trade_path() {
        use lw_kernel::class::KNIGHT;
        let content = content();
        let mut s = Sim::new(&content);
        let (a, b) = (s.ch("ann"), s.ch("bo"));
        s.give("ann", item::weapon(KNIGHT, 5));
        s.h.world.step();
        let g = s.h.world.chars[a as usize].pack[0];
        let id = s.h.world.instance_at(a, item::AT_PACK);
        assert_ne!(id, 0, "minted on arrival");
        let follow = |s: &Sim, what: &str| {
            let owner = ACCOUNTS.iter().find(|acc| s.identity(acc).0.contains(&(id, g))).unwrap_or_else(|| panic!("{what}: the copy lost its id"));
            let r = s.check(&content, what);
            assert!(r.identity(owner).0.contains(&(id, g)), "{what}: the id after a crash");
        };
        follow(&s, "pack");
        s.run(vec![(a, Command::MoveItem { from: item::AT_PACK, to: item::AT_EQUIP })]);
        assert_eq!(s.h.world.instance_at(a, item::AT_EQUIP), id);
        follow(&s, "worn");
        s.run(vec![(a, Command::MoveItem { from: item::AT_EQUIP, to: item::AT_PACK })]);
        follow(&s, "pack again");
        s.h.world.chars[a as usize].pos = s.h.world.terrain.chest(0);
        s.run(vec![(a, Command::Vault { slot: 0, pack: 0, into_bank: true })]);
        assert_eq!(s.h.world.vaults[a as usize][0], g);
        follow(&s, "bank");
        s.run(vec![(a, Command::VaultWear { slot: 0, worn: 0 })]);
        assert_eq!(s.h.world.chars[a as usize].equip[0], g, "worn from the bank");
        follow(&s, "worn from the bank");
        s.run(vec![(a, Command::VaultWear { slot: 0, worn: 0 })]);
        s.run(vec![(a, Command::Vault { slot: 0, pack: 0, into_bank: false })]);
        assert_eq!(s.h.world.chars[a as usize].pack[0], g, "out of the bank");
        follow(&s, "out of the bank");
        // A direct trade to Bo.
        s.h.world.chars[a as usize].pos = s.h.world.town;
        s.h.world.step();
        s.run(vec![(a, Command::BarterAsk { target: b })]);
        s.run(vec![(b, Command::BarterAsk { target: a })]);
        s.run(vec![(a, Command::BarterOffer { pack: 0 })]);
        let rev = s.h.world.barter_of(a).map(|t| t.offer_rev).expect("a trade");
        s.run(vec![(a, Command::BarterAccept { rev }), (b, Command::BarterAccept { rev })]);
        assert!(s.h.world.chars[b as usize].pack.contains(&g), "traded");
        follow(&s, "traded to Bo");
        // Dropped into a loot bag at Bo's feet (saved with the id), the server restarts, and it is
        // picked up again: the last piece out of a bag (the bag goes with it) keeps its id.
        let k = s.h.world.chars[b as usize].pack.iter().position(|&x| x == g).unwrap() as u8;
        s.run(vec![(b, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + k })]);
        assert!(s.h.world.bags.iter().any(|x| x.owner == b && x.items[0] == g), "dropped into a bag");
        follow(&s, "in a loot bag");
        let mut r = Sim::restart(&content, &s.snapshot());
        let rb = r.ch("bo");
        assert!(r.identity("bo").0.contains(&(id, g)), "the bag's id after a restart");
        r.run(vec![(rb, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + k })]);
        assert_eq!(r.h.world.instance_at(rb, item::AT_PACK + k), id, "picked up after the restart, same copy");
        s.run(vec![(b, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + k })]);
        assert_eq!(s.h.world.instance_at(b, item::AT_PACK + k), id, "picked up, same copy");
        follow(&s, "picked up");
        // Hand-over: the account's text read by another world.
        let snap = s.snapshot();
        let other = Sim::restart(&content, &snap);
        assert!(other.identity("bo").0.contains(&(id, g)), "the id on the other world");
        // The Market: listed, the copy's identity ends; the buyer's piece is new, once.
        let price = s.h.world.guide(lw_kernel::town::plain(g)).max(1);
        s.run(vec![(b, Command::Offer { slot: 0, code: g, buy: false, qty: 1, price })]);
        assert!(!s.h.world.holds_instance(id), "listed: the copy is the Market's");
        follow_none(&s, &content, id);
        s.run(vec![(a, Command::Offer { slot: 0, code: lw_kernel::town::plain(g), buy: true, qty: 1, price })]);
        s.run(vec![(a, Command::Collect { slot: 0 }), (b, Command::Collect { slot: 0 })]);
        let ids = s.all_ids();
        assert!(!ids.contains(&id), "the old id does not come back");
        s.check(&content, "bought on the Market");
    }

    /// The protocol 127 Market history message: each side of a fill hears of it, with its own
    /// side, and the time on the server's clock; asking again resends it.
    #[test]
    fn each_side_of_a_fill_gets_its_market_history() {
        use lw_kernel::class::KNIGHT;
        let content = content();
        let mut s = Sim::new(&content);
        let (a, b) = (s.ch("ann"), s.ch("bo"));
        s.give("ann", item::weapon(KNIGHT, 4));
        s.h.world.step();
        let sword = s.h.world.chars[a as usize].pack[0];
        let code = lw_kernel::town::plain(sword);
        let price = s.h.world.guide(code).max(1);
        let f0 = crate::petframe::build(&s.h.world);
        assert!(f0.history(a).is_none(), "no history before any fill");
        s.run(vec![(a, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price })]);
        s.run(vec![(b, Command::Offer { slot: 0, code, buy: true, qty: 1, price })]);
        let f = crate::petframe::build(&s.h.world);
        let now = unix_now();
        for (id, buy) in [(a, false), (b, true)] {
            let (rev, bytes) = f.history(id).expect("sent after the fill");
            let h = lw_protocol::MarketHistory::decode(bytes).unwrap();
            assert_eq!(h.fills.len(), 1);
            let x = h.fills[0];
            assert_eq!((x.code, x.qty, x.price as i64, x.buy), (code, 1, price, buy));
            assert!((x.unix as i64 - now).abs() <= 2, "stamped with the server's clock");
            act(&mut s.h, id, ACT_MARKET_HISTORY, 0, 0);
            let again = crate::petframe::build(&s.h.world);
            assert_ne!(again.history(id).unwrap().0, rev, "opening the Market sends it again");
        }
    }

    /// MON-007 bug (Austin 2026-12-19 00:33 UTC): clicking a reward chest slot or Take all did
    /// nothing because the server dropped journey actions past `OP_PASS_BUY`. Through the real
    /// action path: one slot, then the rest, into the pack.
    #[test]
    fn reward_chest_take_goes_through_the_action_path() {
        use lw_kernel::journey as jn;
        let content = content();
        let mut s = Sim::new(&content);
        let a = s.ch("ann");
        s.h.world.step();
        let mut j = s.h.world.journey(a);
        assert!(jn::chest_add(&mut j.chest, item::key(0), 1) && jn::chest_add(&mut j.chest, item::consumable(2), 2));
        s.h.world.restore_journey(a, j);
        s.h.world.chars[a as usize].pos = jn::reward_chest(&s.h.world.terrain);
        let before = s.h.world.chars[a as usize].pack.iter().filter(|&&g| g != 0).count();
        act(&mut s.h, a, ACT_JOURNEY + jn::OP_CHEST_TAKE, 0, 0);
        s.h.world.step();
        assert_eq!(s.h.world.journey(a).chest.iter().filter(|c| c.count > 0).count(), 1, "the key came out");
        act(&mut s.h, a, ACT_JOURNEY + jn::OP_CHEST_TAKE, 255, 0);
        s.h.world.step();
        assert!(s.h.world.journey(a).chest.iter().all(|c| c.count == 0), "Take all emptied it");
        assert!(s.h.world.chars[a as usize].pack.iter().filter(|&&g| g != 0).count() > before);
    }

    /// Austin 2026-12-19: the bank grows to 420 slots (the last step is four), a saved bank
    /// keeps its size, and slots past 255 work through the real request path (their high byte
    /// rides in the request's price field).
    #[test]
    fn the_bank_grows_to_420_and_its_high_slots_work() {
        use lw_kernel::town;
        let content = content();
        let mut s = Sim::new(&content);
        let a = s.ch("ann");
        s.h.world.step();
        s.h.world.chars[a as usize].pos = s.h.world.terrain.chest(0);
        // A bank of 416 (saved like that): one upgrade left, of four slots.
        s.h.world.restore_trade(a, &vec![0; 416], &[]);
        assert_eq!(s.h.world.vaults[a as usize].len(), 416);
        let had = s.h.world.chars[a as usize].bank;
        s.h.world.chars[a as usize].bank += 3 * town::VAULT_UPGRADE_PRICE;
        s.h.world.ledger.gold_minted += 3 * town::VAULT_UPGRADE_PRICE;
        trade(&mut s.h, a, TradeReq { op: TR_VAULT_UPGRADE, ..TradeReq::default() });
        s.h.world.step();
        assert_eq!(s.h.world.vaults[a as usize].len(), town::VAULT_MAX);
        trade(&mut s.h, a, TradeReq { op: TR_VAULT_UPGRADE, ..TradeReq::default() });
        s.h.world.step();
        assert_eq!(s.h.world.vaults[a as usize].len(), town::VAULT_MAX, "no further");
        assert_eq!(s.h.world.chars[a as usize].bank, had + 2 * town::VAULT_UPGRADE_PRICE);
        // Into slot 400, over to 419, and out again.
        s.give("ann", item::weapon(lw_kernel::class::KNIGHT, 3));
        s.h.world.step();
        let k = s.h.world.chars[a as usize].pack.iter().position(|&g| item::item(g).is_some_and(|it| it.slot == item::WEAPON) && g != s.h.world.chars[a as usize].equip[0]).unwrap();
        let sword = s.h.world.chars[a as usize].pack[k];
        trade(&mut s.h, a, TradeReq { qty: 1, ..TradeReq::bank(TR_VAULT, 400, k as u16) });
        s.h.world.step();
        assert_eq!(s.h.world.vaults[a as usize][400], sword);
        trade(&mut s.h, a, TradeReq::bank(TR_VAULT_SWAP, 400, 419));
        s.h.world.step();
        assert_eq!((s.h.world.vaults[a as usize][400], s.h.world.vaults[a as usize][419]), (0, sword));
        trade(&mut s.h, a, TradeReq::bank(TR_VAULT, 419, 255));
        s.h.world.step();
        assert_eq!(s.h.world.vaults[a as usize][419], 0);
        assert!(s.h.world.chars[a as usize].pack.contains(&sword));
        // The trade state carries all 420.
        let mut t = crate::frame::Tracker::default();
        let recent: [Vec<lw_kernel::world::Volley>; crate::frame::VOLLEY_TICKS] = Default::default();
        let f = t.build(&s.h.world, &[], &recent);
        let st = TradeState::decode(f.trade(a).unwrap().1).unwrap();
        assert_eq!(st.vault.len(), town::VAULT_MAX);
        s.h.world.audit().expect("ledger");
    }

    /// STAB-006 (permadeath): the server stops in the tick of a permadeath death. What loads is
    /// the death, not the character before it: it does not come back alive with its gear, no
    /// gear id or gold appears twice, and the ledger balances.
    #[test]
    fn a_permadeath_in_the_tick_the_server_stops_stays_a_death() {
        use lw_kernel::class::KNIGHT;
        let content = content();
        let mut s = Sim::new(&content);
        let a = s.ch("ann");
        s.give("ann", item::weapon(KNIGHT, 5));
        s.h.world.step();
        s.run(vec![(a, Command::MoveItem { from: item::AT_PACK, to: item::AT_EQUIP })]);
        let worn = s.h.world.chars[a as usize].equip[0];
        let worn_id = s.h.world.instance_at(a, item::AT_EQUIP);
        s.h.world.chars[a as usize].soft = false;
        s.h.world.chars[a as usize].pos = s.h.world.terrain.realm();
        for _ in 0..70 {
            s.h.world.step();
        }
        s.h.world.wound(a, 1_000_000);
        s.h.world.step();
        assert!(!s.h.world.chars[a as usize].alive(), "died");
        let snap = s.snapshot();
        let r = Sim::restart(&content, &snap);
        r.h.world.audit().unwrap();
        r.h.world.check_instances().unwrap();
        assert!(r.h.world.inst.quarantine.iter().all(|q| q.is_empty()));
        assert_eq!(r.h.world.money_supply(), s.h.world.money_supply(), "gold");
        // Whatever loads for Ann, it is not the living character in its gear.
        let back = r.owners.of.iter().find(|(_, x)| x.as_str() == "ann").map(|(&id, _)| id);
        if let Some(id) = back {
            let c = &r.h.world.chars[id as usize];
            assert!(!(c.alive() && c.equip[0] == worn && r.h.world.instance_at(id, item::AT_EQUIP) == worn_id), "the dead character came back with its gear");
        }
        // The piece it wore is nowhere twice (the live world and the restart agree).
        let live = s.h.world.holds_instance(worn_id);
        assert_eq!(r.h.world.holds_instance(worn_id), live, "the worn piece's fate is the same after the restart");
    }

    fn follow_none(s: &Sim, content: &Arc<lw_kernel::content::Content>, id: u64) {
        let r = s.check(content, "listed");
        assert!(!r.h.world.holds_instance(id), "a crash does not bring a listed copy back");
    }

    /// Repeated crashes during recovery: the server stops again and again, at the first tick
    /// after loading or a few in, before and after a collect and a pickup. No restart replays
    /// a transaction (commands are never saved; what is saved is the state after them), and
    /// no restart makes gold or gear.
    #[test]
    fn repeated_crashes_during_recovery_never_replay_or_duplicate() {
        use lw_kernel::class::KNIGHT;
        let content = content();
        let mut s = Sim::new(&content);
        let (a, b) = (s.ch("ann"), s.ch("bo"));
        // Mid-transaction state: a filled sale not yet collected by either side, an open
        // listing, an unopened loot bag with coins and gear, an upgrade under way.
        for _ in 0..2 {
            s.give("ann", item::weapon(KNIGHT, 4));
        }
        s.h.world.step();
        let sword = s.h.world.chars[a as usize].pack[0];
        let code = lw_kernel::town::plain(sword);
        let price = s.h.world.guide(code).max(1);
        s.run(vec![(a, Command::Offer { slot: 0, code: sword, buy: false, qty: 1, price })]);
        s.run(vec![(b, Command::Offer { slot: 0, code, buy: true, qty: 1, price })]);
        s.run(vec![(a, Command::Offer { slot: 1, code: sword, buy: false, qty: 1, price: price * 40 })]);
        s.h.world.restore_bags(b, &[lw_kernel::world::bag_store::SavedBag { secs: 90, items: [item::weapon(KNIGHT, 6), item::coins(40_000), 0, 0, 0, 0, 0, 0], ids: [0; 8] }]);
        s.h.world.restore_workshop(a, lw_kernel::workshop::Workshop::load("1,1,1,1,0,600").0, 600);
        s.h.world.step();
        let money = s.h.world.money_supply();
        let mine = |s: &Sim| ACCOUNTS.map(|acc| s.identity(acc).0);
        let held = mine(&s);
        s.check(&content, "before the crashes");
        // Crash after crash, each at a different point of the recovery.
        let mut snap = s.snapshot();
        for (n, ticks) in [0u32, 1, 2, 5, 31, 0, 1].into_iter().enumerate() {
            let mut r = Sim::restart(&content, &snap);
            for _ in 0..ticks {
                r.h.world.step();
            }
            r.h.world.audit().unwrap_or_else(|e| panic!("crash {n}: {e}"));
            assert!(r.h.world.inst.quarantine.iter().all(|q| q.is_empty()), "crash {n}: quarantine");
            assert_eq!(r.h.world.money_supply(), money, "crash {n}: gold");
            assert_eq!(mine(&r), held, "crash {n}: gear, copy by copy");
            snap = r.snapshot();
        }
        // Now the collects and the pickup, each followed by crashes: nothing is paid twice.
        let mut r = Sim::restart(&content, &snap);
        let (ra, rb) = (r.ch("ann"), r.ch("bo"));
        let gold = |s: &Sim, id: u32| s.h.world.chars[id as usize].bank;
        let ann0 = gold(&r, ra);
        r.run(vec![(ra, Command::Collect { slot: 0 }), (rb, Command::Collect { slot: 0 })]);
        let free = r.h.world.chars[rb as usize].pack.iter().position(|&g| g == 0).unwrap() as u8;
        r.run(vec![(rb, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + free }), (rb, Command::MoveItem { from: item::AT_BAG + 1, to: item::AT_PACK + free + 1 })]);
        let (ann1, bo1) = (gold(&r, ra), gold(&r, rb));
        assert!(ann1 > ann0, "the sale paid Ann");
        let after = (r.h.world.money_supply(), mine(&r));
        let mut snap = r.snapshot();
        for n in 0..4 {
            let mut r2 = Sim::restart(&content, &snap);
            let (ra2, rb2) = (r2.ch("ann"), r2.ch("bo"));
            // The client asks again after reconnecting: nothing more comes out.
            r2.run(vec![(ra2, Command::Collect { slot: 0 }), (rb2, Command::Collect { slot: 0 }), (rb2, Command::MoveItem { from: item::AT_BAG, to: item::AT_PACK + free })]);
            r2.h.world.audit().unwrap_or_else(|e| panic!("after collect, crash {n}: {e}"));
            assert_eq!((gold(&r2, ra2), gold(&r2, rb2)), (ann1, bo1), "after collect, crash {n}: paid once");
            assert_eq!((r2.h.world.money_supply(), mine(&r2)), after, "after collect, crash {n}: gold and gear");
            snap = r2.snapshot();
        }
    }
}

#[cfg(test)]
mod login_gate {
    use super::*;

    /// A burst of logins makes the input phase long; the gate must not count it. A world that
    /// really is busy (long sim ticks) still refuses.
    #[test]
    fn a_login_burst_does_not_close_the_gate_but_real_load_does() {
        let budget = 1000.0 / TICK_HZ as f64;
        let mut w: Vec<[f64; 4]> = (0..300).map(|_| [3.0, 2.0, 0.5, 0.5]).collect();
        for t in w.iter_mut().take(20) {
            *t = [60.0, 2.0, 0.5, 0.5]; // 57 ms of joins, 3 ms of world
        }
        assert!(login_load_pct(&w, budget) < LOGIN_LOAD_PCT, "joins alone: {}", login_load_pct(&w, budget));
        for t in w.iter_mut().take(20) {
            *t = [32.0, 30.0, 1.0, 1.0];
        }
        assert!(login_load_pct(&w, budget) > LOGIN_LOAD_PCT, "a busy world refuses");
    }
}

#[cfg(test)]
mod disk_tests {
    use super::*;

    /// SEC-08: the files the tick changes (daily.tsv, deleted.tsv, admins/bans/mutes, the live
    /// tuning file) are written by a disk thread, and the lists are read by the claims thread,
    /// never by the tick. With that disk stuck for 2 s, a day's first logins, deletions, admin
    /// checks for every chat line and list changes cost the tick nothing, and once the disk
    /// answers every file holds what was asked. Before, each first login of the day rewrote
    /// the whole of daily.tsv on the tick, and every admin check and chat line `stat()`ed a list.
    #[test]
    fn a_stuck_disk_does_not_hold_the_ticks_file_work() {
        let dir = std::env::temp_dir().join(format!("lotl-sec08-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("admins.txt"), "boss\n").unwrap();
        let mut owners = Owners { graveyard: dir.join("deleted.tsv"), ..Owners::default() };
        owners.load_daily(dir.join("daily.tsv"));
        let mut admins = crate::admin::NameList::admins(&dir).fed();
        let mut mutes = crate::admin::MuteList::open(&dir).fed();
        let mut bans = crate::admin::BanList::open(&dir).fed();
        let mut live = crate::dev::LiveStore::open(&dir, std::sync::Arc::new(lw_kernel::content::Content::shipped())).fed();
        let mut w = lw_kernel::world::World::new(lw_kernel::config::WorldConfig::for_seats(5, 8), live.base.clone());
        let disk = crate::sidedisk::SideDisk::start("test admin");
        disk.send(crate::sidedisk::Job::Stall(Duration::from_secs(2)));
        let t = Instant::now();
        for i in 0..1_000 {
            assert!(owners.claim_daily(&format!("p{i}"), 20_000));
            if i % TICK_HZ == 0 {
                owners.daily_write();
            }
            if i < 50 {
                owners.bury(&format!("line {i}\n"));
            }
            // An admin check and a chat line's mute check, every tick.
            assert!(admins.has("boss") && mutes.left("p1").is_none());
            for job in owners.writes.drain(..).chain(admins.take_writes()).chain(mutes.take_writes()).chain(live.take_writes()) {
                disk.send(job);
            }
        }
        owners.daily_write();
        assert!(admins.set("helper", true));
        assert!(mutes.set("loud", Some(0), "boss", ""));
        // OPS-10: a ban with its length and reason, kept the same way.
        assert!(bans.ban("cheat", 60, "boss", "speed hack") && bans.has("cheat"));
        live.handle(&mut w, &lw_protocol::dev::DevReq::new(lw_protocol::dev::DV_KNOB, lw_kernel::tune::XP as u16, 300, ""));
        assert!(admins.has("helper") && mutes.left("loud").is_some(), "the change holds at once in memory");
        for job in owners.writes.drain(..).chain(admins.take_writes()).chain(mutes.take_writes()).chain(bans.take_writes()).chain(live.take_writes()) {
            disk.send(job);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0;
        assert!(ms < 200.0, "1,000 ticks' file work took {ms:.0} ms with the disk stuck");
        assert!(!dir.join("daily.tsv").exists() && !dir.join("deleted.tsv").exists(), "nothing written on the tick");
        assert!(!std::fs::read_to_string(dir.join("admins.txt")).unwrap().contains("helper"));
        // A stale read of the list (from before its own write) does not undo the change.
        admins.feed(Some("boss\n".into()));
        assert!(admins.has("helper"));
        disk.settle();
        let daily = std::fs::read_to_string(dir.join("daily.tsv")).unwrap();
        assert_eq!(daily.lines().count(), 1_000);
        assert_eq!(std::fs::read_to_string(dir.join("deleted.tsv")).unwrap().lines().count(), 50);
        assert!(crate::admin::NameList::admins(&dir).has("helper"));
        assert!(crate::admin::MuteList::open(&dir).left("loud").is_some());
        let mut read = crate::admin::BanList::open(&dir);
        assert!(read.has("cheat") && read.words("cheat", crate::admin::unix_now()).contains("by boss, reason: speed hack"));
        assert!(std::fs::read_to_string(dir.join(crate::dev::FILE)).unwrap().contains("300"));
        // Another world's change arrives through the claims thread's read.
        admins.feed(Some("boss\nhelper\nnewbie\n".into()));
        assert!(admins.has("newbie"));
        // A restart reads what was written.
        let mut again = Owners::default();
        again.load_daily(dir.join("daily.tsv"));
        assert!(!again.claim_daily("p7", 20_000));
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod catch_up_tests {
    use super::*;

    /// SEC-09: the extra input of a catch-up tick walks by the tick's own rules. A Confused
    /// character in Wolf form, with the live move-speed knob at 150%, takes the same step there
    /// as the tick takes for the same input. Before, the catch-up step used the bare speed and
    /// the unsteered direction: a step the client could not predict.
    #[test]
    fn the_catch_up_step_follows_confusion_form_and_the_speed_knob() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let make = || {
            let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
            let (mut accounts, mut acks) = (HashMap::new(), Vec::new());
            let ch = new_visitor(&mut h, &mut accounts, &mut acks, "Zed", lw_kernel::class::KNIGHT);
            h.seats.visitor_login(&mut h.world, &mut h.director, ch);
            h.world.tune.set(lw_kernel::tune::SPEED, 150);
            h.world.step();
            let c = &mut h.world.chars[ch as usize];
            c.pos = h.world.town;
            c.form = 1;
            c.form_until = u32::MAX;
            lw_kernel::status::give(&mut c.status, lw_kernel::status::CONFUSED, 300);
            (h, ch)
        };
        let mv = Some(0u16);
        // The tick's step.
        let (mut a, ch) = make();
        let start = a.world.chars[ch as usize].pos;
        a.world.set_input(ch, Input { mv, ..Input::default() });
        a.world.step();
        let ticked = a.world.chars[ch as usize].pos;
        assert_ne!(ticked, start);
        // The catch-up step, from the same place.
        let (mut b, ch) = make();
        assert_eq!(b.world.chars[ch as usize].pos, start);
        b.world.extra_step(ch, mv);
        assert_eq!(b.world.chars[ch as usize].pos, ticked, "the catch-up step is the tick's step");
        // What the old catch-up step did: another place.
        let c = &b.world.chars[ch as usize];
        let old = lw_kernel::terrain::walk_step(start, mv, c.speed(), &b.world.terrain);
        assert_ne!(old, ticked);
    }
}

#[cfg(test)]
mod save_cost {
    use super::*;
    use crate::persist::Saved;

    /// SEC-11: the grouped build gives every account exactly the text `account_text` gives it.
    #[test]
    fn grouped_save_texts_match_one_by_one() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content, 0);
        let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
        for i in 0..60 {
            let account = format!("acct{i}");
            let classes: &[u8] = if i % 3 == 0 { &[lw_kernel::class::KNIGHT] } else { &[lw_kernel::class::WIZARD, lw_kernel::class::KNIGHT] };
            let chars = classes.iter().map(|&class| Saved { name: format!("P{i}"), account: account.clone(), class, level: 3 + i as u16, bank: i as i64, ..Saved::default() }).collect();
            assert!(import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, &account, crate::store::Account { holder: "w1".into(), daily: i as u64, kit: i % 2 == 0, chars }));
        }
        // An account held with no character loaded (all deleted) and one unknown here.
        let wanted: Vec<String> = (0..60).map(|i| format!("acct{i}")).chain(["nobody".to_string()]).collect();
        let norm = |t: &str| t.split('\t').filter(|f| !f.starts_with("market=")).collect::<Vec<_>>().join("\t");
        for (a, text) in account_texts(&h, &accounts, &owners, &extras, wanted, "w1") {
            assert_eq!(norm(&text), norm(&account_text(&h, &accounts, &owners, &extras, &a, "w1")), "{a}");
        }
    }

    /// SEC-11 measurement: what the 20-second save costs the tick (building every held
    /// account's text) and the saver (comparing, keeping the last text), by accounts held.
    /// Run: `cargo test --profile ci-test -p lw-server save_cost -- --ignored --nocapture`.
    #[test]
    #[ignore]
    fn save_cost_by_accounts_held() {
        let content = std::sync::Arc::new(lw_kernel::content::Content::shipped());
        println!("accounts\tcharacters\tbefore ms (tick)\tafter ms (tick)\tbytes\tsaver ms (nothing changed)");
        for n in [250usize, 500, 1_000, 2_000, 4_000] {
            let mut h = Harness::new(lw_kernel::config::WorldConfig::for_seats(5, 0), content.clone(), 0);
            let (mut accounts, mut acks, mut owners, mut extras, mut parked) = (HashMap::new(), Vec::new(), Owners::default(), HashMap::new(), HashMap::new());
            let gear = lw_kernel::item::weapon(lw_kernel::class::KNIGHT, 3);
            for i in 0..n {
                let account = format!("acct{i}");
                let chars = [lw_kernel::class::KNIGHT, lw_kernel::class::WIZARD]
                    .iter()
                    .map(|&class| Saved { name: format!("P{i}"), account: account.clone(), class, level: 20, bank: 50_000, vault: vec![gear; 120], pack: [gear; lw_kernel::item::PACK_SLOTS], ..Saved::default() })
                    .collect();
                assert!(import(&mut h, &mut accounts, &mut acks, &mut owners, &mut extras, &mut parked, &account, crate::store::Account { holder: "w1".into(), daily: 0, kit: true, chars }));
            }
            let build = || {
                let mut held: Vec<String> = owners.of.values().cloned().collect();
                held.sort_unstable();
                held.dedup();
                held.into_iter().map(|a| (a.clone(), account_text(&h, &accounts, &owners, &extras, &a, "w1"))).collect::<Vec<_>>()
            };
            let held = || {
                let mut held: Vec<String> = owners.of.values().cloned().collect();
                held.sort_unstable();
                held.dedup();
                held
            };
            let t = Instant::now();
            let old = build();
            let old_ms = t.elapsed().as_secs_f64() * 1000.0;
            let t = Instant::now();
            let batch = account_texts(&h, &accounts, &owners, &extras, held(), "w1");
            let build_ms = t.elapsed().as_secs_f64() * 1000.0;
            // The same texts (but for `market=`, which carries the clock's second).
            let norm = |t: &str| t.split('\t').filter(|f| !f.starts_with("market=")).collect::<Vec<_>>().join("\t");
            assert!(old.iter().zip(&batch).all(|(a, b)| a.0 == b.0 && norm(&a.1) == norm(&b.1)), "the same texts");
            assert_eq!(old.len(), batch.len());
            let bytes: usize = batch.iter().map(|(_, t)| t.len()).sum();
            let last: HashMap<String, String> = batch.iter().cloned().collect();
            let t = Instant::now();
            let changed = batch.into_iter().filter(|(a, text)| last.get(a) != Some(text)).count();
            let saver_ms = t.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(changed, 0);
            println!("{n}\t{}\t{old_ms:.1}\t{build_ms:.1}\t{bytes}\t{saver_ms:.1}", accounts.len());
        }
    }
}
