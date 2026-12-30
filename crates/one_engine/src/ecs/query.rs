//! Motore di query sparse-set (`Query<'w, 's, D, F>`, `QueryData`, `QueryFilter`, `QueryState`).
//!
//! Seleziona automaticamente la colonna più corta fra i componenti richiesti da `D` e dai filtri
//! `With<T>`/`Added<T>`/`Changed<T>` di `F`, rendendo O(1) le query su marker rari (es. `With<Player>`).

use crate::ecs::storage::{ComponentColumn, Entity, Mut, Ref};
use crate::ecs::world::{UnsafeWorldCell, World};
use crate::ecs::{Component, SystemChangeTick, SystemParam};
use crate::transform::{ChildOf, Children};
use std::marker::PhantomData;
use std::ptr::NonNull;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QueryEntityError {
    NoSuchEntity(Entity),
    QueryDoesNotMatch(Entity),
}

impl std::fmt::Display for QueryEntityError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoSuchEntity(e) => write!(f, "entity {e} does not exist"),
            Self::QueryDoesNotMatch(e) => write!(f, "entity {e} does not match query"),
        }
    }
}
impl std::error::Error for QueryEntityError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuerySingleError {
    NoEntities,
    MultipleEntities,
}

impl std::fmt::Display for QuerySingleError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoEntities => write!(f, "no entities match query"),
            Self::MultipleEntities => write!(f, "multiple entities match query"),
        }
    }
}
impl std::error::Error for QuerySingleError {}

/// Dato estraibile per entità da una [`Query`].
///
/// `Cache` risolve i puntatori diretti alle [`ComponentColumn`] una sola volta per invocazione
/// di sistema, eliminando ogni lookup `HashMap<TypeId>` e downcast dinamico nei loop per entità.
pub trait QueryData {
    type ReadOnly: QueryData;
    type Cache: Copy;
    type Item<'w>;

    fn init_columns(world: &mut World);

    /// # Safety
    /// `cell` deve puntare a un `World` valido per cui `init_columns` è già stato invocato.
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache;

    /// Eventuale slice candidata di entità più ristretta dell'intero `World`.
    ///
    /// # Safety
    /// `cache` deve essere stata inizializzata da `init_cache` sullo stesso `World` di `_cell`.
    #[inline]
    unsafe fn candidate_entities<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
    ) -> Option<&'w [Entity]> {
        let _ = cache;
        None
    }

    /// # Safety
    /// `cache` deve provenire da `init_cache` su `cell`, senza accessi mutabili aliased alla stessa entità.
    unsafe fn fetch<'w>(
        cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
        entity: Entity,
        ticks: SystemChangeTick,
    ) -> Option<Self::Item<'w>>;
}

impl QueryData for () {
    type ReadOnly = ();
    type Cache = ();
    type Item<'w> = ();

    fn init_columns(_world: &mut World) {}

    #[inline]
    unsafe fn init_cache(_cell: UnsafeWorldCell<'_>) -> Self::Cache {}

    #[inline]
    unsafe fn fetch<'w>(
        _cell: UnsafeWorldCell<'w>,
        _cache: (),
        _entity: Entity,
        _ticks: SystemChangeTick,
    ) -> Option<()> {
        Some(())
    }
}

impl QueryData for Entity {
    type ReadOnly = Entity;
    type Cache = ();
    type Item<'w> = Entity;

    fn init_columns(_world: &mut World) {}

    #[inline]
    unsafe fn init_cache(_cell: UnsafeWorldCell<'_>) -> Self::Cache {}

    #[inline]
    unsafe fn fetch<'w>(
        _cell: UnsafeWorldCell<'w>,
        _cache: (),
        entity: Entity,
        _ticks: SystemChangeTick,
    ) -> Option<Entity> {
        Some(entity)
    }
}

impl<T: Component> QueryData for &T {
    type ReadOnly = &'static T;
    type Cache = Option<NonNull<ComponentColumn<T>>>;
    type Item<'w> = &'w T;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn candidate_entities<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
    ) -> Option<&'w [Entity]> {
        Some(cache.map_or(&[], |p| unsafe { p.as_ref() }.entities()))
    }

    #[inline]
    unsafe fn fetch<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
        entity: Entity,
        _ticks: SystemChangeTick,
    ) -> Option<&'w T> {
        unsafe { cache?.as_ref() }.get(entity).map(|(v, _, _)| v)
    }
}

