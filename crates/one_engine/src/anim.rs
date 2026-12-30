//! Caricatore nativo `.gltf`/`.glb`, skinning scheletrico e macchina di interpolazione
//! delle animazioni (`AnimationClip`, `AnimationGraph`, `AnimationPlayer`, `AnimationTransitions`).

use crate::asset::{Asset, AssetId, AssetServer, Assets, Handle};
use crate::color::Color;
use crate::ecs::storage::Entity;
use crate::ecs::{
    App, Component, First, Plugin, PostUpdate, Query, Res, Resource, SystemSet, TransformSystems,
    Without, World,
};
use crate::foot_ik::FootIkRig;
use crate::image::{
    Image, ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
    ImageSamplerDescriptor, RenderAssetUsages,
};
use crate::math::{Mat4, Quat, Vec3};
use crate::mesh::{Indices, InverseBindposes, Mesh, Mesh3d, PrimitiveTopology, SkinnedMesh};
use crate::render::{AlphaMode, MeshMaterial3d, ShadingDomain, StandardMaterial};
use crate::time::Time;
use crate::transform::{ChildOf, Name, Transform, Visibility};
use hashbrown::HashMap;
use std::path::Path;
use std::time::Duration;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct AnimationSystems;
impl SystemSet for AnimationSystems {}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GltfAssetLabel {
    Scene(usize),
    Animation(usize),
}

impl GltfAssetLabel {
    pub fn from_asset(self, path: impl Into<String>) -> String {
        let p = path.into();
        match self {
            Self::Scene(i) => format!("{p}#Scene{i}"),
            Self::Animation(i) => format!("{p}#Animation{i}"),
        }
    }
}

/// Evento observer scatenato sulla radice `WorldAssetRoot` appena la gerarchia glTF è pronta.
#[derive(Clone, Copy, Debug)]
pub struct WorldInstanceReady {
    pub entity: Entity,
}

#[derive(Clone, Debug, Default)]
pub struct WorldAssetRoot(pub Handle<WorldAsset>);
impl Component for WorldAssetRoot {
    #[inline]
    fn on_insert(world: &mut crate::ecs::World, entity: Entity) {
        crate::transform::ensure_spatial_and_vis(world, entity);
    }
}

impl std::ops::Deref for WorldAssetRoot {
    type Target = Handle<WorldAsset>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct SpawnedWorldAsset;
impl Component for SpawnedWorldAsset {}

// --- Dati intermedi decodificati da `.gltf` / `.glb` ---

#[derive(Clone, Debug)]
pub enum GltfImageSource {
    AssetRelativePath(String),
    EmbeddedBytes(Vec<u8>),
}

#[derive(Clone, Debug)]
pub struct GltfMaterialDef {
    pub name: String,
    pub base_color: [f32; 4],
    pub base_color_tex: Option<usize>,
    pub normal_tex: Option<usize>,
    pub metallic_roughness_tex: Option<usize>,
    pub occlusion_tex: Option<usize>,
    pub metallic: f32,
    pub roughness: f32,
    pub double_sided: bool,
    pub alpha_mode: AlphaMode,
}

#[derive(Clone, Debug)]
pub struct GltfPrimitiveDef {
    pub mesh: Mesh,
    pub material: Option<usize>,
}

#[derive(Clone, Debug)]
pub struct GltfSkinDef {
    pub inverse_bind_matrices: Vec<Mat4>,
    pub joint_nodes: Vec<usize>,
}

#[derive(Clone, Debug)]
pub struct GltfNodeDef {
    pub name: Option<String>,
    pub transform: Transform,
    pub children: Vec<usize>,
    pub mesh: Option<usize>,
    pub skin: Option<usize>,
}

#[derive(Clone, Debug, Default)]
pub struct WorldAsset {
    pub images: Vec<GltfImageSource>,
    pub materials: Vec<GltfMaterialDef>,
    pub meshes: Vec<Vec<GltfPrimitiveDef>>,
    pub skins: Vec<GltfSkinDef>,
    pub nodes: Vec<GltfNodeDef>,
    pub root_nodes: Vec<usize>,
}

impl Asset for WorldAsset {}

// --- Clip d'animazione e campionamento keyframe (Step / Linear / CubicSpline) ---

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackInterpolation {
    Step,
    Linear,
    CubicSpline,
}

#[derive(Clone, Debug)]
pub enum ChannelValues {
    Translations(Vec<Vec3>),
    Rotations(Vec<Quat>),
    Scales(Vec<Vec3>),
}

#[derive(Clone, Debug)]
pub struct BoneChannel {
    pub bone_name: String,
    pub timestamps: Vec<f32>,
    pub interpolation: TrackInterpolation,
    pub values: ChannelValues,
}

#[derive(Clone, Debug, Default)]
pub struct AnimationClip {
    pub name: String,
    pub duration: f32,
    pub channels: Vec<BoneChannel>,
}

impl Asset for AnimationClip {}

impl AnimationClip {
    pub fn duration(&self) -> f32 {
        self.duration
    }
}

fn find_keyframe_segment(times: &[f32], t: f32) -> (usize, usize, f32) {
    if times.len() <= 1 || t <= times[0] {
        return (0, 0, 0.0);
    }
    let last = times.len() - 1;
    if t >= times[last] {
        return (last, last, 0.0);
    }
    let idx = times.partition_point(|&ts| ts <= t).saturating_sub(1);
    let next = (idx + 1).min(last);
    let dt = (times[next] - times[idx]).max(1e-6);
    let alpha = ((t - times[idx]) / dt).clamp(0.0, 1.0);
    (idx, next, alpha)
}

impl BoneChannel {
    pub fn sample_translation(&self, t: f32) -> Option<Vec3> {
        let ChannelValues::Translations(ref vals) = self.values else {
            return None;
        };
        if vals.is_empty() {
            return None;
        }
        let (i0, i1, alpha) = find_keyframe_segment(&self.timestamps, t);
        Some(match self.interpolation {
            TrackInterpolation::Step => vals[i0],
            TrackInterpolation::Linear => vals[i0].lerp(vals[i1], alpha),
            TrackInterpolation::CubicSpline => {
                if vals.len() >= (i1 + 1) * 3 {
                    let dt = (self.timestamps[i1] - self.timestamps[i0]).max(0.0);
                    let p0 = vals[i0 * 3 + 1];
                    let m0 = vals[i0 * 3 + 2] * dt;
                    let m1 = vals[i1 * 3] * dt;
                    let p1 = vals[i1 * 3 + 1];
                    let t2 = alpha * alpha;
                    let t3 = t2 * alpha;
                    p0 * (2.0 * t3 - 3.0 * t2 + 1.0)
                        + m0 * (t3 - 2.0 * t2 + alpha)
                        + p1 * (-2.0 * t3 + 3.0 * t2)
                        + m1 * (t3 - t2)
                } else {
                    vals[i0.min(vals.len() - 1)]
                }
            }
        })
    }

