//! Collezione degli shader WGSL core del renderer PBR HDR Forward+ di OneEngine:
//! - `SHADOW_WGSL`: proiezione ombre CSM a 4 cascate + atlante ombre luci puntiformi octaedriche
//! - `SKY_CLOUDS_WGSL`: scattering atmosferico fisico Rayleigh/Mie + nubi volumetriche FBM 3D
//! - `PBR_FORWARD_PLUS_WGSL`: Cook-Torrance GGX multi-scatter, IBL dinamico, SSS pelle, sheen stoffa,
//!   capelli anisotropici, cornea, splatting continuo del terreno a 5 strati e bagnato sotto pioggia
//! - `GRASS_INSTANCED_WGSL`: 130.000+ fili d'erba e fiori di campo 3D curvi istanziati su GPU
//! - `WATER_3D_WGSL`: acqua 3D con onde di Gerstner, SSR, rifrazione fondale, Beer-Lambert e caustiche.

pub const COMMON_TYPES_WGSL: &str = r#"
struct FrameUniforms {
    view_proj: mat4x4<f32>,
    view: mat4x4<f32>,
    inv_view_proj: mat4x4<f32>,
    proj: mat4x4<f32>,
    inv_proj: mat4x4<f32>,
    cam_pos_time: vec4<f32>,            // xyz = cam_pos, w = elapsed_secs
    sun_dir_illum: vec4<f32>,           // xyz = dir_verso_sole, w = illuminance_scaled
    sun_color_ambient: vec4<f32>,       // rgb = sun_color, w = ambient_strength
    sky_zenith: vec4<f32>,              // rgb = zenith_linear, w = cloud_coverage
    sky_horizon: vec4<f32>,             // rgb = horizon_linear, w = cloud_density
    ground_bounce: vec4<f32>,           // rgb = ground_bounce_linear, w = cloud_shadow_strength
    fog_color_density: vec4<f32>,       // rgb = fog_color, w = exp_density (negativo = linear mode)
    fog_inscatter: vec4<f32>,           // rgb = sun_inscatter_color, w = exponent
    wind_and_wet: vec4<f32>,            // xy = wind_dir * strength, z = wetness, w = rain_intensity
    player_and_snow: vec4<f32>,         // xyz = player_world_pos, w = snow_cover
    csm_proj0: mat4x4<f32>,
    csm_proj1: mat4x4<f32>,
    csm_proj2: mat4x4<f32>,
    csm_proj3: mat4x4<f32>,
    csm_splits: vec4<f32>,              // distanze far delle 4 cascate
    light_shadow_cfg: vec4<f32>,        // x = num_lights, y = num_csm_cascades, z = contact_shadows, w = screen_aspect
    splat_cfg: vec4<f32>,               // x = splat_enabled, y = inv_world_size, z = screen_w, w = screen_h
};

struct GpuLight {
    pos_range: vec4<f32>,               // xyz = world_pos, w = range
    color_shadow: vec4<f32>,            // rgb = linear_color * intensity, w = shadow_tile_idx (-1 = nessuna)
    dir_spot: vec4<f32>,                // xyz = spot_dir, w = cos_outer (< -1.5 = point light)
    extra: vec4<f32>,                   // x = cos_inner_inv_diff, y = shadow_bias, z = radius, w = pad
};

struct MaterialUniforms {
    base_color: vec4<f32>,
    emissive: vec4<f32>,                // rgb = emissive_linear, w = unlit (1.0 o 0.0)
    pbr_params: vec4<f32>,              // x = roughness, y = metallic, z = reflectance, w = alpha_cutoff (-1 = no mask)
    uv_mat: vec4<f32>,                  // xy = col0, zw = col1
    uv_off_domain: vec4<f32>,           // xy = translation, z = shading_domain, w = custom_kind
    fx_params: vec4<f32>,               // x = subsurface, y = sheen, z = clearcoat, w = anisotropy
    custom_a: vec4<f32>,
    custom_b: vec4<f32>,
};

// Proiezione analitica rapida delle ombre delle nubi volumetriche sul mondo XZ.
fn sample_cloud_shadow(world_pos: vec3<f32>, sun_dir: vec3<f32>, time: f32, wind: vec2<f32>, coverage: f32, strength: f32) -> f32 {
    if (strength <= 0.01 || sun_dir.y <= 0.06) {
        return 1.0;
    }
    let cloud_alt = 260.0;
    let proj_xz = world_pos.xz + (sun_dir.xz / max(sun_dir.y, 0.14)) * (cloud_alt - world_pos.y);
    let p = proj_xz * 0.0042 + wind * (time * 0.018) + vec2<f32>(time * 0.007, -time * 0.004);
    let n1 = sin(p.x * 2.1 + cos(p.y * 1.9)) * 0.5 + 0.5;
    let n2 = sin(p.x * 5.3 - p.y * 4.7 + 1.3) * 0.5 + 0.5;
    let n3 = cos(p.x * 11.1 + p.y * 9.4) * 0.5 + 0.5;
    let fbm = n1 * 0.56 + n2 * 0.29 + n3 * 0.15;
    let thresh = clamp(1.02 - coverage * 0.95, 0.15, 0.92);
    let cl = smoothstep(thresh, thresh + 0.26, fbm);
    return 1.0 - cl * strength * smoothstep(0.06, 0.28, sun_dir.y);
}

// Oscillazione vento GPU per rami, chiome e arbusti (ancorata alle radici/tronco anche in collina).
fn apply_foliage_wind_offset(
    world_pos: vec3<f32>,
    local_y: f32,
    color_a: f32,
    time: f32,
    wind: vec2<f32>,
    amp: f32,
) -> vec3<f32> {
    let sway_w = select(
        clamp(local_y * 0.16, 0.0, 1.0),
        clamp((color_a - 0.5) * 2.0, 0.0, 1.0),
        color_a < 0.995
    );
    let flex = sway_w * amp;
    let phase = dot(world_pos.xz, vec2<f32>(0.37, 0.29)) + time * 2.15;
    let gust = sin(phase) * 0.65 + sin(phase * 2.31 + 1.7) * 0.35;
    let flutter = sin(world_pos.x * 3.9 + world_pos.z * 4.3 + time * 5.4) * 0.032 * flex;
    let wdir = normalize(wind + vec2<f32>(1e-4, 1e-4));
    let wmag = clamp(length(wind), 0.18, 2.5);
    return vec3<f32>(
        wdir.x * gust * 0.14 * flex * wmag + flutter,
        -abs(gust) * 0.025 * flex,
        wdir.y * gust * 0.14 * flex * wmag - flutter
    );
}
"#;

/// Preludio di binding (`@group(0)` + `@group(1)` + `VsIn` + `VsOut`) iniettato automaticamente
/// negli shader `.wgsl` utente (`WgslShader`) che non dichiarano già i propri `@group(1)`.
pub const CUSTOM_WGSL_BINDINGS_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> lights: array<GpuLight>;
@group(0) @binding(2) var<storage, read> skin_matrices: array<mat4x4<f32>>;
@group(0) @binding(3) var csm_shadow_tex: texture_depth_2d;
@group(0) @binding(4) var point_shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_comp_samp: sampler_comparison;
@group(0) @binding(6) var linear_repeat_samp: sampler;
@group(0) @binding(7) var linear_clamp_samp: sampler;
@group(0) @binding(8) var splat_ctrl_tex: texture_2d<f32>;
@group(0) @binding(9) var splat_grass_alb: texture_2d<f32>;
@group(0) @binding(10) var splat_grass_nor: texture_2d<f32>;
@group(0) @binding(11) var splat_dirt_alb: texture_2d<f32>;
@group(0) @binding(12) var splat_dirt_nor: texture_2d<f32>;
@group(0) @binding(13) var splat_sand_alb: texture_2d<f32>;
@group(0) @binding(14) var splat_sand_nor: texture_2d<f32>;
@group(0) @binding(15) var splat_rock_alb: texture_2d<f32>;
@group(0) @binding(16) var splat_rock_nor: texture_2d<f32>;
@group(0) @binding(17) var splat_cobble_alb: texture_2d<f32>;
@group(0) @binding(18) var splat_cobble_nor: texture_2d<f32>;

@group(1) @binding(0) var<uniform> mat: MaterialUniforms;
@group(1) @binding(1) var base_color_tex: texture_2d<f32>;
@group(1) @binding(2) var normal_map_tex: texture_2d<f32>;
@group(1) @binding(3) var mr_tex: texture_2d<f32>;
@group(1) @binding(4) var occlusion_tex: texture_2d<f32>;
@group(1) @binding(5) var emissive_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) joints: vec4<u32>,
    @location(6) weights: vec4<f32>,
    @location(8) m0: vec4<f32>,
    @location(9) m1: vec4<f32>,
    @location(10) m2: vec4<f32>,
    @location(11) m3: vec4<f32>,
    @location(12) inst_meta: vec4<u32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) world_tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) @interpolate(flat) flags: u32,
};
"#;

pub const SHADOW_WGSL: &str = r#"
struct ShadowPassUniforms {
    light_view_proj: mat4x4<f32>,
    light_pos_mode: vec4<f32>, // xyz = light_pos (per point light octaedrica), w = mode (0 = CSM, 1 = Point Oct)
    wind_time: vec4<f32>,      // xy = wind, z = time, w = range
};

@group(0) @binding(0) var<uniform> sh: ShadowPassUniforms;
@group(0) @binding(1) var<storage, read> skin_matrices: array<mat4x4<f32>>;
@group(0) @binding(2) var lin_samp: sampler;

@group(1) @binding(0) var<uniform> mat: MaterialUniforms;
@group(1) @binding(1) var base_color_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) joints: vec4<u32>,
    @location(6) weights: vec4<f32>,
    @location(8) m0: vec4<f32>,
    @location(9) m1: vec4<f32>,
    @location(10) m2: vec4<f32>,
    @location(11) m3: vec4<f32>,
    @location(12) inst_meta: vec4<u32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_shadow(v: VsIn) -> VsOut {
    var world_p: vec3<f32>;
    if (v.inst_meta.x != 4294967295u) {
        let base = v.inst_meta.x;
        let skin =
            skin_matrices[base + v.joints.x] * v.weights.x +
            skin_matrices[base + v.joints.y] * v.weights.y +
            skin_matrices[base + v.joints.z] * v.weights.z +
            skin_matrices[base + v.joints.w] * v.weights.w;
        world_p = (skin * vec4<f32>(v.pos, 1.0)).xyz;
    } else {
        let model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
        world_p = (model * vec4<f32>(v.pos, 1.0)).xyz;
    }

    if ((v.inst_meta.y & 2u) != 0u) {
        world_p += apply_foliage_wind_offset(
            world_p,
            v.pos.y,
            v.color.a,
            sh.wind_time.z,
            sh.wind_time.xy,
            max(mat.custom_a.x, 0.75)
        );
    }

    var out: VsOut;
    out.uv = vec2<f32>(
        mat.uv_mat.x * v.uv.x + mat.uv_mat.z * v.uv.y + mat.uv_off_domain.x,
        mat.uv_mat.y * v.uv.x + mat.uv_mat.w * v.uv.y + mat.uv_off_domain.y
    );

    out.clip_pos = sh.light_view_proj * vec4<f32>(world_p, 1.0);
    return out;
}

@fragment
fn fs_shadow(in: VsOut) {
    if (mat.pbr_params.w >= 0.0) {
        let a = textureSampleLevel(base_color_tex, lin_samp, in.uv, 0.0).a * mat.base_color.a;
        if (a < mat.pbr_params.w) {
            discard;
        }
    }
}
"#;

pub const SKY_CLOUDS_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> frame: FrameUniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_sky(@builtin(vertex_index) vi: u32) -> VsOut {
    var out: VsOut;
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    out.ndc = vec2<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0);
    out.pos = vec4<f32>(out.ndc, 0.99999, 1.0);
    return out;
}

fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.xyx) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn value_noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    return mix(
        mix(hash21(i + vec2<f32>(0.0, 0.0)), hash21(i + vec2<f32>(1.0, 0.0)), u.x),
        mix(hash21(i + vec2<f32>(0.0, 1.0)), hash21(i + vec2<f32>(1.0, 1.0)), u.x),
        u.y
    );
}

fn fbm_clouds(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var sum = 0.0;
    var amp = 0.52;
    let rot = mat2x2<f32>(vec2<f32>(0.8, 0.6), vec2<f32>(-0.6, 0.8));
    for (var i: u32 = 0u; i < 5u; i = i + 1u) {
        sum += value_noise2(p) * amp;
        p = rot * p * 2.07 + vec2<f32>(13.7, 7.3);
        amp *= 0.5;
    }
    return sum;
}

fn henyey_greenstein(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * 3.14159265 * pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5));
}

