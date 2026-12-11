//! Bug reports and the admin log: rate limits, and small log files that never grow past a
//! fixed size.
//!
//! A report is one line in `reports.log` in the world's data folder; admin actions are lines
//! in `admin.log`. When a log passes `LOG_MAX` bytes it becomes `<name>.old.log` (replacing the
//! previous old one) and a new log starts, so each kind takes at most two files and
//! `2 * LOG_MAX` bytes on disk. The writing happens on its own thread: the kernel thread only
//! hands it a line.
//!
//! Limits, so reports cannot be used to flood the server or its disk: the network worker lets
//! a connection send one every `REPORT_GAP_SECS`; here an account may send one every
//! `ACCOUNT_GAP` and `ACCOUNT_DAY` a day, and the whole world takes `WORLD_HOUR` an hour.

use std::collections::{HashMap, VecDeque};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Sender};
use std::time::{Duration, Instant};

/// A log this big is rotated.
pub const LOG_MAX: u64 = 512 * 1024;
const ACCOUNT_GAP: Duration = Duration::from_secs(120);
const ACCOUNT_DAY: usize = 10;
const WORLD_HOUR: usize = 60;
const DAY: Duration = Duration::from_secs(24 * 3600);
const HOUR: Duration = Duration::from_secs(3600);
/// Reports kept in memory for the admin panel.
const RECENT: usize = lw_protocol::admin::PANEL_REPORTS;

pub enum Log {
    Reports,
    Admin,
}

/// Hand lines to the log writer thread.
#[derive(Clone)]
pub struct Logs(Sender<(Log, String)>);

impl Logs {
    pub fn start(dir: PathBuf) -> Logs {
        let (tx, rx) = channel::<(Log, String)>();
        std::thread::Builder::new()
            .name("logs".into())
            .spawn(move || {
                let _ = std::fs::create_dir_all(&dir);
                while let Ok((which, line)) = rx.recv() {
                    let name = match which {
                        Log::Reports => "reports",
                        Log::Admin => "admin",
                    };
                    append(&dir, name, &line);
                }
            })
            .expect("spawn log writer");
        Logs(tx)
    }

    pub fn write(&self, which: Log, line: String) {
        let _ = self.0.send((which, line));
    }
}