    pub fn sample_rotation(&self, t: f32) -> Option<Quat> {
        let ChannelValues::Rotations(ref vals) = self.values else {
            return None;
        };
        if vals.is_empty() {
            return None;
        }
        let (i0, i1, alpha) = find_keyframe_segment(&self.timestamps, t);
        Some(match self.interpolation {
            TrackInterpolation::Step => vals[i0],
            TrackInterpolation::Linear => vals[i0].slerp(vals[i1], alpha),
            TrackInterpolation::CubicSpline => {
                if vals.len() >= (i1 + 1) * 3 {
                    let p0 = vals[i0 * 3 + 1];
                    let p1 = vals[i1 * 3 + 1];
                    p0.slerp(p1, alpha)
                } else {
                    vals[i0.min(vals.len() - 1)]
                }
            }
        })
    }

    pub fn sample_scale(&self, t: f32) -> Option<Vec3> {
        let ChannelValues::Scales(ref vals) = self.values else {
            return None;
        };
        if vals.is_empty() {
            return None;
        }
        let (i0, i1, alpha) = find_keyframe_segment(&self.timestamps, t);
        Some(match self.interpolation {
            TrackInterpolation::Step => vals[i0],
            TrackInterpolation::Linear => vals[i0].lerp(vals[i1], alpha),
            TrackInterpolation::CubicSpline => {
                if vals.len() >= (i1 + 1) * 3 {
                    vals[i0 * 3 + 1].lerp(vals[i1 * 3 + 1], alpha)
                } else {
                    vals[i0.min(vals.len() - 1)]
                }
            }
        })
    }
}

// --- AnimationGraph, AnimationPlayer e AnimationTransitions ---

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AnimationNodeIndex(pub usize);

impl AnimationNodeIndex {
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Clone, Debug, Default)]
pub struct AnimationGraph {
    pub clips: Vec<Handle<AnimationClip>>,
}

impl Asset for AnimationGraph {}

impl AnimationGraph {
    pub fn from_clips(
        clips: impl IntoIterator<Item = Handle<AnimationClip>>,
    ) -> (Self, Vec<AnimationNodeIndex>) {
        let vec: Vec<Handle<AnimationClip>> = clips.into_iter().collect();
        let indices = (0..vec.len()).map(AnimationNodeIndex).collect();
        (Self { clips: vec }, indices)
    }

    pub fn clip(&self, node: AnimationNodeIndex) -> Option<&Handle<AnimationClip>> {
        self.clips.get(node.0)
    }
}

#[derive(Clone, Debug, Default)]
pub struct AnimationGraphHandle(pub Handle<AnimationGraph>);
impl Component for AnimationGraphHandle {}

impl std::ops::Deref for AnimationGraphHandle {
    type Target = Handle<AnimationGraph>;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Clone, Debug)]
pub struct ActiveAnimation {
    pub weight: f32,
    speed: f32,
    elapsed: f32,
    repeating: bool,
    paused: bool,
    finished: bool,
}

impl Default for ActiveAnimation {
    fn default() -> Self {
        Self {
            weight: 1.0,
            speed: 1.0,
            elapsed: 0.0,
            repeating: false,
            paused: false,
            finished: false,
        }
    }
}

impl ActiveAnimation {
    pub fn repeat(&mut self) -> &mut Self {
        self.repeating = true;
        self
    }

    pub fn is_repeating(&self) -> bool {
        self.repeating
    }

    pub fn replay(&mut self) -> &mut Self {
        self.elapsed = 0.0;
        self.finished = false;
        self
    }

    pub fn seek_to(&mut self, time: f32) -> &mut Self {
        self.elapsed = time.max(0.0);
        self
    }

    pub fn set_speed(&mut self, speed: f32) -> &mut Self {
        self.speed = speed;
        self
    }

    #[inline]
    pub fn speed(&self) -> f32 {
        self.speed
    }

