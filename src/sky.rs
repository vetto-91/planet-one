//! Cielo procedurale: cubemap generata a runtime con un gradiente.
//!
//! Il cielo non usa asset esterni (nessuna HDRI da scaricare): costruiamo
//! direttamente una texture cubemap con sei facce, colorata in base alla
//! direzione del raggio, per ottenere un cielo stile cel-shading senza
//! dipendenze aggiuntive né asset binari.
//!
//! Nota sulla geometria: una cubemap è composta da 6 facce quadrate; qui le
//! generiamo con `depth_or_array_layers = 6` e marchiamo la texture come
//! `TextureViewDimension::Cube`, il formato richiesto da `Skybox`.

use one_engine::asset::RenderAssetUsages;
use one_engine::camera::visibility::NoFrustumCulling;
use one_engine::image::{
    Image, ImageAddressMode, ImageFilterMode, ImageSampler, ImageSamplerDescriptor,
};
use one_engine::light::{NotShadowCaster, Skybox};
use one_engine::pbr::{ExtendedMaterial, MaterialExtension};
use one_engine::prelude::*;
use one_engine::render::render_resource::{
    Extent3d, TextureDimension, TextureFormat, TextureViewDescriptor, TextureViewDimension,
};
use one_engine::shader::ShaderRef;

/// Volta celeste atmosferica che avvolge la camera (`assets/shaders/sky_dome.wesl`).
#[derive(Component)]
pub struct SkyDome;

/// Materiale esteso della volta celeste: atmosfera Rayleigh/Mie, nuvole, stelle, sole e luna.
pub type SkyDomeMaterial = ExtendedMaterial<StandardMaterial, SkyAtmo>;

/// Uniform e texture delle nuvole per [`SkyDomeMaterial`].
#[derive(Asset, AsBindGroup, Reflect, Debug, Clone)]
pub struct SkyAtmo {
    /// `(sun_dir.x, sun_dir.y, sun_dir.z, cloud_drift)`.
    #[uniform(100)]
    pub sun_dir_time: Vec4,
    /// `(cloud_cover, fog_amount, flash, sea_horizon_m)`.
    #[uniform(101)]
    pub sky_params: Vec4,
    /// `(fog_linear_r, fog_linear_g, fog_linear_b, fog_blend)`.
    #[uniform(102)]
    pub horizon_fog: Vec4,
    #[texture(103)]
    #[sampler(104)]
    pub clouds: Handle<Image>,
}

impl MaterialExtension for SkyAtmo {
    fn fragment_shader() -> ShaderRef {
        "shaders/sky_dome.wesl".into()
    }

    fn custom_shader_kind(&self) -> one_engine::render::CustomShaderKind {
        let sun_y = self.sun_dir_time.y.clamp(-1.0, 1.0);
        let day = ((sun_y + 0.12) / 0.36).clamp(0.0, 1.0);
        let sunset =
            (1.0 - (sun_y.abs() / 0.32).clamp(0.0, 1.0)) * ((sun_y + 0.14) / 0.22).clamp(0.0, 1.0);
        let z = Vec3::new(0.008, 0.015, 0.038).lerp(Vec3::new(0.085, 0.26, 0.70), day);
        let h_base = Vec3::new(0.018, 0.030, 0.058).lerp(Vec3::new(0.40, 0.60, 0.86), day);
        let h_fog = Vec3::new(self.horizon_fog.x, self.horizon_fog.y, self.horizon_fog.z);
        let h = h_base
            .lerp(Vec3::new(0.86, 0.48, 0.24), sunset * 0.55)
            .lerp(h_fog, self.horizon_fog.w.clamp(0.0, 0.75));
        let g = Vec3::new(0.010, 0.013, 0.020).lerp(Vec3::new(0.15, 0.17, 0.13), day);
        one_engine::render::CustomShaderKind::SkyDome {
            zenith: [z.x, z.y, z.z, 1.0],
            horizon: [h.x, h.y, h.z, 1.0],
            sun_dir: self.sun_dir_time.to_array(),
            sun_glow: self.sky_params.to_array(),
            ground: [g.x, g.y, g.z, 1.0],
        }
    }
}

