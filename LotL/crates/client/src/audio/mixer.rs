//! The mixer: music (decoded here from mp3, crossfading between tracks) and sound effects
//! (mono voices, each on a volume channel), summed into 16-bit stereo. The system's sound
//! output (`win32.rs`) asks it for a block at a time.

use super::mp3;
use super::{Channel, Track, Volumes, RATE};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;

/// Sounds playing at once; past this the oldest stops.
const MAX_VOICES: usize = 24;
/// The same sound again sooner than this (in samples) is skipped: rapid fire does not stack.
const RETRIGGER: u64 = RATE as u64 / 33;
/// Music tracks kept (paused) to carry on where they were.
const KEEP: usize = 4;

struct Voice {
    name: String,
    pcm: Arc<[f32]>,
    pos: f64,
    step: f64,
    gain: f32,
    ch: Channel,
}

/// One music track: its decoder, its place in it, and its fade.
struct Deck {
    path: PathBuf,
    data: Arc<[u8]>,
    src: mp3::Stream,
    /// The tracks that follow this one (a playlist). When it ends with none left, it loops.
    then: Vec<Track>,
    /// Ended with a playlist waiting (the mixer starts the next one).
    done: bool,
    /// Decoded frames not yet played, and the position among them (resampled to `RATE`).
    frames: Vec<[f32; 2]>,
    at: f64,
    step: f64,
    gain: f32,
    /// The fade (0..=1), where it is heading, and how far it moves a second.
    level: f32,
    target: f32,
    speed: f32,
    /// Mixer clock when it was last wanted, to drop the longest unused.
    used: u64,
}

impl Deck {
    fn next(&mut self) -> [f32; 2] {
        if self.done {
            return [0.0; 2];
        }
        while self.at as usize + 1 >= self.frames.len() {
            let done = (self.at as usize).min(self.frames.len().saturating_sub(1));
            self.frames.drain(..done);
            self.at -= done as f64;
            let wraps = self.src.wraps;
            if !self.src.next_into(&mut self.frames) {
                return [0.0; 2];
            }
            // The stream carries on from its start by itself (a loop). With a playlist behind
            // it, the end is the end: stop here and let the mixer start the next track.
            if self.src.wraps != wraps && !self.then.is_empty() {
                self.done = true;
                return [0.0; 2];
            }
        }
        let k = self.at as usize;
        let t = (self.at - k as f64) as f32;
        let (a, b) = (self.frames[k], self.frames[k + 1]);
        self.at += self.step;
        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
    }
}

pub struct Mixer {
    sounds: HashMap<String, Arc<[f32]>>,
    voices: Vec<Voice>,
    pub volumes: Volumes,
    /// Samples mixed so far, and when each sound last started.
    clock: u64,
    started: HashMap<String, u64>,
    seed: u32,
    decks: Vec<Deck>,
    /// Music files read so far, those being read, and the track waiting for its file.
    files: HashMap<PathBuf, Arc<[u8]>>,
    reading: HashSet<PathBuf>,
    wanted: Option<(Track, f32)>,
    read_tx: Sender<(PathBuf, Option<Arc<[u8]>>)>,
    read_rx: Receiver<(PathBuf, Option<Arc<[u8]>>)>,
    /// Problems worth a line in the sound log.
    pub notes: Vec<String>,
    /// The loudest music sample since the last status, before the volume sliders.
    music_peak: f32,
    /// Music's dip under voice lines: 1 normal, down to `DUCK` while one speaks.
    duck: f32,
}

/// How far music dips while a voice line plays, so the words come through.
const DUCK: f32 = 0.4;

/// Music under the sliders: full scale, the tracks are mastered for it.
const MUSIC_BASE: f32 = 1.0;

impl Mixer {
    pub fn new(sounds: HashMap<String, Vec<f32>>, volumes: Volumes) -> Mixer {
        let sounds = sounds.into_iter().map(|(k, v)| (k, Arc::from(v))).collect();
        let (read_tx, read_rx) = channel();
        Mixer {
            sounds,
            voices: Vec::new(),
            volumes,
            clock: 0,
            started: HashMap::new(),
            seed: 0x2545_F491,
            decks: Vec::new(),
            files: HashMap::new(),
            reading: HashSet::new(),
            wanted: None,
            read_tx,
            read_rx,
            notes: Vec::new(),
            music_peak: 0.0,
            duck: 1.0,
        }
    }

