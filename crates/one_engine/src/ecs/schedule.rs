//! Scheduler, sistemi, condizioni `run_if`, ordinamenti (`chain`, `before`, `after`, `in_set`),
//! observer `On<E>`, `Schedule` e `App`.

use crate::ecs::params::{NextState, State};
use crate::ecs::storage::Entity;
use crate::ecs::world::{On, World};
use crate::ecs::{Resource, States, SystemChangeTick, SystemParam};
use hashbrown::{HashMap, HashSet};
use std::any::{Any, TypeId};
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

// --- Identificatori di SystemSet e ScheduleLabel ---

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct SystemSetKey {
    pub type_id: TypeId,
    pub value_hash: u64,
}

impl SystemSetKey {
    pub fn from_set<S: SystemSet>(set: &S) -> Self {
        let mut h = DefaultHasher::new();
        set.hash(&mut h);
        Self {
            type_id: TypeId::of::<S>(),
            value_hash: h.finish(),
        }
    }

    pub fn from_fn_type<F: 'static>() -> Self {
        Self {
            type_id: TypeId::of::<F>(),
            value_hash: 0,
        }
    }
}

pub trait SystemSet: 'static + Send + Sync + Clone + Eq + Hash + std::fmt::Debug {}

pub trait IntoSystemSet<Marker> {
    fn into_system_set_key(self) -> SystemSetKey;
}

pub struct SetMarker;
pub struct FnSetMarker<M>(std::marker::PhantomData<fn() -> M>);

impl<S: SystemSet> IntoSystemSet<SetMarker> for S {
    fn into_system_set_key(self) -> SystemSetKey {
        SystemSetKey::from_set(&self)
    }
}

impl<M: 'static, F: IntoSystem<M> + 'static> IntoSystemSet<FnSetMarker<M>> for F {
    fn into_system_set_key(self) -> SystemSetKey {
        let _ = self;
        SystemSetKey::from_fn_type::<F>()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ScheduleKey {
    pub type_id: TypeId,
    pub value_hash: u64,
}

pub trait ScheduleLabel: 'static + Send + Sync + Clone + Eq + Hash + std::fmt::Debug {
    fn schedule_key(&self) -> ScheduleKey {
        let mut h = DefaultHasher::new();
        self.hash(&mut h);
        ScheduleKey {
            type_id: TypeId::of::<Self>(),
            value_hash: h.finish(),
        }
    }
}

macro_rules! define_schedule_labels {
    ($($name:ident),+) => {
        $(
            #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
            pub struct $name;
            impl ScheduleLabel for $name {}
        )+
    };
}

define_schedule_labels!(
    PreStartup,
    Startup,
    First,
    PreUpdate,
    StateTransition,
    RunFixedMainLoop,
    FixedUpdate,
    Update,
    PostUpdate,
    Last,
    ExtractSchedule,
    Render
);

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OnEnter<S: States>(pub S);
impl<S: States> ScheduleLabel for OnEnter<S> {}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct OnExit<S: States>(pub S);
impl<S: States> ScheduleLabel for OnExit<S> {}

// --- System & Condition ---

pub trait BoxedSystem: Send + Sync + 'static {
    fn name(&self) -> &'static str;
    fn initialize(&mut self, world: &mut World);
    fn run(&mut self, world: &mut World);
}

pub trait BoxedCondition: Send + Sync + 'static {
    fn initialize(&mut self, world: &mut World);
    fn check(&mut self, world: &mut World) -> bool;
}

pub trait IntoSystem<Marker>: 'static + Send + Sync + Sized {
    fn into_boxed_system(self) -> (Box<dyn BoxedSystem>, SystemSetKey);
}

pub trait IntoCondition<Marker>: 'static + Send + Sync + Sized {
    fn into_boxed_condition(self) -> Box<dyn BoxedCondition>;

    fn and<M2, C2: IntoCondition<M2>>(self, other: C2) -> AndCondition<Self, C2, Marker, M2> {
        AndCondition(self, other, std::marker::PhantomData)
    }

    fn or<M2, C2: IntoCondition<M2>>(self, other: C2) -> OrCondition<Self, C2, Marker, M2> {
        OrCondition(self, other, std::marker::PhantomData)
    }
}

pub struct AndCondition<A, B, MA, MB>(A, B, std::marker::PhantomData<fn() -> (MA, MB)>);
pub struct OrCondition<A, B, MA, MB>(A, B, std::marker::PhantomData<fn() -> (MA, MB)>);
pub struct NotCondition<A, MA>(A, std::marker::PhantomData<fn() -> MA>);

pub fn not<M, C: IntoCondition<M>>(cond: C) -> NotCondition<C, M> {
    NotCondition(cond, std::marker::PhantomData)
}

struct CombinedCond {
    a: Box<dyn BoxedCondition>,
    b: Box<dyn BoxedCondition>,
    is_and: bool,
}

impl BoxedCondition for CombinedCond {
    fn initialize(&mut self, world: &mut World) {
        self.a.initialize(world);
        self.b.initialize(world);
    }

    fn check(&mut self, world: &mut World) -> bool {
        if self.is_and {
            self.a.check(world) && self.b.check(world)
        } else {
            self.a.check(world) || self.b.check(world)
        }
    }
}

struct NegatedCond(Box<dyn BoxedCondition>);

impl BoxedCondition for NegatedCond {
    fn initialize(&mut self, world: &mut World) {
        self.0.initialize(world);
    }

    fn check(&mut self, world: &mut World) -> bool {
        !self.0.check(world)
    }
}

impl<A: IntoCondition<MA>, B: IntoCondition<MB>, MA: 'static, MB: 'static>
    IntoCondition<(MA, MB, u8)> for AndCondition<A, B, MA, MB>
{
    fn into_boxed_condition(self) -> Box<dyn BoxedCondition> {
        Box::new(CombinedCond {
            a: self.0.into_boxed_condition(),
            b: self.1.into_boxed_condition(),
            is_and: true,
        })
    }
}

