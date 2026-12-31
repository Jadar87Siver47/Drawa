#![allow(dead_code)]

use std::collections::HashMap;
use std::fs::File;
use std::io::BufReader;
use std::num::NonZero;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rodio::source::ChannelVolume;
use rodio::{Decoder, DeviceSinkBuilder, MixerDeviceSink, Player, Source};

const CONTROL_INTERVAL: Duration = Duration::from_millis(10);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum AudioKind {
    Sample,
    Music,
    Sound,
}

impl AudioKind {
    pub fn as_str(self) -> &'static str {
        match self {
            AudioKind::Sample => "sample",
            AudioKind::Music => "music",
            AudioKind::Sound => "sound",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Listener {
    pub position: [f64; 3],
    pub forward: [f64; 3],
    pub up: [f64; 3],
}

impl Listener {
    pub fn new() -> Self {
        Self {
            position: [0.0, 0.0, 0.0],
            forward: [0.0, 0.0, -1.0],
            up: [0.0, 1.0, 0.0],
        }
    }

    pub fn set_position(&mut self, x: f64, y: f64, z: f64) -> bool {
        if ![x, y, z].iter().all(|value| value.is_finite()) {
            return false;
        }
        self.position = [x, y, z];
        true
    }

    pub fn set_orientation(
        &mut self,
        fx: f64,
        fy: f64,
        fz: f64,
        ux: f64,
        uy: f64,
        uz: f64,
    ) -> bool {
        if ![fx, fy, fz, ux, uy, uz]
            .iter()
            .all(|value| value.is_finite())
        {
            return false;
        }
        let cross = [fy * uz - fz * uy, fz * ux - fx * uz, fx * uy - fy * ux];
        if cross.iter().map(|value| value * value).sum::<f64>() < 1e-12 {
            return false;
        }
        self.forward = [fx, fy, fz];
        self.up = [ux, uy, uz];
        true
    }
}

impl Default for Listener {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Clone)]
struct Clip {
    kind: AudioKind,
    path: String,
}

struct LoopingFile {
    path: String,
    current: Option<Decoder<BufReader<File>>>,
    repeats_left: Option<u32>,
}

impl LoopingFile {
    fn open(path: &str) -> Option<Decoder<BufReader<File>>> {
        Decoder::try_from(File::open(path).ok()?).ok()
    }

    fn new(path: String, loops: i32) -> Option<Self> {
        let current = Self::open(&path)?;
        let repeats_left = if loops < 0 { None } else { Some(loops as u32) };
        Some(Self {
            path,
            current: Some(current),
            repeats_left,
        })
    }
}

impl Iterator for LoopingFile {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if let Some(sample) = self.current.as_mut()?.next() {
            return Some(sample);
        }
        match self.repeats_left {
            None => {}
            Some(0) => return None,
            Some(ref mut left) => *left -= 1,
        }
        self.current = Self::open(&self.path);
        self.current.as_mut()?.next()
    }
}

impl Source for LoopingFile {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> NonZero<u16> {
        self.current
            .as_ref()
            .map(|decoder| decoder.channels())
            .unwrap_or_else(|| NonZero::new(1).unwrap())
    }

    fn sample_rate(&self) -> NonZero<u32> {
        self.current
            .as_ref()
            .map(|decoder| decoder.sample_rate())
            .unwrap_or_else(|| NonZero::new(44_100).unwrap())
    }

    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[derive(Default)]
pub struct AudioAssets {
    clips: HashMap<String, Clip>,
}

impl AudioAssets {
    pub fn new() -> Self {
        Self::default()
    }

    fn probe(path: &str) -> bool {
        if path.is_empty() {
            return false;
        }
        let Ok(file) = File::open(path) else {
            return false;
        };
        Decoder::try_from(file).is_ok()
    }

    pub fn insert(&mut self, kind: AudioKind, name: &str, path: &str) -> bool {
        if name.is_empty() || !Self::probe(path) {
            return false;
        }
        self.clips.insert(
            name.to_string(),
            Clip {
                kind,
                path: path.to_string(),
            },
        );
        true
    }

