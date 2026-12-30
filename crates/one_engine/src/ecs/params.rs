//! Parametri di sistema dell'ECS: `Commands`, `Res`, `ResMut`, `Local`, `MessageReader`,
//! `MessageWriter`, `State`, `NextState` e `SystemState`.

use crate::ecs::schedule::IntoObserver;
use crate::ecs::storage::{Bundle, Entity, Mut};
use crate::ecs::world::{Messages, UnsafeWorldCell, World};
use crate::ecs::{Message, Resource, States, SystemChangeTick, SystemParam};
use crate::transform::ChildOf;
use std::any::TypeId;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};

// --- Res e ResMut ---

pub struct Res<'w, R: Resource> {
    value: &'w R,
    added_tick: u32,
    changed_tick: u32,
    last_run: u32,
}

impl<'w, R: Resource> Res<'w, R> {
    #[inline]
    pub fn is_added(&self) -> bool {
        self.added_tick > self.last_run
    }

    #[inline]
    pub fn is_changed(&self) -> bool {
        self.changed_tick > self.last_run
    }
}

impl<'w, R: Resource> Deref for Res<'w, R> {
    type Target = R;
    #[inline]
    fn deref(&self) -> &Self::Target {
        self.value
    }
}

impl<'w, R: Resource + std::fmt::Debug> std::fmt::Debug for Res<'w, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value.fmt(f)
    }
}

impl<'w, R: Resource> SystemParam for Res<'w, R> {
    type State = ();
    type Item<'world, 'state> = Res<'world, R>;

    fn init_state(_world: &mut World) {}

    #[inline]
    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data::<R>() }.unwrap_or_else(|| {
            panic!(
                "Risorsa richiesta da Res<{}> non trovata nel World",
                std::any::type_name::<R>()
            )
        });
        let value = data.value.downcast_ref::<R>().unwrap();
        Res {
            value,
            added_tick: data.added_tick,
            changed_tick: data.changed_tick,
            last_run: change_tick.last_run,
        }
    }
}

impl<'w, R: Resource> SystemParam for Option<Res<'w, R>> {
    type State = ();
    type Item<'world, 'state> = Option<Res<'world, R>>;

    fn init_state(_world: &mut World) {}

    #[inline]
    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data::<R>() }?;
        let value = data.value.downcast_ref::<R>()?;
        Some(Res {
            value,
            added_tick: data.added_tick,
            changed_tick: data.changed_tick,
            last_run: change_tick.last_run,
        })
    }
}

pub struct ResMut<'w, R: Resource> {
    inner: Mut<'w, R>,
}

impl<'w, R: Resource> ResMut<'w, R> {
    #[inline]
    pub fn is_added(&self) -> bool {
        self.inner.is_added()
    }

    #[inline]
    pub fn is_changed(&self) -> bool {
        self.inner.is_changed()
    }

    #[inline]
    pub fn set_changed(&mut self) {
        self.inner.set_changed();
    }

    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn as_ref(&self) -> &R {
        self.inner.as_ref()
    }

    #[inline]
    pub fn set_if_neq(&mut self, value: R) -> bool
    where
        R: PartialEq,
    {
        self.inner.set_if_neq(value)
    }

    #[inline]
    pub fn bypass_change_detection(&mut self) -> &mut R {
        self.inner.bypass_change_detection()
    }
}

impl<'w, R: Resource> AsRef<R> for ResMut<'w, R> {
    #[inline]
    fn as_ref(&self) -> &R {
        self.inner.as_ref()
    }
}

impl<'w, R: Resource> Deref for ResMut<'w, R> {
    type Target = R;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.inner
    }
}

impl<'w, R: Resource> DerefMut for ResMut<'w, R> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.inner
    }
}

impl<'w, R: Resource + std::fmt::Debug> std::fmt::Debug for ResMut<'w, R> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        (*self.inner).fmt(f)
    }
}

impl<'w, R: Resource> SystemParam for ResMut<'w, R> {
    type State = ();
    type Item<'world, 'state> = ResMut<'world, R>;

    fn init_state(_world: &mut World) {}