impl<A: IntoCondition<MA>, B: IntoCondition<MB>, MA: 'static, MB: 'static>
    IntoCondition<(MA, MB, u16)> for OrCondition<A, B, MA, MB>
{
    fn into_boxed_condition(self) -> Box<dyn BoxedCondition> {
        Box::new(CombinedCond {
            a: self.0.into_boxed_condition(),
            b: self.1.into_boxed_condition(),
            is_and: false,
        })
    }
}

impl<A: IntoCondition<MA>, MA: 'static> IntoCondition<(MA, u32)> for NotCondition<A, MA> {
    fn into_boxed_condition(self) -> Box<dyn BoxedCondition> {
        Box::new(NegatedCond(self.0.into_boxed_condition()))
    }
}

// Condizioni standard: `in_state`, `state_changed`, `resource_exists`
pub fn in_state<S: States>(target: S) -> impl FnMut(Option<Res<'_, State<S>>>) -> bool + Clone {
    move |cur: Option<Res<'_, State<S>>>| cur.is_some_and(|s| *s.get() == target)
}

pub fn state_changed<S: States>(state: Option<Res<'_, State<S>>>) -> bool {
    state.is_some_and(|s| s.is_changed())
}

pub fn resource_exists<R: Resource>(res: Option<Res<'_, R>>) -> bool {
    res.is_some()
}

use crate::ecs::params::Res;

// --- Implementazione FnMut(...) -> () per System e FnMut(...) -> bool per Condition ---

struct FnSystem<F, P: SystemParam + 'static> {
    func: F,
    state: Option<P::State>,
    last_run: u32,
    name: &'static str,
}

struct FnCondition<F, P: SystemParam + 'static> {
    func: F,
    state: Option<P::State>,
    last_run: u32,
}

macro_rules! impl_fn_systems {
    ($($P:ident),*) => {
        #[allow(non_snake_case, unused_variables, unused_mut)]
        impl<Func, $($P: SystemParam + 'static),*> BoxedSystem for FnSystem<Func, ($($P,)*)>
        where
            Func: Send + Sync + 'static,
            for<'a> &'a mut Func:
                FnMut($($P),*) +
                FnMut($(<$P as SystemParam>::Item<'_, '_>),*),
        {
            fn name(&self) -> &'static str {
                self.name
            }

            fn initialize(&mut self, world: &mut World) {
                if self.state.is_none() {
                    self.state = Some(<($($P,)*) as SystemParam>::init_state(world));
                }
            }

            fn run(&mut self, world: &mut World) {
                if self.state.is_none() {
                    self.initialize(world);
                }
                let this_run = world.change_tick();
                let ticks = SystemChangeTick {
                    last_run: self.last_run,
                    this_run,
                };
                self.last_run = this_run;
                let state = self.state.as_mut().unwrap();
                {
                    #[inline(always)]
                    #[allow(clippy::too_many_arguments)]
                    fn call_inner<$($P,)*>(
                        mut f: impl FnMut($($P),*),
                        $($P: $P,)*
                    ) {
                        f($($P),*);
                    }
                    let ($($P,)*) = unsafe {
                        <($($P,)*) as SystemParam>::get_param(
                            state,
                            world.as_unsafe_world_cell(),
                            ticks,
                        )
                    };
                    call_inner(&mut self.func, $($P),*);
                }
                world.increment_change_tick();
                <($($P,)*) as SystemParam>::apply(state, world);
                world.increment_change_tick();
            }
        }

        #[allow(non_snake_case)]
        impl<Func, $($P: SystemParam + 'static),*> IntoSystem<fn($($P,)*)> for Func
        where
            Func: Send + Sync + 'static,
            for<'a> &'a mut Func:
                FnMut($($P),*) +
                FnMut($(<$P as SystemParam>::Item<'_, '_>),*),
        {
            fn into_boxed_system(self) -> (Box<dyn BoxedSystem>, SystemSetKey) {
                let key = SystemSetKey::from_fn_type::<Func>();
                (
                    Box::new(FnSystem::<Func, ($($P,)*)> {
                        func: self,
                        state: None,
                        last_run: 0,
                        name: std::any::type_name::<Func>(),
                    }),
                    key,
                )
            }
        }

        #[allow(non_snake_case, unused_variables, unused_mut)]
        impl<Func, $($P: SystemParam + 'static),*> BoxedCondition for FnCondition<Func, ($($P,)*)>
        where
            Func: Send + Sync + 'static,
            for<'a> &'a mut Func:
                FnMut($($P),*) -> bool +
                FnMut($(<$P as SystemParam>::Item<'_, '_>),*) -> bool,
        {
            fn initialize(&mut self, world: &mut World) {
                if self.state.is_none() {
                    self.state = Some(<($($P,)*) as SystemParam>::init_state(world));
                }
            }

            fn check(&mut self, world: &mut World) -> bool {
                if self.state.is_none() {
                    self.initialize(world);
                }
                let this_run = world.change_tick();
                let ticks = SystemChangeTick {
                    last_run: self.last_run,
                    this_run,
                };
                self.last_run = this_run;
                let state = self.state.as_mut().unwrap();
                let res = {
                    #[inline(always)]
                    #[allow(clippy::too_many_arguments)]
                    fn call_inner<$($P,)*>(
                        mut f: impl FnMut($($P),*) -> bool,
                        $($P: $P,)*
                    ) -> bool {
                        f($($P),*)
                    }
                    let ($($P,)*) = unsafe {
                        <($($P,)*) as SystemParam>::get_param(
                            state,
                            world.as_unsafe_world_cell(),
                            ticks,
                        )
                    };
                    call_inner(&mut self.func, $($P),*)
                };
                <($($P,)*) as SystemParam>::apply(state, world);
                res
            }
        }

        #[allow(non_snake_case)]
        impl<Func, $($P: SystemParam + 'static),*> IntoCondition<fn($($P,)*) -> bool> for Func
        where
            Func: Send + Sync + 'static,
            for<'a> &'a mut Func:
                FnMut($($P),*) -> bool +
                FnMut($(<$P as SystemParam>::Item<'_, '_>),*) -> bool,
        {
            fn into_boxed_condition(self) -> Box<dyn BoxedCondition> {
                Box::new(FnCondition::<Func, ($($P,)*)> {
                    func: self,
                    state: None,
                    last_run: 0,
                })
            }
        }
    };
}

pub struct ExclusiveSystemMarker;

struct ExclusiveFnSystem<F> {
    func: F,
    name: &'static str,
}

impl<F: FnMut(&mut World) + Send + Sync + 'static> BoxedSystem for ExclusiveFnSystem<F> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn initialize(&mut self, _world: &mut World) {}

    fn run(&mut self, world: &mut World) {
        (self.func)(world);
        world.increment_change_tick();
    }
}

impl<F: FnMut(&mut World) + Send + Sync + 'static> IntoSystem<ExclusiveSystemMarker> for F {
    fn into_boxed_system(self) -> (Box<dyn BoxedSystem>, SystemSetKey) {
        (
            Box::new(ExclusiveFnSystem {
                func: self,
                name: std::any::type_name::<F>(),
            }),
            SystemSetKey::from_fn_type::<F>(),
        )
    }
}

pub struct ExclusiveSystemWithLocalMarker<T>(std::marker::PhantomData<fn() -> T>);

struct ExclusiveFnSystemWithLocal<F, T> {
    func: F,
    state: Option<T>,
    name: &'static str,
}

impl<F, T> BoxedSystem for ExclusiveFnSystemWithLocal<F, T>
where
    T: Default + Send + Sync + 'static,
    F: FnMut(&mut World, crate::ecs::params::Local<'_, T>) + Send + Sync + 'static,
{
    fn name(&self) -> &'static str {
        self.name
    }

    fn initialize(&mut self, _world: &mut World) {
        if self.state.is_none() {
            self.state = Some(T::default());
        }
    }

    fn run(&mut self, world: &mut World) {
        if self.state.is_none() {
            self.state = Some(T::default());
        }
        let state = self.state.as_mut().unwrap();
        (self.func)(world, crate::ecs::params::Local::from_mut(state));
        world.increment_change_tick();
    }
}

impl<F, T> IntoSystem<ExclusiveSystemWithLocalMarker<T>> for F
where
    T: Default + Send + Sync + 'static,
    F: FnMut(&mut World, crate::ecs::params::Local<'_, T>) + Send + Sync + 'static,
{
    fn into_boxed_system(self) -> (Box<dyn BoxedSystem>, SystemSetKey) {
        (
            Box::new(ExclusiveFnSystemWithLocal {
                func: self,
                state: None,
                name: std::any::type_name::<F>(),
            }),
            SystemSetKey::from_fn_type::<F>(),
        )
    }
}

impl_fn_systems!();
impl_fn_systems!(P0);
impl_fn_systems!(P0, P1);
impl_fn_systems!(P0, P1, P2);
impl_fn_systems!(P0, P1, P2, P3);
impl_fn_systems!(P0, P1, P2, P3, P4);
impl_fn_systems!(P0, P1, P2, P3, P4, P5);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7, P8);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12);
impl_fn_systems!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13);
impl_fn_systems!(
    P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14
);
impl_fn_systems!(
    P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11, P12, P13, P14, P15
);