impl<T: Component> QueryData for &mut T {
    type ReadOnly = &'static T;
    type Cache = Option<NonNull<ComponentColumn<T>>>;
    type Item<'w> = Mut<'w, T>;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column_mut::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn candidate_entities<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
    ) -> Option<&'w [Entity]> {
        Some(cache.map_or(&[], |p| unsafe { p.as_ref() }.entities()))
    }

    #[inline]
    unsafe fn fetch<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
        entity: Entity,
        ticks: SystemChangeTick,
    ) -> Option<Mut<'w, T>> {
        let mut col_ptr = cache?;
        let (val_ptr, added_tick, chg_ptr, writes_ptr) =
            unsafe { col_ptr.as_mut().get_mut_raw(entity) }?;
        Some(Mut {
            value: unsafe { &mut *val_ptr },
            added_tick,
            changed_tick: unsafe { &mut *chg_ptr },
            col_writes: unsafe { &*writes_ptr },
            last_run: ticks.last_run,
            this_run: ticks.this_run,
        })
    }
}

impl<T: Component> QueryData for Ref<'_, T> {
    type ReadOnly = Ref<'static, T>;
    type Cache = Option<NonNull<ComponentColumn<T>>>;
    type Item<'w> = Ref<'w, T>;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn candidate_entities<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
    ) -> Option<&'w [Entity]> {
        Some(cache.map_or(&[], |p| unsafe { p.as_ref() }.entities()))
    }

    #[inline]
    unsafe fn fetch<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
        entity: Entity,
        ticks: SystemChangeTick,
    ) -> Option<Ref<'w, T>> {
        let (value, added_tick, changed_tick) = unsafe { cache?.as_ref() }.get(entity)?;
        Some(Ref {
            value,
            added_tick,
            changed_tick,
            last_run: ticks.last_run,
        })
    }
}

impl<D: QueryData> QueryData for Option<D> {
    type ReadOnly = Option<D::ReadOnly>;
    type Cache = D::Cache;
    type Item<'w> = Option<D::Item<'w>>;

    fn init_columns(world: &mut World) {
        D::init_columns(world);
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { D::init_cache(cell) }
    }

    #[inline]
    unsafe fn fetch<'w>(
        cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
        entity: Entity,
        ticks: SystemChangeTick,
    ) -> Option<Option<D::Item<'w>>> {
        Some(unsafe { D::fetch(cell, cache, entity, ticks) })
    }
}

pub struct Has<T>(PhantomData<T>);

impl<T: Component> QueryData for Has<T> {
    type ReadOnly = Has<T>;
    type Cache = Option<NonNull<ComponentColumn<T>>>;
    type Item<'w> = bool;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn fetch<'w>(
        _cell: UnsafeWorldCell<'w>,
        cache: Self::Cache,
        entity: Entity,
        _ticks: SystemChangeTick,
    ) -> Option<bool> {
        Some(cache.is_some_and(|p| unsafe { p.as_ref() }.contains(entity)))
    }
}

#[inline]
fn pick_shorter<'w>(a: Option<&'w [Entity]>, b: Option<&'w [Entity]>) -> Option<&'w [Entity]> {
    match (a, b) {
        (Some(sa), Some(sb)) => {
            if sa.len() <= sb.len() {
                Some(sa)
            } else {
                Some(sb)
            }
        }
        (Some(sa), None) => Some(sa),
        (None, Some(sb)) => Some(sb),
        (None, None) => None,
    }
}

macro_rules! impl_query_data_tuples {
    ($(($idx:tt, $D:ident)),+) => {
        impl<$($D: QueryData),+> QueryData for ($($D,)+) {
            type ReadOnly = ($($D::ReadOnly,)+);
            type Cache = ($($D::Cache,)+);
            type Item<'w> = ($($D::Item<'w>,)+);

            fn init_columns(world: &mut World) {
                $($D::init_columns(world);)+
            }

            #[inline]
            unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
                ($(unsafe { $D::init_cache(cell) },)+)
            }

            #[inline]
            unsafe fn candidate_entities<'w>(
                cell: UnsafeWorldCell<'w>,
                cache: Self::Cache,
            ) -> Option<&'w [Entity]> {
                let mut best: Option<&'w [Entity]> = None;
                $(
                    best = pick_shorter(best, unsafe { $D::candidate_entities(cell, cache.$idx) });
                    if best.is_some_and(|s| s.is_empty()) {
                        return Some(&[]);
                    }
                )+
                best
            }

            #[inline]
            unsafe fn fetch<'w>(
                cell: UnsafeWorldCell<'w>,
                cache: Self::Cache,
                entity: Entity,
                ticks: SystemChangeTick,
            ) -> Option<Self::Item<'w>> {
                Some(($(unsafe { $D::fetch(cell, cache.$idx, entity, ticks) }?,)+))
            }
        }
    };
}

