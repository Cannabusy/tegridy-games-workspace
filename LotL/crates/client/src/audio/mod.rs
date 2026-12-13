//! Sound and music.
//!
//! - Music follows where you are: the menus, Pocket Dim, your hideout, each region of a realm,
//!   each dungeon (its boss music the whole way through), realm elites and the world event's
//!   boss. `content/music/music.cfg` maps places to tracks (see the comments in it); a new
//!   place changes track with a crossfade.
//! - Effects: your own attacks, abilities and drinks, and the interface. Placeholder sounds are made
//!   here by code (`synth.rs`); a `.wav` in `content/sounds/` with the same name replaces one.
//!   Only the local player's actions are ever played, never other players', residents' or
//!   monsters'.
//! - Volumes: master, music, effects, interface and voice (voice lines come later), from
//!   Settings > Sound.
//!
//! Everything is mixed here (`mixer.rs`), music included: the mp3s are decoded by the game's
//! own decoder (`mp3.rs`), so nothing depends on the system's codecs. Playback is Windows only,
//! one `waveOut` stream through winmm with no crates (`win32.rs`). Everywhere else, and in
//! headless runs, every call here does nothing.

// Off Windows nothing plays, so the mixer and the sounds go unused outside tests.
#![cfg_attr(not(windows), allow(dead_code))]

mod mixer;
mod null;
mod mp3;
mod mp3_tables;
mod synth;
mod wav;
#[cfg(any(windows, lw_wincheck))]
mod win32;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Sender;
use std::sync::OnceLock;

/// The mixer's sample rate (stereo out; effects are mono).
pub const RATE: u32 = 48_000;

/// The volume channels, in percent.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Volumes {
    pub master: u32,
    pub music: u32,
    pub effects: u32,
    pub ui: u32,
    pub voice: u32,
}

impl Default for Volumes {
    fn default() -> Volumes {
        // Music was far too quiet at first (master 70, music 50 came out near -45 dB): music
        // sits near -22 dB on average (Austin: 80 was a little loud). Defaults are Austin's own
        // levels (2026-12-12).
        Volumes { master: 100, music: 30, effects: 30, ui: 30, voice: 35 }
    }
}

impl Volumes {
    /// A slider's percent as a loudness factor: squared, so the slider feels even.
    fn amp(pct: u32) -> f32 {
        let p = pct.min(100) as f32 / 100.0;
        p * p
    }

    fn master(&self) -> f32 {
        Volumes::amp(self.master)
    }

    /// The factor for a channel, master included.
    pub fn of(&self, ch: Channel) -> f32 {
        self.master()
            * Volumes::amp(match ch {
                Channel::Effects => self.effects,
                Channel::Ui => self.ui,
                Channel::Voice => self.voice,
            })
    }

    pub fn music_amp(&self) -> f32 {
        self.master() * Volumes::amp(self.music)
    }
}

/// Which volume a sound effect answers to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Channel {
    Effects,
    Ui,
    Voice,
}

pub(crate) enum Cmd {
    /// A sound by name; `or` is played if there is none by that name.
    Play { name: String, or: String, ch: Channel, gain: f32, vary: bool },
    Volumes(Volumes),
    /// Stop every playing copy of this sound.
    Stop(String),
    /// Crossfade to this track (none: silence) over this many seconds.
    Music(Option<Track>, f32),
}

/// A music file and how loud it is.
#[derive(Clone, PartialEq, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub gain: f32,
}

static OUT: OnceLock<Sender<Cmd>> = OnceLock::new();
/// What the sound is doing, for the F3 panel (set by the sound thread).
static STATUS: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// `sound.log` beside the game: what sound did at start and any trouble since.
static LOG: OnceLock<PathBuf> = OnceLock::new();

/// One line of sound status for the F3 panel.
pub fn status() -> String {
    let s = STATUS.lock().map(|s| s.clone()).unwrap_or_default();
    if s.is_empty() {
        "sound: off (no sound in this build or run)".into()
    } else {
        s
    }
}

pub(crate) fn set_status(s: String) {
    if let Ok(mut st) = STATUS.lock() {
        *st = s;
    }
}

/// Add a line to `sound.log` (and LOTL_SOUND_LOG, if set).
pub(crate) fn log(line: &str) {
    use std::io::Write;
    let paths = LOG.get().cloned().into_iter().chain(std::env::var_os("LOTL_SOUND_LOG").map(PathBuf::from));
    for path in paths {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) {
            let _ = writeln!(f, "{line}");
        }
    }
}

