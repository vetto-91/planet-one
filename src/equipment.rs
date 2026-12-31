//! Armi e scudo impugnati: modelli semplici agganciati alle ossa delle mani del giocatore.

use crate::inventory::{Equipment, ItemKind};
use crate::player::PlayerVisual;
use one_engine::asset::RenderAssetUsages;
use one_engine::mesh::{Indices, PrimitiveTopology};
use one_engine::prelude::*;

/// Marker dei pezzi impugnati (arma e scudo).
#[derive(Component)]
pub struct HeldItem;

/// Radice dell'arma impugnata (segue l'osso della mano).
#[derive(Component)]
pub struct HeldWeapon;

/// Rotazione dell'arma a riposo nel riferimento dell'osso della mano: la lama esce dal lato del pollice.
const REST_TILT: f32 = std::f32::consts::FRAC_PI_2;
/// Posizione dell'impugnatura nel palmo (riferimento dell'osso `hand_r`).
const GRIP: Vec3 = Vec3::new(-0.02, 0.09, 0.0);

/// Posizione e rotazione dell'arma sulla schiena (riferimento dell'osso `spine_03`).
const BACK_POS: Vec3 = Vec3::new(0.0, 0.05, 0.16);
const BACK_TILT: Vec3 = Vec3::new(0.0, 0.0, 2.2);

/// Sistema: in corsa le braccia portano la mano vicino alla testa e l'arma ci finirebbe dentro,
/// quindi si porta sulla schiena finché dura la corsa e torna nella mano appena ci si ferma.
#[allow(clippy::type_complexity)]
pub fn stow_weapon_while_running(
    mut commands: Commands,
    equip: Res<Equipment>,
    animators: Query<(&crate::animation::Animator, &crate::figure::HandBones), With<PlayerVisual>>,
    mut weapons: Query<
        (Entity, &mut Transform, &ChildOf),
        (With<HeldWeapon>, Without<crate::figure::AttachToHand>),
    >,
) {
    let Ok((animator, bones)) = animators.single() else {
        return;
    };
    // Anche nuotando, sdraiati e accovacciati l'arma va sulla schiena: le mani servono ad altro.
    let stowed = animator.running()
        || crate::player::swimming()
        || crate::stance::current() != crate::stance::Stance::Standing;
    let (parent, pos, rot) = match (stowed, bones.back) {
        // Con la bisaccia l'arma va sopra di essa, non dentro.
        (true, Some(back)) => (
            back,
            BACK_POS + Vec3::Z * if equip.backpack.is_some() { 0.14 } else { 0.0 },
            Quat::from_euler(EulerRot::XYZ, BACK_TILT.x, BACK_TILT.y, BACK_TILT.z),
        ),
        _ => (bones.right, GRIP, Quat::from_rotation_x(REST_TILT)),
    };
    for (e, mut tf, child_of) in &mut weapons {
        if child_of.parent() != parent {
            commands.entity(e).try_insert(ChildOf(parent));
            tf.translation = pos;
            tf.rotation = rot;
        }
    }
}

/// La copia dell'arma vista in prima persona, figlia della camera (ADR 0059).
#[derive(Component)]
pub struct ViewModel(pub ItemKind);

/// Dove sta l'arma in prima persona, nel riferimento della camera: l'arco nella sinistra, dritto e
/// un poco inclinato; le lame e l'ascia nella destra, con la punta in avanti.
pub fn view_pose(kind: ItemKind) -> Transform {
    // A metà grandezza: vista da così vicino l'arma vera riempirebbe lo schermo.
    if crate::inventory::weapon_stats(Some(kind)).ranged {
        Transform::from_xyz(-0.24, -0.16, -0.62)
            .with_rotation(
                Quat::from_rotation_y(1.15)
                    * Quat::from_rotation_z(0.22)
                    * Quat::from_rotation_x(-0.08),
            )
            .with_scale(Vec3::splat(0.34))
    } else {
        Transform::from_xyz(0.3, -0.34, -0.55)
            .with_rotation(
                Quat::from_rotation_y(-0.25)
                    * Quat::from_rotation_x(-0.9)
                    * Quat::from_rotation_z(-0.15),
            )
            .with_scale(Vec3::splat(0.55))
    }
}