    pub fn set_weight(&mut self, weight: f32) -> &mut Self {
        self.weight = weight.max(0.0);
        self
    }

    #[inline]
    pub fn weight(&self) -> f32 {
        self.weight
    }

    pub fn pause(&mut self) -> &mut Self {
        self.paused = true;
        self
    }

    pub fn resume(&mut self) -> &mut Self {
        self.paused = false;
        self
    }

    #[inline]
    pub fn is_paused(&self) -> bool {
        self.paused
    }

    #[inline]
    pub fn is_finished(&self) -> bool {
        self.finished
    }

    #[inline]
    pub fn seek_time(&self) -> f32 {
        self.elapsed
    }

    pub(crate) fn advance(&mut self, dt: f32, duration: f32) {
        if self.paused || duration <= 1e-6 {
            return;
        }
        self.elapsed += dt * self.speed;
        if self.repeating {
            self.elapsed = self.elapsed.rem_euclid(duration);
            self.finished = false;
        } else if self.elapsed >= duration {
            self.elapsed = duration;
            self.finished = true;
        } else if self.elapsed < 0.0 {
            self.elapsed = 0.0;
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct AnimationPlayer {
    active: HashMap<AnimationNodeIndex, ActiveAnimation>,
    /// Mappa pre-costruita `nome_osso -> Entity` per evitare ricerche ad albero a ogni frame.
    pub(crate) bone_targets: HashMap<String, (Entity, Transform)>,
}

impl Component for AnimationPlayer {}

impl AnimationPlayer {
    pub fn play(&mut self, animation: AnimationNodeIndex) -> &mut ActiveAnimation {
        self.active.entry(animation).or_default()
    }

    pub fn start(&mut self, animation: AnimationNodeIndex) -> &mut ActiveAnimation {
        let entry = self.active.entry(animation).or_default();
        entry.replay();
        entry
    }

    pub fn stop(&mut self, animation: AnimationNodeIndex) -> &mut Self {
        self.active.remove(&animation);
        self
    }

    pub fn stop_all(&mut self) -> &mut Self {
        self.active.clear();
        self
    }

    pub fn is_playing_animation(&self, animation: AnimationNodeIndex) -> bool {
        self.active.contains_key(&animation)
    }

    pub fn all_paused(&self) -> bool {
        self.active.values().all(ActiveAnimation::is_paused)
    }

    pub fn pause_all(&mut self) -> &mut Self {
        for anim in self.active.values_mut() {
            anim.pause();
        }
        self
    }

    pub fn resume_all(&mut self) -> &mut Self {
        for anim in self.active.values_mut() {
            anim.resume();
        }
        self
    }

    pub fn animation(&self, animation: AnimationNodeIndex) -> Option<&ActiveAnimation> {
        self.active.get(&animation)
    }

    pub fn animation_mut(&mut self, animation: AnimationNodeIndex) -> Option<&mut ActiveAnimation> {
        self.active.get_mut(&animation)
    }

    pub fn playing_animations(
        &self,
    ) -> impl Iterator<Item = (&AnimationNodeIndex, &ActiveAnimation)> {
        self.active.iter()
    }
}

#[derive(Clone, Debug)]
struct FadingOut {
    animation: AnimationNodeIndex,
    current_weight: f32,
    weight_decline_per_sec: f32,
}

#[derive(Clone, Debug, Default)]
pub struct AnimationTransitions {
    main_animation: Option<AnimationNodeIndex>,
    transitions: Vec<FadingOut>,
}

impl Component for AnimationTransitions {}

impl AnimationTransitions {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn get_main_animation(&self) -> Option<AnimationNodeIndex> {
        self.main_animation
    }

    pub fn play<'p>(
        &mut self,
        player: &'p mut AnimationPlayer,
        new_animation: AnimationNodeIndex,
        transition_duration: Duration,
    ) -> &'p mut ActiveAnimation {
        if let Some(old_node) = self.main_animation.replace(new_animation)
            && old_node != new_animation
        {
            if transition_duration.is_zero() {
                player.stop(old_node);
            } else if let Some(old_active) = player.animation(old_node) {
                let w = old_active.weight;
                if w > 1e-4 {
                    self.transitions.retain(|t| t.animation != old_node);
                    self.transitions.push(FadingOut {
                        animation: old_node,
                        current_weight: w,
                        weight_decline_per_sec: 1.0 / transition_duration.as_secs_f32().max(1e-4),
                    });
                } else {
                    player.stop(old_node);
                }
            }
        }

        // Se la nuova animazione stava sfumando in uscita, la rimuove dalle transizioni uscenti.
        self.transitions.retain(|t| t.animation != new_animation);
        if transition_duration.is_zero() {
            for t in self.transitions.drain(..) {
                player.stop(t.animation);
            }
        }

        let active = player.start(new_animation);
        active.weight = 1.0;
        active
    }

    pub(crate) fn update_weights(&mut self, player: &mut AnimationPlayer, dt: f32) {
        let mut remaining_weight = 1.0f32;
        // Le transizioni più recenti hanno priorità nel budget dei pesi (come in Bevy).
        for tr in self.transitions.iter_mut().rev() {
            tr.current_weight = (tr.current_weight - tr.weight_decline_per_sec * dt).max(0.0);
            let layer_w = tr.current_weight * remaining_weight;
            remaining_weight = (remaining_weight - layer_w).max(0.0);
            if let Some(anim) = player.animation_mut(tr.animation) {
                anim.weight = layer_w;
            }
        }
        // Ferma e rimuove le clip la cui dissolvenza è terminata.
        self.transitions.retain(|tr| {
            if tr.current_weight <= 1e-4 {
                player.stop(tr.animation);
                false
            } else {
                true
            }
        });
        if let Some(main) = self.main_animation
            && let Some(anim) = player.animation_mut(main)
        {
            anim.weight = remaining_weight;
        }
    }
}

// --- Decodifica file `.gltf` / `.glb` da disco senza dipendenze esterne di rete ---

fn read_gltf_buffers(
    doc: &gltf::Document,
    base_dir: &Path,
    mut blob: Option<Vec<u8>>,
) -> Result<Vec<Vec<u8>>, String> {
    let mut buffers = Vec::with_capacity(doc.buffers().len());
    for buf in doc.buffers() {
        match buf.source() {
            gltf::buffer::Source::Bin => {
                let data = blob
                    .take()
                    .ok_or_else(|| "file glTF richiede chunk binario GLB assente".to_string())?;
                buffers.push(data);
            }
            gltf::buffer::Source::Uri(uri) => {
                let full = base_dir.join(uri);
                let data = std::fs::read(&full).map_err(|e| {
                    format!("impossibile leggere buffer glTF {}: {e}", full.display())
                })?;
                buffers.push(data);
            }
        }
    }
    Ok(buffers)
}

pub fn load_gltf_animation_clip(path: &Path, anim_index: usize) -> Result<AnimationClip, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("impossibile leggere {}: {e}", path.display()))?;
    let gltf = gltf::Gltf::from_slice(&bytes)
        .map_err(|e| format!("formato glTF non valido in {}: {e}", path.display()))?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let buffers = read_gltf_buffers(&gltf.document, base_dir, gltf.blob)?;

    let anim = gltf.document.animations().nth(anim_index).ok_or_else(|| {
        format!(
            "animazione #{anim_index} non presente in {}",
            path.display()
        )
    })?;

    let mut duration = 0.0f32;
    let mut channels = Vec::new();

    for ch in anim.channels() {
        let target_node = ch.target().node();
        let Some(bone_name) = target_node.name().map(str::to_string) else {
            continue;
        };
        let reader = ch.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let Some(inputs) = reader.read_inputs() else {
            continue;
        };
        let timestamps: Vec<f32> = inputs.collect();
        if let Some(&last_t) = timestamps.last() {
            duration = duration.max(last_t);
        }
        let interpolation = match ch.sampler().interpolation() {
            gltf::animation::Interpolation::Step => TrackInterpolation::Step,
            gltf::animation::Interpolation::Linear => TrackInterpolation::Linear,
            gltf::animation::Interpolation::CubicSpline => TrackInterpolation::CubicSpline,
        };
        let Some(outputs) = reader.read_outputs() else {
            continue;
        };
        let values = match outputs {
            gltf::animation::util::ReadOutputs::Translations(it) => {
                ChannelValues::Translations(it.map(Vec3::from_array).collect())
            }
            gltf::animation::util::ReadOutputs::Rotations(it) => ChannelValues::Rotations(
                it.into_f32()
                    .map(|q| Quat::from_array(q).normalize())
                    .collect(),
            ),
            gltf::animation::util::ReadOutputs::Scales(it) => {
                ChannelValues::Scales(it.map(Vec3::from_array).collect())
            }
            gltf::animation::util::ReadOutputs::MorphTargetWeights(_) => continue,
        };
        channels.push(BoneChannel {
            bone_name,
            timestamps,
            interpolation,
            values,
        });
    }

    Ok(AnimationClip {
        name: anim.name().unwrap_or("").to_string(),
        duration,
        channels,
    })
}