    #[inline]
    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data_mut::<R>() }.unwrap_or_else(|| {
            panic!(
                "Risorsa richiesta da ResMut<{}> non trovata nel World",
                std::any::type_name::<R>()
            )
        });
        let added_tick = data.added_tick;
        let changed_ptr: *mut u32 = &mut data.changed_tick;
        let writes_ptr: *const std::sync::atomic::AtomicU64 = &data.write_count;
        let val_ptr: *mut R = data.value.downcast_mut::<R>().unwrap();
        ResMut {
            inner: Mut {
                value: unsafe { &mut *val_ptr },
                added_tick,
                changed_tick: unsafe { &mut *changed_ptr },
                col_writes: unsafe { &*writes_ptr },
                last_run: change_tick.last_run,
                this_run: change_tick.this_run,
            },
        }
    }
}

impl<'w, R: Resource> SystemParam for Option<ResMut<'w, R>> {
    type State = ();
    type Item<'world, 'state> = Option<ResMut<'world, R>>;

    fn init_state(_world: &mut World) {}

    #[inline]
    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data_mut::<R>() }?;
        let added_tick = data.added_tick;
        let changed_ptr: *mut u32 = &mut data.changed_tick;
        let writes_ptr: *const std::sync::atomic::AtomicU64 = &data.write_count;
        let val_ptr: *mut R = data.value.downcast_mut::<R>()?;
        Some(ResMut {
            inner: Mut {
                value: unsafe { &mut *val_ptr },
                added_tick,
                changed_tick: unsafe { &mut *changed_ptr },
                col_writes: unsafe { &*writes_ptr },
                last_run: change_tick.last_run,
                this_run: change_tick.this_run,
            },
        })
    }
}

// --- Local<'s, T> ---

pub struct Local<'s, T: Default + Send + Sync + 'static> {
    value: &'s mut T,
}

impl<'s, T: Default + Send + Sync + 'static> Local<'s, T> {
    #[inline]
    pub(crate) fn from_mut(value: &'s mut T) -> Self {
        Self { value }
    }
}

impl<'s, T: Default + Send + Sync + 'static> Deref for Local<'s, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &Self::Target {
        self.value
    }
}

impl<'s, T: Default + Send + Sync + 'static> DerefMut for Local<'s, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.value
    }
}

impl<'s, T: Default + Send + Sync + 'static> SystemParam for Local<'s, T> {
    type State = T;
    type Item<'world, 'state> = Local<'state, T>;

    fn init_state(_world: &mut World) -> Self::State {
        T::default()
    }

    #[inline]
    unsafe fn get_param<'world, 'state>(
        state: &'state mut Self::State,
        _world: UnsafeWorldCell<'world>,
        _change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        Local { value: state }
    }
}

// --- Messaggi: MessageReader e MessageWriter ---

pub struct MessageReader<'w, 's, M: Message> {
    messages: &'w Messages<M>,
    cursor: &'s mut usize,
}

impl<'w, 's, M: Message> MessageReader<'w, 's, M> {
    pub fn read(&mut self) -> impl Iterator<Item = &'w M> + use<'w, M> {
        self.messages.iter_from(self.cursor)
    }

    pub fn is_empty(&self) -> bool {
        !self.messages.has_unread(*self.cursor)
    }

    pub fn clear(&mut self) {
        *self.cursor = self.messages.latest_cursor();
    }
}

impl<'w, 's, M: Message> SystemParam for MessageReader<'w, 's, M> {
    type State = usize;
    type Item<'world, 'state> = MessageReader<'world, 'state, M>;

    fn init_state(world: &mut World) -> Self::State {
        world.init_message::<M>();
        0
    }

    #[inline]
    unsafe fn get_param<'world, 'state>(
        state: &'state mut Self::State,
        world: UnsafeWorldCell<'world>,
        _change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data::<Messages<M>>() }
            .expect("Messages<M> initialized in init_state");
        let messages = data.value.downcast_ref::<Messages<M>>().unwrap();
        MessageReader {
            messages,
            cursor: state,
        }
    }
}

pub struct MessageWriter<'w, M: Message> {
    messages: Mut<'w, Messages<M>>,
}

impl<'w, M: Message> MessageWriter<'w, M> {
    pub fn write(&mut self, msg: M) {
        self.messages.send(msg);
    }

    pub fn send(&mut self, msg: M) {
        self.messages.send(msg);
    }

    pub fn write_batch(&mut self, msgs: impl IntoIterator<Item = M>) {
        self.messages.send_batch(msgs);
    }
}