@fragment
fn fs_sky(in: VsOut) -> @location(0) vec4<f32> {
    let far_w = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
    let near_w = frame.inv_view_proj * vec4<f32>(in.ndc, 0.0, 1.0);
    let ray_dir = normalize(far_w.xyz / far_w.w - near_w.xyz / near_w.w);

    let sun_dir = normalize(frame.sun_dir_illum.xyz);
    let cos_sun = dot(ray_dir, sun_dir);
    let up = clamp(ray_dir.y, -1.0, 1.0);

    // 1. Gradiente atmosferico fisico Rayleigh + Mie multi-scattering.
    let zenith = frame.sky_zenith.rgb;
    let horizon = frame.sky_horizon.rgb;
    let ground_c = frame.ground_bounce.rgb;

    let t_sky = pow(clamp(up, 0.0, 1.0), 0.44);
    var sky = mix(horizon, zenith, t_sky);

    // Bagliore aureola solare di Mie (anisotropia g = 0.76) + alone warm all'alba/tramonto.
    let sun_elev = sun_dir.y;
    let day_factor = smoothstep(-0.12, 0.18, sun_elev);
    let sunset_factor = smoothstep(0.35, 0.02, abs(sun_elev)) * smoothstep(-0.14, 0.04, sun_elev);
    let mie_halo = henyey_greenstein(cos_sun, 0.76) * 0.45 * day_factor;
    let warm_horizon = vec3<f32>(1.0, 0.46, 0.16) * sunset_factor * pow(max(0.0, 1.0 - abs(up) * 2.2), 2.4) * (0.35 + 0.65 * max(0.0, cos_sun));
    sky += frame.sun_color_ambient.rgb * mie_halo + warm_horizon * 0.85;

    // Disco solare fisico morbido.
    let sun_disc = smoothstep(0.99945, 0.99982, cos_sun) * smoothstep(-0.04, 0.02, sun_elev);
    sky += frame.sun_color_ambient.rgb * sun_disc * 18.0;

    // Cielo notturno fotorealistico: doppio campo stellare multi-magnitudine, fascia della Via Lattea
    // e disco lunare 3D con rilievo craterico, oscuramento al bordo e corona atmosferica.
    let night_factor = smoothstep(0.04, -0.16, sun_elev);
    let moon_dir = -sun_dir;
    let cos_moon = dot(ray_dir, moon_dir);
    if (night_factor > 0.01 && up > 0.005) {
        let clear_sky = 1.0 - frame.sky_zenith.w * 0.88;
        let moon_glare = 1.0 - smoothstep(0.94, 0.999, cos_moon) * 0.82;

        // Fascia galattica obliqua della Via Lattea con nubi oscure di polvere interstellare.
        let gal_n = normalize(vec3<f32>(0.48, 0.62, -0.62));
        let gal_lat = abs(dot(ray_dir, gal_n));
        let gal_band = exp(-gal_lat * gal_lat * 18.0);
        let gal_dust = fbm_clouds(ray_dir.xz / (ray_dir.y + 0.45) * 2.4 + vec2<f32>(3.1, 7.4));
        let milky_way = vec3<f32>(0.016, 0.022, 0.038) * gal_band * smoothstep(0.28, 0.78, gal_dust)
            * night_factor * clear_sky * moon_glare * smoothstep(0.04, 0.35, up);
        sky += milky_way;

        // Strato 1: stelle principali luminose con classi spettrali O/B/A/G/K e scintillio atmosferico.
        let star_uv1 = ray_dir.xz / (ray_dir.y + 0.36) * 170.0;
        let cell1 = floor(star_uv1);
        let f1 = fract(star_uv1) - vec2<f32>(0.5);
        let rnd1 = hash21(cell1);
        if (rnd1 > 0.982) {
            let dist1 = length(f1);
            let twinkle = 0.74 + 0.26 * sin(frame.cam_pos_time.w * (1.6 + rnd1 * 2.8) + rnd1 * 43.0);
            let star_b = smoothstep(0.23, 0.018, dist1) * (rnd1 - 0.982) * 58.0 * twinkle;
            let spec_t = fract(rnd1 * 37.0);
            let star_tint = mix(
                mix(vec3<f32>(0.68, 0.80, 1.0), vec3<f32>(0.98, 0.98, 1.0), smoothstep(0.0, 0.5, spec_t)),
                vec3<f32>(1.0, 0.84, 0.66),
                smoothstep(0.55, 1.0, spec_t),
            );
            sky += star_tint * star_b * night_factor * smoothstep(0.02, 0.24, up) * clear_sky * moon_glare;
        }

        // Strato 2: tappeto denso di stelle deboli di fondo (concentrate lungo la Via Lattea).
        let star_uv2 = ray_dir.xz / (ray_dir.y + 0.38) * 390.0 + vec2<f32>(17.3, 29.1);
        let cell2 = floor(star_uv2);
        let f2 = fract(star_uv2) - vec2<f32>(0.5);
        let rnd2 = hash21(cell2);
        let thresh2 = mix(0.976, 0.942, gal_band);
        if (rnd2 > thresh2) {
            let dist2 = length(f2);
            let faint_b = smoothstep(0.26, 0.03, dist2) * ((rnd2 - thresh2) / (1.0 - thresh2)) * 0.42;
            sky += vec3<f32>(0.76, 0.84, 0.98) * faint_b * night_factor * smoothstep(0.03, 0.28, up) * clear_sky * moon_glare;
        }

        let moon_halo = (pow(max(cos_moon, 0.0), 42.0) * 0.13 + pow(max(cos_moon, 0.0), 8.0) * 0.022) * night_factor;
        let moon_disc = smoothstep(0.99944, 0.99978, cos_moon) * smoothstep(-0.02, 0.03, moon_dir.y);
        let limb = sqrt(clamp((cos_moon - 0.99944) / 0.00056, 0.0, 1.0));
        let maria = fbm_clouds(ray_dir.xy * 65.0 + ray_dir.z * 48.0);
        let crater_n = value_noise2(ray_dir.xy * 240.0 + ray_dir.z * 170.0);
        let moon_surf = vec3<f32>(0.76, 0.83, 0.95)
            * (0.58 + 0.34 * smoothstep(0.32, 0.68, maria) + 0.22 * crater_n)
            * (0.55 + 0.55 * limb);
        sky += vec3<f32>(0.38, 0.50, 0.78) * moon_halo + moon_surf * moon_disc * 4.2 * night_factor;
    }

    // 2. Strato di nubi volumetriche 3D raymarched sopra la volta (cumuli + silver-lining solare e lunare).
    let coverage = frame.sky_zenith.w;
    let density_mul = frame.sky_horizon.w;
    if (up > 0.012 && coverage > 0.03) {
        let time = frame.cam_pos_time.w;
        let wind = frame.wind_and_wet.xy;
        let base_alt = 250.0;
        let thickness = 115.0;

        var transmittance = 1.0;
        var cloud_light = vec3<f32>(0.0);
        let steps = 8u;
        let t_start = (base_alt - frame.cam_pos_time.y) / max(up, 0.045);
        let t_end = (base_alt + thickness - frame.cam_pos_time.y) / max(up, 0.045);
        let dt = min((t_end - t_start) / f32(steps), 90.0);

        // Colore illuminazione diretta e ambientale della nube (con silver-lining lunare di notte).
        let moon_rim = henyey_greenstein(cos_moon, 0.58) * max(moon_dir.y, 0.0) * 0.26;
        let cloud_sun_col = mix(
            vec3<f32>(0.05, 0.08, 0.15) + vec3<f32>(0.32, 0.42, 0.68) * moon_rim,
            frame.sun_color_ambient.rgb * 1.45 + warm_horizon * 0.7,
            day_factor
        );
        let cloud_amb_col = mix(zenith * 0.55 + horizon * 0.55, vec3<f32>(0.018, 0.028, 0.055), night_factor * 0.78);
        let active_cos = select(cos_sun, cos_moon, night_factor > 0.6);
        let phase = 0.55 + 2.2 * henyey_greenstein(active_cos, 0.62) + 0.8 * henyey_greenstein(active_cos, -0.25);

        for (var s: u32 = 0u; s < steps; s = s + 1u) {
            if (transmittance < 0.03) {
                break;
            }
            let h_frac = (f32(s) + 0.5) / f32(steps);
            let t_ray = t_start + dt * (f32(s) + 0.5);
            let sample_p = frame.cam_pos_time.xyz + ray_dir * t_ray;
            let uv_c = sample_p.xz * 0.0022 + wind * (time * 0.015) + vec2<f32>(time * 0.005, -time * 0.003);

            let shape = fbm_clouds(uv_c);
            let detail = value_noise2(uv_c * 5.7 + vec2<f32>(time * 0.03, 0.0)) * 0.22;
            // Profilo verticale a cumulo: base piatta arrotondata, cima soffice.
            let h_profile = smoothstep(0.0, 0.22, h_frac) * smoothstep(1.0, 0.45, h_frac);
            let thresh = clamp(1.0 - coverage * 0.88, 0.16, 0.90);
            let raw_d = smoothstep(thresh, thresh + 0.30, (shape - detail * 0.35) * (0.72 + 0.45 * h_profile));

            if (raw_d > 0.005) {
                let d_step = raw_d * density_mul * 0.42;
                // Auto-ombra interna lungo la direzione del sole (Beer-Powder).
                let sun_uv = uv_c + sun_dir.xz * 0.09;
                let occ = clamp(fbm_clouds(sun_uv) - thresh, 0.0, 0.65);
                let sun_trans = exp(-occ * 3.2) * (1.0 - exp(-raw_d * 2.6) * 0.45);
                let lit = cloud_amb_col * (0.55 + 0.45 * h_frac) + cloud_sun_col * sun_trans * phase;

                let step_trans = exp(-d_step);
                cloud_light += transmittance * (1.0 - step_trans) * lit;
                transmittance *= step_trans;
            }
        }

        // Dissolvenza atmosferica delle nubi lontane all'orizzonte.
        let horizon_fade = smoothstep(0.012, 0.14, up);
        sky = mix(sky, sky * transmittance + cloud_light, horizon_fade);
    }

    if (up < 0.0) {
        // Continuità C¹ attraverso `up = 0.0`: conserva alone solare di Mie e tramonto sulla linea
        // dell'orizzonte senza alcuno scalino di luminanza sotto il pelo dell'acqua.
        sky = mix(sky, ground_c, smoothstep(0.0, -0.28, up));
    }

    return vec4<f32>(max(sky, vec3<f32>(0.0)), 1.0);
}
"#;

pub const PBR_FORWARD_PLUS_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> lights: array<GpuLight>;
@group(0) @binding(2) var<storage, read> skin_matrices: array<mat4x4<f32>>;
@group(0) @binding(3) var csm_shadow_tex: texture_depth_2d;
@group(0) @binding(4) var point_shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_comp_samp: sampler_comparison;
@group(0) @binding(6) var linear_repeat_samp: sampler;
@group(0) @binding(7) var linear_clamp_samp: sampler;
@group(0) @binding(8) var splat_ctrl_tex: texture_2d<f32>;
@group(0) @binding(9) var splat_grass_alb: texture_2d<f32>;
@group(0) @binding(10) var splat_grass_nor: texture_2d<f32>;
@group(0) @binding(11) var splat_dirt_alb: texture_2d<f32>;
@group(0) @binding(12) var splat_dirt_nor: texture_2d<f32>;
@group(0) @binding(13) var splat_sand_alb: texture_2d<f32>;
@group(0) @binding(14) var splat_sand_nor: texture_2d<f32>;
@group(0) @binding(15) var splat_rock_alb: texture_2d<f32>;
@group(0) @binding(16) var splat_rock_nor: texture_2d<f32>;
@group(0) @binding(17) var splat_cobble_alb: texture_2d<f32>;
@group(0) @binding(18) var splat_cobble_nor: texture_2d<f32>;

@group(1) @binding(0) var<uniform> mat: MaterialUniforms;
@group(1) @binding(1) var base_color_tex: texture_2d<f32>;
@group(1) @binding(2) var normal_map_tex: texture_2d<f32>;
@group(1) @binding(3) var mr_tex: texture_2d<f32>;
@group(1) @binding(4) var occlusion_tex: texture_2d<f32>;
@group(1) @binding(5) var emissive_tex: texture_2d<f32>;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) joints: vec4<u32>,
    @location(6) weights: vec4<f32>,
    @location(8) m0: vec4<f32>,
    @location(9) m1: vec4<f32>,
    @location(10) m2: vec4<f32>,
    @location(11) m3: vec4<f32>,
    @location(12) inst_meta: vec4<u32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) world_tangent: vec4<f32>,
    @location(3) uv: vec2<f32>,
    @location(4) color: vec4<f32>,
    @location(5) @interpolate(flat) flags: u32,
};

const PI: f32 = 3.14159265359;

@vertex
fn vs_pbr(v: VsIn) -> VsOut {
    var world_p: vec3<f32>;
    var world_n: vec3<f32>;
    var world_t: vec3<f32>;

    if (v.inst_meta.x != 4294967295u) {
        let base = v.inst_meta.x;
        let skin =
            skin_matrices[base + v.joints.x] * v.weights.x +
            skin_matrices[base + v.joints.y] * v.weights.y +
            skin_matrices[base + v.joints.z] * v.weights.z +
            skin_matrices[base + v.joints.w] * v.weights.w;
        world_p = (skin * vec4<f32>(v.pos, 1.0)).xyz;
        let nmat = mat3x3<f32>(skin[0].xyz, skin[1].xyz, skin[2].xyz);
        world_n = normalize(nmat * v.normal);
        world_t = normalize(nmat * v.tangent.xyz);
    } else {
        let model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
        world_p = (model * vec4<f32>(v.pos, 1.0)).xyz;
        let c0 = v.m0.xyz;
        let c1 = v.m1.xyz;
        let c2 = v.m2.xyz;
        let inv_s0 = 1.0 / max(dot(c0, c0), 1e-8);
        let inv_s1 = 1.0 / max(dot(c1, c1), 1e-8);
        let inv_s2 = 1.0 / max(dot(c2, c2), 1e-8);
        let nmat = mat3x3<f32>(c0 * inv_s0, c1 * inv_s1, c2 * inv_s2);
        world_n = normalize(nmat * v.normal);
        world_t = normalize(nmat * v.tangent.xyz);
    }

    if ((v.inst_meta.y & 2u) != 0u) {
        world_p += apply_foliage_wind_offset(
            world_p,
            v.pos.y,
            v.color.a,
            frame.cam_pos_time.w,
            frame.wind_and_wet.xy,
            max(mat.custom_a.x, 0.75)
        );
    }

    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world_p, 1.0);
    out.world_pos = world_p;
    out.world_normal = world_n;
    out.world_tangent = vec4<f32>(world_t, v.tangent.w);
    out.uv = vec2<f32>(
        mat.uv_mat.x * v.uv.x + mat.uv_mat.z * v.uv.y + mat.uv_off_domain.x,
        mat.uv_mat.y * v.uv.x + mat.uv_mat.w * v.uv.y + mat.uv_off_domain.y
    );
    out.color = v.color;
    out.flags = v.inst_meta.y;
    return out;
}

// --- Campionamento ombre CSM 4-cascate con disco di Vogel a 16 campioni ruotati ---
fn sample_csm_shadow(world_pos: vec3<f32>, n: vec3<f32>, view_dist: f32, screen_px: vec2<f32>) -> f32 {
    let num_cascades = u32(frame.light_shadow_cfg.y);
    if (num_cascades == 0u || view_dist > frame.csm_splits.w) {
        return 1.0;
    }

    var cascade = 0u;
    if (view_dist > frame.csm_splits.x && num_cascades > 1u) { cascade = 1u; }
    if (view_dist > frame.csm_splits.y && num_cascades > 2u) { cascade = 2u; }
    if (view_dist > frame.csm_splits.z && num_cascades > 3u) { cascade = 3u; }

    let normal_bias_scale = 0.022 * (1.0 + f32(cascade) * 1.45);
    let sun_dir = normalize(frame.sun_dir_illum.xyz);
    let cos_nl = clamp(dot(n, sun_dir), 0.0, 1.0);
    let biased_pos = world_pos + n * (normal_bias_scale * (1.35 - 0.85 * cos_nl));

    var light_clip: vec4<f32>;
    var quad_offset: vec2<f32>;
    if (cascade == 0u) {
        light_clip = frame.csm_proj0 * vec4<f32>(biased_pos, 1.0);
        quad_offset = vec2<f32>(0.0, 0.0);
    } else if (cascade == 1u) {
        light_clip = frame.csm_proj1 * vec4<f32>(biased_pos, 1.0);
        quad_offset = vec2<f32>(0.5, 0.0);
    } else if (cascade == 2u) {
        light_clip = frame.csm_proj2 * vec4<f32>(biased_pos, 1.0);
        quad_offset = vec2<f32>(0.0, 0.5);
    } else {
        light_clip = frame.csm_proj3 * vec4<f32>(biased_pos, 1.0);
        quad_offset = vec2<f32>(0.5, 0.5);
    }

    let ndc = light_clip.xyz / max(light_clip.w, 1e-5);
    let local_uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    if (local_uv.x < 0.004 || local_uv.x > 0.996 || local_uv.y < 0.004 || local_uv.y > 0.996 || ndc.z < 0.0 || ndc.z > 1.0) {
        return 1.0;
    }

    let atlas_uv = quad_offset + local_uv * 0.5;
    let depth_ref = ndc.z - (0.00055 + 0.00045 * f32(cascade));

    // Spirale di Vogel a 12 campioni con rotazione Interleaved Gradient Noise per penombra vellutata.
    let angle = fract(52.9829189 * fract(dot(screen_px, vec2<f32>(0.06711056, 0.00583715)))) * 6.2831853;
    let filter_r = (1.65 / 4096.0) * (1.0 + 0.35 * f32(cascade));

    var sum = 0.0;
    for (var i: u32 = 0u; i < 12u; i = i + 1u) {
        let r = sqrt((f32(i) + 0.5) / 12.0) * filter_r;
        let theta = f32(i) * 2.3999632 + angle;
        let off = vec2<f32>(cos(theta), sin(theta)) * r;
        let suv = clamp(atlas_uv + off, quad_offset + vec2<f32>(0.001), quad_offset + vec2<f32>(0.499));
        sum += textureSampleCompareLevel(csm_shadow_tex, shadow_comp_samp, suv, depth_ref);
    }
    let raw_shadow = sum / 12.0;
    // Sfumatura morbida al bordo dell'ultima cascata.
    let fade = smoothstep(frame.csm_splits.w, frame.csm_splits.w * 0.85, view_dist);
    return mix(1.0, raw_shadow, fade);
}

fn sample_point_light_shadow(world_pos: vec3<f32>, light_pos: vec3<f32>, range: f32, light_idx: i32, bias: f32) -> f32 {
    if (light_idx < 0 || light_idx >= 10) {
        return 1.0;
    }
    let rel = world_pos - light_pos;
    let ar = abs(rel);
    var face: i32 = 0;
    var view_xy = vec2<f32>(0.0);
    var cam_z = 0.1;

    if (ar.x >= ar.y && ar.x >= ar.z) {
        cam_z = ar.x;
        if (rel.x >= 0.0) {
            face = 0;
            view_xy = vec2<f32>(rel.z, rel.y);
        } else {
            face = 1;
            view_xy = vec2<f32>(-rel.z, rel.y);
        }
    } else if (ar.y >= ar.x && ar.y >= ar.z) {
        cam_z = ar.y;
        if (rel.y >= 0.0) {
            face = 2;
            view_xy = vec2<f32>(rel.x, rel.z);
        } else {
            face = 3;
            view_xy = vec2<f32>(rel.x, -rel.z);
        }
    } else {
        cam_z = ar.z;
        if (rel.z >= 0.0) {
            face = 4;
            view_xy = vec2<f32>(-rel.x, rel.y);
        } else {
            face = 5;
            view_xy = vec2<f32>(rel.x, rel.y);
        }
    }

    if (cam_z <= 0.09) {
        return 1.0;
    }
    let ndc_xy = view_xy / cam_z;
    let pad = 1.5 / 256.0;
    let tile_uv = clamp(vec2<f32>(ndc_xy.x * 0.5 + 0.5, 0.5 - ndc_xy.y * 0.5), vec2<f32>(pad), vec2<f32>(1.0 - pad));
    let slot = light_idx * 6 + face;
    let tx = f32(slot & 7) * 0.125;
    let ty = f32(slot >> 3) * 0.125;
    let atlas_uv = vec2<f32>(tx, ty) + tile_uv * 0.125;

    let near = 0.08;
    let far = max(range, 0.5);
    let biased_z = max(cam_z - max(bias, 0.035), near + 0.002);
    let z_ref = clamp((far / (far - near)) * (1.0 - near / biased_z), 0.0, 0.9998);

    let r = 0.95 / 2048.0;
    var acc = 0.0;
    acc += textureSampleCompareLevel(point_shadow_tex, shadow_comp_samp, atlas_uv + vec2<f32>(-r, -r), z_ref);
    acc += textureSampleCompareLevel(point_shadow_tex, shadow_comp_samp, atlas_uv + vec2<f32>( r, -r), z_ref);
    acc += textureSampleCompareLevel(point_shadow_tex, shadow_comp_samp, atlas_uv + vec2<f32>(-r,  r), z_ref);
    acc += textureSampleCompareLevel(point_shadow_tex, shadow_comp_samp, atlas_uv + vec2<f32>( r,  r), z_ref);
    return acc * 0.25;
}

// --- Funzioni Microfacet BRDF Fisiche (GGX + Smith + Fresnel Schlick + Charlie Sheen + SSS) ---
fn d_ggx(noh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = (noh * a2 - noh) * noh + 1.0;
    return a2 / max(PI * d * d, 1e-6);
}

