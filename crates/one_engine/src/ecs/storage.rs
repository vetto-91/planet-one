//! Archiviazione sparse-set dei componenti, generazioni di `Entity` e puntatori con change-detection.

use crate::ecs::World;
use std::any::Any;
use std::ops::{Deref, DerefMut};
use std::sync::atomic::{AtomicU64, Ordering};

/// Identificatore univoco a 64 bit (`(generation << 32) | index`) di un'entità nell'ECS.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Entity {
    index: u32,
    generation: u32,
}

impl Entity {
    pub const PLACEHOLDER: Self = Self {
        index: u32::MAX,
        generation: u32::MAX,
    };

    #[inline]
    pub const fn from_raw_and_gen(index: u32, generation: u32) -> Self {
        Self { index, generation }
    }

    #[inline]
    pub const fn from_raw(index: u32) -> Self {
        Self {
            index,
            generation: 1,
        }
    }

    #[inline]
    pub const fn index(self) -> u32 {
        self.index
    }

    #[inline]
    pub const fn index_u32(self) -> u32 {
        self.index
    }

    #[inline]
    pub const fn generation(self) -> u32 {
        self.generation
    }

    #[inline]
    pub const fn to_bits(self) -> u64 {
        ((self.generation as u64) << 32) | (self.index as u64)
    }

    #[inline]
    pub const fn from_bits(bits: u64) -> Self {
        Self {
            index: bits as u32,
            generation: (bits >> 32) as u32,
        }
    }
}

impl Default for Entity {
    fn default() -> Self {
        Self::PLACEHOLDER
    }
}

impl std::fmt::Debug for Entity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if *self == Self::PLACEHOLDER {
            write!(f, "Entity(PLACEHOLDER)")
        } else {
            write!(f, "{}v{}", self.index, self.generation)
        }
    }
}

impl std::fmt::Display for Entity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self, f)
    }
}

/// Riferimento immutabile con metadati di change-detection (`Added` / `Changed`).
pub struct Ref<'w, T: ?Sized> {
    pub(crate) value: &'w T,
    pub(crate) added_tick: u32,
    pub(crate) changed_tick: u32,
    pub(crate) last_run: u32,
}

impl<'w, T: ?Sized> Ref<'w, T> {
    #[inline]
    pub fn is_added(&self) -> bool {
        self.added_tick > self.last_run
    }

    #[inline]
    pub fn is_changed(&self) -> bool {
        self.changed_tick > self.last_run
    }
}

impl<'w, T: ?Sized> Deref for Ref<'w, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &Self::Target {
        self.value
    }
}

impl<'w, T: std::fmt::Debug + ?Sized> std::fmt::Debug for Ref<'w, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value.fmt(f)
    }
}

/// Riferimento mutabile che aggiorna `changed_tick` e il contatore colonna solo all'effettivo `DerefMut`.
pub struct Mut<'w, T: ?Sized> {
    pub(crate) value: &'w mut T,
    pub(crate) added_tick: u32,
    pub(crate) changed_tick: &'w mut u32,
    pub(crate) col_writes: &'w AtomicU64,
    pub(crate) last_run: u32,
    pub(crate) this_run: u32,
}

impl<'w, T: ?Sized> Mut<'w, T> {
    #[inline]
    pub fn is_added(&self) -> bool {
        self.added_tick > self.last_run
    }

    #[inline]
    pub fn is_changed(&self) -> bool {
        *self.changed_tick > self.last_run
    }

    #[inline]
    pub fn set_changed(&mut self) {
        *self.changed_tick = self.this_run;
        self.col_writes.fetch_add(1, Ordering::Relaxed);
    }

    #[inline]
    #[allow(clippy::should_implement_trait)]
    pub fn as_ref(&self) -> &T {
        self.value
    }

    #[inline]
    pub fn set_if_neq(&mut self, value: T) -> bool
    where
        T: PartialEq + Sized,
    {
        if self.value != &value {
            *self.changed_tick = self.this_run;
            self.col_writes.fetch_add(1, Ordering::Relaxed);
            *self.value = value;
            true
        } else {
            false
        }
    }

    #[inline]
    pub fn bypass_change_detection(&mut self) -> &mut T {
        self.value
    }

    #[inline]
    pub fn reborrow(&mut self) -> Mut<'_, T> {
        Mut {
            value: &mut *self.value,
            added_tick: self.added_tick,
            changed_tick: &mut *self.changed_tick,
            col_writes: self.col_writes,
            last_run: self.last_run,
            this_run: self.this_run,
        }
    }

    #[inline]
    pub fn map_unchanged<U: ?Sized>(self, f: impl FnOnce(&mut T) -> &mut U) -> Mut<'w, U> {
        Mut {
            value: f(self.value),
            added_tick: self.added_tick,
            changed_tick: self.changed_tick,
            col_writes: self.col_writes,
            last_run: self.last_run,
            this_run: self.this_run,
        }
    }
}

impl<'w, T: ?Sized> Deref for Mut<'w, T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &Self::Target {
        self.value
    }
}

