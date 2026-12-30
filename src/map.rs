//! Mappa in gioco (tasto M): vista dall'alto "da drone" della scena reale.
//!
//! Invece di disegnare una mappa a parte si rende il mondo vero con una camera
//! ortografica rivolta verso il basso (nord in alto: N = -Z, E = +X, come la
//! bussola): terreno, casetta e tutto ciò che verrà aggiunto compaiono da soli.
//! Sopra la scena egui disegna la bussola (in alto a sinistra, in una zona
//! vuota), il segnalino del giocatore e le etichette.
//!
//! Lo zoom è predisposto in `MapView` (`zoom_in`/`zoom_out`, rotella e +/-).
//! La vista si sposta con frecce/WASD o trascinando (tasto centrale; il sinistro
//! quando il debug F4 è spento); C la ricentra sul giocatore.
//!
//! Sottoterra (beta 067, segnalazione 2026-11-19_22-12-47) la mappa si apre sul sotterraneo: la
//! camera scende appena sopra il giocatore, sotto la volta, e si vedono i pavimenti delle gallerie
//! invece della superficie; Tab passa alla mappa dell'isola, col segnalino dove sei, e ritorno.

use one_engine::camera::{ClearColorConfig, ScalingMode};
use one_engine::input::mouse::{MouseMotion, MouseWheel};
use one_engine::light::Skybox;
use one_engine::prelude::*;
use one_engine::ui::egui;

/// Lato (m) del terreno (isola + mare attorno).
/// Altezza della camera sopra il terreno.
const MAP_CAM_HEIGHT: f32 = 300.0;
/// Fondo della mappa (carta scura) al posto del cielo.
const MAP_BACKGROUND: Color = Color::srgb(0.10, 0.09, 0.075);
/// Luminosità minima della luce ambiente in mappa (leggibile anche di notte).
const MAP_AMBIENT: f32 = 450.0;

/// Stato dello zoom della mappa: `zoom` = altezza (m) di mondo mostrata.
#[derive(Resource)]
pub struct MapView {
    pub zoom: f32,
    pub min: f32,
    pub max: f32,
    /// Centro della vista (x, z) in metri.
    pub center: Vec2,
    /// Quota della camera per la mappa del sotterraneo, se la mappa è stata aperta sottoterra.
    pub under: Option<f32>,
    /// Si sta guardando la mappa del sotterraneo (non quella dell'isola).
    pub showing_under: bool,
    /// Senza scritte né bussola (le immagini delle regioni, dal pilota automatico).
    pub bare: bool,
}

/// Zoom iniziale della mappa di un sotterraneo (m di mondo in altezza).
const UNDER_ZOOM: f32 = 45.0;
/// Sopra la testa almeno tanto terreno (m) perché si sia sottoterra.
const UNDER_DEPTH: f32 = 2.5;
/// Quota della camera del sotterraneo sopra i piedi: sotto la volta delle gallerie.
const UNDER_CAM: f32 = 2.2;

/// Riquadro (x, z) di tutte le regioni nelle coordinate della regione corrente: fin lì si sposta
/// la vista della mappa comune.
pub fn common_bounds() -> (Vec2, Vec2) {
    let here = crate::region::current();
    crate::region::Region::ALL.into_iter().fold(
        (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN)),
        |(lo, hi), r| {
            let c = r.point_in(Vec2::ZERO, here);
            let h = Vec2::splat(r.size() / 2.0);
            (lo.min(c - h), hi.max(c + h))
        },
    )
}

/// Zoom massimo della mappa comune: tutte le regioni in vista.
fn common_extent() -> f32 {
    let (lo, hi) = common_bounds();
    (hi - lo).max_element() * 1.1
}

/// Il giocatore in `p` è sottoterra (terreno o fondale ben sopra la testa)? Restituisce la quota a
/// cui mettere la camera della mappa del sotterraneo.
pub fn underground_camera(field: &crate::terrain::TerrainField, p: Vec3) -> Option<f32> {
    (field.height_at(p.x, p.z) > p.y + UNDER_DEPTH).then_some(p.y + UNDER_CAM)
}

impl MapView {
    /// Quota della camera: sopra l'isola o sotto la volta del sotterraneo.
    pub fn camera_height(&self) -> f32 {
        match self.under {
            Some(h) if self.showing_under => h,
            _ => MAP_CAM_HEIGHT,
        }
    }
}