    /// Start a sound by name (or `or` when there is none by that name). `vary` plays it a
    /// touch higher or lower each time, so repeats do not sound machine-made.
    pub fn play(&mut self, name: &str, or: &str, ch: Channel, gain: f32, vary: bool) {
        let found = self.sounds.get_key_value(name).or_else(|| self.sounds.get_key_value(or)).or_else(|| self.sounds.get_key_value("attack").filter(|_| ch == Channel::Effects));
        let Some((key, pcm)) = found.map(|(k, p)| (k.clone(), p.clone())) else { return };
        if self.started.get(&key).is_some_and(|&at| self.clock.saturating_sub(at) < RETRIGGER) {
            return;
        }
        self.started.insert(key.clone(), self.clock);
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
        self.voices.push(Voice { name: key, pcm, pos: 0.0, step, gain, ch });
    }

    /// Stop every playing copy of a sound.
    pub fn stop(&mut self, name: &str) {
        self.voices.retain(|v| v.name != name);
    }

    #[cfg(test)]
    pub fn playing(&self) -> usize {
        self.voices.len()
    }

    /// Crossfade to `track` (none: silence) over `fade` seconds. A track not read yet is read
    /// on another thread and fades in once it is ready.
    pub fn music(&mut self, track: Option<Track>, fade: f32) {
        let speed = 1.0 / fade.max(0.05);
        for d in self.decks.iter_mut() {
            d.target = 0.0;
            d.speed = speed;
        }
        self.wanted = None;
        let Some(track) = track else { return };
        if let Some(d) = self.decks.iter_mut().find(|d| d.path == track.path) {
            d.target = 1.0;
            d.speed = speed;
            d.gain = track.gain;
            d.used = self.clock;
            d.then = track.then.clone();
            if d.done {
                if let Ok(src) = mp3::Stream::new(d.data.clone()) {
                    d.src = src;
                    d.frames.clear();
                    d.at = 0.0;
                }
                d.done = false;
            }
        } else if self.files.contains_key(&track.path) {
            self.open(track, speed);
        } else {
            if self.reading.insert(track.path.clone()) {
                let (tx, path) = (self.read_tx.clone(), track.path.clone());
                std::thread::spawn(move || {
                    let data = lw_shared::pak::read(&path).ok().map(Arc::from);
                    let _ = tx.send((path, data));
                });
            }
            self.wanted = Some((track, speed));
        }
    }

    fn open(&mut self, track: Track, speed: f32) {
        let Some(data) = self.files.get(&track.path).cloned() else { return };
        match mp3::Stream::new(data.clone()) {
            Ok(src) => {
                self.notes.push(format!("music: playing {} ({} Hz, {} channels)", track.path.display(), src.rate, src.channels));
                let step = src.rate as f64 / RATE as f64;
                self.decks.push(Deck { path: track.path, data, then: track.then, done: false, src, frames: Vec::new(), at: 0.0, step, gain: track.gain, level: 0.0, target: 1.0, speed, used: self.clock });
            }
            Err(e) => self.notes.push(format!("music: {}: {e}", track.path.display())),
        }
        // Too many kept: drop the longest unused of the silent ones.
        if self.decks.len() > KEEP {
            if let Some(k) = (0..self.decks.len()).filter(|&k| self.decks[k].level == 0.0 && self.decks[k].target == 0.0).min_by_key(|&k| self.decks[k].used) {
                self.decks.remove(k);
            }
        }
    }

    /// One line on what is playing, for the F3 panel and the log.
    pub fn status(&mut self) -> String {
        let v = self.volumes;
        let now = self.decks.iter().filter(|d| d.target > 0.0).map(|d| d.path.file_name().map(|f| f.to_string_lossy().into_owned()).unwrap_or_default()).collect::<Vec<_>>().join(", ");
        let peak = std::mem::take(&mut self.music_peak);
        let state = if !self.reading.is_empty() {
            "loading".to_string()
        } else if now.is_empty() {
            "none".to_string()
        } else {
            format!("{now} (peak {:.0}%, out {:.1}%)", peak * 100.0, peak * v.music_amp() * 100.0)
        };
        format!("sound: music {state}; vol master {} music {} fx {}; {} sfx", v.master, v.music, v.effects, self.voices.len())
    }