fn asset_relative_uri(gltf_path: &Path, uri: &str) -> String {
    let joined = gltf_path
        .parent()
        .unwrap_or_else(|| Path::new(""))
        .join(uri);
    let s = joined.to_string_lossy().replace('\\', "/");
    if let Some((_, after)) = s.split_once("assets/") {
        after.to_string()
    } else {
        s
    }
}

pub fn load_gltf_scene_asset(path: &Path, scene_index: usize) -> Result<WorldAsset, String> {
    let bytes =
        std::fs::read(path).map_err(|e| format!("impossibile leggere {}: {e}", path.display()))?;
    let gltf = gltf::Gltf::from_slice(&bytes)
        .map_err(|e| format!("formato glTF non valido in {}: {e}", path.display()))?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let buffers = read_gltf_buffers(&gltf.document, base_dir, gltf.blob)?;

    let mut images = Vec::new();
    for img in gltf.document.images() {
        match img.source() {
            gltf::image::Source::Uri { uri, .. } => {
                images.push(GltfImageSource::AssetRelativePath(asset_relative_uri(
                    path, uri,
                )));
            }
            gltf::image::Source::View { view, .. } => {
                let buf = &buffers[view.buffer().index()];
                let start = view.offset();
                let end = start + view.length();
                images.push(GltfImageSource::EmbeddedBytes(buf[start..end].to_vec()));
            }
        }
    }

    let mut materials = Vec::new();
    for mat in gltf.document.materials() {
        let pbr = mat.pbr_metallic_roughness();
        let alpha_mode = match mat.alpha_mode() {
            gltf::material::AlphaMode::Opaque => AlphaMode::Opaque,
            gltf::material::AlphaMode::Mask => AlphaMode::Mask(mat.alpha_cutoff().unwrap_or(0.5)),
            gltf::material::AlphaMode::Blend => AlphaMode::Blend,
        };
        materials.push(GltfMaterialDef {
            name: mat.name().unwrap_or("").to_string(),
            base_color: pbr.base_color_factor(),
            base_color_tex: pbr
                .base_color_texture()
                .map(|t| t.texture().source().index()),
            normal_tex: mat.normal_texture().map(|t| t.texture().source().index()),
            metallic_roughness_tex: pbr
                .metallic_roughness_texture()
                .map(|t| t.texture().source().index()),
            occlusion_tex: mat
                .occlusion_texture()
                .map(|t| t.texture().source().index()),
            metallic: pbr.metallic_factor(),
            roughness: pbr.roughness_factor(),
            double_sided: mat.double_sided(),
            alpha_mode,
        });
    }

    let mut meshes = Vec::new();
    for gmesh in gltf.document.meshes() {
        let mut prims = Vec::new();
        for prim in gmesh.primitives() {
            let reader = prim.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
            let Some(pos_iter) = reader.read_positions() else {
                continue;
            };
            let positions: Vec<[f32; 3]> = pos_iter.collect();
            let mut mesh = Mesh::new(
                PrimitiveTopology::TriangleList,
                RenderAssetUsages::default(),
            );
            mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, positions);

            if let Some(norms) = reader.read_normals() {
                mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, norms.collect::<Vec<[f32; 3]>>());
            }
            if let Some(uvs) = reader.read_tex_coords(0) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_UV_0,
                    uvs.into_f32().collect::<Vec<[f32; 2]>>(),
                );
            }
            if let Some(tans) = reader.read_tangents() {
                mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tans.collect::<Vec<[f32; 4]>>());
            }
            if let Some(cols) = reader.read_colors(0) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_COLOR,
                    cols.into_rgba_f32().collect::<Vec<[f32; 4]>>(),
                );
            }
            if let Some(joints) = reader.read_joints(0) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_JOINT_INDEX,
                    joints.into_u16().collect::<Vec<[u16; 4]>>(),
                );
            }
            if let Some(weights) = reader.read_weights(0) {
                mesh.insert_attribute(
                    Mesh::ATTRIBUTE_JOINT_WEIGHT,
                    weights.into_f32().collect::<Vec<[f32; 4]>>(),
                );
            }
            if let Some(indices) = reader.read_indices() {
                mesh.insert_indices(Indices::U32(indices.into_u32().collect()));
            }
            if !mesh.contains_attribute(Mesh::ATTRIBUTE_NORMAL) {
                mesh.compute_smooth_normals();
            }
            if !mesh.contains_attribute(Mesh::ATTRIBUTE_TANGENT)
                && mesh.contains_attribute(Mesh::ATTRIBUTE_UV_0)
            {
                let _ = mesh.generate_tangents();
            }
            prims.push(GltfPrimitiveDef {
                mesh,
                material: prim.material().index(),
            });
        }
        meshes.push(prims);
    }

    let mut skins = Vec::new();
    for skin in gltf.document.skins() {
        let reader = skin.reader(|b| buffers.get(b.index()).map(Vec::as_slice));
        let joint_nodes: Vec<usize> = skin.joints().map(|j| j.index()).collect();
        let inverse_bind_matrices: Vec<Mat4> = match reader.read_inverse_bind_matrices() {
            Some(it) => it.map(|m| Mat4::from_cols_array_2d(&m)).collect(),
            None => vec![Mat4::IDENTITY; joint_nodes.len()],
        };
        skins.push(GltfSkinDef {
            inverse_bind_matrices,
            joint_nodes,
        });
    }

    let mut nodes = Vec::new();
    for node in gltf.document.nodes() {
        let (t, r, s) = node.transform().decomposed();
        nodes.push(GltfNodeDef {
            name: node.name().map(str::to_string),
            transform: Transform {
                translation: Vec3::from_array(t),
                rotation: Quat::from_array(r).normalize(),
                scale: Vec3::from_array(s),
            },
            children: node.children().map(|c| c.index()).collect(),
            mesh: node.mesh().map(|m| m.index()),
            skin: node.skin().map(|sk| sk.index()),
        });
    }

    let scene = gltf
        .document
        .scenes()
        .nth(scene_index)
        .or_else(|| gltf.document.default_scene())
        .ok_or_else(|| format!("nessuna scena trovata in {}", path.display()))?;
    let root_nodes: Vec<usize> = scene.nodes().map(|n| n.index()).collect();

    Ok(WorldAsset {
        images,
        materials,
        meshes,
        skins,
        nodes,
        root_nodes,
    })
}

