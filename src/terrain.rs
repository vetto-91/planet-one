//! Terreno: heightmap PNG, mesh generato a runtime e collider heightfield.
//!
//! Il terreno usa una texture PNG in scala di grigi come heightmap: ogni pixel
//! definisce l’altezza del terreno in un punto della griglia. Il mesh viene
//! costruito a runtime da un piano suddiviso, e il collider è un heightfield
//! Avian, così il player cammina realmente sulle colline.
//!
//! Il flusso è pensato per il reset della scena e l’hot-reload dell’asset:
//!
//! - `setup_assets` carica la heightmap e registra la resource `TerrainAssets`.
//! - `spawn_terrain` crea l’entità terreno con un piano piatto segnaposto.
//! - `update_terrain` osserva l’asset e, quando la heightmap è disponibile
//!   (o cambia a runtime), genera mesh e collider e li sostituisce sul posto.

use crate::scene::{Ground, SceneNode};
use crate::village::{Road, VillageInfo, dist_to_segment, signed_distance};
use one_engine::asset::AssetEvent;
use one_engine::image::Image;
use one_engine::math::{UVec3, Vec2};
use one_engine::pbr::{ExtendedMaterial, MaterialExtension};
use one_engine::physics::prelude::*;
use one_engine::prelude::*;
use one_engine::render::mesh::{Indices, PrimitiveTopology, VertexAttributeValues};
use one_engine::shader::ShaderRef;

/// Estensione del terreno sul piano XZ (m): il piano è centrato in origine.
/// È un'isola: il quadrato centrale di `HEIGHTMAP_SIZE` m usa la heightmap, il
/// resto è procedurale (colline dolci e costa irregolare) e scende nel mare.
pub fn size() -> f32 {
    crate::region::current().size()
}
/// Lato (m) del quadrato coperto dalla heightmap PNG (centrato).
const HEIGHTMAP_SIZE: f32 = 100.0;
/// Passo (m) della griglia di vertici (dipende dalla regione).
pub(crate) fn step() -> f32 {
    crate::region::current().step()
}
/// Quota (m) del livello del mare.
pub const SEA_LEVEL: f32 = -1.0;
/// Fondale (m) oltre cui la barriera di riva ferma il giocatore: 3,5 m d'acqua, si entra in mare,
/// si nuota e si arriva alla cassa sommersa del relitto. Prima era −0,3 m, sulla sabbia asciutta, e
/// non si poteva nemmeno bagnarsi i piedi (segnalazione 2026-11-19_21-11-52).
const SHORE_LEVEL: f32 = SEA_LEVEL - 3.5;
/// Quota (m) della battigia: da qui si misura la distanza dalle onde.
const WAVE_LINE: f32 = -0.3;
/// Scala verticale della heightmap: i valori 0..255 diventano -1..+1 e poi
/// vengono moltiplicati per `HEIGHT_SCALE` (m).
const HEIGHT_SCALE: f32 = 4.0;
/// Lato (m) di un tile della texture erba.
const GRASS_TILE_M: f32 = 4.0;
/// Segno della bitangente per la griglia del terreno (V cresce verso +Z).
const TANGENT_W: f32 = 1.0;

/// Materiale standard con l'alfa che dipende dalla distanza dalla camera (ADR 0061): il mare
/// lascia vedere il fondale solo vicino, i dischi di sole e luna spariscono sotto l'orizzonte.
pub type FadeMaterial = ExtendedMaterial<StandardMaterial, DistanceFade>;

/// Parametri dello shader `assets/shaders/distance_fade.wesl`.
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct DistanceFade {
    /// Mare: (inizio, opaco, -, 0) in metri; dischi: (quota del mare, bordo del mare, -, 1).
    #[uniform(100)]
    pub params: Vec4,
}

impl MaterialExtension for DistanceFade {
    fn fragment_shader() -> ShaderRef {
        "shaders/distance_fade.wesl".into()
    }

    fn custom_shader_kind(&self) -> one_engine::render::CustomShaderKind {
        one_engine::render::CustomShaderKind::OceanOrFade {
            params: self.params.to_array(),
        }
    }
}

/// Acqua del ruscello: scorre e fa schiuma nelle rapide (`assets/shaders/stream.wesl`).
pub type StreamMaterial = ExtendedMaterial<StandardMaterial, StreamFlow>;

/// Parametri dello shader del ruscello: (velocità della corrente, schiuma delle rapide, -, -).
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone, Default)]
pub struct StreamFlow {
    #[uniform(100)]
    pub params: Vec4,
}

/// Velocità della corrente nello shader e quanta schiuma fanno le rapide.
pub const STREAM_FLOW: Vec4 = Vec4::new(1.0, 1.0, 0.0, 0.0);

impl MaterialExtension for StreamFlow {
    fn fragment_shader() -> ShaderRef {
        "shaders/stream.wesl".into()
    }

    fn custom_shader_kind(&self) -> one_engine::render::CustomShaderKind {
        one_engine::render::CustomShaderKind::Stream {
            params: self.params.to_array(),
        }
    }
}

/// Il mare è trasparente vicino alla riva e diventa progressivamente opaco entro `SEA_OPAQUE_M`,
/// così il fondale sabbioso traspare sul bagnasciuga senza mai mostrarsi al largo (ADR 0061).
pub const SEA_CLEAR_M: f32 = 5.0;
/// Lato (m) della piastrella base sul mare (le onde principali sono analitiche in spazio mondo).
const SEA_WAVE_TILE_M: f32 = 19.0;
pub const SEA_OPAQUE_M: f32 = 22.0;

impl DistanceFade {
    /// Il mare: trasparenza per profondità e Fresnel da vicino, opaco lontano (`params.z` = moto onde).
    pub fn sea() -> Self {
        Self {
            params: Vec4::new(SEA_CLEAR_M, SEA_OPAQUE_M, 1.0, 0.0),
        }
    }

    /// Sole e luna: tagliati all'orizzonte del mare, che si vede fino a `edge` metri.
    pub fn horizon(edge: f32) -> Self {
        Self {
            params: Vec4::new(SEA_LEVEL, edge, 0.0, 1.0),
        }
    }

    /// Schiuma di battigia e frangenti costieri animati (`params.x` = moto onde).
    #[allow(dead_code)]
    pub fn foam() -> Self {
        Self {
            params: Vec4::new(1.0, 0.0, 0.0, 2.0),
        }
    }
}

/// Registra il materiale del mare e dei dischi.
pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<FadeMaterial>::default())
        .add_plugins(MaterialPlugin::<StreamMaterial>::default());
}

/// Asset e stato del terreno.
#[derive(Resource)]
pub struct TerrainAssets {
    /// Handle della heightmap PNG in scala di grigi.
    pub heightmap: Handle<Image>,
    /// Handle del mesh generato dall’ultima heightmap caricata.
    /// `None` finché la heightmap non è pronta (o dopo un hot-reload).
    pub built_mesh: Option<Handle<Mesh>>,
}

/// Marker dell’entità terreno (soggetta a mesh/collider dinamici).
#[derive(Component)]
pub struct TerrainMesh;

/// Parti generate con il terreno (mare, sabbia, barriera di riva): si rifanno insieme a lui.
#[derive(Component)]
pub struct TerrainExtra;

/// Materiale del suolo, per i passi.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Surface {
    Grass,
    Dirt,
    Sand,
    Stone,
    Wood,
    Water,
    Snow,
    /// Campo di grano o orto: gli steli sfregano contro le gambe.
    Crops,
}

impl Surface {
    pub const ALL: [Surface; 8] = [
        Surface::Grass,
        Surface::Dirt,
        Surface::Sand,
        Surface::Stone,
        Surface::Wood,
        Surface::Water,
        Surface::Snow,
        Surface::Crops,
    ];
}

/// Campo di altezze del terreno (dopo la generazione) e punti della riva per il debug F3.
/// Serve ad appoggiare gli oggetti a terra senza dipendere dalla fisica.
#[derive(Resource)]
pub struct TerrainField {
    n: usize,
    h: Vec<f32>,
    shore: Vec<Vec2>,
    /// Vertici coperti da ruscello e laghetto.
    wet: Vec<bool>,
    /// Vertici di mare aperto (collegati al bordo, sotto `SEA_LEVEL`): una conca nell'entroterra
    /// più bassa del mare resta terra.
    sea: Vec<bool>,
    /// Materiale del suolo per vertice.
    surface: Vec<Surface>,
    /// Punti radi di ruscello e laghetto, per la distanza dall'acqua.
    wet_points: Vec<Vec2>,
    /// Laghetto: centro, raggio e quota dell'acqua.
    lake: Option<(Vec2, f32, f32)>,
    /// La sorgente del ruscello: centro e raggio della polla, quota dell'acqua e verso della
    /// corrente (`spring.rs`).
    spring: Option<Spring>,
    /// Buchi nel terreno (imbocchi sotterranei), vedi [`TerrainHole`].
    holes: Vec<TerrainHole>,
    /// La regione di cui sono queste quote. Al cambio di regione il campo vecchio va tolto
    /// (`scene::reset_scene`): letto con le coordinate dell'altra regione metteva gli oggetti in aria.
    region: crate::region::Region,
}

/// La sorgente del ruscello.
#[derive(Clone, Copy, Debug)]
pub struct Spring {
    pub center: Vec2,
    pub radius: f32,
    pub level: f32,
    /// Verso in cui l'acqua scende (unitario, sul piano).
    pub flow: Vec2,
}

/// Rettangolo in cui il terreno non c'è: niente mesh e il giocatore ne ignora il collider
/// (un heightfield non può avere cavità). Serve all'imbocco delle gallerie della grotta.
#[derive(Clone, Debug)]
pub struct TerrainHole {
    center: Vec2,
    yaw: f32,
    min: Vec2,
    max: Vec2,
}

impl TerrainHole {
    /// Il punto (x, z) del mondo cade nel buco?
    pub fn contains(&self, p: Vec2) -> bool {
        let (sin, cos) = self.yaw.sin_cos();
        let d = p - self.center;
        let l = Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos);
        l.x >= self.min.x && l.x <= self.max.x && l.y >= self.min.y && l.y <= self.max.y
    }
}

impl TerrainField {
    /// Le quote sono della regione in cui si gioca adesso? Se no, chi appoggia oggetti aspetta il
    /// campo nuovo (`update_terrain`).
    pub fn is_current(&self) -> bool {
        self.region == crate::region::current()
    }

    /// La sorgente del ruscello, se la regione ne ha uno.
    pub fn spring(&self) -> Option<Spring> {
        self.spring
    }

    /// Il punto è in un buco del terreno (imbocco sotterraneo)?
    pub fn in_hole(&self, x: f32, z: f32) -> bool {
        self.holes.iter().any(|h| h.contains(Vec2::new(x, z)))
    }

    /// Quota (m) del terreno in (x, z), interpolazione bilineare tra i vertici.
    pub fn height_at(&self, x: f32, z: f32) -> f32 {
        // Fuori dalla griglia dell'isola c'è il fondale dell'anello (ADR 0067), non il bordo.
        let half = size() / 2.0;
        if (x.abs() > half || z.abs() > half)
            && crate::region::current() == crate::region::Region::Isola
        {
            return crate::seabed::island_seabed(x, z);
        }
        let max = (self.n - 1) as f32;
        let fx = ((x + size() / 2.0) / step()).clamp(0.0, max);
        let fz = ((z + size() / 2.0) / step()).clamp(0.0, max);
        let (x0, z0) = (fx.floor() as usize, fz.floor() as usize);
        let (x1, z1) = ((x0 + 1).min(self.n - 1), (z0 + 1).min(self.n - 1));
        let (u, v) = (fx - x0 as f32, fz - z0 as f32);
        let at = |x: usize, z: usize| self.h[z * self.n + x];
        let top = at(x0, z0) * (1.0 - u) + at(x1, z0) * u;
        let bot = at(x0, z1) * (1.0 - u) + at(x1, z1) * u;
        top * (1.0 - v) + bot * v
    }

    /// Materiale del suolo nel vertice più vicino a (x, z).
    pub fn surface_at(&self, x: f32, z: f32) -> Surface {
        let i = |w: f32| ((w + size() / 2.0) / step()).round() as isize;
        let (ix, iz) = (i(x), i(z));
        let n = self.n as isize;
        if (0..n).contains(&ix) && (0..n).contains(&iz) {
            self.surface[(iz * n + ix) as usize]
        } else {
            Surface::Sand
        }
    }

    /// Laghetto: centro, raggio e quota dell'acqua.
    pub fn lake(&self) -> Option<(Vec2, f32, f32)> {
        self.lake
    }

    /// Distanza (m) dal punto più vicino della riva.
    pub fn distance_to_shore(&self, p: Vec2) -> f32 {
        nearest(&self.shore, p)
    }

    /// Distanza (m) da ruscello e laghetto.
    pub fn distance_to_fresh_water(&self, p: Vec2) -> f32 {
        nearest(&self.wet_points, p)
    }

    /// Il punto (x, z) è sul mare aperto (vertice più vicino)? Fuori dalla griglia è mare.
    pub fn in_sea(&self, x: f32, z: f32) -> bool {
        let i = |w: f32| ((w + size() / 2.0) / step()).round() as isize;
        let (ix, iz) = (i(x), i(z));
        let n = self.n as isize;
        !((0..n).contains(&ix) && (0..n).contains(&iz)) || self.sea[(iz * n + ix) as usize]
    }

    /// C'è acqua dolce in (x, z)?
    pub fn in_fresh_water(&self, x: f32, z: f32) -> bool {
        let i = |w: f32| ((w + size() / 2.0) / step()).round() as isize;
        let (ix, iz) = (i(x), i(z));
        let n = self.n as isize;
        (0..n).contains(&ix) && (0..n).contains(&iz) && self.wet[(iz * n + ix) as usize]
    }
}