impl Default for MapView {
    fn default() -> Self {
        Self {
            zoom: 180.0,
            min: 20.0,
            max: crate::terrain::size() * 1.3,
            center: Vec2::ZERO,
            under: None,
            showing_under: false,
            bare: false,
        }
    }
}

impl MapView {
    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom / 1.2).max(self.min);
    }
    pub fn zoom_out(&mut self) {
        self.zoom = (self.zoom * 1.2).min(self.max);
    }
}

/// Camera salvata all'ingresso in mappa, ripristinata all'uscita.
#[derive(Resource, Default)]
pub struct SavedCamera(Option<Saved>);

pub struct Saved {
    transform: Transform,
    projection: Projection,
    clear: ClearColorConfig,
    skybox: Option<Skybox>,
}

/// OnEnter(Map): porta la camera sopra la scena, in ortografica, nord in alto.
#[allow(clippy::type_complexity)]
pub fn enter_map(
    mut commands: Commands,
    mut view: ResMut<MapView>,
    mut saved: ResMut<SavedCamera>,
    mut cameras: Query<
        (
            Entity,
            &mut Transform,
            &mut Projection,
            &mut Camera,
            Option<&Skybox>,
        ),
        With<Camera3d>,
    >,
    players: Query<&GlobalTransform, (With<crate::player::Player>, Without<Camera>)>,
    field: Option<Res<crate::terrain::TerrainField>>,
) {
    let Ok((entity, mut tf, mut proj, mut cam, skybox)) = cameras.single_mut() else {
        return;
    };
    crate::perf::event(crate::perf::Event::Map, "aperta");
    // L'isola si vede tutta, centrata; il continente è grande: la mappa si apre sul giocatore.
    let big = crate::terrain::size() > 400.0;
    view.max = crate::terrain::size() * 1.3;
    view.zoom = if big { 420.0 } else { 180.0 };
    let start = players
        .single()
        .ok()
        .filter(|_| big)
        .map_or(Vec2::ZERO, |p| p.translation().xz());
    saved.0 = Some(Saved {
        transform: *tf,
        projection: *proj,
        clear: cam.clear_color,
        skybox: skybox.cloned(),
    });
    view.center = start;
    // Sottoterra la mappa si apre sul sotterraneo, stretta attorno al giocatore.
    let me = players.single().ok().map(|p| p.translation());
    view.bare = false;
    view.max = view.max.max(common_extent());
    view.under = field
        .as_deref()
        .zip(me)
        .and_then(|(f, p)| underground_camera(f, p));
    view.showing_under = view.under.is_some();
    if let (true, Some(p)) = (view.showing_under, me) {
        view.center = p.xz();
        view.zoom = UNDER_ZOOM;
        info!("[MAP] mappa del sotterraneo a quota {:.1}", p.y);
    }
    let c = view.center;
    *tf = Transform::from_xyz(c.x, view.camera_height(), c.y)
        .looking_at(Vec3::new(c.x, -1000.0, c.y), Vec3::NEG_Z);
    *proj = Projection::Orthographic(OrthographicProjection {
        scaling_mode: ScalingMode::FixedVertical {
            viewport_height: view.zoom,
        },
        near: 0.0,
        far: 2000.0,
        ..OrthographicProjection::default_3d()
    });
    cam.clear_color = ClearColorConfig::Custom(MAP_BACKGROUND);
    commands.entity(entity).remove::<Skybox>();
    info!("[MAP] mappa aperta");
}

/// OnExit(Map): ripristina camera, proiezione, sfondo e cielo.
pub fn exit_map(
    mut commands: Commands,
    mut saved: ResMut<SavedCamera>,
    mut cameras: Query<(Entity, &mut Transform, &mut Projection, &mut Camera), With<Camera3d>>,
) {
    let (Ok((entity, mut tf, mut proj, mut cam)), Some(s)) = (cameras.single_mut(), saved.0.take())
    else {
        return;
    };
    *tf = s.transform;
    *proj = s.projection;
    cam.clear_color = s.clear;
    if let Some(sky) = s.skybox {
        commands.entity(entity).insert(sky);
    }
    info!("[MAP] mappa chiusa");
}