/// Crea una texture segnaposto 4×4 sulla GPU in attesa della panoramica delle nuvole.
fn placeholder_clouds() -> Image {
    let mut img = Image::new(
        Extent3d {
            width: 4,
            height: 4,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        [80, 130, 200, 255].repeat(16),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    img
}

/// Riduce la panoramica `sky.png` già letta in RAM a una mappa 1024×256 solo GPU per le nuvole
/// dinamiche della volta celeste, così `SkyTexture` può continuare a liberare la RAM (ADR 0056).
fn extract_cloud_panorama(src: &Image) -> Option<Image> {
    let data = src.data.as_ref()?;
    let (w, h) = (src.width(), src.height());
    let bpp = data.len().checked_div((w * h) as usize)?;
    if bpp < 3 || w == 0 || h == 0 {
        return None;
    }
    let (ow, oh) = (1024u32, 256u32);
    let rows = crate::par::map(oh as usize, |y| {
        let v = (y as f32 + 0.5) / oh as f32;
        let mut row = Vec::with_capacity((ow * 4) as usize);
        for x in 0..ow {
            let u = (x as f32 + 0.5) / ow as f32;
            let c = sample_bilinear(data, w, h, bpp, u, v);
            row.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
        }
        row
    });
    let mut img = Image::new(
        Extent3d {
            width: ow,
            height: oh,
            depth_or_array_layers: 1,
        },
        TextureDimension::D2,
        rows.concat(),
        TextureFormat::Rgba8UnormSrgb,
        RenderAssetUsages::RENDER_WORLD,
    );
    img.sampler = ImageSampler::Descriptor(ImageSamplerDescriptor {
        address_mode_u: ImageAddressMode::Repeat,
        address_mode_v: ImageAddressMode::ClampToEdge,
        mag_filter: ImageFilterMode::Linear,
        min_filter: ImageFilterMode::Linear,
        mipmap_filter: ImageFilterMode::Linear,
        ..Default::default()
    });
    Some(img)
}

/// Crea la volta celeste atmosferica all'avvio.
pub fn spawn_sky_dome(
    mut commands: Commands,
    mut images: ResMut<Assets<Image>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<SkyDomeMaterial>>,
) {
    let clouds = images.add(placeholder_clouds());
    // Raggio oltre il mare (4000 m) e i monti lontani dell'Atto I (~1100 m): con la proiezione
    // infinita reverse-Z di Bevy resta sempre dietro ogni geometria del mondo.
    let dome = meshes.add(Sphere::new(4800.0).mesh().uv(72, 36));
    let mat = materials.add(SkyDomeMaterial {
        base: StandardMaterial {
            unlit: true,
            alpha_mode: AlphaMode::Blend,
            // Disegnata per prima fra tutti i trasparenti, dietro mare, fumo, vetri e pioggia.
            depth_bias: -5000.0,
            cull_mode: None,
            double_sided: true,
            fog_enabled: false,
            ..default()
        },
        extension: SkyAtmo {
            sun_dir_time: Vec4::new(0.5, 0.7, 0.5, 0.0),
            sky_params: Vec4::new(0.05, 0.0, 0.0, 4000.0),
            horizon_fog: Vec4::new(0.5, 0.58, 0.68, 0.12),
            clouds,
        },
    });
    commands.spawn((
        SkyDome,
        NotShadowCaster,
        one_engine::light::NotShadowReceiver,
        NoFrustumCulling,
        Mesh3d(dome),
        MeshMaterial3d(mat),
        Transform::default(),
        Visibility::Inherited,
    ));
}

pub fn plugin(app: &mut App) {
    app.add_plugins(MaterialPlugin::<SkyDomeMaterial>::default())
        .add_systems(Startup, spawn_sky_dome);
}

/// Larghezza/altezza di ogni faccia della cubemap (128 px è sufficiente per
/// un gradiente e mantiene il costo in memoria trascurabile).
const FACE_SIZE: u32 = 128;

/// Costruisce una cubemap RGB con gradiente orizzonte/zenit calcolato per
/// pixel a partire dalla direzione del raggio, senza giunture visibili.
pub fn gradient_skybox() -> Image {
    let layers = 6;
    let bytes_per_pixel = 4;

    // 6 facce di FACE_SIZE x FACE_SIZE pixel, RGBA 8 bit.
    let mut data = Vec::with_capacity((FACE_SIZE * FACE_SIZE * layers * bytes_per_pixel) as usize);

    // Direzioni delle sei facce: +X, -X, +Y, -Y, +Z, -Z (ordine standard
    // cubemap di wgpu/Bevy).
    let face_dirs: [(f32, f32, f32); 6] = [
        (1.0, 0.0, 0.0),
        (-1.0, 0.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.0, -1.0, 0.0),
        (0.0, 0.0, 1.0),
        (0.0, 0.0, -1.0),
    ];

    // Vettori “destra” e “su” per ogni faccia, usati per interpolare la
    // direzione del raggio dentro la faccia.
    let face_rights: [(f32, f32, f32); 6] = [
        (0.0, 0.0, -1.0),
        (0.0, 0.0, 1.0),
        (1.0, 0.0, 0.0),
        (1.0, 0.0, 0.0),
        (1.0, 0.0, 0.0),
        (-1.0, 0.0, 0.0),
    ];
    let face_ups: [(f32, f32, f32); 6] = [
        (0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0),
        (0.0, 0.0, -1.0),
        (0.0, 0.0, 1.0),
        (0.0, 1.0, 0.0),
        (0.0, 1.0, 0.0),
    ];

    // Colori base del cielo: zenit azzurro profondo, orizzonte caldo chiaro.
    let zenith = (46, 120, 190);
    let horizon = (232, 236, 242);
    let ground = (60, 70, 78);

    // Per ogni faccia, per ogni pixel, calcoliamo la direzione del raggio
    // (in spazio mondo) e campioniamo un gradiente in base a `dir.y`.
    for face in 0..layers {
        let (fx, fy, fz) = face_dirs[face as usize];
        let (rx, ry, rz) = face_rights[face as usize];
        let (ux, uy, uz) = face_ups[face as usize];

        for y in 0..FACE_SIZE {
            // `v` va da -1 a 1 lungo l'asse “up” della faccia.
            let v = (y as f32 / (FACE_SIZE - 1) as f32) * 2.0 - 1.0;
            for x in 0..FACE_SIZE {
                // `u` va da -1 a 1 lungo l'asse “right” della faccia.
                let u = (x as f32 / (FACE_SIZE - 1) as f32) * 2.0 - 1.0;

                // Direzione approssimata: centro della faccia + offset.
                let dx = fx + rx * u + ux * v;
                let dy = fy + ry * u + uy * v;
                let dz = fz + rz * u + uz * v;
                let len = (dx * dx + dy * dy + dz * dz).sqrt().max(1e-6);
                let dir_y = dy / len;

                // Gradiente: orizzonte caldo, zenit azzurro, sotto orizzonte
                // un terreno scuro per evitare riflessi innaturali.
                let (r, g, b) = if dir_y > 0.0 {
                    let t = dir_y.min(1.0);
                    let t2 = t * t;
                    (
                        horizon.0 as f32 * (1.0 - t2) + zenith.0 as f32 * t2,
                        horizon.1 as f32 * (1.0 - t2) + zenith.1 as f32 * t2,
                        horizon.2 as f32 * (1.0 - t2) + zenith.2 as f32 * t2,
                    )
                } else {
                    let t = (-dir_y).min(1.0);
                    (
                        horizon.0 as f32 * (1.0 - t) + ground.0 as f32 * t,
                        horizon.1 as f32 * (1.0 - t) + ground.1 as f32 * t,
                        horizon.2 as f32 * (1.0 - t) + ground.2 as f32 * t,
                    )
                };

                data.push(r as u8);
                data.push(g as u8);
                data.push(b as u8);
                data.push(255);
            }
        }
    }

    let size = Extent3d {
        width: FACE_SIZE,
        height: FACE_SIZE,
        depth_or_array_layers: layers,
    };

    let mut image = Image::new(
        size,
        TextureDimension::D2,
        data,
        // NOTA: Escolhemos Rgba8Unorm (lineare) Deliberadamente em vez de Srgb:
        // a cubemap é amostrada diretamente pelo shader do skybox SEM passar
        // pela conversão sRGB do tonemapping, então guardar os dados em sRGB
        // causaria um "double gamma" que deixa o céu acinzentado.
        // Com Unorm os valores 46..232 viram diretamente o gradiente azul.
        TextureFormat::Rgba8Unorm,
        RenderAssetUsages::default(),
    );

    // Una cubemap richiede una vista `Cube`; senza questa marcatura il
    // render pipeline ignorerebbe la texture.
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..Default::default()
    });

    image
}

