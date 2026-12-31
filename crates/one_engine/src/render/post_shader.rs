//! Shader WGSL per il post-processing HDR cinematografico di OneEngine:
//! - Bloom fisico Dual-Kawase a 5 livelli con prefiltro anti-firefly di Karis
//! - GTAO (Ground-Truth Screen-Space Ambient Occlusion) multi-campione dalla depth buffer
//! - God-Rays volumetrici crepuscolari con occlusione solare sullo schermo
//! - Auto-esposizione morbida + Tonemapping filmico **AgX** (Troy Sobotka Punchy/Golden)
//! - Anti-aliasing morfologico FXAA/SMAA + Contrast Adaptive Sharpening (CAS) + Dithering IGN.

pub const BLOOM_WGSL: &str = r#"
struct BloomParams {
    texel_size: vec2<f32>,
    threshold: f32,
    intensity: f32,
};

@group(0) @binding(0) var<uniform> params: BloomParams;
@group(0) @binding(1) var src_tex: texture_2d<f32>;
@group(0) @binding(2) var lin_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vi: u32) -> VsOut {
    var out: VsOut;
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

fn soft_prefilter(c: vec3<f32>, threshold: f32) -> vec3<f32> {
    let br = max(max(c.r, c.g), c.b);
    let knee = threshold * 0.55 + 1e-4;
    let soft = clamp(br - threshold + knee, 0.0, 2.0 * knee);
    let contrib = (soft * soft) / (4.0 * knee) + max(br - threshold, 0.0);
    return c * (contrib / max(br, 1e-4));
}

@fragment
fn fs_prefilter_downsample(in: VsOut) -> @location(0) vec4<f32> {
    let d = params.texel_size;
    let c0 = textureSampleLevel(src_tex, lin_samp, in.uv, 0.0).rgb;
    let c1 = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x, -d.y), 0.0).rgb;
    let c2 = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x, -d.y), 0.0).rgb;
    let c3 = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x,  d.y), 0.0).rgb;
    let c4 = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x,  d.y), 0.0).rgb;

    // Media pesata di Karis per sopprimere i firefly speculari da 1 pixel.
    let w0 = 1.0 / (1.0 + luma(c0));
    let w1 = 1.0 / (1.0 + luma(c1));
    let w2 = 1.0 / (1.0 + luma(c2));
    let w3 = 1.0 / (1.0 + luma(c3));
    let w4 = 1.0 / (1.0 + luma(c4));
    let avg = (c0 * w0 * 4.0 + c1 * w1 + c2 * w2 + c3 * w3 + c4 * w4)
            / (w0 * 4.0 + w1 + w2 + w3 + w4);
    let filtered = min(soft_prefilter(avg, params.threshold), vec3<f32>(48.0));
    return vec4<f32>(filtered, 1.0);
}

@fragment
fn fs_downsample(in: VsOut) -> @location(0) vec4<f32> {
    let d = params.texel_size;
    let a = textureSampleLevel(src_tex, lin_samp, in.uv, 0.0).rgb * 4.0;
    let b = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x, -d.y), 0.0).rgb;
    let c = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x, -d.y), 0.0).rgb;
    let e = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x,  d.y), 0.0).rgb;
    let f = textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x,  d.y), 0.0).rgb;
    return vec4<f32>((a + b + c + e + f) / 8.0, 1.0);
}

@fragment
fn fs_upsample(in: VsOut) -> @location(0) vec4<f32> {
    // Filtro tent 3x3 Dual-Kawase morbido (somma additiva sul mip superiore).
    let d = params.texel_size * 1.25;
    var s = textureSampleLevel(src_tex, lin_samp, in.uv, 0.0).rgb * 4.0;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x,  0.0), 0.0).rgb * 2.0;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x,  0.0), 0.0).rgb * 2.0;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( 0.0, -d.y), 0.0).rgb * 2.0;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( 0.0,  d.y), 0.0).rgb * 2.0;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x, -d.y), 0.0).rgb;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x, -d.y), 0.0).rgb;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>(-d.x,  d.y), 0.0).rgb;
    s += textureSampleLevel(src_tex, lin_samp, in.uv + vec2<f32>( d.x,  d.y), 0.0).rgb;
    return vec4<f32>((s / 16.0) * params.intensity, 1.0);
}
"#;