fn v_smith_ggx_correlated(nov: f32, nol: f32, a: f32) -> f32 {
    let a2 = a * a;
    let gv = nol * sqrt(nov * nov * (1.0 - a2) + a2);
    let gl = nov * sqrt(nol * nol * (1.0 - a2) + a2);
    return 0.5 / max(gv + gl, 1e-5);
}

fn f_schlick(u: f32, f0: vec3<f32>) -> vec3<f32> {
    let f = pow(clamp(1.0 - u, 0.0, 1.0), 5.0);
    return f0 + (vec3<f32>(1.0) - f0) * f;
}

// Micro-fibre di velluto/stoffa (Charlie sheen distribution).
fn d_charlie(roughness: f32, noh: f32) -> f32 {
    let inv_r = 1.0 / max(roughness, 0.06);
    let cos2h = noh * noh;
    let sin2h = max(1.0 - cos2h, 0.0078125);
    return (2.0 + inv_r) * pow(sin2h, inv_r * 0.5) / (2.0 * PI);
}

// Pre-Integrated Skin Subsurface Scattering (curvatura + bleed epidermico caldo + traslucenza controluce).
fn skin_sss_diffuse(n: vec3<f32>, l: vec3<f32>, v: vec3<f32>, sss: f32) -> vec3<f32> {
    let ndl = dot(n, l);
    let wrap_r = clamp((ndl + 0.52 * sss) / (1.0 + 0.52 * sss), 0.0, 1.0);
    let wrap_g = clamp((ndl + 0.24 * sss) / (1.0 + 0.24 * sss), 0.0, 1.0);
    let wrap_b = clamp((ndl + 0.11 * sss) / (1.0 + 0.11 * sss), 0.0, 1.0);
    let scatter_ring = exp(-abs(ndl + 0.06) * 4.0) * sss * 0.26;
    let back_trans = pow(clamp(dot(v, -l), 0.0, 1.0), 3.0) * clamp(0.45 - ndl, 0.0, 1.0) * sss * 0.34;
    return (vec3<f32>(
        wrap_r + scatter_ring + back_trans,
        wrap_g + scatter_ring * 0.34 + back_trans * 0.22,
        wrap_b + scatter_ring * 0.12 + back_trans * 0.08
    )) / PI;
}

// Anti-tiling stocastico a doppia scala per eliminare ripetizioni visibili su prati, strade e rocce.
fn sample_macro_detiled(tex: texture_2d<f32>, uv: vec2<f32>, world_xz: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
    let near_s = textureSampleGrad(tex, linear_repeat_samp, uv, dx, dy);
    let rot_uv = vec2<f32>(uv.x * 0.27 - uv.y * 0.19, uv.x * 0.19 + uv.y * 0.27) + vec2<f32>(0.37, 0.71);
    let far_s = textureSampleGrad(tex, linear_repeat_samp, rot_uv, dx * 0.33, dy * 0.33);
    let macro_w = clamp(sin(world_xz.x * 0.075 + cos(world_xz.y * 0.068)) * 0.35 + 0.35, 0.12, 0.55);
    return mix(near_s, far_s, macro_w);
}

// Splatting continuo height-blended a 5 biomi + pareti rocciose triplanari per il terreno.
fn evaluate_terrain_splat(
    world_pos: vec3<f32>,
    geom_n: vec3<f32>,
    pos_dx: vec3<f32>,
    pos_dy: vec3<f32>,
    out_albedo: ptr<function, vec3<f32>>,
    out_normal: ptr<function, vec3<f32>>,
    out_roughness: ptr<function, f32>,
    out_ao: ptr<function, f32>,
) {
    let inv_sz = frame.splat_cfg.y;
    let ctrl_uv = clamp(world_pos.xz * inv_sz + vec2<f32>(0.5), vec2<f32>(0.001), vec2<f32>(0.999));
    // ctrl: R = sabbia/spiaggia, G = sentiero/terra, B = roccia/letto ruscello, A = selciato paese.
    let ctrl = textureSampleLevel(splat_ctrl_tex, linear_clamp_samp, ctrl_uv, 0.0);

    let slope = 1.0 - clamp(geom_n.y, 0.0, 1.0);
    let cliff_mask = smoothstep(0.28, 0.56, slope);

    let uv_grass = world_pos.xz * (1.0 / 3.2);
    let uv_dirt  = world_pos.xz * (1.0 / 2.8);
    let uv_sand  = world_pos.xz * (1.0 / 3.4);
    let uv_rock  = world_pos.xz * (1.0 / 4.6);
    let uv_cob   = world_pos.xz * (1.0 / 2.3);
    let xz_dx = pos_dx.xz;
    let xz_dy = pos_dy.xz;

    let c_grass = sample_macro_detiled(splat_grass_alb, uv_grass, world_pos.xz, xz_dx / 3.2, xz_dy / 3.2).rgb;
    let c_dirt  = sample_macro_detiled(splat_dirt_alb,  uv_dirt,  world_pos.xz, xz_dx / 2.8, xz_dy / 2.8).rgb;
    let c_sand  = sample_macro_detiled(splat_sand_alb,  uv_sand,  world_pos.xz, xz_dx / 3.4, xz_dy / 3.4).rgb;
    let c_cob   = textureSampleGrad(splat_cobble_alb, linear_repeat_samp, uv_cob, xz_dx / 2.3, xz_dy / 2.3).rgb;

    // Proiezione triplanare completa (albedo + normal map UDN) sulle scogliere e sui versanti
    // rocciosi, così le fessure geologiche non si stirano mai in verticale e hanno vero rilievo 3D!
    let tri_w = pow(abs(geom_n), vec3<f32>(4.0));
    let tri_sum = max(tri_w.x + tri_w.y + tri_w.z, 1e-4);
    let rock_xy = textureSampleGrad(splat_rock_alb, linear_repeat_samp, world_pos.xy * 0.20, pos_dx.xy * 0.20, pos_dy.xy * 0.20).rgb;
    let rock_zy = textureSampleGrad(splat_rock_alb, linear_repeat_samp, world_pos.zy * 0.20, pos_dx.zy * 0.20, pos_dy.zy * 0.20).rgb;
    let rock_xz = sample_macro_detiled(splat_rock_alb, uv_rock, world_pos.xz, xz_dx / 4.6, xz_dy / 4.6).rgb;
    // Stratificazione geologica naturale obliqua centrata su `1.0` così la roccia conserva il suo
    // vero colore grigio calcareo/granitico luminoso alla luce del sole senza mai annerirsi!
    let dip = world_pos.y * 1.85 + world_pos.x * 0.22 - world_pos.z * 0.16 + sin(world_pos.x * 0.11 + world_pos.z * 0.09) * 1.6;
    let strata = 0.94 + 0.12 * (sin(dip) * 0.65 + cos(dip * 2.3) * 0.35);
    let c_rock = ((rock_zy * tri_w.x + rock_xz * tri_w.y + rock_xy * tri_w.z) / tri_sum) * strata;

    let n_grass = textureSampleGrad(splat_grass_nor, linear_repeat_samp, uv_grass, xz_dx / 3.2, xz_dy / 3.2).xyz * 2.0 - 1.0;
    let n_dirt  = textureSampleGrad(splat_dirt_nor,  linear_repeat_samp, uv_dirt,  xz_dx / 2.8, xz_dy / 2.8).xyz * 2.0 - 1.0;
    let n_sand  = textureSampleGrad(splat_sand_nor,  linear_repeat_samp, uv_sand,  xz_dx / 3.4, xz_dy / 3.4).xyz * 2.0 - 1.0;
    let n_rock_xz = textureSampleGrad(splat_rock_nor, linear_repeat_samp, uv_rock, xz_dx / 4.6, xz_dy / 4.6).xyz * 2.0 - 1.0;
    let n_rock_xy = textureSampleGrad(splat_rock_nor, linear_repeat_samp, world_pos.xy * 0.20, pos_dx.xy * 0.20, pos_dy.xy * 0.20).xyz * 2.0 - 1.0;
    let n_rock_zy = textureSampleGrad(splat_rock_nor, linear_repeat_samp, world_pos.zy * 0.20, pos_dx.zy * 0.20, pos_dy.zy * 0.20).xyz * 2.0 - 1.0;
    let n_cob   = textureSampleGrad(splat_cobble_nor,linear_repeat_samp, uv_cob,   xz_dx / 2.3, xz_dy / 2.3).xyz * 2.0 - 1.0;

    // Height-blending nitido basato sulla luminanza/micro-altezza di ciascun materiale + detrito di
    // falda (`talus_scree`) dove i versanti rocciosi grigi incontrano il prato!
    let talus_noise = sin(world_pos.x * 1.45 + cos(world_pos.z * 1.37)) * 0.5 + 0.5;
    let talus_scree = smoothstep(0.17, 0.32, slope) * (1.0 - cliff_mask) * smoothstep(0.42, 0.86, talus_noise) * 0.72;
    let w_sand = ctrl.r;
    let w_dirt = ctrl.g;
    let w_rock = max(ctrl.b, max(cliff_mask, talus_scree));
    let w_cob  = ctrl.a;
    let w_grass = max(0.0, 1.0 - max(max(w_sand, w_dirt), max(w_rock, w_cob)));

    let h_grass = w_grass
        + dot(c_grass, vec3<f32>(0.33)) * 0.20
        + (sin(world_pos.x * 5.8 + cos(world_pos.z * 6.2)) * 0.5 + 0.5) * 0.10;
    let h_sand  = w_sand  + dot(c_sand,  vec3<f32>(0.33)) * 0.16;
    let h_dirt  = w_dirt  + dot(c_dirt,  vec3<f32>(0.33)) * 0.26;
    let h_rock  = w_rock  + dot(c_rock,  vec3<f32>(0.33)) * 0.32;
    let h_cob   = w_cob   + dot(c_cob,   vec3<f32>(0.33)) * 0.38;

    // Finestra di transizione stretta (`0.088`) così ciottoli, selciato, pietrisco e zolle d'erba
    // s'incastrano in modo netto e fotografico lungo i bordi di strade e sentieri.
    let blend_win = mix(0.088, 0.125, clamp(w_sand, 0.0, 1.0));
    let max_h = max(h_grass, max(max(h_sand, h_dirt), max(h_rock, h_cob))) - blend_win;
    var b_grass = max(h_grass - max_h, 0.0);
    var b_sand  = max(h_sand  - max_h, 0.0);
    var b_dirt  = max(h_dirt  - max_h, 0.0);
    var b_rock  = max(h_rock  - max_h, 0.0);
    var b_cob   = max(h_cob   - max_h, 0.0);
    let b_tot = max(b_grass + b_sand + b_dirt + b_rock + b_cob, 1e-4);
    b_grass /= b_tot;
    b_sand  /= b_tot;
    b_dirt  /= b_tot;
    b_rock  /= b_tot;
    b_cob   /= b_tot;

    // Variazione botanica macro sul prato armonizzata cromaticamente con i 262.144 fili d'erba 3D
    // (riflettanza clorofilliana fisica ~14..21% lineare: manto erboso continuo di giorno, mai
    // fosforescente sotto torce o sfera magica di notte!).
    let meadow_var = sin(world_pos.x * 0.09 + cos(world_pos.z * 0.11)) * 0.5 + 0.5;
    let rich_grass = c_grass * mat.base_color.rgb * mix(vec3<f32>(0.68, 0.78, 0.56), vec3<f32>(0.88, 0.85, 0.63), meadow_var);

    // Bagnato fisico della battigia marina a due fasce attorno a SEA_LEVEL (-1.0 m):
    // 1) velo speculare saturo nella zona lavata dalle onde (-1.05..-0.68 m),
    // 2) fascia umida capillare più scura fino a -0.40 m dove le creste più alte si ritirano.
    let swash_contour = sin(world_pos.x * 0.28 + world_pos.z * 0.24) * 0.045;
    let shore_film = smoothstep(-0.66 + swash_contour, -0.98 + swash_contour, world_pos.y) * b_sand;
    let shore_damp = smoothstep(-0.38 + swash_contour, -0.74 + swash_contour, world_pos.y) * b_sand;
    var alb = rich_grass * b_grass + c_sand * b_sand + c_dirt * b_dirt + c_rock * b_rock + c_cob * b_cob;
    alb *= mix(1.0, 0.72, shore_damp);
    alb *= mix(1.0, 0.68, shore_film);

    let ts_raw = n_grass * b_grass + n_sand * b_sand + n_dirt * b_dirt + n_cob * b_cob;
    // Evita `normalize(vec3(0.0)) -> NaN` quando `b_rock == 1.0` (che tramite `mix(NaN, wn_rock, 1.0)`
    // rendeva nere `#000000` tutte le pareti e scogliere di pura roccia!).
    let ts_n = normalize(ts_raw + vec3<f32>(0.0, 0.0, max(1e-3, b_rock)));
    let ref_axis = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(geom_n.z) > 0.9);
    let t_vec = normalize(cross(ref_axis, geom_n));
    let b_vec = cross(geom_n, t_vec);
    let wn_planar = normalize(t_vec * ts_n.x + b_vec * ts_n.y + geom_n * max(ts_n.z, 0.25));

    // Fusione triplanare UDN in spazio mondo per le pareti rocciose ripide (rilievo 3D netto a 360°!).
    let wn_x = vec3<f32>(geom_n.x, geom_n.y + n_rock_zy.y * 1.28, geom_n.z + n_rock_zy.x * 1.28);
    let wn_y = vec3<f32>(geom_n.x + n_rock_xz.x * 1.28, geom_n.y, geom_n.z + n_rock_xz.y * 1.28);
    let wn_z = vec3<f32>(geom_n.x + n_rock_xy.x * 1.28, geom_n.y + n_rock_xy.y * 1.28, geom_n.z);
    let wn_rock = normalize((wn_x * tri_w.x + wn_y * tri_w.y + wn_z * tri_w.z) / tri_sum);
    let wn = select(normalize(mix(wn_planar, wn_rock, b_rock)), wn_rock, b_rock > 0.999);

    var rough = 0.88 * b_grass + 0.78 * b_sand + 0.84 * b_dirt + 0.74 * b_rock + 0.66 * b_cob;
    rough = mix(rough, 0.36, shore_damp);
    rough = mix(rough, 0.09, shore_film);

    // Copertura nevosa invernale sulle superfici rivolte in alto sopra il livello del mare.
    let snow = frame.player_and_snow.w * smoothstep(0.45, 0.82, wn.y) * smoothstep(-0.75, 0.15, world_pos.y);
    alb = mix(alb, vec3<f32>(0.88, 0.91, 0.96), snow * 0.88);
    rough = mix(rough, 0.62, snow);

    *out_albedo = alb;
    *out_normal = wn;
    *out_roughness = rough;
    let rock_crevice_ao = clamp(0.72 + 0.36 * dot(c_rock, vec3<f32>(0.333)), 0.74, 1.0);
    let base_ao = clamp(0.76 + 0.24 * dot(alb, vec3<f32>(0.33)), 0.58, 1.0);
    *out_ao = mix(base_ao, rock_crevice_ao, b_rock);
}