/// Handle della panoramica del cielo (PNG), caricata dall'asset server.
#[derive(Resource)]
pub struct SkyTexture(pub Handle<Image>);

/// Quante volte la panoramica si ripete attorno ai 360° (evita nuvole stirate).
const SKY_REPEAT: f32 = 2.0;
/// Lato delle facce della cubemap generata dalla panoramica.
const SKY_FACE_SIZE: u32 = 512;

/// Campiona bilinearmente (RGB, byte grezzi) la panoramica a `(u, v)` in 0..1;
/// `u` è periodico, `v` è bloccato ai bordi.
fn sample_bilinear(data: &[u8], w: u32, h: u32, bpp: usize, u: f32, v: f32) -> [f32; 3] {
    let x = u.rem_euclid(1.0) * w as f32 - 0.5;
    let y = (v.clamp(0.0, 1.0) * h as f32 - 0.5).clamp(0.0, (h - 1) as f32);
    let x0 = x.floor();
    let fx = x - x0;
    let y0 = y.floor() as u32;
    let y1 = (y0 + 1).min(h - 1);
    let fy = y - y0 as f32;
    let xi = |xx: f32| (xx.rem_euclid(w as f32)) as u32;
    let (xa, xb) = (xi(x0), xi(x0 + 1.0));
    let px = |xx: u32, yy: u32, c: usize| data[(yy * w + xx) as usize * bpp + c] as f32;
    let mut out = [0.0; 3];
    for (c, o) in out.iter_mut().enumerate() {
        let top = px(xa, y0, c) * (1.0 - fx) + px(xb, y0, c) * fx;
        let bot = px(xa, y1, c) * (1.0 - fx) + px(xb, y1, c) * fx;
        *o = top * (1.0 - fy) + bot * fy;
    }
    out
}

