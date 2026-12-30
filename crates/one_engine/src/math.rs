//! Matematica SIMD (`glam`) e generatori geometrici procedurali per OneEngine.

use crate::image::RenderAssetUsages;
use crate::mesh::{Indices, Mesh, PrimitiveTopology};
pub use glam::{
    Affine2, Affine3A, BVec2, BVec3, BVec4, EulerRot, IVec2, IVec3, IVec4, Mat2, Mat3, Mat3A, Mat4,
    Quat, UVec2, UVec3, UVec4, Vec2, Vec2Swizzles, Vec3, Vec3A, Vec3Swizzles, Vec4, Vec4Swizzles,
};
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// Vettore direzione unitario 3D.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Dir3(Vec3);

impl Dir3 {
    pub const X: Self = Self(Vec3::X);
    pub const Y: Self = Self(Vec3::Y);
    pub const Z: Self = Self(Vec3::Z);
    pub const NEG_X: Self = Self(Vec3::NEG_X);
    pub const NEG_Y: Self = Self(Vec3::NEG_Y);
    pub const NEG_Z: Self = Self(Vec3::NEG_Z);

    pub fn new(v: Vec3) -> Result<Self, &'static str> {
        v.try_normalize().map(Self).ok_or("zero direction vector")
    }

    pub fn new_and_length(v: Vec3) -> Result<(Self, f32), &'static str> {
        let len = v.length();
        if len > 1e-6 && len.is_finite() {
            Ok((Self(v / len), len))
        } else {
            Err("zero direction vector")
        }
    }

    pub fn new_unchecked(v: Vec3) -> Self {
        Self(v)
    }

    pub fn as_vec3(&self) -> Vec3 {
        self.0
    }
}

impl std::ops::Deref for Dir3 {
    type Target = Vec3;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl std::ops::Neg for Dir3 {
    type Output = Self;
    fn neg(self) -> Self::Output {
        Self(-self.0)
    }
}

impl std::ops::Mul<f32> for Dir3 {
    type Output = Vec3;
    fn mul(self, rhs: f32) -> Vec3 {
        self.0 * rhs
    }
}

impl std::ops::Mul<Dir3> for Quat {
    type Output = Dir3;
    fn mul(self, rhs: Dir3) -> Dir3 {
        Dir3((self * rhs.0).normalize_or(Vec3::Y))
    }
}

impl From<Dir3> for Vec3 {
    fn from(d: Dir3) -> Self {
        d.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub min: Vec2,
    pub max: Vec2,
}

impl Rect {
    pub const fn new(x0: f32, y0: f32, x1: f32, y1: f32) -> Self {
        Self {
            min: Vec2::new(x0, y0),
            max: Vec2::new(x1, y1),
        }
    }

    pub fn from_corners(a: Vec2, b: Vec2) -> Self {
        Self {
            min: a.min(b),
            max: a.max(b),
        }
    }

    pub fn from_center_size(center: Vec2, size: Vec2) -> Self {
        let h = size * 0.5;
        Self {
            min: center - h,
            max: center + h,
        }
    }

    pub fn width(&self) -> f32 {
        self.max.x - self.min.x
    }

    pub fn height(&self) -> f32 {
        self.max.y - self.min.y
    }

    pub fn size(&self) -> Vec2 {
        self.max - self.min
    }

    pub fn center(&self) -> Vec2 {
        (self.min + self.max) * 0.5
    }

    pub fn contains(&self, p: Vec2) -> bool {
        p.x >= self.min.x && p.x <= self.max.x && p.y >= self.min.y && p.y <= self.max.y
    }
}

pub trait MeshBuilder {
    fn build(&self) -> Mesh;
}

pub trait Meshable {
    type Output: MeshBuilder;
    fn mesh(&self) -> Self::Output;
}

// --- Cuboid ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cuboid {
    pub half_size: Vec3,
}

impl Default for Cuboid {
    fn default() -> Self {
        Self::new(1.0, 1.0, 1.0)
    }
}

impl Cuboid {
    pub const fn new(x_length: f32, y_length: f32, z_length: f32) -> Self {
        Self {
            half_size: Vec3::new(x_length * 0.5, y_length * 0.5, z_length * 0.5),
        }
    }

    pub fn from_size(size: Vec3) -> Self {
        Self {
            half_size: size * 0.5,
        }
    }

