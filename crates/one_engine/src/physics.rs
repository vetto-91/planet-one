//! Motore fisico 3D custom di OneEngine basato su geometria `parry3d 0.31`:
//! - `Collider` (`cuboid`, `sphere`, `cylinder`, `capsule`, `convex_hull`, `compound`, `heightfield`, `trimesh`)
//! - Broad-phase QBVH (`parry3d::partitioning::Qbvh`) + raycast, shapecast e intersezioni (`SpatialQuery`)
//! - Character controller cinematico multi-piano con depenetrazione Gauss-Seidel (`MoveAndSlide`)
//! - Interpolazione visiva fluida fra `FixedUpdate` (64 Hz) e frame-rate variabile (`TransformInterpolation`)
//! - Ray-picking triangolare preciso sulle mesh (`MeshRayCast`, editor F4).

use crate::asset::Assets;
use crate::ecs::storage::Entity;
use crate::ecs::{
    App, Component, Plugin, Query, Res, SystemChangeTick, SystemParam, UnsafeWorldCell, With,
    Without, World,
};
use crate::gizmos::GizmoConfigGroup;
use crate::math::{Dir3, Quat, Vec3};
use crate::mesh::{Mesh, Mesh3d, VertexAttributeValues};
use crate::time::{Fixed, Time};
use crate::transform::{GlobalTransform, InheritedVisibility, Transform};
use hashbrown::HashSet;
use one_engine_macros::SystemParam;
use parry3d::bounding_volume::{Aabb, BoundingVolume};
use parry3d::math::Pose3;
use parry3d::partitioning::{Bvh, BvhBuildStrategy};
use parry3d::query::{
    ContactManifold, DefaultQueryDispatcher, PersistentQueryDispatcher, Ray, ShapeCastOptions,
    intersection_test,
};
use parry3d::shape::SharedShape;
use parry3d::utils::Array2;
use std::time::Duration;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum RigidBody {
    #[default]
    Dynamic,
    Static,
    Kinematic,
}
impl Component for RigidBody {
    #[inline]
    fn on_insert(world: &mut World, entity: Entity) {
        if !world.contains_component::<Transform>(entity) {
            world.insert_component(entity, Transform::IDENTITY);
        }
        if !world.contains_component::<GlobalTransform>(entity) {
            let t = world
                .get::<Transform>(entity)
                .copied()
                .unwrap_or(Transform::IDENTITY);
            world.insert_component(entity, GlobalTransform::from(t));
        }
    }
}

impl RigidBody {
    #[inline]
    pub fn is_static(&self) -> bool {
        matches!(self, Self::Static)
    }

    #[inline]
    pub fn is_dynamic(&self) -> bool {
        matches!(self, Self::Dynamic)
    }