// --- Cache condivisa GPU per evitare duplicazione di mesh/texture/bindpose fra decine di NPC ---

struct CachedSceneHandles {
    materials: Vec<Handle<StandardMaterial>>,
    default_material: Handle<StandardMaterial>,
    meshes: Vec<Vec<(Handle<Mesh>, Option<usize>)>>,
    inv_bindposes: Vec<Handle<InverseBindposes>>,
}

#[derive(Default)]
struct GltfRuntimeCache {
    scenes: HashMap<AssetId<WorldAsset>, CachedSceneHandles>,
}
impl Resource for GltfRuntimeCache {}

fn prepare_scene_handles(
    scene_id: AssetId<WorldAsset>,
    scene: &WorldAsset,
    world: &mut World,
) -> CachedSceneHandles {
    let server = world.resource::<AssetServer>().clone();
    let repeat_sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::Repeat,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        anisotropy_clamp: 16,
        ..Default::default()
    });

    let load_img = |img_idx: usize, is_srgb: bool, world: &mut World| -> Option<Handle<Image>> {
        let src = scene.images.get(img_idx)?;
        match src {
            GltfImageSource::AssetRelativePath(rel) => {
                let samp = repeat_sampler.clone();
                Some(
                    server
                        .load_builder()
                        .with_settings(move |s: &mut ImageLoaderSettings| {
                            s.is_srgb = is_srgb;
                            s.sampler = samp;
                            s.asset_usage = RenderAssetUsages::RENDER_WORLD;
                        })
                        .load::<Image>(rel.clone()),
                )
            }
            GltfImageSource::EmbeddedBytes(bytes) => {
                let settings = ImageLoaderSettings {
                    is_srgb,
                    sampler: repeat_sampler.clone(),
                    asset_usage: RenderAssetUsages::RENDER_WORLD,
                };
                let img = Image::load_from_bytes(bytes, &settings).ok()?;
                Some(world.resource_mut::<Assets<Image>>().add(img))
            }
        }
    };

    let mut mat_handles = Vec::with_capacity(scene.materials.len());
    for m in &scene.materials {
        let domain = ShadingDomain::from_material_name(&m.name);
        let base_color_texture = m.base_color_tex.and_then(|i| load_img(i, true, world));
        let normal_map_texture = m.normal_tex.and_then(|i| load_img(i, false, world));
        let metallic_roughness_texture = m
            .metallic_roughness_tex
            .and_then(|i| load_img(i, false, world));
        let occlusion_texture = m
            .occlusion_tex
            .and_then(|i| load_img(i, false, world))
            .or_else(|| metallic_roughness_texture.clone());

        let (subsurface_strength, sheen_strength, clearcoat, anisotropy_strength, roughness) =
            match domain {
                ShadingDomain::Skin => (0.65, 0.08, 0.0, 0.0, m.roughness.clamp(0.38, 0.62)),
                ShadingDomain::Cloth => (0.0, 0.45, 0.0, 0.0, m.roughness.max(0.68)),
                ShadingDomain::Hair => (0.12, 0.15, 0.0, 0.72, m.roughness.clamp(0.35, 0.65)),
                ShadingDomain::Eye => (0.15, 0.0, 0.92, 0.0, 0.08),
                ShadingDomain::Foliage => (0.55, 0.0, 0.0, 0.0, m.roughness),
                ShadingDomain::Standard => (0.0, 0.0, 0.0, 0.0, m.roughness),
            };

        let std_mat = StandardMaterial {
            base_color: Color::srgba(
                m.base_color[0],
                m.base_color[1],
                m.base_color[2],
                m.base_color[3],
            ),
            base_color_texture,
            normal_map_texture,
            metallic_roughness_texture,
            occlusion_texture,
            metallic: m.metallic,
            perceptual_roughness: roughness,
            double_sided: m.double_sided,
            cull_mode: if m.double_sided {
                None
            } else {
                Some(wgpu::Face::Back)
            },
            alpha_mode: m.alpha_mode,
            shading_domain: domain,
            subsurface_strength,
            sheen_strength,
            clearcoat,
            clearcoat_perceptual_roughness: 0.06,
            anisotropy_strength,
            ..Default::default()
        };
        mat_handles.push(
            world
                .resource_mut::<Assets<StandardMaterial>>()
                .add(std_mat),
        );
    }

    let default_material = world
        .resource_mut::<Assets<StandardMaterial>>()
        .add(StandardMaterial::default());

    let mut mesh_handles = Vec::with_capacity(scene.meshes.len());
    for prim_list in &scene.meshes {
        let mut list = Vec::with_capacity(prim_list.len());
        for prim in prim_list {
            let h = world.resource_mut::<Assets<Mesh>>().add(prim.mesh.clone());
            list.push((h, prim.material));
        }
        mesh_handles.push(list);
    }

    let mut inv_bindposes = Vec::with_capacity(scene.skins.len());
    for sk in &scene.skins {
        let h = world
            .resource_mut::<Assets<InverseBindposes>>()
            .add(InverseBindposes(sk.inverse_bind_matrices.clone()));
        inv_bindposes.push(h);
    }

    let cached = CachedSceneHandles {
        materials: mat_handles,
        default_material,
        meshes: mesh_handles,
        inv_bindposes,
    };

    world.resource_mut::<GltfRuntimeCache>().scenes.insert(
        scene_id,
        CachedSceneHandles {
            materials: cached.materials.clone(),
            default_material: cached.default_material.clone(),
            meshes: cached.meshes.clone(),
            inv_bindposes: cached.inv_bindposes.clone(),
        },
    );
    cached
}