fn nearest(points: &[Vec2], p: Vec2) -> f32 {
    points
        .iter()
        .map(|q| q.distance_squared(p))
        .fold(f32::MAX, f32::min)
        .sqrt()
}

/// Lato (m) di una piastrella della texture sabbia sul fondale esterno.
const SAND_TILE_M: f32 = 12.0;

/// Carica la heightmap e inserisce la resource [`TerrainAssets`].
///
/// Da chiamare in `Startup`: la resource vive fuori dal reset della scena,
/// quindi il terreno può essere ricostruito senza rilanciare il load dell’asset.
pub fn setup_assets(mut commands: Commands, asset_server: Res<AssetServer>) {
    let heightmap = asset_server.load("textures/terrain_heightmap.png");
    commands.insert_resource(TerrainAssets {
        heightmap,
        built_mesh: None,
    });
}

/// Spawna l’entità terreno: piano piatto segnaposto + collider cuboid.
///
/// Il mesh e il collider vengono sostituiti da [`update_terrain`] appena la
/// heightmap è disponibile. Il segnaposto serve solo a far esistere l’entità
/// fin dal primo frame, così camera e player hanno un terreno su cui appoggiarsi.
pub fn spawn_terrain(
    commands: &mut Commands,
    meshes: &mut Assets<Mesh>,
    materials: &mut Assets<StandardMaterial>,
    asset_server: &AssetServer,
) {
    let placeholder_mesh = meshes.add(Plane3d {
        half_size: Vec2::splat(size() / 2.0),
        ..Default::default()
    });

    let mut base_terrain_mat =
        crate::pbr::material(asset_server, "grass", Vec2::splat(size() / GRASS_TILE_M));
    base_terrain_mat.custom_shader_kind = one_engine::render::CustomShaderKind::TerrainSplat;
    base_terrain_mat.perceptual_roughness = 0.88;
    base_terrain_mat.metallic = 0.0;

    commands.spawn((
        SceneNode,
        Ground,
        TerrainMesh,
        crate::seasons::SeasonGround { sand: false },
        RigidBody::Static,
        // Il wireframe di F3 sul terreno (720.000 triangoli) è troppo pesante: lo sostituisce
        // `terrain_debug_gizmos`.
        DebugRender::none(),
        Collider::cuboid(size(), 1.0, size()),
        Mesh3d(placeholder_mesh),
        MeshMaterial3d(materials.add(base_terrain_mat)),
    ));
}

/// Ricostruisce mesh e collider del terreno quando serve:
///
/// - al primo caricamento della heightmap;
/// - dopo un reset della scena (il segnaposto è di nuovo attivo);
/// - dopo un hot-reload dell’asset (`AssetEvent::Modified`).
#[allow(clippy::too_many_arguments)]
pub fn update_terrain(
    mut commands: Commands,
    mut assets: ResMut<TerrainAssets>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut fade_materials: ResMut<Assets<FadeMaterial>>,
    mut stream_materials: ResMut<Assets<StreamMaterial>>,
    asset_server: Res<AssetServer>,
    mut events: MessageReader<AssetEvent<Image>>,
    terrains: Query<(Entity, &Mesh3d), With<TerrainMesh>>,
    extras: Query<Entity, With<TerrainExtra>>,
    village: Option<Res<VillageInfo>>,
    dbg: Option<Res<crate::debug_place::DebugPlace>>,
    pbr: Res<crate::pbr::PbrMaterials>,
    mut images: ResMut<Assets<Image>>,
    mut splat_res: ResMut<TerrainSplatResources>,
    mut grass_res: ResMut<GpuGrassSettings>,
) {
    // Hot-reload: se la heightmap è stata modificata, invalida il mesh attuale.
    for event in events.read() {
        if let AssetEvent::Modified { id } = event
            && *id == assets.heightmap.id()
        {
            assets.built_mesh = None;
        }
    }

    // Nessuna entità terreno (reset in corso o scena vuota): niente da fare.
    let Ok((entity, mesh3d)) = terrains.single() else {
        return;
    };

    // Se il mesh attuale è già quello costruito, niente da aggiornare.
    if let Some(built) = &assets.built_mesh
        && mesh3d.0 == *built
    {
        return;
    }

    // La heightmap non è ancora caricata: mantiene il segnaposto.
    let Some(image) = images.get(&assets.heightmap) else {
        return;
    };

    // Genera mesh e collider dalla heightmap.
    let vil = village.map(|v| (*v).clone()).unwrap_or_default();
    // Spiazzi piani sotto gli edifici visitabili.
    let pads: Vec<BuildingPad> = dbg
        .as_ref()
        .map(|d| {
            d.items
                .iter()
                .filter_map(|p| crate::buildings::interior_half(&p.kind).map(|half| (p, half)))
                .flat_map(|(p, half)| {
                    p.points.iter().enumerate().map(move |(j, q)| BuildingPad {
                        center: *q,
                        half,
                        yaw: p.yaw(j),
                    })
                })
                // Sopra la Camera di Risonanza del pozzo il terreno è piano: dove scendeva, il
                // soffitto di pietra della camera spuntava dal selciato (segnalazione
                // 2026-11-28_19-59-24).
                .chain(d.items.iter().filter(|p| p.kind == "pozzo").flat_map(|p| {
                    p.points.iter().enumerate().map(move |(j, q)| {
                        let yaw = p.yaw(j);
                        let (sin, cos) = yaw.sin_cos();
                        let l = crate::places::RESONANCE_CENTER;
                        BuildingPad {
                            center: *q + Vec2::new(l.x * cos + l.y * sin, -l.x * sin + l.y * cos),
                            half: crate::places::RESONANCE_HALF,
                            yaw,
                        }
                    })
                }))
                // Il terreno della casa del giocatore è piano fin dall'inizio (ADR 0042).
                .chain(
                    (crate::region::current() == crate::region::Region::Isola).then_some(
                        BuildingPad {
                            center: crate::house::PLOT,
                            half: crate::house::HALF,
                            yaw: 0.0,
                        },
                    ),
                )
                .collect()
        })
        .unwrap_or_default();
    let island = crate::water::load_spec();
    let (field, water) = build_field(image, &vil, &pads, &island);
    let holes: Vec<TerrainHole> = dbg
        .as_ref()
        .map(|d| {
            d.items
                .iter()
                .filter_map(|p| match p.kind.as_str() {
                    "grotta" => Some((p, crate::places::CAVE_HOLE)),
                    // Il pozzetto della Camera di Risonanza, accanto al pozzo della piazza.
                    "pozzo" => Some((p, crate::places::WELL_HOLE)),
                    _ => None,
                })
                // Il pozzo ha anche la canna, dentro il parapetto.
                .chain(
                    d.items
                        .iter()
                        .filter(|p| p.kind == "pozzo")
                        .map(|p| (p, crate::places::WELL_SHAFT_HOLE)),
                )
                .flat_map(|(p, (min, max))| {
                    p.points.iter().enumerate().map(move |(j, q)| TerrainHole {
                        center: *q,
                        yaw: p.yaw(j),
                        min,
                        max,
                    })
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default()
        .into_iter()
        // La canna del pozzo della spiaggia, quello del risveglio.
        .chain(
            (crate::region::current() == crate::region::Region::Isola).then_some(TerrainHole {
                center: crate::awakening::POOL,
                yaw: 0.0,
                min: crate::awakening::POOL_HOLE.0,
                max: crate::awakening::POOL_HOLE.1,
            }),
        )
        .collect();
    let mut mesh = build_terrain_mesh(&field);
    cut_holes(&mut mesh, &holes);
    let collider = build_terrain_collider(&field);
    let n = field.n;

    // Log diagnostico: range delle altezze.
    let (mut h_min, mut h_max) = (f32::INFINITY, f32::NEG_INFINITY);
    for h in &field.h {
        h_min = h_min.min(*h);
        h_max = h_max.max(*h);
    }
    info!(
        "terrain diagnostics: {} {n}x{n} vertices, height range [{h_min:.2}, {h_max:.2}] m, size {} m",
        crate::region::current().key(),
        size()
    );

    // Mare solo attorno all'isola (flood-fill dal bordo), pesi continui dei biomi e barriera di riva.
    let ocean = flood_ocean(&field, SEA_LEVEL);
    let shore_mask = flood_ocean(&field, SHORE_LEVEL);
    let sand_w = sand_weights(&field, &ocean);
    let (paved, paths): (Vec<Road>, Vec<Road>) =
        vil.spec.roads.iter().cloned().partition(|r| !r.dirt);
    let road_w = road_weights(&field, &paved);
    let dirt_w = road_weights(&field, &paths);
    let rock_w = rock_weights(&field);
    let bed_w = bed_weights(&field, &water.1);
    if let (Some(a), Some(b)) = (water.0.stream.first(), water.0.stream.last()) {
        info!(
            "[TERRAIN] ruscello: {} punti, dalla sorgente ({:.1}, {:.1}) alla foce ({:.1}, {:.1}); \
             acqua alla foce {:.2} m, al mare dal punto {}",
            water.0.stream.len(),
            a.pos.x,
            a.pos.y,
            b.pos.x,
            b.pos.y,
            b.surface,
            water
                .0
                .stream
                .iter()
                .position(|p| p.surface <= SEA_LEVEL + 0.02)
                .map_or("-".to_string(), |i| i.to_string())
        );
    }
    // Estremi della mesh del terreno, per il riquadro del nastro del ruscello (`water_mesh`).
    let bounds = (
        Vec3::new(-size() / 2.0, h_min, -size() / 2.0),
        Vec3::new(size() / 2.0, h_max, size() / 2.0),
    );
    let sea_mesh = build_sea_mesh(&field, &ocean, &holes);

    // Mappa RGBA8 512×512 per lo splatting multi-bioma continuo su GPU (zero mesh overlay trasparenti!)
    // e mappa RGBA8 512×512 (quota 16-bit + maschera prato + fiori) per i 131.072 fili d'erba 3D istanziati.
    let (splat_map, grass_data_map) = build_gpu_splat_and_grass_maps(
        &field, &ocean, &water.1, &sand_w, &dirt_w, &rock_w, &bed_w, &road_w, &pads, &holes, h_min,
        h_max,
    );
    let (dirt_alb, dirt_nor, _) = crate::pbr::dirt_textures(&mut images);
    splat_res.enabled = true;
    splat_res.world_size = size();
    splat_res.splat_control_map = Some(images.add(splat_map));
    splat_res.grass_albedo = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/grass_diff.jpg".into(),
        true,
    ));
    splat_res.grass_normal = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/grass_nor.jpg".into(),
        false,
    ));
    splat_res.dirt_albedo = Some(dirt_alb);
    splat_res.dirt_normal = Some(dirt_nor);
    splat_res.sand_albedo = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/sand_diff.jpg".into(),
        true,
    ));
    splat_res.sand_normal = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/sand_nor.jpg".into(),
        false,
    ));
    splat_res.rock_albedo = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/cliff_diff.jpg".into(),
        true,
    ));
    splat_res.rock_normal = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/cliff_nor.jpg".into(),
        false,
    ));
    splat_res.cobble_albedo = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/cobble_diff.jpg".into(),
        true,
    ));
    splat_res.cobble_normal = Some(crate::pbr::load_tex(
        &asset_server,
        "textures/pbr/cobble_nor.jpg".into(),
        false,
    ));

    grass_res.world_size = size();
    grass_res.height_min = h_min;
    grass_res.height_range = (h_max - h_min).max(1.0);
    grass_res.terrain_data_map = Some(images.add(grass_data_map));
    // I moli (piazzamenti `molo`) interrompono la barriera di riva: ci si cammina sopra.
    let piers: Vec<(Vec2, f32)> = dbg
        .map(|d| {
            d.items
                .iter()
                .filter(|p| p.kind == "molo")
                .flat_map(|p| p.points.iter().enumerate().map(|(j, q)| (*q, p.yaw(j))))
                .collect()
        })
        .unwrap_or_default();
    // Sull'isola il mare è aperto fino al confine lontano (`seabed::limit_wall`): niente muro
    // davanti alle scogliere né dove il fondale scende (ADR 0067). Sul continente resta com'era.
    let isola = island.coast.is_none();
    let (shore_mask, fence) = if isola {
        (vec![false; field.h.len()], vec![false; field.h.len()])
    } else {
        (shore_mask, cliff_fence(&field, &island))
    };
    let barrier = build_barrier(&field, &shore_mask, &fence, &piers);
    // La linea di riva (onde, gabbiani, paletti del debug) resta alla battigia, non alla barriera.
    let shore = shore_points(&field, &flood_ocean(&field, WAVE_LINE));
    info!(
        "[TERRAIN] riva: {} punti; sabbia: {} vertici",
        shore.len(),
        sand_w.iter().filter(|w| **w > 0.02).count()
    );
    let surface = (0..field.h.len())
        .map(|i| {
            if road_w[i] > 0.4 || rock_w[i] > 0.5 {
                Surface::Stone
            } else if dirt_w[i] > 0.4 {
                Surface::Dirt
            } else if sand_w[i] > 0.5 {
                Surface::Sand
            } else {
                Surface::Grass
            }
        })
        .collect::<Vec<Surface>>();
    // Conche dell'entroterra sotto il livello del mare: terra, non mare (passi, beta v0.0.63 n. 26).
    let hollows = (0..field.h.len())
        .filter(|i| field.h[*i] < SEA_LEVEL && !ocean[*i])
        .count();
    info!("[TERRAIN] conche sotto il livello del mare (terra, non mare): {hollows} vertici");
    // Un punto ogni 2,5 m basta per sapere quanto è vicina l'acqua.
    let wet_points = (0..n)
        .step_by(5)
        .flat_map(|z| (0..n).step_by(5).map(move |x| (x, z)))
        .filter(|(x, z)| water.1[z * n + x])
        .map(|(x, z)| {
            Vec2::new(
                x as f32 * step() - size() / 2.0,
                z as f32 * step() - size() / 2.0,
            )
        })
        .collect();
    commands.insert_resource(TerrainField {
        holes,
        n,
        h: field.h.clone(),
        shore,
        wet: water.1,
        sea: ocean.clone(),
        surface,
        wet_points,
        lake: water.0.lake,
        spring: water.0.spring.map(|(center, radius, level)| {
            let ahead = water.0.stream.get(6).map_or(center, |p| p.pos);
            Spring {
                center,
                radius,
                level,
                flow: (ahead - center).normalize_or(Vec2::X),
            }
        }),
        region: crate::region::current(),
    });

    // Terreno e strati vivono solo sulla GPU: le quote si leggono da `TerrainField` (ADR 0056).
    let gpu = crate::pbr::gpu_only;
    let mesh_handle = meshes.add(gpu(mesh));
    assets.built_mesh = Some(mesh_handle.clone());

    for e in &extras {
        commands.entity(e).despawn();
    }
    // Mare 3D Gerstner con SSR, caustiche e frangenti costieri dinamici + ruscello.
    let mut wave_map = crate::water::wave_normals(256);
    wave_map.asset_usage = one_engine::asset::RenderAssetUsages::RENDER_WORLD;
    let waves = images.add(wave_map);
    commands.spawn((
        SceneNode,
        TerrainExtra,
        crate::water::SeaSurface,
        Mesh3d(meshes.add(gpu(sea_mesh))),
        MeshMaterial3d(fade_materials.add(FadeMaterial {
            base: StandardMaterial {
                base_color: Color::srgba(0.05, 0.22, 0.33, 0.86),
                reflectance: 0.6,
                alpha_mode: AlphaMode::Blend,
                depth_bias: 4.0,
                perceptual_roughness: 0.16,
                metallic: 0.0,
                normal_map_texture: Some(waves.clone()),
                cull_mode: None,
                double_sided: true,
                ..Default::default()
            },
            extension: DistanceFade::sea(),
        })),
        Transform::from_xyz(0.0, SEA_LEVEL, 0.0),
        one_engine::light::NotShadowCaster,
    ));
    commands.spawn((
        SceneNode,
        TerrainExtra,
        crate::water::StreamSurface,
        Mesh3d(meshes.add(gpu(crate::water::water_mesh(&water.0, bounds)))),
        MeshMaterial3d(stream_materials.add(StreamMaterial {
            base: StandardMaterial {
                base_color: Color::srgba(0.08, 0.26, 0.32, 0.84),
                reflectance: 0.25,
                alpha_mode: AlphaMode::Blend,
                depth_bias: 3.0,
                perceptual_roughness: 0.42,
                normal_map_texture: Some(waves),
                cull_mode: None,
                double_sided: true,
                ..Default::default()
            },
            extension: StreamFlow {
                params: STREAM_FLOW,
            },
        })),
        Transform::default(),
        one_engine::light::NotShadowCaster,
    ));
    // Ponti sul ruscello: tavolato arcuato da sponda a sponda.
    let planks = pbr.get(crate::pbr::Mat::Planks);
    let ground_at = |p: Vec2| field_height(&field, p);
    // Il palo è uguale per tutti i ponti: una sola mesh condivisa.
    let post = meshes.add(crate::pbr::with_tangents(Cuboid::new(0.09, 0.8, 0.09)));
    for (a, b) in &island.bridges {
        let (a3, b3) = (
            Vec3::new(a.x, ground_at(*a) + 0.1, a.y),
            Vec3::new(b.x, ground_at(*b) + 0.1, b.y),
        );
        let root = commands
            .spawn((
                SceneNode,
                TerrainExtra,
                RigidBody::Static,
                Transform::default(),
                Visibility::default(),
            ))
            .id();
        for (center, rotation, length) in crate::water::bridge_segments(a3, b3, 8) {
            let deck = meshes.add(crate::pbr::with_tangents(Cuboid::new(
                1.8,
                0.12,
                length + 0.05,
            )));
            let rail = meshes.add(crate::pbr::with_tangents(Cuboid::new(
                0.08,
                0.08,
                length + 0.05,
            )));
            commands.entity(root).with_children(|c| {
                c.spawn((
                    Ground,
                    Mesh3d(deck),
                    MeshMaterial3d(planks.clone()),
                    Collider::cuboid(1.8, 0.12, length + 0.05),
                    Transform::from_translation(center).with_rotation(rotation),
                ));
                for side in [-0.85f32, 0.85] {
                    let across = rotation * Vec3::X * side;
                    c.spawn((
                        Mesh3d(rail.clone()),
                        MeshMaterial3d(planks.clone()),
                        Transform::from_translation(center + across + Vec3::Y * 0.8)
                            .with_rotation(rotation),
                    ));
                    c.spawn((
                        Mesh3d(post.clone()),
                        MeshMaterial3d(planks.clone()),
                        Transform::from_translation(center + across + Vec3::Y * 0.4),
                    ));
                }
            });
        }
    }
    // Barriera invisibile lungo la riva: un heightfield con "muro" sul mare.
    commands.spawn((
        SceneNode,
        TerrainExtra,
        RigidBody::Static,
        barrier,
        DebugRender::none(),
        Transform::default(),
    ));
    if isola {
        // Il fondale oltre la griglia, fino al confine del mare, e il muro del confine.
        commands.spawn((
            SceneNode,
            TerrainExtra,
            Ground,
            RigidBody::Static,
            crate::seabed::ring_collider(),
            DebugRender::none(),
            Mesh3d(meshes.add(gpu(crate::seabed::ring_mesh()))),
            MeshMaterial3d(materials.add(StandardMaterial {
                base_color: Color::srgb(0.72, 0.68, 0.58),
                ..crate::pbr::material(
                    &asset_server,
                    "sand",
                    crate::seabed::ring_uv_repeat(SAND_TILE_M),
                )
            })),
            Transform::default(),
            one_engine::light::NotShadowCaster,
        ));
        commands.spawn((
            SceneNode,
            TerrainExtra,
            RigidBody::Static,
            crate::seabed::limit_wall(),
            DebugRender::none(),
            Transform::default(),
        ));
    }
    commands
        .entity(entity)
        .insert((Mesh3d(mesh_handle), collider));
}