impl_query_data_tuples!((0, D0));
impl_query_data_tuples!((0, D0), (1, D1));
impl_query_data_tuples!((0, D0), (1, D1), (2, D2));
impl_query_data_tuples!((0, D0), (1, D1), (2, D2), (3, D3));
impl_query_data_tuples!((0, D0), (1, D1), (2, D2), (3, D3), (4, D4));
impl_query_data_tuples!((0, D0), (1, D1), (2, D2), (3, D3), (4, D4), (5, D5));
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9),
    (10, D10)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9),
    (10, D10),
    (11, D11)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9),
    (10, D10),
    (11, D11),
    (12, D12)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9),
    (10, D10),
    (11, D11),
    (12, D12),
    (13, D13)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9),
    (10, D10),
    (11, D11),
    (12, D12),
    (13, D13),
    (14, D14)
);
impl_query_data_tuples!(
    (0, D0),
    (1, D1),
    (2, D2),
    (3, D3),
    (4, D4),
    (5, D5),
    (6, D6),
    (7, D7),
    (8, D8),
    (9, D9),
    (10, D10),
    (11, D11),
    (12, D12),
    (13, D13),
    (14, D14),
    (15, D15)
);

/// Filtro booleano applicabile a una [`Query`].
pub trait QueryFilter: 'static {
    type Cache: Copy;

    fn init_columns(world: &mut World);

    /// # Safety
    /// `cell` deve puntare a un `World` valido con le colonne del filtro inizializzate.
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache;

    /// # Safety
    /// `cache` deve provenire da `init_cache` su un `World` vivo per `'w`.
    #[inline]
    unsafe fn candidate_entities<'w>(cache: Self::Cache) -> Option<&'w [Entity]> {
        let _ = cache;
        None
    }

    /// # Safety
    /// `cache` deve provenire da `init_cache` su un `World` valido durante la query.
    unsafe fn matches(cache: Self::Cache, entity: Entity, ticks: SystemChangeTick) -> bool;
}

impl QueryFilter for () {
    type Cache = ();

    fn init_columns(_world: &mut World) {}

    #[inline]
    unsafe fn init_cache(_cell: UnsafeWorldCell<'_>) -> Self::Cache {}

    #[inline]
    unsafe fn matches(_cache: (), _entity: Entity, _ticks: SystemChangeTick) -> bool {
        true
    }
}

pub struct With<T>(PhantomData<T>);
pub struct Without<T>(PhantomData<T>);
pub struct Added<T>(PhantomData<T>);
pub struct Changed<T>(PhantomData<T>);
pub struct Or<T>(PhantomData<T>);

impl<T: Component> QueryFilter for With<T> {
    type Cache = Option<NonNull<ComponentColumn<T>>>;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn candidate_entities<'w>(cache: Self::Cache) -> Option<&'w [Entity]> {
        Some(cache.map_or(&[], |p| unsafe { p.as_ref() }.entities()))
    }

    #[inline]
    unsafe fn matches(cache: Self::Cache, entity: Entity, _ticks: SystemChangeTick) -> bool {
        cache.is_some_and(|p| unsafe { p.as_ref() }.contains(entity))
    }
}

impl<T: Component> QueryFilter for Without<T> {
    type Cache = Option<NonNull<ComponentColumn<T>>>;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn matches(cache: Self::Cache, entity: Entity, _ticks: SystemChangeTick) -> bool {
        cache.is_none_or(|p| !unsafe { p.as_ref() }.contains(entity))
    }
}

impl<T: Component> QueryFilter for Added<T> {
    type Cache = Option<NonNull<ComponentColumn<T>>>;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn candidate_entities<'w>(cache: Self::Cache) -> Option<&'w [Entity]> {
        Some(cache.map_or(&[], |p| unsafe { p.as_ref() }.entities()))
    }

