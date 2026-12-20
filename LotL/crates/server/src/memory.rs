//! How the server asks the C allocator for memory (MEM-02, docs/readiness/memory-growth-2026-12-20.md).
//!
//! glibc's malloc hands out blocks of 128 KB and more as their own mappings, and gives them back
//! to the system when freed. But the first time such a block is freed it raises that line to the
//! block's size (up to 32 MB) and the trim line to twice that, for good. A world frees blocks
//! of several MB early on (grid and dormancy growth, the realm rebuilds, event instances), so
//! from then on every large short-lived buffer (the half-megabyte join burst of each
//! connection, realm and instance carving) is cut from a heap instead, and the heap keeps the
//! freed room: the soak saw RSS climb 20 MB an hour while the bytes in use stayed flat.
//! Setting the line once at start keeps it where it is: a big block that the heap has no free
//! room for is mapped on its own and goes back to the system when freed, instead of growing a
//! heap that keeps it. Nothing else changes: allocations under the line are served exactly as
//! before.

/// Blocks this large or larger, when no free room in the heap fits them, are mapped on their own
/// and unmapped when freed. Under the half-megabyte join burst; the tick's reused buffers are
/// not affected (they are made once).
pub const MMAP_THRESHOLD: usize = 256 * 1024;

/// Fixes glibc's mmap threshold at `MMAP_THRESHOLD` (which also stops the trim threshold from
/// moving). Elsewhere (Windows, musl) there is nothing to do. Returns whether it was set.
pub fn fix_mmap_threshold() -> bool {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        // glibc's `mallopt` and its `M_MMAP_THRESHOLD` parameter (malloc.h), from the C
        // library every Linux build already links.
        extern "C" {
            fn mallopt(param: i32, value: i32) -> i32;
        }
        const M_MMAP_THRESHOLD: i32 = -3;
        // SAFETY: mallopt only changes allocator settings; any value is accepted or refused
        // (returning 0), and it is called before the worker threads start.
        unsafe { mallopt(M_MMAP_THRESHOLD, MMAP_THRESHOLD as i32) == 1 }
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        false
    }
}

#[cfg(all(test, target_os = "linux", target_env = "gnu"))]
mod tests {
    use super::*;

    const NAME: &str = "memory::tests::large_blocks_stay_mapped_after_a_bigger_one_is_freed";

    /// In a fresh process (the other tests' freed room would serve the blocks): an 8 MB block
    /// is freed, then eight 300 KB blocks are made. glibc puts a block mapped on its own 16 bytes
    /// into a fresh page. Prints how many were mapped.
    fn child(fix: bool) {
        if fix {
            assert!(fix_mmap_threshold());
        }
        let big = vec![1u8; 8 << 20];
        std::hint::black_box(&big);
        drop(big);
        let blocks: Vec<Vec<u8>> = (0..8).map(|i| vec![i as u8; 300 << 10]).collect();
        let mapped = blocks.iter().filter(|b| b.as_ptr() as usize % 4096 == 16).count();
        println!("MAPPED {mapped}");
    }

    /// MEM-02: with the threshold fixed, 300 KB blocks made after an 8 MB block was freed are
    /// still mapped on their own, so freeing them gives the memory back. Without it (the control
    /// run) glibc has raised its threshold to 8 MB and cuts them from the heap instead.
    #[test]
    fn large_blocks_stay_mapped_after_a_bigger_one_is_freed() {
        if let Ok(mode) = std::env::var("LOTL_MMAP_CHILD") {
            return child(mode == "fixed");
        }
        let run = |mode: &str| -> usize {
            let out = std::process::Command::new(std::env::current_exe().unwrap()).args([NAME, "--exact", "--nocapture", "--test-threads=1"]).env("LOTL_MMAP_CHILD", mode).output().unwrap();
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success(), "child {mode} failed: {text} {}", String::from_utf8_lossy(&out.stderr));
            text.lines().find_map(|l| l.split("MAPPED ").nth(1)).and_then(|n| n.trim().parse().ok()).expect("child printed its count")
        };
        assert_eq!(run("fixed"), 8, "every 300 KB block is mapped on its own");
        assert!(run("default") < 8, "control: glibc's moving threshold cuts them from the heap");
    }
}
