//! How long the client takes to start, and to sign in, out and quit: each step is marked with
//! the time since the process began and written to `startup.log` beside the game, so a slow
//! start on a player's machine can be read off rather than guessed.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

static T0: OnceLock<Instant> = OnceLock::new();
static MARKS: Mutex<Vec<(String, f64)>> = Mutex::new(Vec::new());

/// Call first thing in `main`.
pub fn begin() {
    let _ = T0.set(Instant::now());
}

/// Seconds since `begin`.
pub fn now() -> f64 {
    T0.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Note that a step finished now.
pub fn mark(what: &str) {
    let t = now();
    if std::env::var_os("LOTL_TIMING").is_some() {
        eprintln!("[{:8.1} ms] {what}", t * 1000.0);
    }
    if let Ok(mut m) = MARKS.lock() {
        if m.len() < 400 {
            m.push((what.to_string(), t));
        }
    }
}

/// The marks so far, one per line, with the time since the one before.
pub fn report() -> String {
    let m = MARKS.lock().map(|m| m.clone()).unwrap_or_default();
    let mut out = String::new();
    let mut last = 0.0;
    for (what, t) in m {
        out.push_str(&format!("{:9.1} ms  (+{:7.1})  {what}\n", t * 1000.0, (t - last) * 1000.0));
        last = t;
    }
    out
}
