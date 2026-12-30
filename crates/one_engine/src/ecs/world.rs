//! `World` dell'ECS: ciclo di vita delle entità, risorse, gerarchie `ChildOf`/`Children`,
//! coda messaggi e observer (`On<E>`).

use crate::ecs::query::{QueryData, QueryFilter, QueryState};
use crate::ecs::schedule::{ErasedObserver, IntoObserver};
use crate::ecs::storage::{Bundle, ComponentColumn, Entity, ErasedColumn, Mut, Ref, ResourceData};
use crate::ecs::{Component, Message, Resource};
use crate::transform::{
    ChildOf, Children, GlobalTransform, InheritedVisibility, Transform, ViewVisibility, Visibility,
};
use hashbrown::HashMap;
use std::any::{Any, TypeId};
use std::cell::UnsafeCell;
use std::sync::atomic::{AtomicIsize, AtomicU64, Ordering};

struct SyncColumnCell(UnsafeCell<Box<dyn ErasedColumn>>);
unsafe impl Send for SyncColumnCell {}
unsafe impl Sync for SyncColumnCell {}

struct SyncResourceCell(UnsafeCell<ResourceData>);
unsafe impl Send for SyncResourceCell {}
unsafe impl Sync for SyncResourceCell {}

#[derive(Clone, Copy, Debug)]
pub struct EntitiesInfo {
    spawned: u32,
}

impl EntitiesInfo {
    #[inline]
    pub fn count_spawned(&self) -> u32 {
        self.spawned
    }
}

/// Vista non controllata su `World` usata dall'esecutore dei sistemi per prendere in prestito
/// colonne di componenti e risorse disgiunte senza clonare o copiare dati.
#[derive(Clone, Copy)]
pub struct UnsafeWorldCell<'w>(&'w World);

impl<'w> UnsafeWorldCell<'w> {
    #[inline]
    pub fn new(world: &'w World) -> Self {
        Self(world)
    }

    /// # Safety
    /// Il chiamante non deve violare le regole di aliasing con prestiti mutabili attivi.
    #[inline]
    pub unsafe fn world(self) -> &'w World {
        self.0
    }

    /// # Safety
    /// Nessun accesso mutabile concorrente alla colonna `T` deve essere attivo.
    #[inline]
    pub unsafe fn column<T: Component>(self) -> Option<&'w ComponentColumn<T>> {
        let cell = self.0.columns.get(&TypeId::of::<T>())?;
        let boxed = unsafe { &*cell.0.get() };
        boxed.as_any().downcast_ref::<ComponentColumn<T>>()
    }

    /// # Safety
    /// Il chiamante deve avere accesso esclusivo alla colonna `T` (o a entità disgiunte di `T`).
    #[inline]
    pub unsafe fn column_mut<T: Component>(self) -> Option<&'w mut ComponentColumn<T>> {
        let cell = self.0.columns.get(&TypeId::of::<T>())?;
        let boxed = unsafe { &mut *cell.0.get() };
        boxed.as_any_mut().downcast_mut::<ComponentColumn<T>>()
    }

    /// # Safety
    /// Nessun `ResMut<R>` attivo deve fare aliasing sulla risorsa `R`.
    #[inline]
    pub unsafe fn resource_data<R: Resource>(self) -> Option<&'w ResourceData> {
        let cell = self.0.resources.get(&TypeId::of::<R>())?;
        Some(unsafe { &*cell.0.get() })
    }

    /// # Safety
    /// Il chiamante deve possedere l'accesso mutabile esclusivo alla risorsa `R`.
    #[inline]
    pub unsafe fn resource_data_mut<R: Resource>(self) -> Option<&'w mut ResourceData> {
        let cell = self.0.resources.get(&TypeId::of::<R>())?;
        Some(unsafe { &mut *cell.0.get() })
    }

    #[inline]
    pub fn alive_entities(self) -> &'w [Entity] {
        &self.0.alive_entities
    }

    #[inline]
    pub fn is_alive(self, entity: Entity) -> bool {
        self.0.is_alive(entity)
    }

    #[inline]
    pub fn is_reserved_or_alive(self, entity: Entity) -> bool {
        self.0.is_reserved_or_alive(entity)
    }

    #[inline]
    pub fn reserve_entity(self) -> Entity {
        self.0.reserve_entity()
    }
}