// --- Observer (`FnMut(On<E>, P0, P1, ...)`) ---

pub trait ErasedObserver: Send + Sync + 'static {
    fn run(&mut self, world: &mut World, target: Entity, event: &dyn Any);
}

pub trait IntoObserver<E: 'static, Marker>: Send + Sync + 'static {
    fn into_observer(self) -> Box<dyn ErasedObserver>;
}

struct FnObserver<E: 'static, F, P: SystemParam + 'static> {
    func: F,
    state: Option<P::State>,
    last_run: u32,
    _marker: std::marker::PhantomData<fn(&E)>,
}

macro_rules! impl_observers {
    ($($P:ident),*) => {
        #[allow(non_snake_case, unused_variables, unused_mut)]
        impl<E: 'static, Func, $($P: SystemParam + 'static),*> ErasedObserver
            for FnObserver<E, Func, ($($P,)*)>
        where
            Func: Send + Sync + 'static,
            for<'a> &'a mut Func:
                FnMut(On<'_, E>, $($P),*) +
                FnMut(On<'_, E>, $(<$P as SystemParam>::Item<'_, '_>),*),
        {
            fn run(&mut self, world: &mut World, target: Entity, event_any: &dyn Any) {
                let Some(event) = event_any.downcast_ref::<E>() else {
                    return;
                };
                if self.state.is_none() {
                    self.state = Some(<($($P,)*) as SystemParam>::init_state(world));
                }
                let this_run = world.change_tick();
                let ticks = SystemChangeTick {
                    last_run: self.last_run,
                    this_run,
                };
                self.last_run = this_run;
                let state = self.state.as_mut().unwrap();
                {
                    #[inline(always)]
                    #[allow(clippy::too_many_arguments)]
                    fn call_obs<'e, Ev: 'static, $($P,)*>(
                        mut f: impl FnMut(On<'e, Ev>, $($P),*),
                        on: On<'e, Ev>,
                        $($P: $P,)*
                    ) {
                        f(on, $($P),*);
                    }
                    let ($($P,)*) = unsafe {
                        <($($P,)*) as SystemParam>::get_param(
                            state,
                            world.as_unsafe_world_cell(),
                            ticks,
                        )
                    };
                    let on = On {
                        entity: target,
                        event,
                    };
                    call_obs(&mut self.func, on, $($P),*);
                }
                world.increment_change_tick();
                <($($P,)*) as SystemParam>::apply(state, world);
                world.increment_change_tick();
            }
        }

        #[allow(non_snake_case)]
        impl<E: 'static, Func, $($P: SystemParam + 'static),*> IntoObserver<E, fn(On<'_, E>, $($P,)*)>
            for Func
        where
            Func: Send + Sync + 'static,
            for<'a> &'a mut Func:
                FnMut(On<'_, E>, $($P),*) +
                FnMut(On<'_, E>, $(<$P as SystemParam>::Item<'_, '_>),*),
        {
            fn into_observer(self) -> Box<dyn ErasedObserver> {
                Box::new(FnObserver::<E, Func, ($($P,)*)> {
                    func: self,
                    state: None,
                    last_run: 0,
                    _marker: std::marker::PhantomData,
                })
            }
        }
    };
}

impl_observers!();
impl_observers!(P0);
impl_observers!(P0, P1);
impl_observers!(P0, P1, P2);
impl_observers!(P0, P1, P2, P3);
impl_observers!(P0, P1, P2, P3, P4);
impl_observers!(P0, P1, P2, P3, P4, P5);
impl_observers!(P0, P1, P2, P3, P4, P5, P6);
impl_observers!(P0, P1, P2, P3, P4, P5, P6, P7);
impl_observers!(P0, P1, P2, P3, P4, P5, P6, P7, P8);
impl_observers!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9);
impl_observers!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10);
impl_observers!(P0, P1, P2, P3, P4, P5, P6, P7, P8, P9, P10, P11);

// --- Configurazione dei nodi di Schedule (`chain`, `before`, `after`, `in_set`, `run_if`) ---

pub struct SystemNodeConfig {
    pub system: Box<dyn BoxedSystem>,
    pub sets: Vec<SystemSetKey>,
    pub before: Vec<SystemSetKey>,
    pub after: Vec<SystemSetKey>,
    pub conditions: Vec<Box<dyn BoxedCondition>>,
}

pub struct ScheduleConfigs {
    pub nodes: Vec<SystemNodeConfig>,
}

static CHAIN_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

struct ChainGroupMarker;

struct SharedCond(std::sync::Arc<std::sync::Mutex<Box<dyn BoxedCondition>>>);

impl BoxedCondition for SharedCond {
    fn initialize(&mut self, world: &mut World) {
        if let Ok(mut guard) = self.0.lock() {
            guard.initialize(world);
        }
    }

    fn check(&mut self, world: &mut World) -> bool {
        self.0.lock().is_ok_and(|mut guard| guard.check(world))
    }
}

pub trait IntoScheduleConfigs<Marker>: Sized {
    fn into_configs(self) -> ScheduleConfigs;

    fn before<M, S: IntoSystemSet<M>>(self, set: S) -> ScheduleConfigs {
        let key = set.into_system_set_key();
        let mut cfg = self.into_configs();
        for n in &mut cfg.nodes {
            n.before.push(key);
        }
        cfg
    }

    fn after<M, S: IntoSystemSet<M>>(self, set: S) -> ScheduleConfigs {
        let key = set.into_system_set_key();
        let mut cfg = self.into_configs();
        for n in &mut cfg.nodes {
            n.after.push(key);
        }
        cfg
    }

    fn in_set<S: SystemSet>(self, set: S) -> ScheduleConfigs {
        let key = SystemSetKey::from_set(&set);
        let mut cfg = self.into_configs();
        for n in &mut cfg.nodes {
            if !n.sets.contains(&key) {
                n.sets.push(key);
            }
        }
        cfg
    }

    fn chain(self) -> ScheduleConfigs {
        let mut cfg = self.into_configs();
        let base = CHAIN_SEQ.fetch_add(
            cfg.nodes.len() as u64 + 1,
            std::sync::atomic::Ordering::Relaxed,
        );
        let mut prev_key: Option<SystemSetKey> = None;
        for (idx, n) in cfg.nodes.iter_mut().enumerate() {
            let my_key = SystemSetKey {
                type_id: TypeId::of::<ChainGroupMarker>(),
                value_hash: base + idx as u64,
            };
            n.sets.push(my_key);
            if let Some(pk) = prev_key {
                n.after.push(pk);
            }
            prev_key = Some(my_key);
        }
        cfg
    }

    fn run_if<M, C: IntoCondition<M>>(self, condition: C) -> ScheduleConfigs {
        let mut cfg = self.into_configs();
        if cfg.nodes.len() <= 1 {
            if let Some(n) = cfg.nodes.first_mut() {
                n.conditions.push(condition.into_boxed_condition());
            }
        } else {
            let shared =
                std::sync::Arc::new(std::sync::Mutex::new(condition.into_boxed_condition()));
            for n in &mut cfg.nodes {
                n.conditions
                    .push(Box::new(SharedCond(std::sync::Arc::clone(&shared))));
            }
        }
        cfg
    }

    fn ambiguous_with_all(self) -> ScheduleConfigs {
        self.into_configs()
    }
}

pub struct ConfigMarker;
pub struct SysMarker<M>(std::marker::PhantomData<fn() -> M>);

impl IntoScheduleConfigs<ConfigMarker> for ScheduleConfigs {
    fn into_configs(self) -> ScheduleConfigs {
        self
    }
}

impl<M: 'static, S: IntoSystem<M>> IntoScheduleConfigs<SysMarker<M>> for S {
    fn into_configs(self) -> ScheduleConfigs {
        let (system, fn_key) = self.into_boxed_system();
        ScheduleConfigs {
            nodes: vec![SystemNodeConfig {
                system,
                sets: vec![fn_key],
                before: Vec::new(),
                after: Vec::new(),
                conditions: Vec::new(),
            }],
        }
    }
}

macro_rules! impl_schedule_config_tuples {
    ($(($idx:tt, $C:ident, $M:ident)),+) => {
        impl<$($C: IntoScheduleConfigs<$M>, $M),+> IntoScheduleConfigs<($($M,)+)> for ($($C,)+) {
            fn into_configs(self) -> ScheduleConfigs {
                let mut nodes = Vec::new();
                $(
                    nodes.extend(self.$idx.into_configs().nodes);
                )+
                ScheduleConfigs { nodes }
            }
        }
    };
}

impl_schedule_config_tuples!((0, C0, M0));
impl_schedule_config_tuples!((0, C0, M0), (1, C1, M1));
impl_schedule_config_tuples!((0, C0, M0), (1, C1, M1), (2, C2, M2));
impl_schedule_config_tuples!((0, C0, M0), (1, C1, M1), (2, C2, M2), (3, C3, M3));
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18),
    (19, C19, M19)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18),
    (19, C19, M19),
    (20, C20, M20)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18),
    (19, C19, M19),
    (20, C20, M20),
    (21, C21, M21)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18),
    (19, C19, M19),
    (20, C20, M20),
    (21, C21, M21),
    (22, C22, M22)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18),
    (19, C19, M19),
    (20, C20, M20),
    (21, C21, M21),
    (22, C22, M22),
    (23, C23, M23)
);
impl_schedule_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5),
    (6, C6, M6),
    (7, C7, M7),
    (8, C8, M8),
    (9, C9, M9),
    (10, C10, M10),
    (11, C11, M11),
    (12, C12, M12),
    (13, C13, M13),
    (14, C14, M14),
    (15, C15, M15),
    (16, C16, M16),
    (17, C17, M17),
    (18, C18, M18),
    (19, C19, M19),
    (20, C20, M20),
    (21, C21, M21),
    (22, C22, M22),
    (23, C23, M23),
    (24, C24, M24)
);

