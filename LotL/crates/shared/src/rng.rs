//! Counter-based randomness.
//!
//! Every roll is `hash(seed, tick, purpose)`. There is no hidden stream state, so any decision
//! can be re-derived from a log, and callers can run in any order without changing the result.

/// SplitMix64 finalizer.
#[inline]
pub fn mix(z: u64) -> u64 {
    let mut z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[inline]
pub fn roll(seed: u64, tick: u32, purpose: u32) -> u64 {
    mix(seed ^ mix(((tick as u64) << 32) | purpose as u64))
}

/// Uniform integer in `0..n` from the high bits of a roll. Returns 0 when `n` is 0.
#[inline]
pub fn below(r: u64, n: u32) -> u32 {
    (((r >> 32) * n as u64) >> 32) as u32
}

/// True with probability `per_1024 / 1024`, from bits the `below` helper does not use.
#[inline]
pub fn chance(r: u64, per_1024: u32) -> bool {
    ((r >> 20) & 1023) < per_1024 as u64
}

/// Order-sensitive accumulator for state hashes.
pub struct StateHash(pub u64);

impl StateHash {
    pub fn new() -> Self {
        Self(0x1234_5678_9ABC_DEF0)
    }

    #[inline]
    pub fn put(&mut self, v: u64) {
        self.0 = mix(self.0 ^ v);
    }
}

impl Default for StateHash {
    fn default() -> Self {
        Self::new()
    }
}