/// Coda a doppio buffer per i messaggi tipizzati (`MessageReader<M>` / `MessageWriter<M>`).
pub struct Messages<M: Message> {
    /// `(id_sequenziale, messaggio)` negli ultimi due frame.
    older: Vec<(usize, M)>,
    newer: Vec<(usize, M)>,
    next_id: usize,
}

impl<M: Message> Resource for Messages<M> {}

impl<M: Message> Default for Messages<M> {
    fn default() -> Self {
        Self {
            older: Vec::new(),
            newer: Vec::new(),
            next_id: 0,
        }
    }
}

impl<M: Message> Messages<M> {
    pub fn send(&mut self, msg: M) {
        let id = self.next_id;
        self.next_id += 1;
        self.newer.push((id, msg));
    }

    pub fn send_batch(&mut self, msgs: impl IntoIterator<Item = M>) {
        for m in msgs {
            self.send(m);
        }
    }

    pub fn update(&mut self) {
        self.older.clear();
        std::mem::swap(&mut self.older, &mut self.newer);
    }

    pub fn clear(&mut self) {
        self.older.clear();
        self.newer.clear();
    }

    pub fn len(&self) -> usize {
        self.older.len() + self.newer.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter_from<'a>(&'a self, cursor: &mut usize) -> impl Iterator<Item = &'a M> + use<'a, M> {
        let start = *cursor;
        let all = self.older.iter().chain(self.newer.iter());
        if let Some((last_id, _)) = self.newer.last().or_else(|| self.older.last())
            && *last_id + 1 > *cursor
        {
            *cursor = *last_id + 1;
        }
        all.filter(move |(id, _)| *id >= start).map(|(_, m)| m)
    }

    pub fn has_unread(&self, cursor: usize) -> bool {
        self.newer
            .last()
            .or_else(|| self.older.last())
            .is_some_and(|(last_id, _)| *last_id >= cursor)
    }

    pub fn latest_cursor(&self) -> usize {
        self.next_id
    }
}

/// Evento osservato da `.observe(...)` o `app.add_observer(...)`.
pub struct On<'w, E: 'static> {
    pub entity: Entity,
    pub event: &'w E,
}

impl<'w, E: 'static> std::ops::Deref for On<'w, E> {
    type Target = E;
    fn deref(&self) -> &Self::Target {
        self.event
    }
}

/// Mondo centrale dell'ECS di OneEngine.
pub struct World {
    generations: Vec<u32>,
    alive_sparse: Vec<u32>,
    alive_entities: Vec<Entity>,
    free_list: Vec<u32>,
    free_cursor: AtomicIsize,
    columns: HashMap<TypeId, SyncColumnCell>,
    resources: HashMap<TypeId, SyncResourceCell>,
    message_updaters: Vec<fn(&mut World)>,
    registered_messages: HashMap<TypeId, ()>,
    entity_observers: HashMap<(TypeId, Entity), Vec<Box<dyn ErasedObserver>>>,
    global_observers: HashMap<TypeId, Vec<Box<dyn ErasedObserver>>>,
    change_tick: u32,
}

impl Default for World {
    fn default() -> Self {
        Self::new()
    }
}

impl World {
    pub fn new() -> Self {
        Self {
            generations: Vec::new(),
            alive_sparse: Vec::new(),
            alive_entities: Vec::new(),
            free_list: Vec::new(),
            free_cursor: AtomicIsize::new(0),
            columns: HashMap::new(),
            resources: HashMap::new(),
            message_updaters: Vec::new(),
            registered_messages: HashMap::new(),
            entity_observers: HashMap::new(),
            global_observers: HashMap::new(),
            change_tick: 1,
        }
    }

    #[inline]
    pub fn change_tick(&self) -> u32 {
        self.change_tick
    }

    #[inline]
    pub fn increment_change_tick(&mut self) -> u32 {
        self.change_tick = self.change_tick.saturating_add(1);
        self.change_tick
    }