// --- Configurazione di SystemSet (`configure_sets`) ---

pub struct SetOrderRule {
    pub set: SystemSetKey,
    pub before: Vec<SystemSetKey>,
    pub after: Vec<SystemSetKey>,
    pub parent_sets: Vec<SystemSetKey>,
}

pub struct SetConfigs {
    pub rules: Vec<SetOrderRule>,
}

pub trait IntoSetConfigs<Marker>: Sized {
    fn into_set_configs(self) -> SetConfigs;

    fn before<M, S: IntoSystemSet<M>>(self, set: S) -> SetConfigs {
        let key = set.into_system_set_key();
        let mut cfg = self.into_set_configs();
        for r in &mut cfg.rules {
            r.before.push(key);
        }
        cfg
    }

    fn after<M, S: IntoSystemSet<M>>(self, set: S) -> SetConfigs {
        let key = set.into_system_set_key();
        let mut cfg = self.into_set_configs();
        for r in &mut cfg.rules {
            r.after.push(key);
        }
        cfg
    }

    fn in_set<S: SystemSet>(self, set: S) -> SetConfigs {
        let key = SystemSetKey::from_set(&set);
        let mut cfg = self.into_set_configs();
        for r in &mut cfg.rules {
            r.parent_sets.push(key);
        }
        cfg
    }