    #[inline]
    pub fn is_kinematic(&self) -> bool {
        matches!(self, Self::Kinematic)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColliderAabb {
    pub min: Vec3,
    pub max: Vec3,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct ColliderDisabled;
impl Component for ColliderDisabled {}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LinearVelocity(pub Vec3);
impl Component for LinearVelocity {}

impl LinearVelocity {
    pub const ZERO: Self = Self(Vec3::ZERO);
}

impl std::ops::Deref for LinearVelocity {
    type Target = Vec3;
    #[inline]
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for LinearVelocity {
    #[inline]
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct AngularVelocity(pub Vec3);
impl Component for AngularVelocity {}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LockedAxes(u8);
impl Component for LockedAxes {}

impl LockedAxes {
    pub const ROTATION_LOCKED: Self = Self(0b111);
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CustomPositionIntegration;
impl Component for CustomPositionIntegration {}

#[derive(Clone, Copy, Debug, Default)]
pub struct TransformInterpolation;
impl Component for TransformInterpolation {}

#[derive(Clone, Copy, Debug)]
struct InterpTrack {
    prev_pos: Vec3,
    prev_rot: Quat,
    fixed_pos: Vec3,
    fixed_rot: Quat,
    rendered_pos: Vec3,
    rendered_rot: Quat,
    initialized: bool,
}
impl Component for InterpTrack {}

#[derive(Clone, Copy, Debug, Default)]
pub struct DebugRender {
    pub enabled: bool,
}
impl Component for DebugRender {}

impl DebugRender {
    pub const fn none() -> Self {
        Self { enabled: false }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsGizmos;
impl GizmoConfigGroup for PhysicsGizmos {}

#[inline]
fn to_pose(pos: Vec3, rot: Quat) -> Pose3 {
    Pose3::from_parts(pos, rot.normalize())
}

/// Forma di collisione 3D supportata da `parry3d`.
#[derive(Clone)]
pub struct Collider {
    shape: SharedShape,
}

impl Component for Collider {
    #[inline]
    fn on_insert(world: &mut World, entity: Entity) {
        if !world.contains_component::<Transform>(entity) {
            world.insert_component(entity, Transform::IDENTITY);
        }
        if !world.contains_component::<GlobalTransform>(entity) {
            let t = world
                .get::<Transform>(entity)
                .copied()
                .unwrap_or(Transform::IDENTITY);
            world.insert_component(entity, GlobalTransform::from(t));
        }
    }
}

impl std::fmt::Debug for Collider {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Collider(..)")
    }
}

impl Collider {
    #[inline]
    pub fn shape(&self) -> &SharedShape {
        &self.shape
    }

    /// Parallelepipedo con lati interi `(x_length, y_length, z_length)`.
    pub fn cuboid(x_length: f32, y_length: f32, z_length: f32) -> Self {
        Self {
            shape: SharedShape::cuboid(
                (x_length * 0.5).max(1e-4),
                (y_length * 0.5).max(1e-4),
                (z_length * 0.5).max(1e-4),
            ),
        }
    }

    pub fn sphere(radius: f32) -> Self {
        Self {
            shape: SharedShape::ball(radius.max(1e-4)),
        }
    }

    /// Cilindro verticale con `radius` e altezza totale `height`.
    pub fn cylinder(radius: f32, height: f32) -> Self {
        Self {
            shape: SharedShape::cylinder((height * 0.5).max(1e-4), radius.max(1e-4)),
        }
    }

    /// Capsula verticale Y con `radius` e lunghezza del segmento centrale `length`.
    pub fn capsule(radius: f32, length: f32) -> Self {
        Self {
            shape: SharedShape::capsule_y((length * 0.5).max(0.0), radius.max(1e-4)),
        }
    }

    pub fn convex_hull(points: &[Vec3]) -> Option<Self> {
        if points.len() < 4 {
            return None;
        }
        SharedShape::convex_hull(points).map(|shape| Self { shape })
    }

    pub fn compound(shapes: Vec<(Vec3, Quat, Collider)>) -> Self {
        let parts: Vec<(Pose3, SharedShape)> = shapes
            .into_iter()
            .map(|(pos, rot, col)| (to_pose(pos, rot), col.shape))
            .collect();
        Self {
            shape: SharedShape::compound(parts),
        }
    }

    /// Campo di quote `heights[x][z]` su un rettangolo XZ di dimensioni `scale`.
    pub fn heightfield(heights: Vec<Vec<f32>>, scale: Vec3) -> Self {
        let nx = heights.len();
        let nz = heights.first().map_or(0, Vec::len);
        let data: Vec<f32> = heights.into_iter().flatten().collect();
        assert_eq!(
            data.len(),
            nx * nz,
            "ogni riga di heights deve avere la stessa lunghezza"
        );
        // `Array2` in parry3d è column-major (`i + j * nrows`) dove `i` è lungo Z e `j` è lungo X:
        // con `nrows = nz` e `ncols = nx`, `data[z + x * nz]` coincide esattamente con `heights[x][z]`.
        let arr = Array2::new(nz, nx, data);
        Self {
            shape: SharedShape::heightfield_with_flags(
                arr,
                scale,
                parry3d::shape::HeightFieldFlags::FIX_INTERNAL_EDGES,
            ),
        }
    }

    pub fn trimesh(vertices: Vec<Vec3>, indices: Vec<[u32; 3]>) -> Option<Self> {
        SharedShape::trimesh(vertices, indices)
            .ok()
            .map(|shape| Self { shape })
    }

    pub fn trimesh_from_mesh(mesh: &Mesh) -> Option<Self> {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        let verts: Vec<Vec3> = pos.iter().map(|&p| Vec3::from_array(p)).collect();
        let tris: Vec<[u32; 3]> = match mesh.indices() {
            Some(idx) => {
                let raw = idx.to_u32_vec();
                raw.as_chunks::<3>().0.to_vec()
            }
            None => (0..verts.len() as u32 / 3)
                .map(|t| [t * 3, t * 3 + 1, t * 3 + 2])
                .collect(),
        };
        Self::trimesh(verts, tris)
    }

    #[inline]
    pub(crate) fn raw_aabb(&self, pos: Vec3, rot: Quat) -> Aabb {
        self.shape.compute_aabb(&to_pose(pos, rot))
    }

    #[inline]
    pub fn aabb(&self, pos: Vec3, rot: Quat, prediction_distance: f32) -> ColliderAabb {
        let raw = self.raw_aabb(pos, rot);
        let pad = Vec3::splat(prediction_distance);
        ColliderAabb {
            min: raw.mins - pad,
            max: raw.maxs + pad,
        }
    }

    pub fn cast_ray(
        &self,
        pos: Vec3,
        rot: Quat,
        ray_origin: Vec3,
        ray_dir: Vec3,
        max_distance: f32,
        solid: bool,
    ) -> Option<(f32, Vec3)> {
        let dir = ray_dir.try_normalize()?;
        let ray = Ray::new(ray_origin, dir);
        let hit =
            self.shape
                .cast_ray_and_get_normal(&to_pose(pos, rot), &ray, max_distance, solid)?;
        Some((hit.time_of_impact, hit.normal))
    }
}

// --- Filtro e risultati di SpatialQuery ---

#[derive(Clone, Debug, Default)]
pub struct SpatialQueryFilter {
    pub excluded_entities: HashSet<Entity>,
}

impl SpatialQueryFilter {
    pub fn from_excluded_entities(entities: impl IntoIterator<Item = Entity>) -> Self {
        Self {
            excluded_entities: entities.into_iter().collect(),
        }
    }

    pub fn with_excluded_entities(mut self, entities: impl IntoIterator<Item = Entity>) -> Self {
        self.excluded_entities.extend(entities);
        self
    }

    #[inline]
    pub fn test(&self, entity: Entity) -> bool {
        !self.excluded_entities.contains(&entity)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHitData {
    pub entity: Entity,
    pub distance: f32,
    pub normal: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeCastConfig {
    pub max_distance: f32,
    pub target_distance: f32,
    pub compute_contact_on_penetration: bool,
    pub ignore_origin_penetration: bool,
}

impl ShapeCastConfig {
    pub const DEFAULT: Self = Self {
        max_distance: f32::MAX,
        target_distance: 0.0,
        compute_contact_on_penetration: true,
        ignore_origin_penetration: false,
    };

    pub const fn from_max_distance(max_distance: f32) -> Self {
        Self {
            max_distance,
            ..Self::DEFAULT
        }
    }
}

impl Default for ShapeCastConfig {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeHitData {
    pub entity: Entity,
    pub distance: f32,
    pub point1: Vec3,
    pub point2: Vec3,
    pub normal1: Vec3,
    pub normal2: Vec3,
}

// --- Broad-phase BVH condivisa (Static BVH + Dynamic List) per SpatialQuery e MoveAndSlide ---

#[derive(Default)]
struct SharedBvhInner {
    initialized: bool,
    membership_stamp: (u64, u64, u64, (u64, u64), (u64, u64)),
    col_writes: u64,
    gt_writes: u64,
    tr_writes: u64,
    no_gt_count: usize,
    last_sync_tick: u32,
    static_entities: Vec<Entity>,
    static_pose_hashes: Vec<u64>,
    static_bvh: Bvh,
    dyn_entities: Vec<Entity>,
    dyn_items: Vec<(Entity, Aabb)>,
}

#[derive(Clone, Default)]
struct SharedSpatialBvh(std::sync::Arc<std::sync::Mutex<SharedBvhInner>>);
impl crate::ecs::Resource for SharedSpatialBvh {}

type ColliderQueryItem = (
    Entity,
    &'static Collider,
    Option<&'static GlobalTransform>,
    Option<&'static Transform>,
    Option<&'static RigidBody>,
    Option<&'static LinearVelocity>,
);

pub struct SpatialQuery<'w, 's> {
    cell: UnsafeWorldCell<'w>,
    world_tick: u32,
    colliders: Query<'w, 's, ColliderQueryItem, Without<ColliderDisabled>>,
    shared: SharedSpatialBvh,
}

impl<'w, 's> SystemParam for SpatialQuery<'w, 's> {
    type State = <Query<'static, 'static, ColliderQueryItem, Without<ColliderDisabled>> as SystemParam>::State;
    type Item<'world, 'state> = SpatialQuery<'world, 'state>;

    fn init_state(world: &mut World) -> Self::State {
        if !world.contains_resource::<SharedSpatialBvh>() {
            world.insert_resource(SharedSpatialBvh::default());
        }
        <Query<'static, 'static, ColliderQueryItem, Without<ColliderDisabled>> as SystemParam>::init_state(world)
    }

    unsafe fn get_param<'world, 'state>(
        state: &'state mut Self::State,
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        let colliders = unsafe {
            <Query<'static, 'static, ColliderQueryItem, Without<ColliderDisabled>> as SystemParam>::get_param(
                state,
                world,
                change_tick,
            )
        };
        let shared = unsafe { world.world() }
            .get_resource::<SharedSpatialBvh>()
            .cloned()
            .unwrap_or_default();
        SpatialQuery {
            cell: world,
            world_tick: change_tick.this_run,
            colliders,
            shared,
        }
    }
}

#[inline]
fn extract_pose(gt: Option<&GlobalTransform>, tr: Option<&Transform>) -> (Vec3, Quat, Vec3) {
    if let Some(g) = gt {
        let (scale, rot, pos) = g.to_scale_rotation_translation();
        (pos, rot, scale)
    } else if let Some(t) = tr {
        (t.translation, t.rotation, t.scale)
    } else {
        (Vec3::ZERO, Quat::IDENTITY, Vec3::ONE)
    }
}

#[inline]
fn hash_pose_bits(entity: Entity, gt: Option<&GlobalTransform>, tr: Option<&Transform>) -> u64 {
    let mut h = entity.to_bits().wrapping_mul(0x9E37_79B9_7F4A_7C15);
    if let Some(g) = gt {
        let cols = g.0.to_cols_array();
        for f in cols {
            h = (h ^ (f.to_bits() as u64)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        }
    } else if let Some(t) = tr {
        for f in [
            t.translation.x,
            t.translation.y,
            t.translation.z,
            t.rotation.x,
            t.rotation.y,
            t.rotation.z,
            t.rotation.w,
        ] {
            h = (h ^ (f.to_bits() as u64)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        }
    }
    h
}

#[inline]
fn aabbs_overlap(a: &Aabb, b: &Aabb) -> bool {
    a.mins.x <= b.maxs.x
        && a.maxs.x >= b.mins.x
        && a.mins.y <= b.maxs.y
        && a.maxs.y >= b.mins.y
        && a.mins.z <= b.maxs.z
        && a.maxs.z >= b.mins.z
}

impl<'w, 's> SpatialQuery<'w, 's> {
    fn sync_and_collect_candidates(&self, query_aabb: &Aabb, out: &mut Vec<Entity>) {
        let mut inner = self.shared.0.lock().unwrap();

        let (col_col, dis_col, gt_col, tr_col, rb_col, lv_col) = unsafe {
            (
                self.cell.column::<Collider>(),
                self.cell.column::<ColliderDisabled>(),
                self.cell.column::<GlobalTransform>(),
                self.cell.column::<Transform>(),
                self.cell.column::<RigidBody>(),
                self.cell.column::<LinearVelocity>(),
            )
        };

        let col_epoch = col_col.map_or(0, |c| c.structural_epoch());
        let col_writes = col_col.map_or(0, |c| c.write_count());
        let dis_epoch = dis_col.map_or(0, |c| c.structural_epoch());
        let gt_epoch = gt_col.map_or(0, |c| c.structural_epoch());
        let gt_writes = gt_col.map_or(0, |c| c.write_count());
        let tr_writes = tr_col.map_or(0, |c| c.write_count());
        let rb_stamp = rb_col.map_or((0, 0), |c| c.stamp());
        let lv_stamp = lv_col.map_or((0, 0), |c| c.stamp());
        let membership_stamp = (col_epoch, dis_epoch, gt_epoch, rb_stamp, lv_stamp);

        // Fast-path 1 (`O(1)`): nessun collider o posa effettiva è cambiato dall'ultima sincronizzazione.
        let unchanged = inner.initialized
            && inner.membership_stamp == membership_stamp
            && inner.col_writes == col_writes
            && inner.gt_writes == gt_writes
            && (inner.no_gt_count == 0 || inner.tr_writes == tr_writes);

        if !unchanged {
            // Fast-path 2: stessa appartenenza statica/dinamica e stesse forme, ma alcune pose sono cambiate
            // (es. una volta per frame dopo `propagate_transforms` sui personaggi in movimento).
            let mut did_incremental = false;
            if inner.initialized
                && inner.membership_stamp == membership_stamp
                && inner.col_writes == col_writes
                && let Some(cc) = col_col
            {
                let mut static_moved = false;
                for (idx, &e) in inner.static_entities.iter().enumerate() {
                    let (gt_ref, maybe_dirty) = if let Some(gc) = gt_col
                        && let Some(gd) = gc.dense_index(e)
                    {
                        (
                            Some(gc.value_at(gd)),
                            gc.changed_at(gd) >= inner.last_sync_tick,
                        )
                    } else if let Some(tc) = tr_col
                        && let Some(td) = tc.dense_index(e)
                    {
                        (None, tc.changed_at(td) >= inner.last_sync_tick)
                    } else {
                        (None, false)
                    };
                    if maybe_dirty {
                        let tr_ref = tr_col.and_then(|tc| tc.get(e).map(|(v, _, _)| v));
                        if hash_pose_bits(e, gt_ref, tr_ref) != inner.static_pose_hashes[idx] {
                            static_moved = true;
                            break;
                        }
                    }
                }

                if !static_moved {
                    let dyn_ents = std::mem::take(&mut inner.dyn_entities);
                    inner.dyn_items.clear();
                    for &e in &dyn_ents {
                        if let Some((col, _, _)) = cc.get(e) {
                            let gt_ref = gt_col.and_then(|gc| gc.get(e).map(|(v, _, _)| v));
                            let tr_ref = tr_col.and_then(|tc| tc.get(e).map(|(v, _, _)| v));
                            let (pos, rot, _) = extract_pose(gt_ref, tr_ref);
                            inner.dyn_items.push((e, col.raw_aabb(pos, rot)));
                        }
                    }
                    inner.dyn_entities = dyn_ents;
                    inner.gt_writes = gt_writes;
                    inner.tr_writes = tr_writes;
                    inner.last_sync_tick = self.world_tick;
                    did_incremental = true;
                }
            }

            if !did_incremental {
                let est = col_col.map_or(0, |c| c.len());
                let mut static_aabbs = Vec::with_capacity(est);
                let SharedBvhInner {
                    ref mut static_entities,
                    ref mut static_pose_hashes,
                    ref mut static_bvh,
                    ref mut dyn_entities,
                    ref mut dyn_items,
                    ..
                } = *inner;
                static_entities.clear();
                static_pose_hashes.clear();
                dyn_entities.clear();
                dyn_items.clear();
                let mut no_gt = 0usize;

                for (e, col, gt, tr, rb, lv) in &self.colliders {
                    if gt.is_none() {
                        no_gt += 1;
                    }
                    let is_dyn = lv.is_some()
                        || matches!(rb, Some(RigidBody::Kinematic | RigidBody::Dynamic));
                    let (pos, rot, _) = extract_pose(gt, tr);
                    if is_dyn {
                        dyn_entities.push(e);
                        dyn_items.push((e, col.raw_aabb(pos, rot)));
                    } else {
                        static_entities.push(e);
                        static_pose_hashes.push(hash_pose_bits(e, gt, tr));
                        static_aabbs.push(col.raw_aabb(pos, rot));
                    }
                }

                *static_bvh = if static_aabbs.is_empty() {
                    Bvh::new()
                } else {
                    Bvh::from_leaves(BvhBuildStrategy::Binned, &static_aabbs)
                };
                inner.initialized = true;
                inner.membership_stamp = membership_stamp;
                inner.col_writes = col_writes;
                inner.gt_writes = gt_writes;
                inner.tr_writes = tr_writes;
                inner.no_gt_count = no_gt;
                inner.last_sync_tick = self.world_tick;
            }
        }

        out.clear();
        for leaf_idx in inner.static_bvh.intersect_aabb(query_aabb) {
            if let Some(&e) = inner.static_entities.get(leaf_idx as usize) {
                out.push(e);
            }
        }
        for &(e, ref box_aabb) in &inner.dyn_items {
            if aabbs_overlap(query_aabb, box_aabb) {
                out.push(e);
            }
        }
    }

    pub fn cast_ray(
        &self,
        origin: Vec3,
        direction: Dir3,
        max_distance: f32,
        solid: bool,
        filter: &SpatialQueryFilter,
    ) -> Option<RayHitData> {
        self.cast_ray_predicate(origin, direction, max_distance, solid, filter, &|_| true)
    }

    pub fn cast_ray_predicate(
        &self,
        origin: Vec3,
        direction: Dir3,
        max_distance: f32,
        solid: bool,
        filter: &SpatialQueryFilter,
        predicate: &dyn Fn(Entity) -> bool,
    ) -> Option<RayHitData> {
        if max_distance <= 0.0 {
            return None;
        }
        let dir = *direction;
        let ray = Ray::new(origin, dir);

        let end = origin + dir * max_distance;
        let ray_aabb = Aabb::new(
            origin.min(end) - Vec3::splat(0.05),
            origin.max(end) + Vec3::splat(0.05),
        );

        let mut candidates = Vec::with_capacity(32);
        self.sync_and_collect_candidates(&ray_aabb, &mut candidates);

        let mut best: Option<RayHitData> = None;
        let mut current_max = max_distance;

        for entity in candidates {
            if !filter.test(entity) || !predicate(entity) {
                continue;
            }
            let Ok((_, col, gt, tr, _, _)) = self.colliders.get(entity) else {
                continue;
            };
            let (pos, rot, _) = extract_pose(gt, tr);
            let pose = to_pose(pos, rot);
            if let Some(hit) = col
                .shape
                .cast_ray_and_get_normal(&pose, &ray, current_max, solid)
                && hit.time_of_impact <= current_max
            {
                current_max = hit.time_of_impact;
                best = Some(RayHitData {
                    entity,
                    distance: hit.time_of_impact,
                    normal: hit.normal,
                });
            }
        }
        best
    }

    pub fn cast_shape(
        &self,
        shape: &Collider,
        shape_position: Vec3,
        shape_rotation: Quat,
        direction: Dir3,
        config: &ShapeCastConfig,
        filter: &SpatialQueryFilter,
    ) -> Option<ShapeHitData> {
        self.cast_shape_predicate(
            shape,
            shape_position,
            shape_rotation,
            direction,
            config,
            filter,
            &|_| true,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn cast_shape_predicate(
        &self,
        shape: &Collider,
        shape_position: Vec3,
        shape_rotation: Quat,
        direction: Dir3,
        config: &ShapeCastConfig,
        filter: &SpatialQueryFilter,
        predicate: &dyn Fn(Entity) -> bool,
    ) -> Option<ShapeHitData> {
        let dir = *direction;
        let shape_rot = shape_rotation.normalize();
        let pose1 = to_pose(shape_position, shape_rot);
        let start_aabb = shape.shape.compute_aabb(&pose1);
        let sweep_delta = dir * config.max_distance.min(10_000.0);
        let end_aabb = Aabb::new(start_aabb.mins + sweep_delta, start_aabb.maxs + sweep_delta);
        let pad = Vec3::splat(config.target_distance + 0.05);
        let swept_aabb = Aabb::new(
            start_aabb.mins.min(end_aabb.mins) - pad,
            start_aabb.maxs.max(end_aabb.maxs) + pad,
        );

        let mut candidates = Vec::with_capacity(32);
        self.sync_and_collect_candidates(&swept_aabb, &mut candidates);

        let dispatcher = DefaultQueryDispatcher;
        let mut best: Option<ShapeHitData> = None;
        let mut current_max = config.max_distance;

        for entity in candidates {
            if !filter.test(entity) || !predicate(entity) {
                continue;
            }
            let Ok((_, col2, gt, tr, _, _)) = self.colliders.get(entity) else {
                continue;
            };
            let (pos2, rot2, _) = extract_pose(gt, tr);
            let rot2 = rot2.normalize();
            let pose2 = to_pose(pos2, rot2);

            let opts = ShapeCastOptions {
                max_time_of_impact: current_max,
                target_distance: config.target_distance,
                stop_at_penetration: !config.ignore_origin_penetration,
                compute_impact_geometry_on_penetration: config.compute_contact_on_penetration,
            };

            if let Ok(Some(hit)) = parry3d::query::cast_shapes(
                &pose1,
                dir,
                shape.shape.as_ref(),
                &pose2,
                Vec3::ZERO,
                col2.shape.as_ref(),
                opts,
            ) && hit.time_of_impact <= current_max
            {
                let _ = &dispatcher;
                let world_pt_cast =
                    shape_position + dir * hit.time_of_impact + shape_rot * hit.witness1;
                let world_pt_target = pos2 + rot2 * hit.witness2;
                let mut world_n_target = (rot2 * hit.normal2).normalize_or_zero();
                let world_n_cast = (shape_rot * hit.normal1).normalize_or_zero();
                if world_n_target.length_squared() < 0.25 {
                    world_n_target = -world_n_cast;
                }
                if config.ignore_origin_penetration
                    && hit.time_of_impact == 0.0
                    && dir.dot(world_n_target) >= -1e-3
                {
                    continue;
                }
                current_max = hit.time_of_impact;
                best = Some(ShapeHitData {
                    entity,
                    distance: hit.time_of_impact,
                    point1: world_pt_target,
                    point2: world_pt_cast,
                    normal1: world_n_target,
                    normal2: world_n_cast,
                });
            }
        }
        best
    }

    pub fn shape_intersections(
        &self,
        shape: &Collider,
        shape_position: Vec3,
        shape_rotation: Quat,
        filter: &SpatialQueryFilter,
    ) -> Vec<Entity> {
        let pose1 = to_pose(shape_position, shape_rotation);
        let aabb = shape.shape.compute_aabb(&pose1).loosened(0.02);

        let mut candidates = Vec::with_capacity(32);
        self.sync_and_collect_candidates(&aabb, &mut candidates);

        let mut out = Vec::new();
        for entity in candidates {
            if !filter.test(entity) {
                continue;
            }
            let Ok((_, col2, gt, tr, _, _)) = self.colliders.get(entity) else {
                continue;
            };
            let (pos2, rot2, _) = extract_pose(gt, tr);
            let pose2 = to_pose(pos2, rot2);
            if intersection_test(&pose1, shape.shape.as_ref(), &pose2, col2.shape.as_ref())
                .is_ok_and(|si| si.intersecting)
            {
                out.push(entity);
            }
        }
        out
    }

    pub fn aabb_intersections_with_aabb(&self, aabb: Aabb) -> Vec<Entity> {
        let mut candidates = Vec::with_capacity(32);
        self.sync_and_collect_candidates(&aabb, &mut candidates);
        candidates
    }
}

// --- Character Controller MoveAndSlide ---

#[derive(Clone, Debug)]
pub struct MoveAndSlideConfig {
    pub move_and_slide_iterations: usize,
    pub depenetration_iterations: usize,
    pub skin_width: f32,
    pub max_depenetration_error: f32,
    pub penetration_rejection_threshold: f32,
    pub plane_similarity_dot_threshold: f32,
    pub max_planes: usize,
    pub planes: Vec<Dir3>,
}

impl Default for MoveAndSlideConfig {
    fn default() -> Self {
        Self {
            move_and_slide_iterations: 4,
            depenetration_iterations: 4,
            skin_width: 0.0015,
            max_depenetration_error: 0.001,
            penetration_rejection_threshold: 1.5,
            plane_similarity_dot_threshold: 0.99,
            max_planes: 8,
            planes: Vec::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MoveAndSlideOutput {
    pub position: Vec3,
    pub projected_velocity: Vec3,
}

#[derive(Debug, PartialEq)]
pub struct MoveAndSlideHitData<'a> {
    pub entity: Entity,
    pub distance: f32,
    pub point: Vec3,
    pub normal: &'a mut Dir3,
    pub position: &'a mut Vec3,
    pub velocity: &'a mut Vec3,
    pub collision_distance: f32,
}

impl<'a> MoveAndSlideHitData<'a> {
    #[inline]
    pub fn intersects(&self) -> bool {
        self.distance <= 1e-4
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MoveAndSlideHitResponse {
    Accept,
    Ignore,
    Abort,
}

#[derive(SystemParam)]
pub struct MoveAndSlide<'w, 's> {
    pub spatial: SpatialQuery<'w, 's>,
}

impl<'w, 's> MoveAndSlide<'w, 's> {
    #[allow(clippy::too_many_arguments)]
    pub fn move_and_slide(
        &self,
        shape: &Collider,
        shape_position: Vec3,
        shape_rotation: Quat,
        mut velocity: Vec3,
        delta_time: Duration,
        config: &MoveAndSlideConfig,
        filter: &SpatialQueryFilter,
        mut on_hit: impl FnMut(MoveAndSlideHitData<'_>) -> MoveAndSlideHitResponse,
    ) -> MoveAndSlideOutput {
        let mut position = shape_position;
        let mut time_left = delta_time.as_secs_f32();
        let skin = config.skin_width;

        position += self.depenetrate(shape, position, shape_rotation, config, filter);

        let initial_velocity = velocity;
        let mut planes: Vec<Dir3> = config.planes.clone();

        for _ in 0..config.move_and_slide_iterations {
            let sweep = velocity * time_left;
            let Ok((vel_dir, dist)) = Dir3::new_and_length(sweep) else {
                break;
            };
            if dist < 1e-4 {
                break;
            }

            let cast_dist = dist + skin;
            let Some(shape_hit) = self.spatial.cast_shape(
                shape,
                position,
                shape_rotation,
                vel_dir,
                &ShapeCastConfig {
                    max_distance: cast_dist,
                    ignore_origin_penetration: true,
                    ..ShapeCastConfig::DEFAULT
                },
                filter,
            ) else {
                position += sweep;
                break;
            };

            let safe_dist = (shape_hit.distance - skin).clamp(0.0, dist);

            time_left -= time_left * (safe_dist / dist).clamp(0.0, 1.0);
            position += *vel_dir * safe_dist;

            let mut first_normal =
                Dir3::new(shape_hit.normal1).unwrap_or_else(|_| Dir3::new_unchecked(-*vel_dir));

            let response = on_hit(MoveAndSlideHitData {
                entity: shape_hit.entity,
                distance: safe_dist,
                point: shape_hit.point2,
                normal: &mut first_normal,
                position: &mut position,
                velocity: &mut velocity,
                collision_distance: shape_hit.distance,
            });

            match response {
                MoveAndSlideHitResponse::Accept => {
                    let mut merged = false;
                    for existing in &mut planes {
                        if first_normal.dot(**existing) >= config.plane_similarity_dot_threshold {
                            if first_normal.dot(velocity) < existing.dot(velocity) {
                                *existing = first_normal;
                            }
                            merged = true;
                            break;
                        }
                    }
                    if !merged && planes.len() < config.max_planes {
                        planes.push(first_normal);
                    }
                }
                MoveAndSlideHitResponse::Ignore => {}
                MoveAndSlideHitResponse::Abort => break,
            }

            let mut aborted = false;
            self.collect_near_contacts(
                shape,
                position,
                shape_rotation,
                skin * 1.5,
                filter,
                |hit_entity, contact_pt, mut normal| {
                    if normal.dot(velocity) >= -1e-4 {
                        return true;
                    }
                    for existing in &mut planes {
                        if normal.dot(**existing) >= config.plane_similarity_dot_threshold {
                            if normal.dot(velocity) < existing.dot(velocity) {
                                *existing = normal;
                            }
                            return true;
                        }
                    }
                    if planes.len() >= config.max_planes {
                        return false;
                    }
                    let resp = on_hit(MoveAndSlideHitData {
                        entity: hit_entity,
                        distance: 0.0,
                        point: contact_pt,
                        normal: &mut normal,
                        position: &mut position,
                        velocity: &mut velocity,
                        collision_distance: 0.0,
                    });
                    match resp {
                        MoveAndSlideHitResponse::Accept => {
                            planes.push(normal);
                            true
                        }
                        MoveAndSlideHitResponse::Ignore => true,
                        MoveAndSlideHitResponse::Abort => {
                            aborted = true;
                            false
                        }
                    }
                },
            );

            velocity = Self::project_velocity(initial_velocity, &planes);
            if aborted {
                break;
            }
        }

        position += self.depenetrate(shape, position, shape_rotation, config, filter);

        MoveAndSlideOutput {
            position,
            projected_velocity: velocity,
        }
    }

    /// Proiezione multi-piano della velocità (1 piano, piega 2 piani `n1 × n2`, blocco angolo ≥ 3 piani).
    pub fn project_velocity(mut vel: Vec3, planes: &[Dir3]) -> Vec3 {
        let initial = vel;
        for (i, n1) in planes.iter().enumerate() {
            let d = vel.dot(**n1);
            if d >= 0.0 {
                continue;
            }
            vel -= **n1 * d;

            // Verifica se la velocità proiettata entra in un altro piano già visitato o presente.
            for (j, n2) in planes.iter().enumerate() {
                if i == j || vel.dot(**n2) >= -1e-4 {
                    continue;
                }
                let crease = (**n1).cross(**n2);
                if let Some(crease_dir) = crease.try_normalize() {
                    vel = crease_dir * initial.dot(crease_dir);
                    if planes
                        .iter()
                        .enumerate()
                        .any(|(k, n3)| k != i && k != j && vel.dot(**n3) < -1e-4)
                    {
                        return Vec3::ZERO;
                    }
                } else {
                    return Vec3::ZERO;
                }
            }
        }
        vel
    }

    fn depenetrate(
        &self,
        shape: &Collider,
        pos: Vec3,
        rot: Quat,
        config: &MoveAndSlideConfig,
        filter: &SpatialQueryFilter,
    ) -> Vec3 {
        if config.depenetration_iterations == 0 {
            return Vec3::ZERO;
        }
        let mut planes: Vec<(Dir3, f32)> = Vec::new();
        self.collect_penetrations(
            shape,
            pos,
            rot,
            config.skin_width,
            filter,
            |normal, depth| {
                planes.push((normal, depth));
            },
        );
        if planes.is_empty() {
            return Vec3::ZERO;
        }

        let mut fixup = Vec3::ZERO;
        for _ in 0..config.depenetration_iterations {
            let mut total_err = 0.0;
            for &(normal, dist) in &planes {
                if dist > config.penetration_rejection_threshold {
                    continue;
                }
                let err = (dist - fixup.dot(*normal)).max(0.0);
                total_err += err;
                fixup += *normal * err;
            }
            if total_err < config.max_depenetration_error {
                break;
            }
        }
        fixup
    }

    fn collect_penetrations(
        &self,
        shape: &Collider,
        pos: Vec3,
        rot: Quat,
        skin: f32,
        filter: &SpatialQueryFilter,
        mut push: impl FnMut(Dir3, f32),
    ) {
        let rot = rot.normalize();
        let pose1 = to_pose(pos, rot);
        let aabb = shape.shape.compute_aabb(&pose1).loosened(skin + 0.02);
        let candidates = self.spatial.aabb_intersections_with_aabb(aabb);
        let dispatcher = DefaultQueryDispatcher;

        for entity in candidates {
            if !filter.test(entity) {
                continue;
            }
            let Ok((_, col2, gt, tr, ..)) = self.spatial.colliders.get(entity) else {
                continue;
            };
            let (pos2, rot2, _) = extract_pose(gt, tr);
            let pose2 = to_pose(pos2, rot2);
            let pose12 = pose1.inv_mul(&pose2);

            let mut manifolds: Vec<ContactManifold<(), ()>> = Vec::new();
            let mut workspace = None;
            if dispatcher
                .contact_manifolds(
                    &pose12,
                    shape.shape.as_ref(),
                    col2.shape.as_ref(),
                    skin,
                    &mut manifolds,
                    &mut workspace,
                )
                .is_ok()
                && !manifolds.is_empty()
            {
                for m in &manifolds {
                    let push_dir = -(rot * m.local_n1);
                    let Ok(dir) = Dir3::new(push_dir) else {
                        continue;
                    };
                    for pt in &m.points {
                        let needed = skin - pt.dist;
                        if needed > 0.0 {
                            push(dir, needed);
                        }
                    }
                }
            } else if let Ok(Some(c)) = parry3d::query::contact(
                &pose1,
                shape.shape.as_ref(),
                &pose2,
                col2.shape.as_ref(),
                skin,
            ) {
                let needed = skin - c.dist;
                if needed > 0.0
                    && let Ok(dir) = Dir3::new(-c.normal1)
                {
                    push(dir, needed);
                }
            }
        }
    }

    fn collect_near_contacts(
        &self,
        shape: &Collider,
        pos: Vec3,
        rot: Quat,
        prediction: f32,
        filter: &SpatialQueryFilter,
        mut cb: impl FnMut(Entity, Vec3, Dir3) -> bool,
    ) {
        let rot = rot.normalize();
        let pose1 = to_pose(pos, rot);
        let aabb = shape.shape.compute_aabb(&pose1).loosened(prediction + 0.02);
        let candidates = self.spatial.aabb_intersections_with_aabb(aabb);
        let dispatcher = DefaultQueryDispatcher;

        for entity in candidates {
            if !filter.test(entity) {
                continue;
            }
            let Ok((_, col2, gt, tr, ..)) = self.spatial.colliders.get(entity) else {
                continue;
            };
            let (pos2, rot2, _) = extract_pose(gt, tr);
            let pose2 = to_pose(pos2, rot2);
            let pose12 = pose1.inv_mul(&pose2);

            let mut manifolds: Vec<ContactManifold<(), ()>> = Vec::new();
            let mut workspace = None;
            if dispatcher
                .contact_manifolds(
                    &pose12,
                    shape.shape.as_ref(),
                    col2.shape.as_ref(),
                    prediction,
                    &mut manifolds,
                    &mut workspace,
                )
                .is_ok()
            {
                for m in &manifolds {
                    let push_dir = -(rot * m.local_n1);
                    let Ok(dir) = Dir3::new(push_dir) else {
                        continue;
                    };
                    if let Some(deepest) = m.points.iter().min_by(|a, b| a.dist.total_cmp(&b.dist))
                        && deepest.dist <= prediction
                    {
                        let world_pt = pos + rot * deepest.local_p1;
                        if !cb(entity, world_pt, dir) {
                            return;
                        }
                    }
                }
            }
        }
    }
}

// --- Interpolazione visiva fra FixedUpdate (64 Hz) e Update/Render ---

pub(crate) fn snapshot_previous_transforms(world: &mut World) {
    let entities: Vec<Entity> = {
        let q = world.query_filtered::<Entity, (With<TransformInterpolation>, With<Transform>)>();
        q.iter(world).collect()
    };
    for e in entities {
        let Some(&cur) = world.get::<Transform>(e) else {
            continue;
        };
        if let Some(mut track) = world.get_mut::<InterpTrack>(e) {
            // Se un sistema esterno (teletrasporto, caricamento, cutscene) ha sovrascritto Transform
            // dopo l'ultima interpolazione, aggiorniamo subito `fixed` senza tornare indietro.
            let external_jump = (cur.translation - track.rendered_pos).length_squared() > 1e-6
                || cur.rotation.dot(track.rendered_rot).abs() < 0.9999;
            if external_jump && track.initialized {
                track.prev_pos = cur.translation;
                track.prev_rot = cur.rotation;
                track.fixed_pos = cur.translation;
                track.fixed_rot = cur.rotation;
                track.rendered_pos = cur.translation;
                track.rendered_rot = cur.rotation;
            } else {
                track.prev_pos = track.fixed_pos;
                track.prev_rot = track.fixed_rot;
                let fixed_pos = track.fixed_pos;
                let fixed_rot = track.fixed_rot;
                if let Some(mut t) = world.get_mut::<Transform>(e) {
                    t.translation = fixed_pos;
                    t.rotation = fixed_rot;
                }
            }
        } else {
            world.insert_component(
                e,
                InterpTrack {
                    prev_pos: cur.translation,
                    prev_rot: cur.rotation,
                    fixed_pos: cur.translation,
                    fixed_rot: cur.rotation,
                    rendered_pos: cur.translation,
                    rendered_rot: cur.rotation,
                    initialized: false,
                },
            );
        }
    }

    // Avanza i corpi cinematici/dinamici con LinearVelocity senza CustomPositionIntegration.
    let dt = world.resource::<Time<Fixed>>().delta_secs();
    if dt > 0.0 {
        let mut q = world.query_filtered::<(&mut Transform, &LinearVelocity), (
            Without<CustomPositionIntegration>,
            Without<ColliderDisabled>,
        )>();
        for (mut t, v) in q.iter_mut(world) {
            if v.0 != Vec3::ZERO {
                t.translation += v.0 * dt;
            }
        }
    }
}

pub(crate) fn interpolate_visual_transforms(world: &mut World) {
    let alpha = world
        .get_resource::<Time<Fixed>>()
        .map_or(1.0, Time::<Fixed>::overstep_fraction);

    let entities: Vec<Entity> = {
        let q = world.query_filtered::<Entity, (With<TransformInterpolation>, With<Transform>)>();
        q.iter(world).collect()
    };

    for e in entities {
        let Some(&cur) = world.get::<Transform>(e) else {
            continue;
        };
        let Some(mut track) = world.get_mut::<InterpTrack>(e) else {
            continue;
        };

        if !track.initialized {
            // Il passo fisso appena eseguito ha prodotto la nuova posizione `cur`.
            track.fixed_pos = cur.translation;
            track.fixed_rot = cur.rotation;
            track.initialized = true;
        } else if (cur.translation - track.rendered_pos).length_squared() > 1e-8
            || cur.rotation.dot(track.rendered_rot).abs() < 0.99999
        {
            // `FixedUpdate` (o un teletrasporto) ha spostato `cur` rispetto all'ultimo frame renderizzato.
            track.fixed_pos = cur.translation;
            track.fixed_rot = cur.rotation;
        }

        // Se la distanza è un teletrasporto (> 4 m in un passo), non interpolare attraverso i muri.
        let (vis_pos, vis_rot) = if track.prev_pos.distance_squared(track.fixed_pos) > 16.0 {
            (track.fixed_pos, track.fixed_rot)
        } else {
            (
                track.prev_pos.lerp(track.fixed_pos, alpha),
                track.prev_rot.slerp(track.fixed_rot, alpha),
            )
        };
        track.rendered_pos = vis_pos;
        track.rendered_rot = vis_rot;

        if let Some(mut t) = world.get_mut::<Transform>(e) {
            let b = t.bypass_change_detection();
            b.translation = vis_pos;
            b.rotation = vis_rot;
        }
    }
}

// --- Ray-picking triangolare sulle mesh (editor F4 `MeshRayCast`) ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ray3d {
    pub origin: Vec3,
    pub direction: Dir3,
}

impl Ray3d {
    pub fn new(origin: Vec3, direction: Dir3) -> Self {
        Self { origin, direction }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RayMeshHit {
    pub point: Vec3,
    pub normal: Vec3,
    pub distance: f32,
}

#[derive(Default)]
pub struct MeshRayCastSettings<'a> {
    pub filter: Option<&'a dyn Fn(Entity) -> bool>,
    pub early_exit_test: Option<&'a dyn Fn(Entity) -> bool>,
}

impl<'a> MeshRayCastSettings<'a> {
    pub fn with_filter(mut self, f: &'a dyn Fn(Entity) -> bool) -> Self {
        self.filter = Some(f);
        self
    }

    pub fn with_early_exit_test(mut self, f: &'a dyn Fn(Entity) -> bool) -> Self {
        self.early_exit_test = Some(f);
        self
    }
}

pub struct MeshRayCast<'w, 's> {
    meshes: Res<'w, Assets<Mesh>>,
    entities: Query<
        'w,
        's,
        (
            Entity,
            &'static Mesh3d,
            &'static GlobalTransform,
            Option<&'static InheritedVisibility>,
        ),
    >,
    hits: &'s mut Vec<(Entity, RayMeshHit)>,
}

impl<'w, 's> SystemParam for MeshRayCast<'w, 's> {
    type State = (
        <Res<'static, Assets<Mesh>> as SystemParam>::State,
        <Query<
            'static,
            'static,
            (
                Entity,
                &'static Mesh3d,
                &'static GlobalTransform,
                Option<&'static InheritedVisibility>,
            ),
        > as SystemParam>::State,
        Vec<(Entity, RayMeshHit)>,
    );
    type Item<'world, 'state> = MeshRayCast<'world, 'state>;

    fn init_state(world: &mut World) -> Self::State {
        world.init_resource::<Assets<Mesh>>();
        (
            <Res<'static, Assets<Mesh>> as SystemParam>::init_state(world),
            <Query<
                'static,
                'static,
                (
                    Entity,
                    &'static Mesh3d,
                    &'static GlobalTransform,
                    Option<&'static InheritedVisibility>,
                ),
            > as SystemParam>::init_state(world),
            Vec::new(),
        )
    }

    unsafe fn get_param<'world, 'state>(
        state: &'state mut Self::State,
        world: UnsafeWorldCell<'world>,
        change_tick: SystemChangeTick,
    ) -> Self::Item<'world, 'state> {
        MeshRayCast {
            meshes: unsafe {
                <Res<'static, Assets<Mesh>> as SystemParam>::get_param(
                    &mut state.0,
                    world,
                    change_tick,
                )
            },
            entities: unsafe {
                <Query<
                    'static,
                    'static,
                    (
                        Entity,
                        &'static Mesh3d,
                        &'static GlobalTransform,
                        Option<&'static InheritedVisibility>,
                    ),
                > as SystemParam>::get_param(&mut state.1, world, change_tick)
            },
            hits: &mut state.2,
        }
    }
}

impl<'w, 's> MeshRayCast<'w, 's> {
    pub fn cast_ray(
        &mut self,
        ray: Ray3d,
        settings: &MeshRayCastSettings<'_>,
    ) -> &[(Entity, RayMeshHit)] {
        self.hits.clear();
        let dir = *ray.direction;

        for (entity, mesh3d, gt, vis) in &self.entities {
            if vis.is_some_and(|v| !v.get()) {
                continue;
            }
            if let Some(f) = settings.filter
                && !f(entity)
            {
                continue;
            }
            let Some(mesh) = self.meshes.get(&mesh3d.0) else {
                continue;
            };
            let Some(VertexAttributeValues::Float32x3(positions)) =
                mesh.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                continue;
            };
            if positions.is_empty() {
                continue;
            }

            let world_from_local = gt.affine();
            let local_from_world = world_from_local.inverse();
            let local_origin = local_from_world.transform_point3(ray.origin);
            let local_dir = local_from_world.transform_vector3(dir);
            let local_dir_len = local_dir.length();
            if local_dir_len < 1e-6 {
                continue;
            }
            let local_dir_norm = local_dir / local_dir_len;

            // Test AABB veloce in spazio locale prima di scandire i triangoli.
            let mut bmin = Vec3::splat(f32::INFINITY);
            let mut bmax = Vec3::splat(f32::NEG_INFINITY);
            for p in positions {
                let v = Vec3::from_array(*p);
                bmin = bmin.min(v);
                bmax = bmax.max(v);
            }
            if !ray_intersects_aabb(local_origin, local_dir_norm, bmin, bmax) {
                continue;
            }

            let mut best_local_t = f32::INFINITY;
            let mut best_local_n = Vec3::Y;

            let mut test_tri = |i0: usize, i1: usize, i2: usize| {
                if i0 >= positions.len() || i1 >= positions.len() || i2 >= positions.len() {
                    return;
                }
                let v0 = Vec3::from_array(positions[i0]);
                let v1 = Vec3::from_array(positions[i1]);
                let v2 = Vec3::from_array(positions[i2]);
                if let Some((t, n)) = moller_trumbore(local_origin, local_dir_norm, v0, v1, v2)
                    && t < best_local_t
                {
                    best_local_t = t;
                    best_local_n = n;
                }
            };

            match mesh.indices() {
                Some(crate::mesh::Indices::U32(idx)) => {
                    for c in idx.as_chunks::<3>().0 {
                        test_tri(c[0] as usize, c[1] as usize, c[2] as usize);
                    }
                }
                Some(crate::mesh::Indices::U16(idx)) => {
                    for c in idx.as_chunks::<3>().0 {
                        test_tri(c[0] as usize, c[1] as usize, c[2] as usize);
                    }
                }
                None => {
                    for t in 0..positions.len() / 3 {
                        test_tri(t * 3, t * 3 + 1, t * 3 + 2);
                    }
                }
            }

            if best_local_t.is_finite() {
                let local_pt = local_origin + local_dir_norm * best_local_t;
                let world_pt = world_from_local.transform_point3(local_pt);
                let world_dist = ray.origin.distance(world_pt);
                let world_n = world_from_local
                    .transform_vector3(best_local_n)
                    .normalize_or(Vec3::Y);
                self.hits.push((
                    entity,
                    RayMeshHit {
                        point: world_pt,
                        normal: world_n,
                        distance: world_dist,
                    },
                ));
            }
        }

        self.hits
            .sort_by(|a, b| a.1.distance.total_cmp(&b.1.distance));
        self.hits
    }
}

#[inline]
fn ray_intersects_aabb(origin: Vec3, dir: Vec3, bmin: Vec3, bmax: Vec3) -> bool {
    let mut tmin = 0.0f32;
    let mut tmax = f32::INFINITY;
    for axis in 0..3 {
        let o = origin[axis];
        let d = dir[axis];
        let min_a = bmin[axis] - 1e-3;
        let max_a = bmax[axis] + 1e-3;
        if d.abs() < 1e-7 {
            if o < min_a || o > max_a {
                return false;
            }
        } else {
            let inv = 1.0 / d;
            let mut t1 = (min_a - o) * inv;
            let mut t2 = (max_a - o) * inv;
            if t1 > t2 {
                std::mem::swap(&mut t1, &mut t2);
            }
            tmin = tmin.max(t1);
            tmax = tmax.min(t2);
            if tmin > tmax {
                return false;
            }
        }
    }
    true
}

#[inline]
fn moller_trumbore(origin: Vec3, dir: Vec3, v0: Vec3, v1: Vec3, v2: Vec3) -> Option<(f32, Vec3)> {
    let e1 = v1 - v0;
    let e2 = v2 - v0;
    let pvec = dir.cross(e2);
    let det = e1.dot(pvec);
    if det.abs() < 1e-7 {
        return None;
    }
    let inv_det = 1.0 / det;
    let tvec = origin - v0;
    let u = tvec.dot(pvec) * inv_det;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let qvec = tvec.cross(e1);
    let v = dir.dot(qvec) * inv_det;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(qvec) * inv_det;
    if t > 1e-4 {
        Some((t, e1.cross(e2).normalize_or(Vec3::Y)))
    } else {
        None
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsPlugins;

impl Plugin for PhysicsPlugins {
    fn build(&self, app: &mut App) {
        app.world_mut().ensure_column::<Collider>();
        app.world_mut().ensure_column::<ColliderDisabled>();
        app.world_mut().ensure_column::<RigidBody>();
        app.world_mut().ensure_column::<LinearVelocity>();
        app.world_mut().ensure_column::<TransformInterpolation>();
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PhysicsDebugPlugin;

impl Plugin for PhysicsDebugPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<crate::gizmos::GizmoConfigStore>();
        let _ = app
            .world_mut()
            .resource_mut::<crate::gizmos::GizmoConfigStore>()
            .config_mut::<PhysicsGizmos>();
    }
}

pub mod picking {
    pub mod mesh_picking {
        pub mod ray_cast {
            pub use crate::physics::{MeshRayCast, MeshRayCastSettings, RayMeshHit};
        }
    }
}

pub mod prelude {
    pub use super::{
        AngularVelocity, Collider, ColliderDisabled, CustomPositionIntegration, DebugRender,
        LinearVelocity, LockedAxes, MoveAndSlide, MoveAndSlideConfig, MoveAndSlideHitData,
        MoveAndSlideHitResponse, MoveAndSlideOutput, PhysicsDebugPlugin, PhysicsGizmos,
        PhysicsPlugins, Ray3d, RayHitData, RigidBody, ShapeCastConfig, ShapeHitData, SpatialQuery,
        SpatialQueryFilter, TransformInterpolation,
    };
}