pub const POST_COMPOSITE_WGSL: &str = r#"
struct PostUniforms {
    inv_proj: mat4x4<f32>,
    texel_size: vec2<f32>,
    sun_screen_uv: vec2<f32>,
    sun_color_and_vis: vec4<f32>,   // rgb = colore raggi solari, w = visibilità * god_rays_strength
    params0: vec4<f32>,             // x = bloom_intensity, y = gtao_strength, z = cas_sharpness, w = exposure
    params1: vec4<f32>,             // x = tonemap_mode (0=None,1=AgX,2=ACES), y = fxaa_enabled, z = dither_enabled, w = is_srgb_target
    z_params: vec4<f32>,            // x = near, y = far, z = time, w = aspect
};

@group(0) @binding(0) var<uniform> post: PostUniforms;
@group(0) @binding(1) var hdr_tex: texture_2d<f32>;
@group(0) @binding(2) var bloom_tex: texture_2d<f32>;
@group(0) @binding(3) var depth_tex: texture_depth_2d;
@group(0) @binding(4) var lin_samp: sampler;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_fullscreen(@builtin(vertex_index) vi: u32) -> VsOut {
    var out: VsOut;
    let x = f32((vi << 1u) & 2u);
    let y = f32(vi & 2u);
    out.pos = vec4<f32>(x * 2.0 - 1.0, 1.0 - y * 2.0, 0.0, 1.0);
    out.uv = vec2<f32>(x, y);
    return out;
}

fn ign_noise(px: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

fn view_pos_from_depth(uv: vec2<f32>, raw_d: f32) -> vec3<f32> {
    let ndc = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, raw_d, 1.0);
    let v = post.inv_proj * ndc;
    return v.xyz / max(abs(v.w), 1e-6);
}

fn fetch_raw_depth(uv: vec2<f32>) -> f32 {
    let dims = vec2<f32>(textureDimensions(depth_tex));
    let coord = vec2<i32>(clamp(uv * dims, vec2<f32>(0.0), dims - vec2<f32>(1.0)));
    return textureLoad(depth_tex, coord, 0);
}