    #[inline]
    unsafe fn matches(cache: Self::Cache, entity: Entity, ticks: SystemChangeTick) -> bool {
        cache
            .and_then(|p| unsafe { p.as_ref() }.ticks(entity))
            .is_some_and(|(added, _)| added > ticks.last_run)
    }
}

impl<T: Component> QueryFilter for Changed<T> {
    type Cache = Option<NonNull<ComponentColumn<T>>>;

    fn init_columns(world: &mut World) {
        world.ensure_column::<T>();
    }

    #[inline]
    unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
        unsafe { cell.column::<T>() }.map(NonNull::from)
    }

    #[inline]
    unsafe fn candidate_entities<'w>(cache: Self::Cache) -> Option<&'w [Entity]> {
        Some(cache.map_or(&[], |p| unsafe { p.as_ref() }.entities()))
    }

    #[inline]
    unsafe fn matches(cache: Self::Cache, entity: Entity, ticks: SystemChangeTick) -> bool {
        cache
            .and_then(|p| unsafe { p.as_ref() }.ticks(entity))
            .is_some_and(|(_, changed)| changed > ticks.last_run)
    }
}

macro_rules! impl_query_filter_tuples {
    ($(($idx:tt, $F:ident)),+) => {
        impl<$($F: QueryFilter),+> QueryFilter for ($($F,)+) {
            type Cache = ($($F::Cache,)+);

            fn init_columns(world: &mut World) {
                $($F::init_columns(world);)+
            }

            #[inline]
            unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
                ($(unsafe { $F::init_cache(cell) },)+)
            }

            #[inline]
            unsafe fn candidate_entities<'w>(cache: Self::Cache) -> Option<&'w [Entity]> {
                let mut best: Option<&'w [Entity]> = None;
                $(
                    best = pick_shorter(best, unsafe { $F::candidate_entities(cache.$idx) });
                    if best.is_some_and(|s| s.is_empty()) {
                        return Some(&[]);
                    }
                )+
                best
            }

            #[inline]
            unsafe fn matches(
                cache: Self::Cache,
                entity: Entity,
                ticks: SystemChangeTick,
            ) -> bool {
                true $(&& unsafe { $F::matches(cache.$idx, entity, ticks) })+
            }
        }

        impl<$($F: QueryFilter),+> QueryFilter for Or<($($F,)+)> {
            type Cache = ($($F::Cache,)+);

            fn init_columns(world: &mut World) {
                $($F::init_columns(world);)+
            }

            #[inline]
            unsafe fn init_cache(cell: UnsafeWorldCell<'_>) -> Self::Cache {
                ($(unsafe { $F::init_cache(cell) },)+)
            }

            #[inline]
            unsafe fn matches(
                cache: Self::Cache,
                entity: Entity,
                ticks: SystemChangeTick,
            ) -> bool {
                false $(|| unsafe { $F::matches(cache.$idx, entity, ticks) })+
            }
        }
    };
}

impl_query_filter_tuples!((0, F0));
impl_query_filter_tuples!((0, F0), (1, F1));
impl_query_filter_tuples!((0, F0), (1, F1), (2, F2));
impl_query_filter_tuples!((0, F0), (1, F1), (2, F2), (3, F3));
impl_query_filter_tuples!((0, F0), (1, F1), (2, F2), (3, F3), (4, F4));
impl_query_filter_tuples!((0, F0), (1, F1), (2, F2), (3, F3), (4, F4), (5, F5));
impl_query_filter_tuples!(
    (0, F0),
    (1, F1),
    (2, F2),
    (3, F3),
    (4, F4),
    (5, F5),
    (6, F6)
);
impl_query_filter_tuples!(
    (0, F0),
    (1, F1),
    (2, F2),
    (3, F3),
    (4, F4),
    (5, F5),
    (6, F6),
    (7, F7)
);
impl_query_filter_tuples!(
    (0, F0),
    (1, F1),
    (2, F2),
    (3, F3),
    (4, F4),
    (5, F5),
    (6, F6),
    (7, F7),
    (8, F8)
);
impl_query_filter_tuples!(
    (0, F0),
    (1, F1),
    (2, F2),
    (3, F3),
    (4, F4),
    (5, F5),
    (6, F6),
    (7, F7),
    (8, F8),
    (9, F9)
);

