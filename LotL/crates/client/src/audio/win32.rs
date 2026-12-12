//! Sound on Windows through winmm, declared by hand (no crates): one `waveOut` stream of
//! 16-bit stereo at `RATE`, fed by the mixer (music and effects together) a few small blocks
//! ahead, on a thread of its own that takes the game's commands from a channel.

use super::mixer::Mixer;
use super::{Cmd, Volumes, RATE};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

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
    fn timeBeginPeriod(ms: u32) -> u32;
}

const WAVE_MAPPER: u32 = 0xFFFF_FFFF;
const WHDR_DONE: u32 = 1;
/// Blocks queued ahead, and stereo frames in each: about 53 ms of sound in flight.
const BLOCKS: usize = 5;
const BLOCK: usize = 512;

/// Start the sound thread; the sender takes the game's commands. None if it could not start.
pub fn start(sounds: HashMap<String, Vec<f32>>, volumes: Volumes) -> Option<Sender<Cmd>> {
    let (tx, rx) = channel::<Cmd>();
    unsafe {
        // Millisecond sleeps, so the thread can top its blocks up on time.
        timeBeginPeriod(1);
    }
    std::thread::Builder::new().name("sound".into()).spawn(move || run(rx, sounds, volumes)).ok()?;
    Some(tx)
}

use super::{log, set_status};

fn run(rx: Receiver<Cmd>, sounds: HashMap<String, Vec<f32>>, volumes: Volumes) {
    let mut mixer = Mixer::new(sounds, volumes);
    let format = WaveFormatEx { format_tag: 1, channels: 2, samples_per_sec: RATE, avg_bytes_per_sec: RATE * 4, block_align: 4, bits_per_sample: 16, cb_size: 0 };
    let mut out = 0isize;
    if unsafe { waveOutOpen(&mut out, WAVE_MAPPER, &format, 0, 0, 0) } != 0 {
        log("sound: waveOutOpen failed: no sound device, so no sound");
        set_status("sound: no sound device".into());
        return;
    }
    log("sound: device open, 48 kHz stereo");
    let mut last_report = std::time::Instant::now();
    let mut last_log = std::time::Instant::now();
    // The blocks and their headers stay put for as long as the device lives (this thread's).
    let mut bufs: Vec<Vec<i16>> = (0..BLOCKS).map(|_| vec![0i16; BLOCK * 2]).collect();
    let mut hdrs: Vec<WaveHdr> = bufs
        .iter_mut()
        .map(|b| WaveHdr { data: b.as_mut_ptr(), buffer_length: (BLOCK * 4) as u32, bytes_recorded: 0, user: 0, flags: 0, loops: 0, next: std::ptr::null_mut(), reserved: 0 })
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
                Ok(Cmd::Stop(name)) => mixer.stop(&name),
                Ok(Cmd::Music(track, fade)) => mixer.music(track, fade),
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
        for note in mixer.notes.drain(..) {
            log(&note);
        }
        if last_report.elapsed() > Duration::from_millis(500) {
            last_report = std::time::Instant::now();
            let line = mixer.status();
            if last_log.elapsed() > Duration::from_secs(20) {
                last_log = std::time::Instant::now();
                log(&line);
            }
            set_status(line);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