    pub fn load_sample(&mut self, name: &str, path: &str) -> bool {
        self.insert(AudioKind::Sample, name, path)
    }

    pub fn load_music(&mut self, name: &str, path: &str) -> bool {
        self.insert(AudioKind::Music, name, path)
    }

    pub fn load_sound(&mut self, name: &str, path: &str) -> bool {
        self.insert(AudioKind::Sound, name, path)
    }

    pub fn sample(&mut self, name: &str, path: &str) -> bool {
        self.load_sample(name, path)
    }

    pub fn music(&mut self, name: &str, path: &str) -> bool {
        self.load_music(name, path)
    }

    pub fn sound(&mut self, name: &str, path: &str) -> bool {
        self.load_sound(name, path)
    }

    pub fn remove(&mut self, name: &str) -> bool {
        self.clips.remove(name).is_some()
    }

    pub fn contains(&self, name: &str) -> bool {
        self.clips.contains_key(name)
    }

    pub fn kind(&self, name: &str) -> Option<AudioKind> {
        self.clips.get(name).map(|clip| clip.kind)
    }

    pub fn len(&self) -> usize {
        self.clips.len()
    }

    pub fn is_empty(&self) -> bool {
        self.clips.is_empty()
    }

    pub fn count(&self) -> usize {
        self.len()
    }

    pub fn names(&self) -> Vec<String> {
        self.clips.keys().cloned().collect()
    }
}

struct Gains(Arc<Mutex<[f32; 2]>>);

impl Gains {
    fn new(pan: f64) -> Self {
        Self(Arc::new(Mutex::new(pan_gains(pan))))
    }

    fn set_pan(&self, pan: f64) {
        if let Ok(mut values) = self.0.lock() {
            *values = pan_gains(pan);
        }
    }

    fn shared(&self) -> Arc<Mutex<[f32; 2]>> {
        Arc::clone(&self.0)
    }
}

struct Channel {
    player: Player,
    volume: f64,
    pan: f64,
    gains: Gains,
}

struct MusicState {
    player: Player,
    name: String,
    volume: f64,
    pan: f64,
    gains: Gains,
}

struct Started {
    player: Player,
    gains: Gains,
}

fn level(value: f64) -> f64 {
    if !value.is_finite() {
        return 0.0;
    }
    value.clamp(0.0, 100.0) / 100.0
}

fn gain(value: f64) -> f32 {
    level(value) as f32
}

fn pan_gains(pan: f64) -> [f32; 2] {
    let pan = if pan.is_finite() {
        (pan / 100.0).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    [
        (1.0 - pan).clamp(0.0, 1.0) as f32,
        (1.0 + pan).clamp(0.0, 1.0) as f32,
    ]
}

fn finite_or(value: f64, fallback: f64) -> f64 {
    if value.is_finite() { value } else { fallback }
}

fn unit(vector: [f64; 3], fallback: [f64; 3]) -> [f64; 3] {
    let length = vector.iter().map(|value| value * value).sum::<f64>().sqrt();
    if !length.is_finite() || length < 1e-9 {
        return fallback;
    }
    [vector[0] / length, vector[1] / length, vector[2] / length]
}

fn distance_sq(a: [f32; 3], b: [f32; 3]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(left, right)| (left - right) * (left - right))
        .sum()
}

fn safe_ears(emitter: [f32; 3], listener: &Listener) -> ([f32; 3], [f32; 3]) {
    let (mut left, mut right) = ear_positions(listener);
    if distance_sq(emitter, left) < 0.0025 || distance_sq(emitter, right) < 0.0025 {
        left = [emitter[0] - 1.0, emitter[1], emitter[2]];
        right = [emitter[0] + 1.0, emitter[1], emitter[2]];
    }
    (left, right)
}

fn ear_positions(listener: &Listener) -> ([f32; 3], [f32; 3]) {
    let position = listener.position.map(|value| finite_or(value, 0.0));
    let forward = unit(
        listener.forward.map(|value| finite_or(value, 0.0)),
        [0.0, 0.0, -1.0],
    );
    let up = unit(
        listener.up.map(|value| finite_or(value, 1.0)),
        [0.0, 1.0, 0.0],
    );
    let cross = [
        forward[1] * up[2] - forward[2] * up[1],
        forward[2] * up[0] - forward[0] * up[2],
        forward[0] * up[1] - forward[1] * up[0],
    ];
    let right = unit(cross, [1.0, 0.0, 0.0]);
    let offset = [right[0] * 0.15, right[1] * 0.15, right[2] * 0.15];
    (
        [
            (position[0] - offset[0]) as f32,
            (position[1] - offset[1]) as f32,
            (position[2] - offset[2]) as f32,
        ],
        [
            (position[0] + offset[0]) as f32,
            (position[1] + offset[1]) as f32,
            (position[2] + offset[2]) as f32,
        ],
    )
}

pub struct AudioExtra {
    assets: AudioAssets,
    sink: Option<MixerDeviceSink>,
    listener: Arc<Mutex<Listener>>,
    master_volume: f64,
    music_volume: f64,
    music: Option<MusicState>,
    channels: HashMap<u64, Channel>,
    next_channel: u64,
}

impl Default for AudioExtra {
    fn default() -> Self {
        Self {
            assets: AudioAssets::new(),
            sink: None,
            listener: Arc::new(Mutex::new(Listener::new())),
            master_volume: 100.0,
            music_volume: 100.0,
            music: None,
            channels: HashMap::new(),
            next_channel: 1,
        }
    }
}

impl AudioExtra {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn assets(&self) -> &AudioAssets {
        &self.assets
    }