fn send(cmd: Cmd) {
    if let Some(tx) = OUT.get() {
        let _ = tx.send(cmd);
    }
}

/// Start sound: on Windows with a window, the mixer and the music player. Elsewhere nothing
/// plays and every call is ignored.
pub fn start(content: &Path, volumes: Volumes, on: bool, log_file: PathBuf) {
    // Testing anywhere (headless too): the mixer into a .wav instead of a device.
    if let Some(wav) = std::env::var_os("LOTL_SOUND_WAV") {
        let _ = std::fs::write(&log_file, "");
        let _ = LOG.set(log_file);
        if let Some(tx) = null::start(load_sounds(&content.join("sounds")), volumes, wav.into()) {
            let _ = OUT.set(tx);
        }
        return;
    }
    if !on {
        return;
    }
    // A fresh log each start.
    let _ = std::fs::write(&log_file, "");
    let _ = LOG.set(log_file);
    #[cfg(windows)]
    {
        let sounds = load_sounds(&content.join("sounds"));
        let music = content.join("music");
        log(&format!("sound: {} effects; music folder {} ({}); volumes {:?}", sounds.len(), music.display(), if lw_shared::pak::is_file(music.join("music.cfg")) { "music.cfg found" } else { "NO music.cfg" }, volumes));
        match win32::start(sounds, volumes) {
            Some(tx) => {
                let _ = OUT.set(tx);
            }
            None => log("sound: the sound thread did not start"),
        }
    }
    #[cfg(not(windows))]
    let _ = (content, volumes);
}

/// The effects: the placeholders made by code, then any `.wav` in `dir` by the same name (or
/// a new one), and voice lines from `dir/voice` as `voice/<name>`.
pub fn load_sounds(dir: &Path) -> HashMap<String, Vec<f32>> {
    let mut all = synth::all();
    for (sub, prefix) in [(dir.to_path_buf(), ""), (dir.join("voice"), "voice/")] {
        let Ok(rd) = lw_shared::pak::read_dir(&sub) else { continue };
        for p in rd {
            let ext = p.extension().and_then(|x| x.to_str()).map(|x| x.to_ascii_lowercase()).unwrap_or_default();
            if ext != "wav" && ext != "mp3" {
                continue;
            }
            if let (Some(stem), Ok(bytes)) = (p.file_stem().and_then(|s| s.to_str()), lw_shared::pak::read(&p)) {
                let pcm = if ext == "wav" { wav::decode(&bytes, RATE) } else { mp3::decode_mono(&bytes).map(|(pcm, hz)| wav::resample(&pcm, hz, RATE)) };
                match pcm {
                    Ok(pcm) => {
                        all.insert(format!("{prefix}{stem}"), pcm);
                    }
                    Err(err) => log(&format!("{}: {err}", p.display())),
                }
            }
        }
    }
    all
}

pub fn set_volumes(v: Volumes) {
    log(&format!("volumes {v:?}"));
    send(Cmd::Volumes(v));
}

/// Your own attack, by the shot it fires; `family` is the weapon family's usual shot, whose
/// sound plays when that shot has none of its own.
pub fn attack(shot: &str, family: &str) {
    if OUT.get().is_some() {
        send(Cmd::Play { name: shot.to_string(), or: family.to_string(), ch: Channel::Effects, gain: 1.0, vary: true });
    }
}

/// Your own ability: `cast-<shot id>`, or `cast-heal` for one that fires nothing.
pub fn cast(shot: Option<&str>) {
    let name = shot.map_or("cast-heal".to_string(), |s| format!("cast-{s}"));
    send(Cmd::Play { name, or: "attack".into(), ch: Channel::Effects, gain: 1.0, vary: false });
}

/// Drinking a potion or an elixir: a quiet sip (`content/sounds/potion.wav`).
pub fn sip() {
    send(Cmd::Play { name: "potion".into(), or: String::new(), ch: Channel::Effects, gain: 1.0, vary: true });
}

/// An interface sound.
pub fn ui(name: &'static str) {
    send(Cmd::Play { name: name.to_string(), or: String::new(), ch: Channel::Ui, gain: 1.0, vary: false });
}