    fn chain(self) -> SetConfigs {
        let mut cfg = self.into_set_configs();
        for i in 1..cfg.rules.len() {
            let prev = cfg.rules[i - 1].set;
            cfg.rules[i].after.push(prev);
        }
        cfg
    }
}

impl IntoSetConfigs<ConfigMarker> for SetConfigs {
    fn into_set_configs(self) -> SetConfigs {
        self
    }
}

impl<S: SystemSet> IntoSetConfigs<SetMarker> for S {
    fn into_set_configs(self) -> SetConfigs {
        SetConfigs {
            rules: vec![SetOrderRule {
                set: SystemSetKey::from_set(&self),
                before: Vec::new(),
                after: Vec::new(),
                parent_sets: Vec::new(),
            }],
        }
    }
}

macro_rules! impl_set_config_tuples {
    ($(($idx:tt, $C:ident, $M:ident)),+) => {
        impl<$($C: IntoSetConfigs<$M>, $M),+> IntoSetConfigs<($($M,)+)> for ($($C,)+) {
            fn into_set_configs(self) -> SetConfigs {
                let mut rules = Vec::new();
                $(
                    rules.extend(self.$idx.into_set_configs().rules);
                )+
                SetConfigs { rules }
            }
        }
    };
}

impl_set_config_tuples!((0, C0, M0), (1, C1, M1));
impl_set_config_tuples!((0, C0, M0), (1, C1, M1), (2, C2, M2));
impl_set_config_tuples!((0, C0, M0), (1, C1, M1), (2, C2, M2), (3, C3, M3));
impl_set_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4)
);
impl_set_config_tuples!(
    (0, C0, M0),
    (1, C1, M1),
    (2, C2, M2),
    (3, C3, M3),
    (4, C4, M4),
    (5, C5, M5)
);

// --- Schedule con ordinamento topologico stabile (Kahn in ordine di inserimento) ---

#[derive(Default)]
pub struct Schedule {
    nodes: Vec<SystemNodeConfig>,
    set_rules: Vec<SetOrderRule>,
    order: Vec<usize>,
    dirty: bool,
    initialized_up_to: usize,
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_systems<M>(&mut self, configs: impl IntoScheduleConfigs<M>) -> &mut Self {
        let cfg = configs.into_configs();
        if !cfg.nodes.is_empty() {
            self.nodes.extend(cfg.nodes);
            self.dirty = true;
        }
        self
    }