/// Un piccolo ondeggiare: il respiro da fermi e il passo quando ci si muove.
pub fn view_sway(t: f32, speed: f32) -> Vec3 {
    let walk = (speed / 5.0).clamp(0.0, 1.0);
    let breath = (t * 1.3).sin() * 0.004;
    let step = t * (6.0 + 4.0 * walk);
    Vec3::new(
        step.sin() * 0.012 * walk,
        breath + (2.0 * step).sin().abs() * -0.014 * walk,
        0.0,
    )
}

/// Sistema: in prima persona l'arma della mano si nasconde (passerebbe davanti agli occhi
/// fermandosi dopo una corsa) e se ne mostra una copia ferma davanti alla camera, che ondeggia
/// appena; in terza persona torna quella vera.
#[allow(clippy::type_complexity, clippy::too_many_arguments)]
pub fn first_person_weapon(
    mut commands: Commands,
    time: Res<Time>,
    orbit: Res<crate::camera::OrbitCamera>,
    equip: Res<Equipment>,
    cameras: Query<Entity, With<Camera3d>>,
    players: Query<&one_engine::physics::prelude::LinearVelocity, With<crate::player::Player>>,
    mut held: Query<(&mut Visibility, Option<&Children>), With<HeldWeapon>>,
    parts: Query<(&Mesh3d, &MeshMaterial3d<StandardMaterial>, &Transform), Without<ViewModel>>,
    mut views: Query<(Entity, &ViewModel, &mut Transform), Without<HeldWeapon>>,
    mut settle: Local<(Option<ItemKind>, u8)>,
) {
    let first = orbit.mode == crate::camera::CameraMode::FirstPerson;
    for (mut vis, _) in &mut held {
        let want = if first {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
        vis.set_if_neq(want);
    }
    let wanted = equip.weapon.filter(|_| first);
    // Arma cambiata o prima persona finita: la copia se ne va.
    for (e, view, _) in &views {
        if Some(view.0) != wanted {
            commands.entity(e).despawn();
        }
    }
    let Some(kind) = wanted else {
        *settle = (None, 0);
        return;
    };
    // Cambiata l'arma, il modello vero si ricrea al frame dopo: si aspetta prima di copiarlo.
    if settle.0 != Some(kind) {
        *settle = (Some(kind), 3);
    }
    if settle.1 > 0 {
        settle.1 -= 1;
        return;
    }
    let speed = players
        .single()
        .map_or(0.0, |v| Vec2::new(v.x, v.z).length());
    let sway = view_sway(time.elapsed_secs(), speed);
    let mut present = false;
    for (_, view, mut tf) in &mut views {
        if view.0 == kind {
            present = true;
            let pose = view_pose(kind);
            tf.translation = pose.translation + sway;
        }
    }
    if present {
        return;
    }
    // La copia nasce dai pezzi dell'arma vera (stessi modelli e materiali).
    let Ok(camera) = cameras.single() else {
        return;
    };
    let Some(children) = held.iter().find_map(|(_, c)| c) else {
        return; // l'arma vera non è ancora pronta: al prossimo frame
    };
    let root = commands
        .spawn((
            ViewModel(kind),
            view_pose(kind),
            Visibility::default(),
            ChildOf(camera),
        ))
        .id();
    for child in children.iter() {
        if let Ok((mesh, mat, tf)) = parts.get(child) {
            commands.spawn((
                mesh.clone(),
                mat.clone(),
                *tf,
                one_engine::light::NotShadowCaster,
                ChildOf(root),
            ));
        }
    }
}

/// Arma, scudo e zaino dell'ultimo aggiornamento.
type WornItems = (Option<ItemKind>, (bool, bool), Option<ItemKind>);

/// Sistema: ricrea i modelli impugnati quando cambia l'equipaggiamento.
#[allow(clippy::too_many_arguments)]
pub fn update_held_items(
    mut commands: Commands,
    equip: Res<Equipment>,
    visuals: Query<Entity, With<PlayerVisual>>,
    held: Query<Entity, With<HeldItem>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    pbr: Res<crate::pbr::PbrMaterials>,
    mut last: Local<Option<WornItems>>,
) {
    let state = (equip.weapon, (equip.shield, equip.rim), equip.backpack);
    let Ok(visual) = visuals.single() else {
        return;
    };
    // Dopo un reset della scena il player è nuovo e senza modelli: si ricostruiscono.
    let missing = held.is_empty() && (state.0.is_some() || equip.shield || state.2.is_some());
    if *last == Some(state) && !missing {
        return;
    }
    *last = Some(state);
    for e in &held {
        commands.entity(e).despawn();
    }
    let mut mat = |c: Color, metal: f32, rough: f32| {
        materials.add(StandardMaterial {
            base_color: c,
            metallic: metal,
            perceptual_roughness: rough,
            double_sided: true,
            cull_mode: None,
            ..default()
        })
    };
    let steel = mat(Color::srgb(0.80, 0.83, 0.88), 0.94, 0.24);
    let dark_iron = mat(Color::srgb(0.32, 0.33, 0.36), 0.88, 0.42);
    let leather = mat(Color::srgb(0.30, 0.18, 0.10), 0.04, 0.78);
    let bowstring = mat(Color::srgb(0.84, 0.80, 0.70), 0.0, 0.85);
    let wood = pbr.get(crate::pbr::Mat::Planks);
    let gold = mat(Color::srgb(0.86, 0.68, 0.26), 0.86, 0.30);
    if let Some(w) = equip.weapon {
        let root = commands
            .spawn((
                HeldItem,
                HeldWeapon,
                crate::figure::AttachToHand { right: true },
                Transform::from_translation(GRIP).with_rotation(Quat::from_rotation_x(REST_TILT)),
                Visibility::default(),
            ))
            .id();
        commands.entity(visual).add_child(root);
        let add = |c: &mut Commands,
                   mesh: Handle<Mesh>,
                   m: &Handle<StandardMaterial>,
                   at: Vec3,
                   rot: Quat| {
            let child = c
                .spawn((
                    Mesh3d(mesh),
                    MeshMaterial3d(m.clone()),
                    Transform::from_translation(at).with_rotation(rot),
                ))
                .id();
            c.entity(root).add_child(child);
        };
        match w {
            ItemKind::ShortSword | ItemKind::LongSword => {
                let long = w == ItemKind::LongSword;
                let len = if long { 1.04 } else { 0.68 };
                let bw = if long { 0.068 } else { 0.060 };
                // Lama a sezione romboidale rastremata con sguscio centrale e punta acuminata.
                add(
                    &mut commands,
                    meshes.add(sword_blade_mesh(len, bw)),
                    &steel,
                    Vec3::new(0.0, 0.16, 0.0),
                    Quat::IDENTITY,
                );
                // Elsa sagomata a bracci ricurvi con scudetto centrale e pomolo sfaccettato.
                let guard_w = if long { 0.28 } else { 0.21 };
                add(
                    &mut commands,
                    meshes.add(sword_hilt_metal_mesh(guard_w)),
                    if long { &gold } else { &dark_iron },
                    Vec3::ZERO,
                    Quat::IDENTITY,
                );
                // Impugnatura rivestita in cuoio cordonato.
                add(
                    &mut commands,
                    meshes.add(Cylinder::new(0.019, 0.18)),
                    &leather,
                    Vec3::new(0.0, 0.045, 0.0),
                    Quat::IDENTITY,
                );
            }
            ItemKind::Axe => {
                // Manico sagomato in frassino con fasce d'impugnatura in cuoio.
                add(
                    &mut commands,
                    meshes.add(crate::pbr::with_tangents(Cylinder::new(0.022, 0.94))),
                    &wood,
                    Vec3::new(0.0, 0.36, 0.0),
                    Quat::IDENTITY,
                );
                add(
                    &mut commands,
                    meshes.add(Cylinder::new(0.025, 0.22)),
                    &leather,
                    Vec3::new(0.0, 0.05, 0.0),
                    Quat::IDENTITY,
                );
                // Occhio forgiato + ferro d'ascia barbuta con filo lucido arcuato e tallone posteriore.
                add(
                    &mut commands,
                    meshes.add(Cylinder::new(0.031, 0.17)),
                    &dark_iron,
                    Vec3::new(0.0, 0.72, 0.0),
                    Quat::IDENTITY,
                );
                add(
                    &mut commands,
                    meshes.add(bearded_axe_blade_mesh()),
                    &steel,
                    Vec3::new(0.0, 0.72, 0.0),
                    Quat::IDENTITY,
                );
            }
            ItemKind::Bow | ItemKind::MasterBow => {
                let master = w == ItemKind::MasterBow;
                add(
                    &mut commands,
                    meshes.add(recurve_bow_stave_mesh(master)),
                    &wood,
                    Vec3::new(0.0, 0.30, 0.0),
                    Quat::IDENTITY,
                );
                add(
                    &mut commands,
                    meshes.add(Cylinder::new(0.022, 0.18)),
                    &leather,
                    Vec3::new(0.0, 0.30, 0.0),
                    Quat::IDENTITY,
                );
                if master {
                    for s in [-1.0f32, 1.0] {
                        add(
                            &mut commands,
                            meshes.add(Cylinder::new(0.017, 0.09)),
                            &gold,
                            Vec3::new(0.0, 0.30 + s * 0.67, 0.18),
                            Quat::from_rotation_x(-s * 0.35),
                        );
                    }
                }
                add(
                    &mut commands,
                    meshes.add(Cylinder::new(0.0035, 1.38)),
                    &bowstring,
                    Vec3::new(0.0, 0.30, 0.215),
                    Quat::IDENTITY,
                );
            }
            _ => {}
        }
    }
    if equip.shield {
        let shield_mat = {
            let base = pbr.get(crate::pbr::Mat::Planks);
            let tinted = materials.get(&base).cloned();
            materials.add(StandardMaterial {
                base_color: if equip.rim {
                    Color::srgb(1.25, 0.84, 0.44)
                } else {
                    Color::srgb(0.46, 0.66, 1.15)
                },
                ..tinted.unwrap_or_default()
            })
        };
        let rim_mat = if equip.rim {
            gold.clone()
        } else {
            dark_iron.clone()
        };
        let (body_mesh, rim_mesh) = curved_shield_meshes(&mut meshes);
        let shield = commands
            .spawn((
                HeldItem,
                Mesh3d(body_mesh),
                MeshMaterial3d(shield_mat),
                crate::figure::AttachToHand { right: false },
                Transform::from_xyz(-0.08, 0.05, 0.0),
                Visibility::default(),
            ))
            .id();
        let rim_child = commands
            .spawn((
                Mesh3d(rim_mesh),
                MeshMaterial3d(rim_mat),
                Transform::default(),
            ))
            .id();
        commands.entity(shield).add_child(rim_child);
        commands.entity(visual).add_child(shield);
    }
    if let Some(pack) = equip.backpack {
        // Sulla schiena (+Z del modello): più capiente, più grande.
        let k = pack.backpack_kg().unwrap_or(5.0) / 30.0;
        let size = Vec3::new(0.26 + 0.14 * k, 0.26 + 0.34 * k, 0.12 + 0.14 * k);
        let cloth = pbr.get(crate::pbr::Mat::Cloth);
        let body = commands
            .spawn((
                HeldItem,
                Mesh3d(meshes.add(crate::pbr::with_tangents(Cuboid::new(
                    size.x, size.y, size.z,
                )))),
                MeshMaterial3d(cloth),
                Transform::from_xyz(0.0, 0.32, 0.15 + size.z / 2.0),
                Visibility::default(),
                // Segue il busto in ogni animazione, invece di restare ferma sul corpo (ADR 0059).
                crate::figure::AttachToBack,
            ))
            .id();
        commands.entity(visual).add_child(body);
    }
}

/// La luce della Lanterna di Vetro di Tiro, portata al fianco (QS-02).
#[derive(Component)]
pub struct CarriedLantern;

/// Potenza e portata della lanterna: calibrata in HDR per rischiarare con fiamma ambrata naturale
/// i sentieri notturni e le grotte senza saturare l'erba ai piedi del personaggio.
const LANTERN_LUMENS: f32 = 82_000.0;
const LANTERN_RANGE: f32 = 20.0;

/// Sistema: la lanterna accesa (dalla barra o dall'inventario) segue il giocatore, all'altezza
/// della cintura; spenta, o se non la si ha più, la luce sparisce.
pub fn carried_lantern(
    mut commands: Commands,
    equip: Res<Equipment>,
    visuals: Query<&GlobalTransform, With<crate::player::PlayerVisual>>,
    mut lights: Query<(Entity, &mut Transform), With<CarriedLantern>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let Ok(body) = visuals.single() else {
        return;
    };
    // Appesa alla cintura sul fianco sinistro, un poco in avanti: illumina davanti a sé. Il corpo
    // fisico del giocatore non ruota mai (ruota solo la figura), e con la sua «destra» la lanterna
    // restava sempre dallo stesso lato del mondo, come sospesa (segnalazione 2026-11-19_21-08-11).
    let at = body.translation() + body.forward() * 0.22 - body.right() * 0.3 + Vec3::Y * 0.05;
    if !equip.lantern {
        for (e, _) in &lights {
            commands.entity(e).despawn();
        }
        return;
    }
    if let Some((_, mut tf)) = lights.iter_mut().next() {
        tf.translation = at;
        return;
    }
    let lantern_iron = materials.add(StandardMaterial {
        base_color: Color::srgb(0.24, 0.20, 0.16),
        metallic: 0.85,
        perceptual_roughness: 0.42,
        ..default()
    });
    let cage = meshes.add(carried_lantern_cage_mesh());
    commands
        .spawn((
            crate::scene::SceneNode,
            CarriedLantern,
            Mesh3d(meshes.add(Cylinder::new(0.052, 0.15))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(1.0, 0.85, 0.5),
                emissive: LinearRgba::rgb(14.0, 8.0, 2.5),
                ..default()
            })),
            PointLight {
                color: Color::srgb(1.0, 0.82, 0.55),
                intensity: LANTERN_LUMENS,
                range: LANTERN_RANGE,
                shadow_maps_enabled: false,
                ..default()
            },
            Transform::from_translation(at),
            one_engine::light::NotShadowCaster,
        ))
        .with_children(|c| {
            c.spawn((
                Mesh3d(cage),
                MeshMaterial3d(lantern_iron),
                Transform::default(),
                one_engine::light::NotShadowCaster,
            ));
        });
    info!("[INVENTORY] lanterna di Tiro accesa");
}