    pub fn assets_mut(&mut self) -> &mut AudioAssets {
        &mut self.assets
    }

    pub fn open_device(&mut self) -> bool {
        if self.sink.is_none() {
            let Ok(mut sink) = DeviceSinkBuilder::open_default_sink() else {
                return false;
            };
            sink.log_on_drop(false);
            self.sink = Some(sink);
        }
        self.sink.is_some()
    }

    pub fn has_device(&self) -> bool {
        self.sink.is_some()
    }

    pub fn sample(&mut self, name: &str, path: &str) -> bool {
        self.assets.load_sample(name, path)
    }

    pub fn music(&mut self, name: &str, path: &str) -> bool {
        self.assets.load_music(name, path)
    }

    pub fn sound(&mut self, name: &str, path: &str) -> bool {
        self.assets.load_sound(name, path)
    }

    fn start(
        &mut self,
        name: &str,
        volume: f64,
        pan: f64,
        loops: i32,
        _position: Option<[f64; 3]>,
        scale: f64,
    ) -> Option<Started> {
        let clip = self.assets.clips.get(name)?.clone();
        if !self.open_device() {
            return None;
        }
        let mixer = self.sink.as_ref()?.mixer();
        let player = Player::connect_new(mixer);
        player.set_volume(gain(self.master_volume) * gain(volume) * gain(scale));
        let gains = Gains::new(pan);
        let base: Box<dyn Source + Send> = match loops {
            0 => Box::new(LoopingFile::new(clip.path, 0)?),
            loops => Box::new(LoopingFile::new(clip.path, loops)?),
        };
        let shared = gains.shared();
        let initial = pan_gains(pan);
        let panned = ChannelVolume::new(base, initial.to_vec());
        let source: Box<dyn Source + Send> =
            Box::new(panned.periodic_access(CONTROL_INTERVAL, move |source| {
                if let Ok(values) = shared.lock() {
                    source.set_volume(0, values[0]);
                    source.set_volume(1, values[1]);
                }
            }));
        player.append(source);
        Some(Started { player, gains })
    }

    pub fn playsample(&mut self, name: &str, volume: f64, pan: f64) -> Option<i64> {
        self.playsample_at(name, volume, pan, None)
    }

    pub fn playsample_at(
        &mut self,
        name: &str,
        volume: f64,
        pan: f64,
        position: Option<[f64; 3]>,
    ) -> Option<i64> {
        self.playsample_ex(name, volume, pan, position, 0)
    }