    pub fn configure_sets<M>(&mut self, sets: impl IntoSetConfigs<M>) -> &mut Self {
        let cfg = sets.into_set_configs();
        if !cfg.rules.is_empty() {
            self.set_rules.extend(cfg.rules);
            self.dirty = true;
        }
        self
    }

    fn rebuild_order(&mut self) {
        let n = self.nodes.len();
        if n == 0 {
            self.order.clear();
            self.dirty = false;
            return;
        }

        // Espande l'appartenenza ai set gerarchici (`parent_sets`).
        let mut parent_map: HashMap<SystemSetKey, Vec<SystemSetKey>> = HashMap::new();
        for rule in &self.set_rules {
            if !rule.parent_sets.is_empty() {
                parent_map
                    .entry(rule.set)
                    .or_default()
                    .extend(&rule.parent_sets);
            }
        }

        let mut set_members: HashMap<SystemSetKey, Vec<usize>> = HashMap::new();
        for (idx, node) in self.nodes.iter().enumerate() {
            let mut stack = node.sets.clone();
            let mut visited = HashSet::new();
            while let Some(s) = stack.pop() {
                if visited.insert(s) {
                    set_members.entry(s).or_default().push(idx);
                    if let Some(parents) = parent_map.get(&s) {
                        stack.extend(parents.iter().copied());
                    }
                }
            }
        }

        let mut adj: Vec<Vec<usize>> = vec![Vec::new(); n];
        let mut indeg: Vec<usize> = vec![0; n];
        let mut edges: HashSet<(usize, usize)> = HashSet::new();

        let mut add_edge = |u: usize, v: usize| {
            if u != v && edges.insert((u, v)) {
                adj[u].push(v);
                indeg[v] += 1;
            }
        };

        for (idx, node) in self.nodes.iter().enumerate() {
            for b in &node.before {
                if let Some(targets) = set_members.get(b) {
                    for &t in targets {
                        add_edge(idx, t);
                    }
                }
            }
            for a in &node.after {
                if let Some(sources) = set_members.get(a) {
                    for &s in sources {
                        add_edge(s, idx);
                    }
                }
            }
        }

        for rule in &self.set_rules {
            let Some(members) = set_members.get(&rule.set) else {
                continue;
            };
            for b in &rule.before {
                if let Some(targets) = set_members.get(b) {
                    for &u in members {
                        for &v in targets {
                            add_edge(u, v);
                        }
                    }
                }
            }
            for a in &rule.after {
                if let Some(sources) = set_members.get(a) {
                    for &s in sources {
                        for &v in members {
                            add_edge(s, v);
                        }
                    }
                }
            }
        }

        // Kahn stabile (min-heap sull'indice di inserimento per preservare l'ordine naturale).
        let mut ready: std::collections::BinaryHeap<std::cmp::Reverse<usize>> = (0..n)
            .filter(|&i| indeg[i] == 0)
            .map(std::cmp::Reverse)
            .collect();

        let mut order = Vec::with_capacity(n);
        while let Some(std::cmp::Reverse(u)) = ready.pop() {
            order.push(u);
            for &v in &adj[u] {
                indeg[v] -= 1;
                if indeg[v] == 0 {
                    ready.push(std::cmp::Reverse(v));
                }
            }
        }

        if order.len() < n {
            // In caso di ciclo accidentale, esegue i rimanenti in ordine di registrazione.
            for i in 0..n {
                if !order.contains(&i) {
                    order.push(i);
                }
            }
        }

        self.order = order;
        self.dirty = false;
    }

    pub fn run(&mut self, world: &mut World) {
        if self.dirty {
            self.rebuild_order();
        }
        while self.initialized_up_to < self.nodes.len() {
            let node = &mut self.nodes[self.initialized_up_to];
            node.system.initialize(world);
            for cond in &mut node.conditions {
                cond.initialize(world);
            }
            self.initialized_up_to += 1;
        }
        for i in 0..self.order.len() {
            let idx = self.order[i];
            let node = &mut self.nodes[idx];
            let mut should_run = true;
            for cond in &mut node.conditions {
                if !cond.check(world) {
                    should_run = false;
                    break;
                }
            }
            if should_run {
                node.system.run(world);
            }
        }
    }
}

// --- Plugin, SubApp e App ---

pub trait Plugin: Send + Sync + 'static {
    fn build(&self, app: &mut App);
    fn finish(&self, _app: &mut App) {}
    fn cleanup(&self, _app: &mut App) {}
}

impl<F: Fn(&mut App) + Send + Sync + 'static> Plugin for F {
    fn build(&self, app: &mut App) {
        (self)(app);
    }
}

pub trait Plugins<Marker> {
    fn add_to_app(self, app: &mut App);
}

pub struct SinglePluginMarker;
pub struct FnPluginMarker;

impl<P: Plugin> Plugins<SinglePluginMarker> for P {
    fn add_to_app(self, app: &mut App) {
        self.build(app);
        app.plugins.push(Box::new(self));
    }
}

macro_rules! impl_plugins_tuples {
    ($(($idx:tt, $P:ident, $M:ident)),+) => {
        impl<$($P: Plugins<$M>, $M),+> Plugins<($($M,)+)> for ($($P,)+) {
            fn add_to_app(self, app: &mut App) {
                $(self.$idx.add_to_app(app);)+
            }
        }
    };
}

