//! Sound on Windows through winmm, declared by hand (no crates):
//!
//! - effects: a `waveOut` stream of 16-bit mono fed by the mixer, a few small blocks ahead;
//! - music: MCI (`mciSendStringW`), which plays mp3 (and wav) with the codecs Windows has, so
//!   the game needs no decoder of its own. Each track is an MCI device; a crossfade moves two
//!   devices' volumes, and a track faded out is paused, not closed, so it can carry on later.
//!
//! Commands arrive from the game on a channel and are passed to both threads.

use super::mixer::Mixer;
use super::{Cmd, Track, Volumes, RATE};
use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

#[repr(C)]
struct WaveFormatEx {
    format_tag: u16,
    channels: u16,
    samples_per_sec: u32,
    avg_bytes_per_sec: u32,
    block_align: u16,
    bits_per_sample: u16,
    cb_size: u16,
}

#[repr(C)]
struct WaveHdr {
    data: *mut i16,
    buffer_length: u32,
    bytes_recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut WaveHdr,
    reserved: usize,
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(out: *mut isize, device: u32, format: *const WaveFormatEx, callback: usize, instance: usize, flags: u32) -> u32;
    fn waveOutPrepareHeader(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
    fn waveOutWrite(h: isize, hdr: *mut WaveHdr, size: u32) -> u32;
    fn mciSendStringW(command: *const u16, ret: *mut u16, ret_len: u32, callback: isize) -> u32;
    fn timeBeginPeriod(ms: u32) -> u32;
}

const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
const WHDR_DONE: u32 = 1;
/// Blocks queued ahead, and samples in each: about 46 ms of sound in flight.
const BLOCKS: usize = 4;
const BLOCK: usize = 512;

/// Start the effects and music threads; the sender takes the game's commands. None if the
/// threads could not start.
pub fn start(sounds: HashMap<String, Vec<f32>>, volumes: Volumes) -> Option<Sender<Cmd>> {
    let (tx, rx) = channel::<Cmd>();
    let (fx_tx, fx_rx) = channel::<Cmd>();
    let (music_tx, music_rx) = channel::<Cmd>();
    unsafe {
        // Millisecond sleeps, so the effects thread can top its blocks up on time.
        timeBeginPeriod(1);
    }
    std::thread::Builder::new().name("sound".into()).spawn(move || effects(fx_rx, sounds, volumes)).ok()?;
    std::thread::Builder::new().name("music".into()).spawn(move || music(music_rx, volumes)).ok()?;
    // One thread hands each command to the one it is for (volumes to both).
    std::thread::Builder::new()
        .name("sound-commands".into())
        .spawn(move || {
            while let Ok(cmd) = rx.recv() {
                match cmd {
                    Cmd::Volumes(v) => {
                        let _ = fx_tx.send(Cmd::Volumes(v));
                        let _ = music_tx.send(Cmd::Volumes(v));
                    }
                    Cmd::Music(..) => {
                        let _ = music_tx.send(cmd);
                    }
                    Cmd::Play { .. } => {
                        let _ = fx_tx.send(cmd);
                    }
                }
            }
        })
        .ok()?;
    Some(tx)
}

fn effects(rx: Receiver<Cmd>, sounds: HashMap<String, Vec<f32>>, volumes: Volumes) {
    let mut mixer = Mixer::new(sounds, volumes);
    let format = WaveFormatEx { format_tag: 1, channels: 1, samples_per_sec: RATE, avg_bytes_per_sec: RATE * 2, block_align: 2, bits_per_sample: 16, cb_size: 0 };
    let mut out = 0isize;
    if unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, 0) } != 0 {
        log("waveOutOpen failed: no sound device, so no effects.");
        return;
    }
    // The blocks and their headers stay put for as long as the device lives (this thread's).
    let mut bufs: Vec<Vec<i16>> = (0..BLOCKS).map(|_| vec![0i16; BLOCK]).collect();
    let mut hdrs: Vec<WaveHdr> = bufs
        .iter_mut()
        .map(|b| WaveHdr { data: b.as_mut_ptr(), buffer_length: (BLOCK * 2) as u32, bytes_recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0 })
        .collect();
    let size = std::mem::size_of::<WaveHdr>() as u32;
    for h in hdrs.iter_mut() {
        unsafe {
            waveOutPrepareHeader(out, h, size);
        }
        // Prepared and free: marked done so the loop fills it first.
        h.flags |= WHDR_DONE;
    }
    loop {
        loop {
            match rx.try_recv() {
                Ok(Cmd::Play { name, or, ch, gain, vary }) => mixer.play(&name, &or, ch, gain, vary),
                Ok(Cmd::Volumes(v)) => mixer.volumes = v,
                Ok(Cmd::Music(..)) => {}
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(std::sync::mpsc::TryRecvError::Disconnected) => return,
            }
        }
        for (h, b) in hdrs.iter_mut().zip(bufs.iter_mut()) {
            // The driver sets "done" from its own thread.
            let flags = unsafe { std::ptr::read_volatile(&h.flags) };
            if flags & WHDR_DONE != 0 {
                mixer.fill(b);
                unsafe {
                    std::ptr::write_volatile(&mut h.flags, flags & !WHDR_DONE);
                    waveOutWrite(out, h, size);
                }
            }
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

// ---- Music ----------------------------------------------------------------------------------

/// With LOTL_SOUND_LOG set to a file's path (the game has no console), every music command
/// and its result, and any sound trouble, is added to that file.
fn log(line: &str) {
    if let Some(path) = std::env::var_os("LOTL_SOUND_LOG") {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Send an MCI command; returns its error code (0 is fine) and its answer.
fn mci(cmd: &str) -> (u32, String) {
    let mut ret = [0u16; 128];
    let err = unsafe { mciSendStringW(wide(cmd).as_ptr(), ret.as_mut_ptr(), ret.len() as u32, 0) };
    let n = ret.iter().position(|&c| c == 0).unwrap_or(ret.len());
    let answer = String::from_utf16_lossy(&ret[..n]);
    log(&format!("mci: {cmd} -> {err} {answer}"));
    (err, answer)
}

/// One open track.
struct Deck {
    alias: String,
    track: Track,
    /// Its fade, 0..=1, where it is heading, and how much it moves a second.
    level: f32,
    target: f32,
    rate: f32,
    /// The volume MCI was last told (0..=1000), to send only changes.
    sent: i32,
    paused: bool,
    /// MCI could not loop it with "repeat": it is started again when it stops.
    poll: bool,
    used: Instant,
}

impl Deck {
    fn open(track: Track, n: u32) -> Option<Deck> {
        let path = std::fs::canonicalize(&track.path).unwrap_or_else(|_| track.path.clone());
        // MCI does not take the \\?\ form that canonicalize gives.
        let path = path.to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let alias = format!("lotl_music{n}");
        let kind = if Path::new(&path).extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")) { "waveaudio" } else { "mpegvideo" };
        let (err, _) = mci(&format!("open \"{path}\" type {kind} alias {alias}"));
        if err != 0 {
            log(&format!("music: cannot open {path} (MCI error {err})"));
            return None;
        }
        let mut d = Deck { alias, track, level: 0.0, target: 0.0, rate: 1.0, sent: -1, paused: false, poll: false, used: Instant::now() };
        d.volume(0.0);
        let (err, _) = mci(&format!("play {} repeat", d.alias));
        if err != 0 {
            d.poll = true;
            mci(&format!("play {}", d.alias));
        }
        Some(d)
    }

    fn volume(&mut self, amp: f32) {
        // MCI's volume is linear in loudness, 0..=1000.
        let v = (amp.clamp(0.0, 1.0) * 1000.0).round() as i32;
        if v != self.sent {
            mci(&format!("setaudio {} volume to {v}", self.alias));
            self.sent = v;
        }
    }

    fn close(&self) {
        mci(&format!("close {}", self.alias));
    }
}

/// How loud music is before the sliders: the tracks are mastered loud, and music should sit
/// under the game.
const MUSIC_BASE: f32 = 0.55;
/// Tracks kept open (paused) to carry on later.
const KEEP: usize = 4;

fn music(rx: Receiver<Cmd>, volumes: Volumes) {
    let mut amp = volumes.music_amp();
    let mut decks: Vec<Deck> = Vec::new();
    let mut opened = 0u32;
    let mut last = Instant::now();
    let mut last_poll = Instant::now();
    loop {
        match rx.recv_timeout(Duration::from_millis(30)) {
            Ok(Cmd::Volumes(v)) => amp = v.music_amp(),
            Ok(Cmd::Music(track, fade)) => {
                let rate = 1.0 / fade.max(0.05);
                for d in decks.iter_mut() {
                    d.target = 0.0;
                    d.rate = rate;
                }
                if let Some(track) = track {
                    let at = decks.iter().position(|d| d.track.path == track.path);
                    let at = match at {
                        Some(k) => Some(k),
                        None => {
                            opened += 1;
                            Deck::open(track.clone(), opened).map(|d| {
                                decks.push(d);
                                decks.len() - 1
                            })
                        }
                    };
                    if let Some(k) = at {
                        let d = &mut decks[k];
                        d.track = track;
                        d.target = 1.0;
                        d.rate = rate;
                        d.used = Instant::now();
                        if d.paused {
                            mci(&format!("resume {}", d.alias));
                            d.paused = false;
                        }
                    }
                }
            }
            Ok(Cmd::Play { .. }) | Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => {
                for d in &decks {
                    d.close();
                }
                return;
            }
        }
        let dt = last.elapsed().as_secs_f32().min(0.25);
        last = Instant::now();
        let poll = last_poll.elapsed() > Duration::from_secs(1);
        if poll {
            last_poll = Instant::now();
        }
        for d in decks.iter_mut() {
            let step = d.rate * dt;
            d.level = if d.level < d.target { (d.level + step).min(d.target) } else { (d.level - step).max(d.target) };
            // Equal-power fades: the sum of a crossfade does not dip in the middle.
            let shaped = (d.level * std::f32::consts::FRAC_PI_2).sin();
            d.volume(shaped * amp * MUSIC_BASE * d.track.gain);
            if d.level == 0.0 && d.target == 0.0 && !d.paused {
                mci(&format!("pause {}", d.alias));
                d.paused = true;
            }
            if poll && d.poll && !d.paused && mci(&format!("status {} mode", d.alias)).1.trim() == "stopped" {
                mci(&format!("play {} from 0", d.alias));
            }
        }
        // Too many kept: close the longest unused of the silent ones.
        if decks.len() > KEEP {
            if let Some(k) = (0..decks.len()).filter(|&k| decks[k].paused).min_by_key(|&k| decks[k].used) {
                decks.remove(k).close();
            }
        }
    }
}