/// Converte la panoramica (zenit in alto, orizzonte in basso) in una cubemap.
/// Direzioni per faccia secondo la convenzione standard wgpu (v verso il basso).
/// Sotto l'orizzonte si ripete la riga più bassa. `None` se il formato non è RGB(A) 8 bit.
pub fn equirect_to_cubemap(src: &Image) -> Option<Image> {
    let data = src.data.as_ref()?;
    let (w, h) = (src.width(), src.height());
    let bpp = data.len() / (w * h) as usize;
    if bpp < 3 || w == 0 || h == 0 {
        return None;
    }
    let n = SKY_FACE_SIZE;
    // Le sei facce sono indipendenti: si calcolano in parallelo (ADR 0056).
    let faces = crate::par::map(6, |face| {
        let mut out = Vec::with_capacity((n * n * 4) as usize);
        for y in 0..n {
            let v = (y as f32 + 0.5) / n as f32 * 2.0 - 1.0;
            for x in 0..n {
                let u = (x as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let d = match face {
                    0 => Vec3::new(1.0, -v, -u),
                    1 => Vec3::new(-1.0, -v, u),
                    2 => Vec3::new(u, 1.0, v),
                    3 => Vec3::new(u, -1.0, -v),
                    4 => Vec3::new(u, -v, 1.0),
                    _ => Vec3::new(-u, -v, -1.0),
                }
                .normalize();
                let azimuth = d.x.atan2(-d.z) / std::f32::consts::TAU;
                let elevation = d.y.max(0.0).asin() / std::f32::consts::FRAC_PI_2;
                let c = sample_bilinear(data, w, h, bpp, azimuth * SKY_REPEAT, 1.0 - elevation);
                out.extend_from_slice(&[c[0] as u8, c[1] as u8, c[2] as u8, 255]);
            }
        }
        out
    });
    let out: Vec<u8> = faces.concat();
    let mut image = Image::new(
        Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 6,
        },
        TextureDimension::D2,
        out,
        TextureFormat::Rgba8Unorm,
        // Serve solo alla GPU: nessuna copia in RAM (ADR 0056).
        RenderAssetUsages::RENDER_WORLD,
    );
    image.texture_view_descriptor = Some(TextureViewDescriptor {
        dimension: Some(TextureViewDimension::Cube),
        ..Default::default()
    });
    Some(image)
}