impl<'w, T: ?Sized> DerefMut for Mut<'w, T> {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        *self.changed_tick = self.this_run;
        self.col_writes.fetch_add(1, Ordering::Relaxed);
        self.value
    }
}

impl<'w, T: ?Sized> AsRef<T> for Mut<'w, T> {
    #[inline]
    fn as_ref(&self) -> &T {
        self.value
    }
}

impl<'w, T: std::fmt::Debug + ?Sized> std::fmt::Debug for Mut<'w, T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.value.fmt(f)
    }
}

/// Colonna tipizzata sparse-set per un singolo componente `T`.
pub struct ComponentColumn<T: 'static + Send + Sync> {
    sparse: Vec<u32>,
    entities: Vec<Entity>,
    values: Vec<T>,
    added: Vec<u32>,
    changed: Vec<u32>,
    structural_epoch: u64,
    write_count: AtomicU64,
}

impl<T: 'static + Send + Sync> Default for ComponentColumn<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T: 'static + Send + Sync> ComponentColumn<T> {
    pub fn new() -> Self {
        Self {
            sparse: Vec::new(),
            entities: Vec::new(),
            values: Vec::new(),
            added: Vec::new(),
            changed: Vec::new(),
            structural_epoch: 0,
            write_count: AtomicU64::new(0),
        }
    }

    #[inline]
    pub fn structural_epoch(&self) -> u64 {
        self.structural_epoch
    }

    #[inline]
    pub fn write_count(&self) -> u64 {
        self.write_count.load(Ordering::Relaxed)
    }

    #[inline]
    pub fn stamp(&self) -> (u64, u64) {
        (self.structural_epoch, self.write_count())
    }

    #[inline]
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    #[inline]
    pub fn entities(&self) -> &[Entity] {
        &self.entities
    }

    #[inline]
    pub fn values(&self) -> &[T] {
        &self.values
    }

    #[inline]
    pub(crate) fn dense_index(&self, entity: Entity) -> Option<usize> {
        let idx = entity.index as usize;
        let &dense = self.sparse.get(idx)?;
        if dense == u32::MAX {
            return None;
        }
        let d = dense as usize;
        if self.entities.get(d) == Some(&entity) {
            Some(d)
        } else {
            None
        }
    }

    #[inline]
    pub(crate) fn changed_at(&self, dense: usize) -> u32 {
        self.changed[dense]
    }

    #[inline]
    pub(crate) fn value_at(&self, dense: usize) -> &T {
        &self.values[dense]
    }

    #[inline]
    pub fn contains(&self, entity: Entity) -> bool {
        self.dense_index(entity).is_some()
    }

    #[inline]
    pub fn ticks(&self, entity: Entity) -> Option<(u32, u32)> {
        let d = self.dense_index(entity)?;
        Some((self.added[d], self.changed[d]))
    }

    /// Inserisce o sostituisce il componente; restituisce `true` se era nuovo.
    pub fn insert(&mut self, entity: Entity, value: T, tick: u32) -> bool {
        let idx = entity.index as usize;
        if idx >= self.sparse.len() {
            self.sparse.resize(idx + 1, u32::MAX);
        }
        let slot = self.sparse[idx];
        if slot != u32::MAX {
            let d = slot as usize;
            if d < self.entities.len() && self.entities[d] == entity {
                self.values[d] = value;
                self.changed[d] = tick;
                *self.write_count.get_mut() = self.write_count.get_mut().wrapping_add(1);
                return false;
            }
        }
        let d = self.entities.len();
        self.sparse[idx] = d as u32;
        self.entities.push(entity);
        self.values.push(value);
        self.added.push(tick);
        self.changed.push(tick);
        self.structural_epoch = self.structural_epoch.wrapping_add(1);
        *self.write_count.get_mut() = self.write_count.get_mut().wrapping_add(1);
        true
    }

    pub fn remove(&mut self, entity: Entity) -> Option<T> {
        let d = self.dense_index(entity)?;
        self.sparse[entity.index as usize] = u32::MAX;
        let last = self.entities.len() - 1;
        self.entities.swap(d, last);
        self.values.swap(d, last);
        self.added.swap(d, last);
        self.changed.swap(d, last);
        if d < last {
            let moved = self.entities[d];
            self.sparse[moved.index as usize] = d as u32;
        }
        self.entities.pop();
        self.added.pop();
        self.changed.pop();
        self.structural_epoch = self.structural_epoch.wrapping_add(1);
        *self.write_count.get_mut() = self.write_count.get_mut().wrapping_add(1);
        self.values.pop()
    }

    #[inline]
    pub fn get(&self, entity: Entity) -> Option<(&T, u32, u32)> {
        let d = self.dense_index(entity)?;
        Some((&self.values[d], self.added[d], self.changed[d]))
    }

