//! A panic anywhere ends the process (SEC-07).
//!
//! Every thread of a world matters: the saver writes every account, the claims thread lets
//! players in, each network worker owns its sockets. A panic on one of them used to end only
//! that thread, and the world played on: trades went on while no save reached the disk, or a
//! worker's players stood frozen. Now a panic on any thread writes one line (time, build,
//! thread, message, place) to stderr and to `crash.log` in the world's data folder, then
//! aborts the process. systemd restarts the main world (`Restart=always`), the main world
//! restarts a child world (`main.rs` `watch_children`), and the save contract applies as for
//! any crash: at most 20 s lost, the journal finished at start.
//!
//! `crash.log` is capped: past `CAP` it becomes `crash.log.1` (one old file kept).

use std::io::Write;
use std::path::{Path, PathBuf};

/// `crash.log` is rotated past this size, one old file kept: at most 512 KB on disk.
const CAP: u64 = 256 * 1024;

/// Install the hook. `data` is the world's data folder.
pub fn install(data: PathBuf) {
    let default = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let thread = std::thread::current().name().unwrap_or("unnamed").to_string();
        let msg = info.payload().downcast_ref::<&str>().map(|s| s.to_string()).or_else(|| info.payload().downcast_ref::<String>().cloned()).unwrap_or_else(|| "(no message)".into());
        let place = info.location().map_or_else(|| "?".into(), |l| format!("{}:{}", l.file(), l.line()));
        let line = line(&thread, &msg, &place);
        eprint!("PANIC {line}");
        write(&data, &line);
        // The standard report too (a backtrace with RUST_BACKTRACE=1).
        default(info);
        eprintln!("the world stops now (a panic on any thread ends the process; see crash.log)");
        std::process::abort();
    }));
}

/// One `crash.log` line: tab-separated unix time, build, thread, message, place.
fn line(thread: &str, msg: &str, place: &str) -> String {
    let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let flat = |s: &str| s.replace(['\t', '\n', '\r'], " ");
    format!("unix {unix}\tbuild {}\tthread {}\t{}\tat {}\n", lw_protocol::auth::BUILD, flat(thread), flat(msg), flat(place))
}

/// Append a line to `crash.log` (also for a child world that ended), rotating it past `CAP`.
/// Written at once: the process may be about to end.
pub fn write(data: &Path, line: &str) {
    let path = data.join("crash.log");
    let _ = std::fs::create_dir_all(data);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() + line.len() as u64 > CAP) {
        let _ = std::fs::rename(&path, data.join("crash.log.1"));
    }
    let _ = std::fs::OpenOptions::new().create(true).append(true).open(&path).and_then(|mut f| f.write_all(line.as_bytes()));
}

/// A note in the same file (a child world that stopped, and its restart).
pub fn note(data: &Path, text: &str) {
    write(data, &line(&std::thread::current().name().unwrap_or("main").to_string(), text, "-"));
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    const NAME: &str = "crash::tests::a_panicking_side_thread_ends_the_process_and_leaves_a_crash_line";

    /// SEC-07: a panic on a side thread (here one named like the saver) must end the whole
    /// process at once, non-zero, with the thread, message and build on stderr and in
    /// crash.log. Run as a child copy of this test binary, so the abort ends only the child.
    #[test]
    fn a_panicking_side_thread_ends_the_process_and_leaves_a_crash_line() {
        if let Some(dir) = std::env::var_os("LOTL_CRASH_CHILD") {
            super::install(dir.into());
            let _ = std::thread::Builder::new().name("char-saver".into()).spawn(|| panic!("saver test panic")).unwrap().join();
            // Only reached if the panic did not end the process: the world would play on.
            std::thread::sleep(Duration::from_secs(5));
            return;
        }
        let dir = std::env::temp_dir().join(format!("lotl-crash-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let t0 = Instant::now();
        let out = std::process::Command::new(std::env::current_exe().unwrap()).args([NAME, "--exact", "--nocapture", "--test-threads=1"]).env("LOTL_CRASH_CHILD", &dir).output().unwrap();
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "the process must not live on after a side thread panicked: {stderr}");
        assert!(t0.elapsed() < Duration::from_secs(4), "it ends at once, not when something notices");
        assert!(stderr.contains("thread char-saver") && stderr.contains("saver test panic"), "stderr names the thread and the message: {stderr}");
        let log = std::fs::read_to_string(dir.join("crash.log")).unwrap_or_default();
        assert!(log.contains("thread char-saver") && log.contains("saver test panic") && log.contains("build "), "crash.log has the line: {log}");
        // Capped: a full file is rotated, one old copy kept.
        std::fs::write(dir.join("crash.log"), vec![b'x'; super::CAP as usize]).unwrap();
        super::write(&dir, "next\n");
        assert_eq!(std::fs::read_to_string(dir.join("crash.log")).unwrap(), "next\n");
        assert!(std::fs::metadata(dir.join("crash.log.1")).unwrap().len() == super::CAP);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
