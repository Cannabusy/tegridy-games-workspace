//! Placeholder sound effects, made by code: short, soft, and different enough per weapon to
//! tell apart. A `.wav` of the same name in `content/sounds/` replaces any of them.

use super::RATE;
use std::collections::HashMap;
use std::f32::consts::TAU;

const SR: f32 = RATE as f32;

/// Every placeholder, by name (see `content/sounds/README.txt` for the names).
pub fn all() -> HashMap<String, Vec<f32>> {
    let mut m = HashMap::new();
    let mut put = |name: &str, pcm: Vec<f32>, peak: f32| {
        m.insert(name.to_string(), normalize(pcm, peak));
    };
    // Attacks, by the shot they fire. Quick weapons are quieter: they repeat a lot.
    put("sword-slash", swish(0.16, 900.0, 2600.0, 1), 0.42);
    put("great-cleave", swish(0.26, 500.0, 1500.0, 2), 0.5);
    // Austin: the Paladin, Archer and Arbalest use the Riot Officer's sounds (its baton swing
    // and its shield charge), so those shots and abilities reuse them below.
    put("wand-bolt", swish(0.16, 900.0, 2600.0, 1), 0.42);
    put("staff-bolt", zap(1100.0, 500.0, 0.16), 0.3);
    put("spell-spark", zap(1900.0, 900.0, 0.12), 0.28);
    put("arrow", swish(0.16, 900.0, 2600.0, 1), 0.42);
    put("heavy-arrow", swish(0.16, 900.0, 2600.0, 1), 0.42);
    put("crossbow-bolt", swish(0.16, 900.0, 2600.0, 1), 0.42);
    put("pistol-round", gunshot(0.16, 3200.0, 140.0, 9), 0.4);
    put("rifle-round", gunshot(0.2, 4200.0, 110.0, 10), 0.36);
    put("shield-wave", thump(120.0, 60.0, 0.18), 0.45);
    put("frag-shard", boom(0.35, 21), 0.4);
    // The 2026-12-13 classes: placeholders from the same kit until Austin's sounds.
    put("staff-wave", zap(1100.0, 500.0, 0.16), 0.3);
    put("katana-slash", swish(0.14, 1100.0, 3000.0, 3), 0.4);
    put("dagger-stab", swish(0.1, 1400.0, 3200.0, 4), 0.34);
    put("shuriken", swish(0.18, 1600.0, 3400.0, 5), 0.36);
    put("lute-note", zap(880.0, 660.0, 0.2), 0.28);
    put("chain-bolt", zap(1500.0, 500.0, 0.16), 0.3);
    // The 2026-12-14 weapon families: placeholders from the same kit.
    put("axe-cleave", swish(0.18, 700.0, 2200.0, 8), 0.42);
    put("hammer-smash", thump(150.0, 55.0, 0.22), 0.45);
    put("scythe-sweep", swish(0.24, 800.0, 2800.0, 9), 0.4);
    put("shotgun-pellet", gunshot(0.24, 2600.0, 90.0, 11), 0.42);
    put("cast-shuriken", swish(0.22, 1400.0, 3200.0, 6), 0.5);
    put("cast-lute-note", zap(660.0, 440.0, 0.4), 0.4);
    put("cast-dagger-stab", swish(0.3, 300.0, 900.0, 7), 0.5);
    put("attack", swish(0.12, 1200.0, 2400.0, 11), 0.3);
    // Abilities: `cast-<shot>`, or `cast-heal`.
    put("cast-shield-wave", mix(&[thump(110.0, 45.0, 0.32), swish(0.3, 300.0, 900.0, 12)], &[1.0, 0.6]), 0.6);
    put("cast-frag-shard", concat(&[swish(0.18, 1500.0, 700.0, 13), boom(0.7, 14)]), 0.62);
    put("cast-heavy-arrow", mix(&[thump(110.0, 45.0, 0.32), swish(0.3, 300.0, 900.0, 12)], &[1.0, 0.6]), 0.6);
    put("cast-pistol-round", burst(&gunshot(0.14, 3200.0, 140.0, 17), 6, 0.055), 0.5);
    put("cast-crossbow-bolt", mix(&[thump(110.0, 45.0, 0.32), swish(0.3, 300.0, 900.0, 12)], &[1.0, 0.6]), 0.6);
    put("cast-soul-spark", dark_whoosh(0.55, 19), 0.55);
    // The Paladin's Mend (a heal and a buff): soft, low and round, not a bright bell.
    put("cast-heal", soft_swell(0.5), 0.3);
    // Interface.
    put("click", click_noise(0.018, 20), 0.22);
    m
}