    #[inline]
    pub fn as_unsafe_world_cell(&self) -> UnsafeWorldCell<'_> {
        UnsafeWorldCell::new(self)
    }

    pub fn entities_count(&self) -> usize {
        self.alive_entities.len()
    }

    pub fn entities(&self) -> EntitiesInfo {
        EntitiesInfo {
            spawned: self.alive_entities.len() as u32,
        }
    }

    pub fn alive_entities(&self) -> &[Entity] {
        &self.alive_entities
    }

    #[inline]
    pub fn is_alive(&self, entity: Entity) -> bool {
        let idx = entity.index() as usize;
        let Some(&ver) = self.generations.get(idx) else {
            return false;
        };
        if ver != entity.generation() {
            return false;
        }
        self.alive_sparse
            .get(idx)
            .is_some_and(|&slot| slot != u32::MAX)
    }

    /// Prenota atomicamente un'`Entity` reale (`index` + `generation`) senza mutare `World`,
    /// così `commands.spawn(...).id()` restituisce subito l'ID definitivo identico a quello vivo.
    #[inline]
    pub fn reserve_entity(&self) -> Entity {
        let n = self.free_cursor.fetch_sub(1, Ordering::Relaxed);
        if n > 0 {
            let idx = self.free_list[(n - 1) as usize];
            let generation = self.generations[idx as usize];
            Entity::from_raw_and_gen(idx, generation)
        } else {
            let idx = (self.generations.len() as u32) + ((-n) as u32);
            Entity::from_raw_and_gen(idx, 1)
        }
    }

    #[inline]
    pub fn is_reserved_or_alive(&self, entity: Entity) -> bool {
        if self.is_alive(entity) {
            return true;
        }
        let cur = self.free_cursor.load(Ordering::Relaxed);
        let free_len = self.free_list.len() as isize;
        if cur == free_len {
            return false;
        }
        let start_free = cur.max(0) as usize;
        for &idx in &self.free_list[start_free..] {
            if idx == entity.index() && self.generations[idx as usize] == entity.generation() {
                return true;
            }
        }
        if cur < 0 {
            let base = self.generations.len() as u32;
            let end = base + ((-cur) as u32);
            if entity.index() >= base && entity.index() < end && entity.generation() == 1 {
                return true;
            }
        }
        false
    }

    /// Materializza tutte le entità prenotate da `reserve_entity()` rendendole vive in `World`.
    pub fn flush_reserved(&mut self) {
        let cur = *self.free_cursor.get_mut();
        let free_len = self.free_list.len() as isize;
        if cur == free_len {
            return;
        }
        if cur >= 0 {
            let keep = cur as usize;
            for i in (keep..self.free_list.len()).rev() {
                let idx = self.free_list[i];
                let generation = self.generations[idx as usize];
                let entity = Entity::from_raw_and_gen(idx, generation);
                let dense = self.alive_entities.len() as u32;
                self.alive_sparse[idx as usize] = dense;
                self.alive_entities.push(entity);
            }
            self.free_list.truncate(keep);
        } else {
            for i in (0..self.free_list.len()).rev() {
                let idx = self.free_list[i];
                let generation = self.generations[idx as usize];
                let entity = Entity::from_raw_and_gen(idx, generation);
                let dense = self.alive_entities.len() as u32;
                self.alive_sparse[idx as usize] = dense;
                self.alive_entities.push(entity);
            }
            self.free_list.clear();
            let fresh_count = (-cur) as usize;
            let base = self.generations.len() as u32;
            self.generations.reserve(fresh_count);
            self.alive_sparse.reserve(fresh_count);
            self.alive_entities.reserve(fresh_count);
            for k in 0..fresh_count {
                let idx = base + k as u32;
                self.generations.push(1);
                let entity = Entity::from_raw_and_gen(idx, 1);
                let dense = self.alive_entities.len() as u32;
                self.alive_sparse.push(dense);
                self.alive_entities.push(entity);
            }
            *self.free_cursor.get_mut() = 0;
        }
    }

    pub fn allocate_entity(&mut self) -> Entity {
        self.flush_reserved();
        let index = if let Some(idx) = self.free_list.pop() {
            *self.free_cursor.get_mut() = self.free_list.len() as isize;
            idx
        } else {
            let idx = self.generations.len() as u32;
            self.generations.push(1);
            self.alive_sparse.push(u32::MAX);
            idx
        };
        let generation = self.generations[index as usize];
        let entity = Entity::from_raw_and_gen(index, generation);
        let dense = self.alive_entities.len() as u32;
        self.alive_sparse[index as usize] = dense;
        self.alive_entities.push(entity);
        entity
    }

    pub fn spawn_empty(&mut self) -> EntityWorldMut<'_> {
        let entity = self.allocate_entity();
        EntityWorldMut {
            world: self,
            entity,
        }
    }

    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> EntityWorldMut<'_> {
        let entity = self.allocate_entity();
        bundle.insert_into(self, entity);
        EntityWorldMut {
            world: self,
            entity,
        }
    }

    pub fn entity(&self, entity: Entity) -> EntityRef<'_> {
        EntityRef {
            world: self,
            entity,
        }
    }

    #[allow(clippy::result_unit_err)]
    pub fn get_entity(&self, entity: Entity) -> Result<EntityRef<'_>, ()> {
        if self.is_alive(entity) {
            Ok(EntityRef {
                world: self,
                entity,
            })
        } else {
            Err(())
        }
    }

    pub fn entity_mut(&mut self, entity: Entity) -> EntityWorldMut<'_> {
        EntityWorldMut {
            world: self,
            entity,
        }
    }

    #[allow(clippy::result_unit_err)]
    pub fn get_entity_mut(&mut self, entity: Entity) -> Result<EntityWorldMut<'_>, ()> {
        if self.is_alive(entity) {
            Ok(EntityWorldMut {
                world: self,
                entity,
            })
        } else {
            Err(())
        }
    }

    pub fn ensure_column<T: Component>(&mut self) {
        self.columns.entry(TypeId::of::<T>()).or_insert_with(|| {
            SyncColumnCell(UnsafeCell::new(Box::new(ComponentColumn::<T>::new())))
        });
    }

    #[inline]
    pub(crate) fn column<T: Component>(&self) -> Option<&ComponentColumn<T>> {
        let cell = self.columns.get(&TypeId::of::<T>())?;
        let boxed = unsafe { &*cell.0.get() };
        boxed.as_any().downcast_ref::<ComponentColumn<T>>()
    }

    #[inline]
    pub(crate) fn column_mut<T: Component>(&mut self) -> &mut ComponentColumn<T> {
        self.ensure_column::<T>();
        let cell = self.columns.get_mut(&TypeId::of::<T>()).unwrap();
        cell.0
            .get_mut()
            .as_any_mut()
            .downcast_mut::<ComponentColumn<T>>()
            .unwrap()
    }

    #[inline]
    pub fn contains_component<T: Component>(&self, entity: Entity) -> bool {
        self.is_alive(entity) && self.column::<T>().is_some_and(|c| c.contains(entity))
    }

    pub fn insert_component<T: Component>(&mut self, entity: Entity, value: T) {
        if !self.is_alive(entity) {
            return;
        }
        // Gestione automatica della relazione ChildOf -> Children del genitore.
        if TypeId::of::<T>() == TypeId::of::<ChildOf>() {
            let new_parent = unsafe { (&value as *const T as *const ChildOf).read().0 };
            self.detach_from_parent(entity);
            let tick = self.change_tick;
            self.column_mut::<T>().insert(entity, value, tick);
            self.attach_to_parent(new_parent, entity);
            return;
        }
        let tick = self.change_tick;
        let is_new = self.column_mut::<T>().insert(entity, value, tick);
        if is_new {
            T::on_insert(self, entity);
        }
    }

    pub fn remove_component<T: Component>(&mut self, entity: Entity) -> Option<T> {
        if !self.is_alive(entity) {
            return None;
        }
        if TypeId::of::<T>() == TypeId::of::<ChildOf>() {
            self.detach_from_parent(entity);
        }
        let cell = self.columns.get_mut(&TypeId::of::<T>())?;
        cell.0
            .get_mut()
            .as_any_mut()
            .downcast_mut::<ComponentColumn<T>>()?
            .remove(entity)
    }

    fn attach_to_parent(&mut self, parent: Entity, child: Entity) {
        if !self.is_alive(parent) || parent == child {
            return;
        }
        let tick = self.change_tick;
        if let Some(mut children) = self.get_mut::<Children>(parent) {
            if !children.0.contains(&child) {
                children.0.push(child);
            }
        } else {
            let mut list = smallvec::SmallVec::new();
            list.push(child);
            self.column_mut::<Children>()
                .insert(parent, Children(list), tick);
        }
    }

    fn detach_from_parent(&mut self, child: Entity) {
        let Some(old_parent) = self.get::<ChildOf>(child).map(|c| c.0) else {
            return;
        };
        if let Some(mut children) = self.get_mut::<Children>(old_parent) {
            children.0.retain(|e| *e != child);
        }
    }

    /// Elimina ricorsivamente `entity` e tutti i suoi figli (`Children`).
    pub fn despawn(&mut self, entity: Entity) -> bool {
        self.flush_reserved();
        if !self.is_alive(entity) {
            return false;
        }
        // Raccoglie prima i figli per despawnarli ricorsivamente.
        let child_list: Vec<Entity> = self
            .get::<Children>(entity)
            .map(|c| c.0.iter().copied().collect())
            .unwrap_or_default();
        for child in child_list {
            // Evita di sprecare lavoro su `detach_from_parent` per un genitore in despawn:
            let _ = self
                .columns
                .get_mut(&TypeId::of::<ChildOf>())
                .and_then(|c| {
                    c.0.get_mut()
                        .as_any_mut()
                        .downcast_mut::<ComponentColumn<ChildOf>>()
                })
                .and_then(|col| col.remove(child));
            self.despawn(child);
        }

        self.detach_from_parent(entity);

        for cell in self.columns.values_mut() {
            cell.0.get_mut().remove_entity(entity);
        }

        self.entity_observers.retain(|&(_, e), _| e != entity);

        let idx = entity.index() as usize;
        let dense = self.alive_sparse[idx] as usize;
        self.alive_sparse[idx] = u32::MAX;
        let last = self.alive_entities.len() - 1;
        self.alive_entities.swap(dense, last);
        if dense < last {
            let moved = self.alive_entities[dense];
            self.alive_sparse[moved.index() as usize] = dense as u32;
        }
        self.alive_entities.pop();
        self.generations[idx] = self.generations[idx].wrapping_add(1).max(1);
        self.free_list.push(entity.index());
        *self.free_cursor.get_mut() = self.free_list.len() as isize;
        true
    }

    #[inline]
    pub fn get<T: Component>(&self, entity: Entity) -> Option<&T> {
        if !self.is_alive(entity) {
            return None;
        }
        self.column::<T>()?.get(entity).map(|(v, _, _)| v)
    }

    #[inline]
    pub fn get_ref<T: Component>(&self, entity: Entity) -> Option<Ref<'_, T>> {
        if !self.is_alive(entity) {
            return None;
        }
        let (value, added_tick, changed_tick) = self.column::<T>()?.get(entity)?;
        Some(Ref {
            value,
            added_tick,
            changed_tick,
            last_run: 0,
        })
    }

    #[inline]
    pub fn get_mut<T: Component>(&mut self, entity: Entity) -> Option<Mut<'_, T>> {
        if !self.is_alive(entity) {
            return None;
        }
        let tick = self.change_tick;
        let cell = self.columns.get_mut(&TypeId::of::<T>())?;
        cell.0
            .get_mut()
            .as_any_mut()
            .downcast_mut::<ComponentColumn<T>>()?
            .get_mut(entity, 0, tick)
    }

    // --- Risorse ---

    pub fn insert_resource<R: Resource>(&mut self, value: R) {
        let tick = self.change_tick;
        let id = TypeId::of::<R>();
        if let Some(cell) = self.resources.get_mut(&id) {
            let data = cell.0.get_mut();
            data.value = Box::new(value);
            data.changed_tick = tick;
            *data.write_count.get_mut() = data.write_count.get_mut().wrapping_add(1);
        } else {
            self.resources.insert(
                id,
                SyncResourceCell(UnsafeCell::new(ResourceData {
                    value: Box::new(value),
                    added_tick: tick,
                    changed_tick: tick,
                    write_count: AtomicU64::new(1),
                })),
            );
        }
    }

    pub fn init_resource<R: Resource + crate::ecs::FromWorld>(&mut self) {
        if !self.contains_resource::<R>() {
            let val = R::from_world(self);
            self.insert_resource(val);
        }
    }

    pub fn contains_resource<R: Resource>(&self) -> bool {
        self.resources.contains_key(&TypeId::of::<R>())
    }

    pub fn remove_resource<R: Resource>(&mut self) -> Option<R> {
        let cell = self.resources.remove(&TypeId::of::<R>())?;
        cell.0.into_inner().value.downcast::<R>().ok().map(|b| *b)
    }

    #[inline]
    pub fn get_resource<R: Resource>(&self) -> Option<&R> {
        let cell = self.resources.get(&TypeId::of::<R>())?;
        let data = unsafe { &*cell.0.get() };
        data.value.downcast_ref::<R>()
    }

    #[inline]
    pub fn resource<R: Resource>(&self) -> &R {
        self.get_resource::<R>()
            .unwrap_or_else(|| panic!("Risorsa mancante nel World: {}", std::any::type_name::<R>()))
    }

    #[inline]
    pub fn get_resource_mut<R: Resource>(&mut self) -> Option<Mut<'_, R>> {
        let tick = self.change_tick;
        let cell = self.resources.get_mut(&TypeId::of::<R>())?;
        let data = cell.0.get_mut();
        let value = data.value.downcast_mut::<R>()?;
        Some(Mut {
            value,
            added_tick: data.added_tick,
            changed_tick: &mut data.changed_tick,
            col_writes: &data.write_count,
            last_run: 0,
            this_run: tick,
        })
    }

    #[inline]
    pub fn resource_mut<R: Resource>(&mut self) -> Mut<'_, R> {
        self.get_resource_mut::<R>()
            .unwrap_or_else(|| panic!("Risorsa mancante nel World: {}", std::any::type_name::<R>()))
    }

    pub fn resource_scope<R: Resource, U>(
        &mut self,
        f: impl FnOnce(&mut World, Mut<'_, R>) -> U,
    ) -> U {
        let mut cell = self
            .resources
            .remove(&TypeId::of::<R>())
            .unwrap_or_else(|| {
                panic!(
                    "Risorsa mancante per resource_scope: {}",
                    std::any::type_name::<R>()
                )
            });
        let tick = self.change_tick;
        let data = cell.0.get_mut();
        let out = {
            let value = data.value.downcast_mut::<R>().unwrap();
            let m = Mut {
                value,
                added_tick: data.added_tick,
                changed_tick: &mut data.changed_tick,
                col_writes: &data.write_count,
                last_run: 0,
                this_run: tick,
            };
            f(self, m)
        };
        if !self.resources.contains_key(&TypeId::of::<R>()) {
            self.resources.insert(TypeId::of::<R>(), cell);
        }
        out
    }

    // --- Messaggi ---

    pub fn init_message<M: Message>(&mut self) {
        let tid = TypeId::of::<M>();
        if self.registered_messages.insert(tid, ()).is_none() {
            self.init_resource::<Messages<M>>();
            self.message_updaters.push(|world| {
                if let Some(mut msgs) = world.get_resource_mut::<Messages<M>>() {
                    msgs.update();
                }
            });
        }
    }

    pub fn write_message<M: Message>(&mut self, msg: M) {
        self.init_message::<M>();
        self.resource_mut::<Messages<M>>().send(msg);
    }

    pub fn send_message<M: Message>(&mut self, msg: M) {
        self.write_message(msg);
    }

    pub fn update_messages(&mut self) {
        let updaters = self.message_updaters.clone();
        for up in updaters {
            up(self);
        }
    }

    // --- Observer ---

    pub fn add_observer<E: 'static, M>(&mut self, observer: impl IntoObserver<E, M>) {
        self.global_observers
            .entry(TypeId::of::<E>())
            .or_default()
            .push(observer.into_observer());
    }

    pub fn add_entity_observer<E: 'static, M>(
        &mut self,
        entity: Entity,
        observer: impl IntoObserver<E, M>,
    ) {
        if self.is_alive(entity) {
            self.entity_observers
                .entry((TypeId::of::<E>(), entity))
                .or_default()
                .push(observer.into_observer());
        }
    }

    pub fn add_boxed_entity_observer(
        &mut self,
        event_type: TypeId,
        entity: Entity,
        observer: Box<dyn ErasedObserver>,
    ) {
        if self.is_alive(entity) {
            self.entity_observers
                .entry((event_type, entity))
                .or_default()
                .push(observer);
        }
    }

    pub fn trigger<E: 'static>(&mut self, event: E) {
        self.trigger_targets(event, Entity::PLACEHOLDER);
    }

    pub fn trigger_targets<E: 'static>(&mut self, event: E, target: Entity) {
        let tid = TypeId::of::<E>();
        if target != Entity::PLACEHOLDER
            && let Some(mut list) = self.entity_observers.remove(&(tid, target))
        {
            for obs in &mut list {
                obs.run(self, target, &event as &dyn Any);
            }
            if self.is_alive(target) {
                self.entity_observers
                    .entry((tid, target))
                    .or_default()
                    .extend(list);
            }
        }
        if let Some(mut globals) = self.global_observers.remove(&tid) {
            for obs in &mut globals {
                obs.run(self, target, &event as &dyn Any);
            }
            self.global_observers
                .entry(tid)
                .or_default()
                .extend(globals);
        }
    }

    // --- Query dirette su World ---

    pub fn query<D: QueryData>(&mut self) -> QueryState<D, ()> {
        QueryState::new(self)
    }

    pub fn query_filtered<D: QueryData, F: QueryFilter>(&mut self) -> QueryState<D, F> {
        QueryState::new(self)
    }

    /// Propaga `Transform -> GlobalTransform` e `Visibility -> InheritedVisibility / ViewVisibility`
    /// lungo l'albero `ChildOf` / `Children`, pre-risolvendo le 7 colonne una sola volta.
    pub fn propagate_transforms(&mut self) {
        self.flush_reserved();
        self.ensure_column::<Transform>();
        self.ensure_column::<GlobalTransform>();
        self.ensure_column::<Visibility>();
        self.ensure_column::<InheritedVisibility>();
        self.ensure_column::<ViewVisibility>();
        self.ensure_column::<ChildOf>();
        self.ensure_column::<Children>();

        // Assicura GlobalTransform per ogni entità con Transform che ne fosse ancora priva.
        let mut missing_gt: Vec<(Entity, GlobalTransform)> = Vec::new();
        if let Some(t_col) = self.column::<Transform>() {
            let gt_col = self.column::<GlobalTransform>();
            for &e in t_col.entities() {
                if gt_col.is_none_or(|g| !g.contains(e))
                    && let Some((t, _, _)) = t_col.get(e)
                {
                    missing_gt.push((e, GlobalTransform::from(*t)));
                }
            }
        }
        if !missing_gt.is_empty() {
            let tick = self.change_tick;
            let gt_col = self.column_mut::<GlobalTransform>();
            for (e, gt) in missing_gt {
                gt_col.insert(e, gt, tick);
            }
        }

        let tick = self.change_tick;
        let cell = self.as_unsafe_world_cell();
        // SAFETY: le 7 colonne hanno `TypeId` distinti (4 condivise, 3 mutabili disgiunte).
        let (
            Some(t_col),
            Some(v_col),
            Some(co_col),
            Some(ch_col),
            Some(gt_col),
            Some(iv_col),
            Some(vv_col),
        ) = (unsafe {
            (
                cell.column::<Transform>(),
                cell.column::<Visibility>(),
                cell.column::<ChildOf>(),
                cell.column::<Children>(),
                cell.column_mut::<GlobalTransform>(),
                cell.column_mut::<InheritedVisibility>(),
                cell.column_mut::<ViewVisibility>(),
            )
        })
        else {
            return;
        };

        let mut write_cols = |entity: Entity, gt: GlobalTransform, vis: bool| {
            if let Some(mut cur_gt) = gt_col.get_mut(entity, 0, tick)
                && *cur_gt != gt
            {
                *cur_gt = gt;
            }
            if let Some(mut cur_iv) = iv_col.get_mut(entity, 0, tick)
                && cur_iv.0 != vis
            {
                cur_iv.0 = vis;
            }
            if let Some(mut cur_vv) = vv_col.get_mut(entity, 0, tick)
                && cur_vv.0 != vis
            {
                cur_vv.0 = vis;
            }
        };

        let mut stack: Vec<(Entity, crate::math::Affine3A, bool)> = Vec::with_capacity(128);

        for &root in &self.alive_entities {
            if co_col.get(root).is_some_and(|(p, _, _)| self.is_alive(p.0)) {
                continue;
            }
            let local_affine = t_col
                .get(root)
                .map_or(crate::math::Affine3A::IDENTITY, |(t, _, _)| {
                    t.compute_affine()
                });
            let vis = match v_col.get(root).map(|(v, _, _)| *v).unwrap_or_default() {
                Visibility::Hidden => false,
                Visibility::Inherited | Visibility::Visible => true,
            };
            write_cols(root, GlobalTransform(local_affine), vis);
            if let Some((children, _, _)) = ch_col.get(root) {
                for &c in &children.0 {
                    stack.push((c, local_affine, vis));
                }
            }
        }

        while let Some((entity, parent_affine, parent_vis)) = stack.pop() {
            if !self.is_alive(entity) {
                continue;
            }
            let local_affine = t_col
                .get(entity)
                .map_or(crate::math::Affine3A::IDENTITY, |(t, _, _)| {
                    t.compute_affine()
                });
            let world_affine = parent_affine * local_affine;
            let vis = match v_col.get(entity).map(|(v, _, _)| *v).unwrap_or_default() {
                Visibility::Hidden => false,
                Visibility::Visible => true,
                Visibility::Inherited => parent_vis,
            };
            write_cols(entity, GlobalTransform(world_affine), vis);
            if let Some((children, _, _)) = ch_col.get(entity) {
                for &c in &children.0 {
                    stack.push((c, world_affine, vis));
                }
            }
        }
    }
}