/// Append a line to `<dir>/<name>.log`, rotating it first if it is full.
pub fn append(dir: &Path, name: &str, line: &str) {
    let path = dir.join(format!("{name}.log"));
    if std::fs::metadata(&path).is_ok_and(|m| m.len() >= LOG_MAX) {
        let _ = std::fs::rename(&path, dir.join(format!("{name}.old.log")));
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(&path) {
        let _ = writeln!(f, "{line}");
    }
}

/// The newest `n` lines of a log, newest first: what the panel shows after a restart.
pub fn tail(dir: &Path, name: &str, n: usize) -> Vec<String> {
    let text = std::fs::read_to_string(dir.join(format!("{name}.log"))).unwrap_or_default();
    text.lines().rev().filter(|l| !l.trim().is_empty()).take(n).map(str::to_string).collect()
}

/// Why a report was not taken.
#[derive(Debug, PartialEq)]
pub enum Refusal {
    /// This account sent one recently: wait this many seconds.
    Wait(u64),
    /// This account has sent its reports for today.
    Daily,
    /// The world has had its reports for this hour.
    Busy,
}

/// The report rate limits, and the newest reports for the admin panel.
#[derive(Default)]
pub struct Desk {
    by_account: HashMap<String, VecDeque<Instant>>,
    world: VecDeque<Instant>,
    pub recent: VecDeque<String>,
}

impl Desk {
    pub fn new(recent: Vec<String>) -> Desk {
        Desk { recent: recent.into_iter().take(RECENT).collect(), ..Desk::default() }
    }

    /// Take a report from `account` now, or say why not.
    pub fn take(&mut self, account: &str, now: Instant) -> Result<(), Refusal> {
        while self.world.front().is_some_and(|&t| now.duration_since(t) >= HOUR) {
            self.world.pop_front();
        }
        // Forget accounts with nothing left in the day, so the map cannot grow without end.
        self.by_account.retain(|_, q| {
            while q.front().is_some_and(|&t| now.duration_since(t) >= DAY) {
                q.pop_front();
            }
            !q.is_empty()
        });
        let mine = self.by_account.get(account);
        if let Some(&last) = mine.and_then(|q| q.back()) {
            let since = now.duration_since(last);
            if since < ACCOUNT_GAP {
                return Err(Refusal::Wait((ACCOUNT_GAP - since).as_secs() + 1));
            }
        }
        if mine.is_some_and(|q| q.len() >= ACCOUNT_DAY) {
            return Err(Refusal::Daily);
        }
        if self.world.len() >= WORLD_HOUR {
            return Err(Refusal::Busy);
        }
        self.world.push_back(now);
        self.by_account.entry(account.to_string()).or_default().push_back(now);
        Ok(())
    }

    pub fn remember(&mut self, line: String) {
        self.recent.push_front(line);
        self.recent.truncate(RECENT);
    }
}

impl Refusal {
    pub fn message(&self) -> String {
        match self {
            Refusal::Wait(s) if *s >= 60 => format!("Please wait {} minutes before sending another report.", s.div_ceil(60)),
            Refusal::Wait(s) => format!("Please wait {s} seconds before sending another report."),
            Refusal::Daily => "You have sent the most reports allowed today. Thank you for them!".into(),
            Refusal::Busy => "Too many reports right now. Please try again later.".into(),
        }
    }
}

/// Now, as `YYYY-MM-DD HH:MM` in UTC.
pub fn stamp() -> String {
    let secs = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) as i64;
    let (days, rest) = (secs.div_euclid(86400), secs.rem_euclid(86400));
    // Days to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + (m <= 2) as i64;
    format!("{y:04}-{m:02}-{d:02} {:02}:{:02}", rest / 3600, rest % 3600 / 60)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_are_limited_per_account_and_per_world() {
        let mut d = Desk::default();
        let t = Instant::now();
        assert_eq!(d.take("bob", t), Ok(()));
        assert!(matches!(d.take("bob", t + Duration::from_secs(10)), Err(Refusal::Wait(111))));
        assert_eq!(d.take("bob", t + ACCOUNT_GAP), Ok(()));
        // An account's day runs out.
        for k in 2..ACCOUNT_DAY as u32 {
            assert_eq!(d.take("bob", t + ACCOUNT_GAP * k), Ok(()));
        }
        assert_eq!(d.take("bob", t + ACCOUNT_GAP * 20), Err(Refusal::Daily));
        assert_eq!(d.take("bob", t + DAY + ACCOUNT_GAP * 20), Ok(()));
        // The world's hour runs out, whoever sends.
        let mut w = Desk::default();
        for k in 0..WORLD_HOUR {
            assert_eq!(w.take(&format!("p{k}"), t), Ok(()));
        }
        assert_eq!(w.take("late", t), Err(Refusal::Busy));
        assert_eq!(w.take("late", t + HOUR), Ok(()));
    }

    #[test]
    fn logs_rotate_and_stay_small() {
        let dir = std::env::temp_dir().join(format!("lotl-logs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let line = "x".repeat(1000);
        for _ in 0..(LOG_MAX as usize / 1000) * 3 {
            append(&dir, "reports", &line);
        }
        let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        assert_eq!(files.len(), 2, "{files:?}");
        for f in &files {
            assert!(std::fs::metadata(dir.join(f)).unwrap().len() <= LOG_MAX + 1001);
        }
        assert_eq!(tail(&dir, "reports", 3).len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn stamps_are_dates() {
        let s = stamp();
        assert_eq!(s.len(), 16);
        assert!(s.starts_with("20"));
    }
}