/// Zoom (rotella, +/-) e spostamento (frecce/WASD, trascinamento, C = sul giocatore).
#[allow(clippy::too_many_arguments)]
pub fn map_zoom(
    time: Res<Time<Real>>,
    keys: Res<ButtonInput<KeyCode>>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut wheel: MessageReader<MouseWheel>,
    mut motion: MessageReader<MouseMotion>,
    mut view: ResMut<MapView>,
    debug: Res<crate::debug_place::DebugPlace>,
    mut contexts: one_engine::ui::EguiContexts,
    windows: Query<&Window>,
    mut cameras: Query<(&mut Projection, &mut Transform), With<Camera3d>>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
) {
    let mut steps = 0.0;
    for ev in wheel.read() {
        steps += ev.y.signum();
    }
    if keys.just_pressed(KeyCode::Equal) || keys.just_pressed(KeyCode::NumpadAdd) {
        steps += 1.0;
    }
    if keys.just_pressed(KeyCode::Minus) || keys.just_pressed(KeyCode::NumpadSubtract) {
        steps -= 1.0;
    }
    if steps > 0.0 {
        view.zoom_in();
    } else if steps < 0.0 {
        view.zoom_out();
    }

    let (egui_kb, egui_ptr) = contexts.ctx_mut().map_or((false, false), |c| {
        (c.egui_wants_keyboard_input(), c.is_pointer_over_egui())
    });
    // Tab: dal sotterraneo alla mappa dell'isola (col segnalino dove sei) e ritorno.
    if keys.just_pressed(KeyCode::Tab) && !egui_kb && view.under.is_some() {
        view.showing_under = !view.showing_under;
        let me = players.single().map(|p| p.translation().xz()).ok();
        if view.showing_under {
            view.zoom = UNDER_ZOOM;
            view.center = me.unwrap_or(view.center);
        } else {
            let big = crate::terrain::size() > 400.0;
            view.zoom = if big { 420.0 } else { 180.0 };
            view.center = if big {
                me.unwrap_or_default()
            } else {
                Vec2::ZERO
            };
        }
        info!(
            "[MAP] {}",
            if view.showing_under {
                "mappa del sotterraneo"
            } else {
                "mappa dell'isola"
            }
        );
    }
    // Spostamento da tastiera (la velocità cresce con lo zoom).
    let mut dir = Vec2::ZERO;
    if !egui_kb {
        if keys.pressed(KeyCode::ArrowLeft) || keys.pressed(KeyCode::KeyA) {
            dir.x -= 1.0;
        }
        if keys.pressed(KeyCode::ArrowRight) || keys.pressed(KeyCode::KeyD) {
            dir.x += 1.0;
        }
        if keys.pressed(KeyCode::ArrowUp) || keys.pressed(KeyCode::KeyW) {
            dir.y -= 1.0; // nord = -Z
        }
        if keys.pressed(KeyCode::ArrowDown) || keys.pressed(KeyCode::KeyS) {
            dir.y += 1.0;
        }
    }
    let zoom = view.zoom;
    if dir != Vec2::ZERO {
        view.center += dir.normalize() * zoom * 0.6 * time.delta_secs();
    }
    // Trascinamento: tasto centrale sempre, sinistro solo a debug spento.
    let dragging = buttons.pressed(MouseButton::Middle)
        || (!debug.on && buttons.pressed(MouseButton::Left) && !egui_ptr);
    let mut delta = Vec2::ZERO;
    for ev in motion.read() {
        delta += ev.delta;
    }
    if dragging && let Ok(w) = windows.single() {
        let per_px = zoom / w.height().max(1.0);
        view.center -= Vec2::new(delta.x, delta.y) * per_px;
    }
    if keys.just_pressed(KeyCode::KeyC)
        && !egui_kb
        && let Ok(p) = players.single()
    {
        view.center = Vec2::new(p.translation().x, p.translation().z);
    }
    // La vista va fin sopra l'altra regione, nella mappa comune.
    let (lo, hi) = common_bounds();
    view.center = view.center.clamp(lo, hi);

    if let Ok((mut proj, mut tf)) = cameras.single_mut() {
        if let Projection::Orthographic(o) = &mut *proj {
            o.scaling_mode = ScalingMode::FixedVertical {
                viewport_height: view.zoom,
            };
        }
        let c = view.center;
        *tf = Transform::from_xyz(c.x, view.camera_height(), c.y)
            .looking_at(Vec3::new(c.x, -1000.0, c.y), Vec3::NEG_Z);
    }
}