/// Stato persistente di una query (usato sia dai sistemi sia da `world.query::<D>()`).
pub struct QueryState<D: QueryData, F: QueryFilter = ()> {
    _marker: PhantomData<fn() -> (*const D, *const F)>,
}
unsafe impl<D: QueryData, F: QueryFilter> Send for QueryState<D, F> {}
unsafe impl<D: QueryData, F: QueryFilter> Sync for QueryState<D, F> {}

impl<D: QueryData, F: QueryFilter> QueryState<D, F> {
    pub fn new(world: &mut World) -> Self {
        D::init_columns(world);
        F::init_columns(world);
        Self {
            _marker: PhantomData,
        }
    }

    pub fn iter<'w>(&self, world: &'w World) -> QueryIter<'w, D::ReadOnly, F> {
        let cell = world.as_unsafe_world_cell();
        let ticks = SystemChangeTick {
            last_run: 0,
            this_run: world.change_tick(),
        };
        QueryIter::new(cell, ticks)
    }

    pub fn iter_mut<'w>(&mut self, world: &'w mut World) -> QueryIter<'w, D, F> {
        let ticks = SystemChangeTick {
            last_run: 0,
            this_run: world.change_tick(),
        };
        let cell = world.as_unsafe_world_cell();
        QueryIter::new(cell, ticks)
    }

    pub fn get<'w>(
        &self,
        world: &'w World,
        entity: Entity,
    ) -> Result<<D::ReadOnly as QueryData>::Item<'w>, QueryEntityError> {
        let cell = world.as_unsafe_world_cell();
        let ticks = SystemChangeTick {
            last_run: 0,
            this_run: world.change_tick(),
        };
        unsafe { fetch_entity::<D::ReadOnly, F>(cell, entity, ticks) }
    }

    pub fn get_mut<'w>(
        &mut self,
        world: &'w mut World,
        entity: Entity,
    ) -> Result<D::Item<'w>, QueryEntityError> {
        let ticks = SystemChangeTick {
            last_run: 0,
            this_run: world.change_tick(),
        };
        let cell = world.as_unsafe_world_cell();
        unsafe { fetch_entity::<D, F>(cell, entity, ticks) }
    }

    pub fn single<'w>(
        &self,
        world: &'w World,
    ) -> Result<<D::ReadOnly as QueryData>::Item<'w>, QuerySingleError> {
        let mut it = self.iter(world);
        let Some(first) = it.next() else {
            return Err(QuerySingleError::NoEntities);
        };
        if it.next().is_some() {
            return Err(QuerySingleError::MultipleEntities);
        }
        Ok(first)
    }

    pub fn single_mut<'w>(
        &mut self,
        world: &'w mut World,
    ) -> Result<D::Item<'w>, QuerySingleError> {
        let mut it = self.iter_mut(world);
        let Some(first) = it.next() else {
            return Err(QuerySingleError::NoEntities);
        };
        if it.next().is_some() {
            return Err(QuerySingleError::MultipleEntities);
        }
        Ok(first)
    }
}

#[inline]
unsafe fn fetch_entity_cached<'w, D: QueryData, F: QueryFilter>(
    cell: UnsafeWorldCell<'w>,
    data_cache: D::Cache,
    filter_cache: F::Cache,
    entity: Entity,
    ticks: SystemChangeTick,
) -> Result<D::Item<'w>, QueryEntityError> {
    if !cell.is_alive(entity) {
        return Err(QueryEntityError::NoSuchEntity(entity));
    }
    if !unsafe { F::matches(filter_cache, entity, ticks) } {
        return Err(QueryEntityError::QueryDoesNotMatch(entity));
    }
    unsafe { D::fetch(cell, data_cache, entity, ticks) }
        .ok_or(QueryEntityError::QueryDoesNotMatch(entity))
}

#[inline]
unsafe fn fetch_entity<'w, D: QueryData, F: QueryFilter>(
    cell: UnsafeWorldCell<'w>,
    entity: Entity,
    ticks: SystemChangeTick,
) -> Result<D::Item<'w>, QueryEntityError> {
    let data_cache = unsafe { D::init_cache(cell) };
    let filter_cache = unsafe { F::init_cache(cell) };
    unsafe { fetch_entity_cached::<D, F>(cell, data_cache, filter_cache, entity, ticks) }
}

pub struct QueryIter<'w, D: QueryData, F: QueryFilter> {
    cell: UnsafeWorldCell<'w>,
    data_cache: D::Cache,
    filter_cache: F::Cache,
    candidates: &'w [Entity],
    pos: usize,
    ticks: SystemChangeTick,
    _marker: PhantomData<fn() -> (D, F)>,
}

