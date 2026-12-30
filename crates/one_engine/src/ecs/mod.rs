//! Sottosistema ECS (Entity-Component-System) sparse-set di OneEngine.

pub mod params;
pub mod query;
pub mod schedule;
pub mod storage;
pub mod world;

pub use params::{
    ChildSpawnerCommands, CommandQueue, Commands, EntityCommands, Local, MessageReader,
    MessageWriter, NextState, Res, ResMut, State, SystemState,
};
pub use query::{
    Added, Changed, Has, Or, Query, QueryData, QueryEntityError, QueryFilter, QueryIter,
    QuerySingleError, QueryState, With, Without,
};
pub use schedule::{
    App, AppLabel, BoxedCondition, BoxedSystem, ExtractSchedule, First, FixedUpdate, IntoCondition,
    IntoObserver, IntoScheduleConfigs, IntoSetConfigs, IntoSystem, IntoSystemSet, Last, OnEnter,
    OnExit, Plugin, Plugins, PostUpdate, PreStartup, PreUpdate, Render, RenderApp,
    RunFixedMainLoop, Schedule, ScheduleKey, ScheduleLabel, Startup, StateTransition, SubApp,
    SystemSet, SystemSetKey, TransformSystems, Update, in_state, not, resource_exists,
    state_changed,
};
pub use storage::{Bundle, ComponentColumn, Entity, Mut, Ref};
pub use world::{
    EntityRef, EntityWorldMut, Messages, On, UnsafeWorldCell, World, WorldChildSpawner,
};

/// Trait per ogni componente memorizzabile su un'entità dell'ECS.
pub trait Component: 'static + Send + Sync {
    /// Hook opzionale invocato quando il componente viene inserito per la prima volta su `entity`
    /// (usato per garantire componenti compagni richiesti come `Transform -> GlobalTransform`).
    #[inline]
    fn on_insert(_world: &mut World, _entity: Entity) {}
}

pub trait Resource: 'static + Send + Sync {}
pub trait Message: 'static + Send + Sync {}
pub trait States: 'static + Send + Sync + Clone + Eq + std::hash::Hash + std::fmt::Debug {}
pub trait Reflect: 'static + Send + Sync {}

pub trait FromWorld {
    fn from_world(world: &mut World) -> Self;
}

impl<T: Default> FromWorld for T {
    #[inline]
    fn from_world(_world: &mut World) -> Self {
        T::default()
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct SystemChangeTick {
    pub last_run: u32,
    pub this_run: u32,
}

pub trait SystemParam {
    type State: Send + Sync + 'static;
    type Item<'w, 's>;

    fn init_state(world: &mut World) -> Self::State;

    /// # Safety
    /// Il chiamante deve garantire che nessun altro parametro attivo acceda in modo
    /// conflittuale alle stesse colonne o risorse di `world`.
    unsafe fn get_param<'w, 's>(
        state: &'s mut Self::State,
        world: UnsafeWorldCell<'w>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'w, 's>;

    #[inline]
    fn apply(_state: &mut Self::State, _world: &mut World) {}
}

pub mod system {
    pub use super::{Commands, Local, Res, ResMut, SystemChangeTick, SystemParam, SystemState};
    pub use one_engine_macros::SystemParam;
}