impl_plugins_tuples!((0, P0, M0));
impl_plugins_tuples!((0, P0, M0), (1, P1, M1));
impl_plugins_tuples!((0, P0, M0), (1, P1, M1), (2, P2, M2));
impl_plugins_tuples!((0, P0, M0), (1, P1, M1), (2, P2, M2), (3, P3, M3));
impl_plugins_tuples!(
    (0, P0, M0),
    (1, P1, M1),
    (2, P2, M2),
    (3, P3, M3),
    (4, P4, M4)
);
impl_plugins_tuples!(
    (0, P0, M0),
    (1, P1, M1),
    (2, P2, M2),
    (3, P3, M3),
    (4, P4, M4),
    (5, P5, M5)
);
impl_plugins_tuples!(
    (0, P0, M0),
    (1, P1, M1),
    (2, P2, M2),
    (3, P3, M3),
    (4, P4, M4),
    (5, P5, M5),
    (6, P6, M6)
);
impl_plugins_tuples!(
    (0, P0, M0),
    (1, P1, M1),
    (2, P2, M2),
    (3, P3, M3),
    (4, P4, M4),
    (5, P5, M5),
    (6, P6, M6),
    (7, P7, M7)
);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AppLabelKey(pub TypeId);

pub trait AppLabel: 'static + Send + Sync + Clone + Eq + Hash + std::fmt::Debug {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct RenderApp;
impl AppLabel for RenderApp {}

pub struct SubApp {
    world: World,
    schedules: HashMap<ScheduleKey, Schedule>,
}

impl Default for SubApp {
    fn default() -> Self {
        Self::new()
    }
}

impl SubApp {
    pub fn new() -> Self {
        Self {
            world: World::new(),
            schedules: HashMap::new(),
        }
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn init_resource<R: Resource + crate::ecs::FromWorld>(&mut self) -> &mut Self {
        self.world.init_resource::<R>();
        self
    }

    pub fn insert_resource<R: Resource>(&mut self, res: R) -> &mut Self {
        self.world.insert_resource(res);
        self
    }

    pub fn add_systems<L: ScheduleLabel, M>(
        &mut self,
        label: L,
        systems: impl IntoScheduleConfigs<M>,
    ) -> &mut Self {
        self.schedules
            .entry(label.schedule_key())
            .or_default()
            .add_systems(systems);
        self
    }

    pub fn configure_sets<L: ScheduleLabel, M>(
        &mut self,
        label: L,
        sets: impl IntoSetConfigs<M>,
    ) -> &mut Self {
        self.schedules
            .entry(label.schedule_key())
            .or_default()
            .configure_sets(sets);
        self
    }

    pub fn run_schedule<L: ScheduleLabel>(&mut self, label: L) {
        self.run_schedule_key(label.schedule_key());
    }

    pub fn run_schedule_key(&mut self, key: ScheduleKey) {
        if let Some(mut sched) = self.schedules.remove(&key) {
            sched.run(&mut self.world);
            if let Some(newer) = self.schedules.remove(&key) {
                for n in newer.nodes {
                    sched.nodes.push(n);
                    sched.dirty = true;
                }
                for r in newer.set_rules {
                    sched.set_rules.push(r);
                    sched.dirty = true;
                }
            }
            self.schedules.insert(key, sched);
        }
    }
}

type StateTransitionFn = Box<dyn FnMut(&mut App) + Send + Sync>;
type AppRunnerFn = Box<dyn FnOnce(App) -> crate::window::AppExit + Send>;

pub struct App {
    main: SubApp,
    sub_apps: HashMap<TypeId, SubApp>,
    plugins: Vec<Box<dyn Plugin>>,
    state_transitions: Vec<(TypeId, StateTransitionFn)>,
    startup_done: bool,
    finished: bool,
    runner: Option<AppRunnerFn>,
}

impl Default for App {
    fn default() -> Self {
        Self::new()
    }
}

impl App {
    pub fn new() -> Self {
        let mut app = Self {
            main: SubApp::new(),
            sub_apps: HashMap::new(),
            plugins: Vec::new(),
            state_transitions: Vec::new(),
            startup_done: false,
            finished: false,
            runner: None,
        };
        app.init_message::<crate::window::AppExit>();
        crate::time::init_time_resources(app.world_mut());
        app
    }

    #[inline]
    pub fn world(&self) -> &World {
        self.main.world()
    }

    #[inline]
    pub fn world_mut(&mut self) -> &mut World {
        self.main.world_mut()
    }

    pub fn add_plugins<M>(&mut self, plugins: impl Plugins<M>) -> &mut Self {
        plugins.add_to_app(self);
        self
    }

    pub fn init_resource<R: Resource + crate::ecs::FromWorld>(&mut self) -> &mut Self {
        self.main.init_resource::<R>();
        self
    }

    pub fn insert_resource<R: Resource>(&mut self, value: R) -> &mut Self {
        self.main.insert_resource(value);
        self
    }

    pub fn init_message<M: crate::ecs::Message>(&mut self) -> &mut Self {
        self.world_mut().init_message::<M>();
        self
    }

    pub fn add_message<M: crate::ecs::Message>(&mut self) -> &mut Self {
        self.init_message::<M>()
    }

    pub fn init_asset<A: crate::asset::Asset>(&mut self) -> &mut Self {
        self.init_resource::<crate::asset::Assets<A>>();
        self.init_message::<crate::asset::AssetEvent<A>>();
        self
    }

    pub fn insert_state<S: States>(&mut self, initial: S) -> &mut Self {
        let tid = TypeId::of::<S>();
        let enter_initial = initial.clone();
        self.world_mut().insert_resource(State(initial));
        self.world_mut().insert_resource(NextState::<S>::Unchanged);
        if !self.state_transitions.iter().any(|(id, _)| *id == tid) {
            let mut first_enter = Some(enter_initial);
            self.state_transitions.push((
                tid,
                Box::new(move |app: &mut App| {
                    if let Some(init_s) = first_enter.take() {
                        let cur = app
                            .world()
                            .get_resource::<State<S>>()
                            .map(|s| s.0.clone())
                            .unwrap_or(init_s);
                        app.main.run_schedule(OnEnter(cur));
                    }
                    let pending = match app.world_mut().get_resource_mut::<NextState<S>>() {
                        Some(mut ns) => match std::mem::replace(&mut *ns, NextState::Unchanged) {
                            NextState::Pending(s) => Some(s),
                            NextState::Unchanged => None,
                        },
                        None => None,
                    };
                    if let Some(next_val) = pending {
                        let old_val = app.world().resource::<State<S>>().0.clone();
                        if old_val != next_val {
                            app.main.run_schedule(OnExit(old_val));
                            if let Some(mut st) = app.world_mut().get_resource_mut::<State<S>>() {
                                st.0 = next_val.clone();
                            }
                            app.main.run_schedule(OnEnter(next_val));
                        }
                    }
                }),
            ));
        }
        self
    }

