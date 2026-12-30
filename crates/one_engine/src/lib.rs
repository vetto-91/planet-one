//! **OneEngine** — Motore di gioco 3D completo in Rust (`wgpu`/Vulkan, ECS sparse-set, fisica 3D,
//! animazioni glTF + Foot-IK, renderer PBR HDR Forward+, audio spaziale 3D e UI `egui`).

extern crate self as one_engine;

pub mod anim;
pub mod asset;
pub mod audio;
pub mod color;
pub mod diagnostic;
pub mod ecs;
pub mod foot_ik;
pub mod gizmos;
pub mod image;
pub mod input;
pub mod log;
pub mod math;
pub mod mesh;
pub mod physics;
pub mod render;
pub mod time;
pub mod transform;
pub mod ui;
pub mod window;

pub use one_engine_macros::{
    AsBindGroup, Asset, Component, Message, Reflect, Resource, States, SystemParam,
};

pub mod app {
    pub use crate::anim::AnimationSystems;
    pub use crate::ecs::{
        App, AppLabel, First, FixedUpdate, Last, Plugin, Plugins, PostUpdate, PreStartup,
        PreUpdate, RunFixedMainLoop, Startup, StateTransition, SubApp, Update,
    };
    pub use crate::window::{AppExit, ScheduleRunnerPlugin};
}

pub use crate::anim::world_serialization;
pub use crate::physics::picking;
pub use crate::render::{anti_alias, camera, core_pipeline, light, pbr, post_process, shader};

pub mod winit {
    pub use crate::window::WinitPlugin;
}

pub mod gilrs {
    pub use crate::window::GilrsPlugin;
}

pub mod platform {
    pub mod collections {
        pub use hashbrown::{HashMap, HashSet};
    }
}

pub mod tasks {
    pub fn block_on<T>(future: impl std::future::Future<Output = T>) -> T {
        futures_lite::future::block_on(future)
    }
}

/// Gruppo predefinito di plugin del motore (`DefaultPlugins` e `MinimalPlugins`).
#[derive(Clone, Copy, Debug, Default)]
pub struct DefaultPlugins;

#[derive(Clone)]
pub struct DefaultPluginsConfig {
    pub log: Option<crate::log::LogPlugin>,
    pub window: Option<crate::window::WindowPlugin>,
    pub audio: Option<crate::audio::AudioPlugin>,
    pub winit_enabled: bool,
    pub schedule_runner: Option<crate::window::ScheduleRunnerPlugin>,
}

impl Default for DefaultPluginsConfig {
    fn default() -> Self {
        Self {
            log: Some(crate::log::LogPlugin::default()),
            window: Some(crate::window::WindowPlugin::default()),
            audio: Some(crate::audio::AudioPlugin::default()),
            winit_enabled: true,
            schedule_runner: None,
        }
    }
}

pub trait ConfigurableDefaultPlugin {
    fn apply_to_defaults(self, defaults: &mut DefaultPluginsConfig);
}

impl ConfigurableDefaultPlugin for crate::log::LogPlugin {
    fn apply_to_defaults(self, defaults: &mut DefaultPluginsConfig) {
        defaults.log = Some(self);
    }
}

impl ConfigurableDefaultPlugin for crate::window::WindowPlugin {
    fn apply_to_defaults(self, defaults: &mut DefaultPluginsConfig) {
        defaults.window = Some(self);
    }
}

impl ConfigurableDefaultPlugin for crate::audio::AudioPlugin {
    fn apply_to_defaults(self, defaults: &mut DefaultPluginsConfig) {
        defaults.audio = Some(self);
    }
}

impl DefaultPlugins {
    pub fn set(self, plugin: impl ConfigurableDefaultPlugin) -> DefaultPluginsConfig {
        DefaultPluginsConfig::default().set(plugin)
    }

    pub fn disable<P: 'static>(self) -> DefaultPluginsConfig {
        DefaultPluginsConfig::default().disable::<P>()
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(self, runner: crate::window::ScheduleRunnerPlugin) -> DefaultPluginsConfig {
        DefaultPluginsConfig::default().add(runner)
    }
}