    #[inline]
    pub fn get_mut(&mut self, entity: Entity, last_run: u32, this_run: u32) -> Option<Mut<'_, T>> {
        let d = self.dense_index(entity)?;
        Some(Mut {
            value: &mut self.values[d],
            added_tick: self.added[d],
            changed_tick: &mut self.changed[d],
            col_writes: &self.write_count,
            last_run,
            this_run,
        })
    }

    /// # Safety
    /// Il chiamante non deve creare riferimenti mutabili duplicati alla stessa `entity`.
    #[inline]
    pub unsafe fn get_mut_raw(
        &mut self,
        entity: Entity,
    ) -> Option<(*mut T, u32, *mut u32, *const AtomicU64)> {
        let d = self.dense_index(entity)?;
        let val_ptr = unsafe { self.values.as_mut_ptr().add(d) };
        let chg_ptr = unsafe { self.changed.as_mut_ptr().add(d) };
        let writes_ptr = &self.write_count as *const AtomicU64;
        Some((val_ptr, self.added[d], chg_ptr, writes_ptr))
    }
}

pub trait ErasedColumn: Send + Sync + 'static {
    fn as_any(&self) -> &dyn Any;
    fn as_any_mut(&mut self) -> &mut dyn Any;
    fn remove_entity(&mut self, entity: Entity) -> bool;
    fn contains_entity(&self, entity: Entity) -> bool;
    fn entities(&self) -> &[Entity];
    fn len(&self) -> usize;
    fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl<T: 'static + Send + Sync> ErasedColumn for ComponentColumn<T> {
    #[inline]
    fn as_any(&self) -> &dyn Any {
        self
    }

    #[inline]
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }

    fn remove_entity(&mut self, entity: Entity) -> bool {
        self.remove(entity).is_some()
    }

    #[inline]
    fn contains_entity(&self, entity: Entity) -> bool {
        self.contains(entity)
    }

    #[inline]
    fn entities(&self) -> &[Entity] {
        self.entities()
    }

    #[inline]
    fn len(&self) -> usize {
        self.len()
    }
}

pub struct ResourceData {
    pub value: Box<dyn Any + Send + Sync>,
    pub added_tick: u32,
    pub changed_tick: u32,
    pub write_count: AtomicU64,
}

/// Trait per pacchetti di componenti inseribili o rimovibili insieme (`(A, B, ...)`).
pub trait Bundle: 'static + Send + Sync + Sized {
    fn insert_into(self, world: &mut World, entity: Entity);
    fn insert_if_new_into(self, world: &mut World, entity: Entity);
    fn remove_from(world: &mut World, entity: Entity);
}

impl<T: crate::ecs::Component> Bundle for T {
    #[inline]
    fn insert_into(self, world: &mut World, entity: Entity) {
        world.insert_component(entity, self);
    }

    #[inline]
    fn insert_if_new_into(self, world: &mut World, entity: Entity) {
        if !world.contains_component::<T>(entity) {
            world.insert_component(entity, self);
        }
    }

    #[inline]
    fn remove_from(world: &mut World, entity: Entity) {
        let _ = world.remove_component::<T>(entity);
    }
}

impl Bundle for () {
    #[inline]
    fn insert_into(self, _world: &mut World, _entity: Entity) {}
    #[inline]
    fn insert_if_new_into(self, _world: &mut World, _entity: Entity) {}
    #[inline]
    fn remove_from(_world: &mut World, _entity: Entity) {}
}

macro_rules! impl_bundle_tuples {
    ($(($idx:tt, $B:ident)),+) => {
        impl<$($B: Bundle),+> Bundle for ($($B,)+) {
            #[inline]
            fn insert_into(self, world: &mut World, entity: Entity) {
                $(self.$idx.insert_into(world, entity);)+
            }

            #[inline]
            fn insert_if_new_into(self, world: &mut World, entity: Entity) {
                $(self.$idx.insert_if_new_into(world, entity);)+
            }

            #[inline]
            fn remove_from(world: &mut World, entity: Entity) {
                $($B::remove_from(world, entity);)+
            }
        }
    };
}

impl_bundle_tuples!((0, B0));
impl_bundle_tuples!((0, B0), (1, B1));
impl_bundle_tuples!((0, B0), (1, B1), (2, B2));
impl_bundle_tuples!((0, B0), (1, B1), (2, B2), (3, B3));
impl_bundle_tuples!((0, B0), (1, B1), (2, B2), (3, B3), (4, B4));
impl_bundle_tuples!((0, B0), (1, B1), (2, B2), (3, B3), (4, B4), (5, B5));
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11),
    (12, B12)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11),
    (12, B12),
    (13, B13)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11),
    (12, B12),
    (13, B13),
    (14, B14)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11),
    (12, B12),
    (13, B13),
    (14, B14),
    (15, B15)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11),
    (12, B12),
    (13, B13),
    (14, B14),
    (15, B15),
    (16, B16)
);
impl_bundle_tuples!(
    (0, B0),
    (1, B1),
    (2, B2),
    (3, B3),
    (4, B4),
    (5, B5),
    (6, B6),
    (7, B7),
    (8, B8),
    (9, B9),
    (10, B10),
    (11, B11),
    (12, B12),
    (13, B13),
    (14, B14),
    (15, B15),
    (16, B16),
    (17, B17)
);
