//! A pretend sound device for testing anywhere: with LOTL_SOUND_WAV set to a file path, the
//! mixer runs in real time and what it would have played is written there as a .wav. It
//! exercises everything the Windows output does except the device itself.

use super::mixer::Mixer;
use super::{log, set_status, Cmd, Volumes, RATE};
use std::collections::HashMap;
use std::sync::mpsc::{channel, Sender, TryRecvError};
use std::time::{Duration, Instant};

pub fn start(sounds: HashMap<String, Vec<f32>>, volumes: Volumes, path: std::path::PathBuf) -> Option<Sender<Cmd>> {
    let (tx, rx) = channel::<Cmd>();
    std::thread::Builder::new()
        .name("sound".into())
        .spawn(move || {
            let mut mixer = Mixer::new(sounds, volumes);
            let mut pcm: Vec<i16> = Vec::new();
            let mut block = vec![0i16; 1024];
            let begun = Instant::now();
            let mut last_report = Instant::now();
            loop {
                loop {
                    match rx.try_recv() {
                        Ok(Cmd::Play { name, or, ch, gain, vary }) => mixer.play(&name, &or, ch, gain, vary),
                        Ok(Cmd::Volumes(v)) => mixer.volumes = v,
                        Ok(Cmd::Stop(name)) => mixer.stop(&name),
                        Ok(Cmd::Music(track, fade)) => mixer.music(track, fade),
                        Err(TryRecvError::Empty) => break,
                        Err(TryRecvError::Disconnected) => return,
                    }
                }
                // Keep pace with the clock, as a device would.
                while (pcm.len() / 2) as f64 / (RATE as f64) < begun.elapsed().as_secs_f64() {
                    mixer.fill(&mut block);
                    pcm.extend_from_slice(&block);
                }
                for note in mixer.notes.drain(..) {
                    log(&note);
                }
                if last_report.elapsed() > Duration::from_millis(500) {
                    last_report = Instant::now();
                    let line = mixer.status();
                    log(&line);
                    set_status(line);
                    let _ = std::fs::write(&path, wav(&pcm));
                }
                std::thread::sleep(Duration::from_millis(5));
            }
        })
        .ok()?;
    Some(tx)
}

fn wav(pcm: &[i16]) -> Vec<u8> {
    let data: Vec<u8> = pcm.iter().flat_map(|s| s.to_le_bytes()).collect();
    let mut v = b"RIFF".to_vec();
    v.extend((36 + data.len() as u32).to_le_bytes());
    v.extend(b"WAVEfmt ");
    v.extend(16u32.to_le_bytes());
    v.extend(1u16.to_le_bytes());
    v.extend(2u16.to_le_bytes());
    v.extend(RATE.to_le_bytes());
    v.extend((RATE * 4).to_le_bytes());
    v.extend(4u16.to_le_bytes());
    v.extend(16u16.to_le_bytes());
    v.extend(b"data");
    v.extend((data.len() as u32).to_le_bytes());
    v.extend(data);
    v
}