    pub fn playsample_ex(
        &mut self,
        name: &str,
        volume: f64,
        pan: f64,
        position: Option<[f64; 3]>,
        loops: i32,
    ) -> Option<i64> {
        let started = self.start(name, volume, pan, loops, position, 100.0)?;
        let id = self.next_channel;
        self.next_channel = self.next_channel.saturating_add(1);
        self.channels.insert(
            id,
            Channel {
                player: started.player,
                volume: level(volume) * 100.0,
                pan,
                gains: started.gains,
            },
        );
        Some(id as i64)
    }

    pub fn playsound(&mut self, name: &str, volume: f64, pan: f64) -> Option<i64> {
        self.playsample(name, volume, pan)
    }

    pub fn play(&mut self, name: &str, volume: f64, pan: f64) -> Option<i64> {
        let loops = if self.assets.kind(name) == Some(AudioKind::Music) {
            -1
        } else {
            0
        };
        let started = self.start(name, volume, pan, loops, None, 100.0)?;
        let id = self.next_channel;
        self.next_channel = self.next_channel.saturating_add(1);
        self.channels.insert(
            id,
            Channel {
                player: started.player,
                volume: level(volume) * 100.0,
                pan,
                gains: started.gains,
            },
        );
        Some(id as i64)
    }

    pub fn playmusic(&mut self, name: &str, volume: f64, pan: f64) -> bool {
        self.playmusic_ex(name, volume, pan, 0)
    }

    pub fn playmusic_ex(&mut self, name: &str, volume: f64, pan: f64, loops: i32) -> bool {
        let Some(started) = self.start(name, volume, pan, loops, None, self.music_volume) else {
            return false;
        };
        if let Some(previous) = self.music.take() {
            previous.player.stop();
        }
        self.music = Some(MusicState {
            player: started.player,
            name: name.to_string(),
            volume: level(volume) * 100.0,
            pan,
            gains: started.gains,
        });
        true
    }

    pub fn stopmusic(&mut self) -> bool {
        if let Some(music) = self.music.take() {
            music.player.stop();
            true
        } else {
            false
        }
    }

    pub fn musicpause(&mut self, paused: bool) -> bool {
        if let Some(music) = &self.music {
            if paused {
                music.player.pause();
            } else {
                music.player.play();
            }
            true
        } else {
            false
        }
    }

    pub fn musicpaused(&self) -> bool {
        self.music
            .as_ref()
            .is_some_and(|music| music.player.is_paused())
    }

    pub fn musicplaying(&self) -> bool {
        self.music
            .as_ref()
            .is_some_and(|music| !music.player.empty() && !music.player.is_paused())
    }

    pub fn music_name(&self) -> Option<&str> {
        self.music.as_ref().map(|music| music.name.as_str())
    }

    pub fn mastervolume(&mut self, volume: f64) -> bool {
        if !volume.is_finite() {
            return false;
        }
        self.master_volume = volume.clamp(0.0, 100.0);
        if let Some(music) = &self.music {
            music.player.set_volume(
                gain(self.master_volume) * gain(music.volume) * gain(self.music_volume),
            );
        }
        for channel in self.channels.values() {
            channel
                .player
                .set_volume(gain(self.master_volume) * gain(channel.volume));
        }
        true
    }

    pub fn master_volume(&self) -> f64 {
        self.master_volume
    }

    pub fn musicvolume(&mut self, volume: f64) -> bool {
        if !volume.is_finite() {
            return false;
        }
        self.music_volume = volume.clamp(0.0, 100.0);
        if let Some(music) = &self.music {
            music.player.set_volume(
                gain(self.master_volume) * gain(music.volume) * gain(self.music_volume),
            );
        }
        true
    }

    pub fn music_volume(&self) -> f64 {
        self.music_volume
    }

    pub fn channelvolume(&mut self, channel: i64, volume: f64) -> bool {
        if channel < 1 || !volume.is_finite() {
            return false;
        }
        let Some(state) = self.channels.get_mut(&(channel as u64)) else {
            return false;
        };
        state.volume = volume.clamp(0.0, 100.0);
        state
            .player
            .set_volume(gain(self.master_volume) * gain(state.volume));
        true
    }

