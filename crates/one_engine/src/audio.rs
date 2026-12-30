//! Sottosistema audio 2D e spaziale 3D (`rodio 0.22`) con fallback virtuale headless.

use crate::asset::{Asset, Assets, Handle};
use crate::ecs::storage::Entity;
use crate::ecs::{App, Component, Plugin, PostUpdate, Query, Res, Resource, With, Without};
use crate::time::Time;
use crate::transform::GlobalTransform;
use glam::Vec3;
use rodio::Source;
use std::io::Cursor;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Debug)]
pub struct AudioSource {
    pub bytes: Arc<[u8]>,
}

impl Asset for AudioSource {}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Volume {
    Linear(f32),
    Decibels(f32),
}

impl Default for Volume {
    fn default() -> Self {
        Self::Linear(1.0)
    }
}

impl Volume {
    #[inline]
    pub fn to_linear(self) -> f32 {
        match self {
            Self::Linear(v) => v.max(0.0),
            Self::Decibels(db) => 10.0f32.powf(db / 20.0),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PlaybackMode {
    #[default]
    Once,
    Loop,
    Despawn,
    Remove,
}

#[derive(Clone, Copy, Debug)]
pub struct PlaybackSettings {
    pub mode: PlaybackMode,
    pub volume: Volume,
    pub speed: f32,
    pub paused: bool,
    pub spatial: bool,
    pub spatial_scale: Option<SpatialScale>,
}

impl Component for PlaybackSettings {}

impl Default for PlaybackSettings {
    fn default() -> Self {
        Self::ONCE
    }
}

impl PlaybackSettings {
    pub const ONCE: Self = Self {
        mode: PlaybackMode::Once,
        volume: Volume::Linear(1.0),
        speed: 1.0,
        paused: false,
        spatial: false,
        spatial_scale: None,
    };

    pub const LOOP: Self = Self {
        mode: PlaybackMode::Loop,
        ..Self::ONCE
    };

    pub const DESPAWN: Self = Self {
        mode: PlaybackMode::Despawn,
        ..Self::ONCE
    };

    pub const REMOVE: Self = Self {
        mode: PlaybackMode::Remove,
        ..Self::ONCE
    };

    pub const fn with_volume(mut self, volume: Volume) -> Self {
        self.volume = volume;
        self
    }

    pub const fn with_speed(mut self, speed: f32) -> Self {
        self.speed = speed;
        self
    }

    pub const fn with_spatial(mut self, spatial: bool) -> Self {
        self.spatial = spatial;
        self
    }

    pub const fn with_spatial_scale(mut self, scale: SpatialScale) -> Self {
        self.spatial_scale = Some(scale);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpatialScale(pub Vec3);

impl Default for SpatialScale {
    fn default() -> Self {
        Self(Vec3::ONE)
    }
}

impl SpatialScale {
    pub const fn new(scale: f32) -> Self {
        Self(Vec3::splat(scale))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SpatialListener {
    pub left_ear_offset: Vec3,
    pub right_ear_offset: Vec3,
}

impl Component for SpatialListener {}

impl Default for SpatialListener {
    fn default() -> Self {
        Self::new(0.4)
    }
}

impl SpatialListener {
    pub fn new(gap: f32) -> Self {
        Self {
            left_ear_offset: Vec3::X * (-gap * 0.5),
            right_ear_offset: Vec3::X * (gap * 0.5),
        }
    }
}

#[derive(Clone, Debug)]
pub struct AudioPlayer(pub Handle<AudioSource>);

impl Component for AudioPlayer {
    fn on_insert(world: &mut crate::ecs::World, entity: Entity) {
        if !world.contains_component::<PlaybackSettings>(entity) {
            world.insert_component(entity, PlaybackSettings::default());
        }
    }
}

impl AudioPlayer {
    pub fn new(source: Handle<AudioSource>) -> Self {
        Self(source)
    }
}

pub trait AudioSinkPlayback {
    fn volume(&self) -> Volume;
    fn set_volume(&mut self, volume: Volume);
    fn speed(&self) -> f32;
    fn set_speed(&self, speed: f32);
    fn play(&self);
    fn pause(&self);
    fn is_paused(&self) -> bool;
    fn stop(&self);
    fn empty(&self) -> bool;
    #[inline]
    fn is_empty(&self) -> bool {
        self.empty()
    }
}

struct VirtualPlayback {
    volume: f32,
    speed: f32,
    paused: bool,
    stopped: bool,
    looping: bool,
    started: Instant,
    duration: Duration,
}

impl VirtualPlayback {
    fn new(volume: f32, speed: f32, paused: bool, looping: bool, duration: Duration) -> Self {
        Self {
            volume,
            speed,
            paused,
            stopped: false,
            looping,
            started: Instant::now(),
            duration,
        }
    }

    fn is_empty(&self) -> bool {
        if self.stopped {
            return true;
        }
        if self.looping || self.paused {
            return false;
        }
        self.started.elapsed().mul_f32(self.speed.max(0.01)) >= self.duration
    }
}

enum SinkBackend {
    Rodio(rodio::Player),
    Virtual(Mutex<VirtualPlayback>),
}

pub struct AudioSink {
    backend: SinkBackend,
}
impl Component for AudioSink {}

impl AudioSinkPlayback for AudioSink {
    fn volume(&self) -> Volume {
        match &self.backend {
            SinkBackend::Rodio(p) => Volume::Linear(p.volume()),
            SinkBackend::Virtual(v) => Volume::Linear(v.lock().unwrap().volume),
        }
    }

    fn set_volume(&mut self, volume: Volume) {
        let lin = volume.to_linear();
        match &self.backend {
            SinkBackend::Rodio(p) => p.set_volume(lin),
            SinkBackend::Virtual(v) => v.lock().unwrap().volume = lin,
        }
    }

    fn speed(&self) -> f32 {
        match &self.backend {
            SinkBackend::Rodio(p) => p.speed(),
            SinkBackend::Virtual(v) => v.lock().unwrap().speed,
        }
    }

    fn set_speed(&self, speed: f32) {
        match &self.backend {
            SinkBackend::Rodio(p) => p.set_speed(speed),
            SinkBackend::Virtual(v) => v.lock().unwrap().speed = speed,
        }
    }

    fn play(&self) {
        match &self.backend {
            SinkBackend::Rodio(p) => p.play(),
            SinkBackend::Virtual(v) => v.lock().unwrap().paused = false,
        }
    }

    fn pause(&self) {
        match &self.backend {
            SinkBackend::Rodio(p) => p.pause(),
            SinkBackend::Virtual(v) => v.lock().unwrap().paused = true,
        }
    }

    fn is_paused(&self) -> bool {
        match &self.backend {
            SinkBackend::Rodio(p) => p.is_paused(),
            SinkBackend::Virtual(v) => v.lock().unwrap().paused,
        }
    }

    fn stop(&self) {
        match &self.backend {
            SinkBackend::Rodio(p) => p.stop(),
            SinkBackend::Virtual(v) => v.lock().unwrap().stopped = true,
        }
    }

    fn empty(&self) -> bool {
        match &self.backend {
            SinkBackend::Rodio(p) => p.empty(),
            SinkBackend::Virtual(v) => v.lock().unwrap().is_empty(),
        }
    }
}

enum SpatialBackend {
    Rodio(rodio::SpatialPlayer),
    Virtual(Mutex<VirtualPlayback>),
}

pub struct SpatialAudioSink {
    backend: SpatialBackend,
}
impl Component for SpatialAudioSink {}

impl SpatialAudioSink {
    pub fn set_emitter_position(&self, pos: Vec3) {
        if let SpatialBackend::Rodio(p) = &self.backend {
            p.set_emitter_position(pos.to_array());
        }
    }

    pub fn set_ears_position(&self, left: Vec3, right: Vec3) {
        if let SpatialBackend::Rodio(p) = &self.backend {
            p.set_left_ear_position(left.to_array());
            p.set_right_ear_position(right.to_array());
        }
    }
}

impl AudioSinkPlayback for SpatialAudioSink {
    fn volume(&self) -> Volume {
        match &self.backend {
            SpatialBackend::Rodio(p) => Volume::Linear(p.volume()),
            SpatialBackend::Virtual(v) => Volume::Linear(v.lock().unwrap().volume),
        }
    }

    fn set_volume(&mut self, volume: Volume) {
        let lin = volume.to_linear();
        match &self.backend {
            SpatialBackend::Rodio(p) => p.set_volume(lin),
            SpatialBackend::Virtual(v) => v.lock().unwrap().volume = lin,
        }
    }

    fn speed(&self) -> f32 {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.speed(),
            SpatialBackend::Virtual(v) => v.lock().unwrap().speed,
        }
    }

    fn set_speed(&self, speed: f32) {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.set_speed(speed),
            SpatialBackend::Virtual(v) => v.lock().unwrap().speed = speed,
        }
    }

    fn play(&self) {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.play(),
            SpatialBackend::Virtual(v) => v.lock().unwrap().paused = false,
        }
    }

    fn pause(&self) {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.pause(),
            SpatialBackend::Virtual(v) => v.lock().unwrap().paused = true,
        }
    }

    fn is_paused(&self) -> bool {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.is_paused(),
            SpatialBackend::Virtual(v) => v.lock().unwrap().paused,
        }
    }

    fn stop(&self) {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.stop(),
            SpatialBackend::Virtual(v) => v.lock().unwrap().stopped = true,
        }
    }

    fn empty(&self) -> bool {
        match &self.backend {
            SpatialBackend::Rodio(p) => p.empty(),
            SpatialBackend::Virtual(v) => v.lock().unwrap().is_empty(),
        }
    }
}

struct AudioOutputDevice {
    sink: Option<Mutex<rodio::MixerDeviceSink>>,
    default_spatial_scale: SpatialScale,
}
unsafe impl Send for AudioOutputDevice {}
unsafe impl Sync for AudioOutputDevice {}
impl Resource for AudioOutputDevice {}

#[derive(Clone, Copy, Debug)]
pub struct AudioPlugin {
    pub global_volume: Volume,
    pub default_spatial_scale: SpatialScale,
}

impl Default for AudioPlugin {
    fn default() -> Self {
        Self {
            global_volume: Volume::Linear(1.0),
            default_spatial_scale: SpatialScale::default(),
        }
    }
}

impl Plugin for AudioPlugin {
    fn build(&self, app: &mut App) {
        let headless = std::env::var_os("ONE_ENGINE_HEADLESS").is_some()
            || std::env::var_os("PLANET_ONE_HEADLESS").is_some();
        let device_sink = if headless {
            None
        } else {
            match rodio::DeviceSinkBuilder::open_default_sink() {
                Ok(mut s) => {
                    s.log_on_drop(false);
                    Some(Mutex::new(s))
                }
                Err(e) => {
                    tracing::warn!(
                        "[AUDIO] nessun dispositivo audio disponibile ({e}): sink virtuale attivo"
                    );
                    None
                }
            }
        };
        app.insert_resource(AudioOutputDevice {
            sink: device_sink,
            default_spatial_scale: self.default_spatial_scale,
        })
        .add_systems(
            PostUpdate,
            (
                start_pending_audio,
                update_spatial_sinks,
                cleanup_finished_audio,
            ),
        );
    }
}

fn estimate_duration(bytes: &Arc<[u8]>) -> Duration {
    if let Ok(dec) = rodio::Decoder::new(Cursor::new(Arc::clone(bytes)))
        && let Some(d) = dec.total_duration()
    {
        return d;
    }
    // Stima conservativa WAV/PCM se total_duration non è esposto dal formato.
    Duration::from_secs_f32((bytes.len() as f32 / 88_200.0).clamp(0.15, 12.0))
}

#[allow(clippy::type_complexity)]
fn start_pending_audio(
    mut commands: crate::ecs::Commands,
    device: Res<AudioOutputDevice>,
    sources: Res<Assets<AudioSource>>,
    listeners: Query<(&GlobalTransform, &SpatialListener)>,
    pending: Query<
        (
            Entity,
            &AudioPlayer,
            &PlaybackSettings,
            Option<&GlobalTransform>,
        ),
        (Without<AudioSink>, Without<SpatialAudioSink>),
    >,
) {
    let (l_pos, left_world, right_world) = listeners
        .iter()
        .next()
        .map(|(gt, l)| {
            (
                gt.translation(),
                gt.transform_point(l.left_ear_offset),
                gt.transform_point(l.right_ear_offset),
            )
        })
        .unwrap_or((
            Vec3::ZERO,
            Vec3::new(0.15, 0.0, 0.0),
            Vec3::new(-0.15, 0.0, 0.0),
        ));

    for (entity, player, settings, gt) in &pending {
        let Some(src) = sources.get(&player.0) else {
            continue;
        };
        let looping = matches!(settings.mode, PlaybackMode::Loop);
        let vol = settings.volume.to_linear();
        let spd = settings.speed.max(0.01);

        if settings.spatial {
            let scale = settings
                .spatial_scale
                .unwrap_or(device.default_spatial_scale)
                .0;
            let left_ear = (left_world - l_pos) * scale;
            let right_ear = (right_world - l_pos) * scale;
            let emitter = gt.map_or(Vec3::ZERO, |g| (g.translation() - l_pos) * scale);

            let backend = if let Some(ref dev_mutex) = device.sink
                && let Ok(guard) = dev_mutex.lock()
                && let Ok(decoder) = rodio::Decoder::new(Cursor::new(Arc::clone(&src.bytes)))
            {
                let sp = rodio::SpatialPlayer::connect_new(
                    guard.mixer(),
                    emitter.to_array(),
                    left_ear.to_array(),
                    right_ear.to_array(),
                );
                sp.set_volume(vol);
                sp.set_speed(spd);
                if settings.paused {
                    sp.pause();
                }
                if looping {
                    sp.append(decoder.repeat_infinite());
                } else {
                    sp.append(decoder);
                }
                SpatialBackend::Rodio(sp)
            } else {
                SpatialBackend::Virtual(Mutex::new(VirtualPlayback::new(
                    vol,
                    spd,
                    settings.paused,
                    looping,
                    estimate_duration(&src.bytes),
                )))
            };
            commands.entity(entity).insert(SpatialAudioSink { backend });
        } else {
            let backend = if let Some(ref dev_mutex) = device.sink
                && let Ok(guard) = dev_mutex.lock()
                && let Ok(decoder) = rodio::Decoder::new(Cursor::new(Arc::clone(&src.bytes)))
            {
                let p = rodio::Player::connect_new(guard.mixer());
                p.set_volume(vol);
                p.set_speed(spd);
                if settings.paused {
                    p.pause();
                }
                if looping {
                    p.append(decoder.repeat_infinite());
                } else {
                    p.append(decoder);
                }
                SinkBackend::Rodio(p)
            } else {
                SinkBackend::Virtual(Mutex::new(VirtualPlayback::new(
                    vol,
                    spd,
                    settings.paused,
                    looping,
                    estimate_duration(&src.bytes),
                )))
            };
            commands.entity(entity).insert(AudioSink { backend });
        }
    }
}

fn update_spatial_sinks(
    device: Res<AudioOutputDevice>,
    listeners: Query<(&GlobalTransform, &SpatialListener)>,
    emitters: Query<(&GlobalTransform, &PlaybackSettings, &SpatialAudioSink)>,
) {
    let Some((l_gt, listener)) = listeners.iter().next() else {
        return;
    };
    let l_pos = l_gt.translation();
    let left_world = l_gt.transform_point(listener.left_ear_offset);
    let right_world = l_gt.transform_point(listener.right_ear_offset);
    for (gt, settings, sink) in &emitters {
        let scale = settings
            .spatial_scale
            .unwrap_or(device.default_spatial_scale)
            .0;
        let left = (left_world - l_pos) * scale;
        let right = (right_world - l_pos) * scale;
        let pos = (gt.translation() - l_pos) * scale;
        sink.set_ears_position(left, right);
        sink.set_emitter_position(pos);
    }
}

fn cleanup_finished_audio(
    _time: Res<Time>,
    mut commands: crate::ecs::Commands,
    sinks2d: Query<(Entity, &PlaybackSettings, &AudioSink)>,
    sinks3d: Query<(Entity, &PlaybackSettings, &SpatialAudioSink), With<AudioPlayer>>,
) {
    for (entity, settings, sink) in &sinks2d {
        if sink.empty() {
            match settings.mode {
                PlaybackMode::Despawn => commands.entity(entity).despawn(),
                PlaybackMode::Remove => {
                    commands
                        .entity(entity)
                        .remove::<(AudioPlayer, PlaybackSettings, AudioSink)>();
                }
                PlaybackMode::Once | PlaybackMode::Loop => {}
            }
        }
    }
    for (entity, settings, sink) in &sinks3d {
        if sink.empty() {
            match settings.mode {
                PlaybackMode::Despawn => commands.entity(entity).despawn(),
                PlaybackMode::Remove => {
                    commands
                        .entity(entity)
                        .remove::<(AudioPlayer, PlaybackSettings, SpatialAudioSink)>();
                }
                PlaybackMode::Once | PlaybackMode::Loop => {}
            }
        }
    }
}