impl<'w, M: Message> SystemParam for MessageWriter<'w, M> {
    type State = ();
    type Item<'world, 'state> = MessageWriter<'world, M>;

    fn init_state(world: &mut World) {
        world.init_message::<M>();
    }

    #[inline]
    unsafe fn get_param<'world, 'state>(
        _state: &'state mut (),
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data = unsafe { world.resource_data_mut::<Messages<M>>() }
            .expect("Messages<M> initialized in init_state");
        let added_tick = data.added_tick;
        let chg_ptr: *mut u32 = &mut data.changed_tick;
        let writes_ptr: *const std::sync::atomic::AtomicU64 = &data.write_count;
        let val_ptr: *mut Messages<M> = data.value.downcast_mut::<Messages<M>>().unwrap();
        MessageWriter {
            messages: Mut {
                value: unsafe { &mut *val_ptr },
                added_tick,
                changed_tick: unsafe { &mut *chg_ptr },
                col_writes: unsafe { &*writes_ptr },
                last_run: change_tick.last_run,
                this_run: change_tick.this_run,
            },
        }
    }
}

// --- Macchina a stati: State<S> e NextState<S> ---

#[derive(Clone, Debug)]
pub struct State<S: States>(pub S);

impl<S: States> Resource for State<S> {}

impl<S: States> State<S> {
    pub fn new(state: S) -> Self {
        Self(state)
    }

    #[inline]
    pub fn get(&self) -> &S {
        &self.0
    }
}

impl<S: States> Deref for State<S> {
    type Target = S;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<S: States + Default> Default for State<S> {
    fn default() -> Self {
        Self(S::default())
    }
}

#[derive(Clone, Debug, Default)]
pub enum NextState<S: States> {
    #[default]
    Unchanged,
    Pending(S),
}

impl<S: States> Resource for NextState<S> {}

impl<S: States> NextState<S> {
    pub fn set(&mut self, state: S) {
        *self = Self::Pending(state);
    }

    pub fn reset(&mut self) {
        *self = Self::Unchanged;
    }
}

// --- Commands, EntityCommands e ChildSpawnerCommands ---

type DeferredOp = Box<dyn FnOnce(&mut World) + Send + Sync>;

#[derive(Default)]
pub struct CommandQueue {
    ops: Vec<DeferredOp>,
}

impl CommandQueue {
    pub fn push(&mut self, op: impl FnOnce(&mut World) + Send + Sync + 'static) {
        self.ops.push(Box::new(op));
    }

    pub fn apply(&mut self, world: &mut World) {
        world.flush_reserved();
        if self.ops.is_empty() {
            return;
        }
        for op in self.ops.drain(..) {
            world.flush_reserved();
            op(world);
        }
        world.flush_reserved();
    }
}

pub struct Commands<'w, 's> {
    world: UnsafeWorldCell<'w>,
    queue: &'s mut CommandQueue,
}

impl<'w, 's> SystemParam for Commands<'w, 's> {
    type State = CommandQueue;
    type Item<'world, 'state> = Commands<'world, 'state>;

    fn init_state(_world: &mut World) -> Self::State {
        CommandQueue::default()
    }

    #[inline]
    unsafe fn get_param<'world, 'state>(
        state: &'state mut Self::State,
        world: UnsafeWorldCell<'world>,
        _change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        Commands {
            world,
            queue: state,
        }
    }