@fragment
fn fs_pbr(in: VsOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let uv_dx = dpdx(in.uv);
    let uv_dy = dpdy(in.uv);
    let pos_dx = dpdx(in.world_pos);
    let pos_dy = dpdy(in.world_pos);
    let custom_kind = u32(mat.uv_off_domain.w + 0.5);

    // Cielo procedurale su SkyDome mesh custom se presente: lascia brillare direttamente o scarta a favore di SKY_CLOUDS_WGSL.
    if (custom_kind == 5u) {
        discard;
    }

    // Dischi di sole e luna (`DistanceFade::horizon`, custom_kind == 1, custom_a.w == 1): spariscono sotto l'orizzonte marino.
    if (custom_kind == 1u && mat.custom_a.w > 0.5 && mat.custom_a.w < 1.5 && in.world_pos.y < mat.custom_a.x) {
        discard;
    }

    var geom_n = normalize(in.world_normal);
    if (!is_front) {
        geom_n = -geom_n;
    }

    let v = normalize(frame.cam_pos_time.xyz - in.world_pos);
    let view_dist = distance(frame.cam_pos_time.xyz, in.world_pos);
    let domain_id = u32(mat.uv_off_domain.z + 0.5);

    let t_len = dot(in.world_tangent.xyz, in.world_tangent.xyz);
    let ortho_t = in.world_tangent.xyz - geom_n * dot(geom_n, in.world_tangent.xyz);
    let ortho_len2 = dot(ortho_t, ortho_t);
    var basis_t = vec3<f32>(1.0, 0.0, 0.0);
    var basis_b = vec3<f32>(0.0, 0.0, 1.0);
    let has_tangent = t_len > 0.1 && ortho_len2 > 1e-4;
    if (has_tangent) {
        basis_t = ortho_t * inverseSqrt(ortho_len2);
        basis_b = cross(geom_n, basis_t) * in.world_tangent.w;
    }

    // Parallax Occlusion Mapping (POM) metrico a 4 passi sulle superfici PBR ruvide del mondo
    // (murature in pietra, scogliere, massi, coppi, ardesia, tavolati, cortecce) entro 14.5 m:
    // usa il campo di rilievo/cavità in `occlusion_tex.r` calibrato in metri reali tramite `dpdx`,
    // dando vero spessore 3D e parallasse prospettica a pietre, fughe e tegole!
    var uv_p = in.uv;
    var pom_depth_uv = 0.0;
    var pom_fade = 0.0;
    let can_pom = domain_id == 0u
        && custom_kind == 0u
        && has_tangent
        && mat.pbr_params.w < 0.0
        && mat.base_color.a > 0.95
        && mat.emissive.w < 0.5
        && mat.pbr_params.x > 0.30
        && view_dist < 14.5;
    if (can_pom) {
        pom_fade = 1.0 - smoothstep(5.5, 14.5, view_dist);
        let px_world = max(length(pos_dx), 1e-4);
        let uv_per_m = clamp(length(uv_dx) / px_world, 0.14, 0.78);
        // Profondità fisica reale ~2.5 cm sulle superfici ruvide, ridotta a angoli ultra-radenti per stabilità.
        let vz = max(dot(v, geom_n), 0.30);
        pom_depth_uv = 0.025 * uv_per_m * pom_fade;
        let max_delta = clamp(
            -vec2<f32>(dot(v, basis_t), dot(v, basis_b)) / vz * pom_depth_uv,
            vec2<f32>(-0.016),
            vec2<f32>(0.016),
        );
        let step_uv = max_delta * 0.25;
        var cur_uv = in.uv;
        var cur_layer = 0.0;
        var prev_uv = cur_uv;
        var prev_diff = 0.0;
        for (var ps: u32 = 0u; ps < 4u; ps = ps + 1u) {
            let h_s = textureSampleGrad(occlusion_tex, linear_repeat_samp, cur_uv, uv_dx, uv_dy).r;
            let depth_s = clamp((1.0 - h_s) * 1.28, 0.0, 1.0);
            let diff = depth_s - cur_layer;
            if (diff <= 0.0) {
                let denom = max(prev_diff - diff, 1e-4);
                cur_uv = mix(prev_uv, cur_uv, clamp(prev_diff / denom, 0.0, 1.0));
                break;
            }
            prev_uv = cur_uv;
            prev_diff = diff;
            cur_uv += step_uv;
            cur_layer += 0.25;
        }
        uv_p = cur_uv;
    }

    let tex_color = textureSampleGrad(base_color_tex, linear_repeat_samp, uv_p, uv_dx, uv_dy);
    var base_rgba = tex_color * mat.base_color * in.color;
    // Per il fogliame mosso dal vento (`flags & 2u`), `in.color.a` trasporta il peso di oscillazione `0.5..0.99`.
    if ((in.flags & 2u) != 0u) {
        base_rgba.a = tex_color.a * mat.base_color.a;
    }

    if (mat.pbr_params.w >= 0.0 && base_rgba.a < mat.pbr_params.w) {
        discard;
    }

    // Fumo volumetrico morbido (CustomShaderKind::VolumetricSmoke == 4).
    if (custom_kind == 4u) {
        let freq = max(mat.custom_b.x, 1.0);
        let p = in.world_pos * freq + vec3<f32>(0.0, -frame.cam_pos_time.w * 0.85, frame.cam_pos_time.w * 0.25);
        let fbm = (sin(p.x * 2.3 + cos(p.z * 2.1)) * 0.5 + 0.5) * 0.6
                + (cos(p.y * 4.1 - p.x * 3.7) * 0.5 + 0.5) * 0.4;
        let rim = pow(clamp(abs(dot(normalize(in.world_normal), v)), 0.0, 1.0), max(mat.custom_b.y, 1.2));
        let alpha = clamp(base_rgba.a * rim * (0.55 + 0.65 * fbm), 0.0, 0.92);
        let sky_l = mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, 0.45) * frame.sun_color_ambient.w;
        let sun_l = frame.sun_color_ambient.rgb * frame.sun_dir_illum.w * max(frame.sun_dir_illum.y, 0.0) * 0.25;
        let ember = vec3<f32>(1.6, 0.52, 0.12) * mat.custom_b.w * (1.0 - fbm * 0.45);
        let lit_smoke = base_rgba.rgb * (sky_l * 1.2 + sun_l + vec3<f32>(0.08)) + ember;
        return vec4<f32>(lit_smoke, alpha);
    }

    if (mat.emissive.w > 0.5) {
        return vec4<f32>(base_rgba.rgb + mat.emissive.rgb, base_rgba.a);
    }

    var albedo = base_rgba.rgb;
    var roughness = clamp(mat.pbr_params.x, 0.045, 1.0);
    var metallic = clamp(mat.pbr_params.y, 0.0, 1.0);
    var ao = 1.0;
    var occ_raw = 1.0;
    var n = geom_n;
    let is_sheltered = (in.flags & 8u) != 0u;
    let is_glass = custom_kind == 0u && mat.base_color.a < 0.35 && roughness < 0.16;

    // Terreno continuo multi-strato (custom_kind == 6) vs materiali PBR standard/personaggi/architettura.
    if (custom_kind == 6u && frame.splat_cfg.x > 0.5) {
        evaluate_terrain_splat(in.world_pos, geom_n, pos_dx, pos_dy, &albedo, &n, &roughness, &ao);
        albedo *= in.color.rgb;
    } else {
        let mr_sample = textureSampleGrad(mr_tex, linear_repeat_samp, uv_p, uv_dx, uv_dy);
        roughness = clamp(roughness * mr_sample.g, 0.045, 1.0);
        metallic = clamp(metallic * mr_sample.b, 0.0, 1.0);
        occ_raw = textureSampleGrad(occlusion_tex, linear_repeat_samp, uv_p, uv_dx, uv_dy).r;
        ao = mix(1.0, min(occ_raw, mr_sample.r), 0.90);

        let nm = textureSampleGrad(normal_map_tex, linear_repeat_samp, uv_p, uv_dx, uv_dy).xyz * 2.0 - 1.0;
        if (has_tangent) {
            n = normalize(basis_t * nm.x + basis_b * nm.y + geom_n * max(nm.z, 0.2));
        }

        // Vetro soffiato storico (Mat::Glass): sottile ondulazione ottica da lastra artigianale così i
        // riflessi del cielo, delle nuvole e delle lanterne vibrano come vero vetro!
        if (is_glass) {
            let wp_g = in.world_pos;
            let wave_gx = sin(wp_g.x * 8.4 + wp_g.z * 7.9 + cos(wp_g.y * 6.3)) * 0.022;
            let wave_gy = cos(wp_g.y * 9.1 - sin(wp_g.x * 6.8 + wp_g.z * 6.1)) * 0.022;
            n = normalize(n + vec3<f32>(wave_gx, wave_gy, wave_gx * 0.5));
        }

        // Micro-trama tessile procedurale (ShadingDomain::Cloth == 2, esclusi inserti metallici):
        // sui personaggi (`(flags & 4u) == 0u`) trama sartoriale ravvicinata; sulle tende/vele statiche
        // (`(flags & 4u) != 0u`, dove 1 UV = 1.3 m) frequenza fine anti-Moiré!
        if (domain_id == 2u && has_tangent && metallic < 0.35 && view_dist < 11.0) {
            let is_world_cloth = (in.flags & 4u) != 0u;
            let weave_freq = select(135.0, 390.0, is_world_cloth);
            let weave_amp = select(0.085, 0.032, is_world_cloth) * (1.0 - metallic * 2.5);
            let weave_uv = uv_p * weave_freq;
            let wx = cos(weave_uv.x * 6.28318) * sin(weave_uv.y * 6.28318) * weave_amp;
            let wy = sin(weave_uv.x * 6.28318) * cos(weave_uv.y * 6.28318) * weave_amp;
            let fade_w = 1.0 - smoothstep(select(4.5, 2.2, is_world_cloth), select(11.0, 5.5, is_world_cloth), view_dist);
            n = normalize(n + (basis_t * wx + basis_b * wy) * fade_w);
        }

        // Micro-porosità epidermica ravvicinata sulla pelle (ShadingDomain::Skin == 1).
        if (domain_id == 1u && has_tangent && view_dist < 5.5) {
            let pore_uv = uv_p * 165.0;
            let px = sin(pore_uv.x * 6.28318 + cos(pore_uv.y * 5.1)) * 0.055;
            let py = cos(pore_uv.y * 6.28318 - sin(pore_uv.x * 4.7)) * 0.055;
            let fade_p = 1.0 - smoothstep(1.8, 5.5, view_dist);
            n = normalize(n + (basis_t * px + basis_b * py) * fade_p);
        }

        // Variazione macro anti-ripetizione + micro-grana minerale/legnosa da vicino sull'architettura statica!
        if (domain_id == 0u && custom_kind == 0u && (in.flags & 4u) != 0u && metallic < 0.45 && !is_glass) {
            let wp = in.world_pos;
            let macro_n = sin(wp.x * 0.37 + cos(wp.z * 0.33) + wp.y * 0.29) * 0.5
                        + cos(wp.z * 0.81 - sin(wp.x * 0.74) + wp.y * 0.53) * 0.5;
            albedo *= 1.0 + macro_n * 0.075;
            roughness = clamp(roughness + macro_n * 0.045, 0.05, 1.0);

            if (has_tangent && view_dist < 18.0 && roughness > 0.30) {
                let g_uv = uv_p * 28.0 + wp.xz * 3.7;
                let g_fine = uv_p * 82.0 + wp.xy * 6.3;
                let gx = sin(g_uv.x * 6.28318 + cos(g_uv.y * 4.3)) * 0.068
                       + cos(g_fine.x * 6.28318 + sin(g_fine.y * 5.1)) * 0.036;
                let gy = cos(g_uv.y * 6.28318 - sin(g_uv.x * 3.9)) * 0.068
                       + sin(g_fine.y * 6.28318 - cos(g_fine.x * 4.7)) * 0.036;
                let fade_g = (1.0 - smoothstep(4.5, 18.0, view_dist)) * clamp((roughness - 0.30) * 1.4, 0.0, 1.0);
                n = normalize(n + (basis_t * gx + basis_b * gy) * fade_g);
                // Micro-scintillio cristallino di quarzo/calcite sulle facce di roccia e pietra da vicino.
                let crystal_glint = smoothstep(0.86, 0.99, sin(g_fine.x * 7.1) * cos(g_fine.y * 6.7));
                roughness = clamp(roughness - crystal_glint * 0.16 * fade_g, 0.05, 1.0);
            }

            let base_ao = mix(0.66, 1.0, smoothstep(0.0, 0.85, in.color.a));
            // Patina naturale d'appoggio a terra (umidità capillare e lieve traccia muschiosa alla base dei muri esterni).
            let ground_patina = (1.0 - smoothstep(0.0, 0.62, in.color.a))
                * (0.55 + 0.45 * (sin(wp.x * 1.3 + wp.z * 1.1) * 0.5 + 0.5));
            albedo *= mix(vec3<f32>(1.0), vec3<f32>(0.78, 0.82, 0.72), ground_patina * 0.36);
            roughness = clamp(roughness + ground_patina * 0.10, 0.05, 1.0);
            ao *= base_ao;
        }
    }

    // 1. Valutazione anticipata Sole/Luna + Ombre CSM/Nubi (usata anche per riparare portici e sottogronda dalle pozzanghere!).
    let astro_sun = normalize(frame.sun_dir_illum.xyz);
    let is_moon = frame.sun_dir_illum.w < 0.0;
    let sun_l = select(astro_sun, -astro_sun, is_moon);
    let dir_rad_mag = abs(frame.sun_dir_illum.w);
    let sun_rad = frame.sun_color_ambient.rgb * dir_rad_mag;

    var csm_vis = 1.0;
    var sun_vis = 1.0;
    let geom_sun_ndl = dot(geom_n, sun_l);
    if ((in.flags & 1u) != 0u && dir_rad_mag > 0.01 && !is_moon && geom_sun_ndl > 0.001) {
        csm_vis = sample_csm_shadow(in.world_pos, geom_n, view_dist, in.clip_pos.xy);
    }
    if (geom_sun_ndl <= 0.001) {
        sun_vis = 0.0;
    } else if ((in.flags & 1u) != 0u && dir_rad_mag > 0.01) {
        sun_vis = csm_vis * sample_cloud_shadow(
            in.world_pos,
            sun_l,
            frame.cam_pos_time.w,
            frame.wind_and_wet.xy,
            frame.sky_zenith.w,
            frame.ground_bounce.w
        );
    }

    // Effetto pioggia, colature sui muri esterni & pozzanghere dinamiche (SOLO all'aperto: `is_sheltered == false`!).
    let raw_wet = select(frame.wind_and_wet.z, 0.0, is_sheltered);
    let wetness = raw_wet * smoothstep(0.10, 0.85, geom_n.y);
    if (raw_wet > 0.01) {
        // Colature verticali d'acqua piovana e umidità di rimbalzo sulle pareti esterne.
        let wall_vertical = 1.0 - abs(geom_n.y);
        if (wall_vertical > 0.55 && custom_kind == 0u) {
            let streak = sin(in.world_pos.x * 3.4 + in.world_pos.z * 3.1 + sin(in.world_pos.y * 1.2) * 0.6) * 0.5 + 0.5;
            let splash_low = 1.0 - smoothstep(0.0, 1.35, max(in.world_pos.y, 0.0));
            let wall_damp = raw_wet * wall_vertical * clamp(0.28 + 0.36 * streak + 0.36 * splash_low, 0.0, 0.85);
            let wall_porosity = clamp((roughness - 0.25) * 0.95, 0.0, 0.75);
            albedo *= 1.0 - 0.28 * wall_porosity * wall_damp;
            roughness = mix(roughness, 0.24, wall_damp * 0.48);
        }
    }
    if (wetness > 0.01) {
        // Sotto tettoie, portici, bancarelle e chiome fitte (`csm_vis` basso) non si formano pozzanghere a specchio.
        let sky_exposure = select(1.0, mix(0.20, 1.0, csm_vis), !is_moon && astro_sun.y > 0.08 && geom_sun_ndl > 0.05);
        let puddle_noise = (sin(in.world_pos.x * 0.55 + cos(in.world_pos.z * 0.48)) * 0.5 + 0.5) * 0.68
                         + (cos(in.world_pos.x * 1.23 - sin(in.world_pos.z * 1.17)) * 0.5 + 0.5) * 0.32;
        let puddle = smoothstep(0.58, 0.82, puddle_noise) * wetness * smoothstep(0.88, 0.98, geom_n.y) * sky_exposure;
        // Porosità: materiali ruvidi (pietra, terra, legno) si scuriscono quando bagnati.
        let porosity = clamp((roughness - 0.25) * 1.1, 0.0, 0.85);
        albedo *= mix(1.0, 1.0 - 0.42 * porosity, wetness * mix(0.55, 1.0, sky_exposure));
        roughness = mix(roughness, 0.12, wetness * 0.62 * mix(0.45, 1.0, sky_exposure));
        roughness = mix(roughness, 0.042, puddle);
        n = normalize(mix(n, vec3<f32>(0.0, 1.0, 0.0), puddle * 0.84));

        // Cerchi concentrici a doppio strato delle gocce di pioggia nelle pozzanghere esposte al cielo.
        let rain_i = frame.wind_and_wet.w;
        if (rain_i > 0.05 && puddle > 0.14 && view_dist < 34.0) {
            var rip_sum = vec2<f32>(0.0);
            for (var layer: u32 = 0u; layer < 2u; layer = layer + 1u) {
                let scale_g = select(3.4, 5.1, layer == 1u);
                let shift = select(vec2<f32>(0.0), vec2<f32>(17.3, 29.7), layer == 1u);
                let cell = floor(in.world_pos.xz * scale_g + shift);
                let local = fract(in.world_pos.xz * scale_g + shift) - vec2<f32>(0.5);
                let r_len = length(local);
                let ph = fract(frame.cam_pos_time.w * select(1.75, 2.15, layer == 1u)
                       + fract(sin(dot(cell, vec2<f32>(12.9898, 78.233))) * 43758.5453));
                let ring = sin((r_len - ph * 0.46) * 54.0) * exp(-r_len * 6.2) * (1.0 - ph);
                rip_sum += local * ring;
            }
            let dist_atten = 1.0 - smoothstep(18.0, 34.0, view_dist);
            n = normalize(n + vec3<f32>(rip_sum.x, 0.0, rip_sum.y) * (0.26 * rain_i * puddle * dist_atten));
        }
    }

    let nov = max(dot(n, v), 1e-4);
    let a = roughness * roughness;
    let domain = domain_id;
    // Pelle umana lipidica F0 ≈ 0.028; cuticola fogliare opaca (Foliage == 5) F0 ≈ 0.014 per eliminare
    // riflessi bianchi plastici da cespugli, aghi d'abete e ciuffi d'erba vicino alle luci notturne!
    let std_f0 = 0.16 * mat.pbr_params.z * mat.pbr_params.z;
    let base_dielectric = select(select(std_f0, 0.014, domain == 5u), 0.028, domain == 1u);
    let dielectric_f0 = vec3<f32>(base_dielectric);
    let f0 = mix(dielectric_f0, albedo, metallic);
    let diffuse_color = albedo * (1.0 - metallic);

    // Auto-ombreggiatura direzionale POM lungo il raggio solare tangente: pietre, coppi, tavole e
    // fessure rocciose proiettano una micro-ombra 3D reale nelle fughe quando il sole è obliquo!
    var pom_shadow = 1.0;
    if (pom_depth_uv > 1e-5 && !is_moon && sun_vis > 0.01 && geom_sun_ndl > 0.02 && metallic < 0.45) {
        let sun_ts = clamp(
            vec2<f32>(dot(sun_l, basis_t), dot(sun_l, basis_b)) / max(geom_sun_ndl, 0.24) * (pom_depth_uv * 0.90),
            vec2<f32>(-0.014),
            vec2<f32>(0.014),
        );
        let h_sun1 = textureSampleGrad(occlusion_tex, linear_repeat_samp, uv_p + sun_ts * 0.55, uv_dx, uv_dy).r;
        let h_sun2 = textureSampleGrad(occlusion_tex, linear_repeat_samp, uv_p + sun_ts, uv_dx, uv_dy).r;
        let occ_blocker = max(h_sun1 - occ_raw, (h_sun2 - occ_raw) * 0.85);
        pom_shadow = 1.0 - clamp((occ_blocker - 0.035) * 2.35, 0.0, 0.64) * pom_fade;
    }

    let sss = mat.fx_params.x;
    let sheen = mat.fx_params.y;
    let clearcoat = mat.fx_params.z;
    let anisotropy = mat.fx_params.w;

    var lo = vec3<f32>(0.0);
    let nol_sun = max(dot(n, sun_l), 0.0);
    if (dir_rad_mag > 0.001) {
        let h = normalize(v + sun_l);
        let noh = max(dot(n, h), 0.0);
        let loh = max(dot(sun_l, h), 0.0);

        let f = f_schlick(loh, f0);
        let d = d_ggx(noh, max(a, 0.003));
        let vis = v_smith_ggx_correlated(nov, max(nol_sun, 1e-4), max(a, 0.003));
        var spec = d * vis * f;

        // Doppio lobo speculare epidermico per la pelle (strato sebaceo sottile + diffusione micro-rugosa).
        if (domain == 1u) {
            let a_skin2 = clamp(a * 0.38, 0.018, 0.25);
            let d2 = d_ggx(noh, a_skin2);
            let v2 = v_smith_ggx_correlated(nov, max(nol_sun, 1e-4), a_skin2);
            spec = spec * 0.65 + (d2 * v2 * f) * 0.35;
        }

        // Compensazione energetica multi-scattering per metalli e superfici ruvide.
        let energy_comp = 1.0 + f0 * (1.0 / max(0.15 + 0.85 * nov, 0.2) - 1.0) * a;
        spec *= energy_comp;

        // Riflesso anisotropico doppio-shift Marschner/Kajiya-Kay per i capelli (ShadingDomain::Hair == 3).
        if (anisotropy > 0.05 && dot(in.world_tangent.xyz, in.world_tangent.xyz) > 0.1) {
            let tan_n = normalize(in.world_tangent.xyz);
            let bitan1 = normalize(cross(n, tan_n) + n * 0.09);
            let bitan2 = normalize(cross(n, tan_n) - n * 0.16);
            let th1 = dot(bitan1, h);
            let th2 = dot(bitan2, h);
            let sin1 = sqrt(max(1.0 - th1 * th1, 0.001));
            let sin2 = sqrt(max(1.0 - th2 * th2, 0.001));
            let primary = smoothstep(-1.0, 0.0, th1) * pow(sin1, 72.0) * 0.075 * anisotropy;
            let secondary = smoothstep(-1.0, 0.0, th2) * pow(sin2, 26.0) * 0.065 * anisotropy;
            spec += vec3<f32>(0.92, 0.90, 0.88) * primary + (albedo * 1.15 + vec3<f32>(0.04)) * secondary;
        }

        // Clearcoat corneale/vernice (ShadingDomain::Eye == 4 o armature lucide).
        if (clearcoat > 0.02) {
            let dc = d_ggx(noh, 0.012);
            let vc = v_smith_ggx_correlated(nov, max(nol_sun, 1e-4), 0.012);
            let fc = f_schlick(loh, vec3<f32>(0.04)).r * clearcoat;
            spec += vec3<f32>(dc * vc * fc);
        }

        // Sheen micro-velluto sui tessuti (ShadingDomain::Cloth == 2, attenuato sulle fibbie metalliche).
        if (sheen > 0.02 && metallic < 0.5) {
            let ds = d_charlie(roughness, noh);
            let sheen_col = mix(vec3<f32>(1.0), albedo, 0.38) * sheen * (1.0 - metallic * 2.0);
            spec += sheen_col * ds * 0.20;
        }

        // Micro-ombreggiatura fisica d'apertura dalle cavità AO (Chan/Jimenez) + auto-ombra POM 3D!
        let aperture = max(2.0 * ao * ao, 0.08);
        let micro_shadow = clamp((nol_sun + aperture - 1.0) / aperture, 0.0, 1.0);
        let eff_sun_vis = sun_vis * pom_shadow * mix(0.35, 1.0, micro_shadow);

        var diff: vec3<f32>;
        if (domain == 1u && sss > 0.05) {
            diff = diffuse_color * skin_sss_diffuse(n, sun_l, v, sss) * (vec3<f32>(1.0) - f);
            // Morbida controluce radente della peluria epidermica umana ("peach-fuzz" vellus hair).
            let vellus = pow(1.0 - nov, 4.2) * 0.055 * max(nol_sun + 0.25, 0.0);
            lo += (diff + (spec + vec3<f32>(1.0, 0.94, 0.88) * vellus) * nol_sun) * sun_rad * eff_sun_vis;
        } else {
            diff = diffuse_color * ((vec3<f32>(1.0) - f) / PI) * nol_sun;
            lo += (diff + spec * nol_sun) * sun_rad * eff_sun_vis;
        }

        // Traslucenza fogliare controluce (ShadingDomain::Foliage == 5): le foglie brillano di verde-oro col sole dietro!
        if (domain == 5u && sss > 0.05) {
            let back_ndl = max(dot(-n, sun_l), 0.0);
            let view_sun = pow(max(dot(v, -sun_l), 0.0), 3.2);
            let trans_light = diffuse_color * vec3<f32>(1.18, 1.24, 0.62) * (back_ndl * 0.55 + view_sun * 0.75) * sss * 0.55;
            lo += trans_light * sun_rad * sun_vis;
        }
    }

    // 2. Luci Dinamiche Puntiformi e Spot (Forward+ Storage Buffer + Cubemap 6-facce + tutti i domini BRDF!).
    let num_lights = u32(frame.light_shadow_cfg.x);
    let has_valid_tan = dot(in.world_tangent.xyz, in.world_tangent.xyz) > 0.1;
    for (var li: u32 = 0u; li < num_lights; li = li + 1u) {
        let lt = lights[li];
        let to_l = lt.pos_range.xyz - in.world_pos;
        let dist_sq = dot(to_l, to_l);
        let range = lt.pos_range.w;
        if (dist_sq >= range * range) {
            continue;
        }
        let dist = sqrt(max(dist_sq, 1e-4));
        let l = to_l / dist;

        // Attenuazione fisica morbida a finestra zero al confine `range` (smorzata nel campo
        // ravvicinato sul fogliame per non sovraesporre cespugli e rami sfiorati dalla sfera di luce).
        let r_ratio = dist / range;
        let win = max(1.0 - r_ratio * r_ratio * r_ratio * r_ratio, 0.0);
        var atten = (win * win) / (dist_sq + select(0.35, 1.25, domain == 5u));

        // Cono SpotLight se `lt.dir_spot.w > -1.2`.
        if (lt.dir_spot.w > -1.2) {
            let cd = dot(-l, lt.dir_spot.xyz);
            let spot_a = clamp((cd - lt.dir_spot.w) * lt.extra.x, 0.0, 1.0);
            atten *= spot_a * spot_a;
        }
        if (atten <= 1e-5) {
            continue;
        }

        let tile_idx = i32(lt.color_shadow.w);
        if (tile_idx >= 0 && (in.flags & 1u) != 0u) {
            atten *= sample_point_light_shadow(in.world_pos, lt.pos_range.xyz, range, tile_idx, lt.extra.y);
            if (atten <= 1e-5) {
                continue;
            }
        }

        let nol = max(dot(n, l), 0.0);
        if (nol > 0.0 || ((domain == 1u || domain == 5u) && sss > 0.05)) {
            let h = normalize(v + l);
            let noh = max(dot(n, h), 0.0);
            let loh = max(dot(l, h), 0.0);
            let f = f_schlick(loh, f0);
            let d = d_ggx(noh, max(a, 0.004));
            let vis = v_smith_ggx_correlated(nov, max(nol, 1e-4), max(a, 0.004));
            var p_spec = d * vis * f;

            if (domain == 1u) {
                let a_s2 = clamp(a * 0.38, 0.018, 0.25);
                p_spec = p_spec * 0.65 + (d_ggx(noh, a_s2) * v_smith_ggx_correlated(nov, max(nol, 1e-4), a_s2) * f) * 0.35;
            }
            if (anisotropy > 0.05 && has_valid_tan) {
                let bitan_p = normalize(cross(n, normalize(in.world_tangent.xyz)) + n * 0.10);
                let th_p = dot(bitan_p, h);
                let sin_p = sqrt(max(1.0 - th_p * th_p, 0.001));
                p_spec += (albedo * 0.95 + vec3<f32>(0.08)) * (smoothstep(-1.0, 0.0, th_p) * pow(sin_p, 48.0) * 0.085 * anisotropy);
            }
            if (clearcoat > 0.02) {
                let dc_p = d_ggx(noh, 0.014);
                let vc_p = v_smith_ggx_correlated(nov, max(nol, 1e-4), 0.014);
                let fc_p = f_schlick(loh, vec3<f32>(0.04)).r * clearcoat;
                p_spec += vec3<f32>(dc_p * vc_p * fc_p);
            }
            if (sheen > 0.02 && metallic < 0.5) {
                let ds_p = d_charlie(roughness, noh);
                let sc_p = mix(vec3<f32>(1.0), albedo, 0.38) * sheen * (1.0 - metallic * 2.0);
                p_spec += sc_p * ds_p * 0.18;
            }

            var p_diff: vec3<f32>;
            if (domain == 1u && sss > 0.05) {
                p_diff = diffuse_color * skin_sss_diffuse(n, l, v, sss) * (vec3<f32>(1.0) - f);
            } else {
                p_diff = diffuse_color * ((vec3<f32>(1.0) - f) / PI) * nol;
            }
            lo += (p_diff + p_spec * nol) * lt.color_shadow.rgb * atten;

            if (domain == 5u && sss > 0.05) {
                let back_p = max(dot(-n, l), 0.0) * 0.45 + pow(max(dot(v, -l), 0.0), 2.8) * 0.55;
                lo += diffuse_color * vec3<f32>(1.02, 1.04, 0.62) * (back_p * sss * 0.20) * lt.color_shadow.rgb * atten;
            }
        }
    }

    // 3. IBL Emisferico Dinamico + Multi-Bounce Colored AO + Horizon Specular Occlusion.
    let hemi_t = n.y * 0.5 + 0.5;
    var sky_irr = mix(
        frame.ground_bounce.rgb,
        mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, clamp(n.y, 0.0, 1.0)),
        hemi_t
    );
    if (is_sheltered) {
        // Negli interni la luce diffusa rimbalza tra legno e intonaco invece di prendere il blu freddo dello zenit.
        let indoor_neutral = dot(sky_irr, vec3<f32>(0.299, 0.587, 0.114)) * vec3<f32>(1.06, 0.99, 0.90);
        sky_irr = mix(sky_irr, indoor_neutral, 0.55) * 0.82;
    }
    let r_dir = reflect(-v, n);
    // Una superficie rivolta verso il basso (sottogronda, intradosso, soffitto di portico) è schermata dalla volta celeste.
    let upper_hemi_vis = smoothstep(-0.12, 0.38, geom_n.y);
    let open_sky_spec = mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, pow(clamp(r_dir.y, 0.0, 1.0), 0.55));
    let spec_sky = mix(
        frame.ground_bounce.rgb * 0.62,
        open_sky_spec,
        smoothstep(-0.22, 0.16, r_dir.y) * upper_hemi_vis
    );
    // Approssimazione analitica Split-Sum BRDF + Horizon Specular Occlusion (elimina light-leak radenti da normal map).
    let env_gf = vec2<f32>(1.0 - roughness, pow(1.0 - nov, 4.0));
    let f_env = f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * env_gf.y;
    let horizon_occ = clamp(1.0 + dot(r_dir, geom_n) * 1.4, 0.0, 1.0);
    let spec_occ = clamp(pow(nov + ao, a) - 1.0 + ao, 0.0, 1.0) * (horizon_occ * horizon_occ);

    // Multi-bounce Ambient Occlusion cromatica di Jimenez: le pieghe conservano calore cromatico naturale.
    let ao_bounce_tint = clamp(diffuse_color, vec3<f32>(0.04), vec3<f32>(0.88));
    let ao_multi = vec3<f32>(ao) / (vec3<f32>(1.0) - ao_bounce_tint * (1.0 - ao) * 0.62);

    let amb_scale = frame.sun_color_ambient.w;
    // Occlusione del cielo aperto nelle zone in ombra, negli interni e nei pozzi/ipogei sotterranei (`y < -1.15`).
    let underground_occ = mix(
        mix(0.12, 1.0, smoothstep(-4.2, -1.15, in.world_pos.y)),
        1.0,
        smoothstep(0.05, 0.35, sun_vis)
    );
    let indoor_spec_atten = select(1.0, 0.22, is_sheltered);
    let shadow_sky_spec = mix(0.32, 1.0, sun_vis) * underground_occ * indoor_spec_atten;
    var ibl_diffuse = diffuse_color * sky_irr * (1.0 - f_env) * ao_multi * amb_scale * underground_occ;

    // Illuminazione Globale Indiretta da Rimbalzo Solare (Sun-Bounce Radiosity):
    // di giorno il suolo assolato e le facciate opposte riflettono luce calda diffusa sui muri in
    // ombra, sotto i portici/sottogronda e sui volti, bilanciando l'azzurro freddo dello zenit!
    if (!is_moon && astro_sun.y > 0.01) {
        let bounce_dir = normalize(vec3<f32>(-sun_l.x, 0.32, -sun_l.z));
        let bounce_align = clamp(dot(n, bounce_dir) * 0.62 + 0.38, 0.0, 1.0);
        let ground_wrap = clamp(-n.y * 0.48 + 0.56, 0.14, 1.0);
        let clear_bounce = 1.0 - frame.sky_zenith.w * 0.65;
        let indoor_gi = select(1.0, 0.32, is_sheltered);
        let warm_radiosity = (frame.ground_bounce.rgb * 0.65 + sun_rad * vec3<f32>(0.044, 0.037, 0.027))
            * (bounce_align * ground_wrap * clear_bounce * indoor_gi * smoothstep(0.01, 0.22, astro_sun.y));
        ibl_diffuse += diffuse_color * warm_radiosity * (1.0 - f_env) * ao_multi * underground_occ;
    }

    let ibl_specular = spec_sky * f_env * (0.28 + 0.72 * (1.0 - roughness)) * spec_occ * amb_scale * shadow_sky_spec;

    let emissive = mat.emissive.rgb * textureSampleGrad(emissive_tex, linear_repeat_samp, uv_p, uv_dx, uv_dy).rgb;
    var color = lo + ibl_diffuse + ibl_specular + emissive;
    var out_alpha = base_rgba.a;

    // Trasmissione e riflessione fisica di Fresnel a doppia faccia per il vetro (`Mat::Glass`):
    // preserva al 100% l'energia dei riflessi del cielo, del sole e delle lanterne sulle finestre!
    if (is_glass) {
        let f_pane = clamp(0.07 + 0.85 * pow(1.0 - nov, 4.5), 0.07, 0.92);
        let refl_energy = lo + ibl_specular * 1.45;
        let spec_peak = max(max(refl_energy.r, refl_energy.g), refl_energy.b);
        out_alpha = clamp(max(base_rgba.a, f_pane) + clamp(spec_peak * 0.32, 0.0, 0.86), 0.08, 0.96);
        color = ibl_diffuse + refl_energy / max(out_alpha, 0.08);
    }

    // Effetto fisiologico notturno di Purkinje (visione mesopica/scotopica dei bastoncelli):
    // nel buio lontano da torce e falò, il verde di prati e chiome perde saturazione fluo
    // assumendo una naturale tonalità argento-ardesia notturna.
    if ((custom_kind == 6u || domain == 5u) && is_moon) {
        let lit_luma = dot(color, vec3<f32>(0.2126, 0.7152, 0.0722));
        let scotopic = 1.0 - smoothstep(0.004, 0.055, lit_luma);
        let rod_tint = vec3<f32>(lit_luma * 0.86, lit_luma * 0.96, lit_luma * 1.16);
        color = mix(color, rod_tint, scotopic * 0.62);
    }

    // 4. Prospettiva Aerea Selettiva di Rayleigh + Nebbia Atmosferica Esponenziale con Altezza.
    let fog_d = frame.fog_color_density.w;
    if (abs(fog_d) > 1e-6) {
        let height_atten = clamp(exp(-(max(in.world_pos.y, 0.0) * 0.012)), 0.25, 1.15);
        let sun_align = max(dot(-v, sun_l), 0.0);
        let inscatter = pow(sun_align, max(frame.fog_inscatter.w, 2.0));
        let fog_col = frame.fog_color_density.rgb + frame.fog_inscatter.rgb * (inscatter * 0.55);
        if (fog_d > 0.0) {
            // Col sereno le lunghezze d'onda corte (blu) diffondono più del rosso sulle colline e
            // foreste lontane, convergendo uniformemente a `fog_col` all'orizzonte o con nebbia fitta.
            let dense_fog = clamp(fog_d * 240.0, 0.0, 1.0);
            let wl_sigma = select(
                mix(vec3<f32>(0.80, 0.93, 1.14), vec3<f32>(1.0), dense_fog),
                vec3<f32>(1.0),
                is_moon,
            );
            let fog_vec = clamp(vec3<f32>(1.0) - exp(-wl_sigma * (fog_d * view_dist * height_atten)), vec3<f32>(0.0), vec3<f32>(0.985));
            color = mix(color, fog_col, fog_vec);
        } else {
            // Modalità lineare codificata con densità negativa.
            let fog_amount = clamp(view_dist * (-fog_d), 0.0, 0.985);
            color = mix(color, fog_col, fog_amount);
        }
    }

    return vec4<f32>(max(color, vec3<f32>(0.0)), out_alpha);
}
"#;