    pub fn channel_volume(&self, channel: i64) -> Option<f64> {
        self.channels
            .get(&(channel as u64))
            .map(|state| state.volume)
    }

    pub fn channelpan(&mut self, channel: i64, pan: f64) -> bool {
        if channel < 1 || !pan.is_finite() {
            return false;
        }
        let Some(state) = self.channels.get_mut(&(channel as u64)) else {
            return false;
        };
        state.pan = pan;
        state.gains.set_pan(pan);
        true
    }

    pub fn channel_pan(&self, channel: i64) -> Option<f64> {
        self.channels.get(&(channel as u64)).map(|state| state.pan)
    }

    pub fn channelplaying(&self, channel: i64) -> bool {
        self.channels
            .get(&(channel as u64))
            .is_some_and(|state| !state.player.empty())
    }

    pub fn channelcount(&self) -> usize {
        self.channels.len()
    }

    pub fn stopchannel(&mut self, channel: i64) -> bool {
        if channel < 1 {
            return false;
        }
        self.channels.remove(&(channel as u64)).is_some()
    }

    pub fn stopall(&mut self) -> bool {
        let had = !self.channels.is_empty() || self.music.is_some();
        self.channels.clear();
        self.stopmusic();
        had
    }

    pub fn prune(&mut self) -> usize {
        let stale: Vec<u64> = self
            .channels
            .iter()
            .filter(|(_, state)| state.player.empty())
            .map(|(id, _)| *id)
            .collect();
        for id in &stale {
            self.channels.remove(id);
        }
        stale.len()
    }

    pub fn listener(&mut self, x: f64, y: f64, z: f64) -> bool {
        if let Ok(mut state) = self.listener.lock() {
            state.set_position(x, y, z)
        } else {
            false
        }
    }

    pub fn listener_orientation(
        &mut self,
        fx: f64,
        fy: f64,
        fz: f64,
        ux: f64,
        uy: f64,
        uz: f64,
    ) -> bool {
        if let Ok(mut state) = self.listener.lock() {
            state.set_orientation(fx, fy, fz, ux, uy, uz)
        } else {
            false
        }
    }

    pub fn listener_state(&self) -> Listener {
        self.listener.lock().map(|state| *state).unwrap_or_default()
    }

    pub fn listener_position(&self) -> [f64; 3] {
        self.listener_state().position
    }

    pub fn mixerremove(&mut self, name: &str) -> bool {
        self.assets.remove(name)
    }

    pub fn mixercount(&self) -> usize {
        self.assets.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write;

    fn write_wav(path: &std::path::Path) {
        let samples: Vec<i16> = (0..10).map(|value| 100 + value).collect();
        let data_len = (samples.len() * 2) as u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&8000_u32.to_le_bytes());
        bytes.extend_from_slice(&16000_u32.to_le_bytes());
        bytes.extend_from_slice(&2_u16.to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(&bytes).unwrap();
    }

    fn flac_crc8(data: &[u8]) -> u8 {
        let mut crc = 0_u8;
        for &byte in data {
            crc ^= byte;
            for _ in 0..8 {
                crc = if crc & 0x80 != 0 {
                    (crc << 1) ^ 0x07
                } else {
                    crc << 1
                };
            }
        }
        crc
    }

    fn flac_crc16(data: &[u8]) -> u16 {
        let mut crc = 0_u16;
        for &byte in data {
            crc ^= (byte as u16) << 8;
            for _ in 0..8 {
                crc = if crc & 0x8000 != 0 {
                    (crc << 1) ^ 0x8005
                } else {
                    crc << 1
                };
            }
        }
        crc
    }

    fn write_flac(path: &std::path::Path, samples: &[i16]) -> Vec<f32> {
        let count = samples.len();
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"fLaC");
        bytes.push(0x80);
        bytes.extend_from_slice(&[0, 0, 34]);
        bytes.extend_from_slice(&(count as u16).to_be_bytes());
        bytes.extend_from_slice(&(count as u16).to_be_bytes());
        bytes.extend_from_slice(&[0; 6]);
        let packed = (8000_u64 << 44) | (15_u64 << 36) | (count as u64);
        bytes.extend_from_slice(&packed.to_be_bytes());
        bytes.extend_from_slice(&[0; 16]);

        let mut frame = vec![0xFF, 0xF8, 0x70, 0x08, 0x00];
        frame.extend_from_slice(&((count - 1) as u16).to_be_bytes());
        frame.push(flac_crc8(&frame));
        frame.push(0x02);
        for &sample in samples {
            frame.extend_from_slice(&sample.to_be_bytes());
        }
        let crc = flac_crc16(&frame);
        frame.extend_from_slice(&crc.to_be_bytes());
        bytes.extend_from_slice(&frame);

        let mut file = fs::File::create(path).unwrap();
        file.write_all(&bytes).unwrap();
        samples.iter().map(|&s| s as f32 / 32768.0).collect()
    }