pub fn instantiate_pending_scenes(world: &mut World) {
    let pending: Vec<(Entity, Handle<WorldAsset>)> = {
        let q = world.query_filtered::<(Entity, &WorldAssetRoot), Without<SpawnedWorldAsset>>();
        q.iter(world).map(|(e, r)| (e, r.0.clone())).collect()
    };
    if pending.is_empty() {
        return;
    }

    for (root_entity, handle) in pending {
        if !world.is_alive(root_entity) {
            continue;
        }
        let Some(scene) = world.resource::<Assets<WorldAsset>>().get(&handle).cloned() else {
            continue;
        };

        world.init_resource::<GltfRuntimeCache>();
        let handles = if let Some(c) = world
            .resource::<GltfRuntimeCache>()
            .scenes
            .get(&handle.id())
        {
            CachedSceneHandles {
                materials: c.materials.clone(),
                default_material: c.default_material.clone(),
                meshes: c.meshes.clone(),
                inv_bindposes: c.inv_bindposes.clone(),
            }
        } else {
            prepare_scene_handles(handle.id(), &scene, world)
        };

        // Pre-alloca un'entità per ciascun nodo della scena glTF.
        let mut node_entities = Vec::with_capacity(scene.nodes.len());
        for _ in 0..scene.nodes.len() {
            node_entities.push(world.allocate_entity());
        }

        let mut bone_targets: HashMap<String, (Entity, Transform)> = HashMap::new();
        for (idx, ndef) in scene.nodes.iter().enumerate() {
            let e = node_entities[idx];
            world.insert_component(e, ndef.transform);
            world.insert_component(e, Visibility::Inherited);
            if let Some(ref name) = ndef.name {
                world.insert_component(e, Name::new(name.clone()));
                bone_targets.insert(name.clone(), (e, ndef.transform));
            }
        }

        // Collega la gerarchia padre-figlio.
        for &r_idx in &scene.root_nodes {
            if let Some(&e) = node_entities.get(r_idx) {
                world.insert_component(e, ChildOf(root_entity));
            }
        }
        for (idx, ndef) in scene.nodes.iter().enumerate() {
            let parent_e = node_entities[idx];
            for &c_idx in &ndef.children {
                if let Some(&child_e) = node_entities.get(c_idx) {
                    world.insert_component(child_e, ChildOf(parent_e));
                }
            }
        }

        // Attacca mesh, materiali e SkinnedMesh.
        for (idx, ndef) in scene.nodes.iter().enumerate() {
            let node_e = node_entities[idx];
            let Some(mesh_idx) = ndef.mesh else {
                continue;
            };
            let Some(prims) = handles.meshes.get(mesh_idx) else {
                continue;
            };
            let skinned = ndef.skin.and_then(|skin_idx| {
                let skin_def = scene.skins.get(skin_idx)?;
                let inv_h = handles.inv_bindposes.get(skin_idx)?.clone();
                let joints: Vec<Entity> = skin_def
                    .joint_nodes
                    .iter()
                    .filter_map(|&j| node_entities.get(j).copied())
                    .collect();
                Some(SkinnedMesh {
                    inverse_bindposes: inv_h,
                    joints,
                })
            });

            if prims.len() == 1 {
                let (ref mh, mat_idx) = prims[0];
                let mat_h = mat_idx
                    .and_then(|mi| handles.materials.get(mi).cloned())
                    .unwrap_or_else(|| handles.default_material.clone());
                world.insert_component(node_e, Mesh3d(mh.clone()));
                world.insert_component(node_e, MeshMaterial3d(mat_h));
                if let Some(sk) = skinned {
                    world.insert_component(node_e, sk);
                }
            } else {
                for (mh, mat_idx) in prims {
                    let mat_h = mat_idx
                        .and_then(|mi| handles.materials.get(mi).cloned())
                        .unwrap_or_else(|| handles.default_material.clone());
                    let sub = world.allocate_entity();
                    world.insert_component(sub, ChildOf(node_e));
                    world.insert_component(sub, Transform::IDENTITY);
                    world.insert_component(sub, Visibility::Inherited);
                    world.insert_component(sub, Mesh3d(mh.clone()));
                    world.insert_component(sub, MeshMaterial3d(mat_h));
                    if let Some(ref sk) = skinned {
                        world.insert_component(sub, sk.clone());
                    }
                }
            }
        }

        // Individua il nodo Armature (o il primo nodo radice) su cui montare `AnimationPlayer`.
        let player_node = scene
            .root_nodes
            .first()
            .and_then(|&ri| node_entities.get(ri).copied())
            .unwrap_or(root_entity);

        // Registra Foot-IK automatico se lo scheletro possiede la catena pelvi + gambe umanoide.
        if let (
            Some(&(pelvis, pelvis_rest)),
            Some(&(thigh_l, _)),
            Some(&(calf_l, _)),
            Some(&(foot_l, _)),
            Some(&(thigh_r, _)),
            Some(&(calf_r, _)),
            Some(&(foot_r, _)),
        ) = (
            bone_targets.get("pelvis"),
            bone_targets.get("thigh_l"),
            bone_targets.get("calf_l"),
            bone_targets.get("foot_l"),
            bone_targets.get("thigh_r"),
            bone_targets.get("calf_r"),
            bone_targets.get("foot_r"),
        ) {
            world.insert_component(
                root_entity,
                FootIkRig::new(
                    pelvis,
                    pelvis_rest.translation,
                    [thigh_l, calf_l, foot_l],
                    [thigh_r, calf_r, foot_r],
                ),
            );
        }

        world.insert_component(
            player_node,
            AnimationPlayer {
                active: HashMap::new(),
                bone_targets,
            },
        );
        world.insert_component(root_entity, SpawnedWorldAsset);
        world.propagate_transforms();
        world.trigger_targets(
            WorldInstanceReady {
                entity: root_entity,
            },
            root_entity,
        );
    }
}