pub const GRASS_INSTANCED_WGSL: &str = r#"
struct GrassParams {
    center_radius: vec4<f32>,   // xy = snapped_cam_xz, z = radius, w = world_size
    height_cfg: vec4<f32>,      // x = height_min, y = height_range, z = grid_side, w = blade_height_scale
    base_tint: vec4<f32>,       // rgb = base_color_linear
    tip_tint: vec4<f32>,        // rgb = tip_color_linear
};

@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> lights: array<GpuLight>;
@group(0) @binding(2) var<storage, read> skin_matrices: array<mat4x4<f32>>;
@group(0) @binding(3) var csm_shadow_tex: texture_depth_2d;
@group(0) @binding(4) var point_shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_comp_samp: sampler_comparison;
@group(0) @binding(6) var linear_repeat_samp: sampler;
@group(0) @binding(7) var linear_clamp_samp: sampler;

@group(1) @binding(0) var<uniform> grass: GrassParams;
@group(1) @binding(1) var terrain_data_tex: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) blade_t: f32,
    @location(3) tint_var: vec3<f32>,
    @location(4) flower: f32,
};

fn hash12(p: vec2<f32>) -> f32 {
    let h = dot(p, vec2<f32>(127.1, 311.7));
    return fract(sin(h) * 43758.5453123);
}