/// Il mare fra le regioni della mappa comune: quello delle immagini delle regioni (il mare di
/// `sea_on_map` fotografato), perché non se ne vedano i bordi.
const MAP_SEA: Color = Color::srgb(0.135, 0.348, 0.49);

/// Le altre regioni nella mappa comune: l'immagine dall'alto di ognuna e il mare sotto.
#[derive(Component)]
pub struct OtherRegionMap;

/// OnEnter(Map): la mappa comune (beta 067, segnalazione 2026-11-19_22-37-08). Ogni regione ha le
/// sue coordinate, ma nel mondo comune stanno l'una accanto all'altra (`Region::origin`): le altre
/// regioni compaiono al loro posto con l'immagine fatta dal gioco stesso
/// (`scripts/make_region_maps.sh`), e sotto tutto c'è il mare.
pub fn spawn_other_regions(
    mut commands: Commands,
    assets: Res<AssetServer>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
) {
    let here = crate::region::current();
    let (lo, hi) = common_bounds();
    let pad = Vec2::splat(400.0);
    let (lo, hi) = (lo - pad, hi + pad);
    let mid = (lo + hi) / 2.0;
    commands.spawn((
        OtherRegionMap,
        Mesh3d(meshes.add(Plane3d::default().mesh().size(hi.x - lo.x, hi.y - lo.y))),
        MeshMaterial3d(materials.add(StandardMaterial {
            base_color: MAP_SEA,
            unlit: true,
            fog_enabled: false,
            ..default()
        })),
        Transform::from_xyz(mid.x, -40.0, mid.y),
        one_engine::light::NotShadowCaster,
    ));
    for r in crate::region::Region::ALL {
        if r == here {
            continue;
        }
        let c = r.point_in(Vec2::ZERO, here);
        commands.spawn((
            OtherRegionMap,
            Mesh3d(meshes.add(Plane3d::default().mesh().size(r.size(), r.size()))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color_texture: Some(assets.load(format!("textures/mappa/{}.jpg", r.key()))),
                unlit: true,
                fog_enabled: false,
                ..default()
            })),
            Transform::from_xyz(c.x, 0.0, c.y),
            one_engine::light::NotShadowCaster,
        ));
    }
}

/// OnExit(Map): via le altre regioni.
pub fn despawn_other_regions(mut commands: Commands, maps: Query<Entity, With<OtherRegionMap>>) {
    for e in &maps {
        commands.entity(e).despawn();
    }
}

/// I luoghi delle altre regioni, nelle coordinate della regione corrente, per i nomi sulla mappa
/// comune (letti una volta per regione).
pub fn other_region_places() -> Vec<(String, Vec2)> {
    use std::sync::OnceLock;
    type Places = Vec<(crate::region::Region, Vec<(String, Vec2)>)>;
    static PLACES: OnceLock<Places> = OnceLock::new();
    let all = PLACES.get_or_init(|| {
        crate::region::Region::ALL
            .into_iter()
            .map(|r| {
                let spec = crate::water::parse_spec(&crate::region::world_text_of(r, "isola.txt"));
                (r, spec.places)
            })
            .collect()
    });
    let here = crate::region::current();
    all.iter()
        .filter(|(r, _)| *r != here)
        .flat_map(|(r, places)| {
            places
                .iter()
                .map(move |(name, at)| (name.clone(), r.point_in(*at, here)))
        })
        .collect()
}

/// Superficie nascosta nella mappa del sotterraneo, con la visibilità da rimettere.
#[derive(Resource, Default)]
pub struct HiddenSurface(Vec<(Entity, Visibility)>);

/// Superficie del mondo: terreno, fondale, mare, ruscello, schiuma, boschi a riquadri.
type Surface = Or<(
    With<crate::terrain::TerrainMesh>,
    With<crate::terrain::TerrainExtra>,
    With<crate::water::SeaSurface>,
    With<crate::water::StreamSurface>,
    With<crate::water::ShoreFoam>,
    With<crate::nature::NatureChunk>,
)>;

