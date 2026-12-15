//! Step profiler for load work (stability review, 2026-12-14). Off unless the kernel is built
//! with the `profile` feature: then each phase of `World::step` and the harness adds the
//! nanoseconds it took to a counter, read with `take`. It never touches the simulation, so
//! results are the same with it on or off; without the feature every call is empty, so the
//! kernel stays clock-free (and builds for WebAssembly).

/// Names of the counters, in index order.
pub const PHASES: [&str; 18] = [
    "commands", "econ/barter/dps/gather", "characters", "pets/workshops/journeys", "character grid", "damage over time",
    "monsters", "encounter openings", "monster grid", "devices", "volleys", "bullet index", "housekeeping",
    "instance ids", "resident AI", "seats", "monster health scale", "warm map and dormancy",
];

#[cfg(feature = "profile")]
mod imp {
    use std::cell::Cell;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::time::Instant;
    pub static NS: [AtomicU64; 18] = [const { AtomicU64::new(0) }; 18];
    thread_local! { static LAST: Cell<Option<Instant>> = const { Cell::new(None) }; }
    pub fn start() {
        LAST.with(|l| l.set(Some(Instant::now())));
    }
    pub fn mark(i: usize) {
        LAST.with(|l| {
            let now = Instant::now();
            if let Some(t) = l.get() {
                NS[i].fetch_add((now - t).as_nanos() as u64, Ordering::Relaxed);
            }
            l.set(Some(now));
        });
    }
    pub fn take() -> [u64; 18] {
        std::array::from_fn(|i| NS[i].swap(0, Ordering::Relaxed))
    }
}
#[cfg(feature = "profile")]
pub use imp::{mark, start, take};

#[cfg(not(feature = "profile"))]
#[inline(always)]
pub fn start() {}
#[cfg(not(feature = "profile"))]
#[inline(always)]
pub fn mark(_: usize) {}
#[cfg(not(feature = "profile"))]
pub fn take() -> [u64; 18] {
    [0; 18]
}