// ---------------------------------------------------------------------------------------------
// Geometria scolpita di spade, asce, archi, scudi e lanterna
// ---------------------------------------------------------------------------------------------

fn build_flat_shaded_mesh(tris: &[[Vec3; 3]]) -> Mesh {
    let mut pos = Vec::with_capacity(tris.len() * 3);
    let mut nor = Vec::with_capacity(tris.len() * 3);
    let mut uv = Vec::with_capacity(tris.len() * 3);
    let mut idx = Vec::with_capacity(tris.len() * 3);
    for [a, b, c] in tris {
        let n = (*b - *a).cross(*c - *a).normalize_or(Vec3::Z);
        let base = pos.len() as u32;
        for p in [*a, *b, *c] {
            pos.push(p.to_array());
            nor.push(n.to_array());
            uv.push([p.x * 2.0 + 0.5, p.y * 1.5]);
        }
        idx.extend([base, base + 1, base + 2]);
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_indices(Indices::U32(idx));
    let _ = m.generate_tangents();
    m
}

fn push_quad(tris: &mut Vec<[Vec3; 3]>, a: Vec3, b: Vec3, c: Vec3, d: Vec3) {
    tris.push([a, b, c]);
    tris.push([a, c, d]);
}

/// Lama a doppio filo con costolatura romboidale, sguscio e punta acuminata.
fn sword_blade_mesh(len: f32, half_w_full: f32) -> Mesh {
    let hw = half_w_full * 0.5;
    let rings = [
        (0.00f32, hw, 0.0095f32),
        (len * 0.55, hw * 0.86, 0.0080),
        (len * 0.84, hw * 0.56, 0.0055),
        (len, 0.001, 0.001),
    ];
    let mut tris = Vec::new();
    for w in rings.windows(2) {
        let (y0, w0, t0) = w[0];
        let (y1, w1, t1) = w[1];
        let l0 = Vec3::new(-w0, y0, 0.0);
        let r0 = Vec3::new(w0, y0, 0.0);
        let f0 = Vec3::new(0.0, y0, t0);
        let b0 = Vec3::new(0.0, y0, -t0);
        let l1 = Vec3::new(-w1, y1, 0.0);
        let r1 = Vec3::new(w1, y1, 0.0);
        let f1 = Vec3::new(0.0, y1, t1);
        let b1 = Vec3::new(0.0, y1, -t1);
        push_quad(&mut tris, l0, f0, f1, l1);
        push_quad(&mut tris, f0, r0, r1, f1);
        push_quad(&mut tris, r0, b0, b1, r1);
        push_quad(&mut tris, b0, l0, l1, b1);
    }
    build_flat_shaded_mesh(&tris)
}

/// Guardia a bracci leggermente incurvati verso la lama + pomolo a disco smussato.
fn sword_hilt_metal_mesh(span: f32) -> Mesh {
    let mut tris = Vec::new();
    let box_part = |tris: &mut Vec<[Vec3; 3]>, c: Vec3, s: Vec3, rot: Quat| {
        let h = s * 0.5;
        let v = |x: f32, y: f32, z: f32| c + rot * Vec3::new(x * h.x, y * h.y, z * h.z);
        push_quad(
            tris,
            v(-1., -1., 1.),
            v(1., -1., 1.),
            v(1., 1., 1.),
            v(-1., 1., 1.),
        );
        push_quad(
            tris,
            v(1., -1., -1.),
            v(-1., -1., -1.),
            v(-1., 1., -1.),
            v(1., 1., -1.),
        );
        push_quad(
            tris,
            v(1., -1., 1.),
            v(1., -1., -1.),
            v(1., 1., -1.),
            v(1., 1., 1.),
        );
        push_quad(
            tris,
            v(-1., -1., -1.),
            v(-1., -1., 1.),
            v(-1., 1., 1.),
            v(-1., 1., -1.),
        );
        push_quad(
            tris,
            v(-1., 1., 1.),
            v(1., 1., 1.),
            v(1., 1., -1.),
            v(-1., 1., -1.),
        );
        push_quad(
            tris,
            v(-1., -1., -1.),
            v(1., -1., -1.),
            v(1., -1., 1.),
            v(-1., -1., 1.),
        );
    };
    box_part(
        &mut tris,
        Vec3::new(0.0, 0.148, 0.0),
        Vec3::new(0.075, 0.036, 0.042),
        Quat::IDENTITY,
    );
    for s in [-1.0f32, 1.0] {
        box_part(
            &mut tris,
            Vec3::new(s * span * 0.27, 0.153, 0.0),
            Vec3::new(span * 0.50, 0.022, 0.028),
            Quat::from_rotation_z(s * 0.11),
        );
    }
    // Pomolo sfaccettato in fondo all'impugnatura.
    box_part(
        &mut tris,
        Vec3::new(0.0, -0.055, 0.0),
        Vec3::new(0.048, 0.044, 0.030),
        Quat::IDENTITY,
    );
    build_flat_shaded_mesh(&tris)
}

/// Ferro d'ascia barbuta con lama svasata, tagliente arcuato sottile e contropeso posteriore.
fn bearded_axe_blade_mesh() -> Mesh {
    let mut tris = Vec::new();
    // Profilo sul piano XY: dall'occhio (x=0.02) fino al filo arcuato (x=0.25), con barba inferiore.
    let inner = [
        Vec2::new(0.02, 0.07),
        Vec2::new(0.02, 0.02),
        Vec2::new(0.02, -0.03),
        Vec2::new(0.02, -0.06),
    ];
    let mid = [
        Vec2::new(0.14, 0.11),
        Vec2::new(0.15, 0.03),
        Vec2::new(0.14, -0.07),
        Vec2::new(0.11, -0.15),
    ];
    let edge = [
        Vec2::new(0.23, 0.14),
        Vec2::new(0.26, 0.04),
        Vec2::new(0.25, -0.08),
        Vec2::new(0.20, -0.19),
    ];
    for i in 0..3 {
        let (a0, a1) = (inner[i], inner[i + 1]);
        let (m0, m1) = (mid[i], mid[i + 1]);
        let (e0, e1) = (edge[i], edge[i + 1]);
        let (ti, tm) = (0.018f32, 0.009f32);
        push_quad(
            &mut tris,
            Vec3::new(a1.x, a1.y, ti),
            Vec3::new(m1.x, m1.y, tm),
            Vec3::new(m0.x, m0.y, tm),
            Vec3::new(a0.x, a0.y, ti),
        );
        push_quad(
            &mut tris,
            Vec3::new(m1.x, m1.y, tm),
            Vec3::new(e1.x, e1.y, 0.0),
            Vec3::new(e0.x, e0.y, 0.0),
            Vec3::new(m0.x, m0.y, tm),
        );
        push_quad(
            &mut tris,
            Vec3::new(a0.x, a0.y, -ti),
            Vec3::new(m0.x, m0.y, -tm),
            Vec3::new(m1.x, m1.y, -tm),
            Vec3::new(a1.x, a1.y, -ti),
        );
        push_quad(
            &mut tris,
            Vec3::new(m0.x, m0.y, -tm),
            Vec3::new(e0.x, e0.y, 0.0),
            Vec3::new(e1.x, e1.y, 0.0),
            Vec3::new(m1.x, m1.y, -tm),
        );
    }
    // Chiusura superiore e barba inferiore + battente posteriore.
    push_quad(
        &mut tris,
        Vec3::new(inner[0].x, inner[0].y, 0.018),
        Vec3::new(mid[0].x, mid[0].y, 0.009),
        Vec3::new(mid[0].x, mid[0].y, -0.009),
        Vec3::new(inner[0].x, inner[0].y, -0.018),
    );
    push_quad(
        &mut tris,
        Vec3::new(inner[3].x, inner[3].y, -0.018),
        Vec3::new(mid[3].x, mid[3].y, -0.009),
        Vec3::new(mid[3].x, mid[3].y, 0.009),
        Vec3::new(inner[3].x, inner[3].y, 0.018),
    );
    // Tallone posteriore a martello.
    for s in [-1.0f32, 1.0] {
        let z = s * 0.015;
        let _ = z;
    }
    push_quad(
        &mut tris,
        Vec3::new(-0.075, -0.03, 0.016),
        Vec3::new(-0.02, -0.04, 0.018),
        Vec3::new(-0.02, 0.04, 0.018),
        Vec3::new(-0.075, 0.03, 0.016),
    );
    push_quad(
        &mut tris,
        Vec3::new(-0.075, 0.03, -0.016),
        Vec3::new(-0.02, 0.04, -0.018),
        Vec3::new(-0.02, -0.04, -0.018),
        Vec3::new(-0.075, -0.03, -0.016),
    );
    build_flat_shaded_mesh(&tris)
}

/// Fusto d'arco ricurvo a 10 segmenti rastremati verso i flettenti.
fn recurve_bow_stave_mesh(recurve: bool) -> Mesh {
    let segs = 10usize;
    let sides = 6usize;
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();
    for i in 0..=segs {
        let t = i as f32 / segs as f32 * 2.0 - 1.0; // -1..1
        let a = t.abs();
        let y = t * 0.70;
        let bend = a * a * 0.21
            - if recurve {
                (a - 0.72).max(0.0).powi(2) * 0.45
            } else {
                0.0
            };
        let r = 0.019 * (1.0 - 0.52 * a) + 0.004;
        for k in 0..=sides {
            let ang = k as f32 / sides as f32 * std::f32::consts::TAU;
            let n = Vec3::new(ang.cos(), 0.0, ang.sin());
            let p = Vec3::new(n.x * r, y, bend + n.z * r);
            pos.push(p.to_array());
            nor.push(n.to_array());
            uv.push([k as f32 / sides as f32 * 0.3, (t + 1.0) * 0.7]);
        }
    }
    let stride = (sides + 1) as u32;
    for i in 0..segs as u32 {
        for k in 0..sides as u32 {
            let b = i * stride + k;
            let up = b + stride;
            idx.extend([b, up, b + 1, b + 1, up, up + 1]);
        }
    }
    let mut m = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    m.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    m.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    m.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    m.insert_indices(Indices::U32(idx));
    let _ = m.generate_tangents();
    m
}

/// Scudo bombato a mandorla/arrotondato con bordo metallico chiodato e umbone emisferico centrale.
fn curved_shield_meshes(meshes: &mut Assets<Mesh>) -> (Handle<Mesh>, Handle<Mesh>) {
    let segs = 16usize;
    let (hy, hz, th) = (0.38f32, 0.28f32, 0.026f32);
    let mut pos = Vec::new();
    let mut nor = Vec::new();
    let mut uv = Vec::new();
    let mut idx = Vec::new();

    // Centro bombato verso -X (esterno del braccio sinistro) e centro posteriore.
    pos.push([-0.045, 0.0, 0.0]);
    nor.push([-1.0, 0.0, 0.0]);
    uv.push([0.5, 0.5]);
    pos.push([-0.045 + th, 0.0, 0.0]);
    nor.push([1.0, 0.0, 0.0]);
    uv.push([0.5, 0.5]);

    for k in 0..=segs {
        let a = k as f32 / segs as f32 * std::f32::consts::TAU;
        // Sagoma leggermente più appuntita in basso (scudo cavalleresco).
        let sy = a.sin();
        let taper = if sy < 0.0 { 1.0 + 0.18 * sy } else { 1.0 };
        let y = sy * hy;
        let z = a.cos() * hz * taper;
        let nf = Vec3::new(-1.0, sy * 0.22, a.cos() * 0.26).normalize();
        pos.push([0.0, y, z]);
        nor.push(nf.to_array());
        uv.push([0.5 + z, 0.5 + y]);
        pos.push([th, y, z]);
        nor.push([1.0, 0.0, 0.0]);
        uv.push([0.5 + z, 0.5 + y]);
    }
    for k in 0..segs as u32 {
        let f0 = 2 + k * 2;
        let f1 = 2 + (k + 1) * 2;
        let b0 = f0 + 1;
        let b1 = f1 + 1;
        idx.extend([0, f1, f0, 1, b0, b1]);
    }
    let mut body = Mesh::new(
        PrimitiveTopology::TriangleList,
        RenderAssetUsages::RENDER_WORLD,
    );
    body.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    body.insert_attribute(Mesh::ATTRIBUTE_NORMAL, nor);
    body.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    body.insert_indices(Indices::U32(idx));
    let _ = body.generate_tangents();

    // Cerchione perimetrale metallico + umbone centrale bombato.
    let mut rim_tris = Vec::new();
    for k in 0..segs {
        let a0 = k as f32 / segs as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / segs as f32 * std::f32::consts::TAU;
        let pt = |a: f32, scale: f32, x: f32| {
            let sy = a.sin();
            let taper = if sy < 0.0 { 1.0 + 0.18 * sy } else { 1.0 };
            Vec3::new(x, sy * hy * scale, a.cos() * hz * taper * scale)
        };
        push_quad(
            &mut rim_tris,
            pt(a0, 0.92, -0.006),
            pt(a0, 1.03, -0.002),
            pt(a1, 1.03, -0.002),
            pt(a1, 0.92, -0.006),
        );
        push_quad(
            &mut rim_tris,
            pt(a0, 1.03, -0.002),
            pt(a0, 1.03, th + 0.004),
            pt(a1, 1.03, th + 0.004),
            pt(a1, 1.03, -0.002),
        );
        // Cupola dell'umbone centrale.
        let b0 = Vec3::new(-0.044, a0.sin() * 0.085, a0.cos() * 0.085);
        let b1 = Vec3::new(-0.044, a1.sin() * 0.085, a1.cos() * 0.085);
        let tip = Vec3::new(-0.095, 0.0, 0.0);
        rim_tris.push([tip, b1, b0]);
    }
    (
        meshes.add(body),
        meshes.add(build_flat_shaded_mesh(&rim_tris)),
    )
}

/// Gabbia in ferro battuto per la Lanterna di Vetro di Tiro portata alla cintura.
fn carried_lantern_cage_mesh() -> Mesh {
    let mut tris = Vec::new();
    let add_box = |tris: &mut Vec<[Vec3; 3]>, c: Vec3, s: Vec3| {
        let h = s * 0.5;
        let v = |x: f32, y: f32, z: f32| c + Vec3::new(x * h.x, y * h.y, z * h.z);
        push_quad(
            tris,
            v(-1., -1., 1.),
            v(1., -1., 1.),
            v(1., 1., 1.),
            v(-1., 1., 1.),
        );
        push_quad(
            tris,
            v(1., -1., -1.),
            v(-1., -1., -1.),
            v(-1., 1., -1.),
            v(1., 1., -1.),
        );
        push_quad(
            tris,
            v(1., -1., 1.),
            v(1., -1., -1.),
            v(1., 1., -1.),
            v(1., 1., 1.),
        );
        push_quad(
            tris,
            v(-1., -1., -1.),
            v(-1., -1., 1.),
            v(-1., 1., 1.),
            v(-1., 1., -1.),
        );
        push_quad(
            tris,
            v(-1., 1., 1.),
            v(1., 1., 1.),
            v(1., 1., -1.),
            v(-1., 1., -1.),
        );
        push_quad(
            tris,
            v(-1., -1., -1.),
            v(1., -1., -1.),
            v(1., -1., 1.),
            v(-1., -1., 1.),
        );
    };
    add_box(
        &mut tris,
        Vec3::new(0.0, -0.082, 0.0),
        Vec3::new(0.13, 0.020, 0.13),
    );
    add_box(
        &mut tris,
        Vec3::new(0.0, 0.082, 0.0),
        Vec3::new(0.14, 0.024, 0.14),
    );
    add_box(
        &mut tris,
        Vec3::new(0.0, 0.112, 0.0),
        Vec3::new(0.07, 0.038, 0.07),
    );
    for sx in [-0.056f32, 0.056] {
        for sz in [-0.056f32, 0.056] {
            add_box(
                &mut tris,
                Vec3::new(sx, 0.0, sz),
                Vec3::new(0.012, 0.16, 0.012),
            );
        }
    }
    build_flat_shaded_mesh(&tris)
}
