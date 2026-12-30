//! Gerarchia spaziale (`Transform`, `GlobalTransform`, `ChildOf`, `Children`) e visibilità.

pub use crate::ecs::TransformSystems;
use crate::ecs::{Component, Entity};
use crate::math::{Affine3A, Dir3, Mat4, Quat, Vec3};
use smallvec::SmallVec;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Name(String);

impl Component for Name {}

impl Name {
    pub fn new(name: impl Into<String>) -> Self {
        Self(name.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<&str> for Name {
    fn from(s: &str) -> Self {
        Self::new(s)
    }
}

impl From<String> for Name {
    fn from(s: String) -> Self {
        Self::new(s)
    }
}

impl std::fmt::Display for Name {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::ops::Deref for Name {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChildOf(pub Entity);
impl Component for ChildOf {
    #[inline]
    fn on_insert(world: &mut crate::ecs::World, entity: Entity) {
        ensure_spatial_and_vis(world, entity);
    }
}

/// Garantisce che un'entità spaziale/visiva possieda sempre `Transform`, `GlobalTransform`,
/// `Visibility`, `InheritedVisibility` e `ViewVisibility` (equivalente a `#[require(Transform, Visibility)]`).
#[inline]
pub fn ensure_spatial_and_vis(world: &mut crate::ecs::World, entity: Entity) {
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
    if !world.contains_component::<Visibility>(entity) {
        world.insert_component(entity, Visibility::Inherited);
    }
    let visible = !matches!(world.get::<Visibility>(entity), Some(Visibility::Hidden));
    if !world.contains_component::<InheritedVisibility>(entity) {
        world.insert_component(entity, InheritedVisibility(visible));
    }
    if !world.contains_component::<ViewVisibility>(entity) {
        world.insert_component(entity, ViewVisibility(visible));
    }
}

impl ChildOf {
    pub fn parent(&self) -> Entity {
        self.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct Children(pub SmallVec<[Entity; 8]>);
impl Component for Children {}

impl Children {
    pub fn iter(&self) -> std::iter::Copied<std::slice::Iter<'_, Entity>> {
        self.0.iter().copied()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl std::ops::Deref for Children {
    type Target = [Entity];
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<'a> IntoIterator for &'a Children {
    type Item = &'a Entity;
    type IntoIter = std::slice::Iter<'a, Entity>;
    fn into_iter(self) -> Self::IntoIter {
        self.0.iter()
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub translation: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

impl Component for Transform {
    #[inline]
    fn on_insert(world: &mut crate::ecs::World, entity: Entity) {
        if !world.contains_component::<GlobalTransform>(entity)
            && let Some(&t) = world.get::<Transform>(entity)
        {
            world.insert_component(entity, GlobalTransform::from(t));
        }
    }
}

impl Default for Transform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl Transform {
    pub const IDENTITY: Self = Self {
        translation: Vec3::ZERO,
        rotation: Quat::IDENTITY,
        scale: Vec3::ONE,
    };

    pub const fn from_xyz(x: f32, y: f32, z: f32) -> Self {
        Self::from_translation(Vec3::new(x, y, z))
    }

    pub const fn from_translation(translation: Vec3) -> Self {
        Self {
            translation,
            rotation: Quat::IDENTITY,
            scale: Vec3::ONE,
        }
    }

    pub const fn from_rotation(rotation: Quat) -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation,
            scale: Vec3::ONE,
        }
    }

    pub const fn from_scale(scale: Vec3) -> Self {
        Self {
            translation: Vec3::ZERO,
            rotation: Quat::IDENTITY,
            scale,
        }
    }

    pub fn from_matrix(world: Mat4) -> Self {
        let (scale, rotation, translation) = world.to_scale_rotation_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }

    pub const fn with_translation(mut self, translation: Vec3) -> Self {
        self.translation = translation;
        self
    }

    pub const fn with_rotation(mut self, rotation: Quat) -> Self {
        self.rotation = rotation;
        self
    }

    pub const fn with_scale(mut self, scale: Vec3) -> Self {
        self.scale = scale;
        self
    }

    pub fn looking_at(mut self, target: Vec3, up: impl Into<Vec3>) -> Self {
        self.look_at(target, up);
        self
    }

    pub fn looking_to(mut self, direction: impl Into<Vec3>, up: impl Into<Vec3>) -> Self {
        self.look_to(direction, up);
        self
    }

    pub fn look_at(&mut self, target: Vec3, up: impl Into<Vec3>) {
        self.look_to(target - self.translation, up);
    }

    pub fn look_to(&mut self, direction: impl Into<Vec3>, up: impl Into<Vec3>) {
        let back = -direction.into();
        let back = back.try_normalize().unwrap_or(Vec3::Z);
        let up = up.into().try_normalize().unwrap_or(Vec3::Y);
        let right = up
            .cross(back)
            .try_normalize()
            .unwrap_or_else(|| up.any_orthonormal_vector());
        let true_up = back.cross(right);
        self.rotation = Quat::from_mat3(&glam::Mat3::from_cols(right, true_up, back));
    }

    pub fn rotate(&mut self, rotation: Quat) {
        self.rotation = rotation * self.rotation;
    }

    pub fn rotate_x(&mut self, angle: f32) {
        self.rotate(Quat::from_rotation_x(angle));
    }

    pub fn rotate_y(&mut self, angle: f32) {
        self.rotate(Quat::from_rotation_y(angle));
    }

    pub fn rotate_z(&mut self, angle: f32) {
        self.rotate(Quat::from_rotation_z(angle));
    }

    pub fn rotate_local(&mut self, rotation: Quat) {
        self.rotation *= rotation;
    }

    pub fn rotate_local_x(&mut self, angle: f32) {
        self.rotate_local(Quat::from_rotation_x(angle));
    }

    pub fn rotate_local_y(&mut self, angle: f32) {
        self.rotate_local(Quat::from_rotation_y(angle));
    }

    pub fn rotate_local_z(&mut self, angle: f32) {
        self.rotate_local(Quat::from_rotation_z(angle));
    }

    pub fn forward(&self) -> Dir3 {
        Dir3::new_unchecked((self.rotation * Vec3::NEG_Z).normalize_or(Vec3::NEG_Z))
    }

    pub fn back(&self) -> Dir3 {
        Dir3::new_unchecked((self.rotation * Vec3::Z).normalize_or(Vec3::Z))
    }

    pub fn right(&self) -> Dir3 {
        Dir3::new_unchecked((self.rotation * Vec3::X).normalize_or(Vec3::X))
    }

    pub fn left(&self) -> Dir3 {
        Dir3::new_unchecked((self.rotation * Vec3::NEG_X).normalize_or(Vec3::NEG_X))
    }

    pub fn up(&self) -> Dir3 {
        Dir3::new_unchecked((self.rotation * Vec3::Y).normalize_or(Vec3::Y))
    }

    pub fn down(&self) -> Dir3 {
        Dir3::new_unchecked((self.rotation * Vec3::NEG_Y).normalize_or(Vec3::NEG_Y))
    }

    pub fn transform_point(&self, point: Vec3) -> Vec3 {
        self.translation + self.rotation * (self.scale * point)
    }

    #[inline]
    fn normalized_rot(&self) -> Quat {
        let l2 = self.rotation.length_squared();
        if l2.is_finite() && l2 > 1e-12 {
            if (l2 - 1.0).abs() > 1e-5 {
                self.rotation / l2.sqrt()
            } else {
                self.rotation
            }
        } else {
            Quat::IDENTITY
        }
    }

    pub fn compute_affine(&self) -> Affine3A {
        Affine3A::from_scale_rotation_translation(
            self.scale,
            self.normalized_rot(),
            self.translation,
        )
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from_scale_rotation_translation(self.scale, self.normalized_rot(), self.translation)
    }

    pub fn compute_matrix(&self) -> Mat4 {
        self.to_matrix()
    }

    pub fn mul_transform(&self, other: Transform) -> Self {
        let affine = self.compute_affine() * other.compute_affine();
        let (scale, rotation, translation) = affine.to_scale_rotation_translation();
        Self {
            translation,
            rotation,
            scale,
        }
    }
}

impl std::ops::Mul<Transform> for Transform {
    type Output = Transform;
    fn mul(self, rhs: Transform) -> Self::Output {
        self.mul_transform(rhs)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlobalTransform(pub Affine3A);

impl Component for GlobalTransform {}

impl Default for GlobalTransform {
    fn default() -> Self {
        Self::IDENTITY
    }
}

impl GlobalTransform {
    pub const IDENTITY: Self = Self(Affine3A::IDENTITY);

    pub fn affine(&self) -> Affine3A {
        self.0
    }

    pub fn to_matrix(&self) -> Mat4 {
        Mat4::from(self.0)
    }

    pub fn compute_matrix(&self) -> Mat4 {
        Mat4::from(self.0)
    }

    pub fn translation(&self) -> Vec3 {
        self.0.translation.into()
    }

    pub fn to_scale_rotation_translation(&self) -> (Vec3, Quat, Vec3) {
        self.0.to_scale_rotation_translation()
    }

    pub fn rotation(&self) -> Quat {
        self.0.to_scale_rotation_translation().1
    }

    pub fn scale(&self) -> Vec3 {
        self.0.to_scale_rotation_translation().0
    }

    pub fn compute_transform(&self) -> Transform {
        let (scale, rotation, translation) = self.0.to_scale_rotation_translation();
        Transform {
            translation,
            rotation,
            scale,
        }
    }

    pub fn transform_point(&self, point: Vec3) -> Vec3 {
        self.0.transform_point3(point)
    }

    pub fn forward(&self) -> Dir3 {
        Dir3::new_unchecked(
            self.0
                .transform_vector3(Vec3::NEG_Z)
                .normalize_or(Vec3::NEG_Z),
        )
    }

    pub fn back(&self) -> Dir3 {
        Dir3::new_unchecked(self.0.transform_vector3(Vec3::Z).normalize_or(Vec3::Z))
    }

    pub fn right(&self) -> Dir3 {
        Dir3::new_unchecked(self.0.transform_vector3(Vec3::X).normalize_or(Vec3::X))
    }

    pub fn left(&self) -> Dir3 {
        Dir3::new_unchecked(
            self.0
                .transform_vector3(Vec3::NEG_X)
                .normalize_or(Vec3::NEG_X),
        )
    }

    pub fn up(&self) -> Dir3 {
        Dir3::new_unchecked(self.0.transform_vector3(Vec3::Y).normalize_or(Vec3::Y))
    }

    pub fn down(&self) -> Dir3 {
        Dir3::new_unchecked(
            self.0
                .transform_vector3(Vec3::NEG_Y)
                .normalize_or(Vec3::NEG_Y),
        )
    }

    pub fn reparented_to(&self, parent: &GlobalTransform) -> Transform {
        let rel = parent.0.inverse() * self.0;
        let (scale, rotation, translation) = rel.to_scale_rotation_translation();
        Transform {
            translation,
            rotation,
            scale,
        }
    }

    pub fn mul_transform(&self, transform: Transform) -> Self {
        Self(self.0 * transform.compute_affine())
    }
}

impl From<Transform> for GlobalTransform {
    fn from(t: Transform) -> Self {
        Self(t.compute_affine())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Visibility {
    #[default]
    Inherited,
    Hidden,
    Visible,
}
impl Component for Visibility {
    #[inline]
    fn on_insert(world: &mut crate::ecs::World, entity: Entity) {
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
        let visible = !matches!(world.get::<Visibility>(entity), Some(Visibility::Hidden));
        if !world.contains_component::<InheritedVisibility>(entity) {
            world.insert_component(entity, InheritedVisibility(visible));
        }
        if !world.contains_component::<ViewVisibility>(entity) {
            world.insert_component(entity, ViewVisibility(visible));
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InheritedVisibility(pub bool);
impl Component for InheritedVisibility {}

impl Default for InheritedVisibility {
    fn default() -> Self {
        Self(true)
    }
}

impl InheritedVisibility {
    pub const VISIBLE: Self = Self(true);
    pub const HIDDEN: Self = Self(false);
    pub fn get(&self) -> bool {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ViewVisibility(pub bool);
impl Component for ViewVisibility {}

impl ViewVisibility {
    pub fn get(&self) -> bool {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoFrustumCulling;
impl Component for NoFrustumCulling {}

#[derive(Clone, Debug, PartialEq)]
pub struct VisibilityRange {
    pub start_margin: std::ops::Range<f32>,
    pub end_margin: std::ops::Range<f32>,
    pub use_aabb: bool,
}
impl Component for VisibilityRange {}

impl VisibilityRange {
    pub fn abrupt(start: f32, end: f32) -> Self {
        Self {
            start_margin: start..start,
            end_margin: end..end,
            use_aabb: false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RenderLayers(pub u32);
impl Component for RenderLayers {}

impl Default for RenderLayers {
    fn default() -> Self {
        Self(1)
    }
}

impl RenderLayers {
    pub const fn layer(layer: usize) -> Self {
        Self(1u32 << (layer as u32 & 31))
    }

    pub fn from_layers(layers: &[usize]) -> Self {
        let mut mask = 0u32;
        for &l in layers {
            mask |= 1u32 << (l as u32 & 31);
        }
        Self(mask)
    }

    pub fn with(self, layer: usize) -> Self {
        Self(self.0 | (1u32 << (layer as u32 & 31)))
    }

    pub fn intersects(&self, other: &Self) -> bool {
        (self.0 & other.0) != 0
    }
}