// --- Dual-Scale Ground-Truth Horizon Screen-Space Ambient Occlusion (GTAO) ---
fn compute_gtao(uv: vec2<f32>, px: vec2<f32>) -> f32 {
    let strength = post.params0.y;
    if (strength <= 0.001) {
        return 1.0;
    }
    let center_d = fetch_raw_depth(uv);
    if (center_d >= 0.9998) {
        return 1.0;
    }
    let p_c = view_pos_from_depth(uv, center_d);
    let dist = -p_c.z;
    if (dist > 115.0 || dist < 0.12) {
        return 1.0;
    }

    // Ricostruzione normale in spazio vista dai campioni adiacenti più continui (anti-halo sui bordi).
    let du = vec2<f32>(post.texel_size.x, 0.0);
    let dv = vec2<f32>(0.0, post.texel_size.y);
    let pr = view_pos_from_depth(uv + du, fetch_raw_depth(uv + du)) - p_c;
    let pl = p_c - view_pos_from_depth(uv - du, fetch_raw_depth(uv - du));
    let pu = view_pos_from_depth(uv - dv, fetch_raw_depth(uv - dv)) - p_c;
    let pd = p_c - view_pos_from_depth(uv + dv, fetch_raw_depth(uv + dv));
    let dx = select(pl, pr, dot(pr, pr) < dot(pl, pl));
    let dy = select(pd, pu, dot(pu, pu) < dot(pd, pd));
    let n_view = normalize(cross(dx, dy));

    // Doppia scala a 6 direzioni (risoluzione angolare 60°, varianza ridotta di 2.25×):
    // 1) micro-contatto ravvicinato (scarpe sul terreno, ruote, botti, selciato, coppi, pieghe),
    // 2) occlusione d'orizzonte architettonica e botanica (angoli stanze, sottogronda, chiome).
    let jitter = ign_noise(px + vec2<f32>(17.0, 31.0));
    let base_angle = ign_noise(px) * 1.04719755;
    let screen_r_macro = clamp(0.92 / max(dist, 0.45), 0.0035, 0.056);
    let screen_r_micro = clamp(0.15 / max(dist, 0.32), 0.0014, 0.016);

    var occ_micro = 0.0;
    var occ_macro = 0.0;
    for (var dir_i: u32 = 0u; dir_i < 6u; dir_i = dir_i + 1u) {
        let phi = base_angle + f32(dir_i) * 1.04719755;
        let dir_uv = vec2<f32>(cos(phi), sin(phi) * post.z_params.w);

        // Campione 0: micro-occlusione di contatto al suolo (scarpe, zampe, infissi, gradini, sassi).
        let uv_mi = uv + dir_uv * (screen_r_micro * (0.52 + 0.44 * jitter));
        let sd_mi = fetch_raw_depth(uv_mi);
        if (sd_mi < 0.9999) {
            let diff_mi = view_pos_from_depth(uv_mi, sd_mi) - p_c;
            let len_mi = length(diff_mi);
            if (len_mi > 0.010 && len_mi < 0.32) {
                let h_mi = max(0.0, dot(n_view, diff_mi / len_mi) - 0.085);
                let f_mi = 1.0 - smoothstep(0.07, 0.32, len_mi);
                occ_micro += h_mi * f_mi;
            }
        }

        // Campioni 1..2: occlusione d'orizzonte media e larga (angoli architettonici, mobili, rocce).
        for (var s: u32 = 1u; s <= 2u; s = s + 1u) {
            let t_step = (f32(s) - 0.36 + 0.36 * jitter) * 0.5;
            let suv = uv + dir_uv * (screen_r_macro * t_step);
            let sd = fetch_raw_depth(suv);
            if (sd < 0.9999) {
                let diff = view_pos_from_depth(suv, sd) - p_c;
                let len = length(diff);
                if (len > 0.03 && len < 1.80) {
                    let horizon = max(0.0, dot(n_view, diff / len) - 0.10);
                    let falloff = 1.0 - smoothstep(0.42, 1.80, len);
                    occ_macro += horizon * falloff;
                }
            }
        }
    }
    let ao_mi = 1.0 - clamp((occ_micro / 6.0) * 1.82 * strength, 0.0, 0.58);
    let ao_ma = 1.0 - clamp((occ_macro / 12.0) * 2.15 * strength, 0.0, 0.70);
    let ao = min(ao_mi, ao_ma) * mix(1.0, max(ao_mi, ao_ma), 0.38);
    let dist_fade = smoothstep(115.0, 68.0, dist);
    return mix(1.0, ao, dist_fade);
}

// --- Raggi crepuscolari volumetrici (God-Rays) verso il disco solare ---
fn compute_god_rays(uv: vec2<f32>, px: vec2<f32>) -> vec3<f32> {
    let vis = post.sun_color_and_vis.w;
    if (vis <= 0.002) {
        return vec3<f32>(0.0);
    }
    let to_sun = post.sun_screen_uv - uv;
    let sun_dist = length(to_sun * vec2<f32>(post.z_params.w, 1.0));
    if (sun_dist > 1.45) {
        return vec3<f32>(0.0);
    }
    let step_uv = to_sun / 16.0;
    var cur_uv = uv + step_uv * ign_noise(px);
    var accum = 0.0;
    var decay = 1.0;
    for (var i: u32 = 0u; i < 16u; i = i + 1u) {
        cur_uv += step_uv;
        if (cur_uv.x >= 0.0 && cur_uv.x <= 1.0 && cur_uv.y >= 0.0 && cur_uv.y <= 1.0) {
            let d = fetch_raw_depth(cur_uv);
            let sky_open = select(0.0, 1.0, d >= 0.9994);
            accum += sky_open * decay;
        }
        decay *= 0.935;
    }
    let radial = pow(max(0.0, 1.0 - sun_dist / 1.45), 1.85);
    return post.sun_color_and_vis.rgb * (accum / 16.0) * radial * vis;
}

// --- Tonemapping Filmico AgX (Troy Sobotka + Golden Punchy Look) ---
fn agx_default_contrast_approx(x: vec3<f32>) -> vec3<f32> {
    let x2 = x * x;
    let x4 = x2 * x2;
    return 15.5 * x4 * x2
         - 40.14 * x4 * x
         + 31.96 * x4
         - 6.868 * x2 * x
         + 0.4298 * x2
         + 0.1191 * x
         - 0.00232;
}

