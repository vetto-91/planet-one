//! Orologi del motore (`Time`, `Time<Real>`, `Time<Virtual>`, `Time<Fixed>`) e `Timer`.

use crate::ecs::{Resource, World};
use std::marker::PhantomData;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, Default)]
pub struct Real;

#[derive(Clone, Copy, Debug, Default)]
pub struct Virtual;

#[derive(Clone, Copy, Debug, Default)]
pub struct Fixed;

#[derive(Clone, Copy, Debug, Default)]
pub enum TimeUpdateStrategy {
    #[default]
    Automatic,
    ManualDuration(Duration),
    ManualInstant(Instant),
}
impl Resource for TimeUpdateStrategy {}

#[derive(Clone, Debug)]
pub struct Time<T: 'static + Send + Sync = ()> {
    delta: Duration,
    delta_secs: f32,
    elapsed: Duration,
    elapsed_secs: f32,
    paused: bool,
    relative_speed: f32,
    timestep: Duration,
    overstep: Duration,
    last_instant: Option<Instant>,
    _marker: PhantomData<T>,
}

impl<T: 'static + Send + Sync> Resource for Time<T> {}

impl<T: 'static + Send + Sync> Default for Time<T> {
    fn default() -> Self {
        Self {
            delta: Duration::ZERO,
            delta_secs: 0.0,
            elapsed: Duration::ZERO,
            elapsed_secs: 0.0,
            paused: false,
            relative_speed: 1.0,
            // 64 Hz di default (come FixedUpdate di Bevy).
            timestep: Duration::from_nanos(15_625_000),
            overstep: Duration::ZERO,
            last_instant: None,
            _marker: PhantomData,
        }
    }
}

impl<T: 'static + Send + Sync> Time<T> {
    #[inline]
    pub fn delta(&self) -> Duration {
        self.delta
    }

    #[inline]
    pub fn delta_secs(&self) -> f32 {
        self.delta_secs
    }

    #[inline]
    pub fn delta_secs_f64(&self) -> f64 {
        self.delta.as_secs_f64()
    }

    #[inline]
    pub fn elapsed(&self) -> Duration {
        self.elapsed
    }

    #[inline]
    pub fn elapsed_secs(&self) -> f32 {
        self.elapsed_secs
    }

    #[inline]
    pub fn elapsed_secs_f64(&self) -> f64 {
        self.elapsed.as_secs_f64()
    }

    #[inline]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    #[inline]
    pub fn pause(&mut self) {
        self.paused = true;
    }

    #[inline]
    pub fn unpause(&mut self) {
        self.paused = false;
    }

    #[inline]
    pub fn relative_speed(&self) -> f32 {
        self.relative_speed
    }

    #[inline]
    pub fn set_relative_speed(&mut self, ratio: f32) {
        self.relative_speed = ratio.max(0.0);
    }

    pub fn advance_by(&mut self, delta: Duration) {
        self.delta = delta;
        self.delta_secs = delta.as_secs_f32();
        self.elapsed += delta;
        self.elapsed_secs = self.elapsed.as_secs_f32();
    }
}

impl Time<Fixed> {
    pub fn from_seconds(seconds: f64) -> Self {
        Self::from_duration(Duration::from_secs_f64(seconds.max(1e-6)))
    }

    pub fn from_hz(hz: f64) -> Self {
        Self::from_seconds(1.0 / hz.max(1.0))
    }

    pub fn from_duration(timestep: Duration) -> Self {
        Self {
            timestep,
            delta: timestep,
            delta_secs: timestep.as_secs_f32(),
            ..Default::default()
        }
    }

    #[inline]
    pub fn timestep(&self) -> Duration {
        self.timestep
    }

    #[inline]
    pub fn overstep(&self) -> Duration {
        self.overstep
    }

    #[inline]
    pub fn overstep_fraction(&self) -> f32 {
        let step = self.timestep.as_secs_f32();
        if step <= 1e-9 {
            0.0
        } else {
            (self.overstep.as_secs_f32() / step).clamp(0.0, 1.0)
        }
    }
}

pub(crate) fn init_time_resources(world: &mut World) {
    world.init_resource::<TimeUpdateStrategy>();
    world.init_resource::<Time<Real>>();
    world.init_resource::<Time<Virtual>>();
    world.init_resource::<Time<Fixed>>();
    world.init_resource::<Time<()>>();
}