/// A voice line, `content/sounds/voice/<name>.wav` or `.mp3`. Music dips under it.
pub fn voice(name: &str) {
    log(&format!("voice: {name}"));
    send(Cmd::Play { name: format!("voice/{name}"), or: String::new(), ch: Channel::Voice, gain: 1.0, vary: false });
}

/// Cut a voice line short.
pub fn stop_voice(name: &str) {
    send(Cmd::Stop(format!("voice/{name}")));
}

// ---- Music --------------------------------------------------------------------------------

/// `music.cfg`: which tracks each place plays, and how loud each track is.
#[derive(Default, Debug)]
pub struct MusicMap {
    dir: PathBuf,
    places: HashMap<String, Vec<String>>,
    gains: HashMap<String, f32>,
}

impl MusicMap {
    pub fn load(dir: &Path) -> MusicMap {
        MusicMap::parse(dir, &lw_shared::pak::read_to_string(dir.join("music.cfg")).unwrap_or_default())
    }

    pub fn parse(dir: &Path, text: &str) -> MusicMap {
        let mut m = MusicMap { dir: dir.to_path_buf(), ..MusicMap::default() };
        for line in text.lines() {
            let line = line.split('#').next().unwrap_or("").trim();
            let Some((k, v)) = line.split_once('=') else { continue };
            let (k, v) = (k.trim(), v.trim());
            if let Some(file) = k.strip_prefix("gain.") {
                if let Ok(pct) = v.parse::<f32>() {
                    m.gains.insert(file.to_string(), (pct / 100.0).clamp(0.0, 2.0));
                }
            } else {
                let tracks: Vec<String> = v.split(',').map(|t| t.trim().to_string()).filter(|t| !t.is_empty()).collect();
                m.places.insert(k.to_string(), tracks);
            }
        }
        m
    }

    fn track(&self, file: &str) -> Track {
        Track { path: self.dir.join(file), gain: self.gains.get(file).copied().unwrap_or(1.0) }
    }
}

/// Where you are, for the music: the places to look up in `music.cfg`, most specific first.
#[derive(Clone, PartialEq, Debug)]
pub enum Scene {
    Menu,
    Lobby,
    Hideout,
    /// A region of a realm, by its id.
    Realm(String),
    /// Inside a dungeon, by its id: its boss music plays the whole way through.
    Dungeon(String),
    /// A realm elite (a lair's boss or a region boss), by its monster id.
    Elite(String),
    /// The world event's boss, by its monster id.
    Event(String),
}

impl Scene {
    pub fn places(&self) -> Vec<String> {
        match self {
            Scene::Menu => vec!["menu".into(), "lobby".into()],
            Scene::Lobby => vec!["lobby".into()],
            Scene::Hideout => vec!["hideout".into(), "lobby".into()],
            Scene::Realm(r) => vec![format!("realm.{r}"), "realm".into()],
            Scene::Dungeon(d) => vec![format!("dungeon.{d}"), "dungeon".into(), "boss".into(), "realm".into()],
            Scene::Elite(m) => vec![format!("elite.{m}"), "elite".into(), "realm".into()],
            Scene::Event(m) => vec![format!("event.{m}"), "event".into(), "elite".into(), "realm".into()],
        }
    }

    fn is_boss(&self) -> bool {
        matches!(self, Scene::Elite(..) | Scene::Event(..))
    }
}

/// Picks the track for each scene and starts crossfades when it changes.
#[derive(Default)]
pub struct Director {
    map: MusicMap,
    /// The place whose tracks are playing, and the track.
    place: Option<String>,
    playing: Option<String>,
    boss: bool,
    /// The track each place played last, so a place with several does not repeat one.
    last: HashMap<String, String>,
    seed: u64,
}

impl Director {
    pub fn new(map: MusicMap) -> Director {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        Director { map, seed, ..Director::default() }
    }