fn hash22(p: vec2<f32>) -> vec2<f32> {
    let q = vec2<f32>(dot(p, vec2<f32>(127.1, 311.7)), dot(p, vec2<f32>(269.5, 183.3)));
    return fract(sin(q) * 43758.5453);
}

// Campionamento cubemap 6-facce delle ombre delle luci puntiformi anche per l'erba 3D istanziata:
// impedisce che le luci interne delle case o dietro le mura illuminino l'erba attraverso i muri!
fn sample_grass_point_shadow(world_pos: vec3<f32>, light_pos: vec3<f32>, range: f32, light_idx: i32, bias: f32) -> f32 {
    if (light_idx < 0 || light_idx >= 10) {
        return 1.0;
    }
    let rel = world_pos - light_pos;
    let ar = abs(rel);
    var face: i32 = 0;
    var view_xy = vec2<f32>(0.0);
    var cam_z = 0.1;
    if (ar.x >= ar.y && ar.x >= ar.z) {
        cam_z = ar.x;
        if (rel.x >= 0.0) {
            face = 0;
            view_xy = vec2<f32>(rel.z, rel.y);
        } else {
            face = 1;
            view_xy = vec2<f32>(-rel.z, rel.y);
        }
    } else if (ar.y >= ar.x && ar.y >= ar.z) {
        cam_z = ar.y;
        if (rel.y >= 0.0) {
            face = 2;
            view_xy = vec2<f32>(rel.x, rel.z);
        } else {
            face = 3;
            view_xy = vec2<f32>(rel.x, -rel.z);
        }
    } else {
        cam_z = ar.z;
        if (rel.z >= 0.0) {
            face = 4;
            view_xy = vec2<f32>(-rel.x, rel.y);
        } else {
            face = 5;
            view_xy = vec2<f32>(rel.x, rel.y);
        }
    }
    if (cam_z <= 0.09) {
        return 1.0;
    }
    let ndc_xy = view_xy / cam_z;
    let pad = 1.5 / 256.0;
    let tile_uv = clamp(vec2<f32>(ndc_xy.x * 0.5 + 0.5, 0.5 - ndc_xy.y * 0.5), vec2<f32>(pad), vec2<f32>(1.0 - pad));
    let slot = light_idx * 6 + face;
    let atlas_uv = vec2<f32>(f32(slot & 7) * 0.125, f32(slot >> 3) * 0.125) + tile_uv * 0.125;
    let near = 0.08;
    let far = max(range, 0.5);
    let biased_z = max(cam_z - max(bias, 0.04), near + 0.002);
    let z_ref = clamp((far / (far - near)) * (1.0 - near / biased_z), 0.0, 0.9998);
    return textureSampleCompareLevel(point_shadow_tex, shadow_comp_samp, atlas_uv, z_ref);
}

// Filo d'erba 3D rastremato a 7 vertici (3 segmenti + punta).
@vertex
fn vs_grass(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> VsOut {
    var out: VsOut;
    let side = u32(grass.height_cfg.z);
    let gx = f32(ii % side);
    let gz = f32(ii / side);
    let spacing = (grass.center_radius.z * 2.0) / f32(side);

    let base_grid = grass.center_radius.xy - vec2<f32>(grass.center_radius.z) + vec2<f32>(gx, gz) * spacing;
    let cell_id = floor(base_grid / max(spacing, 0.05));
    let rnd = hash22(cell_id);
    let rnd2 = hash12(cell_id + vec2<f32>(19.3, 47.1));
    // Leggero raggruppamento naturale in cespi botanici (`tussocks`) invece di griglia uniforme.
    let tuft_cell = floor(cell_id * 0.35);
    let tuft_center = (tuft_cell + hash22(tuft_cell + vec2<f32>(7.1, 13.7))) / 0.35;
    let raw_xz = mix(cell_id + rnd, tuft_center, 0.24) * spacing;
    let world_xz = raw_xz;
    let half_world = grass.center_radius.w * 0.5;

    // Fuori dai confini della mappa o oltre il raggio circolare della camera: degenera il triangolo a costo zero.
    let cam_dist = distance(world_xz, frame.cam_pos_time.xz);
    if (abs(world_xz.x) > half_world - 2.0 || abs(world_xz.y) > half_world - 2.0 || cam_dist > grass.center_radius.z) {
        out.clip_pos = vec4<f32>(0.0, 0.0, -2.0, 1.0);
        return out;
    }

    let uv_t = clamp(world_xz / grass.center_radius.w + vec2<f32>(0.5), vec2<f32>(0.001), vec2<f32>(0.999));
    // `terrain_data_tex`: R + G/255 = quota 16-bit normalizzata, B = maschera prato/erba, A = fiori.
    let tdata = textureSampleLevel(terrain_data_tex, linear_clamp_samp, uv_t, 0.0);
    let grass_density = tdata.b;
    // Soglia netta sul margine sabbia/sentiero: evita fili isolati piantati nella sabbia nuda e
    // raccorda dolcemente l'altezza dei ciuffi sul bordo erboso.
    if (grass_density < 0.36 + rnd2 * 0.28) {
        out.clip_pos = vec4<f32>(0.0, 0.0, -2.0, 1.0);
        return out;
    }

    let h_norm = (tdata.r * 65280.0 + tdata.g * 255.0) / 65535.0;
    let ground_y = grass.height_cfg.x + h_norm * grass.height_cfg.y;

    let dist_fade = 1.0 - smoothstep(grass.center_radius.z * 0.62, grass.center_radius.z, cam_dist);
    let snow_crush = 1.0 - frame.player_and_snow.w * 0.65;
    let turf_taper = smoothstep(0.32, 0.80, grass_density);
    let blade_h = (0.17 + rnd2 * 0.28) * turf_taper * dist_fade * snow_crush * grass.height_cfg.w;
    let blade_w = (0.0155 + rnd.x * 0.0105) * (0.78 + 0.40 * dist_fade);

    // Coordinate lungo il filo (7 vertici in TriangleStrip: 3 coppie sx/dx + punta 6).
    let seg = vi / 2u;
    let is_tip = vi == 6u;
    let t = select(f32(seg) / 3.0, 1.0, is_tip);
    let side_sign = select(select(-1.0, 1.0, (vi & 1u) == 1u), 0.0, is_tip);
    let width_here = blade_w * (1.0 - t * 0.82);

    let yaw = rnd.y * 6.2831853;
    let right_dir = vec3<f32>(cos(yaw), 0.0, sin(yaw));
    let bend_dir = vec3<f32>(-sin(yaw), 0.0, cos(yaw));

    // Vento a onde viaggianti sul prato + piegamento fisico al passaggio del giocatore!
    let time = frame.cam_pos_time.w;
    let wind = frame.wind_and_wet.xy;
    let wave_phase = dot(world_xz, vec2<f32>(0.24, 0.19)) - time * 2.6 + rnd2 * 2.0;
    let gust = (sin(wave_phase) * 0.6 + sin(wave_phase * 2.1 + 1.1) * 0.4) * 0.24 + 0.14;
    let natural_droop = (0.24 + rnd.x * 0.30) * t * t;

    var push = vec2<f32>(0.0);
    let to_blade = world_xz - frame.player_and_snow.xz;
    let p_dist = length(to_blade);
    if (p_dist < 1.15 && abs(ground_y - frame.player_and_snow.y) < 1.8) {
        let strength = (1.0 - p_dist / 1.15);
        push = normalize(to_blade + vec2<f32>(1e-4)) * (strength * strength * 0.45);
    }

    let sway_xz = (wind * gust + push) * (t * t) * blade_h;
    let curve_xz = bend_dir.xz * natural_droop * blade_h + sway_xz;
    let y_lift = blade_h * t * max(0.35, 1.0 - length(curve_xz) * 0.35);

    let world_p = vec3<f32>(
        world_xz.x + curve_xz.x + right_dir.x * side_sign * width_here,
        ground_y - 0.02 + y_lift,
        world_xz.y + curve_xz.y + right_dir.z * side_sign * width_here
    );

    // Normale arrotondata lungo la nervatura del filo per riflessi solari morbidi.
    let blade_n = normalize(vec3<f32>(bend_dir.x * 0.45 + right_dir.x * side_sign * 0.35, 0.85, bend_dir.z * 0.45 + right_dir.z * side_sign * 0.35));

    out.clip_pos = frame.view_proj * vec4<f32>(world_p, 1.0);
    out.world_pos = world_p;
    out.normal = blade_n;
    out.blade_t = t;
    let patch_v = sin(world_xz.x * 0.11 + cos(world_xz.y * 0.13)) * 0.5 + 0.5;
    // Varietà botanica naturale del prato: fili verde oliva/smeraldo + ~16% di festuca/avena dorata
    // maturata al sole per un prato mediterraneo autentico e mai monotono!
    let straw = smoothstep(0.83, 0.97, rnd2) * (1.0 - frame.player_and_snow.w);
    let green_tint = mix(vec3<f32>(0.86, 0.96, 0.78), vec3<f32>(1.12, 1.05, 0.80), patch_v + (rnd2 - 0.5) * 0.24);
    out.tint_var = mix(green_tint, vec3<f32>(1.32, 1.14, 0.68), straw * 0.78);
    // Piccoli fiori spontanei sulla cima dell'1.8% degli steli nei prati fioriti!
    out.flower = select(0.0, rnd.x, rnd2 > 0.982 && tdata.a > 0.3 && frame.player_and_snow.w < 0.25);
    return out;
}

@fragment
fn fs_grass(in: VsOut) -> @location(0) vec4<f32> {
    var col = mix(grass.base_tint.rgb, grass.tip_tint.rgb, pow(in.blade_t, 0.85)) * in.tint_var;
    // Radice ancorata cromaticamente all'humus/muschio del terreno così ogni ciuffo nasce dal suolo.
    col *= mix(vec3<f32>(0.72, 0.68, 0.58), vec3<f32>(1.0), smoothstep(0.0, 0.34, in.blade_t));
    if (in.flower > 0.01 && in.blade_t > 0.76) {
        let is_center = in.blade_t > 0.91;
        let petal = select(
            select(
                select(vec3<f32>(0.96, 0.94, 0.86), vec3<f32>(0.95, 0.76, 0.14), is_center),
                vec3<f32>(0.96, 0.78, 0.15),
                in.flower > 0.34
            ),
            select(
                vec3<f32>(0.54, 0.46, 0.88),
                vec3<f32>(0.86, 0.18, 0.15),
                in.flower > 0.86
            ),
            in.flower > 0.68
        );
        col = petal;
    }
    if (frame.player_and_snow.w > 0.05) {
        col = mix(col, vec3<f32>(0.86, 0.90, 0.95), frame.player_and_snow.w * in.blade_t * 0.85);
    }

    let astro_sun_g = normalize(frame.sun_dir_illum.xyz);
    let is_moon_g = frame.sun_dir_illum.w < 0.0;
    let sun_l = select(astro_sun_g, -astro_sun_g, is_moon_g);
    let v = normalize(frame.cam_pos_time.xyz - in.world_pos);
    let view_dist = distance(frame.cam_pos_time.xyz, in.world_pos);

    var sun_vis = select(1.0, 0.0, sun_l.y <= 0.01);
    if (sun_vis > 0.0 && frame.light_shadow_cfg.y > 0.5 && view_dist < frame.csm_splits.z) {
        // Campione ombra CSM sia col sole sia col chiaro di luna, così sotto alberi, mura e case l'erba resta in ombra!
        var lc = frame.csm_proj0 * vec4<f32>(in.world_pos + vec3<f32>(0.0, 0.05, 0.0), 1.0);
        var qoff = vec2<f32>(0.0, 0.0);
        if (view_dist > frame.csm_splits.x && frame.light_shadow_cfg.y > 1.5) {
            lc = frame.csm_proj1 * vec4<f32>(in.world_pos + vec3<f32>(0.0, 0.08, 0.0), 1.0);
            qoff = vec2<f32>(0.5, 0.0);
        }
        if (view_dist > frame.csm_splits.y && frame.light_shadow_cfg.y > 2.5) {
            lc = frame.csm_proj2 * vec4<f32>(in.world_pos + vec3<f32>(0.0, 0.12, 0.0), 1.0);
            qoff = vec2<f32>(0.0, 0.5);
        }
        let ndc = lc.xyz / max(lc.w, 1e-5);
        let luv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if (luv.x > 0.01 && luv.x < 0.99 && luv.y > 0.01 && luv.y < 0.99 && ndc.z > 0.0 && ndc.z < 1.0) {
            sun_vis = textureSampleCompareLevel(csm_shadow_tex, shadow_comp_samp, qoff + luv * 0.5, ndc.z - 0.0012);
        }
    }
    sun_vis *= sample_cloud_shadow(
        in.world_pos,
        sun_l,
        frame.cam_pos_time.w,
        frame.wind_and_wet.xy,
        frame.sky_zenith.w,
        frame.ground_bounce.w
    );

    // Occlusione ambientale naturale alla radice dello stelo (`0.32` alla base -> `1.0` in punta).
    let root_ao = mix(0.32, 1.0, smoothstep(0.0, 0.75, in.blade_t));
    let n = normalize(in.normal);
    let ndl = clamp(dot(n, sun_l) * 0.72 + 0.28, 0.0, 1.0) * smoothstep(0.0, 0.12, sun_l.y);
    let backlit = pow(max(dot(v, -sun_l), 0.0), 3.0) * in.blade_t * select(0.52, 0.12, is_moon_g) * smoothstep(0.02, 0.18, sun_l.y);
    let h = normalize(v + sun_l);
    let sheen_spec = pow(max(dot(n, h), 0.0), 26.0) * (0.04 + 0.11 * frame.wind_and_wet.z) * in.blade_t;

    let sun_rad = frame.sun_color_ambient.rgb * abs(frame.sun_dir_illum.w);
    let sky_amb = mix(frame.ground_bounce.rgb, mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, 0.6), 0.72) * frame.sun_color_ambient.w;

    var lit = col * (sky_amb * root_ao + sun_rad * sun_vis * (ndl / 3.14159 + backlit * 0.34) * (0.52 + 0.48 * root_ao))
            + sun_rad * sun_vis * sheen_spec;

    // Contributo fisicamente calibrato di torce, lampioni e lanterne vicine sull'erba:
    // rispetta coni SpotLight, ombre cubemap 6-facce (zero luce attraverso i muri delle case!),
    // angolo d'incidenza Lambertiano `/ PI` e roll-off morbido anti-fosforescenza!
    var pt_accum = vec3<f32>(0.0);
    let num_lights = min(u32(frame.light_shadow_cfg.x), 24u);
    for (var li: u32 = 0u; li < num_lights; li = li + 1u) {
        let lt = lights[li];
        let to_l = lt.pos_range.xyz - in.world_pos;
        let d2 = dot(to_l, to_l);
        let r = lt.pos_range.w;
        if (d2 < r * r) {
            let dist = sqrt(max(d2, 1e-4));
            let l = to_l / dist;
            let rr = dist / r;
            let w = max(1.0 - rr * rr * rr * rr, 0.0);
            var att = (w * w) / (d2 + 1.15);
            if (lt.dir_spot.w > -1.2) {
                let cd = dot(-l, lt.dir_spot.xyz);
                let spot_a = clamp((cd - lt.dir_spot.w) * lt.extra.x, 0.0, 1.0);
                att *= spot_a * spot_a;
            }
            if (att > 1e-5) {
                let tile_idx = i32(lt.color_shadow.w);
                if (tile_idx >= 0) {
                    att *= sample_grass_point_shadow(in.world_pos, lt.pos_range.xyz, r, tile_idx, lt.extra.y);
                }
                // Angolo Lambertiano coerente col terreno sottostante così steli e suolo hanno la stessa luminanza!
                let blade_ndl = (max(dot(n, l), 0.0) * 0.55 + max(l.y, 0.0) * 0.45) / 3.14159;
                pt_accum += lt.color_shadow.rgb * (att * blade_ndl * (0.45 + 0.55 * root_ao));
            }
        }
    }
    // Compressione morbida di spalla nel campo vicinissimo: impedisce qualunque saturazione verde sopra la soglia Bloom.
    pt_accum = pt_accum / (vec3<f32>(1.0) + pt_accum * 0.55);
    lit += col * pt_accum;

    // Effetto notturno di Purkinje: al buio i fili d'erba perdono il verde saturo assumendo un tono
    // naturale argento-oliva scuro, mentre nel cerchio caldo di una torcia riprendono colore naturale.
    if (is_moon_g) {
        let g_luma = dot(lit, vec3<f32>(0.2126, 0.7152, 0.0722));
        let scotopic_g = 1.0 - smoothstep(0.004, 0.055, g_luma);
        let rod_grass = vec3<f32>(g_luma * 0.86, g_luma * 0.96, g_luma * 1.16);
        lit = mix(lit, rod_grass, scotopic_g * 0.65);
    }

    let fog_d = frame.fog_color_density.w;
    if (fog_d > 1e-6) {
        let fog_a = 1.0 - exp(-fog_d * view_dist);
        let sun_align_g = max(dot(-v, sun_l), 0.0);
        let fog_col_g = frame.fog_color_density.rgb
            + frame.fog_inscatter.rgb * (pow(sun_align_g, max(frame.fog_inscatter.w, 2.0)) * 0.55);
        lit = mix(lit, fog_col_g, clamp(fog_a, 0.0, 0.985));
    }

    return vec4<f32>(max(lit, vec3<f32>(0.0)), 1.0);
}
"#;