/// Debug F3: griglia sparsa di collisione attorno al giocatore e recinto della riva
/// (al posto del wireframe completo del terreno, che costa 7 FPS).
pub fn terrain_debug_gizmos(
    mut gizmos: Gizmos,
    store: Res<GizmoConfigStore>,
    data: Option<Res<TerrainField>>,
    players: Query<&GlobalTransform, With<crate::player::Player>>,
) {
    let (cfg, _) = store.config::<one_engine::physics::prelude::PhysicsGizmos>();
    let (Some(data), true, Ok(p)) = (data, cfg.enabled, players.single()) else {
        return;
    };
    let pos = p.translation();
    let n = data.n;
    let at = |ix: usize, iz: usize| data.h[iz * n + ix];
    let world = |i: usize| -size() / 2.0 + i as f32 * step();
    let idx = |w: f32| (((w + size() / 2.0) / step()).round().max(0.0) as usize).min(n - 1);
    let (cx, cz) = (idx(pos.x), idx(pos.z));
    let r = (35.0 / step()) as usize;
    let skip = (2.0 / step()) as usize; // passo 2 m
    let color = Color::srgb(1.0, 0.6, 0.1);
    let (x0, x1) = (cx.saturating_sub(r) / skip * skip, (cx + r).min(n - 1));
    let (z0, z1) = (cz.saturating_sub(r) / skip * skip, (cz + r).min(n - 1));
    let mut z = z0;
    while z <= z1 {
        let mut x = x0;
        while x <= x1 {
            let a = Vec3::new(world(x), at(x, z), world(z));
            if x + skip < n {
                gizmos.line(
                    a,
                    Vec3::new(world(x + skip), at(x + skip, z), world(z)),
                    color,
                );
            }
            if z + skip < n {
                gizmos.line(
                    a,
                    Vec3::new(world(x), at(x, z + skip), world(z + skip)),
                    color,
                );
            }
            x += skip;
        }
        z += skip;
    }
    // Recinto della riva (barriera invisibile): paletti rossi.
    let red = Color::srgb(1.0, 0.1, 0.1);
    for s in data
        .shore
        .iter()
        .filter(|s| s.distance(Vec2::new(pos.x, pos.z)) < 60.0)
    {
        let y = at(idx(s.x), idx(s.y));
        gizmos.line(Vec3::new(s.x, y, s.y), Vec3::new(s.x, y + 3.0, s.y), red);
    }
}

/// Campo di altezze dell'isola: `n`×`n` vertici, indice `z * n + x`.
struct Field {
    n: usize,
    h: Vec<f32>,
}

impl Field {
    fn at(&self, x: usize, z: usize) -> f32 {
        self.h[z * self.n + x]
    }
}

fn hash2(ix: i32, iz: i32) -> f32 {
    let mut h = (ix as u32).wrapping_mul(374_761_393) ^ (iz as u32).wrapping_mul(668_265_263);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    ((h ^ (h >> 16)) & 0xFFFF) as f32 / 65_535.0
}