    pub const fn from_length(length: f32) -> Self {
        Self::new(length, length, length)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CuboidMeshBuilder(pub Cuboid);

impl MeshBuilder for CuboidMeshBuilder {
    fn build(&self) -> Mesh {
        let h = self.0.half_size;
        let faces: [([Vec3; 4], Vec3); 6] = [
            // +Z (Front)
            (
                [
                    Vec3::new(-h.x, -h.y, h.z),
                    Vec3::new(h.x, -h.y, h.z),
                    Vec3::new(h.x, h.y, h.z),
                    Vec3::new(-h.x, h.y, h.z),
                ],
                Vec3::Z,
            ),
            // -Z (Back)
            (
                [
                    Vec3::new(h.x, -h.y, -h.z),
                    Vec3::new(-h.x, -h.y, -h.z),
                    Vec3::new(-h.x, h.y, -h.z),
                    Vec3::new(h.x, h.y, -h.z),
                ],
                Vec3::NEG_Z,
            ),
            // +X (Right)
            (
                [
                    Vec3::new(h.x, -h.y, h.z),
                    Vec3::new(h.x, -h.y, -h.z),
                    Vec3::new(h.x, h.y, -h.z),
                    Vec3::new(h.x, h.y, h.z),
                ],
                Vec3::X,
            ),
            // -X (Left)
            (
                [
                    Vec3::new(-h.x, -h.y, -h.z),
                    Vec3::new(-h.x, -h.y, h.z),
                    Vec3::new(-h.x, h.y, h.z),
                    Vec3::new(-h.x, h.y, -h.z),
                ],
                Vec3::NEG_X,
            ),
            // +Y (Top)
            (
                [
                    Vec3::new(-h.x, h.y, h.z),
                    Vec3::new(h.x, h.y, h.z),
                    Vec3::new(h.x, h.y, -h.z),
                    Vec3::new(-h.x, h.y, -h.z),
                ],
                Vec3::Y,
            ),
            // -Y (Bottom)
            (
                [
                    Vec3::new(-h.x, -h.y, -h.z),
                    Vec3::new(h.x, -h.y, -h.z),
                    Vec3::new(h.x, -h.y, h.z),
                    Vec3::new(-h.x, -h.y, h.z),
                ],
                Vec3::NEG_Y,
            ),
        ];
        let mut pos = Vec::with_capacity(24);
        let mut nor = Vec::with_capacity(24);
        let mut uv = Vec::with_capacity(24);
        let mut idx = Vec::with_capacity(36);
        for (verts, n) in faces {
            let base = pos.len() as u32;
            for p in verts {
                pos.push(p.to_array());
                nor.push(n.to_array());
            }
            uv.extend_from_slice(&[[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]);
            idx.extend_from_slice(&[base, base + 1, base + 2, base, base + 2, base + 3]);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Cuboid {
    type Output = CuboidMeshBuilder;
    fn mesh(&self) -> Self::Output {
        CuboidMeshBuilder(*self)
    }
}

impl From<Cuboid> for Mesh {
    fn from(c: Cuboid) -> Self {
        c.mesh().build()
    }
}
impl From<CuboidMeshBuilder> for Mesh {
    fn from(b: CuboidMeshBuilder) -> Self {
        b.build()
    }
}

// --- Rectangle (XY plane facing +Z) ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rectangle {
    pub half_size: Vec2,
}

impl Default for Rectangle {
    fn default() -> Self {
        Self::new(1.0, 1.0)
    }
}

impl Rectangle {
    pub const fn new(width: f32, height: f32) -> Self {
        Self {
            half_size: Vec2::new(width * 0.5, height * 0.5),
        }
    }

    pub fn from_size(size: Vec2) -> Self {
        Self {
            half_size: size * 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct RectangleMeshBuilder(pub Rectangle);

impl MeshBuilder for RectangleMeshBuilder {
    fn build(&self) -> Mesh {
        let h = self.0.half_size;
        let pos = vec![
            [-h.x, -h.y, 0.0],
            [h.x, -h.y, 0.0],
            [h.x, h.y, 0.0],
            [-h.x, h.y, 0.0],
        ];
        let nor = vec![[0.0, 0.0, 1.0]; 4];
        let uv = vec![[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]];
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(vec![0, 1, 2, 0, 2, 3]))
    }
}

impl Meshable for Rectangle {
    type Output = RectangleMeshBuilder;
    fn mesh(&self) -> Self::Output {
        RectangleMeshBuilder(*self)
    }
}

impl From<Rectangle> for Mesh {
    fn from(r: Rectangle) -> Self {
        r.mesh().build()
    }
}

// --- Plane3d ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane3d {
    pub normal: Dir3,
    pub half_size: Vec2,
}

impl Default for Plane3d {
    fn default() -> Self {
        Self::new(Vec3::Y, Vec2::splat(0.5))
    }
}

impl Plane3d {
    pub fn new(normal: Vec3, half_size: Vec2) -> Self {
        Self {
            normal: Dir3::new(normal).unwrap_or(Dir3::Y),
            half_size,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct PlaneMeshBuilder {
    pub plane: Plane3d,
    pub subdivisions_x: u32,
    pub subdivisions_z: u32,
}

impl PlaneMeshBuilder {
    pub fn size(mut self, width: f32, depth: f32) -> Self {
        self.plane.half_size = Vec2::new(width * 0.5, depth * 0.5);
        self
    }

    pub fn subdivisions(mut self, subdivisions: u32) -> Self {
        self.subdivisions_x = subdivisions;
        self.subdivisions_z = subdivisions;
        self
    }

    pub fn subdivisions_x(mut self, subdivisions_x: u32) -> Self {
        self.subdivisions_x = subdivisions_x;
        self
    }

    pub fn subdivisions_z(mut self, subdivisions_z: u32) -> Self {
        self.subdivisions_z = subdivisions_z;
        self
    }
}

impl MeshBuilder for PlaneMeshBuilder {
    fn build(&self) -> Mesh {
        let nx = (self.subdivisions_x + 1).max(1) as usize;
        let nz = (self.subdivisions_z + 1).max(1) as usize;
        let h = self.plane.half_size;
        let rot = Quat::from_rotation_arc(Vec3::Y, *self.plane.normal);
        let mut pos = Vec::with_capacity((nx + 1) * (nz + 1));
        let mut nor = Vec::with_capacity((nx + 1) * (nz + 1));
        let mut uv = Vec::with_capacity((nx + 1) * (nz + 1));
        let normal_arr = self.plane.normal.to_array();
        for iz in 0..=nz {
            let vz = iz as f32 / nz as f32;
            let z = -h.y + vz * 2.0 * h.y;
            for ix in 0..=nx {
                let vx = ix as f32 / nx as f32;
                let x = -h.x + vx * 2.0 * h.x;
                pos.push((rot * Vec3::new(x, 0.0, z)).to_array());
                nor.push(normal_arr);
                uv.push([vx, vz]);
            }
        }
        let mut idx = Vec::with_capacity(nx * nz * 6);
        let stride = (nx + 1) as u32;
        for iz in 0..nz as u32 {
            for ix in 0..nx as u32 {
                let a = iz * stride + ix;
                let b = a + 1;
                let c = a + stride;
                let d = c + 1;
                idx.extend_from_slice(&[a, c, b, b, c, d]);
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Plane3d {
    type Output = PlaneMeshBuilder;
    fn mesh(&self) -> Self::Output {
        PlaneMeshBuilder {
            plane: *self,
            subdivisions_x: 0,
            subdivisions_z: 0,
        }
    }
}

impl From<Plane3d> for Mesh {
    fn from(p: Plane3d) -> Self {
        p.mesh().build()
    }
}
impl From<PlaneMeshBuilder> for Mesh {
    fn from(b: PlaneMeshBuilder) -> Self {
        b.build()
    }
}

// --- Sphere ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sphere {
    pub radius: f32,
}

impl Default for Sphere {
    fn default() -> Self {
        Self::new(0.5)
    }
}

impl Sphere {
    pub const fn new(radius: f32) -> Self {
        Self { radius }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SphereMeshBuilder {
    pub radius: f32,
    pub sectors: u32,
    pub stacks: u32,
}

impl SphereMeshBuilder {
    pub fn uv(self, sectors: u32, stacks: u32) -> Mesh {
        build_uv_sphere(self.radius, sectors.max(3), stacks.max(2))
    }

    pub fn ico(self, subdivisions: u32) -> Result<Mesh, &'static str> {
        if subdivisions > 7 {
            return Err("ico subdivisions too large");
        }
        Ok(build_icosphere(self.radius, subdivisions))
    }
}

impl MeshBuilder for SphereMeshBuilder {
    fn build(&self) -> Mesh {
        build_uv_sphere(self.radius, self.sectors, self.stacks)
    }
}

impl Meshable for Sphere {
    type Output = SphereMeshBuilder;
    fn mesh(&self) -> Self::Output {
        SphereMeshBuilder {
            radius: self.radius,
            sectors: 24,
            stacks: 16,
        }
    }
}

impl From<Sphere> for Mesh {
    fn from(s: Sphere) -> Self {
        s.mesh().build()
    }
}
impl From<SphereMeshBuilder> for Mesh {
    fn from(b: SphereMeshBuilder) -> Self {
        b.build()
    }
}

fn build_uv_sphere(radius: f32, sectors: u32, stacks: u32) -> Mesh {
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for i in 0..=stacks {
        let v = i as f32 / stacks as f32;
        let phi = PI * v;
        let (sin_p, cos_p) = phi.sin_cos();
        for j in 0..=sectors {
            let u = j as f32 / sectors as f32;
            let theta = TAU * u;
            let (sin_t, cos_t) = theta.sin_cos();
            let n = Vec3::new(sin_p * cos_t, cos_p, sin_p * sin_t);
            pos.push((n * radius).to_array());
            nor.push(n.to_array());
            uv.push([u, v]);
        }
    }
    let stride = sectors + 1;
    for i in 0..stacks {
        for j in 0..sectors {
            let a = i * stride + j;
            let b = a + stride;
            idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
        }
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}

fn build_icosphere(radius: f32, subdivisions: u32) -> Mesh {
    let t = (1.0 + 5.0_f32.sqrt()) * 0.5;
    let mut verts: Vec<Vec3> = vec![
        Vec3::new(-1.0, t, 0.0),
        Vec3::new(1.0, t, 0.0),
        Vec3::new(-1.0, -t, 0.0),
        Vec3::new(1.0, -t, 0.0),
        Vec3::new(0.0, -1.0, t),
        Vec3::new(0.0, 1.0, t),
        Vec3::new(0.0, -1.0, -t),
        Vec3::new(0.0, 1.0, -t),
        Vec3::new(t, 0.0, -1.0),
        Vec3::new(t, 0.0, 1.0),
        Vec3::new(-t, 0.0, -1.0),
        Vec3::new(-t, 0.0, 1.0),
    ]
    .into_iter()
    .map(|v| v.normalize())
    .collect();

    let mut tris: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];

    for _ in 0..subdivisions {
        let mut cache = std::collections::HashMap::<(u32, u32), u32>::new();
        let mut next = Vec::with_capacity(tris.len() * 4);
        let mut mid = |a: u32, b: u32, verts: &mut Vec<Vec3>| -> u32 {
            let key = if a < b { (a, b) } else { (b, a) };
            if let Some(&idx) = cache.get(&key) {
                return idx;
            }
            let m = ((verts[a as usize] + verts[b as usize]) * 0.5).normalize();
            let idx = verts.len() as u32;
            verts.push(m);
            cache.insert(key, idx);
            idx
        };
        for [a, b, c] in tris {
            let ab = mid(a, b, &mut verts);
            let bc = mid(b, c, &mut verts);
            let ca = mid(c, a, &mut verts);
            next.push([a, ab, ca]);
            next.push([b, bc, ab]);
            next.push([c, ca, bc]);
            next.push([ab, bc, ca]);
        }
        tris = next;
    }

    let pos: Vec<[f32; 3]> = verts.iter().map(|&n| (n * radius).to_array()).collect();
    let nor: Vec<[f32; 3]> = verts.iter().map(|&n| n.to_array()).collect();
    let uv: Vec<[f32; 2]> = verts
        .iter()
        .map(|&n| {
            let u = 0.5 + n.z.atan2(n.x) / TAU;
            let v = 0.5 - n.y.clamp(-1.0, 1.0).asin() / PI;
            [u, v]
        })
        .collect();
    let mut idx = Vec::with_capacity(tris.len() * 3);
    for [a, b, c] in tris {
        idx.extend_from_slice(&[a, b, c]);
    }
    Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::default(),
    )
    .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
    .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
    .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
    .with_inserted_indices(Indices::U32(idx))
}

// --- Cylinder ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cylinder {
    pub radius: f32,
    pub half_height: f32,
}

impl Default for Cylinder {
    fn default() -> Self {
        Self::new(0.5, 1.0)
    }
}

impl Cylinder {
    pub const fn new(radius: f32, height: f32) -> Self {
        Self {
            radius,
            half_height: height * 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CylinderMeshBuilder {
    pub cylinder: Cylinder,
    pub resolution: u32,
    pub segments: u32,
}

impl CylinderMeshBuilder {
    pub fn resolution(mut self, resolution: u32) -> Self {
        self.resolution = resolution.max(3);
        self
    }

    pub fn segments(mut self, segments: u32) -> Self {
        self.segments = segments.max(1);
        self
    }

    pub fn build(&self) -> Mesh {
        MeshBuilder::build(self)
    }
}

impl MeshBuilder for CylinderMeshBuilder {
    fn build(&self) -> Mesh {
        let r = self.cylinder.radius;
        let hh = self.cylinder.half_height;
        let res = self.resolution.max(3);
        let segs = self.segments.max(1);
        let mut pos = Vec::new();
        let mut nor = Vec::new();
        let mut uv = Vec::new();
        let mut idx = Vec::new();

        for iy in 0..=segs {
            let v = iy as f32 / segs as f32;
            let y = -hh + v * 2.0 * hh;
            for is in 0..=res {
                let u = is as f32 / res as f32;
                let a = u * TAU;
                let (s, c) = a.sin_cos();
                pos.push([c * r, y, s * r]);
                nor.push([c, 0.0, s]);
                uv.push([u, 1.0 - v]);
            }
        }
        let stride = res + 1;
        for iy in 0..segs {
            for is in 0..res {
                let a = iy * stride + is;
                let b = a + stride;
                idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        // Top & bottom caps
        for (y, ny, flip) in [(hh, 1.0_f32, false), (-hh, -1.0_f32, true)] {
            let center = pos.len() as u32;
            pos.push([0.0, y, 0.0]);
            nor.push([0.0, ny, 0.0]);
            uv.push([0.5, 0.5]);
            for is in 0..=res {
                let a = is as f32 / res as f32 * TAU;
                let (s, c) = a.sin_cos();
                pos.push([c * r, y, s * r]);
                nor.push([0.0, ny, 0.0]);
                uv.push([0.5 + 0.5 * c, 0.5 + 0.5 * s]);
            }
            for is in 0..res {
                let a = center + 1 + is;
                let b = a + 1;
                if flip {
                    idx.extend_from_slice(&[center, a, b]);
                } else {
                    idx.extend_from_slice(&[center, b, a]);
                }
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Cylinder {
    type Output = CylinderMeshBuilder;
    fn mesh(&self) -> Self::Output {
        CylinderMeshBuilder {
            cylinder: *self,
            resolution: 20,
            segments: 1,
        }
    }
}

impl From<Cylinder> for Mesh {
    fn from(c: Cylinder) -> Self {
        c.mesh().build()
    }
}
impl From<CylinderMeshBuilder> for Mesh {
    fn from(b: CylinderMeshBuilder) -> Self {
        b.build()
    }
}

// --- Cone ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cone {
    pub radius: f32,
    pub height: f32,
}

impl Default for Cone {
    fn default() -> Self {
        Self::new(0.5, 1.0)
    }
}

impl Cone {
    pub const fn new(radius: f32, height: f32) -> Self {
        Self { radius, height }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ConeMeshBuilder {
    pub cone: Cone,
    pub resolution: u32,
}

impl ConeMeshBuilder {
    pub fn resolution(mut self, resolution: u32) -> Self {
        self.resolution = resolution.max(3);
        self
    }

    pub fn build(&self) -> Mesh {
        MeshBuilder::build(self)
    }
}

impl MeshBuilder for ConeMeshBuilder {
    fn build(&self) -> Mesh {
        let r = self.cone.radius;
        let hh = self.cone.height * 0.5;
        let res = self.resolution.max(3);
        let slope = r / self.cone.height.max(1e-5);
        let mut pos = Vec::new();
        let mut nor = Vec::new();
        let mut uv = Vec::new();
        let mut idx = Vec::new();

        for is in 0..res {
            let u0 = is as f32 / res as f32;
            let u1 = (is + 1) as f32 / res as f32;
            let a0 = u0 * TAU;
            let a1 = u1 * TAU;
            let am = (a0 + a1) * 0.5;
            let n0 = Vec3::new(a0.cos(), slope, a0.sin()).normalize_or(Vec3::Y);
            let n1 = Vec3::new(a1.cos(), slope, a1.sin()).normalize_or(Vec3::Y);
            let nm = Vec3::new(am.cos(), slope, am.sin()).normalize_or(Vec3::Y);
            let base = pos.len() as u32;
            pos.push([a0.cos() * r, -hh, a0.sin() * r]);
            pos.push([a1.cos() * r, -hh, a1.sin() * r]);
            pos.push([0.0, hh, 0.0]);
            nor.push(n0.to_array());
            nor.push(n1.to_array());
            nor.push(nm.to_array());
            uv.push([u0, 1.0]);
            uv.push([u1, 1.0]);
            uv.push([(u0 + u1) * 0.5, 0.0]);
            idx.extend_from_slice(&[base, base + 2, base + 1]);
        }
        let center = pos.len() as u32;
        pos.push([0.0, -hh, 0.0]);
        nor.push([0.0, -1.0, 0.0]);
        uv.push([0.5, 0.5]);
        for is in 0..=res {
            let a = is as f32 / res as f32 * TAU;
            pos.push([a.cos() * r, -hh, a.sin() * r]);
            nor.push([0.0, -1.0, 0.0]);
            uv.push([0.5 + 0.5 * a.cos(), 0.5 + 0.5 * a.sin()]);
        }
        for is in 0..res {
            let a = center + 1 + is;
            idx.extend_from_slice(&[center, a, a + 1]);
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Cone {
    type Output = ConeMeshBuilder;
    fn mesh(&self) -> Self::Output {
        ConeMeshBuilder {
            cone: *self,
            resolution: 20,
        }
    }
}

impl From<Cone> for Mesh {
    fn from(c: Cone) -> Self {
        c.mesh().build()
    }
}
impl From<ConeMeshBuilder> for Mesh {
    fn from(b: ConeMeshBuilder) -> Self {
        b.build()
    }
}

// --- Torus (Bevy convention: Torus::new(inner_radius, outer_radius)) ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Torus {
    pub minor_radius: f32,
    pub major_radius: f32,
}

impl Default for Torus {
    fn default() -> Self {
        Self::new(0.25, 0.75)
    }
}

impl Torus {
    pub fn new(inner_radius: f32, outer_radius: f32) -> Self {
        let minor_radius = ((outer_radius - inner_radius) * 0.5).abs().max(0.001);
        let major_radius = (inner_radius + outer_radius) * 0.5;
        Self {
            minor_radius,
            major_radius,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TorusMeshBuilder {
    pub torus: Torus,
    pub minor_resolution: usize,
    pub major_resolution: usize,
}

impl TorusMeshBuilder {
    pub fn minor_resolution(mut self, r: usize) -> Self {
        self.minor_resolution = r.max(3);
        self
    }

    pub fn major_resolution(mut self, r: usize) -> Self {
        self.major_resolution = r.max(3);
        self
    }

    pub fn build(&self) -> Mesh {
        MeshBuilder::build(self)
    }
}

impl MeshBuilder for TorusMeshBuilder {
    fn build(&self) -> Mesh {
        let r_maj = self.torus.major_radius;
        let r_min = self.torus.minor_radius;
        let n_maj = self.major_resolution.max(3);
        let n_min = self.minor_resolution.max(3);
        let mut pos = Vec::with_capacity((n_maj + 1) * (n_min + 1));
        let mut nor = Vec::with_capacity((n_maj + 1) * (n_min + 1));
        let mut uv = Vec::with_capacity((n_maj + 1) * (n_min + 1));
        let mut idx = Vec::with_capacity(n_maj * n_min * 6);

        for i in 0..=n_maj {
            let u = i as f32 / n_maj as f32;
            let phi = u * TAU;
            let (sp, cp) = phi.sin_cos();
            let center = Vec3::new(cp * r_maj, 0.0, sp * r_maj);
            for j in 0..=n_min {
                let v = j as f32 / n_min as f32;
                let theta = v * TAU;
                let (st, ct) = theta.sin_cos();
                let n = Vec3::new(cp * ct, st, sp * ct);
                pos.push((center + n * r_min).to_array());
                nor.push(n.to_array());
                uv.push([u, v]);
            }
        }
        let stride = (n_min + 1) as u32;
        for i in 0..n_maj as u32 {
            for j in 0..n_min as u32 {
                let a = i * stride + j;
                let b = a + stride;
                idx.extend_from_slice(&[a, b, a + 1, a + 1, b, b + 1]);
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Torus {
    type Output = TorusMeshBuilder;
    fn mesh(&self) -> Self::Output {
        TorusMeshBuilder {
            torus: *self,
            minor_resolution: 12,
            major_resolution: 24,
        }
    }
}

impl From<Torus> for Mesh {
    fn from(t: Torus) -> Self {
        t.mesh().build()
    }
}
impl From<TorusMeshBuilder> for Mesh {
    fn from(b: TorusMeshBuilder) -> Self {
        b.build()
    }
}

// --- Capsule3d ---

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Capsule3d {
    pub radius: f32,
    pub half_length: f32,
}

impl Default for Capsule3d {
    fn default() -> Self {
        Self::new(0.5, 1.0)
    }
}

impl Capsule3d {
    pub const fn new(radius: f32, length: f32) -> Self {
        Self {
            radius,
            half_length: length * 0.5,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CapsuleMeshBuilder {
    pub capsule: Capsule3d,
    pub rings: u32,
    pub longitudes: u32,
    pub latitudes: u32,
}

impl MeshBuilder for CapsuleMeshBuilder {
    fn build(&self) -> Mesh {
        let r = self.capsule.radius;
        let hl = self.capsule.half_length;
        let lon = self.longitudes.max(8);
        let lat = (self.latitudes.max(4) / 2) * 2;
        let half_lat = lat / 2;
        let mut pos = Vec::new();
        let mut nor = Vec::new();
        let mut uv = Vec::new();
        let mut idx = Vec::new();

        let total_rings = lat + 1;
        for ir in 0..=total_rings {
            let (phi, y_off) = if ir <= half_lat {
                (FRAC_PI_2 * (ir as f32 / half_lat as f32), hl)
            } else {
                (
                    FRAC_PI_2 + FRAC_PI_2 * ((ir - half_lat) as f32 / half_lat as f32),
                    -hl,
                )
            };
            let (sp, cp) = phi.sin_cos();
            let v = ir as f32 / total_rings as f32;
            for il in 0..=lon {
                let u = il as f32 / lon as f32;
                let th = u * TAU;
                let (st, ct) = th.sin_cos();
                let n = Vec3::new(sp * ct, cp, sp * st);
                pos.push([n.x * r, y_off + n.y * r, n.z * r]);
                nor.push(n.to_array());
                uv.push([u, v]);
            }
        }
        let stride = lon + 1;
        for ir in 0..total_rings {
            for il in 0..lon {
                let a = ir * stride + il;
                let b = a + stride;
                idx.extend_from_slice(&[a, a + 1, b, a + 1, b + 1, b]);
            }
        }
        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Capsule3d {
    type Output = CapsuleMeshBuilder;
    fn mesh(&self) -> Self::Output {
        CapsuleMeshBuilder {
            capsule: *self,
            rings: 0,
            longitudes: 20,
            latitudes: 12,
        }
    }
}

impl From<Capsule3d> for Mesh {
    fn from(c: Capsule3d) -> Self {
        c.mesh().build()
    }
}

// --- Circle, Annulus ed Extrusion<Annulus> ---

#[derive(Clone, Copy, Debug)]
pub struct Circle {
    pub radius: f32,
}

impl Default for Circle {
    fn default() -> Self {
        Self { radius: 0.5 }
    }
}

impl Circle {
    pub const fn new(radius: f32) -> Self {
        Self { radius }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct CircleMeshBuilder {
    pub circle: Circle,
    pub resolution: u32,
}

impl CircleMeshBuilder {
    pub const fn resolution(mut self, resolution: u32) -> Self {
        self.resolution = resolution;
        self
    }
}

impl MeshBuilder for CircleMeshBuilder {
    fn build(&self) -> Mesh {
        let segs = self.resolution.max(8);
        let r = self.circle.radius.max(1e-4);
        let mut pos = Vec::with_capacity((segs + 1) as usize);
        let mut nor = Vec::with_capacity((segs + 1) as usize);
        let mut uv = Vec::with_capacity((segs + 1) as usize);
        let mut idx = Vec::with_capacity((segs * 3) as usize);

        pos.push([0.0, 0.0, 0.0]);
        nor.push([0.0, 0.0, 1.0]);
        uv.push([0.5, 0.5]);

        for i in 0..segs {
            let th = (i as f32 / segs as f32) * TAU;
            let (s, c) = th.sin_cos();
            pos.push([c * r, s * r, 0.0]);
            nor.push([0.0, 0.0, 1.0]);
            uv.push([0.5 + 0.5 * c, 0.5 - 0.5 * s]);
        }
        for i in 0..segs {
            let next = (i + 1) % segs;
            idx.extend_from_slice(&[0, i + 1, next + 1]);
        }

        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Circle {
    type Output = CircleMeshBuilder;
    fn mesh(&self) -> Self::Output {
        CircleMeshBuilder {
            circle: *self,
            resolution: 32,
        }
    }
}

impl From<Circle> for Mesh {
    fn from(c: Circle) -> Self {
        c.mesh().build()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Annulus {
    pub inner_circle: Circle,
    pub outer_circle: Circle,
}

impl Annulus {
    pub const fn new(inner_radius: f32, outer_radius: f32) -> Self {
        Self {
            inner_circle: Circle::new(inner_radius),
            outer_circle: Circle::new(outer_radius),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AnnulusMeshBuilder {
    pub annulus: Annulus,
    pub resolution: u32,
}

impl AnnulusMeshBuilder {
    pub const fn resolution(mut self, resolution: u32) -> Self {
        self.resolution = resolution;
        self
    }
}

impl MeshBuilder for AnnulusMeshBuilder {
    fn build(&self) -> Mesh {
        let segs = self.resolution.max(8);
        let ri = self.annulus.inner_circle.radius.max(1e-4);
        let ro = self.annulus.outer_circle.radius.max(ri + 1e-4);
        let mut pos = Vec::with_capacity(((segs + 1) * 2) as usize);
        let mut nor = Vec::with_capacity(((segs + 1) * 2) as usize);
        let mut uv = Vec::with_capacity(((segs + 1) * 2) as usize);
        let mut idx = Vec::with_capacity((segs * 6) as usize);

        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let th = u * TAU;
            let (s, c) = th.sin_cos();
            pos.push([c * ri, s * ri, 0.0]);
            nor.push([0.0, 0.0, 1.0]);
            uv.push([u, 0.0]);
            pos.push([c * ro, s * ro, 0.0]);
            nor.push([0.0, 0.0, 1.0]);
            uv.push([u, 1.0]);
        }
        for i in 0..segs {
            let b = i * 2;
            idx.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
        }

        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Annulus {
    type Output = AnnulusMeshBuilder;
    fn mesh(&self) -> Self::Output {
        AnnulusMeshBuilder {
            annulus: *self,
            resolution: 36,
        }
    }
}

impl From<Annulus> for Mesh {
    fn from(a: Annulus) -> Self {
        a.mesh().build()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Extrusion<T> {
    pub base_shape: T,
    pub half_depth: f32,
}

impl<T> Extrusion<T> {
    pub fn new(base_shape: T, depth: f32) -> Self {
        Self {
            base_shape,
            half_depth: (depth * 0.5).max(1e-4),
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AnnulusExtrusionBuilder {
    pub shape: Extrusion<Annulus>,
    pub resolution: u32,
}

impl AnnulusExtrusionBuilder {
    pub const fn resolution(mut self, resolution: u32) -> Self {
        self.resolution = resolution;
        self
    }
}

impl MeshBuilder for AnnulusExtrusionBuilder {
    fn build(&self) -> Mesh {
        let segs = self.resolution.max(12);
        let ri = self.shape.base_shape.inner_circle.radius.max(1e-4);
        let ro = self.shape.base_shape.outer_circle.radius.max(ri + 1e-4);
        let hz = self.shape.half_depth;

        let mut pos = Vec::new();
        let mut nor = Vec::new();
        let mut uv = Vec::new();
        let mut idx = Vec::new();

        // Parete esterna (+normale radiale)
        let base_out = pos.len() as u32;
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let (s, c) = (u * TAU).sin_cos();
            pos.push([c * ro, s * ro, -hz]);
            nor.push([c, s, 0.0]);
            uv.push([u * 4.0, 0.0]);
            pos.push([c * ro, s * ro, hz]);
            nor.push([c, s, 0.0]);
            uv.push([u * 4.0, 1.0]);
        }
        for i in 0..segs {
            let b = base_out + i * 2;
            idx.extend_from_slice(&[b, b + 2, b + 3, b, b + 3, b + 1]);
        }

        // Parete interna (-normale radiale)
        let base_in = pos.len() as u32;
        for i in 0..=segs {
            let u = i as f32 / segs as f32;
            let (s, c) = (u * TAU).sin_cos();
            pos.push([c * ri, s * ri, -hz]);
            nor.push([-c, -s, 0.0]);
            uv.push([u * 3.0, 0.0]);
            pos.push([c * ri, s * ri, hz]);
            nor.push([-c, -s, 0.0]);
            uv.push([u * 3.0, 1.0]);
        }
        for i in 0..segs {
            let b = base_in + i * 2;
            idx.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
        }

        // Tappo frontale (+Z) e posteriore (-Z)
        for &(z, nz, flip) in &[(hz, 1.0f32, false), (-hz, -1.0f32, true)] {
            let base_cap = pos.len() as u32;
            for i in 0..=segs {
                let u = i as f32 / segs as f32;
                let (s, c) = (u * TAU).sin_cos();
                pos.push([c * ri, s * ri, z]);
                nor.push([0.0, 0.0, nz]);
                uv.push([0.5 + 0.5 * c * (ri / ro), 0.5 + 0.5 * s * (ri / ro)]);
                pos.push([c * ro, s * ro, z]);
                nor.push([0.0, 0.0, nz]);
                uv.push([0.5 + 0.5 * c, 0.5 + 0.5 * s]);
            }
            for i in 0..segs {
                let b = base_cap + i * 2;
                if flip {
                    idx.extend_from_slice(&[b, b + 3, b + 1, b, b + 2, b + 3]);
                } else {
                    idx.extend_from_slice(&[b, b + 1, b + 3, b, b + 3, b + 2]);
                }
            }
        }

        Mesh::new(
            PrimitiveTopology::TriangleList,
            RenderAssetUsages::default(),
        )
        .with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, pos)
        .with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, nor)
        .with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, uv)
        .with_inserted_indices(Indices::U32(idx))
    }
}

impl Meshable for Extrusion<Annulus> {
    type Output = AnnulusExtrusionBuilder;
    fn mesh(&self) -> Self::Output {
        AnnulusExtrusionBuilder {
            shape: *self,
            resolution: 36,
        }
    }
}

impl From<Extrusion<Annulus>> for Mesh {
    fn from(e: Extrusion<Annulus>) -> Self {
        e.mesh().build()
    }
}