fn tonemap_agx(hdr: vec3<f32>) -> vec3<f32> {
    let agx_in = mat3x3<f32>(
        vec3<f32>(0.842479062253094, 0.0423282422610123, 0.0423756549057051),
        vec3<f32>(0.0784335999999992, 0.878468636469772, 0.0784336),
        vec3<f32>(0.0792237451477643, 0.0791661274605434, 0.879142973793104)
    );
    let agx_out = mat3x3<f32>(
        vec3<f32>(1.19687900512017, -0.0528968517574562, -0.0529716355144438),
        vec3<f32>(-0.0980208811401368, 1.15190312990417, -0.0980434501171241),
        vec3<f32>(-0.0990297440797205, -0.0989611768448433, 1.15107367264116)
    );

    var val = agx_in * max(hdr, vec3<f32>(1e-6));
    let min_ev = -12.47393;
    let max_ev = 4.026069;
    val = clamp(log2(val), vec3<f32>(min_ev), vec3<f32>(max_ev));
    val = (val - min_ev) / (max_ev - min_ev);
    val = agx_default_contrast_approx(val);

    // Look "Punchy Natural": recupero saturazione naturale e contrasto micro-tonale cinematografico.
    let lw = vec3<f32>(0.2126, 0.7152, 0.0722);
    let luma_v = dot(val, lw);
    val = luma_v + (val - luma_v) * 1.16;
    val = pow(max(val, vec3<f32>(0.0)), vec3<f32>(1.08));

    val = agx_out * val;
    // `agx_default_contrast_approx` lavora già in curva percettiva (~gamma 2.2), la riportiamo a lineare.
    return pow(clamp(val, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(2.2));
}

fn tonemap_aces(x: vec3<f32>) -> vec3<f32> {
    let a = 2.51;
    let b = 0.03;
    let c = 2.43;
    let d = 0.59;
    let e = 0.14;
    return clamp((x * (a * x + b)) / (x * (c * x + d) + e), vec3<f32>(0.0), vec3<f32>(1.0));
}

fn sample_scene_composited(uv: vec2<f32>, ao: f32, god_rays: vec3<f32>) -> vec3<f32> {
    var hdr = textureSampleLevel(hdr_tex, lin_samp, uv, 0.0).rgb;
    // GTAO multi-bounce cromatico di Jimenez: preserva il calore del legno, della pelle e della pietra
    // negli angoli mantenendo al contempo l'ombra di contatto sotto piedi, ruote, sassi e tegole.
    let lum = max(dot(hdr, vec3<f32>(0.2126, 0.7152, 0.0722)), 1e-4);
    let direct_mask = clamp(lum * 0.20, 0.0, 0.44);
    let eff_ao = mix(ao, 1.0, direct_mask);
    let chroma_est = clamp(hdr / (lum + 0.32), vec3<f32>(0.06), vec3<f32>(0.84));
    let multi_bounce_ao = vec3<f32>(eff_ao) / (vec3<f32>(1.0) - chroma_est * (1.0 - eff_ao) * 0.65);
    hdr *= multi_bounce_ao;
    if (post.params0.x > 0.001) {
        let bl = textureSampleLevel(bloom_tex, lin_samp, uv, 0.0).rgb;
        hdr += bl * post.params0.x;
    }
    hdr += god_rays;
    // Sottile caduta ottica fisica della lente (`cos^4 theta`, ~5.5% ai bordi in HDR lineare prima di AgX).
    let lens_c = (uv - vec2<f32>(0.5)) * vec2<f32>(1.0, 1.0 / max(post.z_params.w, 1.0));
    let cos2_inv = 1.0 + dot(lens_c, lens_c) * 0.065;
    let lens_falloff = 1.0 / (cos2_inv * cos2_inv);
    hdr *= post.params0.w * mix(1.0, lens_falloff, clamp(post.params0.y, 0.0, 1.0)); // Auto-esposizione + lente

    let mode = post.params1.x;
    if (mode < 0.5) {
        return clamp(hdr, vec3<f32>(0.0), vec3<f32>(1.0));
    } else if (mode < 1.5) {
        return tonemap_agx(hdr);
    } else {
        return tonemap_aces(hdr);
    }
}

fn luma_lin(c: vec3<f32>) -> f32 {
    return sqrt(max(0.0, dot(c, vec3<f32>(0.2126, 0.7152, 0.0722))));
}

fn linear_to_srgb_vec(c: vec3<f32>) -> vec3<f32> {
    let lo = c * 12.92;
    let hi = 1.055 * pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.4)) - 0.055;
    return select(lo, hi, c > vec3<f32>(0.0031308));
}