pub const WATER_3D_WGSL: &str = r#"
@group(0) @binding(0) var<uniform> frame: FrameUniforms;
@group(0) @binding(1) var<storage, read> lights: array<GpuLight>;
@group(0) @binding(2) var<storage, read> skin_matrices: array<mat4x4<f32>>;
@group(0) @binding(3) var csm_shadow_tex: texture_depth_2d;
@group(0) @binding(4) var point_shadow_tex: texture_depth_2d;
@group(0) @binding(5) var shadow_comp_samp: sampler_comparison;
@group(0) @binding(6) var linear_repeat_samp: sampler;
@group(0) @binding(7) var linear_clamp_samp: sampler;

@group(1) @binding(0) var<uniform> mat: MaterialUniforms;
@group(1) @binding(1) var base_color_tex: texture_2d<f32>;
@group(1) @binding(2) var normal_map_tex: texture_2d<f32>;

@group(2) @binding(0) var scene_color_tex: texture_2d<f32>;
@group(2) @binding(1) var scene_depth_tex: texture_depth_2d;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) tangent: vec4<f32>,
    @location(4) color: vec4<f32>,
    @location(5) joints: vec4<u32>,
    @location(6) weights: vec4<f32>,
    @location(8) m0: vec4<f32>,
    @location(9) m1: vec4<f32>,
    @location(10) m2: vec4<f32>,
    @location(11) m3: vec4<f32>,
    @location(12) inst_meta: vec4<u32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    @location(1) world_normal: vec3<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) wave_crest: f32,
    @location(4) base_xz: vec2<f32>,
};

// Singola componente trochoidale di Gerstner 3D con filtro anti-aliasing di Nyquist per ottava.
fn gerstner_wave_weighted(
    xz: vec2<f32>,
    dir: vec2<f32>,
    steepness: f32,
    wavelength: f32,
    time: f32,
    weight: f32,
    d_pos: ptr<function, vec3<f32>>,
    d_nor: ptr<function, vec3<f32>>,
) {
    if (weight <= 0.001) {
        return;
    }
    let k = 6.2831853 / wavelength;
    let c = sqrt(9.81 / k);
    let d = normalize(dir);
    let f = k * (dot(d, xz) - c * time);
    let s_eff = steepness * weight;
    let a = s_eff / k;
    let cf = cos(f);
    let sf = sin(f);
    *d_pos += vec3<f32>(d.x * a * cf, a * sf, d.y * a * cf);
    *d_nor += vec3<f32>(-d.x * s_eff * cf, -s_eff * sf, -d.y * s_eff * cf);
}

// Normale, spostamento orbitale XZ e cresta analitiche Lagrangiane per-pixel dello stesso treno di
// 4 onde di Gerstner con filtro anti-aliasing di Nyquist basato sull'impronta reale in metri del
// pixel (`px_foot = max(|dpdx(base_xz)|, |dpdy(base_xz)|)`): zero bande di Moiré all'orizzonte!
fn eval_ocean_gerstner_pixel(
    base_xz: vec2<f32>,
    t: f32,
    view_dist: f32,
    px_foot: f32,
    pix_shoal: f32,
    out_crest: ptr<function, f32>,
    out_disp_xz: ptr<function, vec2<f32>>,
) -> vec3<f32> {
    var dp = vec3<f32>(0.0);
    var dn = vec3<f32>(0.0);
    let w1 = pix_shoal
        * smoothstep(18.0 * 0.36, 18.0 * 0.11, px_foot)
        * smoothstep(18.0 * 26.0, 18.0 * 7.0, view_dist);
    let w2 = pix_shoal
        * smoothstep(11.3 * 0.36, 11.3 * 0.11, px_foot)
        * smoothstep(11.3 * 25.0, 11.3 * 7.0, view_dist);
    let w3 = pix_shoal
        * smoothstep( 6.7 * 0.36,  6.7 * 0.11, px_foot)
        * smoothstep( 6.7 * 24.0,  6.7 * 6.5, view_dist);
    let w4 = pix_shoal
        * smoothstep( 3.4 * 0.36,  3.4 * 0.11, px_foot)
        * smoothstep( 3.4 * 22.0,  3.4 * 6.0, view_dist);
    gerstner_wave_weighted(base_xz, vec2<f32>( 0.86,  0.51), 0.14, 18.0, t * 0.95, w1, &dp, &dn);
    gerstner_wave_weighted(base_xz, vec2<f32>( 0.58, -0.81), 0.11, 11.3, t * 1.05, w2, &dp, &dn);
    gerstner_wave_weighted(base_xz, vec2<f32>(-0.32,  0.94), 0.08,  6.7, t * 1.15, w3, &dp, &dn);
    gerstner_wave_weighted(base_xz, vec2<f32>( 0.95, -0.22), 0.05,  3.4, t * 1.25, w4, &dp, &dn);
    *out_crest = clamp(dp.y * 2.8, 0.0, 1.0);
    *out_disp_xz = dp.xz;
    return normalize(vec3<f32>(dn.x, 1.0 + dn.y, dn.z));
}

@vertex
fn vs_water(v: VsIn) -> VsOut {
    let model = mat4x4<f32>(v.m0, v.m1, v.m2, v.m3);
    var world_p = (model * vec4<f32>(v.pos, 1.0)).xyz;
    let base_xz = world_p.xz;
    var world_n = normalize((mat3x3<f32>(v.m0.xyz, v.m1.xyz, v.m2.xyz)) * v.normal);

    let custom_kind = u32(mat.uv_off_domain.w + 0.5);
    let is_ocean = custom_kind == 1u && mat.custom_a.z > 0.5;
    var crest = 0.0;

    if (is_ocean) {
        let cam_d = distance(base_xz, frame.cam_pos_time.xz);
        // `v.color`: (shoal_costiero, passo_cella_m, surf_zone, 1.0).
        let shoal = clamp(v.color.x, 0.0, 1.0);
        let cell_m = max(v.color.y, 0.5);
        let surf_zone = clamp(v.color.z, 0.0, 1.0);
        let dist_fade = smoothstep(320.0, 48.0, cam_d) * select(0.0, 1.0, abs(v.pos.y) < 0.5);
        let t = frame.cam_pos_time.w;

        if (dist_fade > 0.002) {
            var dp = vec3<f32>(0.0);
            var dn = vec3<f32>(0.0);
            // Filtro di Nyquist per singola lunghezza d'onda: nessuna ottava viene mai campionata su
            // vertici più radi di ~1/3 di lunghezza d'onda, eliminando onde invertite o settori!
            let base_w = dist_fade * shoal;
            let w1 = base_w * smoothstep(18.0 * 0.36, 18.0 * 0.16, cell_m);
            let w2 = base_w * smoothstep(11.3 * 0.35, 11.3 * 0.16, cell_m);
            let w3 = base_w * smoothstep( 6.7 * 0.34,  6.7 * 0.16, cell_m);
            let w4 = base_w * smoothstep( 3.4 * 0.34,  3.4 * 0.16, cell_m);
            gerstner_wave_weighted(base_xz, vec2<f32>( 0.86,  0.51), 0.14, 18.0, t * 0.95, w1, &dp, &dn);
            gerstner_wave_weighted(base_xz, vec2<f32>( 0.58, -0.81), 0.11, 11.3, t * 1.05, w2, &dp, &dn);
            gerstner_wave_weighted(base_xz, vec2<f32>(-0.32,  0.94), 0.08,  6.7, t * 1.15, w3, &dp, &dn);
            gerstner_wave_weighted(base_xz, vec2<f32>( 0.95, -0.22), 0.05,  3.4, t * 1.25, w4, &dp, &dn);

            // Nessuna sinusoide finta separata: lo stesso identico treno di Gerstner prosegue fino
            // alla battigia, così ogni cresta che arriva dal mare risale la sabbia e si ritira nel
            // cavo successivo in sincronia ondulatoria perfetta!
            let horiz_scale = mix(1.0, 0.62, surf_zone);
            world_p += vec3<f32>(dp.x * horiz_scale, dp.y, dp.z * horiz_scale);
            world_n = normalize(vec3<f32>(dn.x, 1.0 + dn.y, dn.z));
            crest = clamp(dp.y * 2.8, 0.0, 1.0);
        }
    }

    var out: VsOut;
    out.clip_pos = frame.view_proj * vec4<f32>(world_p, 1.0);
    out.world_pos = world_p;
    out.world_normal = world_n;
    out.uv = v.uv;
    out.wave_crest = crest;
    out.base_xz = base_xz;
    return out;
}

fn view_depth_m(uv: vec2<f32>, raw_d: f32) -> f32 {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, raw_d, 1.0);
    let vp = frame.inv_proj * ndc;
    return -(vp.z / max(abs(vp.w), 1e-6));
}

// Micro-increspature capillari analitiche a 32-bit `f32` (6 treni incrociati non commensurabili):
// elimina al 100% i gradini di quantizzazione a 8-bit (`Rgba8Unorm`) che producevano anelli a
// curva di livello nei riflessi radenti del tramonto sull'acqua calma!
fn capillary_ripples_f32(p: vec2<f32>, t: f32, is_stream: bool) -> vec2<f32> {
    var g = vec2<f32>(0.0);
    if (is_stream) {
        let f1 = p.x * 8.4 + p.y * 5.2 - t * 4.6 + sin(p.y * 3.1 - t * 2.2) * 0.7;
        let f2 = -p.x * 11.7 + p.y * 7.9 - t * 6.1 + cos(p.x * 4.3 + t * 1.9) * 0.6;
        let f3 = p.x * 19.3 - p.y * 12.6 - t * 8.4;
        let f4 = p.x * 31.0 + p.y * 21.5 - t * 11.2;
        g += vec2<f32>(cos(f1) * 0.36, cos(f1) * 0.22);
        g += vec2<f32>(-cos(f2) * 0.30, cos(f2) * 0.20);
        g += vec2<f32>(cos(f3) * 0.18, -cos(f3) * 0.14);
        g += vec2<f32>(cos(f4) * 0.10, cos(f4) * 0.08);
    } else {
        let d1 = vec2<f32>(0.83, 0.56);
        let d2 = vec2<f32>(-0.61, 0.79);
        let d3 = vec2<f32>(0.37, -0.93);
        let d4 = vec2<f32>(0.96, -0.28);
        let d5 = vec2<f32>(-0.88, -0.47);
        let s1 = cos(dot(p, d1) * 3.7 - t * 1.85);
        let s2 = cos(dot(p, d2) * 6.1 - t * 2.35);
        let s3 = cos(dot(p, d3) * 10.3 + t * 2.95);
        let s4 = cos(dot(p, d4) * 16.9 - t * 3.70);
        let s5 = cos(dot(p, d5) * 26.7 + t * 4.45);
        g = d1 * (s1 * 0.26)
          + d2 * (s2 * 0.21)
          + d3 * (s3 * 0.15)
          + d4 * (s4 * 0.10)
          + d5 * (s5 * 0.06);
    }
    return g;
}
// Reticolo fine di caustiche solari (~35 cm) animate sul fondale sabbioso poco profondo!
fn water_caustics(xz: vec2<f32>, time: f32) -> f32 {
    let p1 = xz * 5.6 + vec2<f32>(time * 0.85, -time * 0.62);
    let p2 = xz * 7.3 + vec2<f32>(-time * 0.72, time * 0.94);
    let c1 = abs(sin(p1.x + sin(p1.y * 1.3)) + cos(p1.y + cos(p1.x * 1.2)));
    let c2 = abs(sin(p2.x - cos(p2.y * 1.4)) + cos(p2.y - sin(p2.x * 1.1)));
    let net = pow(clamp(1.0 - min(c1, c2) * 0.55, 0.0, 1.0), 4.0);
    return net;
}

fn henyey_greenstein_water(cos_theta: f32, g: f32) -> f32 {
    let g2 = g * g;
    return (1.0 - g2) / (4.0 * 3.14159265 * pow(max(1.0 + g2 - 2.0 * g * cos_theta, 1e-4), 1.5));
}

// Colore esatto della volta celeste sulla linea dell'orizzonte (`up = 0`) identico a `fs_sky`,
// così il mare lontano si fonde senza alcuno scalino cromatico con il cielo!
fn eval_sky_horizon_water(ray_dir: vec3<f32>) -> vec3<f32> {
    let sun_dir = normalize(frame.sun_dir_illum.xyz);
    let cos_sun = dot(normalize(vec3<f32>(ray_dir.x, 0.0, ray_dir.z) + vec3<f32>(1e-5, 0.0, 0.0)), sun_dir);
    let sun_elev = sun_dir.y;
    let day_factor = smoothstep(-0.12, 0.18, sun_elev);
    let sunset_factor = smoothstep(0.35, 0.02, abs(sun_elev)) * smoothstep(-0.14, 0.04, sun_elev);
    let mie_halo = henyey_greenstein_water(cos_sun, 0.76) * 0.45 * day_factor;
    let warm_horizon = vec3<f32>(1.0, 0.46, 0.16) * sunset_factor * (0.35 + 0.65 * max(0.0, cos_sun));
    return frame.sky_horizon.rgb + frame.sun_color_ambient.rgb * mie_halo + warm_horizon * 0.85;
}

