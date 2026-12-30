//! Geometria 3D, attributi dei vertici, normali, tangenti MikkTSpace/Lengyel e skinning.

use crate::asset::{Asset, Handle};
use crate::ecs::{Component, Entity};
use crate::image::RenderAssetUsages;
pub use crate::math::{MeshBuilder, Meshable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PrimitiveTopology {
    PointList,
    LineList,
    LineStrip,
    #[default]
    TriangleList,
    TriangleStrip,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MeshVertexAttribute {
    pub name: &'static str,
    pub id: u32,
}

impl MeshVertexAttribute {
    pub const fn new(name: &'static str, id: u32) -> Self {
        Self { name, id }
    }
}

#[derive(Clone, Debug)]
pub enum VertexAttributeValues {
    Float32(Vec<f32>),
    Float32x2(Vec<[f32; 2]>),
    Float32x3(Vec<[f32; 3]>),
    Float32x4(Vec<[f32; 4]>),
    Uint16x4(Vec<[u16; 4]>),
    Uint32(Vec<u32>),
    Uint8x4(Vec<[u8; 4]>),
}

impl VertexAttributeValues {
    pub fn len(&self) -> usize {
        match self {
            Self::Float32(v) => v.len(),
            Self::Float32x2(v) => v.len(),
            Self::Float32x3(v) => v.len(),
            Self::Float32x4(v) => v.len(),
            Self::Uint16x4(v) => v.len(),
            Self::Uint32(v) => v.len(),
            Self::Uint8x4(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl From<Vec<f32>> for VertexAttributeValues {
    fn from(v: Vec<f32>) -> Self {
        Self::Float32(v)
    }
}
impl From<Vec<[f32; 2]>> for VertexAttributeValues {
    fn from(v: Vec<[f32; 2]>) -> Self {
        Self::Float32x2(v)
    }
}
impl From<Vec<Vec2>> for VertexAttributeValues {
    fn from(v: Vec<Vec2>) -> Self {
        Self::Float32x2(v.into_iter().map(|x| x.to_array()).collect())
    }
}
impl From<Vec<[f32; 3]>> for VertexAttributeValues {
    fn from(v: Vec<[f32; 3]>) -> Self {
        Self::Float32x3(v)
    }
}
impl From<Vec<Vec3>> for VertexAttributeValues {
    fn from(v: Vec<Vec3>) -> Self {
        Self::Float32x3(v.into_iter().map(|x| x.to_array()).collect())
    }
}
impl From<Vec<[f32; 4]>> for VertexAttributeValues {
    fn from(v: Vec<[f32; 4]>) -> Self {
        Self::Float32x4(v)
    }
}
impl From<Vec<Vec4>> for VertexAttributeValues {
    fn from(v: Vec<Vec4>) -> Self {
        Self::Float32x4(v.into_iter().map(|x| x.to_array()).collect())
    }
}
impl From<Vec<[u16; 4]>> for VertexAttributeValues {
    fn from(v: Vec<[u16; 4]>) -> Self {
        Self::Uint16x4(v)
    }
}
impl From<Vec<u32>> for VertexAttributeValues {
    fn from(v: Vec<u32>) -> Self {
        Self::Uint32(v)
    }
}
impl From<Vec<[u8; 4]>> for VertexAttributeValues {
    fn from(v: Vec<[u8; 4]>) -> Self {
        Self::Uint8x4(v)
    }
}

#[derive(Clone, Debug)]
pub enum Indices {
    U16(Vec<u16>),
    U32(Vec<u32>),
}

impl Indices {
    pub fn len(&self) -> usize {
        match self {
            Self::U16(v) => v.len(),
            Self::U32(v) => v.len(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn iter(&self) -> Box<dyn Iterator<Item = usize> + '_> {
        match self {
            Self::U16(v) => Box::new(v.iter().map(|&i| i as usize)),
            Self::U32(v) => Box::new(v.iter().map(|&i| i as usize)),
        }
    }

    pub fn to_u32_vec(&self) -> Vec<u32> {
        match self {
            Self::U16(v) => v.iter().map(|&i| i as u32).collect(),
            Self::U32(v) => v.clone(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Mesh {
    pub topology: PrimitiveTopology,
    pub asset_usage: RenderAssetUsages,
    attributes: BTreeMap<u32, (MeshVertexAttribute, VertexAttributeValues)>,
    indices: Option<Indices>,
}

impl Asset for Mesh {}

impl Default for Mesh {
    fn default() -> Self {
        Self::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
    }
}

impl Mesh {
    pub const ATTRIBUTE_POSITION: MeshVertexAttribute =
        MeshVertexAttribute::new("Vertex_Position", 0);
    pub const ATTRIBUTE_NORMAL: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Normal", 1);
    pub const ATTRIBUTE_UV_0: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Uv", 2);
    pub const ATTRIBUTE_UV_1: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Uv_1", 3);
    pub const ATTRIBUTE_TANGENT: MeshVertexAttribute =
        MeshVertexAttribute::new("Vertex_Tangent", 4);
    pub const ATTRIBUTE_COLOR: MeshVertexAttribute = MeshVertexAttribute::new("Vertex_Color", 5);
    pub const ATTRIBUTE_JOINT_WEIGHT: MeshVertexAttribute =
        MeshVertexAttribute::new("Vertex_JointWeight", 6);
    pub const ATTRIBUTE_JOINT_INDEX: MeshVertexAttribute =
        MeshVertexAttribute::new("Vertex_JointIndex", 7);

    pub fn new(topology: PrimitiveTopology, asset_usage: RenderAssetUsages) -> Self {
        Self {
            topology,
            asset_usage,
            attributes: BTreeMap::new(),
            indices: None,
        }
    }

    pub fn primitive_topology(&self) -> PrimitiveTopology {
        self.topology
    }

    pub fn insert_attribute(
        &mut self,
        attribute: MeshVertexAttribute,
        values: impl Into<VertexAttributeValues>,
    ) {
        self.attributes
            .insert(attribute.id, (attribute, values.into()));
    }

    pub fn with_inserted_attribute(
        mut self,
        attribute: MeshVertexAttribute,
        values: impl Into<VertexAttributeValues>,
    ) -> Self {
        self.insert_attribute(attribute, values);
        self
    }

    pub fn remove_attribute(
        &mut self,
        attribute: MeshVertexAttribute,
    ) -> Option<VertexAttributeValues> {
        self.attributes.remove(&attribute.id).map(|(_, v)| v)
    }

    pub fn contains_attribute(&self, attribute: MeshVertexAttribute) -> bool {
        self.attributes.contains_key(&attribute.id)
    }

    pub fn attribute(&self, attribute: MeshVertexAttribute) -> Option<&VertexAttributeValues> {
        self.attributes.get(&attribute.id).map(|(_, v)| v)
    }

    pub fn attribute_mut(
        &mut self,
        attribute: MeshVertexAttribute,
    ) -> Option<&mut VertexAttributeValues> {
        self.attributes.get_mut(&attribute.id).map(|(_, v)| v)
    }

    pub fn insert_indices(&mut self, indices: Indices) {
        self.indices = Some(indices);
    }

    pub fn with_inserted_indices(mut self, indices: Indices) -> Self {
        self.insert_indices(indices);
        self
    }

    pub fn indices(&self) -> Option<&Indices> {
        self.indices.as_ref()
    }

    pub fn indices_mut(&mut self) -> Option<&mut Indices> {
        self.indices.as_mut()
    }

    pub fn count_vertices(&self) -> usize {
        self.attribute(Self::ATTRIBUTE_POSITION)
            .map_or(0, VertexAttributeValues::len)
    }

    /// Calcola normali morbide mediate per vertice (ponderate per l'area dei triangoli).
    pub fn compute_smooth_normals(&mut self) {
        let Some(VertexAttributeValues::Float32x3(positions)) =
            self.attribute(Self::ATTRIBUTE_POSITION)
        else {
            return;
        };
        let n_verts = positions.len();
        let mut accum = vec![Vec3::ZERO; n_verts];
        let tris: Vec<[usize; 3]> = match &self.indices {
            Some(Indices::U32(idx)) => idx
                .as_chunks::<3>()
                .0
                .iter()
                .map(|c| [c[0] as usize, c[1] as usize, c[2] as usize])
                .collect(),
            Some(Indices::U16(idx)) => idx
                .as_chunks::<3>()
                .0
                .iter()
                .map(|c| [c[0] as usize, c[1] as usize, c[2] as usize])
                .collect(),
            None => (0..n_verts / 3)
                .map(|t| [t * 3, t * 3 + 1, t * 3 + 2])
                .collect(),
        };
        for [i0, i1, i2] in tris {
            if i0 < n_verts && i1 < n_verts && i2 < n_verts {
                let p0 = Vec3::from_array(positions[i0]);
                let p1 = Vec3::from_array(positions[i1]);
                let p2 = Vec3::from_array(positions[i2]);
                let fnor = (p1 - p0).cross(p2 - p0);
                accum[i0] += fnor;
                accum[i1] += fnor;
                accum[i2] += fnor;
            }
        }
        let normals: Vec<[f32; 3]> = accum
            .into_iter()
            .map(|n| n.normalize_or(Vec3::Y).to_array())
            .collect();
        self.insert_attribute(Self::ATTRIBUTE_NORMAL, normals);
    }

    pub fn compute_normals(&mut self) {
        if self.indices.is_some() {
            self.compute_smooth_normals();
        } else {
            self.compute_flat_normals();
        }
    }

    /// Calcola normali piatte per faccia (richiede vertici non condivisi, o li duplica se necessario).
    pub fn compute_flat_normals(&mut self) {
        if self.indices.is_some() {
            self.duplicate_vertices();
        }
        let Some(VertexAttributeValues::Float32x3(positions)) =
            self.attribute(Self::ATTRIBUTE_POSITION)
        else {
            return;
        };
        let n_verts = positions.len();
        let mut normals = vec![[0.0, 1.0, 0.0]; n_verts];
        for tri in (0..n_verts / 3).map(|t| t * 3) {
            let p0 = Vec3::from_array(positions[tri]);
            let p1 = Vec3::from_array(positions[tri + 1]);
            let p2 = Vec3::from_array(positions[tri + 2]);
            let n = (p1 - p0).cross(p2 - p0).normalize_or(Vec3::Y).to_array();
            normals[tri] = n;
            normals[tri + 1] = n;
            normals[tri + 2] = n;
        }
        self.insert_attribute(Self::ATTRIBUTE_NORMAL, normals);
    }

    pub fn duplicate_vertices(&mut self) {
        let Some(indices) = self.indices.take() else {
            return;
        };
        let order: Vec<usize> = indices.iter().collect();
        for (_, val) in self.attributes.values_mut() {
            *val = match val {
                VertexAttributeValues::Float32(v) => {
                    VertexAttributeValues::Float32(order.iter().map(|&i| v[i]).collect())
                }
                VertexAttributeValues::Float32x2(v) => {
                    VertexAttributeValues::Float32x2(order.iter().map(|&i| v[i]).collect())
                }
                VertexAttributeValues::Float32x3(v) => {
                    VertexAttributeValues::Float32x3(order.iter().map(|&i| v[i]).collect())
                }
                VertexAttributeValues::Float32x4(v) => {
                    VertexAttributeValues::Float32x4(order.iter().map(|&i| v[i]).collect())
                }
                VertexAttributeValues::Uint16x4(v) => {
                    VertexAttributeValues::Uint16x4(order.iter().map(|&i| v[i]).collect())
                }
                VertexAttributeValues::Uint32(v) => {
                    VertexAttributeValues::Uint32(order.iter().map(|&i| v[i]).collect())
                }
                VertexAttributeValues::Uint8x4(v) => {
                    VertexAttributeValues::Uint8x4(order.iter().map(|&i| v[i]).collect())
                }
            };
        }
    }

    pub fn with_duplicated_vertices(mut self) -> Self {
        self.duplicate_vertices();
        self
    }

    /// Genera tangenti ortonormalizzate di Lengyel/MikkTSpace (`[tx, ty, tz, sign]`) da posizioni,
    /// normali e `ATTRIBUTE_UV_0`.
    pub fn generate_tangents(&mut self) -> Result<(), &'static str> {
        if !self.contains_attribute(Self::ATTRIBUTE_POSITION) {
            return Err("missing ATTRIBUTE_POSITION");
        }
        if !self.contains_attribute(Self::ATTRIBUTE_NORMAL) {
            self.compute_normals();
        }
        let Some(VertexAttributeValues::Float32x3(positions)) =
            self.attribute(Self::ATTRIBUTE_POSITION)
        else {
            return Err("missing ATTRIBUTE_POSITION");
        };
        let Some(VertexAttributeValues::Float32x3(normals)) =
            self.attribute(Self::ATTRIBUTE_NORMAL)
        else {
            return Err("missing ATTRIBUTE_NORMAL");
        };
        let Some(VertexAttributeValues::Float32x2(uvs)) = self.attribute(Self::ATTRIBUTE_UV_0)
        else {
            return Err("missing ATTRIBUTE_UV_0");
        };
        let n_verts = positions.len();
        if normals.len() != n_verts || uvs.len() != n_verts {
            return Err("mismatched vertex attribute lengths");
        }
        let mut tan1 = vec![Vec3::ZERO; n_verts];
        let mut tan2 = vec![Vec3::ZERO; n_verts];
        let mut process_tri = |i0: usize, i1: usize, i2: usize| {
            if i0 >= n_verts || i1 >= n_verts || i2 >= n_verts {
                return;
            }
            let p0 = Vec3::from_array(positions[i0]);
            let p1 = Vec3::from_array(positions[i1]);
            let p2 = Vec3::from_array(positions[i2]);
            let w0 = Vec2::from_array(uvs[i0]);
            let w1 = Vec2::from_array(uvs[i1]);
            let w2 = Vec2::from_array(uvs[i2]);
            let e1 = p1 - p0;
            let e2 = p2 - p0;
            let d1 = w1 - w0;
            let d2 = w2 - w0;
            let denom = d1.x * d2.y - d2.x * d1.y;
            if denom.abs() > 1e-8 {
                let r = 1.0 / denom;
                let sdir = (e1 * d2.y - e2 * d1.y) * r;
                // Convenzione MikkTSpace / OpenGL (`B = -∂P/∂v`), coerente con `B = (N × T) * w`.
                let tdir = (e1 * d2.x - e2 * d1.x) * r;
                tan1[i0] += sdir;
                tan1[i1] += sdir;
                tan1[i2] += sdir;
                tan2[i0] += tdir;
                tan2[i1] += tdir;
                tan2[i2] += tdir;
            }
        };
        match &self.indices {
            Some(Indices::U32(idx)) => {
                for c in idx.as_chunks::<3>().0 {
                    process_tri(c[0] as usize, c[1] as usize, c[2] as usize);
                }
            }
            Some(Indices::U16(idx)) => {
                for c in idx.as_chunks::<3>().0 {
                    process_tri(c[0] as usize, c[1] as usize, c[2] as usize);
                }
            }
            None => {
                for t in 0..n_verts / 3 {
                    process_tri(t * 3, t * 3 + 1, t * 3 + 2);
                }
            }
        }
        let mut tangents = Vec::with_capacity(n_verts);
        for i in 0..n_verts {
            let n = Vec3::from_array(normals[i]).normalize_or(Vec3::Y);
            let t = tan1[i];
            let ortho = (t - n * n.dot(t)).try_normalize().unwrap_or_else(|| {
                if n.y.abs() < 0.99 {
                    n.cross(Vec3::Y).normalize_or(Vec3::X)
                } else {
                    n.cross(Vec3::X).normalize_or(Vec3::Z)
                }
            });
            let w = if n.cross(t).dot(tan2[i]) < 0.0 {
                -1.0
            } else {
                1.0
            };
            tangents.push([ortho.x, ortho.y, ortho.z, w]);
        }
        self.insert_attribute(Self::ATTRIBUTE_TANGENT, tangents);
        Ok(())
    }

    pub fn with_generated_tangents(mut self) -> Result<Self, &'static str> {
        self.generate_tangents()?;
        Ok(self)
    }

    pub fn scaled_by(&mut self, scale: Vec3) {
        if let Some(VertexAttributeValues::Float32x3(pos)) =
            self.attribute_mut(Self::ATTRIBUTE_POSITION)
        {
            for p in pos.iter_mut() {
                p[0] *= scale.x;
                p[1] *= scale.y;
                p[2] *= scale.z;
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Mesh3d(pub Handle<Mesh>);
impl Component for Mesh3d {
    #[inline]
    fn on_insert(world: &mut crate::ecs::World, entity: crate::ecs::Entity) {
        crate::transform::ensure_spatial_and_vis(world, entity);
    }
}

impl std::ops::Deref for Mesh3d {
    type Target = Handle<Mesh>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::DerefMut for Mesh3d {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

/// Dati di skinning scheletrico associati a una mesh animata glTF.
#[derive(Clone, Debug, Default)]
pub struct InverseBindposes(pub Vec<Mat4>);
impl Asset for InverseBindposes {}

#[derive(Clone, Debug, Default)]
pub struct SkinnedMesh {
    pub inverse_bindposes: Handle<InverseBindposes>,
    pub joints: Vec<Entity>,
}
impl Component for SkinnedMesh {}

#[derive(Clone, Copy, Debug, Default)]
pub struct MeshVertexBufferLayoutRef;