/// Sistema: appena la panoramica è caricata la converte in cubemap e la
/// assegna allo `Skybox` della camera (il gradiente resta come segnaposto).
pub fn apply_sky_texture(
    mut commands: Commands,
    sky: Option<Res<SkyTexture>>,
    mut images: ResMut<Assets<Image>>,
    mut dome_mats: ResMut<Assets<SkyDomeMaterial>>,
    mut skyboxes: Query<(Entity, &mut Skybox)>,
    mut done: Local<bool>,
) {
    let Some(sky) = sky else { return };
    if *done {
        return;
    }
    let Some(src) = images.get(&sky.0) else {
        return;
    };
    *done = true;
    let cube = equirect_to_cubemap(src);
    let cloud_pano = extract_cloud_panorama(src);
    // La panoramica serve solo a questa conversione: lasciarla libera la RAM (ADR 0056).
    commands.remove_resource::<SkyTexture>();
    if let Some(clouds) = cloud_pano {
        let cloud_h = images.add(clouds);
        for (_, mut mat) in dome_mats.iter_mut() {
            mat.extension.clouds = cloud_h.clone();
        }
    }
    let Some(cube) = cube else {
        warn!("[SKY] formato della panoramica non supportato: resta il gradiente");
        return;
    };
    let handle = images.add(cube);
    for (entity, mut skybox) in &mut skyboxes {
        skybox.image = Some(handle.clone());
        // Il cielo illumina anche la scena (luce diffusa e riflessi): intensità in `daynight::update_sky`.
        commands
            .entity(entity)
            .insert(one_engine::light::GeneratedEnvironmentMapLight {
                environment_map: handle.clone(),
                intensity: 6.0,
                ..default()
            });
    }
    info!("[SKY] cubemap generata dalla panoramica");
}

/// Secondi dopo i quali il cielo filtrato da Bevy si tiene com'è (vedi [`freeze_sky_light`]).
const SKY_FILTER_SECS: f32 = 4.0;

/// Fase 5: con `GeneratedEnvironmentMapLight` Bevy rifiltra la cubemap del cielo a ogni fotogramma
/// (riduzioni e passate di calcolo sulla scheda), anche se il nostro cielo non cambia mai: cambia
/// solo la luminosità, che sta in `EnvironmentMapLight::intensity` (`daynight::update_sky`). Sulla
/// Intel integrata era un costo fisso, uguale a ogni risoluzione. Qui, qualche secondo dopo che le
/// mappe filtrate esistono (le pipeline di calcolo si compilano in modo asincrono), si toglie la
/// versione «generata»: le mappe diffusa e speculare già filtrate restano sulla camera e non si
/// rifanno più. Si spegne con `PLANET_ONE_SENZA=cielo-fermo`.
pub fn freeze_sky_light(
    mut commands: Commands,
    time: Res<Time<Real>>,
    cameras: Query<
        Entity,
        (
            With<one_engine::light::GeneratedEnvironmentMapLight>,
            With<one_engine::light::EnvironmentMapLight>,
        ),
    >,
    mut waited: Local<f32>,
) {
    if cameras.is_empty() || crate::graphics::optimization_off("cielo-fermo") {
        *waited = 0.0;
        return;
    }
    *waited += time.delta_secs();
    if *waited < SKY_FILTER_SECS {
        return;
    }
    *waited = 0.0;
    for e in &cameras {
        commands
            .entity(e)
            .remove::<one_engine::light::GeneratedEnvironmentMapLight>();
        info!("[SKY] luce del cielo filtrata una volta e tenuta");
    }
}