unsafe impl<'w, D: QueryData, F: QueryFilter> Send for QueryIter<'w, D, F> {}
unsafe impl<'w, D: QueryData, F: QueryFilter> Sync for QueryIter<'w, D, F> {}

impl<'w, D: QueryData, F: QueryFilter> QueryIter<'w, D, F> {
    #[inline]
    fn new(cell: UnsafeWorldCell<'w>, ticks: SystemChangeTick) -> Self {
        let data_cache = unsafe { D::init_cache(cell) };
        let filter_cache = unsafe { F::init_cache(cell) };
        Self::new_cached(cell, data_cache, filter_cache, ticks)
    }

    #[inline]
    fn new_cached(
        cell: UnsafeWorldCell<'w>,
        data_cache: D::Cache,
        filter_cache: F::Cache,
        ticks: SystemChangeTick,
    ) -> Self {
        let cand = pick_shorter(unsafe { D::candidate_entities(cell, data_cache) }, unsafe {
            F::candidate_entities(filter_cache)
        })
        .unwrap_or_else(|| cell.alive_entities());
        Self {
            cell,
            data_cache,
            filter_cache,
            candidates: cand,
            pos: 0,
            ticks,
            _marker: PhantomData,
        }
    }
}

impl<'w, D: QueryData, F: QueryFilter> Iterator for QueryIter<'w, D, F> {
    type Item = D::Item<'w>;

    #[inline]
    fn next(&mut self) -> Option<Self::Item> {
        while self.pos < self.candidates.len() {
            let entity = self.candidates[self.pos];
            self.pos += 1;
            if !self.cell.is_alive(entity) {
                continue;
            }
            if !unsafe { F::matches(self.filter_cache, entity, self.ticks) } {
                continue;
            }
            if let Some(item) = unsafe { D::fetch(self.cell, self.data_cache, entity, self.ticks) }
            {
                return Some(item);
            }
        }
        None
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (0, Some(self.candidates.len().saturating_sub(self.pos)))
    }
}

/// Parametro di sistema principale per interrogare i componenti delle entità.
pub struct Query<'w, 's, D: QueryData, F: QueryFilter = ()> {
    cell: UnsafeWorldCell<'w>,
    data_cache: D::Cache,
    read_cache: <D::ReadOnly as QueryData>::Cache,
    filter_cache: F::Cache,
    ticks: SystemChangeTick,
    _marker: PhantomData<(&'s (), D, F)>,
}

unsafe impl<'w, 's, D: QueryData, F: QueryFilter> Send for Query<'w, 's, D, F> {}
unsafe impl<'w, 's, D: QueryData, F: QueryFilter> Sync for Query<'w, 's, D, F> {}

impl<'w, 's, D: QueryData, F: QueryFilter> SystemParam for Query<'w, 's, D, F> {
    type State = ();
    type Item<'world, 'state> = Query<'world, 'state, D, F>;

    fn init_state(world: &mut World) -> Self::State {
        D::init_columns(world);
        F::init_columns(world);
    }

    #[inline]
    unsafe fn get_param<'world, 'state>(
        _state: &'state mut Self::State,
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let data_cache = unsafe { D::init_cache(world) };
        let read_cache = unsafe { <D::ReadOnly as QueryData>::init_cache(world) };
        let filter_cache = unsafe { F::init_cache(world) };
        Query {
            cell: world,
            data_cache,
            read_cache,
            filter_cache,
            ticks: change_tick,
            _marker: PhantomData,
        }
    }
}

impl<'w, 's, D: QueryData, F: QueryFilter> Query<'w, 's, D, F> {
    #[inline]
    pub fn iter(&self) -> QueryIter<'_, D::ReadOnly, F> {
        QueryIter::new_cached(self.cell, self.read_cache, self.filter_cache, self.ticks)
    }