/// Scaled so the loudest sample is `peak`, with a tiny fade at the ends (no clicks).
fn normalize(mut pcm: Vec<f32>, peak: f32) -> Vec<f32> {
    let top = pcm.iter().fold(0.0f32, |a, &s| a.max(s.abs())).max(1e-6);
    let n = pcm.len();
    let edge = 64.min(n / 2);
    for (i, s) in pcm.iter_mut().enumerate() {
        let fade = if i < 8 { i as f32 / 8.0 } else if i + edge >= n { (n - i) as f32 / edge as f32 } else { 1.0 };
        *s = *s / top * peak * fade;
    }
    pcm
}

fn len(secs: f32) -> usize {
    (secs * SR) as usize
}

/// A small fixed noise source, so every build makes the same sounds.
struct Noise(u32);

impl Noise {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

fn noise(seed: u32) -> Noise {
    Noise(0x9E37_79B9 ^ seed.wrapping_mul(0x85EB_CA6B).max(1))
}

/// A state-variable filter: low, band and high pass from one sample at a time.
struct Svf {
    low: f32,
    band: f32,
}

impl Svf {
    fn new() -> Svf {
        Svf { low: 0.0, band: 0.0 }
    }

    /// Returns (low, band, high) at cutoff `hz`, damping `q` (smaller is sharper).
    fn step(&mut self, x: f32, hz: f32, q: f32) -> (f32, f32, f32) {
        let f = 2.0 * (std::f32::consts::PI * hz.min(SR / 6.0) / SR).sin();
        self.low += f * self.band;
        let high = x - self.low - q * self.band;
        self.band += f * high;
        (self.low, self.band, high)
    }
}

/// Air through a band that sweeps from `f0` to `f1`, swelling then falling away: a blade.
fn swish(secs: f32, f0: f32, f1: f32, seed: u32) -> Vec<f32> {
    let (n, mut rng, mut f) = (len(secs), noise(seed), Svf::new());
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let env = if t < 0.3 { t / 0.3 } else { ((1.0 - t) / 0.7).powf(1.6) };
            f.step(rng.next(), f0 + (f1 - f0) * t, 0.6).1 * env
        })
        .collect()
}

/// A sine falling from `f0` to `f1` with a shimmer: a bolt of magic.
fn zap(f0: f32, f1: f32, secs: f32) -> Vec<f32> {
    let n = len(secs);
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let hz = f0 * (f1 / f0).powf(t) * (1.0 + 0.02 * (TAU * 38.0 * i as f32 / SR).sin());
            ph += hz / SR;
            let env = (1.0 - t).powf(2.0) * (t * 40.0).min(1.0);
            ((TAU * ph).sin() + 0.3 * (TAU * ph * 3.0).sin() + 0.15 * (TAU * ph * 5.01).sin()) * env
        })
        .collect()
}

/// A low sine dropping in pitch: a thud.
fn thump(f0: f32, f1: f32, secs: f32) -> Vec<f32> {
    let n = len(secs);
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            ph += (f0 + (f1 - f0) * t) / SR;
            (TAU * ph).sin() * (1.0 - t).powf(2.5)
        })
        .collect()
}

/// A very short tick of filtered noise.
fn click_noise(secs: f32, seed: u32) -> Vec<f32> {
    let (n, mut rng, mut f) = (len(secs), noise(seed), Svf::new());
    (0..n).map(|i| f.step(rng.next(), 2400.0, 0.5).1 * (1.0 - i as f32 / n as f32).powf(3.0)).collect()
}

/// A crack of bright noise over a short low punch: a gun.
fn gunshot(secs: f32, crack: f32, body: f32, seed: u32) -> Vec<f32> {
    let (n, mut rng, mut f, mut g) = (len(secs), noise(seed), Svf::new(), Svf::new());
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let x = rng.next();
            let snap = f.step(x, crack, 0.9).1 * (-t / 0.012).exp();
            let tail = g.step(x, 900.0, 1.0).0 * (-t / 0.05).exp() * 0.8;
            ph += body * (1.0 - 0.5 * (t / secs)) / SR;
            let punch = (TAU * ph).sin() * (-t / 0.035).exp() * 0.9;
            snap + tail + punch
        })
        .collect()
}

/// Low rumbling noise: an explosion.
fn boom(secs: f32, seed: u32) -> Vec<f32> {
    let (n, mut rng, mut f) = (len(secs), noise(seed), Svf::new());
    let mut ph = 0.0f32;
    (0..n)
        .map(|i| {
            let t = i as f32 / SR;
            let cut = 200.0 + 1400.0 * (-t / 0.08).exp();
            ph += (70.0 - 30.0 * (t / secs)) / SR;
            (f.step(rng.next(), cut, 0.8).0 * 2.0 + (TAU * ph).sin() * 0.8) * (-t / (secs * 0.3)).exp() * (t * 300.0).min(1.0)
        })
        .collect()
}

