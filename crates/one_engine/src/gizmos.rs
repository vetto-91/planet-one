//! Linee di debug 3D (`Gizmos`, `GizmoConfigStore`, `DefaultGizmoConfigGroup`).

use crate::color::Color;
use crate::ecs::{
    First, Plugin, ResMut, Resource, SystemChangeTick, SystemParam, UnsafeWorldCell, World,
};
use glam::Vec3;
use hashbrown::HashMap;
use std::any::{Any, TypeId};

#[derive(Clone, Debug)]
pub struct GizmoConfig {
    pub enabled: bool,
    pub line_width: f32,
    pub depth_bias: f32,
}

impl Default for GizmoConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            line_width: 2.0,
            depth_bias: 0.0,
        }
    }
}

pub trait GizmoConfigGroup: Default + Send + Sync + 'static {}

#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultGizmoConfigGroup;
impl GizmoConfigGroup for DefaultGizmoConfigGroup {}

#[derive(Default)]
pub struct GizmoConfigStore {
    configs: HashMap<TypeId, (GizmoConfig, Box<dyn Any + Send + Sync>)>,
}
impl Resource for GizmoConfigStore {}

impl GizmoConfigStore {
    pub fn config<T: GizmoConfigGroup>(&self) -> (&GizmoConfig, &T) {
        let entry = self.configs.get(&TypeId::of::<T>());
        match entry {
            Some((cfg, group)) => (cfg, group.downcast_ref::<T>().unwrap()),
            None => panic!(
                "GizmoConfigGroup non registrato: {}",
                std::any::type_name::<T>()
            ),
        }
    }

    pub fn config_mut<T: GizmoConfigGroup>(&mut self) -> (&mut GizmoConfig, &mut T) {
        let entry = self
            .configs
            .entry(TypeId::of::<T>())
            .or_insert_with(|| (GizmoConfig::default(), Box::new(T::default())));
        (&mut entry.0, entry.1.downcast_mut::<T>().unwrap())
    }

    pub fn is_enabled<T: GizmoConfigGroup>(&self) -> bool {
        self.configs
            .get(&TypeId::of::<T>())
            .is_none_or(|(cfg, _)| cfg.enabled)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct GizmoLine {
    pub start: Vec3,
    pub end: Vec3,
    pub color: [f32; 4],
}

#[derive(Default)]
pub struct GizmoBuffer {
    pub lines: Vec<GizmoLine>,
}
impl Resource for GizmoBuffer {}

pub struct Gizmos<'w, 's, Config: GizmoConfigGroup = DefaultGizmoConfigGroup> {
    buffer: &'w mut GizmoBuffer,
    enabled: bool,
    _marker: std::marker::PhantomData<(&'s (), Config)>,
}

impl<'w, 's, Config: GizmoConfigGroup> SystemParam for Gizmos<'w, 's, Config> {
    type State = ();
    type Item<'world, 'state> = Gizmos<'world, 'state, Config>;

    fn init_state(world: &mut World) {
        world.init_resource::<GizmoBuffer>();
        world.init_resource::<GizmoConfigStore>();
        let _ = world
            .resource_mut::<GizmoConfigStore>()
            .config_mut::<Config>();
    }

    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        _change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let enabled = unsafe { world.resource_data::<GizmoConfigStore>() }
            .and_then(|d| d.value.downcast_ref::<GizmoConfigStore>())
            .is_none_or(|s| s.is_enabled::<Config>());
        let data = unsafe { world.resource_data_mut::<GizmoBuffer>() }.unwrap();
        let buffer = data.value.downcast_mut::<GizmoBuffer>().unwrap();
        Gizmos {
            buffer,
            enabled,
            _marker: std::marker::PhantomData,
        }
    }
}

impl<'w, 's, Config: GizmoConfigGroup> Gizmos<'w, 's, Config> {
    #[inline]
    pub fn line(&mut self, start: Vec3, end: Vec3, color: impl Into<Color>) {
        if self.enabled {
            let lin = color.into().to_linear();
            self.buffer.lines.push(GizmoLine {
                start,
                end,
                color: lin.to_f32_array(),
            });
        }
    }

    pub fn ray(&mut self, origin: Vec3, vector: Vec3, color: impl Into<Color>) {
        self.line(origin, origin + vector, color);
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GizmoPlugin;

impl Plugin for GizmoPlugin {
    fn build(&self, app: &mut crate::ecs::App) {
        app.init_resource::<GizmoConfigStore>()
            .init_resource::<GizmoBuffer>()
            .add_systems(First, |mut buf: ResMut<GizmoBuffer>| {
                buf.lines.clear();
            });
        let _ = app
            .world_mut()
            .resource_mut::<GizmoConfigStore>()
            .config_mut::<DefaultGizmoConfigGroup>();
    }
}

pub mod config {
    pub use super::{DefaultGizmoConfigGroup, GizmoConfig, GizmoConfigGroup, GizmoConfigStore};
}