    #[inline]
    pub fn iter_mut(&mut self) -> QueryIter<'_, D, F> {
        QueryIter::new_cached(self.cell, self.data_cache, self.filter_cache, self.ticks)
    }

    #[inline]
    pub fn par_iter_mut(&mut self) -> QueryIter<'_, D, F> {
        QueryIter::new_cached(self.cell, self.data_cache, self.filter_cache, self.ticks)
    }

    #[inline]
    pub fn get(
        &self,
        entity: Entity,
    ) -> Result<<D::ReadOnly as QueryData>::Item<'_>, QueryEntityError> {
        unsafe {
            fetch_entity_cached::<D::ReadOnly, F>(
                self.cell,
                self.read_cache,
                self.filter_cache,
                entity,
                self.ticks,
            )
        }
    }

    #[inline]
    pub fn get_mut(&mut self, entity: Entity) -> Result<D::Item<'_>, QueryEntityError> {
        unsafe {
            fetch_entity_cached::<D, F>(
                self.cell,
                self.data_cache,
                self.filter_cache,
                entity,
                self.ticks,
            )
        }
    }

    #[inline]
    pub fn single(&self) -> Result<<D::ReadOnly as QueryData>::Item<'_>, QuerySingleError> {
        let mut it = self.iter();
        let Some(first) = it.next() else {
            return Err(QuerySingleError::NoEntities);
        };
        if it.next().is_some() {
            return Err(QuerySingleError::MultipleEntities);
        }
        Ok(first)
    }

    #[inline]
    pub fn single_mut(&mut self) -> Result<D::Item<'_>, QuerySingleError> {
        let mut it = self.iter_mut();
        let Some(first) = it.next() else {
            return Err(QuerySingleError::NoEntities);
        };
        if it.next().is_some() {
            return Err(QuerySingleError::MultipleEntities);
        }
        Ok(first)
    }

    #[inline]
    pub fn contains(&self, entity: Entity) -> bool {
        self.get(entity).is_ok()
    }

    #[inline]
    pub fn is_empty(&self) -> bool {
        self.iter().next().is_none()
    }

    #[inline]
    pub fn reborrow(&mut self) -> Query<'_, '_, D, F> {
        Query {
            cell: self.cell,
            data_cache: self.data_cache,
            read_cache: self.read_cache,
            filter_cache: self.filter_cache,
            ticks: self.ticks,
            _marker: PhantomData,
        }
    }

    #[inline]
    pub fn as_readonly(&self) -> Query<'_, '_, D::ReadOnly, F>
    where
        D::ReadOnly: QueryData,
    {
        let ro_read_cache =
            unsafe { <<D::ReadOnly as QueryData>::ReadOnly as QueryData>::init_cache(self.cell) };
        Query {
            cell: self.cell,
            data_cache: self.read_cache,
            read_cache: ro_read_cache,
            filter_cache: self.filter_cache,
            ticks: self.ticks,
            _marker: PhantomData,
        }
    }
}

impl<'a, 'w, 's, D: QueryData, F: QueryFilter> IntoIterator for &'a Query<'w, 's, D, F> {
    type Item = <D::ReadOnly as QueryData>::Item<'a>;
    type IntoIter = QueryIter<'a, D::ReadOnly, F>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter()
    }
}

impl<'a, 'w, 's, D: QueryData, F: QueryFilter> IntoIterator for &'a mut Query<'w, 's, D, F> {
    type Item = D::Item<'a>;
    type IntoIter = QueryIter<'a, D, F>;

    #[inline]
    fn into_iter(self) -> Self::IntoIter {
        self.iter_mut()
    }
}

impl<'w, 's, F: QueryFilter> Query<'w, 's, &Children, F> {
    /// Visita in ampiezza tutti i discendenti di `root` nell'albero `Children`.
    pub fn iter_descendants(&self, root: Entity) -> std::vec::IntoIter<Entity> {
        let mut out = Vec::new();
        if let Ok(children) = self.get(root) {
            out.extend(children.iter());
        }
        let mut cursor = 0;
        while cursor < out.len() {
            let cur = out[cursor];
            cursor += 1;
            if let Ok(children) = self.get(cur) {
                out.extend(children.iter());
            }
        }
        out.into_iter()
    }
}

impl<'w, 's, F: QueryFilter> Query<'w, 's, &ChildOf, F> {
    /// Risale tutti gli antenati di `entity` lungo `ChildOf`.
    pub fn iter_ancestors(&self, mut entity: Entity) -> std::vec::IntoIter<Entity> {
        let mut out = Vec::new();
        while let Ok(parent) = self.get(entity) {
            let p = parent.parent();
            if out.contains(&p) {
                break;
            }
            out.push(p);
            entity = p;
        }
        out.into_iter()
    }
}