    /// Mix the next `out.len() / 2` stereo frames (left, right, left, ...).
    pub fn fill(&mut self, out: &mut [i16]) {
        while let Ok((path, data)) = self.read_rx.try_recv() {
            self.reading.remove(&path);
            match data {
                Some(d) => {
                    self.files.insert(path.clone(), d);
                }
                None => self.notes.push(format!("music: cannot read {}", path.display())),
            }
            if let Some((track, speed)) = self.wanted.take() {
                if track.path == path {
                    self.open(track, speed);
                } else {
                    self.wanted = Some((track, speed));
                }
            }
        }
        let frames = out.len() / 2;
        let mut acc = vec![[0.0f32; 2]; frames];
        let vol = self.volumes;
        // Music dips (over a quarter second) while a voice line plays.
        let speaking = self.voices.iter().any(|v| v.ch == Channel::Voice);
        let duck_to = if speaking { DUCK } else { 1.0 };
        let duck_from = self.duck;
        self.duck = if speaking { (duck_from - frames as f32 / (RATE as f32 * 0.25)).max(duck_to) } else { (duck_from + frames as f32 / (RATE as f32 * 0.5)).min(duck_to) };
        let music = vol.music_amp() * MUSIC_BASE;
        let duck_step = (self.duck - duck_from) / frames.max(1) as f32;
        for d in self.decks.iter_mut() {
            if d.level == 0.0 && d.target == 0.0 {
                // Silent: paused where it is, to carry on later.
                continue;
            }
            let step = d.speed / RATE as f32;
            for (i, a) in acc.iter_mut().enumerate() {
                let duck = duck_from + duck_step * i as f32;
                d.level = if d.level < d.target { (d.level + step).min(d.target) } else { (d.level - step).max(d.target) };
                // Equal-power fades: a crossfade does not dip in the middle.
                let g = (d.level * std::f32::consts::FRAC_PI_2).sin() * d.gain * music * duck;
                let s = d.next();
                self.music_peak = self.music_peak.max(s[0].abs() * d.level);
                a[0] += s[0] * g;
                a[1] += s[1] * g;
            }
        }
        // A track that ended with a playlist behind it: on to the next.
        if let Some(k) = self.decks.iter().position(|d| d.done && d.target > 0.0) {
            let mut rest = std::mem::take(&mut self.decks[k].then);
            self.decks[k].done = false;
            if !rest.is_empty() {
                let mut next = rest.remove(0);
                next.then = rest;
                self.music(Some(next), 1.5);
            }
        }
        self.voices.retain_mut(|v| {
            let g = v.gain * vol.of(v.ch);
            let last = v.pcm.len() - 1;
            for a in acc.iter_mut() {
                let k = v.pos as usize;
                if k >= last {
                    return false;
                }
                let t = (v.pos - k as f64) as f32;
                let s = (v.pcm[k] + (v.pcm[k + 1] - v.pcm[k]) * t) * g;
                a[0] += s;
                a[1] += s;
                v.pos += v.step;
            }
            true
        });
        for (o, a) in out.chunks_exact_mut(2).zip(acc) {
            o[0] = (soft_clip(a[0]) * 32767.0) as i16;
            o[1] = (soft_clip(a[1]) * 32767.0) as i16;
        }
        self.clock += frames as u64;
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

    fn loud() -> Volumes {
        Volumes { master: 100, music: 100, effects: 100, ui: 100, voice: 100 }
    }

    fn mixer() -> Mixer {
        let mut s = HashMap::new();
        s.insert("beep".to_string(), vec![0.5; 1000]);
        s.insert("long".to_string(), vec![0.1; 5000]);
        Mixer::new(s, loud())
    }

    #[test]
    fn plays_then_ends_on_both_sides() {
        let mut m = mixer();
        m.play("beep", "", Channel::Effects, 1.0, false);
        let mut out = [0i16; 1200];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| (s - 16383).abs() <= 1));
        m.fill(&mut out);
        assert_eq!(m.playing(), 0);
    }

    #[test]
    fn channels_follow_their_volume_and_unknown_names_fall_back() {
        let mut m = mixer();
        m.volumes.ui = 0;
        m.play("beep", "", Channel::Ui, 1.0, false);
        let mut out = [0i16; 200];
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
        let mut out = vec![0i16; RETRIGGER as usize * 2];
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
        let mut out = [0i16; 20];
        m.fill(&mut out);
        assert!(out.iter().all(|&s| s > 30000));
    }

    fn rms(out: &[i16]) -> f64 {
        (out.iter().map(|&s| (s as f64).powi(2)).sum::<f64>() / out.len() as f64).sqrt()
    }

    /// Fill until the file has been read on its thread.
    fn run(m: &mut Mixer, secs: f32) -> Vec<i16> {
        let mut all = Vec::new();
        let mut out = vec![0i16; 1024];
        let blocks = (secs * RATE as f32 / 512.0) as usize;
        for _ in 0..blocks {
            m.fill(&mut out);
            all.extend_from_slice(&out);
            if !m.reading.is_empty() {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
        }
        all
    }

    #[test]
    fn music_fades_in_crossfades_and_falls_silent() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/music");
        let mut m = mixer();
        m.music(Some(Track { path: dir.join("Loop1.mp3"), gain: 1.0, then: Vec::new() }), 0.5);
        let a = run(&mut m, 3.0);
        assert!(rms(&a[a.len() / 2..]) > 1000.0, "lobby music is playing: rms {}", rms(&a[a.len() / 2..]));
        m.music(Some(Track { path: dir.join("Dungeon.mp3"), gain: 1.0, then: Vec::new() }), 0.5);
        run(&mut m, 2.0);
        assert_eq!(m.decks.len(), 2);
        assert!(m.decks.iter().any(|d| d.path.ends_with("Loop1.mp3") && d.level == 0.0), "lobby faded out");
        m.volumes.music = 0;
        let quiet = run(&mut m, 0.5);
        assert!(quiet.iter().all(|&s| s == 0));
        m.volumes.music = 100;
        m.music(None, 0.2);
        run(&mut m, 0.5);
        let after = run(&mut m, 0.2);
        assert!(after.iter().all(|&s| s == 0));
        assert!(m.notes.iter().all(|n| n.contains("playing")), "{:?}", m.notes);
    }

    /// A mixer with the lobby track already read, so the music starts on the first fill
    /// whatever the machine's load (no reader thread, no wall clock).
    fn mixer_with_lobby() -> Mixer {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/music/Loop1.mp3");
        let mut m = mixer();
        m.files.insert(path.clone(), Arc::from(lw_shared::pak::read(&path).expect("lobby track")));
        m.music(Some(Track { path, gain: 1.0, then: Vec::new() }), 0.1);
        m
    }

    #[test]
    fn voice_lines_duck_the_music_and_can_be_cut_off() {
        // Two mixers play the same samples of the same track; only one hears a (silent) voice,
        // so any difference in level is the duck alone, not the music getting louder or quieter.
        let (mut plain, mut m) = (mixer_with_lobby(), mixer_with_lobby());
        m.sounds.insert("voice/hello".into(), Arc::from(vec![0.0f32; RATE as usize * 3]));
        run(&mut plain, 4.0);
        run(&mut m, 4.0);
        m.play("voice/hello", "", Channel::Voice, 1.0, false);
        run(&mut plain, 0.5);
        run(&mut m, 0.5);
        let before = rms(&run(&mut plain, 1.0));
        let ducked = rms(&run(&mut m, 1.0));
        assert!(before > 300.0, "lobby music is playing: rms {before}");
        assert!((ducked / before - DUCK as f64).abs() < 0.02, "music dips to {DUCK} under a voice: {before} -> {ducked}");
        m.stop("voice/hello");
        assert_eq!(m.playing(), 0);
        run(&mut m, 1.0);
        assert!((m.duck - 1.0).abs() < 1e-6);
    }

    #[test]
    fn a_missing_track_is_noted_not_fatal() {
        let mut m = mixer();
        m.music(Some(Track { path: "no-such-track.mp3".into(), gain: 1.0, then: Vec::new() }), 0.5);
        run(&mut m, 0.3);
        assert!(!m.notes.is_empty());
    }
}