/// Avanza e fonde in cross-fade (LERP traslazione/scala, SLERP rotazioni) tutte le clip attive.
#[allow(clippy::type_complexity)]
pub fn evaluate_animations(
    time: Res<Time>,
    graphs: Res<Assets<AnimationGraph>>,
    clips: Res<Assets<AnimationClip>>,
    mut players: Query<(
        &mut AnimationPlayer,
        Option<&AnimationGraphHandle>,
        Option<&mut AnimationTransitions>,
    )>,
    mut transforms: Query<&mut Transform>,
) {
    let dt = time.delta_secs();
    for (mut player, graph_handle, transitions) in &mut players {
        if player.active.is_empty() {
            continue;
        }
        let Some(gh) = graph_handle.and_then(|h| graphs.get(&h.0)) else {
            continue;
        };

        if let Some(mut tr) = transitions {
            tr.update_weights(&mut player, dt);
        }

        // 1. Avanza i cursori temporali delle clip attive.
        let active_nodes: Vec<AnimationNodeIndex> = player.active.keys().copied().collect();
        let mut weighted_clips: Vec<(&AnimationClip, f32, f32)> =
            Vec::with_capacity(active_nodes.len());

        for node in active_nodes {
            let Some(clip_h) = gh.clip(node) else {
                continue;
            };
            let Some(clip) = clips.get(clip_h) else {
                continue;
            };
            if let Some(active) = player.active.get_mut(&node) {
                active.advance(dt, clip.duration);
                if active.weight > 1e-4 {
                    weighted_clips.push((clip, active.elapsed, active.weight));
                }
            }
        }

        if weighted_clips.is_empty() {
            continue;
        }

        // 2. Fonde per osso partendo dalla posa di riposo dei soli canali toccati.
        let mut bone_accum: HashMap<Entity, (Vec3, f32, Quat, f32, Vec3, f32, Transform)> =
            HashMap::with_capacity(player.bone_targets.len());

        for &(clip, t, w) in &weighted_clips {
            for ch in &clip.channels {
                let Some(&(bone_e, rest_t)) = player.bone_targets.get(&ch.bone_name) else {
                    continue;
                };
                let entry = bone_accum.entry(bone_e).or_insert((
                    Vec3::ZERO,
                    0.0,
                    Quat::IDENTITY,
                    0.0,
                    Vec3::ZERO,
                    0.0,
                    rest_t,
                ));
                if let Some(tr_val) = ch.sample_translation(t) {
                    entry.0 += tr_val * w;
                    entry.1 += w;
                }
                if let Some(rot_val) = ch.sample_rotation(t) {
                    if entry.3 <= 1e-5 {
                        entry.2 = rot_val;
                        entry.3 = w;
                    } else {
                        let total = entry.3 + w;
                        let blend = w / total;
                        // Emisfero coerente per SLERP multi-clip senza inversione.
                        let aligned = if entry.2.dot(rot_val) < 0.0 {
                            -rot_val
                        } else {
                            rot_val
                        };
                        entry.2 = entry.2.slerp(aligned, blend).normalize();
                        entry.3 = total;
                    }
                }
                if let Some(sc_val) = ch.sample_scale(t) {
                    entry.4 += sc_val * w;
                    entry.5 += w;
                }
            }
        }

        for (bone_e, (t_sum, t_w, rot, r_w, s_sum, s_w, rest)) in bone_accum {
            if let Ok(mut local) = transforms.get_mut(bone_e) {
                if t_w > 1e-4 {
                    let anim_t = t_sum / t_w;
                    local.translation = if t_w < 0.999 {
                        rest.translation.lerp(anim_t, t_w.clamp(0.0, 1.0))
                    } else {
                        anim_t
                    };
                }
                if r_w > 1e-4 {
                    local.rotation = if r_w < 0.999 {
                        let aligned = if rest.rotation.dot(rot) < 0.0 {
                            -rot
                        } else {
                            rot
                        };
                        rest.rotation
                            .slerp(aligned, r_w.clamp(0.0, 1.0))
                            .normalize()
                    } else {
                        rot
                    };
                }
                if s_w > 1e-4 {
                    let anim_s = s_sum / s_w;
                    local.scale = if s_w < 0.999 {
                        rest.scale.lerp(anim_s, s_w.clamp(0.0, 1.0))
                    } else {
                        anim_s
                    };
                }
            }
        }
    }
}

fn propagate_transforms_system(world: &mut World) {
    world.propagate_transforms();
}

#[derive(Clone, Copy, Debug, Default)]
pub struct AnimationPlugin;

impl Plugin for AnimationPlugin {
    fn build(&self, app: &mut App) {
        use crate::ecs::IntoScheduleConfigs;
        app.init_resource::<GltfRuntimeCache>()
            .add_systems(
                First,
                instantiate_pending_scenes.after(crate::asset::flush_asset_server),
            )
            .add_systems(
                PostUpdate,
                evaluate_animations
                    .in_set(AnimationSystems)
                    .before(TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                crate::foot_ik::solve_character_foot_ik
                    .after(AnimationSystems)
                    .before(TransformSystems::Propagate),
            )
            .add_systems(
                PostUpdate,
                propagate_transforms_system.in_set(TransformSystems::Propagate),
            );
    }
}

pub mod world_serialization {
    pub use crate::anim::WorldInstanceReady;
}
