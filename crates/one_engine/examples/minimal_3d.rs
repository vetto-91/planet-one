//! Esempio 3D PBR HDR autonomo di `OneEngine` (nessun file esterno richiesto).
//!
//! Avvio con finestra:
//!   `cargo run --example minimal_3d`
//! Avvio headless (per CI o test senza display):
//!   `ONE_ENGINE_HEADLESS=1 cargo run --example minimal_3d`

use one_engine::prelude::*;
use std::time::Duration;

#[derive(Component)]
struct Turntable {
    speed: f32,
}

#[derive(Component)]
struct OrbitingLamp;

fn main() {
    let headless = std::env::var_os("ONE_ENGINE_HEADLESS").is_some();
    let defaults = DefaultPlugins.set(WindowPlugin {
        primary_window: Some(Window {
            title: "OneEngine — Minimal 3D PBR HDR".into(),
            resolution: (1280u32, 720u32).into(),
            present_mode: PresentMode::AutoVsync,
            ..default()
        }),
        ..default()
    });
    let defaults = if headless {
        defaults
            .set(WindowPlugin {
                primary_window: None,
                exit_condition: one_engine::window::ExitCondition::DontExit,
                close_when_requested: false,
            })
            .disable::<one_engine::winit::WinitPlugin>()
            .add(one_engine::app::ScheduleRunnerPlugin::run_loop(
                Duration::from_millis(16),
            ))
    } else {
        defaults
    };

    App::new()
        .add_plugins((defaults, PhysicsPlugins, EguiPlugin))
        .add_systems(Startup, setup_scene)
        .add_systems(Update, (animate_scene, draw_hud, exit_controls))
        .run();
}

fn setup_scene(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut shaders: ResMut<Assets<WgslShader>>,
) {
    // Piano con collider fisico 3D
    let floor_mesh = meshes.add(Plane3d::new(Vec3::Y, Vec2::splat(16.0)).mesh().build());
    let floor_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.25, 0.27),
        perceptual_roughness: 0.72,
        metallic: 0.05,
        ..default()
    });
    commands.spawn((
        Mesh3d(floor_mesh),
        MeshMaterial3d(floor_mat),
        RigidBody::Static,
        Collider::cuboid(32.0, 0.1, 32.0),
        Transform::from_xyz(0.0, -0.05, 0.0),
    ));

    // Cubo metallico PBR rotante
    let cube_mesh = meshes.add(Cuboid::new(1.3, 1.3, 1.3));
    let gold_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.94, 0.76, 0.36),
        metallic: 0.92,
        perceptual_roughness: 0.22,
        ..default()
    });
    commands.spawn((
        Turntable { speed: 0.8 },
        Mesh3d(cube_mesh),
        MeshMaterial3d(gold_mat),
        Transform::from_xyz(-1.8, 0.95, 0.0),
    ));

    // Sfera con shader `.wgsl` custom compilato a runtime (ologramma Fresnel pulsante HDR)
    let custom_shader = shaders.add(WgslShader::from_wgsl(
        r#"
        @fragment
        fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
            let v = normalize(frame.cam_pos_time.xyz - in.world_pos);
            let n = normalize(in.world_normal);
            let fresnel = pow(1.0 - clamp(dot(n, v), 0.0, 1.0), 2.5);
            let bands = 0.5 + 0.5 * sin(in.world_pos.y * 18.0 - frame.cam_pos_time.w * 4.0);
            let hdr_rgb = mat.base_color.rgb * (0.35 + 0.65 * bands) + mat.custom_a.rgb * fresnel * 2.4;
            return vec4<f32>(hdr_rgb, 1.0);
        }
        "#,
    ));
    let sphere_mesh = meshes.add(Sphere::new(0.85).mesh().uv(36, 20));
    let holo_mat = materials.add(StandardMaterial {
        base_color: Color::srgb(0.10, 0.45, 0.85),
        custom_shader: Some(custom_shader),
        custom_params_a: [0.3, 1.4, 2.2, 1.0],
        ..default()
    });
    commands.spawn((
        Mesh3d(sphere_mesh),
        MeshMaterial3d(holo_mat),
        Transform::from_xyz(1.8, 0.95, 0.0),
    ));

    // Sole con ombre CSM 4K + Luce puntiforme con ombre cubemap a 6 facce
    commands.spawn((
        DirectionalLight {
            color: Color::srgb(1.0, 0.96, 0.88),
            illuminance: 26_000.0,
            shadow_maps_enabled: true,
            contact_shadows_enabled: true,
            ..default()
        },
        Transform::from_xyz(9.0, 15.0, 10.0).looking_at(Vec3::ZERO, Vec3::Y),
    ));
    commands.spawn((
        OrbitingLamp,
        PointLight {
            color: Color::srgb(1.0, 0.68, 0.32),
            intensity: 45_000.0,
            range: 14.0,
            shadow_maps_enabled: true,
            ..default()
        },
        Transform::from_xyz(0.0, 2.6, 2.5),
    ));

    // Camera HDR con GTAO, Dual-Kawase Bloom, AgX, SMAA e CAS
    commands.spawn((
        Camera3d,
        Tonemapping::AgX,
        Bloom::NATURAL,
        ScreenSpaceAmbientOcclusion::default(),
        Smaa::default(),
        ContrastAdaptiveSharpening::default(),
        Transform::from_xyz(0.0, 3.4, 6.8).looking_at(Vec3::new(0.0, 0.8, 0.0), Vec3::Y),
    ));
}

fn animate_scene(
    time: Res<Time>,
    mut turntables: Query<(&Turntable, &mut Transform), Without<OrbitingLamp>>,
    mut lamps: Query<&mut Transform, With<OrbitingLamp>>,
) {
    let dt = time.delta_secs();
    let t = time.elapsed_secs();
    for (tt, mut tf) in &mut turntables {
        tf.rotate_y(tt.speed * dt);
        tf.rotate_x(tt.speed * 0.45 * dt);
    }
    for mut tf in &mut lamps {
        tf.translation = Vec3::new(
            (t * 1.1).cos() * 3.0,
            2.4 + (t * 2.0).sin() * 0.3,
            (t * 1.1).sin() * 3.0,
        );
    }
}

fn draw_hud(mut egui_ctx: EguiContexts, stats: Res<RenderFrameStats>, time: Res<Time>) {
    let Ok(ctx) = egui_ctx.ctx_mut() else {
        return;
    };
    egui::Window::new("OneEngine 0.1")
        .anchor(egui::Align2::LEFT_TOP, [12.0, 12.0])
        .resizable(false)
        .show(ctx, |ui| {
            let fps = 1.0 / time.delta_secs().max(1e-4);
            ui.label(format!("FPS: {fps:.0}"));
            ui.label(format!(
                "Draw calls: {} | Viste attive: {}",
                stats.draw_calls, stats.active_views
            ));
            ui.label("Premi Esc per uscire");
        });
}

fn exit_controls(
    keys: Res<ButtonInput<KeyCode>>,
    mut frames: Local<u32>,
    mut exit: MessageWriter<AppExit>,
) {
    *frames += 1;
    if keys.just_pressed(KeyCode::Escape)
        || (std::env::var_os("ONE_ENGINE_HEADLESS").is_some() && *frames >= 5)
    {
        exit.write(AppExit::Success);
    }
}