@fragment
fn fs_composite(in: VsOut) -> @location(0) vec4<f32> {
    let px = in.pos.xy;
    let d = post.texel_size;
    let ao = compute_gtao(in.uv, px);
    let god_rays = compute_god_rays(in.uv, px);

    var c = sample_scene_composited(in.uv, ao, god_rays);

    // Anti-aliasing morfologico sui bordi ad alto contrasto + Contrast Adaptive Sharpening (CAS).
    let cn = sample_scene_composited(in.uv + vec2<f32>( 0.0, -d.y), ao, god_rays);
    let cs = sample_scene_composited(in.uv + vec2<f32>( 0.0,  d.y), ao, god_rays);
    let cw = sample_scene_composited(in.uv + vec2<f32>(-d.x,  0.0), ao, god_rays);
    let ce = sample_scene_composited(in.uv + vec2<f32>( d.x,  0.0), ao, god_rays);

    if (post.params1.y > 0.5) {
        let lc = luma_lin(c);
        let ln = luma_lin(cn);
        let ls = luma_lin(cs);
        let lw = luma_lin(cw);
        let le = luma_lin(ce);
        let lmin = min(lc, min(min(ln, ls), min(lw, le)));
        let lmax = max(lc, max(max(ln, ls), max(lw, le)));
        let range = lmax - lmin;
        if (range > max(0.0312, lmax * 0.11)) {
            let dir_x = -((ln) - (ls));
            let dir_y =  ((lw) - (le));
            let rcp_dir = 1.0 / (min(abs(dir_x), abs(dir_y)) + max(range * 0.125, 1e-4));
            let span = clamp(vec2<f32>(dir_x, dir_y) * rcp_dir, vec2<f32>(-4.0), vec2<f32>(4.0)) * d;
            let ca = 0.5 * (
                sample_scene_composited(in.uv + span * (-0.16667), ao, god_rays) +
                sample_scene_composited(in.uv + span * ( 0.16667), ao, god_rays)
            );
            let cb = ca * 0.5 + 0.25 * (
                sample_scene_composited(in.uv + span * (-0.5), ao, god_rays) +
                sample_scene_composited(in.uv + span * ( 0.5), ao, god_rays)
            );
            let lb = luma_lin(cb);
            c = select(cb, ca, lb < lmin || lb > lmax);
        }
    }

    // AMD FidelityFX Contrast Adaptive Sharpening (CAS) sui micro-dettagli di texture ed erba.
    let sharp = post.params0.z;
    if (sharp > 0.005) {
        let mn = min(c, min(min(cn, cs), min(cw, ce)));
        let mx = max(c, max(max(cn, cs), max(cw, ce)));
        let amp = sqrt(clamp(min(mn, vec3<f32>(1.0) - mx) / max(mx, vec3<f32>(1e-4)), vec3<f32>(0.0), vec3<f32>(1.0)));
        let w = -amp / mix(vec3<f32>(8.0), vec3<f32>(5.0), vec3<f32>(clamp(sharp, 0.0, 1.0)));
        c = clamp((c + (cn + cs + cw + ce) * w) / (vec3<f32>(1.0) + 4.0 * w), vec3<f32>(0.0), vec3<f32>(1.0));
    }

    if (post.params1.z > 0.5) {
        let dither = (ign_noise(px) - 0.5) / 255.0;
        c = clamp(c + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0));
    }

    if (post.params1.w < 0.5) {
        c = linear_to_srgb_vec(c);
    }
    return vec4<f32>(c, 1.0);
}
"#;

pub const GIZMO_LINE_WGSL: &str = r#"
struct ViewProj {
    vp: mat4x4<f32>,
};
@group(0) @binding(0) var<uniform> view: ViewProj;

struct VsIn {
    @location(0) pos: vec3<f32>,
    @location(1) color: vec4<f32>,
};

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) color: vec4<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    var out: VsOut;
    out.clip_pos = view.vp * vec4<f32>(v.pos, 1.0);
    out.color = v.color;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    return in.color;
}
"#;