pub(crate) fn advance_frame_time(world: &mut World) {
    let strategy = world
        .get_resource::<TimeUpdateStrategy>()
        .copied()
        .unwrap_or_default();

    let raw_delta = {
        let mut real = world.resource_mut::<Time<Real>>();
        let dt = match strategy {
            TimeUpdateStrategy::ManualDuration(d) => d,
            TimeUpdateStrategy::ManualInstant(now) => {
                let prev = real.last_instant.replace(now);
                prev.map_or(Duration::ZERO, |p| now.saturating_duration_since(p))
            }
            TimeUpdateStrategy::Automatic => {
                let now = Instant::now();
                let prev = real.last_instant.replace(now);
                prev.map_or(Duration::from_secs_f32(1.0 / 60.0), |p| {
                    now.saturating_duration_since(p)
                })
            }
        };
        real.advance_by(dt);
        dt
    };

    // Clampa il delta virtuale a 250 ms per evitare spirali della morte dopo caricamenti pesanti.
    let clamped = raw_delta.min(Duration::from_millis(250));
    let (v_delta, v_elapsed, v_paused, v_speed) = {
        let mut virt = world.resource_mut::<Time<Virtual>>();
        let dt = if virt.paused {
            Duration::ZERO
        } else {
            clamped.mul_f32(virt.relative_speed)
        };
        virt.advance_by(dt);
        (virt.delta, virt.elapsed, virt.paused, virt.relative_speed)
    };

    {
        let mut generic = world.resource_mut::<Time<()>>();
        generic.delta = v_delta;
        generic.delta_secs = v_delta.as_secs_f32();
        generic.elapsed = v_elapsed;
        generic.elapsed_secs = v_elapsed.as_secs_f32();
        generic.paused = v_paused;
        generic.relative_speed = v_speed;
    }

    if let Some(mut diag) = world.get_resource_mut::<crate::diagnostic::DiagnosticsStore>() {
        diag.record_frame(raw_delta.as_secs_f64());
    }
}

pub(crate) fn accumulate_fixed_steps(world: &mut World) -> u32 {
    let v_delta = world.resource::<Time<Virtual>>().delta();
    let mut fixed = world.resource_mut::<Time<Fixed>>();
    fixed.overstep += v_delta;
    let step = fixed.timestep;
    if step.is_zero() {
        return 0;
    }
    let mut count = 0u32;
    // Massimo 16 passi fissi per fotogramma.
    while fixed.overstep >= step && count < 16 {
        fixed.overstep -= step;
        count += 1;
    }
    count
}

pub(crate) fn begin_fixed_step(world: &mut World) {
    let (step, elapsed) = {
        let mut fixed = world.resource_mut::<Time<Fixed>>();
        let s = fixed.timestep;
        fixed.advance_by(s);
        (s, fixed.elapsed)
    };
    let mut generic = world.resource_mut::<Time<()>>();
    generic.delta = step;
    generic.delta_secs = step.as_secs_f32();
    generic.elapsed = elapsed;
    generic.elapsed_secs = elapsed.as_secs_f32();
}

pub(crate) fn end_fixed_loop(world: &mut World) {
    let (v_delta, v_elapsed, v_paused, v_speed) = {
        let virt = world.resource::<Time<Virtual>>();
        (virt.delta, virt.elapsed, virt.paused, virt.relative_speed)
    };
    let mut generic = world.resource_mut::<Time<()>>();
    generic.delta = v_delta;
    generic.delta_secs = v_delta.as_secs_f32();
    generic.elapsed = v_elapsed;
    generic.elapsed_secs = v_elapsed.as_secs_f32();
    generic.paused = v_paused;
    generic.relative_speed = v_speed;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TimerMode {
    Once,
    Repeating,
}

#[derive(Clone, Debug)]
pub struct Timer {
    elapsed: Duration,
    duration: Duration,
    mode: TimerMode,
    finished: bool,
    times_finished_this_tick: u32,
}

impl Default for Timer {
    fn default() -> Self {
        Self::from_seconds(1.0, TimerMode::Once)
    }
}

impl Timer {
    pub fn new(duration: Duration, mode: TimerMode) -> Self {
        Self {
            elapsed: Duration::ZERO,
            duration,
            mode,
            finished: false,
            times_finished_this_tick: 0,
        }
    }

    pub fn from_seconds(seconds: f32, mode: TimerMode) -> Self {
        Self::new(Duration::from_secs_f32(seconds.max(0.0)), mode)
    }

    pub fn tick(&mut self, delta: Duration) -> &Self {
        self.times_finished_this_tick = 0;
        if self.mode == TimerMode::Once && self.finished {
            return self;
        }
        self.elapsed += delta;
        if self.duration.is_zero() {
            self.finished = true;
            self.times_finished_this_tick = 1;
            return self;
        }
        if self.elapsed >= self.duration {
            match self.mode {
                TimerMode::Once => {
                    self.elapsed = self.duration;
                    self.finished = true;
                    self.times_finished_this_tick = 1;
                }
                TimerMode::Repeating => {
                    let count = (self.elapsed.as_nanos() / self.duration.as_nanos()) as u32;
                    self.elapsed = Duration::from_nanos(
                        (self.elapsed.as_nanos() % self.duration.as_nanos()) as u64,
                    );
                    self.finished = true;
                    self.times_finished_this_tick = count;
                }
            }
        } else {
            self.finished = false;
        }
        self
    }

    #[inline]
    pub fn just_finished(&self) -> bool {
        self.times_finished_this_tick > 0
    }

    #[inline]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    #[inline]
    pub fn reset(&mut self) {
        self.elapsed = Duration::ZERO;
        self.finished = false;
        self.times_finished_this_tick = 0;
    }

    #[inline]
    pub fn fraction(&self) -> f32 {
        if self.duration.is_zero() {
            1.0
        } else {
            (self.elapsed.as_secs_f32() / self.duration.as_secs_f32()).clamp(0.0, 1.0)
        }
    }

    #[inline]
    pub fn elapsed_secs(&self) -> f32 {
        self.elapsed.as_secs_f32()
    }

    #[inline]
    pub fn duration(&self) -> Duration {
        self.duration
    }
}
