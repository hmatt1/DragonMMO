//! What the listener hears. Events come from every received tick, even between two pictures.
//! Only levels, positions and requests to play a recording go to the audio thread.

mod bank;
mod fire;
mod island;
mod mixer;
mod motion;
mod output;
mod sheep;
mod trout;

use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;

use dragon_core::{EntityId, PlayerId, lerp};
use glam::{DVec3, Vec2, Vec3};
use protocol::{Dragon, Snapshot};
use serde::Deserialize;
use world::island::Island;
use world::trunks::Trunks;

use bank::Bed;
pub use bank::Cue;
use motion::Track;
pub use output::Audio;

impl Audio {
    pub fn listen(&mut self, game: &mut crate::game::Game, shown: &Snapshot, camera: render::Camera, free: bool, fires: &[render::Fire]) {
        let me = game.me(shown);
        let mut mix = game.sounds.mix(&game.scene.island, &game.weather, shown, me, camera, free);
        mix.fire(shown, fires);
        self.update(mix, &mut game.sounds);
    }
}

/// All that would go to the sound card for a picture, as text. The example `look` compares two versions of the game with it.
#[allow(unused)]
pub fn written(game: &mut crate::game::Game, shown: &Snapshot, camera: render::Camera, free: bool, fires: &[render::Fire]) -> String {
    let me = game.me(shown);
    let mut mix = game.sounds.mix(&game.scene.island, &game.weather, shown, me, camera, free);
    mix.fire(shown, fires);
    format!("{mix:?} {:?}", std::mem::take(&mut game.sounds.events.list))
}

/// Linear gains from data/audio.ron, before the user's own volume.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    master: f32,
    island: f32,
    flight: f32,
    movement: f32,
    voice: f32,
    interface: f32,
    mute_unfocused: bool,
}

impl Default for Levels {
    fn default() -> Self {
        Self { master: 0.85, island: 1.0, flight: 1.0, movement: 1.0, voice: 1.0, interface: 1.0, mute_unfocused: true }
    }
}

impl Levels {
    fn read(assets: &Path) -> std::io::Result<Self> {
        let levels: Self = world::read_text(assets.join("data/audio.ron"))?;
        let Self { master, island, flight, movement, voice, interface, .. } = levels;
        if [master, island, flight, movement, voice, interface].into_iter().any(|v| !(0.0..=2.0).contains(&v)) {
            return Err(std::io::Error::other("Gains in audio.ron must be between 0 and 2"));
        }
        Ok(levels)
    }