impl DefaultPluginsConfig {
    pub fn set(mut self, plugin: impl ConfigurableDefaultPlugin) -> Self {
        plugin.apply_to_defaults(&mut self);
        self
    }

    pub fn disable<P: 'static>(mut self) -> Self {
        if std::any::TypeId::of::<P>() == std::any::TypeId::of::<crate::window::WinitPlugin>() {
            self.winit_enabled = false;
        } else if std::any::TypeId::of::<P>() == std::any::TypeId::of::<crate::audio::AudioPlugin>()
        {
            self.audio = None;
        } else if std::any::TypeId::of::<P>() == std::any::TypeId::of::<crate::log::LogPlugin>() {
            self.log = None;
        }
        self
    }

    #[allow(clippy::should_implement_trait)]
    pub fn add(mut self, runner: crate::window::ScheduleRunnerPlugin) -> Self {
        self.schedule_runner = Some(runner);
        self
    }
}

impl crate::ecs::Plugin for DefaultPlugins {
    fn build(&self, app: &mut crate::ecs::App) {
        DefaultPluginsConfig::default().build(app);
    }
}

impl crate::ecs::Plugin for DefaultPluginsConfig {
    fn build(&self, app: &mut crate::ecs::App) {
        if let Some(ref log_p) = self.log {
            app.add_plugins(crate::log::LogPlugin {
                level: log_p.level,
                filter: log_p.filter.clone(),
                fmt_layer: log_p.fmt_layer,
            });
        }
        app.init_message::<crate::window::AppExit>()
            .init_resource::<crate::color::ClearColor>()
            .init_resource::<crate::render::GlobalAmbientLight>()
            .init_resource::<crate::render::DirectionalLightShadowMap>()
            .init_resource::<crate::render::PointLightShadowMap>()
            .init_resource::<crate::render::WireframeConfig>()
            .init_resource::<crate::render::AtmosphereRenderSettings>()
            .init_resource::<crate::render::GpuGrassSettings>()
            .init_resource::<crate::render::TerrainSplatResources>()
            .init_resource::<crate::render::RenderFrameStats>();
        app.add_plugins((
            crate::asset::AssetPlugin,
            crate::anim::AnimationPlugin,
            crate::gizmos::GizmoPlugin,
        ));
        if let Some(ref win_p) = self.window {
            app.add_plugins(win_p.clone());
        } else {
            app.add_plugins(crate::window::WindowPlugin::default());
        }
        if let Some(audio_p) = self.audio {
            app.add_plugins(audio_p);
        }
        if let Some(runner) = self.schedule_runner {
            app.add_plugins(runner);
        } else if self.winit_enabled {
            app.add_plugins(crate::window::WinitPlugin);
        }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MinimalPlugins;

impl crate::ecs::Plugin for MinimalPlugins {
    fn build(&self, app: &mut crate::ecs::App) {
        crate::time::init_time_resources(app.world_mut());
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct TransformPlugin;

impl crate::ecs::Plugin for TransformPlugin {
    fn build(&self, _app: &mut crate::ecs::App) {}
}

pub fn default<T: Default>() -> T {
    T::default()
}

pub mod prelude {
    pub use crate::anim::{
        ActiveAnimation, AnimationClip, AnimationGraph, AnimationGraphHandle, AnimationNodeIndex,
        AnimationPlayer, AnimationPlugin, AnimationSystems, AnimationTransitions, GltfAssetLabel,
        WorldAsset, WorldAssetRoot, WorldInstanceReady,
    };
    pub use crate::asset::{Asset, AssetEvent, AssetId, AssetPlugin, AssetServer, Assets, Handle};
    pub use crate::audio::{
        AudioPlayer, AudioPlugin, AudioSink, AudioSinkPlayback, AudioSource, PlaybackMode,
        PlaybackSettings, SpatialAudioSink, SpatialListener, SpatialScale, Volume,
    };
    pub use crate::color::{ClearColor, ClearColorConfig, Color, LinearRgba, Srgba};
    pub use crate::default;
    pub use crate::ecs::{
        Added, App, Bundle, Changed, ChildSpawnerCommands, Commands, Component, Entity,
        EntityCommands, EntityRef, EntityWorldMut, First, FixedUpdate, FromWorld, Has,
        IntoCondition, IntoScheduleConfigs, IntoSetConfigs, IntoSystem, Last, Local, Message,
        MessageReader, MessageWriter, Mut, NextState, On, OnEnter, OnExit, Or, Plugin, PostUpdate,
        PreStartup, PreUpdate, Query, QueryFilter, Ref, Reflect, Res, ResMut, Resource,
        RunFixedMainLoop, Schedule, Startup, State, States, SystemParam, SystemSet,
        TransformSystems, Update, With, Without, World, in_state, not, resource_exists,
        state_changed,
    };
    pub use crate::gizmos::{DefaultGizmoConfigGroup, GizmoConfigStore, Gizmos};
    pub use crate::image::{
        Extent3d, Image, ImageAddressMode, ImageFilterMode, ImageLoaderSettings, ImageSampler,
        ImageSamplerDescriptor, RenderAssetUsages, TextureDimension, TextureFormat, TextureUsages,
    };
    pub use crate::input::{ButtonInput, KeyCode, MouseButton};
    pub use crate::log::{debug, error, info, info_span, trace, warn};
    pub use crate::math::{
        Affine2, Affine3A, Annulus, Capsule3d, Circle, Cone, Cuboid, Cylinder, Dir3, EulerRot,
        Extrusion, IVec2, IVec3, Mat2, Mat3, Mat4, MeshBuilder, Meshable, Plane3d, Quat, Rect,
        Rectangle, Sphere, Torus, UVec2, UVec3, Vec2, Vec3, Vec3Swizzles, Vec4, Vec4Swizzles,
    };
    pub use crate::mesh::{
        Indices, InverseBindposes, Mesh, Mesh3d, MeshVertexAttribute, PrimitiveTopology,
        SkinnedMesh, VertexAttributeValues,
    };
    pub use crate::physics::prelude::*;
    pub use crate::render::{
        AlphaMode, AsBindGroup, AtmosphereRenderSettings, Bloom, Camera, Camera2d, Camera3d,
        CascadeShadowConfig, CascadeShadowConfigBuilder, ContactShadows,
        ContrastAdaptiveSharpening, CustomShaderKind, DebandDither, DirectionalLight,
        DirectionalLightShadowMap, DistanceFog, EnvironmentMapLight, ExtendedMaterial, Face,
        FogFalloff, GeneratedEnvironmentMapLight, GlobalAmbientLight, GpuGrassSettings, Hdr,
        ImageRenderTarget, Material, MaterialExtension, MaterialPlugin, MeshMaterial3d, Msaa,
        NotShadowCaster, NotShadowReceiver, OrthographicProjection, PerspectiveProjection,
        PointLight, PointLightShadowMap, Projection, RenderAdapterInfo, RenderFrameStats,
        RenderTarget, ScalingMode, ScreenSpaceAmbientOcclusion,
        ScreenSpaceAmbientOcclusionQualityLevel, Screenshot, ScreenshotCaptured, ShadingDomain,
        ShadowFilteringMethod, ShadowLodOrigin, Skybox, Smaa, SmaaPreset, SpotLight,
        StandardMaterial, TerrainSplatResources, Tonemapping, WgslShader, WireframeConfig,
        save_to_disk,
    };
    pub use crate::time::{Fixed, Real, Time, TimeUpdateStrategy, Timer, TimerMode, Virtual};
    pub use crate::transform::{
        ChildOf, Children, GlobalTransform, InheritedVisibility, Name, NoFrustumCulling,
        RenderLayers, Transform, ViewVisibility, Visibility, VisibilityRange,
    };
    pub use crate::ui::{
        EguiContexts, EguiPlugin, EguiPrimaryContextPass, EguiTextureHandle, PrimaryEguiContext,
        egui,
    };
    pub use crate::window::{
        AppExit, CursorGrabMode, CursorOptions, MonitorSelection, PresentMode, PrimaryWindow,
        VideoModeSelection, Window, WindowMode, WindowPlugin, WindowResolution,
    };
    pub use crate::{DefaultPlugins, MinimalPlugins, TransformPlugin};
    pub use one_engine_macros::{
        AsBindGroup, Asset, Component, Message, Reflect, Resource, States, SystemParam,
    };
}

#[cfg(test)]
mod tests {
    use crate::prelude::*;
    use std::time::Duration;

    #[derive(Component, Debug, PartialEq)]
    struct Health(f32);

    #[derive(Component, Debug, PartialEq)]
    struct Tag;

    #[derive(Resource, Default, Debug, PartialEq)]
    struct Counter(u32);

    #[derive(Message, Debug, PartialEq)]
    struct Ping(u32);

    #[derive(States, Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
    enum Mode {
        #[default]
        Menu,
        Play,
    }

    #[test]
    fn ecs_sparse_queries_and_change_detection() {
        let mut app = App::new();
        app.init_resource::<Counter>();

        let e1 = app.world_mut().spawn((Health(100.0), Tag)).id();
        let e2 = app.world_mut().spawn(Health(50.0)).id();

        // Verifica query filtrata con With / Without.
        {
            let q_tagged = app
                .world_mut()
                .query_filtered::<(Entity, &Health), With<Tag>>();
            let list: Vec<_> = q_tagged.iter(app.world()).collect();
            assert_eq!(list, vec![(e1, &Health(100.0))]);

            let q_untagged = app
                .world_mut()
                .query_filtered::<(Entity, &Health), Without<Tag>>();
            let list2: Vec<_> = q_untagged.iter(app.world()).collect();
            assert_eq!(list2, vec![(e2, &Health(50.0))]);
        }

        // Verifica Changed<Health> tramite sistema.
        app.add_systems(
            Update,
            |q: Query<&Health, Changed<Health>>, mut cnt: ResMut<Counter>| {
                cnt.0 += q.iter().count() as u32;
            },
        );
        app.update();
        assert_eq!(app.world().resource::<Counter>().0, 2);

        // Nessuna modifica: Changed<Health> non deve scattare al secondo update!
        app.update();
        assert_eq!(app.world().resource::<Counter>().0, 2);

        // Modifica solo e2: Changed<Health> deve contare 1.
        app.world_mut().get_mut::<Health>(e2).unwrap().0 = 25.0;
        app.update();
        assert_eq!(app.world().resource::<Counter>().0, 3);
    }

    #[test]
    fn hierarchy_propagation_and_recursive_despawn() {
        let mut app = App::new();
        let parent = app
            .world_mut()
            .spawn((Transform::from_xyz(10.0, 2.0, -4.0), Visibility::default()))
            .id();
        let child = app
            .world_mut()
            .spawn((
                ChildOf(parent),
                Transform::from_xyz(0.0, 3.0, 1.0),
                Visibility::default(),
            ))
            .id();

        app.world_mut().propagate_transforms();
        let gt = app.world().get::<GlobalTransform>(child).unwrap();
        assert!((gt.translation() - Vec3::new(10.0, 5.0, -3.0)).length() < 1e-5);

        // Observer su entità + despawn ricorsivo.
        #[derive(Clone, Copy)]
        struct Ready;
        app.world_mut().init_resource::<Counter>();
        app.world_mut()
            .entity_mut(child)
            .observe(|on: On<Ready>, mut c: ResMut<Counter>| {
                assert_ne!(on.entity, Entity::PLACEHOLDER);
                c.0 += 7;
            });
        app.world_mut().trigger_targets(Ready, child);
        assert_eq!(app.world().resource::<Counter>().0, 7);

        app.world_mut().despawn(parent);
        assert!(!app.world().is_alive(parent));
        assert!(!app.world().is_alive(child));
    }

    #[test]
    fn schedule_ordering_states_and_messages() {
        #[derive(Resource, Default)]
        struct Log(Vec<&'static str>);

        fn step_b(mut log: ResMut<Log>) {
            log.0.push("B");
        }
        fn step_a(mut log: ResMut<Log>, mut w: MessageWriter<Ping>) {
            log.0.push("A");
            w.write(Ping(42));
        }
        fn step_c(mut log: ResMut<Log>, mut r: MessageReader<Ping>) {
            for p in r.read() {
                if p.0 == 42 {
                    log.0.push("C42");
                }
            }
        }

        let mut app = App::new();
        app.init_resource::<Log>()
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(
                16,
            )))
            .insert_state(Mode::Menu)
            .add_systems(OnEnter(Mode::Menu), |mut log: ResMut<Log>| {
                log.0.push("EnterMenu");
            })
            .add_systems(OnExit(Mode::Menu), |mut log: ResMut<Log>| {
                log.0.push("ExitMenu");
            })
            .add_systems(OnEnter(Mode::Play), |mut log: ResMut<Log>| {
                log.0.push("EnterPlay");
            })
            .add_systems(
                Update,
                (step_b, step_a.before(step_b), step_c.after(step_b)),
            )
            .add_systems(
                Update,
                (|mut next: ResMut<NextState<Mode>>| next.set(Mode::Play))
                    .run_if(in_state(Mode::Menu)),
            );

        app.update();
        assert_eq!(
            app.world().resource::<Log>().0,
            vec!["EnterMenu", "A", "B", "C42", "ExitMenu", "EnterPlay"]
        );
    }

    #[test]
    fn physics_raycast_shapecast_and_move_and_slide() {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, PhysicsPlugins))
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                1.0 / 60.0,
            )));

        // Pavimento statico a y = 0 (spessore 1 m -> top a y = 0.0) e muro verticale a x = 2.0.
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(20.0, 1.0, 20.0),
            Transform::from_xyz(0.0, -0.5, 0.0),
        ));
        app.world_mut().spawn((
            RigidBody::Static,
            Collider::cuboid(1.0, 4.0, 10.0),
            Transform::from_xyz(2.5, 2.0, 0.0),
        ));

        let body = app
            .world_mut()
            .spawn((
                RigidBody::Kinematic,
                Collider::capsule(0.35, 1.0),
                CustomPositionIntegration,
                Transform::from_xyz(0.0, 0.86, 0.0),
            ))
            .id();

        app.add_systems(
            FixedUpdate,
            move |ms: MoveAndSlide, sq: SpatialQuery, mut q: Query<(&mut Transform, &Collider)>| {
                let filter = SpatialQueryFilter::from_excluded_entities([body]);
                let (mut t, c) = q.get_mut(body).unwrap();
                let hit = sq
                    .cast_ray(t.translation, Dir3::NEG_Y, 2.0, true, &filter)
                    .expect("ray hits floor");
                assert!((hit.normal.y - 1.0).abs() < 1e-4);

                // Scivola contro il muro in +X e +Z: deve fermarsi su X <= ~1.65 e avanzare lungo Z!
                let out = ms.move_and_slide(
                    c,
                    t.translation,
                    t.rotation,
                    Vec3::new(6.0, -2.0, 3.0),
                    Duration::from_secs_f32(1.0 / 60.0),
                    &MoveAndSlideConfig::default(),
                    &filter,
                    |_| MoveAndSlideHitResponse::Accept,
                );
                t.translation = out.position;
            },
        );

        for _ in 0..45 {
            app.update();
        }
        let final_pos = app.world().get::<Transform>(body).unwrap().translation;
        assert!(
            final_pos.x < 1.67 && final_pos.x > 1.55,
            "final_pos={final_pos:?}"
        );
        assert!(
            final_pos.z > 1.8,
            "slid along wall on Z: final_pos={final_pos:?}"
        );
        assert!(
            (final_pos.y - 0.865).abs() < 0.04,
            "supported on floor: final_pos={final_pos:?}"
        );
    }

    /// Costruisce in memoria un file `.glb` (glTF 2.0 binario) minimale con scheletro umanoide
    /// a 7 ossa (`pelvis`, `thigh_l`, `calf_l`, `foot_l`, `thigh_r`, `calf_r`, `foot_r`), mesh
    /// skinnata e clip di animazione, così i test di `one_engine` sono 100% autonomi anche quando
    /// il crate è estratto in un repository separato senza gli asset di un gioco specifico.
    fn build_synthetic_humanoid_glb() -> Vec<u8> {
        let mut bin: Vec<u8> = Vec::new();
        // 0..36: 3 vertici Float32x3
        for v in [[0.0f32, 0.0, 0.0], [0.3, 0.0, 0.0], [0.0, 1.5, 0.0]] {
            for f in v {
                bin.extend_from_slice(&f.to_le_bytes());
            }
        }
        // 36..48: 3 indici u32
        for idx in [0u32, 1, 2] {
            bin.extend_from_slice(&idx.to_le_bytes());
        }
        // 48..72: 3 pesi + 3 joint u16x4 (24 + 48 = 72 byte)
        for _ in 0..3 {
            for j in [0u16, 0, 0, 0] {
                bin.extend_from_slice(&j.to_le_bytes());
            }
        }
        for _ in 0..3 {
            for w in [1.0f32, 0.0, 0.0, 0.0] {
                bin.extend_from_slice(&w.to_le_bytes());
            }
        }
        // 120..128: 2 timestamp animazione (0.0, 1.0)
        for t in [0.0f32, 1.0] {
            bin.extend_from_slice(&t.to_le_bytes());
        }
        // 128..152: 2 traslazioni pelvis
        for p in [[0.0f32, 0.9, 0.0], [0.0, 0.94, 0.0]] {
            for f in p {
                bin.extend_from_slice(&f.to_le_bytes());
            }
        }
        while !bin.len().is_multiple_of(4) {
            bin.push(0);
        }

        let json = format!(
            r#"{{"asset":{{"version":"2.0"}},"scene":0,"scenes":[{{"nodes":[0]}}],"nodes":[{{"name":"Armature","children":[1,7]}},{{"name":"pelvis","translation":[0,0.9,0],"children":[2,5]}},{{"name":"thigh_l","translation":[0.1,0,0],"children":[3]}},{{"name":"calf_l","translation":[0,-0.42,0],"children":[4]}},{{"name":"foot_l","translation":[0,-0.4,0]}},{{"name":"thigh_r","translation":[-0.1,0,0],"children":[6]}},{{"name":"calf_r","translation":[0,-0.42,0],"children":[8]}},{{"name":"BodyMesh","mesh":0,"skin":0}},{{"name":"foot_r","translation":[0,-0.4,0]}}],"meshes":[{{"primitives":[{{"attributes":{{"POSITION":0,"JOINTS_0":2,"WEIGHTS_0":3}},"indices":1}}]}}],"skins":[{{"joints":[1,2,3,4,5,6,8]}}],"animations":[{{"name":"Idle","samplers":[{{"input":4,"interpolation":"LINEAR","output":5}}],"channels":[{{"sampler":0,"target":{{"node":1,"path":"translation"}}}}]}}],"buffers":[{{"byteLength":{}}}],"bufferViews":[{{"buffer":0,"byteOffset":0,"byteLength":36}},{{"buffer":0,"byteOffset":36,"byteLength":12}},{{"buffer":0,"byteOffset":48,"byteLength":24}},{{"buffer":0,"byteOffset":72,"byteLength":48}},{{"buffer":0,"byteOffset":120,"byteLength":8}},{{"buffer":0,"byteOffset":128,"byteLength":24}}],"accessors":[{{"bufferView":0,"componentType":5126,"count":3,"type":"VEC3","min":[0,0,0],"max":[0.3,1.5,0]}},{{"bufferView":1,"componentType":5125,"count":3,"type":"SCALAR"}},{{"bufferView":2,"componentType":5123,"count":3,"type":"VEC4"}},{{"bufferView":3,"componentType":5126,"count":3,"type":"VEC4"}},{{"bufferView":4,"componentType":5126,"count":2,"type":"SCALAR","min":[0],"max":[1]}},{{"bufferView":5,"componentType":5126,"count":2,"type":"VEC3"}}]}}"#,
            bin.len()
        );
        let mut json_bytes = json.into_bytes();
        while !json_bytes.len().is_multiple_of(4) {
            json_bytes.push(b' ');
        }

        let total_len = 12 + 8 + json_bytes.len() + 8 + bin.len();
        let mut glb = Vec::with_capacity(total_len);
        glb.extend_from_slice(b"glTF");
        glb.extend_from_slice(&2u32.to_le_bytes());
        glb.extend_from_slice(&(total_len as u32).to_le_bytes());
        glb.extend_from_slice(&(json_bytes.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x4E4F534Au32.to_le_bytes()); // JSON
        glb.extend_from_slice(&json_bytes);
        glb.extend_from_slice(&(bin.len() as u32).to_le_bytes());
        glb.extend_from_slice(&0x004E4942u32.to_le_bytes()); // BIN
        glb.extend_from_slice(&bin);
        glb
    }

    #[test]
    fn gltf_character_and_glb_animal_loading_and_foot_ik() {
        let tmp_glb = std::env::temp_dir().join(format!(
            "one_engine_test_humanoid_{}.glb",
            std::process::id()
        ));
        std::fs::write(&tmp_glb, build_synthetic_humanoid_glb()).expect("write synthetic glb");

        let scene = crate::anim::load_gltf_scene_asset(&tmp_glb, 0).expect("load synthetic glb");
        assert_eq!(scene.nodes.len(), 9);
        assert_eq!(scene.skins.len(), 1);
        let idle_clip =
            crate::anim::load_gltf_animation_clip(&tmp_glb, 0).expect("load synthetic clip");
        let _ = std::fs::remove_file(&tmp_glb);
        assert!((idle_clip.duration - 1.0).abs() < 1e-4);
        assert_eq!(idle_clip.channels.len(), 1);

        // Se eseguito all'interno di un workspace con asset `.gltf`/`.glb` reali, verifica anche quelli.
        let workspace_assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(std::path::Path::parent)
            .map(|p| p.join("assets"));
        if let Some(ref assets_dir) = workspace_assets
            && assets_dir.join("models/characters/giocatore.gltf").exists()
        {
            let real_char = crate::anim::load_gltf_scene_asset(
                &assets_dir.join("models/characters/giocatore.gltf"),
                0,
            )
            .expect("load giocatore.gltf");
            assert!(real_char.nodes.len() >= 25 && !real_char.skins.is_empty());
            let real_cow =
                crate::anim::load_gltf_scene_asset(&assets_dir.join("models/animals/cow.glb"), 0)
                    .expect("load cow.glb");
            assert!(!real_cow.meshes.is_empty());
        }

        // Istanzia l'umanoide in un World reale e verifica WorldInstanceReady + FootIkRig!
        let mut app = App::new();
        app.add_plugins((AssetPlugin, AnimationPlugin, PhysicsPlugins));
        let scene_h = app
            .world_mut()
            .resource_mut::<Assets<WorldAsset>>()
            .add(scene);

        #[derive(Resource, Default)]
        struct ReadyFired(bool);
        app.init_resource::<ReadyFired>();

        let root = app
            .world_mut()
            .spawn((WorldAssetRoot(scene_h), Transform::IDENTITY))
            .observe(|_on: On<WorldInstanceReady>, mut rf: ResMut<ReadyFired>| {
                rf.0 = true;
            })
            .id();

        app.update();
        assert!(app.world().resource::<ReadyFired>().0);
        assert!(
            app.world()
                .contains_component::<crate::foot_ik::FootIkRig>(root)
        );
    }

    #[test]
    fn vulkan_wgpu_hdr_forward_plus_pipeline_and_screenshot() {
        let mut app = App::new();
        app.add_plugins((AssetPlugin, AnimationPlugin, PhysicsPlugins, EguiPlugin));
        crate::render::init_headless_renderer(&mut app);

        let adapter_name = app.world().resource::<RenderAdapterInfo>().name.clone();
        assert!(!adapter_name.is_empty());

        let floor_mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Plane3d::new(Vec3::Y, Vec2::splat(20.0)).mesh().build());
        let sphere_mesh = app
            .world_mut()
            .resource_mut::<Assets<Mesh>>()
            .add(Sphere::new(1.0).mesh().uv(32, 16));
        let stone_mat = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.65, 0.62, 0.58),
                perceptual_roughness: 0.7,
                ..default()
            });

        let custom_wgsl =
            app.world_mut()
                .resource_mut::<Assets<WgslShader>>()
                .add(WgslShader::from_wgsl(
                    r#"
                @fragment
                fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
                    let rim = pow(1.0 - abs(in.world_normal.z), 2.0);
                    return vec4<f32>(mat.base_color.rgb + mat.custom_a.rgb * rim, 1.0);
                }
                "#,
                ));
        let custom_mat = app
            .world_mut()
            .resource_mut::<Assets<StandardMaterial>>()
            .add(StandardMaterial {
                base_color: Color::srgb(0.2, 0.55, 0.9),
                custom_shader: Some(custom_wgsl),
                custom_params_a: [0.8, 1.4, 2.0, 1.0],
                ..default()
            });

        app.world_mut().spawn((
            Mesh3d(floor_mesh),
            MeshMaterial3d(stone_mat.clone()),
            Transform::IDENTITY,
        ));
        app.world_mut().spawn((
            Mesh3d(sphere_mesh.clone()),
            MeshMaterial3d(stone_mat),
            Transform::from_xyz(0.0, 1.0, 0.0),
        ));
        app.world_mut().spawn((
            Mesh3d(sphere_mesh),
            MeshMaterial3d(custom_mat),
            Transform::from_xyz(2.2, 1.0, 0.0),
        ));
        app.world_mut().spawn((
            DirectionalLight {
                color: Color::srgb(1.0, 0.96, 0.88),
                illuminance: 24_000.0,
                shadow_maps_enabled: true,
                contact_shadows_enabled: true,
                ..default()
            },
            Transform::from_xyz(8.0, 14.0, 8.0).looking_at(Vec3::ZERO, Vec3::Y),
        ));
        app.world_mut().spawn((
            PointLight {
                color: Color::srgb(1.0, 0.75, 0.4),
                intensity: 35_000.0,
                range: 12.0,
                shadow_maps_enabled: true,
                ..default()
            },
            Transform::from_xyz(-2.0, 2.5, 2.0),
        ));
        app.world_mut().spawn((
            Camera3d,
            Tonemapping::AgX,
            Bloom::NATURAL,
            ScreenSpaceAmbientOcclusion::default(),
            Smaa::default(),
            ContrastAdaptiveSharpening::default(),
            Transform::from_xyz(0.0, 3.0, 7.5).looking_at(Vec3::new(0.0, 0.8, 0.0), Vec3::Y),
        ));

        #[derive(Resource, Default)]
        struct ShotPixels(usize, u32);
        app.init_resource::<ShotPixels>();

        app.world_mut().spawn(Screenshot::primary_window()).observe(
            |cap: On<ScreenshotCaptured>, mut sp: ResMut<ShotPixels>| {
                let data = cap.0.data.as_ref().unwrap();
                let non_black = data
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|px| px[0] > 12 || px[1] > 12 || px[2] > 12)
                    .count();
                sp.0 = data.len();
                sp.1 = non_black as u32;
            },
        );

        app.update();
        crate::render::render_frame(&mut app);

        let sp = app.world().resource::<ShotPixels>();
        assert_eq!(sp.0, 1280 * 720 * 4);
        assert!(
            sp.1 > 100_000,
            "expected rich lit HDR frame on GPU ({adapter_name}), got non_black={}",
            sp.1
        );
    }
}