/// Sistema (in mappa): nella mappa del sotterraneo la superficie alla stessa quota delle gallerie
/// (prato, spiaggia, mare) si nasconde, così restano solo pavimenti e muri di sotto; tornando alla
/// mappa dell'isola, o chiudendo, si rimette com'era.
pub fn map_hide_surface(
    view: Res<MapView>,
    state: Res<State<crate::AppState>>,
    mut hidden: ResMut<HiddenSurface>,
    mut surface: Query<(Entity, &mut Visibility), (Surface, Without<OtherRegionMap>)>,
    mut others: Query<&mut Visibility, With<OtherRegionMap>>,
) {
    let want = view.showing_under && view.under.is_some() && *state.get() == crate::AppState::Map;
    // Le altre regioni non c'entrano col sotterraneo.
    let other_vis = if want {
        Visibility::Hidden
    } else {
        Visibility::Inherited
    };
    for mut v in &mut others {
        if *v != other_vis {
            *v = other_vis;
        }
    }
    if want {
        // A ogni fotogramma: la schiuma della riva la riaccendono le onde (`animate_water`).
        let first = hidden.0.is_empty();
        for (e, mut vis) in &mut surface {
            if first {
                hidden.0.push((e, *vis));
            }
            if *vis != Visibility::Hidden {
                *vis = Visibility::Hidden;
            }
        }
    } else if !hidden.0.is_empty() {
        for (e, vis) in hidden.0.drain(..) {
            if let Ok((_, mut v)) = surface.get_mut(e) {
                *v = vis;
            }
        }
    }
}

