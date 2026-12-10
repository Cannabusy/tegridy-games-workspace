//! The effects mixer: mono voices, each on a volume channel, summed into 16-bit samples. The
//! system's sound output (`win32.rs`) asks it for a block at a time.

use super::{Channel, Volumes, RATE};
use std::collections::HashMap;
use std::sync::Arc;

/// Sounds playing at once; past this the oldest stops.
const MAX_VOICES: usize = 24;
/// The same sound again sooner than this (in samples) is skipped: rapid fire does not stack.
const RETRIGGER: u64 = RATE as u64 / 33;

struct Voice {
    pcm: Arc<[f32]>,
    pos: f64,
    step: f64,
    gain: f32,
    ch: Channel,
}

pub struct Mixer {
    sounds: HashMap<String, Arc<[f32]>>,
    voices: Vec<Voice>,
    pub volumes: Volumes,
    /// Samples mixed so far, and when each sound last started.
    clock: u64,
    started: HashMap<String, u64>,
    seed: u32,
}

impl Mixer {
    pub fn new(sounds: HashMap<String, Vec<f32>>, volumes: Volumes) -> Mixer {
        let sounds = sounds.into_iter().map(|(k, v)| (k, Arc::from(v))).collect();
        Mixer { sounds, voices: Vec::new(), volumes, clock: 0, started: HashMap::new(), seed: 0x2545_F491 }
    }

    /// Start a sound by name (or `or` when there is none by that name). `vary` plays it a
    /// touch higher or lower each time, so repeats do not sound machine-made.
    pub fn play(&mut self, name: &str, or: &str, ch: Channel, gain: f32, vary: bool) {
        let Some((key, pcm)) = self.sounds.get_key_value(name).or_else(|| self.sounds.get_key_value(or)).or_else(|| self.sounds.get_key_value("attack").filter(|_| ch == Channel::Effects)).map(|(k, p)| (k.clone(), p.clone())) else { return };
        if self.started.get(&key).is_some_and(|&at| self.clock.saturating_sub(at) < RETRIGGER) {
            return;
        }
        self.started.insert(key, self.clock);
        let step = if vary {
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 17;
            self.seed ^= self.seed << 5;
            1.0 + ((self.seed % 1000) as f64 / 1000.0 - 0.5) * 0.08
        } else {
            1.0
        };
        if self.voices.len() >= MAX_VOICES {
            self.voices.remove(0);
        }
        self.voices.push(Voice { pcm, pos: 0.0, step, gain, ch });
    }

    #[cfg(test)]
    pub fn playing(&self) -> usize {
        self.voices.len()
    }

    /// Mix the next `out.len()` samples.
    pub fn fill(&mut self, out: &mut [i16]) {
        let mut acc = vec![0.0f32; out.len()];
        let vol = self.volumes;
        self.voices.retain_mut(|v| {
            let g = v.gain * vol.of(v.ch);
            let last = v.pcm.len() - 1;
            for a in acc.iter_mut() {
                let k = v.pos as usize;
                if k >= last {
                    return false;
                }
                let t = (v.pos - k as f64) as f32;
                *a += (v.pcm[k] + (v.pcm[k + 1] - v.pcm[k]) * t) * g;
                v.pos += v.step;
            }
            true
        });
        for (o, a) in out.iter_mut().zip(acc) {
            *o = (soft_clip(a) * 32767.0) as i16;
        }
        self.clock += out.len() as u64;
    }
}

/// Untouched below 0.75; above, bent smoothly towards 1 instead of cracking.
fn soft_clip(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.75 {
        x
    } else {
        x.signum() * (0.75 + 0.25 * ((a - 0.75) / 0.25).tanh())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mixer() -> Mixer {
        let mut s = HashMap::new();
        s.insert("beep".to_string(), vec![0.5; 1000]);
        s.insert("long".to_string(), vec![0.1; 5000]);
        Mixer::new(s, Volumes { master: 100, music: 100, effects: 100, ui: 100, voice: 100 })
    }

    #[test]
    fn plays_then_ends() {
        let mut m = mixer();
        m.play("beep", "", Channel::Effects, 1.0, false);
        let mut out = [0i16; 600];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| (s - 16383).abs() <= 1));
        m.fill(&mut out);
        m.fill(&mut out);
        assert_eq!(m.playing(), 0);
    }

    #[test]
    fn channels_follow_their_volume_and_unknown_names_fall_back() {
        let mut m = mixer();
        m.volumes.ui = 0;
        m.play("beep", "", Channel::Ui, 1.0, false);
        let mut out = [0i16; 100];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s == 0));
        m.play("missing", "", Channel::Effects, 1.0, false);
        assert_eq!(m.playing(), 1);
        m.play("missing", "beep", Channel::Effects, 1.0, false);
        // The fallback is "beep", which just started on the interface channel: too soon.
        assert_eq!(m.playing(), 1);
    }

    #[test]
    fn rapid_repeats_do_not_stack() {
        let mut m = mixer();
        m.play("long", "", Channel::Effects, 1.0, true);
        m.play("long", "", Channel::Effects, 1.0, true);
        assert_eq!(m.playing(), 1);
        let mut out = vec![0i16; RETRIGGER as usize];
        m.fill(&mut out);
        m.play("long", "", Channel::Effects, 1.0, true);
        assert_eq!(m.playing(), 2);
    }

    #[test]
    fn loud_sums_never_wrap() {
        let mut m = mixer();
        for k in 0..10 {
            m.clock += RETRIGGER * k;
            m.play("beep", "", Channel::Effects, 1.0, false);
        }
        let mut out = [0i16; 10];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s > 30000));
    }
}