    fn gain(&self, cue: Cue) -> f32 {
        match cue {
            Cue::Roar | Cue::Young | Cue::Pant | Cue::Effort | Cue::Inhale | Cue::Breathe | Cue::Ignite => self.voice,
            Cue::Chomp | Cue::Swallow => self.voice,
            Cue::Gull | Cue::Kite | Cue::Owl | Cue::Bleat | Cue::Lamb | Cue::Graze | Cue::Hoof => self.island,
            Cue::TroutSwish | Cue::TroutRise | Cue::TroutLaunch | Cue::TroutPlunge => self.island,
            Cue::Pass => self.flight,
            Cue::On | Cue::Off | Cue::Saved | Cue::Loaded | Cue::Error => self.interface,
            _ => self.movement,
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Dragon { id: EntityId, at: DVec3, offset: Vec3, size: f32 },
    Place(DVec3),
    Sheep { at: DVec3, call: bool },
    Trout(DVec3),
    Interface,
}

#[derive(Clone, Copy, Debug)]
struct Play {
    cue: Cue,
    take: usize,
    source: Source,
    gain: f32,
    rate: f32,
}

struct Events {
    list: Vec<Play>,
    recent: [[usize; 2]; Cue::ALL.len()],
    seed: u32,
}

impl Events {
    fn new() -> Self {
        Self { list: Vec::with_capacity(32), recent: [[usize::MAX; 2]; Cue::ALL.len()], seed: 729_181 }
    }

    /// Separate from the simulation. Sound choices cannot change the game.
    fn random(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        (self.seed >> 8) as f32 / 16777216.0
    }

    fn play(&mut self, source: Source, cue: Cue, gain: f32, rate: f32) -> Play {
        let n = cue.files().1;
        let choice = self.random();
        let [last, older] = self.recent[cue as usize];
        let take = if n == 1 || (last == usize::MAX && matches!(cue, Cue::Roar | Cue::Young)) {
            0
        } else {
            // Keep the last two footfalls or wing sounds out of the next draw.
            let mut available = (0..n).filter(|&i| i != last && (n < 4 || i != older));
            let count = available.clone().count();
            available.nth((choice * count as f32) as usize).unwrap()
        };
        self.recent[cue as usize] = [take, last];
        let rate = rate * lerp(0.959, 1.041, self.random());
        let play = Play { cue, take, source, rate, gain: gain * lerp(0.92, 1.0, self.random()) };
        if self.list.len() < 64 {
            self.list.push(play);
        }
        play
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Layer {
    volume: Vec2,
    rate: f32,
}

impl Layer {
    fn new(gain: f32, pan: f32, rate: f32) -> Self {
        let pan = pan.clamp(-1.0, 1.0);
        Self { volume: Vec2::new((1.0 - pan).sqrt(), (1.0 + pan).sqrt()) * gain, rate }
    }
}

/// The camera hears the dragon from its actual direction and distance, including in free camera.
#[derive(Clone, Copy, Debug, Default)]
struct Listener {
    eye: DVec3,
    right: Vec3,
    player: Option<(EntityId, DVec3)>,
}

impl Listener {
    fn hear(&self, source: Source) -> (f32, f32) {
        let (at, near, far) = match source {
            Source::Interface => return (1.0, 0.0),
            Source::Place(at) => (at, 30.0, 210.0),
            Source::Sheep { at, call: true } => (at, 17.0, 150.0),
            Source::Sheep { at, call: false } => (at, 4.0, 38.0),
            Source::Trout(at) => (at, 4.0, trout::FAR),
            Source::Dragon { id, at, offset, size } => {
                let body = self.player.filter(|(own, _)| *own == id).map_or(at, |(_, p)| p);
                (body + offset.as_dvec3(), size * 14.0, 185.0 * size)
            }
        };
        self.direction(at, near, far)
    }

    fn direction(&self, at: DVec3, near: f32, far: f32) -> (f32, f32) {
        let delta = (at - self.eye).as_vec3();
        let distance = delta.length();
        let gain = (near / distance.max(near)).powf(1.25) * dragon_core::smoothstep(far, far * 0.6, distance);
        let pan = delta.dot(self.right) / distance.max(near * 0.21);
        (gain, pan * 0.88)
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct Mix {
    beds: [Layer; Bed::ALL.len()],
    listener: Listener,
    room: f32,
    under: f32,
    blocked: f32,
    levels: Levels,
    cut: u32,
}

impl Mix {
    fn volume(&self, play: Play) -> Vec2 {
        let (gain, pan) = self.listener.hear(play.source);
        Layer::new(play.gain * self.levels.gain(play.cue) * gain, pan, play.rate).volume
    }
}

/// Kept by the game even on a PC without a sound card. The same cues drive the jaw and can
/// be played through the mixer in headless tests.
pub struct Sounds {
    trunks: Arc<Trunks>,
    tracks: HashMap<EntityId, Track>,
    events: Events,
    flock: sheep::Flock,
    shoal: trout::Shoal,
    bird: f64,
    cut: u32,
}

impl Sounds {
    pub fn new(trunks: Arc<Trunks>) -> Self {
        let (flock, shoal) = (sheep::Flock::default(), trout::Shoal::default());
        Self { trunks, tracks: HashMap::new(), events: Events::new(), flock, shoal, bird: 7.5, cut: 0 }
    }

    pub fn ui(&mut self, cue: Cue) {
        let gain = match cue {
            Cue::Saved | Cue::Loaded | Cue::Error => 0.18,
            _ => 0.10,
        };
        self.events.play(Source::Interface, cue, gain, 1.0);
    }

    pub fn toggle(&mut self, on: bool) {
        self.ui(if on { Cue::On } else { Cue::Off });
    }

    /// A jump in time or space must not sound like a collision.
    pub fn cut(&mut self, time: f64) {
        self.cut = self.cut.wrapping_add(1);
        self.bird = time + 4.0 + 7.0 * f64::from(self.events.random());
        self.events.list.retain(|p| matches!(p.source, Source::Interface));
        self.tracks.clear();
        self.flock = sheep::Flock::default();
        self.shoal = trout::Shoal::default();
    }

    pub fn tick(&mut self, island: &Island, before: &Snapshot, now: &Snapshot, me: PlayerId) {
        if before.tick.checked_add(1) != Some(now.tick) {
            self.cut(now.time);
            return;
        }
        if let (Some(old), Some(new)) = (before.of(me), now.of(me))
            && new.jumped_from(old)
        {
            self.cut(now.time);
        }
        self.tracks.retain(|id, _| now.dragons.iter().any(|d| d.id == *id));
        for dragon in &now.dragons {
            let Some(old) = before.dragons.iter().find(|d| d.id == dragon.id) else { continue };
            if dragon.jumped_from(old) {
                self.tracks.remove(&dragon.id);
                continue;
            }
            let track = self.tracks.entry(dragon.id).or_insert_with(|| Track::new(old));
            track.meal(&mut self.events, old, dragon, now);
            track.tick(&mut self.events, island, &self.trunks, old, dragon, now.time);
        }
    }

    pub fn call(&mut self, dragon: &Dragon, time: f64) {
        let track = self.tracks.entry(dragon.id).or_insert_with(|| Track::new(dragon));
        track.call(&mut self.events, dragon, time);
    }

    /// How ready a dragon is to call again, from 0 to 1.
    pub fn voice(&self, id: EntityId, time: f64) -> f32 {
        self.tracks.get(&id).map_or(1.0, |track| track.voice(time))
    }

    pub fn mouth(&self, id: EntityId, time: f64) -> f32 {
        self.tracks.get(&id).map_or(0.0, |track| track.mouth(time))
    }

    pub fn breathe(&mut self, dragon: &Dragon, time: f64, before: f32, (phase, effort): (f32, f32)) {
        if let Some(track) = self.tracks.get_mut(&dragon.id) {
            track.breathe(&mut self.events, dragon, time, before, phase, effort);
        }
    }
}

#[cfg(test)]
mod tests;