    fn apply(state: &mut Self::State, world: &mut World) {
        state.apply(world);
    }
}

impl<'w, 's> Commands<'w, 's> {
    pub fn spawn_empty(&mut self) -> EntityCommands<'_> {
        let entity = self.world.reserve_entity();
        EntityCommands {
            world: self.world,
            entity,
            queue: self.queue,
        }
    }

    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> EntityCommands<'_> {
        let entity = self.world.reserve_entity();
        self.queue.push(move |world| {
            if world.is_alive(entity) {
                bundle.insert_into(world, entity);
            }
        });
        EntityCommands {
            world: self.world,
            entity,
            queue: self.queue,
        }
    }

    pub fn entity(&mut self, entity: Entity) -> EntityCommands<'_> {
        EntityCommands {
            world: self.world,
            entity,
            queue: self.queue,
        }
    }

    #[allow(clippy::result_unit_err)]
    pub fn get_entity(&mut self, entity: Entity) -> Result<EntityCommands<'_>, ()> {
        if self.world.is_reserved_or_alive(entity) {
            Ok(EntityCommands {
                world: self.world,
                entity,
                queue: self.queue,
            })
        } else {
            Err(())
        }
    }

    pub fn insert_resource<R: Resource>(&mut self, resource: R) {
        self.queue.push(move |world| {
            world.insert_resource(resource);
        });
    }

    pub fn remove_resource<R: Resource>(&mut self) {
        self.queue.push(|world| {
            let _ = world.remove_resource::<R>();
        });
    }

    pub fn queue(&mut self, f: impl FnOnce(&mut World) + Send + Sync + 'static) {
        self.queue.push(f);
    }

    pub fn trigger<E: Send + Sync + 'static>(&mut self, event: E) {
        self.queue.push(move |world| {
            world.trigger(event);
        });
    }

    pub fn trigger_targets<E: Send + Sync + 'static>(&mut self, event: E, target: Entity) {
        self.queue.push(move |world| {
            world.trigger_targets(event, target);
        });
    }

    pub fn reborrow(&mut self) -> Commands<'w, '_> {
        Commands {
            world: self.world,
            queue: self.queue,
        }
    }
}

pub struct EntityCommands<'a> {
    world: UnsafeWorldCell<'a>,
    entity: Entity,
    queue: &'a mut CommandQueue,
}

impl<'a> EntityCommands<'a> {
    #[inline]
    pub fn id(&self) -> Entity {
        self.entity
    }

    pub fn insert<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        let entity = self.entity;
        self.queue.push(move |world| {
            if world.is_alive(entity) {
                bundle.insert_into(world, entity);
            }
        });
        self
    }

    pub fn try_insert<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        self.insert(bundle)
    }

    pub fn insert_if_new<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        let entity = self.entity;
        self.queue.push(move |world| {
            if world.is_alive(entity) {
                bundle.insert_if_new_into(world, entity);
            }
        });
        self
    }

    pub fn remove<B: Bundle>(&mut self) -> &mut Self {
        let entity = self.entity;
        self.queue.push(move |world| {
            if world.is_alive(entity) {
                B::remove_from(world, entity);
            }
        });
        self
    }

    pub fn try_remove<B: Bundle>(&mut self) -> &mut Self {
        self.remove::<B>()
    }

    pub fn add_child(&mut self, child: Entity) -> &mut Self {
        let parent = self.entity;
        self.queue.push(move |world| {
            if world.is_alive(parent) && world.is_alive(child) {
                world.insert_component(child, ChildOf(parent));
            }
        });
        self
    }

    pub fn add_children(&mut self, children: &[Entity]) -> &mut Self {
        for &child in children {
            self.add_child(child);
        }
        self
    }

    pub fn with_children(&mut self, f: impl FnOnce(&mut ChildSpawnerCommands<'_>)) -> &mut Self {
        let mut spawner = ChildSpawnerCommands {
            world: self.world,
            parent: self.entity,
            queue: self.queue,
        };
        f(&mut spawner);
        self
    }

    pub fn observe<E: 'static, M>(&mut self, observer: impl IntoObserver<E, M>) -> &mut Self {
        let entity = self.entity;
        let boxed = observer.into_observer();
        let tid = TypeId::of::<E>();
        self.queue.push(move |world| {
            world.add_boxed_entity_observer(tid, entity, boxed);
        });
        self
    }

    pub fn despawn(&mut self) {
        let entity = self.entity;
        self.queue.push(move |world| {
            world.despawn(entity);
        });
    }
}

pub struct ChildSpawnerCommands<'a> {
    world: UnsafeWorldCell<'a>,
    parent: Entity,
    queue: &'a mut CommandQueue,
}

impl<'a> ChildSpawnerCommands<'a> {
    #[inline]
    pub fn target_entity(&self) -> Entity {
        self.parent
    }

    #[inline]
    pub fn commands(&mut self) -> Commands<'a, '_> {
        Commands {
            world: self.world,
            queue: self.queue,
        }
    }

    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> EntityCommands<'_> {
        let parent = self.parent;
        let child = self.world.reserve_entity();
        self.queue.push(move |world| {
            if world.is_alive(parent) && world.is_alive(child) {
                world.insert_component(child, ChildOf(parent));
                bundle.insert_into(world, child);
            } else {
                world.despawn(child);
            }
        });
        EntityCommands {
            world: self.world,
            entity: child,
            queue: self.queue,
        }
    }

    pub fn spawn_empty(&mut self) -> EntityCommands<'_> {
        let parent = self.parent;
        let child = self.world.reserve_entity();
        self.queue.push(move |world| {
            if world.is_alive(parent) && world.is_alive(child) {
                world.insert_component(child, ChildOf(parent));
            } else {
                world.despawn(child);
            }
        });
        EntityCommands {
            world: self.world,
            entity: child,
            queue: self.queue,
        }
    }
}