/// In mappa la luce ambiente non scende sotto `MAP_AMBIENT` (dopo `update_sky`).
pub fn map_lighting(mut ambient: ResMut<GlobalAmbientLight>) {
    if ambient.brightness < MAP_AMBIENT {
        ambient.brightness = MAP_AMBIENT;
        ambient.color = Color::srgb(0.95, 0.95, 1.0);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<MapView>()
        .init_resource::<SavedCamera>()
        .init_resource::<HiddenSurface>()
        .add_systems(Update, map_hide_surface.after(crate::water::animate_water));
}

/// Overlay egui della mappa: titolo, bussola in alto a sinistra, segnalino del
/// giocatore, etichetta della casetta e legenda.
#[allow(clippy::too_many_arguments)]
pub fn draw_map_overlay(
    ctx: &egui::Context,
    camera: Option<(&Camera, &GlobalTransform)>,
    player_pos: Vec3,
    heading_deg: f32,
    hut_pos: Option<Vec3>,
    village: Option<(&str, Vec3)>,
    zoom: f32,
    known: &crate::places::Known,
    exploration: &crate::places::Exploration,
    under: Option<bool>,
) -> Option<(String, Vec3)> {
    // Luogo scoperto su cui si è fatto clic: lì porta il viaggio veloce.
    let mut picked = None;
    let click = ctx.input(|i| {
        i.pointer
            .primary_clicked()
            .then(|| i.pointer.interact_pos())
            .flatten()
    });
    let size = ctx.viewport_rect().size();
    let painter = ctx.layer_painter(egui::LayerId::new(
        egui::Order::Foreground,
        egui::Id::new("map_overlay"),
    ));
    let gold = crate::ui_style::GOLD;
    // Titolo.
    crate::ui_style::plate(
        &painter,
        egui::pos2(size.x / 2.0, 52.0),
        if under == Some(true) {
            "Sottoterra"
        } else {
            "Mappa"
        },
        26.0,
        gold,
    );

    // Bussola (rosa dei venti) in alto a sinistra: N = su, E = destra.
    let c = egui::pos2(86.0, 100.0);
    let r = 46.0;
    painter.circle_filled(c, r + 14.0, crate::ui_style::PANEL_FILL);
    painter.circle_stroke(
        c,
        r + 14.0,
        egui::Stroke::new(1.5, crate::ui_style::GOLD_EDGE),
    );
    painter.circle_stroke(
        c,
        r,
        egui::Stroke::new(1.0, egui::Color32::from_rgb(110, 118, 140)),
    );
    // Tacche ogni 45°.
    for i in 0..8 {
        let a = (i as f32) * std::f32::consts::FRAC_PI_4;
        let (s, co) = a.sin_cos();
        let len = if i % 2 == 0 { 10.0 } else { 6.0 };
        painter.line_segment(
            [
                c + egui::vec2(s, -co) * (r - len),
                c + egui::vec2(s, -co) * r,
            ],
            egui::Stroke::new(1.5, egui::Color32::from_rgb(170, 180, 205)),
        );
    }
    // Aghi: nord (oro) e sud (grigio).
    painter.add(egui::Shape::convex_polygon(
        vec![
            c + egui::vec2(0.0, -r + 6.0),
            c + egui::vec2(-7.0, 0.0),
            c + egui::vec2(7.0, 0.0),
        ],
        gold,
        egui::Stroke::NONE,
    ));
    painter.add(egui::Shape::convex_polygon(
        vec![
            c + egui::vec2(0.0, r - 6.0),
            c + egui::vec2(-7.0, 0.0),
            c + egui::vec2(7.0, 0.0),
        ],
        egui::Color32::from_rgb(120, 128, 150),
        egui::Stroke::NONE,
    ));
    for (label, dx, dy, col) in [
        ("N", 0.0, -1.0, gold),
        ("E", 1.0, 0.0, crate::ui_style::TEXT),
        ("S", 0.0, 1.0, crate::ui_style::TEXT),
        ("W", -1.0, 0.0, crate::ui_style::TEXT),
    ] {
        painter.text(
            c + egui::vec2(dx, dy) * (r + 28.0),
            egui::Align2::CENTER_CENTER,
            label,
            egui::FontId::proportional(20.0),
            col,
        );
    }

    // Segnalino del giocatore (freccia nella direzione dello sguardo) e casetta.
    if let Some((cam, cam_t)) = camera {
        if let Ok(p) = cam.world_to_viewport(cam_t, player_pos) {
            let pos = crate::ui_style::screen_to_ui(ctx, p);
            let b = heading_deg.to_radians();
            let dir = egui::vec2(b.sin(), -b.cos());
            let perp = egui::vec2(-dir.y, dir.x);
            painter.add(egui::Shape::convex_polygon(
                vec![
                    pos + dir * 13.0,
                    pos - dir * 8.0 + perp * 8.0,
                    pos - dir * 4.0,
                    pos - dir * 8.0 - perp * 8.0,
                ],
                egui::Color32::from_rgb(255, 90, 70),
                egui::Stroke::new(1.5, egui::Color32::WHITE),
            ));
            painter.text(
                pos + egui::vec2(0.0, 22.0),
                egui::Align2::CENTER_CENTER,
                "Tu",
                egui::FontId::proportional(16.0),
                egui::Color32::WHITE,
            );
        }
        // Il paese si vede sempre; gli altri luoghi solo dopo averli scoperti (ADR 0037).
        let mut label = |name: &str, text: &str, world: Vec3, size: f32, color| {
            let Ok(p) = cam.world_to_viewport(cam_t, world) else {
                return;
            };
            let at = crate::ui_style::screen_to_ui(ctx, p);
            crate::ui_style::plate(&painter, at, text, size, color);
            if let (Some(c), Some(to)) = (click, known.arrival(name))
                && crate::ui_style::plate_rect(&painter, at, text, size).contains(c)
            {
                picked = Some((name.to_string(), to));
            }
        };
        if let Some((name, at)) = village {
            label(name, name, at + Vec3::Y * 6.0, 28.0, gold);
        }
        // Scoperti (con lo stato di esplorazione) e annotati con un «?» dalle voci (ADR 0046).
        let spec = crate::water::load_spec_cached();
        let grey = egui::Color32::from_rgb(170, 178, 196);
        for (name, at) in &spec.places {
            let world = Vec3::new(at.x, 6.0, at.y);
            if known.arrival(name).is_some() {
                let text = match exploration.0.get(name) {
                    Some(e) if e.complete() => format!("{name} ✓"),
                    _ => name.clone(),
                };
                label(name, &text, world, 16.0, gold);
            } else if known.rumored(name) {
                label(name, &format!("? {name}"), world, 15.0, grey);
            }
        }
        // Le altre regioni della mappa comune: il loro nome, e i luoghi già noti (senza viaggio
        // veloce: si arriva con la traversata).
        if under != Some(true) {
            let here = crate::region::current();
            for r in crate::region::Region::ALL {
                if r == here {
                    continue;
                }
                let c = r.point_in(Vec2::ZERO, here);
                let top = Vec3::new(c.x, 6.0, c.y + r.size() * 0.42);
                if let Ok(p) = cam.world_to_viewport(cam_t, top) {
                    crate::ui_style::plate(
                        &painter,
                        crate::ui_style::screen_to_ui(ctx, p),
                        r.title(),
                        24.0,
                        gold,
                    );
                }
            }
            for (name, at) in other_region_places() {
                let rumored = known.rumored(&name) && known.arrival(&name).is_none();
                if (known.arrival(&name).is_none() && !rumored) || zoom > 900.0 {
                    continue;
                }
                if let Ok(p) = cam.world_to_viewport(cam_t, Vec3::new(at.x, 6.0, at.y)) {
                    let text = if rumored {
                        format!("? {name}")
                    } else {
                        name.clone()
                    };
                    crate::ui_style::plate(
                        &painter,
                        crate::ui_style::screen_to_ui(ctx, p),
                        &text,
                        15.0,
                        grey,
                    );
                }
            }
        }
        if let Some(h) = hut_pos
            && let Ok(p) = cam.world_to_viewport(cam_t, h + Vec3::Y * 6.0)
        {
            crate::ui_style::plate(
                &painter,
                crate::ui_style::screen_to_ui(ctx, p) - egui::vec2(0.0, 26.0),
                "Capanna del Viandante",
                18.0,
                gold,
            );
        }
    }

    // Legenda comandi.
    if let Some(showing) = under {
        painter.text(
            egui::pos2(size.x / 2.0, size.y - 48.0),
            egui::Align2::CENTER_CENTER,
            if showing {
                "Tab = mappa dell'isola"
            } else {
                "Tab = torna alla mappa del sotterraneo"
            },
            egui::FontId::proportional(18.0),
            gold,
        );
    }
    painter.text(
        egui::pos2(size.x / 2.0, size.y - 22.0),
        egui::Align2::CENTER_CENTER,
        format!(
            "M / Esc = chiudi   •   Rotella o +/- = zoom ({zoom:.0} m)   •   Frecce/WASD o trascina = sposta   •   C = su di te   •   Clic su un luogo scoperto = viaggio veloce   •   ? = sentito nominare   •   ✓ = esplorato   •   F4 = debug piazzamenti"
        ),
        egui::FontId::proportional(16.0),
        egui::Color32::from_rgb(220, 226, 240),
    );
    picked
}

/// Aspetto del mare prima di aprire la mappa.
#[derive(Resource, Default)]
pub struct SavedSea(Option<(Color, bool, AlphaMode, bool)>);

/// OnEnter(Map): il mare diventa blu pieno e senza nebbia, altrimenti dall'alto si perde nel fondo.
pub fn sea_on_map(
    mut saved: ResMut<SavedSea>,
    mut materials: ResMut<Assets<crate::terrain::FadeMaterial>>,
    sea: Query<&MeshMaterial3d<crate::terrain::FadeMaterial>, With<crate::water::SeaSurface>>,
) {
    for m in &sea {
        if let Some(mut sea) = materials.get_mut(&m.0) {
            let mat = &mut sea.base;
            saved.0 = Some((mat.base_color, mat.unlit, mat.alpha_mode, mat.fog_enabled));
            mat.base_color = Color::srgb(0.1, 0.34, 0.5);
            mat.unlit = true;
            mat.alpha_mode = AlphaMode::Opaque;
            mat.fog_enabled = false;
        }
    }
}

/// OnExit(Map): rimette il mare com'era.
pub fn sea_off_map(
    mut saved: ResMut<SavedSea>,
    mut materials: ResMut<Assets<crate::terrain::FadeMaterial>>,
    sea: Query<&MeshMaterial3d<crate::terrain::FadeMaterial>, With<crate::water::SeaSurface>>,
) {
    let Some((color, unlit, alpha, fog)) = saved.0.take() else {
        return;
    };
    for m in &sea {
        if let Some(mut sea) = materials.get_mut(&m.0) {
            let mat = &mut sea.base;
            mat.base_color = color;
            mat.unlit = unlit;
            mat.alpha_mode = alpha;
            mat.fog_enabled = fog;
        }
    }
}