// Screen-Space Reflections (SSR) contro il buffer HDR della scena + fallback atmosferico continuo!
fn sample_water_reflection(
    world_pos: vec3<f32>,
    r_dir: vec3<f32>,
    view_dist: f32,
    sky_fallback: vec3<f32>,
) -> vec3<f32> {
    let dist_fade = smoothstep(235.0, 75.0, view_dist);
    if (dist_fade <= 0.001) {
        return sky_fallback;
    }
    let view_start = (frame.view * vec4<f32>(world_pos, 1.0)).xyz;
    let view_r = normalize((frame.view * vec4<f32>(r_dir, 0.0)).xyz);
    if (view_r.z > 0.35) {
        return sky_fallback;
    }

    let dims = vec2<f32>(textureDimensions(scene_depth_tex));
    var step_len = 0.28;
    var prev_v = view_start;
    var cur_v = view_start;
    for (var i: u32 = 0u; i < 18u; i = i + 1u) {
        prev_v = cur_v;
        let cur_step = step_len;
        cur_v += view_r * cur_step;
        step_len *= 1.21;
        let clip = frame.proj * vec4<f32>(cur_v, 1.0);
        if (clip.w <= 0.05) {
            break;
        }
        let ndc = clip.xyz / clip.w;
        let suv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
        if (suv.x < 0.01 || suv.x > 0.99 || suv.y < 0.01 || suv.y > 0.99 || ndc.z >= 0.9995) {
            break;
        }
        let coord = vec2<i32>(clamp(suv * dims, vec2<f32>(0.0), dims - vec2<f32>(1.0)));
        let scene_raw_d = textureLoad(scene_depth_tex, coord, 0);
        if (scene_raw_d < 0.9995) {
            let scene_z = view_depth_m(suv, scene_raw_d);
            let ray_z = -cur_v.z;
            let diff = ray_z - scene_z;
            if (diff > 0.015 && diff < max(cur_step * 1.85, 0.85)) {
                // Raffinamento per bisezione binaria a 3 passi tra `prev_v` e `cur_v`: elimina al
                // 100% le bande a curva di livello (zebra-slicing) nei riflessi di moli, barche e rive!
                var lo_v = prev_v;
                var hi_v = cur_v;
                var hit_uv = suv;
                var hit_raw_d = scene_raw_d;
                var hit_diff = diff;
                for (var b: u32 = 0u; b < 3u; b = b + 1u) {
                    let mid_v = (lo_v + hi_v) * 0.5;
                    let m_clip = frame.proj * vec4<f32>(mid_v, 1.0);
                    let m_ndc = m_clip.xyz / max(m_clip.w, 1e-4);
                    let m_uv = clamp(
                        vec2<f32>(m_ndc.x * 0.5 + 0.5, 0.5 - m_ndc.y * 0.5),
                        vec2<f32>(0.002),
                        vec2<f32>(0.998),
                    );
                    let m_coord = vec2<i32>(clamp(m_uv * dims, vec2<f32>(0.0), dims - vec2<f32>(1.0)));
                    let m_raw = textureLoad(scene_depth_tex, m_coord, 0);
                    let m_diff = (-mid_v.z) - view_depth_m(m_uv, m_raw);
                    if (m_raw < 0.9995 && m_diff > 0.0) {
                        hi_v = mid_v;
                        hit_uv = m_uv;
                        hit_raw_d = m_raw;
                        hit_diff = m_diff;
                    } else {
                        lo_v = mid_v;
                    }
                }
                if (hit_diff < max(cur_step * 1.35, 0.65)) {
                    // Verifica geometrica 3D: accetta solo superfici realmente SOPRA il pelo dell'acqua!
                    let hit_w = frame.inv_view_proj * vec4<f32>(
                        hit_uv.x * 2.0 - 1.0,
                        1.0 - hit_uv.y * 2.0,
                        hit_raw_d,
                        1.0,
                    );
                    let hit_y = hit_w.y / max(abs(hit_w.w), 1e-6);
                    if (hit_y > world_pos.y + 0.06) {
                        let edge = smoothstep(
                            0.01,
                            0.14,
                            min(min(hit_uv.x, 1.0 - hit_uv.x), min(hit_uv.y, 1.0 - hit_uv.y)),
                        );
                        let hit_col = textureSampleLevel(scene_color_tex, linear_clamp_samp, hit_uv, 0.0).rgb;
                        return mix(sky_fallback, hit_col, edge * 0.88 * dist_fade);
                    }
                }
            }
        }
    }
    return sky_fallback;
}

@fragment
fn fs_water(in: VsOut, @builtin(front_facing) is_front: bool) -> @location(0) vec4<f32> {
    let custom_kind = u32(mat.uv_off_domain.w + 0.5);
    let is_stream = custom_kind == 2u;
    let is_ocean = custom_kind == 1u && mat.custom_a.z > 0.5;
    let time = frame.cam_pos_time.w;
    let view_dist = distance(frame.cam_pos_time.xyz, in.world_pos);

    let screen_uv = in.clip_pos.xy / vec2<f32>(max(frame.splat_cfg.z, 1.0), max(frame.splat_cfg.w, 1.0));
    let dims = vec2<f32>(textureDimensions(scene_depth_tex));
    let coord = vec2<i32>(clamp(screen_uv * dims, vec2<f32>(0.0), dims - vec2<f32>(1.0)));
    let bg_raw_d = textureLoad(scene_depth_tex, coord, 0);
    let bg_is_sky = bg_raw_d >= 0.9995;
    let bg_dist = view_depth_m(screen_uv, bg_raw_d);
    let surf_dist = view_depth_m(screen_uv, in.clip_pos.z);
    // Oltre `RING_HALF = 400 m` l'anello del fondale termina e il depth buffer contiene il cielo
    // (`bg_raw_d == 1.0`): fissiamo la profondità abissale a 32 m così Beer-Lambert è 100% continuo!
    let water_depth = select(max(bg_dist - surf_dist, 0.0), 32.0, is_ocean && bg_is_sky);

    let px_foot = max(length(dpdx(in.base_xz)), length(dpdy(in.base_xz)));

    // Per il mare calcoliamo normale, cresta e spostamento orbitale XZ delle 4 onde di Gerstner
    // per-pixel alla coordinata Lagrangiana `in.base_xz`, filtrando ogni ottava alla soglia di Nyquist!
    var pix_crest = in.wave_crest;
    var pix_disp_xz = vec2<f32>(0.0);
    var n = normalize(in.world_normal);
    if (is_ocean) {
        let pix_shoal = mix(0.38, 1.0, smoothstep(0.02, 2.20, water_depth));
        n = eval_ocean_gerstner_pixel(in.base_xz, time, view_dist, px_foot, pix_shoal, &pix_crest, &pix_disp_xz);
    }
    if (!is_front) {
        n = -n;
    }

    let flow_speed = select(0.42, max(mat.custom_a.x, 0.8) * 1.45, is_stream);
    let ripple_coord = select(in.base_xz, vec2<f32>(in.uv.x * 1.8, in.uv.y * 2.4), is_stream);
    let cap_rip = capillary_ripples_f32(ripple_coord, time * select(1.0, flow_speed, is_stream), is_stream);
    let detail_fade = select(
        smoothstep(2.2, 0.35, px_foot) * smoothstep(220.0, 24.0, view_dist) * mix(0.28, 1.0, smoothstep(0.02, 0.65, water_depth)),
        smoothstep(65.0, 12.0, view_dist),
        is_stream,
    );
    let detail_xz = cap_rip * select(0.11, 0.22, is_stream) * detail_fade;
    n = normalize(vec3<f32>(n.x + detail_xz.x, n.y, n.z + detail_xz.y));

    let to_player = in.world_pos.xz - frame.player_and_snow.xz;
    let p_dist = length(to_player);
    if (p_dist < 4.5 && abs(in.world_pos.y - frame.player_and_snow.y) < 1.6) {
        let rip = sin(p_dist * 11.0 - time * 7.5) * exp(-p_dist * 0.95) * 0.25;
        let pdir = normalize(to_player + vec2<f32>(1e-4));
        n = normalize(n + vec3<f32>(pdir.x * rip, 0.0, pdir.y * rip));
    }

    // Rifrazione distorta dalle onde (verificando che il campione distorto sia davvero SOTTO l'acqua!).
    let refract_off = n.xz * clamp(water_depth * 0.032, 0.0, 0.038);
    let refr_uv = clamp(screen_uv + refract_off, vec2<f32>(0.002), vec2<f32>(0.998));
    let refr_coord = vec2<i32>(clamp(refr_uv * dims, vec2<f32>(0.0), dims - vec2<f32>(1.0)));
    let refr_raw_d = textureLoad(scene_depth_tex, refr_coord, 0);
    let refr_is_sky = refr_raw_d >= 0.9995;
    let valid_refr = !refr_is_sky && view_depth_m(refr_uv, refr_raw_d) > surf_dist - 0.02;
    let final_refr_uv = select(screen_uv, refr_uv, valid_refr);
    var seabed_col = select(
        textureSampleLevel(scene_color_tex, linear_clamp_samp, final_refr_uv, 0.0).rgb,
        vec3<f32>(0.003, 0.014, 0.022),
        is_ocean && (bg_is_sky || (!valid_refr && refr_is_sky)),
    );

    let astro_sun_w = normalize(frame.sun_dir_illum.xyz);
    let is_moon_w = frame.sun_dir_illum.w < 0.0;
    let sun_l = select(astro_sun_w, -astro_sun_w, is_moon_w);
    let dir_mag_w = abs(frame.sun_dir_illum.w);
    let sun_rad = frame.sun_color_ambient.rgb * dir_mag_w;
    let v = normalize(frame.cam_pos_time.xyz - in.world_pos);

    // Caustiche solari fisiche (irradianza focalizzata proporzionale all'albedo del fondale
    // `seabed_col`, così sabbia e ciottoli chiari brillano d'oro mentre la roccia bagnata scura
    // non diventa mai una griglia bianca artificiale!).
    let caust_min_d = select(0.08, 0.05, is_stream);
    let caust_full_d = select(0.38, 0.22, is_stream);
    if (!is_moon_w && water_depth > caust_min_d && water_depth < 5.5 && sun_l.y > 0.05 && view_dist < 42.0) {
        let bed_xz = in.world_pos.xz - (sun_l.xz / max(sun_l.y, 0.25)) * min(water_depth, 3.0);
        let caust = water_caustics(bed_xz * select(1.0, 1.25, is_stream), time * select(1.0, 1.3, is_stream))
            * smoothstep(5.5, 0.5, water_depth)
            * smoothstep(caust_min_d, caust_full_d, water_depth)
            * smoothstep(42.0, 10.0, view_dist);
        seabed_col += (seabed_col * 0.46 + vec3<f32>(0.016)) * sun_rad * caust * select(1.0, 0.62, is_stream);
    }

    // Assorbimento volumetrico fisico di Beer-Lambert: acqua sorgiva cristallina per il ruscello
    // (lascia vedere nitidamente i ciottoli bagnati del letto) e turchese/blu profondo per il mare.
    let sigma = select(vec3<f32>(0.46, 0.14, 0.085), vec3<f32>(0.42, 0.15, 0.10), is_stream);
    let transmittance = exp(-sigma * water_depth * select(1.0, 0.85, is_stream));
    let deep_scatter_tint = select(vec3<f32>(0.015, 0.085, 0.135), vec3<f32>(0.014, 0.062, 0.072), is_stream);
    let sky_amb = mix(frame.sky_horizon.rgb, frame.sky_zenith.rgb, 0.5) * frame.sun_color_ambient.w;
    let sss_wave = vec3<f32>(0.04, 0.28, 0.26) * pow(max(dot(v, -sun_l), 0.0), 3.0) * (pix_crest + 0.25) * dir_mag_w * 0.45 * smoothstep(0.0, 0.45, water_depth);
    let body_water = deep_scatter_tint * (sky_amb * 1.4 + sun_rad * max(sun_l.y, 0.0) * 0.22) + sss_wave;
    let refracted = seabed_col * transmittance + body_water * (vec3<f32>(1.0) - transmittance);

    // Riflessione Fresnel fisica (IOR acqua = 1.333 -> F0 = 0.02 -> 1.0 all'angolo radente!):
    // sul ruscello `film_fade` sfuma su 26 cm per eliminare ogni gradino dei triangoli del terreno da 0.5 m.
    let nov = max(dot(n, v), 1e-4);
    let film_fade = smoothstep(0.0, select(0.09, 0.26, is_stream), water_depth);
    let fresnel = clamp(0.02 + 0.98 * pow(1.0 - nov, 5.0), 0.02, 1.0) * film_fade;
    let r_dir = reflect(-v, n);
    let horizon_sky = eval_sky_horizon_water(r_dir);
    let zenith_sky = frame.sky_zenith.rgb;
    let sky_refl = mix(
        horizon_sky,
        zenith_sky,
        pow(clamp(r_dir.y, 0.0, 1.0), 0.44)
    );
    let refl_col = sample_water_reflection(in.world_pos, r_dir, view_dist, sky_refl);

    // Riflesso speculare solare scintillante con filtraggio LEADR della varianza delle onde lontane!
    let h = normalize(v + sun_l);
    let noh = max(dot(n, h), 0.0);
    let dist_rough = mix(0.032, 0.115, smoothstep(0.8, 7.5, px_foot));
    let sun_glint = d_ggx_water(noh, dist_rough) * 0.25 * sun_rad * max(dot(n, sun_l), 0.0) * film_fade;

    // La schiuma oscilla avanti e indietro trascinata dallo spostamento orbitale reale `pix_disp_xz`
    // delle 4 onde di Gerstner, con trama organica a 3 direzioni non ortogonali (zero griglia a pois!).
    let foam_xz = in.base_xz + pix_disp_xz * 1.35;
    let warp_f = sin(foam_xz.x * 0.47 + foam_xz.y * 0.61 + time * 0.28) * 0.62
        + cos(foam_xz.x * 1.19 - foam_xz.y * 0.93 - time * 0.34) * 0.34;
    let d_a = dot(foam_xz, vec2<f32>(0.86, 0.51)) * 2.4 + warp_f * 1.8;
    let d_b = dot(foam_xz, vec2<f32>(-0.42, 0.91)) * 2.9 - warp_f * 1.5;
    let d_c = dot(foam_xz, vec2<f32>(0.61, -0.79)) * 4.3 + warp_f * 1.2;
    let foam_lace = clamp((sin(d_a) * 0.42 + cos(d_b) * 0.35 + sin(d_c) * 0.23) * 0.5 + 0.5, 0.0, 1.0);
    let foam_fine = clamp((sin(d_b * 2.6 + cos(d_a * 2.1)) * 0.5 + 0.5), 0.0, 1.0);
    let foam_tex = clamp(foam_lace * 0.66 + foam_fine * 0.34, 0.0, 1.0);
    var foam = 0.0;
    if (is_stream) {
        // Ruscello sorgivo fotografico: sottili scie aerate solo nelle rapide ripide e un velo
        // leggerissimo lungo i sassi usando la coordinata trasversale continua `in.uv.x` (zero scalini!).
        let flow_rib = sin(in.uv.x * 22.0 + warp_f * 2.4) * 0.5 + 0.5;
        let bubble_lace = smoothstep(
            0.58,
            0.92,
            (sin(in.uv.y * 28.0 - time * flow_speed * 5.2 + warp_f * 2.6) * 0.5 + 0.5) * 0.65
                + flow_rib * 0.35,
        );
        let bank_dist = min(abs(in.uv.x), abs(1.0 - in.uv.x));
        let bank_foam = smoothstep(0.14, 0.02, bank_dist)
            * smoothstep(0.32, 0.05, water_depth)
            * bubble_lace
            * select(1.0, 0.0, in.uv.x < -0.05 || in.uv.x > 1.05);
        let rapid_foam = smoothstep(0.50, 0.85, abs(detail_xz.x) + abs(detail_xz.y))
            * bubble_lace
            * (0.14 + 0.38 * clamp(mat.custom_a.y, 0.0, 1.0));
        foam = clamp(bank_foam * 0.24 + rapid_foam, 0.0, 0.52)
            * smoothstep(0.0, 0.14, water_depth);
    } else {
        // Sulla battigia il labbro di schiuma si espande e spumeggia quando arriva la cresta di
        // Gerstner (`pix_crest`) e si assottiglia quando l'onda si ritira nel cavo!
        let swash_reach = mix(0.11, 0.26, pix_crest);
        let swash_lace = smoothstep(swash_reach, 0.012, water_depth)
            * smoothstep(0.46 - pix_crest * 0.14, 0.85, foam_tex)
            * (0.46 + 0.42 * pix_crest);
        let shoal_boost = smoothstep(2.10, 0.35, water_depth) * smoothstep(0.06, 0.36, water_depth);
        let crest_breaker = smoothstep(0.50 - shoal_boost * 0.15, 0.90, pix_crest + foam_lace * 0.24)
            * (0.34 + 0.42 * shoal_boost)
            * smoothstep(0.34, 0.80, foam_tex)
            * smoothstep(380.0, 50.0, view_dist);
        foam = clamp(max(swash_lace, crest_breaker), 0.0, 0.88)
            * smoothstep(0.0, 0.032, water_depth);
    }
    // Schiuma aerata bianca luminosa in HDR (mai più scura del riflesso celeste di Fresnel!).
    let foam_lit = vec3<f32>(0.94, 0.96, 0.98) * (sky_amb * 1.45 + sun_rad * max(sun_l.y, 0.12) * 0.72);

    var color = mix(refracted, refl_col, fresnel) + sun_glint;
    color = mix(color, foam_lit, foam);

    // Sfumatura continua sulla battigia e sulle sponde del ruscello (`0.26 m` per assorbire i
    // triangoli da `0.5 m` dell'alveo senza scalini poligonali!): a `water_depth -> 0` l'alfa scende a zero.
    let edge_alpha = smoothstep(0.0, select(0.085, 0.26, is_stream), water_depth);

    let fog_d = frame.fog_color_density.w;
    var atmo_horizon = eval_sky_horizon_water(-v);
    if (fog_d > 1e-6) {
        let fog_a = 1.0 - exp(-fog_d * view_dist);
        let sun_align = max(dot(-v, sun_l), 0.0);
        let fog_col = frame.fog_color_density.rgb
            + frame.fog_inscatter.rgb * (pow(sun_align, max(frame.fog_inscatter.w, 2.0)) * 0.55);
        // Col sereno la foschia lontana converge monotonicamente al colore esatto dell'orizzonte
        // celeste `eval_sky_horizon_water` (sia di giorno sia al chiaro di luna, zero bande!);
        // con nebbia fitta o pioggia prevale la cappa meteorologica `fog_col`.
        let heavy_weather = clamp((fog_d - 0.0008) * 140.0, 0.0, 1.0);
        atmo_horizon = mix(atmo_horizon, fog_col, heavy_weather);
        color = mix(color, atmo_horizon, clamp(fog_a, 0.0, 1.0));
    }

    return vec4<f32>(max(color, vec3<f32>(0.0)), clamp(edge_alpha, 0.0, 1.0));
}

fn d_ggx_water(noh: f32, a: f32) -> f32 {
    let a2 = a * a;
    let d = (noh * a2 - noh) * noh + 1.0;
    return a2 / max(3.14159265 * d * d, 1e-6);
}
"#;