/// Detuned low tones under falling noise: something dark leaving.
fn dark_whoosh(secs: f32, seed: u32) -> Vec<f32> {
    let (n, mut rng, mut f) = (len(secs), noise(seed), Svf::new());
    let (mut a, mut b) = (0.0f32, 0.0f32);
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let hz = 140.0 - 70.0 * t;
            a = (a + hz / SR).fract();
            b = (b + hz * 1.013 / SR).fract();
            let saws = (a * 2.0 - 1.0) + (b * 2.0 - 1.0);
            let air = f.step(rng.next(), 1600.0 - 1200.0 * t, 0.7).1;
            let env = (t * 8.0).min(1.0) * (1.0 - t).powf(1.5);
            (saws * 0.35 + air) * env
        })
        .collect()
}

/// Two soft low tones swelling in and fading under a breath of air: a gentle buff or heal.
fn soft_swell(secs: f32) -> Vec<f32> {
    let (n, mut rng, mut f) = (len(secs), noise(22), Svf::new());
    (0..n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let s = i as f32 / SR;
            let env = (t / 0.3).min(1.0).powf(1.5) * (1.0 - t).powf(2.0);
            let tones = (TAU * 392.0 * s).sin() + 0.6 * (TAU * 587.3 * s).sin() + 0.15 * (TAU * 784.0 * s).sin();
            let air = f.step(rng.next(), 900.0, 0.9).0;
            (tones + air * 0.8) * env
        })
        .collect()
}

/// Sounds laid over each other, each scaled.
fn mix(parts: &[Vec<f32>], gains: &[f32]) -> Vec<f32> {
    let n = parts.iter().map(Vec::len).max().unwrap_or(0);
    let mut out = vec![0.0; n];
    for (p, g) in parts.iter().zip(gains) {
        for (o, s) in out.iter_mut().zip(p) {
            *o += s * g;
        }
    }
    out
}

/// Sounds one after another.
fn concat(parts: &[Vec<f32>]) -> Vec<f32> {
    parts.concat()
}

/// One sound repeated `times`, `gap` seconds apart, each a little softer and lower.
fn burst(one: &[f32], times: usize, gap: f32) -> Vec<f32> {
    let step = len(gap);
    let mut out = vec![0.0; step * (times - 1) + one.len()];
    for k in 0..times {
        let g = 1.0 - k as f32 * 0.06;
        for (i, s) in one.iter().enumerate() {
            out[k * step + i] += s * g;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_placeholder_is_short_soft_and_not_silent() {
        for (name, pcm) in super::all() {
            assert!(!pcm.is_empty() && pcm.len() < super::RATE as usize * 2, "{name}: {} samples", pcm.len());
            let peak = pcm.iter().fold(0.0f32, |a, &s| a.max(s.abs()));
            assert!(peak > 0.1 && peak <= 0.7, "{name}: peak {peak}");
            assert!(pcm.iter().all(|s| s.is_finite()), "{name} has a bad sample");
        }
    }

    #[test]
    fn every_player_shot_has_its_own_sound() {
        let sounds = super::all();
        for id in lw_shared::shot::PLAYER_SHOTS {
            assert!(sounds.contains_key(id), "no attack sound for {id}");
        }
    }
}

/// `LOTL_SOUND_DUMP=dir cargo test --release -p lw-client dump_sounds -- --ignored` writes
/// every placeholder as a .wav, to listen to them outside the game.
#[cfg(test)]
#[test]
#[ignore]
fn dump_sounds() {
    let dir = std::path::PathBuf::from(std::env::var("LOTL_SOUND_DUMP").unwrap_or_else(|_| "sound-dump".into()));
    std::fs::create_dir_all(&dir).unwrap();
    for (name, pcm) in all() {
        let data: Vec<u8> = pcm.iter().flat_map(|s| ((s * 32767.0) as i16).to_le_bytes()).collect();
        let mut v = b"RIFF".to_vec();
        v.extend((36 + data.len() as u32).to_le_bytes());
        v.extend(b"WAVEfmt ");
        v.extend(16u32.to_le_bytes());
        v.extend(1u16.to_le_bytes());
        v.extend(1u16.to_le_bytes());
        v.extend(RATE.to_le_bytes());
        v.extend((RATE * 2).to_le_bytes());
        v.extend(2u16.to_le_bytes());
        v.extend(16u16.to_le_bytes());
        v.extend(b"data");
        v.extend((data.len() as u32).to_le_bytes());
        v.extend(data);
        std::fs::write(dir.join(format!("{name}.wav")), v).unwrap();
    }
}