// --- SystemState<P> (per esecuzione manuale fuori dai sistemi, es. shell/autopilot) ---

pub struct SystemState<P: SystemParam + 'static> {
    state: P::State,
    last_run: u32,
    _marker: PhantomData<fn() -> P>,
}

impl<P: SystemParam + 'static> SystemState<P> {
    pub fn new(world: &mut World) -> Self {
        let state = P::init_state(world);
        Self {
            state,
            last_run: 0,
            _marker: PhantomData,
        }
    }

    pub fn get<'w, 's>(&'s mut self, world: &'w World) -> P::Item<'w, 's> {
        let this_run = world.change_tick();
        let ticks = SystemChangeTick {
            last_run: self.last_run,
            this_run,
        };
        self.last_run = this_run;
        unsafe { P::get_param(&mut self.state, world.as_unsafe_world_cell(), ticks) }
    }

    pub fn get_mut<'w, 's>(&'s mut self, world: &'w mut World) -> P::Item<'w, 's> {
        let this_run = world.increment_change_tick();
        let ticks = SystemChangeTick {
            last_run: self.last_run,
            this_run,
        };
        self.last_run = this_run;
        unsafe { P::get_param(&mut self.state, world.as_unsafe_world_cell(), ticks) }
    }

    pub fn apply(&mut self, world: &mut World) {
        P::apply(&mut self.state, world);
    }
}

// --- Tuple di SystemParam fino a 16 elementi ---

impl SystemParam for () {
    type State = ();
    type Item<'w, 's> = ();
    fn init_state(_world: &mut World) {}
    unsafe fn get_param<'w, 's>(
        _state: &'s mut (),
        _world: UnsafeWorldCell<'w>,
        _change_tick: SystemChangeTick,
    ) {
    }
}

macro_rules! impl_system_param_tuples {
    ($(($idx:tt, $P:ident)),+) => {
        impl<$($P: SystemParam),+> SystemParam for ($($P,)+) {
            type State = ($($P::State,)+);
            type Item<'w, 's> = ($($P::Item<'w, 's>,)+);

            fn init_state(world: &mut World) -> Self::State {
                ($($P::init_state(world),)+)
            }

            #[inline]
            unsafe fn get_param<'w, 's>(
                state: &'s mut Self::State,
                world: UnsafeWorldCell<'w>,
                change_tick: SystemChangeTick,
            ) -> Self::Item<'w, 's> {
                ($(unsafe { $P::get_param(&mut state.$idx, world, change_tick) },)+)
            }

            fn apply(state: &mut Self::State, world: &mut World) {
                $($P::apply(&mut state.$idx, world);)+
            }
        }
    };
}

impl_system_param_tuples!((0, P0));
impl_system_param_tuples!((0, P0), (1, P1));
impl_system_param_tuples!((0, P0), (1, P1), (2, P2));
impl_system_param_tuples!((0, P0), (1, P1), (2, P2), (3, P3));
impl_system_param_tuples!((0, P0), (1, P1), (2, P2), (3, P3), (4, P4));
impl_system_param_tuples!((0, P0), (1, P1), (2, P2), (3, P3), (4, P4), (5, P5));
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9),
    (10, P10)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9),
    (10, P10),
    (11, P11)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9),
    (10, P10),
    (11, P11),
    (12, P12)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9),
    (10, P10),
    (11, P11),
    (12, P12),
    (13, P13)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9),
    (10, P10),
    (11, P11),
    (12, P12),
    (13, P13),
    (14, P14)
);
impl_system_param_tuples!(
    (0, P0),
    (1, P1),
    (2, P2),
    (3, P3),
    (4, P4),
    (5, P5),
    (6, P6),
    (7, P7),
    (8, P8),
    (9, P9),
    (10, P10),
    (11, P11),
    (12, P12),
    (13, P13),
    (14, P14),
    (15, P15)
);