    /// Tell the music where you are. Returns the change, if the track changes: the new track
    /// (none: silence) and the seconds to crossfade over.
    pub fn update(&mut self, scene: &Scene) -> Option<(Option<Track>, f32)> {
        let place = scene.places().into_iter().find(|p| self.map.places.get(p).is_some_and(|t| !t.is_empty()));
        if place == self.place {
            return None;
        }
        let boss_before = std::mem::replace(&mut self.boss, scene.is_boss());
        let file = place.as_ref().map(|p| {
            let tracks = &self.map.places[p];
            // Still among this place's tracks (realm to dungeon, say): keep it going.
            if let Some(now) = self.playing.as_ref().filter(|now| tracks.contains(now)) {
                // Counts as this place's last track too, so coming back picks the other one.
                self.last.insert(p.clone(), now.clone());
                return now.clone();
            }
            // A random one of them, never the one this place played last time.
            let fresh: Vec<&String> = tracks.iter().filter(|t| tracks.len() == 1 || self.last.get(p) != Some(*t)).collect();
            self.seed ^= self.seed << 13;
            self.seed ^= self.seed >> 7;
            self.seed ^= self.seed << 17;
            let pick = fresh[(self.seed % fresh.len() as u64) as usize].clone();
            self.last.insert(p.clone(), pick.clone());
            pick
        });
        self.place = place;
        if file == self.playing {
            return None;
        }
        self.playing = file.clone();
        // Into a fight quickly; out of one, and everywhere else, slowly.
        let fade = if self.boss { 1.2 } else if boss_before { 3.5 } else { 2.5 };
        Some((file.map(|f| self.map.track(&f)), fade))
    }

    /// Update and send any change to the player.
    pub fn play(&mut self, scene: &Scene) {
        if let Some((track, fade)) = self.update(scene) {
            match &track {
                Some(t) => log(&format!("music: {scene:?} -> {} ({})", t.path.display(), if lw_shared::pak::is_file(&t.path) { "file found" } else { "FILE MISSING" })),
                None => log(&format!("music: {scene:?} -> silence (music.cfg has no track for it)")),
            }
            send(Cmd::Music(track, fade));
        }
    }
}

/// How long boss music outlasts the boss being in sight, in seconds.
pub const BOSS_LINGER: f64 = 6.0;
/// How near a boss must be for its music, in tiles.
pub const BOSS_NEAR: f32 = 16.0;
/// How far outside an elite lair's walls its music starts, in tiles (Austin, 2026-12-13: 6).
pub const ELITE_MARGIN: f32 = 6.0;

#[cfg(test)]
mod tests {
    use super::*;

    const CFG: &str = "menu = Lobby1.mp3, Lobby2.mp3\nlobby = Lobby1.mp3, Lobby2.mp3\nrealm = Loop1.mp3\nrealm.frostlands = Frost.mp3 # cold\nelite = E1.mp3, E2.mp3\nboss = B1.mp3, B2.mp3, B3.mp3\ngain.Loop1.mp3 = 80\n";

    fn name(t: &Option<(Option<Track>, f32)>) -> Option<String> {
        t.as_ref().and_then(|(t, _)| t.as_ref()).map(|t| t.path.file_name().unwrap().to_string_lossy().into_owned())
    }

    #[test]
    fn places_fall_back_and_tracks_carry_on() {
        let mut d = Director::new(MusicMap::parse(Path::new("m"), CFG));
        let first = name(&d.update(&Scene::Menu)).unwrap();
        assert!(first.starts_with("Lobby"));
        // Pocket Dim plays the same tracks as the menu: no restart.
        assert!(d.update(&Scene::Lobby).is_none());
        // The hideout has no place of its own: the lobby's.
        assert!(d.update(&Scene::Hideout).is_none());
        let r = d.update(&Scene::Realm("wilds".into()));
        assert_eq!(name(&r).as_deref(), Some("Loop1.mp3"));
        assert!((r.unwrap().0.unwrap().gain - 0.8).abs() < 1e-6);
        assert!(d.update(&Scene::Realm("hellscape".into())).is_none());
        assert_eq!(name(&d.update(&Scene::Realm("frostlands".into()))).as_deref(), Some("Frost.mp3"));
        assert_eq!(name(&d.update(&Scene::Realm("wilds".into()))).as_deref(), Some("Loop1.mp3"));
        // Into a dungeon: boss music, kept the whole way through.
        assert!(name(&d.update(&Scene::Dungeon("wolf-den".into()))).unwrap().starts_with('B'));
        assert!(d.update(&Scene::Dungeon("wolf-den".into())).is_none());
        // Back to Pocket Dim: the other lobby track this time.
        let again = name(&d.update(&Scene::Lobby)).unwrap();
        assert!(again.starts_with("Lobby") && again != first);
    }