/// Value noise liscio 0..1.
pub(crate) fn noise2(x: f32, z: f32) -> f32 {
    let (ix, iz) = (x.floor() as i32, z.floor() as i32);
    let (fx, fz) = (x - ix as f32, z - iz as f32);
    let (u, v) = (fx * fx * (3.0 - 2.0 * fx), fz * fz * (3.0 - 2.0 * fz));
    let a = hash2(ix, iz) * (1.0 - u) + hash2(ix + 1, iz) * u;
    let b = hash2(ix, iz + 1) * (1.0 - u) + hash2(ix + 1, iz + 1) * u;
    a * (1.0 - v) + b * v
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Raggio dell'isola nella direzione dell'angolo `a` (m): costa frastagliata.
pub(crate) fn island_radius(a: f32) -> f32 {
    let (c, s) = (a.cos(), a.sin());
    // Rumore periodico: campionato su un cerchio, così si chiude senza cucitura.
    let n1 = noise2(c * 2.2 + 11.0, s * 2.2 + 7.0);
    let n2 = noise2(c * 5.5 + 3.0, s * 5.5 + 19.0);
    104.0 + 34.0 * n1 + 9.0 * n2
}

/// Vero se il punto (x, z) cade in mare (solo la parte procedurale: il quadrato
/// centrale della heightmap è sempre terra). Usato per non piazzare oggetti in acqua.
pub fn is_water(x: f32, z: f32) -> bool {
    if crate::region::current() != crate::region::Region::Isola {
        // Terraferma: mare a sud, lago e rio (dati della regione, letti una volta per regione).
        return continent_water(&crate::water::load_spec_cached(), Vec2::new(x, z));
    }
    if x.abs() <= HEIGHTMAP_SIZE / 2.0 && z.abs() <= HEIGHTMAP_SIZE / 2.0 {
        return false;
    }
    let m = (x * x + z * z).sqrt() / island_radius(z.atan2(x));
    m > 0.9
}

/// Quanto un punto è dentro il grande lago: 0 al centro, 1 sul bordo (frastagliato).
fn basin_m(island: &crate::water::IslandSpec, p: Vec2) -> Option<f32> {
    let (c, r) = island.basin?;
    let d = (p - c) / r;
    let edge = 1.0 + (noise2(p.x * 0.03 + 2.0, p.y * 0.03 + 8.0) - 0.5) * 0.28;
    Some(d.length() / edge)
}

/// Distanza (m) dall'asse del canale (il rio).
fn channel_dist(island: &crate::water::IslandSpec, p: Vec2) -> f32 {
    island
        .channel
        .windows(2)
        .map(|s| dist_to_segment(p, s[0], s[1]))
        .fold(f32::MAX, f32::min)
}

/// z della riva sud della terraferma all'ascissa `x` (costa ondulata).
fn coast_z(coast: f32, x: f32) -> f32 {
    // Davanti all'approdo (x = 0) la riva è dritta, così molo e sentiero cadono giusti.
    coast + (noise2(x * 0.02 + 3.0, 1.5) - 0.5) * 22.0 * smooth(20.0, 90.0, x.abs())
}

/// Acqua della terraferma: mare a sud, lago (fuori dall'isolotto) e rio.
fn continent_water(island: &crate::water::IslandSpec, p: Vec2) -> bool {
    let Some(coast) = island.coast else {
        return false;
    };
    let on_islet = island.islet.is_some_and(|(c, r)| p.distance(c) < r);
    p.y > coast_z(coast, p.x) - 6.0
        || (basin_m(island, p).is_some_and(|m| m < 0.97) && !on_islet)
        || channel_dist(island, p) < island.channel_half + 1.5
}

/// Altezza (m) della terraferma in (x, z): piana ondulata, mare a sud, lago e rio a livello
/// del mare (li allaga lo stesso riempimento del mare), rilievi oltre il confine.
fn continent_height(x: f32, z: f32, island: &crate::water::IslandSpec, poly: &[Vec2]) -> f32 {
    let p = Vec2::new(x, z);
    let coast = island.coast.unwrap_or(f32::MAX);
    let mut land = 2.3
        + (noise2(x * 0.012 + 5.0, z * 0.012 + 9.0) - 0.5) * 2.6
        + (noise2(x * 0.05, z * 0.05 + 40.0) - 0.5) * 0.9;
    // Alture: mai dentro il paese né vicino alle mura.
    let hills = island.hill_height(p);
    let keep_out = if hills.abs() > 0.01 && poly.len() >= 3 {
        smooth(8.0, 22.0, signed_distance(poly, p).max(0.0))
    } else {
        1.0
    };
    land += hills * keep_out;
    // Il paese sta in piano, a una quota sola, con un raccordo dolce fuori dalle mura.
    if poly.len() >= 3 {
        let d = signed_distance(poly, p);
        land += (2.4 - land) * smooth(26.0, 6.0, d);
    }
    // Confine: oltre il limite percorribile il terreno sale in un crinale.
    if let Some((xb, zb)) = island.bounds {
        let out = (x.abs() - xb).max(-zb - z).max(0.0);
        land += smooth(0.0, 70.0, out) * 26.0;
    }
    // Lago: sponda dolce e fondo sotto il livello del mare.
    if let Some(m) = basin_m(island, p) {
        land += (-3.4 - land) * smooth(1.12, 0.82, m);
    }
    if let Some((c, r)) = island.islet {
        land += (1.9 - land) * smooth(1.0, 0.5, p.distance(c) / r);
    }
    // Rio: canale sotto il livello del mare, con le sponde raccordate.
    if island.channel.len() >= 2 {
        let d = channel_dist(island, p);
        let half = island.channel_half;
        land += (-2.6 - land) * smooth(half + 4.0, half, d);
    }
    // Mare a sud.
    let cz = coast_z(coast, x);
    land + (-3.6 - land) * smooth(cz - 12.0, cz + 8.0, z)
}

/// Altezza (m) del terreno in (x, z).
fn island_height(
    image: &Image,
    x: f32,
    z: f32,
    island: &crate::water::IslandSpec,
    poly: &[Vec2],
) -> f32 {
    // Parte interna: heightmap campionata (bilinear), con coordinate bloccate al riquadro.
    let half = HEIGHTMAP_SIZE / 2.0;
    let (w, h) = (image.width() as f32, image.height() as f32);
    let u = ((x.clamp(-half, half) + half) / HEIGHTMAP_SIZE * (w - 1.0)).clamp(0.0, w - 1.0);
    let v = ((z.clamp(-half, half) + half) / HEIGHTMAP_SIZE * (h - 1.0)).clamp(0.0, h - 1.0);
    let (x0, z0) = (u.floor() as u32, v.floor() as u32);
    let (x1, z1) = ((x0 + 1).min(w as u32 - 1), (z0 + 1).min(h as u32 - 1));
    let (fu, fv) = (u - x0 as f32, v - z0 as f32);
    let top = sample_height(image, x0, z0) * (1.0 - fu) + sample_height(image, x1, z0) * fu;
    let bot = sample_height(image, x0, z1) * (1.0 - fu) + sample_height(image, x1, z1) * fu;
    let inner = (top * (1.0 - fv) + bot * fv) * HEIGHT_SCALE;

    // Parte esterna: colline dolci.
    let hills = (noise2(x * 0.035 + 50.0, z * 0.035 + 20.0) - 0.5) * 3.0
        + (noise2(x * 0.09, z * 0.09 + 100.0) - 0.5) * 1.0
        + 0.8;
    // Raccordo dentro/fuori sul bordo del riquadro (distanza di Chebyshev).
    let d = x.abs().max(z.abs());
    let land = inner + (hills - inner) * smooth(half, half + 25.0, d);

    // Alture: mai dentro il paese né vicino alle mura.
    let p = Vec2::new(x, z);
    let hills = island.hill_height(p);
    let keep_out = if hills.abs() > 0.01 && poly.len() >= 3 {
        smooth(8.0, 22.0, signed_distance(poly, p).max(0.0))
    } else {
        1.0
    };
    let land = land + hills * keep_out;

    // Costa: la terra scende nel mare verso il bordo irregolare dell'isola; a tratti è una scogliera.
    let angle = z.atan2(x);
    let m = (x * x + z * z).sqrt() / island_radius(angle);
    let (cliff, height) = island.cliff_at(angle);
    let land = land + height * cliff * smooth(0.66, 0.84, m);
    let start = 0.72 + (0.94 - 0.72) * cliff;
    let end = 1.0 + (0.995 - 1.0) * cliff;
    // Il mare: il fondale scende man mano che ci si allontana dalla costa (ADR 0067).
    land + (crate::seabed::island_seabed(x, z) - land) * smooth(start, end, m)
}

fn build_field(
    image: &Image,
    village: &VillageInfo,
    pads: &[BuildingPad],
    island: &crate::water::IslandSpec,
) -> (Field, (crate::water::WaterPlan, Vec<bool>)) {
    let n = (size() / step()) as usize + 1;
    // Ogni vertice dipende solo dalla sua posizione: si calcolano su tutti i core (ADR 0056).
    // Misura e passo si leggono qui, sul thread che costruisce la regione.
    let (origin, st) = (-size() / 2.0, step());
    let mut h = crate::par::collect(n * n, |i| {
        let (ix, iz) = (i % n, i / n);
        let x = origin + ix as f32 * st;
        let z = origin + iz as f32 * st;
        if island.coast.is_some() {
            continent_height(x, z, island, &village.poly)
        } else {
            island_height(image, x, z, island, &village.poly)
        }
    });
    flatten_village(&mut h, n, &village.poly);
    // Il ruscello scende sul terreno già definitivo e scava solo fuori dal paese.
    let field = Field { n, h };
    let plan = crate::water::plan_water(island, |p| field_height(&field, p));
    let Field { n, mut h } = field;
    let wet = crate::water::carve(&plan, &mut h, n, step());
    flatten_pads(&mut h, n, pads);
    (Field { n, h }, (plan, wet))
}

/// Quota del campo in (x, z), per il vertice più vicino.
fn field_height(field: &Field, p: Vec2) -> f32 {
    let i = |w: f32| {
        (((w + size() / 2.0) / step()).round() as isize).clamp(0, field.n as isize - 1) as usize
    };
    field.at(i(p.x), i(p.y))
}

/// Peso del letto di sassi: pieno dove scorre l'acqua, sfumato su una cella attorno (la riva
/// bagnata).
fn bed_weights(field: &Field, wet: &[bool]) -> Vec<f32> {
    let n = field.n;
    (0..n * n)
        .map(|i| {
            if wet.get(i).copied().unwrap_or(false) {
                return 1.0;
            }
            let (x, z) = ((i % n) as isize, (i / n) as isize);
            let near = [(-1, 0), (1, 0), (0, -1), (0, 1)].iter().any(|(dx, dz)| {
                let (a, b) = (x + dx, z + dz);
                a >= 0
                    && b >= 0
                    && (a as usize) < n
                    && (b as usize) < n
                    && wet
                        .get(b as usize * n + a as usize)
                        .copied()
                        .unwrap_or(false)
            });
            if near { 0.55 } else { 0.0 }
        })
        .collect()
}

/// Peso della roccia: dove il terreno è ripido.
fn rock_weights(field: &Field) -> Vec<f32> {
    let n = field.n;
    let st = step();
    crate::par::collect(n * n, |i| {
        let (x, z) = (i % n, i / n);
        let dx = field.at((x + 1).min(n - 1), z) - field.at(x.saturating_sub(1), z);
        let dz = field.at(x, (z + 1).min(n - 1)) - field.at(x, z.saturating_sub(1));
        let slope = (dx * dx + dz * dz).sqrt() / (2.0 * st);
        smooth(0.55, 0.95, slope)
    })
}

/// Oltre il ciglio delle scogliere non si passa: nessuno resta incastrato ai piedi della parete.
fn cliff_fence(field: &Field, island: &crate::water::IslandSpec) -> Vec<bool> {
    let n = field.n;
    let (origin, st) = (-size() / 2.0, step());
    crate::par::collect(n * n, |i| {
        let x = origin + (i % n) as f32 * st;
        let z = origin + (i / n) as f32 * st;
        // Terraferma: il recinto è il confine percorribile (a ovest, a est e a nord).
        if island.coast.is_some() {
            return island
                .bounds
                .is_some_and(|(xb, zb)| x.abs() > xb + 6.0 || z < -zb - 6.0);
        }
        let angle = z.atan2(x);
        let m = (x * x + z * z).sqrt() / island_radius(angle);
        island.cliff_at(angle).0 > 0.5 && m > 0.925
    })
}

/// Schiuma: una striscia sul mare lungo la riva, alta sul livello dell'acqua.
/// Distanza in celle di mare dalla terraferma più vicina (`0` a terra, fino a `max_cells`).
fn ocean_shore_cells(n: usize, ocean: &[bool], max_cells: u16) -> Vec<u16> {
    let mut dist = vec![u16::MAX; n * n];
    let mut queue = std::collections::VecDeque::new();
    for (i, is_sea) in ocean.iter().enumerate() {
        if !*is_sea {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let d = dist[i];
        if d >= max_cells {
            continue;
        }
        let (x, z) = (i % n, i / n);
        let mut visit = |j: usize| {
            if dist[j] == u16::MAX {
                dist[j] = d + 1;
                queue.push_back(j);
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < n {
            visit(i + 1);
        }
        if z > 0 {
            visit(i - n);
        }
        if z + 1 < n {
            visit(i + n);
        }
    }
    dist
}

/// Distanza in celle verso terra partendo ESCLUSIVAMENTE dal vero mare (`ocean[i] == true`) e
/// risalendo soltanto il pendio emerso della battigia (`h >= SEA_LEVEL - 0.04`), senza mai
/// scendere in conche, fossati o depressioni interne dell'isola (`!ocean && h < SEA_LEVEL`).
fn ocean_inland_swash_cells(field: &Field, ocean: &[bool], max_cells: u16) -> Vec<u16> {
    let n = field.n;
    let mut dist = vec![u16::MAX; n * n];
    let mut queue = std::collections::VecDeque::new();
    for (i, &is_sea) in ocean.iter().enumerate() {
        if is_sea {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let d = dist[i];
        if d >= max_cells {
            continue;
        }
        let h_prev = field.h[i].max(SEA_LEVEL);
        let (x, z) = (i % n, i / n);
        let mut visit = |j: usize| {
            if dist[j] == u16::MAX && !ocean[j] {
                let h_next = field.h[j];
                if h_next >= SEA_LEVEL - 0.04 && h_next >= h_prev - 0.12 {
                    dist[j] = d + 1;
                    queue.push_back(j);
                }
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < n {
            visit(i + 1);
        }
        if z > 0 {
            visit(i - n);
        }
        if z + 1 < n {
            visit(i + n);
        }
    }
    dist
}

/// Genera in parallelo le due mappe 512×512 RGBA8 per la GPU:
/// 1. `splat_control_map`: `R`=sabbia, `G`=sentiero/terra, `B`=roccia/letto ruscello, `A`=selciato paese;
/// 2. `terrain_data_map`: `R,G`=quota 16-bit normalizzata, `B`=densità erba 3D, `A`=fiori spontanei.
#[allow(clippy::too_many_arguments)]
fn build_gpu_splat_and_grass_maps(
    field: &Field,
    ocean: &[bool],
    wet: &[bool],
    sand_w: &[f32],
    dirt_w: &[f32],
    rock_w: &[f32],
    bed_w: &[f32],
    road_w: &[f32],
    pads: &[BuildingPad],
    holes: &[TerrainHole],
    h_min: f32,
    h_max: f32,
) -> (Image, Image) {
    use one_engine::image::{
        Extent3d, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
        TextureDimension, TextureFormat,
    };
    let map_n = 512usize;
    let world_sz = size();
    let half = world_sz * 0.5;
    let st = step();
    let grid_max = (field.n - 1) as f32;
    let h_span = (h_max - h_min).max(1.0);
    let pad_rots: Vec<(f32, f32)> = pads.iter().map(|p| p.yaw.sin_cos()).collect();

    let rows = crate::par::map(map_n, |py| {
        let vz = (py as f32 + 0.5) / map_n as f32;
        let wz = -half + vz * world_sz;
        let fz = ((wz + half) / st).clamp(0.0, grid_max);
        let z0 = fz.floor() as usize;
        let z1 = (z0 + 1).min(field.n - 1);
        let tz = fz - z0 as f32;

        let mut splat_row = Vec::with_capacity(map_n * 4);
        let mut grass_row = Vec::with_capacity(map_n * 4);

        for px in 0..map_n {
            let vx = (px as f32 + 0.5) / map_n as f32;
            let wx = -half + vx * world_sz;
            let fx = ((wx + half) / st).clamp(0.0, grid_max);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(field.n - 1);
            let tx = fx - x0 as f32;

            let i00 = z0 * field.n + x0;
            let i10 = z0 * field.n + x1;
            let i01 = z1 * field.n + x0;
            let i11 = z1 * field.n + x1;

            let bilerp = |arr: &[f32]| -> f32 {
                let top = arr[i00] * (1.0 - tx) + arr[i10] * tx;
                let bot = arr[i01] * (1.0 - tx) + arr[i11] * tx;
                top * (1.0 - tz) + bot * tz
            };

            let h = bilerp(&field.h);
            let s_sand = bilerp(sand_w).clamp(0.0, 1.0);
            let s_dirt = bilerp(dirt_w).clamp(0.0, 1.0);
            let s_rock = (bilerp(rock_w) * 0.85 + bilerp(bed_w)).clamp(0.0, 1.0);
            let s_cob = bilerp(road_w).clamp(0.0, 1.0);

            splat_row.extend_from_slice(&[
                (s_sand * 255.0).round() as u8,
                (s_dirt * 255.0).round() as u8,
                (s_rock * 255.0).round() as u8,
                (s_cob * 255.0).round() as u8,
            ]);

            let h_u16 = (((h - h_min) / h_span).clamp(0.0, 1.0) * 65535.0).round() as u16;
            let is_wet = ocean[i00] || ocean[i11] || wet[i00] || wet[i11];
            let p2 = Vec2::new(wx, wz);
            let in_hole = holes.iter().any(|hole| hole.contains(p2));
            let in_pad = pads.iter().zip(&pad_rots).any(|(pad, &(sin, cos))| {
                let d = p2 - pad.center;
                let l = Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos);
                l.x.abs() <= pad.half.x + 0.55 && l.y.abs() <= pad.half.y + 0.55
            });

            // Pendenza locale approssimata per escludere le scogliere verticali dal tappeto d'erba.
            let dhx = (field.h[i10] - field.h[i00]) / st.max(0.25);
            let dhz = (field.h[i01] - field.h[i00]) / st.max(0.25);
            let slope_steep = smooth(0.65, 1.15, (dhx * dhx + dhz * dhz).sqrt());

            let non_grass = s_sand
                .max(s_cob * 1.15)
                .max(s_dirt * 0.95)
                .max(s_rock)
                .max(slope_steep);
            let coastal_beach = s_sand > 0.32 && h < SEA_LEVEL + 0.38;
            let meadow = if is_wet || in_hole || in_pad || coastal_beach {
                0.0
            } else {
                let patch = 0.78 + 0.22 * noise2(wx * 0.055 + 11.0, wz * 0.055 + 23.0);
                ((1.0 - non_grass * 1.12).clamp(0.0, 1.0) * patch).clamp(0.0, 1.0)
            };
            let flower_patch =
                smooth(0.50, 0.74, noise2(wx * 0.075 + 41.0, wz * 0.075 + 17.0)) * meadow;

            grass_row.extend_from_slice(&[
                (h_u16 >> 8) as u8,
                (h_u16 & 0xFF) as u8,
                (meadow * 255.0).round() as u8,
                (flower_patch.clamp(0.0, 1.0) * 255.0).round() as u8,
            ]);
        }
        (splat_row, grass_row)
    });

    let mut splat_bytes = Vec::with_capacity(map_n * map_n * 4);
    let mut grass_bytes = Vec::with_capacity(map_n * map_n * 4);
    for (sr, gr) in rows {
        splat_bytes.extend_from_slice(&sr);
        grass_bytes.extend_from_slice(&gr);
    }

    let make_tex = |bytes: Vec<u8>| {
        let mut img = Image::new(
            Extent3d {
                width: map_n as u32,
                height: map_n as u32,
                depth_or_array_layers: 1,
            },
            TextureDimension::D2,
            bytes,
            TextureFormat::Rgba8Unorm,
            one_engine::asset::RenderAssetUsages::RENDER_WORLD,
        );
        img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
            address_mode_u: ImageAddressMode::ClampToEdge,
            address_mode_v: ImageAddressMode::ClampToEdge,
            mag_filter: ImageFilterMode::Linear,
            min_filter: ImageFilterMode::Linear,
            mipmap_filter: ImageFilterMode::Nearest,
            ..Default::default()
        });
        img
    };

    (make_tex(splat_bytes), make_tex(grass_bytes))
}

/// Impronta di un edificio visitabile: il terreno sotto va spianato (il pavimento è 42 cm sopra la base).
struct BuildingPad {
    center: Vec2,
    half: Vec2,
    yaw: f32,
}

/// Porta il terreno alla quota media dell'impronta, con un raccordo morbido attorno, così che i
/// pavimenti non siano attraversati dal terreno e la porta sia sempre a un gradino da terra.
fn flatten_pads(h: &mut [f32], n: usize, pads: &[BuildingPad]) {
    /// Bordo pieno attorno all'impronta e larghezza del raccordo (m).
    const RIM: f32 = 1.3;
    const BLEND: f32 = 3.5;
    let world = |ix: usize| -size() / 2.0 + ix as f32 * step();
    let index = |w: f32| ((w + size() / 2.0) / step()).round() as isize;
    let clamp = |i: isize| i.clamp(0, n as isize - 1) as usize;
    let rotations: Vec<(f32, f32)> = pads.iter().map(|p| p.yaw.sin_cos()).collect();
    // Quota di ogni spiazzo, dal terreno prima di ogni modifica.
    let targets: Vec<f32> = pads
        .iter()
        .zip(&rotations)
        .map(|(pad, &(sin, cos))| {
            let corners = [
                Vec2::ZERO,
                Vec2::new(pad.half.x, pad.half.y),
                Vec2::new(-pad.half.x, pad.half.y),
                Vec2::new(pad.half.x, -pad.half.y),
                Vec2::new(-pad.half.x, -pad.half.y),
            ];
            corners
                .iter()
                .map(|l| {
                    let p = pad.center + Vec2::new(l.x * cos + l.y * sin, -l.x * sin + l.y * cos);
                    h[clamp(index(p.y)) * n + clamp(index(p.x))]
                })
                .sum::<f32>()
                / corners.len() as f32
        })
        .collect();
    // Peso di ogni spiazzo su ogni vertice; dove due si sovrappongono prevale il più vicino.
    let mut sum = vec![(0.0f32, 0.0f32, 0.0f32); h.len()];
    for ((pad, &(sin, cos)), &target) in pads.iter().zip(&rotations).zip(&targets) {
        let reach = pad.half.length() + RIM + BLEND + 1.0;
        for iz in clamp(index(pad.center.y - reach))..=clamp(index(pad.center.y + reach)) {
            for ix in clamp(index(pad.center.x - reach))..=clamp(index(pad.center.x + reach)) {
                let d = Vec2::new(world(ix), world(iz)) - pad.center;
                let l = Vec2::new(d.x * cos - d.y * sin, d.x * sin + d.y * cos);
                let out = (l.abs() - pad.half).max(Vec2::ZERO).length();
                let f = 1.0 - smooth(RIM, RIM + BLEND, out);
                if f > 0.0 {
                    let w = f.powi(4);
                    let cell = &mut sum[iz * n + ix];
                    cell.0 += w;
                    cell.1 += w * target;
                    cell.2 = cell.2.max(f);
                }
            }
        }
    }
    for (value, (weight, weighted, strength)) in h.iter_mut().zip(sum) {
        if weight > 0.0 {
            *value += (weighted / weight - *value) * strength;
        }
    }
}

/// Spiana dolcemente il terreno dentro le mura e per 6 m oltre (media mobile delle quote):
/// strade e case stanno su pendenze gentili.
fn flatten_village(h: &mut [f32], n: usize, poly: &[Vec2]) {
    if poly.len() < 3 {
        return;
    }
    let (mut lo, mut hi) = (Vec2::splat(f32::MAX), Vec2::splat(f32::MIN));
    for p in poly {
        lo = lo.min(*p);
        hi = hi.max(*p);
    }
    let margin = 8.0;
    let idx =
        |w: f32| (((w + size() / 2.0) / step()).round() as isize).clamp(0, n as isize - 1) as usize;
    let (x0, x1, z0, z1) = (
        idx(lo.x - margin),
        idx(hi.x + margin),
        idx(lo.y - margin),
        idx(hi.y + margin),
    );
    let r = 8isize; // 4 m
    let mut a: Vec<f32> = h.to_vec();
    for _ in 0..2 {
        let src = a.clone();
        for z in z0..=z1 {
            for x in x0..=x1 {
                let mut sum = 0.0;
                for k in -r..=r {
                    let xx = (x as isize + k).clamp(0, n as isize - 1) as usize;
                    sum += src[z * n + xx];
                }
                a[z * n + x] = sum / (2 * r + 1) as f32;
            }
        }
        let src = a.clone();
        for z in z0..=z1 {
            for x in x0..=x1 {
                let mut sum = 0.0;
                for k in -r..=r {
                    let zz = (z as isize + k).clamp(0, n as isize - 1) as usize;
                    sum += src[zz * n + x];
                }
                a[z * n + x] = sum / (2 * r + 1) as f32;
            }
        }
    }
    for z in z0..=z1 {
        for x in x0..=x1 {
            let p = Vec2::new(
                -size() / 2.0 + x as f32 * step(),
                -size() / 2.0 + z as f32 * step(),
            );
            let d = signed_distance(poly, p);
            let f = 1.0 - smooth(0.0, 6.0, d.max(0.0));
            let i = z * n + x;
            h[i] += (a[i] - h[i]) * 0.9 * f;
        }
    }
}

/// Peso (0..1) del selciato in ogni vertice: 1 sulla strada, bordo irregolare.
fn road_weights(field: &Field, roads: &[Road]) -> Vec<f32> {
    let n = field.n;
    let mut w = vec![0.0f32; n * n];
    let idx =
        |v: f32| (((v + size() / 2.0) / step()).round() as isize).clamp(0, n as isize - 1) as usize;
    for road in roads {
        let half = road.width / 2.0;
        for seg in road.pts.windows(2) {
            let (a, b) = (seg[0], seg[1]);
            let pad = half + 1.0;
            let (x0, x1) = (idx(a.x.min(b.x) - pad), idx(a.x.max(b.x) + pad));
            let (z0, z1) = (idx(a.y.min(b.y) - pad), idx(a.y.max(b.y) + pad));
            for z in z0..=z1 {
                for x in x0..=x1 {
                    let p = Vec2::new(
                        -size() / 2.0 + x as f32 * step(),
                        -size() / 2.0 + z as f32 * step(),
                    );
                    let d = dist_to_segment(p, a, b);
                    let nz = (noise2(p.x * 0.7 + 3.0, p.y * 0.7) - 0.5) * 0.5;
                    let v = 1.0 - smooth(half - 0.4 + nz, half + 0.2 + nz, d);
                    let i = z * n + x;
                    if v > w[i] {
                        w[i] = v;
                    }
                }
            }
        }
    }
    w
}

/// Costruisce il mesh del terreno dal campo di altezze.
///
/// Il mesh parte da un piano suddiviso con `PlaneMeshBuilder` (un vertice per
/// cella del campo) e poi solleva i vertici.
fn build_terrain_mesh(field: &Field) -> Mesh {
    let n = field.n;
    let mut mesh = Plane3d {
        half_size: Vec2::splat(size() / 2.0),
        ..Default::default()
    }
    .mesh()
    .subdivisions_x(n as u32 - 2)
    .subdivisions_z(n as u32 - 2)
    .build();

    if let Some(VertexAttributeValues::Float32x3(positions)) =
        mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
    {
        // PlaneMeshBuilder genera vertici con loop esterno su Z e interno su X:
        // index = z * n + x.
        for (index, position) in positions.iter_mut().enumerate() {
            position[1] = field.h[index];
        }
    }
    mesh.compute_normals();
    add_ground_detail(&mut mesh, field);
    mesh
}

/// Tangenti analitiche (per le normal map) e leggere variazioni di colore su larga scala, che
/// nascondono la ripetizione della texture.
fn add_ground_detail(mesh: &mut Mesh, field: &Field) {
    let n = field.n;
    let st = step();
    let tangents: Vec<[f32; 4]> = crate::par::collect(n * n, |i| {
        let x = i % n;
        let z = i / n;
        let left = field.h[z * n + x.saturating_sub(1)];
        let right = field.h[z * n + (x + 1).min(n - 1)];
        let t = Vec3::new(2.0 * st, right - left, 0.0).normalize();
        [t.x, t.y, t.z, TANGENT_W]
    });
    mesh.insert_attribute(Mesh::ATTRIBUTE_TANGENT, tangents);
    let colors: Vec<[f32; 4]> = crate::par::collect(n * n, |i| {
        let gx = i % n;
        let gz = i / n;
        let (x, z) = (gx as f32 * st, gz as f32 * st);
        let low = (x * 0.041).sin() * (z * 0.033).cos() + (x * 0.013 + z * 0.021).sin();
        let high = (x * 0.31 + 1.3).sin() * (z * 0.27).cos();
        // Occlusione ambientale di concavità: fossi, sponde del ruscello e piedi delle scogliere
        // ricevono un'ombra morbida naturale (su un piano piatto vale esattamente 1.0).
        let h0 = field.h[i];
        let sample = |dx: isize, dz: isize| {
            let sx = (gx as isize + dx).clamp(0, n as isize - 1) as usize;
            let sz = (gz as isize + dz).clamp(0, n as isize - 1) as usize;
            field.h[sz * n + sx]
        };
        let avg_near = (sample(-2, 0) + sample(2, 0) + sample(0, -2) + sample(0, 2)) * 0.25 - h0;
        let avg_wide = (sample(-5, 0) + sample(5, 0) + sample(0, -5) + sample(0, 5)) * 0.25 - h0;
        let concavity = (avg_near * 0.65 + avg_wide * 0.35).max(0.0);
        let ao = (1.0 - concavity * 0.34).clamp(0.70, 1.0);
        let k = (1.0 + low * 0.12 + high * 0.04) * ao;
        [k * 0.97, k * (1.04 + 0.05 * high), k * 0.92, 1.0]
    });
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
}

/// Toglie dalla mesh i triangoli che toccano un buco.
fn cut_holes(mesh: &mut Mesh, holes: &[TerrainHole]) {
    if holes.is_empty() {
        return;
    }
    let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
    else {
        return;
    };
    let inside: Vec<bool> = pos
        .iter()
        .map(|p| holes.iter().any(|h| h.contains(Vec2::new(p[0], p[2]))))
        .collect();
    if let Some(Indices::U32(idx)) = mesh.indices() {
        let keep: Vec<u32> = idx
            .as_chunks::<3>()
            .0
            .iter()
            .filter(|t| !t.iter().any(|v| inside[*v as usize]))
            .flatten()
            .copied()
            .collect();
        mesh.insert_indices(Indices::U32(keep));
    }
}

/// Collider heightfield Avian dalla stessa griglia: heights[x][z] (riga = X, colonna = Z).
fn build_terrain_collider(field: &Field) -> Collider {
    let n = field.n;
    let heights: Vec<Vec<f32>> = (0..n)
        .map(|x| (0..n).map(|z| field.at(x, z)).collect())
        .collect();
    Collider::heightfield(heights, Vec3::new(size(), 1.0, size()))
}

/// Celle collegate al mare: flood-fill 4-connesso dal bordo sulle quote sotto `thr`.
fn flood_ocean(field: &Field, thr: f32) -> Vec<bool> {
    let n = field.n;
    let mut mask = vec![false; n * n];
    let mut stack: Vec<usize> = Vec::new();
    for i in 0..n {
        for idx in [i, (n - 1) * n + i, i * n, i * n + n - 1] {
            if field.h[idx] < thr && !mask[idx] {
                mask[idx] = true;
                stack.push(idx);
            }
        }
    }
    while let Some(i) = stack.pop() {
        let (x, z) = (i % n, i / n);
        let mut push = |j: usize| {
            if field.h[j] < thr && !mask[j] {
                mask[j] = true;
                stack.push(j);
            }
        };
        if x > 0 {
            push(i - 1);
        }
        if x + 1 < n {
            push(i + 1);
        }
        if z > 0 {
            push(i - n);
        }
        if z + 1 < n {
            push(i + n);
        }
    }
    mask
}

/// Peso (0..1) della sabbia in ogni vertice: 1 vicino al mare, sfuma nel prato.
fn sand_weights(field: &Field, ocean: &[bool]) -> Vec<f32> {
    let n = field.n;
    let max_d = 56u16; // celle (28 m)
    let mut dist = vec![u16::MAX; n * n];
    let mut queue = std::collections::VecDeque::new();
    for (i, o) in ocean.iter().enumerate() {
        if *o {
            dist[i] = 0;
            queue.push_back(i);
        }
    }
    while let Some(i) = queue.pop_front() {
        let d = dist[i];
        if d >= max_d {
            continue;
        }
        let (x, z) = (i % n, i / n);
        let mut visit = |j: usize| {
            if dist[j] == u16::MAX {
                dist[j] = d + 1;
                queue.push_back(j);
            }
        };
        if x > 0 {
            visit(i - 1);
        }
        if x + 1 < n {
            visit(i + 1);
        }
        if z > 0 {
            visit(i - n);
        }
        if z + 1 < n {
            visit(i + n);
        }
    }
    let (origin, st) = (-size() / 2.0, step());
    crate::par::collect(n * n, |i| {
        if dist[i] == u16::MAX {
            return 0.0;
        }
        let (x, z) = (origin + (i % n) as f32 * st, origin + (i / n) as f32 * st);
        // Bordo irregolare: la distanza è modulata da rumore.
        let d = dist[i] as f32 * st + (noise2(x * 0.09 + 5.0, z * 0.09 + 9.0) - 0.5) * 7.0;
        let by_dist = 1.0 - smooth(9.0, 23.0, d);
        let by_height = 1.0 - smooth(SEA_LEVEL + 3.0, SEA_LEVEL + 5.5, field.h[i]);
        by_dist * by_height
    })
}

/// Mesh della sabbia (mantenuto per i test geometrici di compattazione dei triangoli).
#[cfg(test)]
fn build_sand_mesh(terrain: &Mesh, weights: &[f32]) -> Mesh {
    // Strato vuoto o senza indici: come prima, la griglia intera senza triangoli.
    let whole = |keep: Vec<u32>| {
        let mut mesh = terrain.clone();
        let colors: Vec<[f32; 4]> = weights.iter().map(|w| [1.0, 1.0, 1.0, *w]).collect();
        mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        if terrain.indices().is_some() {
            mesh.insert_indices(Indices::U32(keep));
        }
        mesh
    };
    let Some(Indices::U32(idx)) = terrain.indices() else {
        return whole(Vec::new());
    };
    // Vertici tenuti, nell'ordine in cui i triangoli li incontrano.
    let mut remap = vec![u32::MAX; weights.len()];
    let mut used: Vec<u32> = Vec::new();
    let mut keep: Vec<u32> = Vec::new();
    for t in idx.as_chunks::<3>().0 {
        if t.iter().any(|v| weights[*v as usize] > 0.02) {
            for &v in t {
                let slot = &mut remap[v as usize];
                if *slot == u32::MAX {
                    *slot = used.len() as u32;
                    used.push(v);
                }
                keep.push(*slot);
            }
        }
    }
    if keep.is_empty() {
        return whole(keep);
    }
    // Bevy ordina le superfici trasparenti dal centro del riquadro della mesh, calcolato su tutti
    // i vertici: i vertici estremi della griglia restano (senza triangoli), così il riquadro e
    // l'ordine di disegno fra mare, schiuma e strati sono quelli di prima.
    if let Some(VertexAttributeValues::Float32x3(p)) = terrain.attribute(Mesh::ATTRIBUTE_POSITION) {
        for axis in 0..3 {
            let by_axis =
                |a: &(usize, &[f32; 3]), b: &(usize, &[f32; 3])| a.1[axis].total_cmp(&b.1[axis]);
            for (i, _) in [
                p.iter().enumerate().min_by(by_axis),
                p.iter().enumerate().max_by(by_axis),
            ]
            .into_iter()
            .flatten()
            {
                used.push(i as u32);
            }
        }
    }
    let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, terrain.asset_usage);
    for attr in [
        Mesh::ATTRIBUTE_POSITION,
        Mesh::ATTRIBUTE_NORMAL,
        Mesh::ATTRIBUTE_UV_0,
        Mesh::ATTRIBUTE_TANGENT,
    ] {
        let gather = |src: &VertexAttributeValues| -> Option<VertexAttributeValues> {
            Some(match src {
                VertexAttributeValues::Float32x2(v) => {
                    VertexAttributeValues::Float32x2(used.iter().map(|&i| v[i as usize]).collect())
                }
                VertexAttributeValues::Float32x3(v) => {
                    VertexAttributeValues::Float32x3(used.iter().map(|&i| v[i as usize]).collect())
                }
                VertexAttributeValues::Float32x4(v) => {
                    VertexAttributeValues::Float32x4(used.iter().map(|&i| v[i as usize]).collect())
                }
                _ => return None,
            })
        };
        if let Some(values) = terrain.attribute(attr).and_then(gather) {
            mesh.insert_attribute(attr, values);
        }
    }
    let colors: Vec<[f32; 4]> = used
        .iter()
        .map(|&i| [1.0, 1.0, 1.0, weights[i as usize]])
        .collect();
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
    mesh.insert_indices(Indices::U32(keep));
    mesh
}

/// Mesh 3D del mare (`y = 0` locale): quadtree isotropo a vertici condivisi senza giunzioni a T
/// (`1 m` sulla costa con margine sommerso sotto la sabbia della battigia, `2 m` nella fascia
/// intermedia, `4 m` in mare aperto fino a `mid_ring` e anelli concentrici cuciti senza T-junction
/// fino all'orizzonte `±9600 m`), con attributi di shoaling e passo locale in `ATTRIBUTE_COLOR`.
fn build_sea_mesh(field: &Field, ocean: &[bool], holes: &[TerrainHole]) -> Mesh {
    use std::collections::HashMap;

    let n = field.n;
    let st = step();
    let half = size() / 2.0;
    // Multiplo esatto di 32 m (`mc_n` divisibile per 16 su ogni regione) così il perimetro esterno
    // a passo 4 m si cuce 16:1 senza giunzioni a T agli anelli concentrici dell'orizzonte!
    let mid_ring = (half / 32.0).ceil() * 32.0 + 256.0;
    let max_shore = (96.0 / st).ceil() as u16;
    let shore_cells = ocean_shore_cells(n, ocean, max_shore);
    let swash_cells = (4.5 / st).ceil() as u16;
    let inland_swash = ocean_inland_swash_cells(field, ocean, swash_cells);

    // Griglia macro isotropa da 4×4 m su `[-mid_ring, +mid_ring]²` (multiplo esatto di 4 m sia
    // sull'Isola `384 m` sia sul Continente `768 m`). Livelli: 255 = terra emersa interna,
    // 0 = 4 m, 1 = 2 m, 2 = 1 m.
    let macro_m = 4.0f32;
    let mc_n = ((2.0 * mid_ring) / macro_m).round() as usize;
    let mut levels = vec![255u8; mc_n * mc_n];

    for mz in 0..mc_n {
        let z0 = -mid_ring + mz as f32 * macro_m;
        let z1 = z0 + macro_m;
        for mx in 0..mc_n {
            let x0 = -mid_ring + mx as f32 * macro_m;
            let x1 = x0 + macro_m;
            let outside = x0 < -half || x1 > half || z0 < -half || z1 > half;
            if outside {
                // Fascia appena fuori dal bordo della heightmap: 2 m vicino alla griglia, 4 m oltre.
                let dist_out = (x0.abs().max(x1.abs()).max(z0.abs()).max(z1.abs()) - half).max(0.0);
                levels[mz * mc_n + mx] = if dist_out <= 24.0 { 1 } else { 0 };
                continue;
            }

            let gx0 = ((x0 + half) / st).floor().clamp(0.0, (n - 1) as f32) as usize;
            let gx1 = ((x1 + half) / st).ceil().clamp(0.0, (n - 1) as f32) as usize;
            let gz0 = ((z0 + half) / st).floor().clamp(0.0, (n - 1) as f32) as usize;
            let gz1 = ((z1 + half) / st).ceil().clamp(0.0, (n - 1) as f32) as usize;

            let mut active = false;
            let mut min_shore_m = 999.0f32;
            let mut min_depth_m = 999.0f32;
            for gz in gz0..=gz1 {
                for gx in gx0..=gx1 {
                    let idx_c = gz * n + gx;
                    let sc = shore_cells[idx_c];
                    let sw = inland_swash[idx_c];
                    let h_c = field.h[idx_c];
                    // Estende la mesh del mare solo sul vero mare (`ocean`) e per ~4.5 m sotto il
                    // pendio sabbioso crescente della battigia (`inland_swash`), così le creste di
                    // Gerstner risalgono la riva senza mai allagare conche o depressioni interne!
                    if ocean[idx_c]
                        || (sw <= swash_cells
                            && (SEA_LEVEL - 0.04..=SEA_LEVEL + 0.95).contains(&h_c))
                    {
                        active = true;
                    }
                    if sc != u16::MAX {
                        min_shore_m = min_shore_m.min(sc as f32 * st);
                    }
                    if ocean[idx_c] {
                        min_depth_m = min_depth_m.min((SEA_LEVEL - h_c).max(0.0));
                    }
                }
            }

            if active {
                levels[mz * mc_n + mx] = if min_shore_m < 36.0 || min_depth_m < 12.0 {
                    2
                } else if min_shore_m < 92.0 {
                    1
                } else {
                    0
                };
            }
        }
    }

    // Gradazione 2:1 tra celle adiacenti (`|lvl_a - lvl_b| <= 1`): un vicino di una cella da 1 m
    // diventa almeno da 2 m, permettendo la cucitura esatta dei punti medi senza giunzioni a T.
    for target in [2u8, 1u8] {
        let prev = levels.clone();
        for mz in 0..mc_n {
            for mx in 0..mc_n {
                let cur = prev[mz * mc_n + mx];
                if cur == 255 || cur >= target {
                    continue;
                }
                let has_finer =
                    [(-1i32, 0i32), (1, 0), (0, -1), (0, 1)]
                        .into_iter()
                        .any(|(dx, dy)| {
                            let nx = mx as i32 + dx;
                            let nz = mz as i32 + dy;
                            nx >= 0
                                && nz >= 0
                                && (nx as usize) < mc_n
                                && (nz as usize) < mc_n
                                && prev[nz as usize * mc_n + nx as usize] == target
                        });
                if has_finer {
                    levels[mz * mc_n + mx] = target - 1;
                }
            }
        }
    }

    let mut pos: Vec<[f32; 3]> = Vec::new();
    let mut cell_max_m: Vec<f32> = Vec::new();
    let mut idx: Vec<u32> = Vec::new();
    let mut v_map: HashMap<(i32, i32), u32> = HashMap::with_capacity(72_000);

    let mut get_v = |x: f32, z: f32, quad_m: f32| -> u32 {
        // Reticolo esatto a passo di 0.5 m (include centri dei quad da 1 m, 2 m e 4 m).
        let kx = (x * 2.0).round() as i32;
        let kz = (z * 2.0).round() as i32;
        if let Some(&vi) = v_map.get(&(kx, kz)) {
            let slot = &mut cell_max_m[vi as usize];
            if quad_m > *slot {
                *slot = quad_m;
            }
            vi
        } else {
            let vi = pos.len() as u32;
            pos.push([kx as f32 * 0.5, 0.0, kz as f32 * 0.5]);
            cell_max_m.push(quad_m);
            v_map.insert((kx, kz), vi);
            vi
        }
    };

    let neighbor_lvl = |mx: i32, mz: i32| -> u8 {
        if mx < 0 || mz < 0 || mx >= mc_n as i32 || mz >= mc_n as i32 {
            0
        } else {
            let l = levels[mz as usize * mc_n + mx as usize];
            if l == 255 { 0 } else { l }
        }
    };

    for mz in 0..mc_n {
        for mx in 0..mc_n {
            let lvl = levels[mz * mc_n + mx];
            if lvl == 255 {
                continue;
            }
            let sub = 1usize << lvl; // 1 (4m), 2 (2m), 4 (1m)
            let qm = macro_m / sub as f32;
            let bx0 = -mid_ring + mx as f32 * macro_m;
            let bz0 = -mid_ring + mz as f32 * macro_m;

            let split_w = lvl < 2 && neighbor_lvl(mx as i32 - 1, mz as i32) > lvl;
            let split_e = lvl < 2 && neighbor_lvl(mx as i32 + 1, mz as i32) > lvl;
            let split_s = lvl < 2 && neighbor_lvl(mx as i32, mz as i32 - 1) > lvl;
            let split_n = lvl < 2 && neighbor_lvl(mx as i32, mz as i32 + 1) > lvl;

            for sz in 0..sub {
                let z0 = bz0 + sz as f32 * qm;
                let z1 = z0 + qm;
                for sx in 0..sub {
                    let x0 = bx0 + sx as f32 * qm;
                    let x1 = x0 + qm;

                    // Nei quad costieri da 1×1 m (`lvl == 2`) escludiamo chirurgicamente qualunque
                    // sotto-cella che cada dentro un pozzo/grotta (`TerrainHole`) o che tocchi una
                    // depressione interna non collegata al mare (`!ocean && h < SEA_LEVEL - 0.04`).
                    if lvl == 2 && x0 >= -half && x1 <= half && z0 >= -half && z1 <= half {
                        let cx = (x0 + x1) * 0.5;
                        let cz = (z0 + z1) * 0.5;
                        let in_hole = [
                            Vec2::new(cx, cz),
                            Vec2::new(x0, z0),
                            Vec2::new(x1, z0),
                            Vec2::new(x1, z1),
                            Vec2::new(x0, z1),
                        ]
                        .into_iter()
                        .any(|pt| holes.iter().any(|h| h.contains(pt)));
                        if in_hole {
                            continue;
                        }
                        let sx0 = ((x0 + half) / st).floor().clamp(0.0, (n - 1) as f32) as usize;
                        let sx1 = ((x1 + half) / st).ceil().clamp(0.0, (n - 1) as f32) as usize;
                        let sz0 = ((z0 + half) / st).floor().clamp(0.0, (n - 1) as f32) as usize;
                        let sz1 = ((z1 + half) / st).ceil().clamp(0.0, (n - 1) as f32) as usize;
                        let mut sub_valid = false;
                        let mut sub_depression = false;
                        for gz in sz0..=sz1 {
                            for gx in sx0..=sx1 {
                                let ic = gz * n + gx;
                                let hc = field.h[ic];
                                if !ocean[ic] && hc < SEA_LEVEL - 0.04 {
                                    sub_depression = true;
                                }
                                if ocean[ic]
                                    || (inland_swash[ic] <= swash_cells
                                        && (SEA_LEVEL - 0.04..=SEA_LEVEL + 0.95).contains(&hc))
                                {
                                    sub_valid = true;
                                }
                            }
                        }
                        if !sub_valid || sub_depression {
                            continue;
                        }
                    }

                    let sw = sx == 0 && split_w;
                    let se = sx + 1 == sub && split_e;
                    let ss = sz == 0 && split_s;
                    let sn = sz + 1 == sub && split_n;

                    let v00 = get_v(x0, z0, qm);
                    let v10 = get_v(x1, z0, qm);
                    let v11 = get_v(x1, z1, qm);
                    let v01 = get_v(x0, z1, qm);

                    if !sw && !se && !ss && !sn {
                        idx.extend_from_slice(&[v00, v11, v10, v00, v01, v11]);
                    } else {
                        // Ventaglio triangolare centrato che cuce i punti medi condivisi coi quad più fini.
                        let vc = get_v((x0 + x1) * 0.5, (z0 + z1) * 0.5, qm);
                        // Bordo Sud (z0: x0 -> x1), normale +Y (avvolgimento CCW visto dall'alto: vc, next, curr)
                        if ss {
                            let vm = get_v((x0 + x1) * 0.5, z0, qm);
                            idx.extend_from_slice(&[vc, vm, v00, vc, v10, vm]);
                        } else {
                            idx.extend_from_slice(&[vc, v10, v00]);
                        }
                        // Bordo Est (x1: z0 -> z1)
                        if se {
                            let vm = get_v(x1, (z0 + z1) * 0.5, qm);
                            idx.extend_from_slice(&[vc, vm, v10, vc, v11, vm]);
                        } else {
                            idx.extend_from_slice(&[vc, v11, v10]);
                        }
                        // Bordo Nord (z1: x1 -> x0)
                        if sn {
                            let vm = get_v((x0 + x1) * 0.5, z1, qm);
                            idx.extend_from_slice(&[vc, vm, v11, vc, v01, vm]);
                        } else {
                            idx.extend_from_slice(&[vc, v01, v11]);
                        }
                        // Bordo Ovest (x0: z1 -> z0)
                        if sw {
                            let vm = get_v(x0, (z0 + z1) * 0.5, qm);
                            idx.extend_from_slice(&[vc, vm, v01, vc, v00, vm]);
                        } else {
                            idx.extend_from_slice(&[vc, v00, v01]);
                        }
                    }
                }
            }
        }
    }

    // Orizzonte oceanico lontano (`mid_ring..9600 m`): anello di cucitura 16:1 che condivide tutti
    // i vertici a passo 4 m lungo `±mid_ring` (zero giunzioni a T!) seguito da anelli concentrici
    // suddivisi fino a 9,6 km, oltre la linea dell'orizzonte geometrico anche dall'alto del faro.
    let outer_segs = mc_n / 16;
    let total_outer = 4 * outer_segs;
    let perim_pt = |r: f32, step_idx: usize, per_side: usize| -> (f32, f32) {
        let side = (step_idx / per_side) % 4;
        let t = (step_idx % per_side) as f32 / per_side as f32;
        let u = -r + 2.0 * r * t;
        match side {
            0 => (u, -r),  // Sud: (-r, -r) -> (+r, -r)
            1 => (r, u),   // Est: (+r, -r) -> (+r, +r)
            2 => (-u, r),  // Nord: (+r, +r) -> (-r, +r)
            _ => (-r, -u), // Ovest: (-r, +r) -> (-r, -r)
        }
    };

    let inner_perim: Vec<u32> = (0..(4 * mc_n))
        .map(|k| {
            let (ix, iz) = perim_pt(mid_ring, k, mc_n);
            get_v(ix, iz, 64.0)
        })
        .collect();

    let mut add_ring = |r: f32, cell_m: f32| -> Vec<u32> {
        (0..total_outer)
            .map(|s| {
                let (rx, rz) = perim_pt(r, s, outer_segs);
                let vi = pos.len() as u32;
                pos.push([rx, 0.0, rz]);
                cell_max_m.push(cell_m);
                vi
            })
            .collect()
    };

    let r1 = mid_ring + 256.0;
    let mut prev_ring = add_ring(r1, 96.0);
    for s in 0..total_outer {
        let o0 = prev_ring[s];
        let o1 = prev_ring[(s + 1) % total_outer];
        let mut inner_fan = [0u32; 17];
        for (k, slot) in inner_fan.iter_mut().enumerate() {
            *slot = inner_perim[(s * 16 + k) % (4 * mc_n)];
        }
        for k in 0..8 {
            idx.extend_from_slice(&[inner_fan[k], inner_fan[k + 1], o0]);
        }
        idx.extend_from_slice(&[o0, inner_fan[8], o1]);
        for k in 8..16 {
            idx.extend_from_slice(&[inner_fan[k], inner_fan[k + 1], o1]);
        }
    }

    for &(r_next, cm) in &[
        (1800.0f32, 240.0f32),
        (5200.0, 500.0),
        (12000.0, 900.0),
        (24000.0, 1500.0),
    ] {
        if r_next <= r1 + 64.0 {
            continue;
        }
        let next_ring = add_ring(r_next, cm);
        for s in 0..total_outer {
            let sn = (s + 1) % total_outer;
            let (i0, i1) = (prev_ring[s], prev_ring[sn]);
            let (o0, o1) = (next_ring[s], next_ring[sn]);
            idx.extend_from_slice(&[i0, i1, o1, i0, o1, o0]);
        }
        prev_ring = next_ring;
    }

    // Un vertice non usato da nessun triangolo porta il centro del riquadro della mesh alla quota
    // del centro degli strati del terreno (sabbia, strade, sentieri, neve). L'ordine dei
    // trasparenti parte da quel centro: con il mare piatto a -1 m, guardando in basso la sabbia
    // sotto l'acqua veniva disegnata dopo e copriva il mare vicino alla riva (segnalazione
    // 2026-11-18_22-54-38). Così decide solo il `depth_bias`, a ogni inclinazione della camera.
    let (lo, hi) = field
        .h
        .iter()
        .fold((f32::MAX, f32::MIN), |(a, b), y| (a.min(*y), b.max(*y)));
    pos.push([0.0, lo + hi - 2.0 * SEA_LEVEL, 0.0]);
    cell_max_m.push(999.0);
    let count = pos.len();
    let mut mesh = Mesh::new(
        PrimitiveTopology::TriangleList,
        one_engine::asset::RenderAssetUsages::default(),
    );
    let uv: Vec<[f32; 2]> = pos
        .iter()
        .map(|p| [p[0] / SEA_WAVE_TILE_M, p[2] / SEA_WAVE_TILE_M])
        .collect();
    let mut uv_b: Vec<[f32; 2]> = Vec::with_capacity(count);
    let mut v_col: Vec<[f32; 4]> = Vec::with_capacity(count);
    for (i, p) in pos.iter().enumerate() {
        let edge = p[0].abs().max(p[2].abs());
        // Negli ultimi 24 m prima di `±mid_ring` alziamo `eff_cell_m` fino a 64 m così i vertici sul
        // perimetro `±mid_ring` hanno spostamento Gerstner esattamente nullo (zero crepe con l'orizzonte!).
        let ring_t = smooth(mid_ring - 24.0, mid_ring - 1.0, edge);
        let eff_cell_m = cell_max_m[i].max(ring_t * 64.0);

        if edge > half - 0.01 {
            uv_b.push([1.0, 1.0]);
            v_col.push([1.0, eff_cell_m, 0.0, 1.0]);
            continue;
        }
        let border = smooth(half - 10.0, half - 0.5, edge);
        let raw_depth = SEA_LEVEL - field_height(field, Vec2::new(p[0], p[2]));
        let depth = raw_depth.max(0.0);
        let ix = ((p[0] + half) / st).round().clamp(0.0, (n - 1) as f32) as usize;
        let iz = ((p[2] + half) / st).round().clamp(0.0, (n - 1) as f32) as usize;
        let c = shore_cells[iz * n + ix];
        let shore_d = if c == u16::MAX { 24.0 } else { c as f32 * st };
        let dn = (depth / 9.5).clamp(0.0, 1.0);
        let sn = (shore_d / 15.0).clamp(0.0, 1.0);
        uv_b.push([dn + (1.0 - dn) * border, sn + (1.0 - sn) * border]);

        // `shoal` mantiene vive le 4 onde di Gerstner fin sopra la battigia (~40% di ampiezza sulla
        // linea d'acqua), così ogni cresta che arriva dal mare sale davvero sul pendio sabbioso e
        // si ritira nel cavo successivo con lo stesso identico ritmo ondulatorio!
        let shoal_local = 0.38 + 0.62 * smooth(-0.25, 2.40, raw_depth);
        let shoal = shoal_local + (1.0 - shoal_local) * border;
        let surf_zone = (1.0 - smooth(0.15, 2.60, raw_depth)) * (1.0 - border);
        v_col.push([shoal, eff_cell_m, surf_zone, 1.0]);
    }

    mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, pos);
    mesh.insert_attribute(Mesh::ATTRIBUTE_NORMAL, vec![[0.0, 1.0, 0.0]; count]);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
    mesh.insert_attribute(Mesh::ATTRIBUTE_UV_1, uv_b);
    mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, v_col);
    mesh.insert_attribute(
        Mesh::ATTRIBUTE_TANGENT,
        vec![[1.0f32, 0.0, 0.0, 1.0]; count],
    );
    mesh.insert_indices(Indices::U32(idx));
    mesh
}

/// Barriera di riva: heightfield con +12 m sul mare (soglia `SHORE_LEVEL`) e −40 m altrove.
fn build_barrier(
    field: &Field,
    shore_mask: &[bool],
    fence: &[bool],
    piers: &[(Vec2, f32)],
) -> Collider {
    let n = field.n;
    // Dentro l'impronta di un molo (x ±1,6 m, z da −2,5 a +12,5 m locali) il muro cade.
    let on_pier = |x: usize, z: usize| {
        let p = Vec2::new(
            -size() / 2.0 + x as f32 * step(),
            -size() / 2.0 + z as f32 * step(),
        );
        piers.iter().any(|(c, yaw)| {
            let d = p - *c;
            let (s, co) = yaw.sin_cos();
            // coordinate locali: +Z locale = (sin yaw, cos yaw), +X locale = (cos yaw, -sin yaw)
            let lz = d.x * s + d.y * co;
            let lx = d.x * co - d.y * s;
            lx.abs() < 1.6 && (-2.5..12.5).contains(&lz)
        })
    };
    let heights: Vec<Vec<f32>> = (0..n)
        .map(|x| {
            (0..n)
                .map(|z| {
                    if (shore_mask[z * n + x] || fence[z * n + x]) && !on_pier(x, z) {
                        12.0
                    } else {
                        -40.0
                    }
                })
                .collect()
        })
        .collect();
    Collider::heightfield(heights, Vec3::new(size(), 1.0, size()))
}

/// Punti della linea di riva (per i paletti del debug): metà tra una cella di mare e una di terra.
fn shore_points(field: &Field, mask: &[bool]) -> Vec<Vec2> {
    let n = field.n;
    let w = |i: usize| -size() / 2.0 + i as f32 * step();
    let mut v = Vec::new();
    for z in 0..n - 1 {
        for x in 0..n - 1 {
            let m = mask[z * n + x];
            if m != mask[z * n + x + 1] {
                v.push(Vec2::new(w(x) + step() / 2.0, w(z)));
            }
            if m != mask[(z + 1) * n + x] {
                v.push(Vec2::new(w(x), w(z) + step() / 2.0));
            }
        }
    }
    v
}

/// Campiona la heightmap come valore -1..+1 (centrata sul grigio medio).
///
/// La PNG è in scala di grigi, ma il loader può conservarla come 1 byte
/// (R8Unorm) o 4 byte (Rgba8UnormSrgb): in entrambi i casi il primo canale
/// contiene l’intensità che ci serve. Mappiamo 0..255 su -1..+1 così il
/// grigio medio (128) è l’altezza zero, utile per avere colline sopra e
/// sotto il piano di base.
fn sample_height(image: &Image, x: u32, y: u32) -> f32 {
    match image.pixel_bytes(UVec3::new(x, y, 0)) {
        Ok(bytes) if !bytes.is_empty() => {
            let raw = bytes[0] as f32 / 255.0;
            raw * 2.0 - 1.0
        }
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nord_spec() -> crate::water::IslandSpec {
        crate::region::set(crate::region::Region::Nord);
        let spec = crate::water::load_spec();
        crate::region::set(crate::region::Region::Isola);
        spec
    }

    /// I triangoli di una mesh espansi con tutti i loro attributi, per confrontare due mesh.
    fn expanded(mesh: &Mesh) -> Vec<Vec<u32>> {
        let Some(Indices::U32(idx)) = mesh.indices() else {
            panic!("indici attesi");
        };
        let attr = |a| match mesh.attribute(a) {
            Some(VertexAttributeValues::Float32x2(v)) => {
                v.iter().map(|x| x.map(f32::to_bits).to_vec()).collect()
            }
            Some(VertexAttributeValues::Float32x3(v)) => {
                v.iter().map(|x| x.map(f32::to_bits).to_vec()).collect()
            }
            Some(VertexAttributeValues::Float32x4(v)) => {
                v.iter().map(|x| x.map(f32::to_bits).to_vec()).collect()
            }
            _ => Vec::<Vec<u32>>::new(),
        };
        let all = [
            attr(Mesh::ATTRIBUTE_POSITION),
            attr(Mesh::ATTRIBUTE_NORMAL),
            attr(Mesh::ATTRIBUTE_UV_0),
            attr(Mesh::ATTRIBUTE_TANGENT),
            attr(Mesh::ATTRIBUTE_COLOR),
        ];
        idx.iter()
            .map(|&i| {
                all.iter()
                    .flat_map(|a| a[i as usize].iter().copied())
                    .collect()
            })
            .collect()
    }

    /// Quota della mesh in (x, z): cerca il triangolo che contiene il punto.
    fn mesh_height(mesh: &Mesh, x: f32, z: f32) -> Option<f32> {
        let Some(VertexAttributeValues::Float32x3(pos)) = mesh.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            return None;
        };
        let Some(Indices::U32(idx)) = mesh.indices() else {
            return None;
        };
        let p = Vec2::new(x, z);
        idx.as_chunks::<3>().0.iter().find_map(|t| {
            let v = t.map(|i| Vec3::from(pos[i as usize]));
            let (a, b, c) = (v[0].xz(), v[1].xz(), v[2].xz());
            let den = (b.y - c.y) * (a.x - c.x) + (c.x - b.x) * (a.y - c.y);
            if den.abs() < 1e-9 {
                return None;
            }
            let l1 = ((b.y - c.y) * (p.x - c.x) + (c.x - b.x) * (p.y - c.y)) / den;
            let l2 = ((c.y - a.y) * (p.x - c.x) + (a.x - c.x) * (p.y - c.y)) / den;
            let l3 = 1.0 - l1 - l2;
            (l1 >= -1e-5 && l2 >= -1e-5 && l3 >= -1e-5)
                .then(|| l1 * v[0].y + l2 * v[1].y + l3 * v[2].y)
        })
    }

    /// La collisione del terreno è la stessa superficie che si vede: stessi vertici e stessa
    /// diagonale in ogni quadrato. Se la diagonale fosse l'altra, su un pendio irregolare i piedi
    /// affonderebbero o resterebbero sospesi di qualche centimetro a ogni passo (segnalazione
    /// 2026-11-28_20-40-15).
    #[test]
    fn the_terrain_collider_is_the_surface_that_is_drawn() {
        crate::region::set(crate::region::Region::Isola);
        let n = (size() / step()).round() as usize + 1;
        // Quote irregolari: ogni quadrato ha i due triangoli ben diversi.
        let h: Vec<f32> = (0..n * n)
            .map(|i| {
                let (x, z) = ((i % n) as f32, (i / n) as f32);
                (x * 1.7).sin() * 0.6 + (z * 2.3).cos() * 0.5 + ((x * z) * 0.37).sin() * 0.4
            })
            .collect();
        let field = Field { n, h };
        let mesh = build_terrain_mesh(&field);
        let collider = build_terrain_collider(&field);
        let mut worst = 0.0f32;
        for k in 0..50 {
            // Punti sparsi a caso (deterministici) dentro la parte centrale della griglia.
            let x = ((k as f32 * 12.9898).sin() * 43758.547).fract() * 40.0;
            let z = ((k as f32 * 78.233).sin() * 12345.678).fract() * 40.0;
            let drawn = mesh_height(&mesh, x, z).expect("punto sulla mesh");
            let (dist, _) = collider
                .cast_ray(
                    Vec3::ZERO,
                    Quat::IDENTITY,
                    Vec3::new(x, 50.0, z),
                    Vec3::NEG_Y,
                    100.0,
                    true,
                )
                .expect("il raggio tocca il terreno");
            worst = worst.max((50.0 - dist - drawn).abs());
        }
        assert!(worst < 0.005, "mesh e collisione differiscono di {worst} m");
    }

    #[test]
    fn compact_overlay_draws_the_same_triangles() {
        let n = 21usize;
        let mut mesh = Plane3d::default()
            .mesh()
            .subdivisions_x(n as u32 - 2)
            .subdivisions_z(n as u32 - 2)
            .build();
        if let Some(VertexAttributeValues::Float32x3(p)) =
            mesh.attribute_mut(Mesh::ATTRIBUTE_POSITION)
        {
            for (i, v) in p.iter_mut().enumerate() {
                v[1] = (i as f32 * 0.3).sin();
            }
        }
        mesh.compute_normals();
        let field = Field {
            n,
            h: vec![0.0; n * n],
        };
        add_ground_detail(&mut mesh, &field);
        // Una macchia di sabbia in un angolo, con pesi sotto e sopra la soglia.
        let weights: Vec<f32> = (0..n * n)
            .map(|i| {
                if i % n < 6 && i / n < 7 {
                    ((i * 7) % 13) as f32 / 40.0
                } else {
                    0.0
                }
            })
            .collect();
        // Riferimento: la vecchia costruzione (griglia intera, solo gli indici filtrati).
        let mut old = mesh.clone();
        let colors: Vec<[f32; 4]> = weights.iter().map(|w| [1.0, 1.0, 1.0, *w]).collect();
        old.insert_attribute(Mesh::ATTRIBUTE_COLOR, colors);
        if let Some(Indices::U32(idx)) = mesh.indices() {
            let keep: Vec<u32> = idx
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| t.iter().any(|v| weights[*v as usize] > 0.02))
                .flatten()
                .copied()
                .collect();
            old.insert_indices(Indices::U32(keep));
        }
        let new = build_sand_mesh(&mesh, &weights);
        assert!(new.count_vertices() < old.count_vertices());
        assert_eq!(expanded(&new), expanded(&old));
        // Stesso riquadro della mesh: l'ordine dei trasparenti non cambia.
        let bounds = |m: &Mesh| {
            let Some(VertexAttributeValues::Float32x3(p)) = m.attribute(Mesh::ATTRIBUTE_POSITION)
            else {
                panic!("posizioni mancanti");
            };
            p.iter()
                .fold((Vec3::INFINITY, Vec3::NEG_INFINITY), |(lo, hi), v| {
                    (lo.min(Vec3::from(*v)), hi.max(Vec3::from(*v)))
                })
        };
        assert_eq!(bounds(&new), bounds(&old));
        // Strato vuoto: come prima.
        let empty = build_sand_mesh(&mesh, &vec![0.0; n * n]);
        assert_eq!(empty.indices().map(Indices::len), Some(0));
    }

    #[test]
    fn the_continent_has_sea_south_a_lake_an_islet_and_closed_borders() {
        let spec = nord_spec();
        let h = |x: f32, z: f32| continent_height(x, z, &spec, &[]);
        // Piana percorribile, sopra il livello del mare.
        assert!(h(20.0, -80.0) > 0.5, "{}", h(20.0, -80.0));
        // Mare a sud dell'approdo.
        assert!(h(0.0, 520.0) < SEA_LEVEL - 1.0);
        // Il lago è sotto il livello del mare (lo allaga il mare), l'isolotto ne emerge.
        let (c, r) = spec.basin.unwrap();
        assert!(h(c.x + r.x * 0.5, c.y) < SEA_LEVEL - 1.0);
        let (ic, _) = spec.islet.unwrap();
        assert!(h(ic.x, ic.y) > 1.0);
        // Il rio è un canale a livello del mare per tutta la lunghezza.
        for p in &spec.channel {
            assert!(h(p.x, p.y) < SEA_LEVEL - 0.5, "{p:?} {}", h(p.x, p.y));
        }
        // Oltre il confine il terreno sale: di lì non si passa.
        let (xb, zb) = spec.bounds.unwrap();
        assert!(h(xb + 70.0, 0.0) > 20.0);
        assert!(h(0.0, -zb - 26.0) > h(0.0, -zb + 30.0) + 2.0);
        // L'approdo è terra, il molo sporge sul mare.
        assert!(h(0.0, 452.0) > 0.5, "{}", h(0.0, 452.0));
        assert!(continent_water(&spec, Vec2::new(0.0, 480.0)));
        assert!(!continent_water(&spec, Vec2::new(0.0, 440.0)));
    }

    #[test]
    fn every_place_of_the_continent_is_on_dry_land_inside_the_borders() {
        let spec = nord_spec();
        let (xb, zb) = spec.bounds.unwrap();
        assert!(spec.places.len() >= 17);
        for (name, p) in &spec.places {
            assert!(p.x.abs() < xb && p.y > -zb, "{name} fuori dal confine");
            // Il molo, il ponte, l'isolotto e le palafitte stanno sull'acqua o accanto.
            let wet = ["Approdo", "Ponte", "Isolotto", "Palafitte", "Acquedotto"];
            if !wet.iter().any(|w| name.starts_with(w)) {
                assert!(!continent_water(&spec, *p), "{name} in acqua");
            }
        }
    }
    use one_engine::mesh::{Mesh, Meshable, VertexAttributeValues};

    /// Le tangenti analitiche devono avere lo stesso segno di quelle generate da mikktspace.
    #[test]
    fn holes_follow_the_placement_rotation() {
        let h = TerrainHole {
            center: Vec2::new(10.0, 20.0),
            yaw: std::f32::consts::PI,
            min: Vec2::new(-3.6, -13.0),
            max: Vec2::new(-1.4, -8.0),
        };
        // Girata di 180°: locale (-2,5, -10) è a (+2,5, +10) dal centro.
        assert!(h.contains(Vec2::new(12.5, 30.0)));
        assert!(!h.contains(Vec2::new(7.5, 10.0)));
    }

    #[test]
    fn analytic_tangent_sign_matches_mikktspace() {
        let mut m = Plane3d {
            half_size: Vec2::splat(1.0),
            ..Default::default()
        }
        .mesh()
        .build();
        m.generate_tangents().unwrap();
        let Some(VertexAttributeValues::Float32x4(t)) = m.attribute(Mesh::ATTRIBUTE_TANGENT) else {
            panic!("senza tangenti");
        };
        assert!(t[0][0].abs() > 0.9, "tangente lungo X: {:?}", t[0]);
        assert_eq!(t[0][3].signum(), TANGENT_W, "{:?}", t[0]);
    }

    #[test]
    fn sea_mesh_never_floods_inland_depressions_or_holes() {
        let st = step();
        let n = (size() / st).round() as usize + 1;
        let half = size() / 2.0;
        // Isola sintetica: mare oltre r > 120 m, terra emersa (+3.0 m) dentro,
        // con una profonda conca interna al centro (r < 24 m, quota -2.8 m < SEA_LEVEL!)
        // e una seconda depressione costiera appena dietro la duna (x in 85..102 m, quota -2.0 m).
        let mut h = vec![3.0f32; n * n];
        for iz in 0..n {
            let z = -half + iz as f32 * st;
            for ix in 0..n {
                let x = -half + ix as f32 * st;
                let r = (x * x + z * z).sqrt();
                let y = if r > 116.0 {
                    // Spiaggia e mare esterno
                    SEA_LEVEL - (r - 120.0) * 0.14
                } else if r < 24.0 {
                    // Conca interna profonda sotto il livello del mare
                    SEA_LEVEL - 1.8
                } else if (85.0..102.0).contains(&x) && z.abs() < 18.0 {
                    // Fossato/depressione dietro la riva
                    SEA_LEVEL - 1.1
                } else {
                    3.0
                };
                h[iz * n + ix] = y;
            }
        }
        let field = Field { n, h };
        let ocean = flood_ocean(&field, SEA_LEVEL);
        // La conca centrale e il fossato non devono far parte del mare aperto (`ocean`).
        let center_idx = (n / 2) * n + (n / 2);
        assert!(!ocean[center_idx]);

        let beach_hole = TerrainHole {
            center: Vec2::new(0.0, 118.0),
            yaw: 0.0,
            min: Vec2::new(-2.5, -2.5),
            max: Vec2::new(2.5, 2.5),
        };
        let sea = build_sea_mesh(&field, &ocean, std::slice::from_ref(&beach_hole));
        let Some(VertexAttributeValues::Float32x3(pos)) = sea.attribute(Mesh::ATTRIBUTE_POSITION)
        else {
            panic!("posizioni mare mancanti");
        };
        let Some(Indices::U32(indices)) = sea.indices() else {
            panic!("indici mare mancanti");
        };
        assert!(!indices.is_empty());
        for &[i0, i1, i2] in indices.as_chunks::<3>().0 {
            let p0 = pos[i0 as usize];
            let p1 = pos[i1 as usize];
            let p2 = pos[i2 as usize];
            let cx = (p0[0] + p1[0] + p2[0]) / 3.0;
            let cz = (p0[2] + p1[2] + p2[2]) / 3.0;
            let r = (cx * cx + cz * cz).sqrt();
            assert!(
                r >= 30.0,
                "triangolo di mare dentro la conca centrale: ({cx:.1}, {cz:.1})"
            );
            assert!(
                !((86.5..100.5).contains(&cx) && cz.abs() < 16.5),
                "triangolo di mare dentro il fossato interno: ({cx:.1}, {cz:.1})"
            );
            assert!(
                !beach_hole.contains(Vec2::new(cx, cz)),
                "triangolo di mare dentro il pozzo sulla spiaggia: ({cx:.1}, {cz:.1})"
            );
        }
    }
}