    #[test]
    fn streams_flac_and_repeats_exact_samples() {
        let path =
            std::env::temp_dir().join(format!("draw_audio_stream_{}.flac", std::process::id()));
        let expected = write_flac(
            &path,
            &(0..64)
                .map(|i| ((i * 977) % 30000 - 15000) as i16)
                .collect::<Vec<_>>(),
        );
        let path_str = path.to_str().unwrap();

        let mut assets = AudioAssets::new();
        assert!(assets.insert(AudioKind::Sample, "flac", path_str));
        assert!(!AudioAssets::probe(
            &path.with_extension("missing").to_string_lossy()
        ));

        let once: Vec<f32> = LoopingFile::new(path_str.to_string(), 0).unwrap().collect();
        assert_eq!(once.len(), expected.len());
        for (got, want) in once.iter().zip(&expected) {
            assert!((got - want).abs() < 1e-5);
        }

        let twice: Vec<f32> = LoopingFile::new(path_str.to_string(), 1).unwrap().collect();
        assert_eq!(twice.len(), expected.len() * 2);
        assert_eq!(twice[..expected.len()], twice[expected.len()..]);

        let third_pass: Vec<f32> = LoopingFile::new(path_str.to_string(), -1)
            .unwrap()
            .skip(expected.len())
            .take(expected.len())
            .collect();
        assert_eq!(third_pass.len(), expected.len());
        for (got, want) in third_pass.iter().zip(&expected) {
            assert!((got - want).abs() < 1e-5);
        }

        fs::remove_file(&path).ok();
    }

    #[test]
    fn streams_file_without_decoding_into_assets() {
        let path =
            std::env::temp_dir().join(format!("draw_audio_stream_{}.wav", std::process::id()));
        write_wav(&path);
        let path_str = path.to_str().unwrap();

        let mut assets = AudioAssets::new();
        assert!(assets.insert(AudioKind::Music, "loop", path_str));
        assert!(assets.contains("loop"));
        assert_eq!(assets.kind("loop"), Some(AudioKind::Music));
        assert_eq!(assets.len(), 1);
        assert!(!assets.insert(AudioKind::Sample, "bad", "/nonexistent/draw_audio.wav"));

        let once: Vec<f32> = LoopingFile::new(assets.clips["loop"].path.clone(), 0)
            .unwrap()
            .collect();
        assert_eq!(once.len(), 10);
        assert!((once[0] - 100.0 / 32768.0).abs() < 1e-6);

        let repeated: Vec<f32> = LoopingFile::new(assets.clips["loop"].path.clone(), 1)
            .unwrap()
            .collect();
        assert_eq!(repeated.len(), 20);
        assert_eq!(repeated[..10], repeated[10..]);

        let infinite = LoopingFile::new(assets.clips["loop"].path.clone(), -1).unwrap();
        assert_eq!(infinite.channels().get(), 1);
        assert_eq!(infinite.sample_rate().get(), 8000);
        assert_eq!(infinite.total_duration(), None);
        assert_eq!(infinite.take(35).count(), 35);

        let _ = fs::remove_file(&path);
    }
}
