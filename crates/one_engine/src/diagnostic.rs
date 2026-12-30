//! Diagnostica FPS e tempi di fotogramma (`DiagnosticsStore`, `FrameTimeDiagnosticsPlugin`).

use crate::ecs::{Plugin, Resource};
use hashbrown::HashMap;
use std::collections::VecDeque;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DiagnosticPath(&'static str);

impl DiagnosticPath {
    pub const fn const_new(path: &'static str) -> Self {
        Self(path)
    }

    pub const fn as_str(&self) -> &'static str {
        self.0
    }
}

#[derive(Clone, Debug)]
pub struct Diagnostic {
    history: VecDeque<f64>,
    max_history: usize,
    sum: f64,
}

impl Default for Diagnostic {
    fn default() -> Self {
        Self::new(24)
    }
}

impl Diagnostic {
    pub fn new(max_history: usize) -> Self {
        Self {
            history: VecDeque::with_capacity(max_history),
            max_history: max_history.max(1),
            sum: 0.0,
        }
    }

    pub fn push(&mut self, value: f64) {
        if !value.is_finite() {
            return;
        }
        if self.history.len() >= self.max_history
            && let Some(old) = self.history.pop_front()
        {
            self.sum -= old;
        }
        self.history.push_back(value);
        self.sum += value;
    }

    pub fn value(&self) -> Option<f64> {
        self.history.back().copied()
    }

    pub fn smoothed(&self) -> Option<f64> {
        if self.history.is_empty() {
            None
        } else {
            Some(self.sum / self.history.len() as f64)
        }
    }

    pub fn average(&self) -> Option<f64> {
        self.smoothed()
    }
}

#[derive(Clone, Debug, Default)]
pub struct DiagnosticsStore {
    map: HashMap<DiagnosticPath, Diagnostic>,
}

impl Resource for DiagnosticsStore {}

impl DiagnosticsStore {
    pub fn get(&self, path: &DiagnosticPath) -> Option<&Diagnostic> {
        self.map.get(path)
    }

    pub fn record_frame(&mut self, dt_secs: f64) {
        if dt_secs > 1e-6 && dt_secs < 10.0 {
            let fps = 1.0 / dt_secs;
            self.map
                .entry(FrameTimeDiagnosticsPlugin::FPS)
                .or_default()
                .push(fps);
            self.map
                .entry(FrameTimeDiagnosticsPlugin::FRAME_TIME)
                .or_default()
                .push(dt_secs * 1000.0);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FrameTimeDiagnosticsPlugin;

impl FrameTimeDiagnosticsPlugin {
    pub const FPS: DiagnosticPath = DiagnosticPath::const_new("fps");
    pub const FRAME_TIME: DiagnosticPath = DiagnosticPath::const_new("frame_time");
}

impl Plugin for FrameTimeDiagnosticsPlugin {
    fn build(&self, app: &mut crate::ecs::App) {
        app.init_resource::<DiagnosticsStore>();
    }
}