    #[test]
    fn elites_and_bosses_pick_at_random_without_repeats_and_fade_fast() {
        let mut d = Director::new(MusicMap::parse(Path::new("m"), CFG));
        let mut last_boss = String::new();
        let mut seen = std::collections::HashSet::new();
        for _ in 0..30 {
            d.update(&Scene::Realm("wilds".into()));
            let b = d.update(&Scene::Dungeon("demon-pit".into()));
            let n = name(&b).unwrap();
            assert!(n.starts_with('B') && n != last_boss, "{n} after {last_boss}");
            seen.insert(n.clone());
            last_boss = n;
        }
        assert_eq!(seen.len(), 3, "all boss tracks come up");
        d.update(&Scene::Realm("wilds".into()));
        let e = d.update(&Scene::Elite("old-grizzly".into()));
        assert!(name(&e).unwrap().starts_with('E'));
        assert!(e.unwrap().1 < 2.0);
        let back = d.update(&Scene::Realm("wilds".into()));
        assert_eq!(name(&back).as_deref(), Some("Loop1.mp3"));
        assert!(back.unwrap().1 > 3.0);
    }

    #[test]
    fn nothing_mapped_is_silence() {
        let mut d = Director::new(MusicMap::parse(Path::new("m"), "realm = Loop1.mp3"));
        assert!(d.update(&Scene::Menu).is_none());
        assert!(d.update(&Scene::Realm("x".into())).is_some());
        let off = d.update(&Scene::Lobby).unwrap();
        assert!(off.0.is_none());
    }

    #[test]
    fn the_shipped_music_cfg_names_files_that_exist() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/music");
        let m = MusicMap::load(&dir);
        for place in ["menu", "lobby", "realm", "elite", "event", "boss"] {
            assert!(m.places.contains_key(place), "music.cfg has no {place}");
        }
        for (place, tracks) in &m.places {
            for t in tracks {
                assert!(dir.join(t).is_file(), "music.cfg's {place} names {t}, which is not in content/music");
            }
        }
        // Every track shipped is played somewhere (a new set replaces the old one whole).
        for f in std::fs::read_dir(&dir).unwrap().flatten() {
            let f = f.file_name().to_string_lossy().into_owned();
            if f.ends_with(".mp3") || f.ends_with(".wav") {
                assert!(m.places.values().any(|t| t.contains(&f)), "{f} is in content/music but music.cfg never plays it");
            }
        }
        // Dungeons play boss music the whole way through.
        let mut d = Director::new(m);
        let first = name(&d.update(&Scene::Dungeon("wolf-den".into()))).unwrap();
        assert!(first.starts_with("Boss"), "{first}");
        assert!(name(&d.update(&Scene::Event("x".into()))).unwrap().starts_with("EventBoss"));
        assert_eq!(name(&d.update(&Scene::Menu)).as_deref(), Some("MainMenuLoop.mp3"));
    }

    #[test]
    fn every_voice_line_the_game_plays_is_shipped_and_decodes() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../content/sounds");
        let sounds = load_sounds(&dir);
        for name in ["NewAccountIntro", "10ElitesKilled", "30Elites", "60ElitesKilled", "80ElitesKilled", "RealmClose", "AbyssEntry", "AbyssBossKilled"] {
            let pcm = sounds.get(&format!("voice/{name}")).unwrap_or_else(|| panic!("no voice line {name}"));
            let secs = pcm.len() as f32 / RATE as f32;
            let peak = pcm.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
            assert!(secs > 1.0 && secs < 30.0 && peak > 0.05, "{name}: {secs} s, peak {peak}");
        }
        // The potion sip: short and softer than an attack.
        let sip = sounds.get("potion").expect("content/sounds/potion.wav");
        let peak = sip.iter().fold(0.0f32, |a, &v| a.max(v.abs()));
        assert!(sip.len() < RATE as usize && peak > 0.02 && peak < 0.42, "sip peak {peak}");
    }

    #[test]
    fn volumes_scale_and_silence() {
        let v = Volumes { master: 100, music: 0, effects: 100, ui: 50, voice: 100 };
        assert_eq!(v.music_amp(), 0.0);
        assert_eq!(v.of(Channel::Effects), 1.0);
        assert!((v.of(Channel::Ui) - 0.25).abs() < 1e-6);
        assert_eq!(Volumes { master: 0, ..v }.of(Channel::Voice), 0.0);
    }
}