    pub fn init_state<S: States + Default>(&mut self) -> &mut Self {
        self.insert_state(S::default())
    }

    pub fn add_systems<L: ScheduleLabel, M>(
        &mut self,
        label: L,
        systems: impl IntoScheduleConfigs<M>,
    ) -> &mut Self {
        self.main.add_systems(label, systems);
        self
    }

    pub fn configure_sets<L: ScheduleLabel, M>(
        &mut self,
        label: L,
        sets: impl IntoSetConfigs<M>,
    ) -> &mut Self {
        self.main.configure_sets(label, sets);
        self
    }

    pub fn add_observer<E: 'static, M>(&mut self, observer: impl IntoObserver<E, M>) -> &mut Self {
        self.world_mut().add_observer(observer);
        self
    }

    pub fn insert_sub_app<L: AppLabel>(&mut self, _label: L, sub_app: SubApp) -> &mut Self {
        self.sub_apps.insert(TypeId::of::<L>(), sub_app);
        self
    }

    pub fn get_sub_app_mut<L: AppLabel>(&mut self, _label: L) -> Option<&mut SubApp> {
        self.sub_apps.get_mut(&TypeId::of::<L>())
    }

    pub fn sub_app_mut<L: AppLabel>(&mut self, _label: L) -> &mut SubApp {
        self.sub_apps.entry(TypeId::of::<L>()).or_default()
    }

    pub fn set_runner(
        &mut self,
        runner: impl FnOnce(App) -> crate::window::AppExit + Send + 'static,
    ) -> &mut Self {
        self.runner = Some(Box::new(runner));
        self
    }

    pub fn finish(&mut self) {
        if self.finished {
            return;
        }
        self.finished = true;
        let plugins = std::mem::take(&mut self.plugins);
        for p in &plugins {
            p.finish(self);
        }
        self.plugins = plugins;
    }

    pub fn cleanup(&mut self) {
        let plugins = std::mem::take(&mut self.plugins);
        for p in &plugins {
            p.cleanup(self);
        }
        self.plugins = plugins;
    }

    pub fn run_schedule<L: ScheduleLabel>(&mut self, label: L) {
        self.main.run_schedule(label);
    }

    fn run_state_transitions(&mut self) {
        let mut transitions = std::mem::take(&mut self.state_transitions);
        for (_, tr) in &mut transitions {
            tr(self);
        }
        if self.state_transitions.is_empty() {
            self.state_transitions = transitions;
        } else {
            let extra = std::mem::take(&mut self.state_transitions);
            transitions.extend(extra);
            self.state_transitions = transitions;
        }
    }

    /// Esegue un singolo fotogramma completo del ciclo principale di OneEngine.
    pub fn update(&mut self) {
        if !self.finished {
            self.finish();
        }
        self.world_mut().update_messages();
        crate::time::advance_frame_time(self.world_mut());

        if !self.startup_done {
            self.startup_done = true;
            self.main.run_schedule(PreStartup);
            self.main.run_schedule(Startup);
            self.world_mut().propagate_transforms();
            self.run_state_transitions();
        }

        self.main.run_schedule(First);
        self.main.run_schedule(PreUpdate);
        self.run_state_transitions();

        // Ciclo a passo fisso (FixedUpdate, 64 Hz di default) + interpolazione.
        let steps = crate::time::accumulate_fixed_steps(self.world_mut());
        for _ in 0..steps {
            crate::time::begin_fixed_step(self.world_mut());
            crate::physics::snapshot_previous_transforms(self.world_mut());
            self.main.run_schedule(FixedUpdate);
            self.world_mut().propagate_transforms();
        }
        crate::time::end_fixed_loop(self.world_mut());
        crate::physics::interpolate_visual_transforms(self.world_mut());

        self.main.run_schedule(RunFixedMainLoop);
        self.main.run_schedule(Update);
        self.run_state_transitions();
        self.main.run_schedule(crate::ui::EguiPrimaryContextPass);

        self.world_mut().propagate_transforms();
        self.main.run_schedule(PostUpdate);
        self.world_mut().propagate_transforms();
        self.main.run_schedule(Last);

        crate::input::clear_just_inputs(self.world_mut());
    }

    pub fn should_exit(&self) -> Option<crate::window::AppExit> {
        let msgs = self
            .world()
            .get_resource::<crate::ecs::world::Messages<crate::window::AppExit>>()?;
        let mut cursor = 0;
        let mut last = None;
        for ev in msgs.iter_from(&mut cursor) {
            last = Some(*ev);
        }
        last
    }

    pub fn run(&mut self) -> crate::window::AppExit {
        let mut owned = std::mem::take(self);
        if let Some(runner) = owned.runner.take() {
            runner(owned)
        } else {
            // Senza runner esplicito (es. test unitario): un singolo update ed esce.
            owned.update();
            owned
                .should_exit()
                .unwrap_or(crate::window::AppExit::Success)
        }
    }
}

/// Set di sistema per la propagazione delle trasformazioni in `PostUpdate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TransformSystems {
    Propagate,
}
impl SystemSet for TransformSystems {}