/// Riferimento in sola lettura a un'entità nel [`World`].
#[derive(Clone, Copy)]
pub struct EntityRef<'w> {
    world: &'w World,
    entity: Entity,
}

impl<'w> EntityRef<'w> {
    #[inline]
    pub fn id(&self) -> Entity {
        self.entity
    }

    #[inline]
    pub fn contains<T: Component>(&self) -> bool {
        self.world.contains_component::<T>(self.entity)
    }

    #[inline]
    pub fn get<T: Component>(&self) -> Option<&'w T> {
        self.world.get::<T>(self.entity)
    }
}

/// Riferimento mutabile a un'entità nel [`World`].
pub struct EntityWorldMut<'w> {
    world: &'w mut World,
    entity: Entity,
}

impl<'w> EntityWorldMut<'w> {
    #[inline]
    pub fn id(&self) -> Entity {
        self.entity
    }

    pub fn insert<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        bundle.insert_into(self.world, self.entity);
        self
    }

    pub fn insert_if_new<B: Bundle>(&mut self, bundle: B) -> &mut Self {
        bundle.insert_if_new_into(self.world, self.entity);
        self
    }

    pub fn remove<B: Bundle>(&mut self) -> &mut Self {
        B::remove_from(self.world, self.entity);
        self
    }

    pub fn contains<T: Component>(&self) -> bool {
        self.world.contains_component::<T>(self.entity)
    }

    pub fn get<T: Component>(&self) -> Option<&T> {
        self.world.get::<T>(self.entity)
    }

    pub fn get_mut<T: Component>(&mut self) -> Option<Mut<'_, T>> {
        self.world.get_mut::<T>(self.entity)
    }

    pub fn add_child(&mut self, child: Entity) -> &mut Self {
        self.world.insert_component(child, ChildOf(self.entity));
        self
    }

    pub fn with_children(&mut self, f: impl FnOnce(&mut WorldChildSpawner<'_>)) -> &mut Self {
        let mut spawner = WorldChildSpawner {
            world: self.world,
            parent: self.entity,
        };
        f(&mut spawner);
        self
    }

    pub fn observe<E: 'static, M>(&mut self, observer: impl IntoObserver<E, M>) -> &mut Self {
        self.world.add_entity_observer(self.entity, observer);
        self
    }

    pub fn despawn(self) {
        self.world.despawn(self.entity);
    }
}

pub struct WorldChildSpawner<'w> {
    world: &'w mut World,
    parent: Entity,
}

impl<'w> WorldChildSpawner<'w> {
    pub fn parent_entity(&self) -> Entity {
        self.parent
    }

    pub fn spawn<B: Bundle>(&mut self, bundle: B) -> EntityWorldMut<'_> {
        let child = self.world.allocate_entity();
        self.world.insert_component(child, ChildOf(self.parent));
        bundle.insert_into(self.world, child);
        EntityWorldMut {
            world: self.world,
            entity: child,
        }
    }

    pub fn spawn_empty(&mut self) -> EntityWorldMut<'_> {
        let child = self.world.allocate_entity();
        self.world.insert_component(child, ChildOf(self.parent));
        EntityWorldMut {
            world: self.world,
            entity: child,
        }
    }
}
