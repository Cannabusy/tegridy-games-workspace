//! Crash and start-failure reports (DIST-02): the release build has no console on Windows, so
//! a panic or a failed start would otherwise leave nothing behind. Both go to `crash.log`
//! beside the game (message, where, build, OS, the last start-up steps), capped at `CAP`
//! bytes; a full file becomes `crash.old.log`. `lag.log` from the last session is kept as
//! `lag.old.log` instead of being wiped at start.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The most `crash.log` holds before it becomes `crash.old.log` (the one old file kept).
pub const CAP: u64 = 64 * 1024;

static FILE: OnceLock<PathBuf> = OnceLock::new();

/// `<dir>/<name>.old.log` for `<dir>/<name>.log` (the server's naming, `reports.rs`).
pub fn old_name(path: &Path) -> PathBuf {
    let stem = path.file_stem().and_then(|s| s.to_str()).unwrap_or("log");
    path.with_file_name(format!("{stem}.old.log"))
}

/// Keep the last session's file as `<name>.old.log` (replacing an older one), so a new start
/// never wipes the evidence of a crash.
pub fn keep_last(path: &Path) {
    if path.is_file() {
        let _ = std::fs::rename(path, old_name(path));
    }
}

/// One report: what happened, where, the build and OS, and the last start-up steps.
pub fn entry(what: &str, at: Option<String>, marks: &str) -> String {
    let build = if lw_protocol::auth::BUILD.is_empty() { "local" } else { lw_protocol::auth::BUILD };
    let mut s = format!("--- build {build}, {} {}, {:.1} s after start\n{what}\n", std::env::consts::OS, std::env::consts::ARCH, crate::boot::now());
    if let Some(at) = at {
        s.push_str(&format!("at {at}\n"));
    }
    // The last few steps say how far the start got.
    let tail: Vec<&str> = marks.lines().rev().take(6).collect();
    for l in tail.into_iter().rev() {
        s.push_str(&format!("  {}\n", l.trim()));
    }
    s
}

/// Append to `path`, moving a file already at `cap` to `<name>.old.log` first; one entry is
/// cut to `cap` so the file never grows past it.
pub fn append(path: &Path, text: &str, cap: u64) {
    if std::fs::metadata(path).map_or(false, |m| m.len() + text.len() as u64 > cap) {
        let _ = std::fs::rename(path, old_name(path));
    }
    let mut end = text.len().min(cap as usize);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
        let _ = f.write_all(text[..end].as_bytes());
    }
}

/// Write panics to `path` from now on (the default message still goes to stderr).
pub fn install(path: PathBuf) {
    let _ = FILE.set(path);
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "panic".into());
        let at = info.location().map(|l| format!("{}:{}", l.file(), l.line()));
        if let Some(p) = FILE.get() {
            append(p, &entry(&format!("panic: {msg}"), at, &crate::boot::report()), CAP);
        }
        default(info);
    }));
}

/// A start that cannot go on: said on stderr (a console) and kept in `crash.log`.
pub fn fail(what: &str) {
    eprintln!("{what}");
    if let Some(p) = FILE.get() {
        append(p, &entry(what, None, &crate::boot::report()), CAP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lotl-crash-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    /// DIST-02: an entry names the message, the place and the build; the file stays under
    /// its cap, a full one becomes the single .old.log, and the last session's lag.log is kept.
    #[test]
    fn crash_log_is_capped_and_the_last_file_kept() {
        let d = dir("cap");
        let e = entry("panic: boom", Some("src/x.rs:7".into()), "a\nb\n");
        assert!(e.contains("panic: boom") && e.contains("at src/x.rs:7") && e.contains("build ") && e.contains(std::env::consts::OS));
        let log = d.join("crash.log");
        for _ in 0..50 {
            append(&log, &"x".repeat(100), 1000);
        }
        assert!(std::fs::metadata(&log).unwrap().len() <= 1000);
        assert!(d.join("crash.old.log").is_file());
        append(&log, &"y".repeat(5000), 1000);
        assert!(std::fs::metadata(&log).unwrap().len() <= 1000, "one huge entry is cut to the cap");
        let lag = d.join("lag.log");
        std::fs::write(&lag, "a frame took 300 ms\n").unwrap();
        keep_last(&lag);
        assert!(!lag.exists());
        assert_eq!(std::fs::read_to_string(d.join("lag.old.log")).unwrap(), "a frame took 300 ms\n");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// DIST-02: a panic lands in the file with its message and place.
    #[test]
    fn a_panic_is_written_down() {
        let d = dir("hook");
        install(d.join("crash.log"));
        let _ = std::panic::catch_unwind(|| panic!("boom-test {}", 7));
        let text = std::fs::read_to_string(d.join("crash.log")).unwrap();
        assert!(text.contains("panic: boom-test 7") && text.contains("crash.rs:"), "{text}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
