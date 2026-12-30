// Estensione del materiale dell'acqua marina, della schiuma di riva e dei dischi celesti (ADR 0061):
// - mare (params.w = 0): onde multi-scala Gerstner + increspature capillari senza griglia ripetuta,
//   assorbimento fisico Beer-Lambert dalla riva turchese al blu profondo, riflesso di Fresnel e
//   opacità crescente con la distanza (params.x..params.y metri);
// - dischi celesti di riserva (params.w = 1): taglio sotto l'orizzonte marino;
// - schiuma di battigia (params.w = 2): treni d'onda frangenti e merletto cellulare animato lungo
//   la riva (params.x = velocità onde, 0 con le onde spente).
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> params: vec4<f32>;

fn hash2(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash2(i), hash2(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash2(i + vec2<f32>(0.0, 1.0)), hash2(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

fn fbm2(p: vec2<f32>) -> f32 {
    let m = mat2x2<f32>(0.80, -0.60, 0.60, 0.80);
    var q = p;
    var s = 0.50 * noise2(q);
    q = m * q * 2.03 + vec2<f32>(1.7, 9.2);
    s += 0.32 * noise2(q);
    q = m * q * 2.07 + vec2<f32>(8.3, 2.8);
    s += 0.18 * noise2(q);
    return s;
}

// Pendenza analitica di onde trocoidali/Gerstner incommensurabili + increspature capillari,
// smorzate per banda con la distanza così non compare alcuna piastrella né aliasing all'orizzonte.
fn ocean_slope(pos: vec2<f32>, t: f32, across: f32, depth_n: f32) -> vec2<f32> {
    let swell_fade = 1.0 - smoothstep(140.0, 650.0, across);
    let chop_fade = 1.0 - smoothstep(45.0, 210.0, across);
    let micro_fade = 1.0 - smoothstep(14.0, 68.0, across);
    // In acqua bassissima le onde lunghe si smorzano leggermente mentre si increspano.
    let shoal = 0.45 + 0.55 * smoothstep(0.0, 0.35, depth_n);

    var grad = vec2<f32>(0.0);

    // 1. Onde lunghe di mareggiata (tre direzioni a rapporti aurei, non periodiche).
    let d1 = vec2<f32>(0.883, 0.469);
    let ph1 = dot(pos, d1) * 0.295 - t * 1.38;
    let w1 = cos(ph1) * (1.0 + 0.32 * sin(ph1));
    grad += d1 * w1 * 0.052 * shoal * swell_fade;

    let d2 = vec2<f32>(0.612, -0.791);
    let ph2 = dot(pos, d2) * 0.537 - t * 1.86 + 1.7;
    let w2 = cos(ph2) * (1.0 + 0.28 * sin(ph2));
    grad += d2 * w2 * 0.044 * shoal * swell_fade;

    let d3 = vec2<f32>(-0.324, 0.946);
    let ph3 = dot(pos, d3) * 0.913 - t * 2.42 + 3.9;
    grad += d3 * cos(ph3) * 0.034 * swell_fade;

    // 2. Onde corte di vento incrociate.
    if chop_fade > 0.002 {
        let d4 = vec2<f32>(0.951, 0.309);
        let ph4 = dot(pos, d4) * 1.87 - t * 3.35 + 0.8;
        let d5 = vec2<f32>(0.418, -0.908);
        let ph5 = dot(pos, d5) * 3.19 - t * 4.25 + 2.4;
        grad += (d4 * cos(ph4) * 0.032 + d5 * cos(ph5) * 0.026) * chop_fade;
    }

    // 3. Increspature capillari da vicino (derivate finite di FBM contro-scorrente).
    if micro_fade > 0.002 {
        let p_a = pos * 1.35 + vec2<f32>(t * 0.42, t * 0.24);
        let p_b = mat2x2<f32>(0.76, 0.65, -0.65, 0.76) * pos * 2.85 - vec2<f32>(t * 0.58, -t * 0.31);
        let e = 0.09;
        let h0 = noise2(p_a) * 0.65 + noise2(p_b) * 0.35;
        let hx = noise2(p_a + vec2<f32>(e, 0.0)) * 0.65 + noise2(p_b + vec2<f32>(e, 0.0)) * 0.35;
        let hz = noise2(p_a + vec2<f32>(0.0, e)) * 0.65 + noise2(p_b + vec2<f32>(0.0, e)) * 0.35;
        grad += vec2<f32>(hx - h0, hz - h0) * (0.36 * micro_fade);
    }

    return grad;
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);
    let to_frag = in.world_position.xyz - view.world_position;
    let across = length(to_frag.xz);

    // Modalità 1: dischi celesti di riserva tagliati all'orizzonte marino.
    if params.w > 0.5 && params.w < 1.5 {
        let dip = max(view.world_position.y - params.x, 0.0) / params.y;
        if to_frag.y < -across * dip {
            discard;
        }
    } else if params.w >= 1.5 {
        // Modalità 2: schiuma di battigia e frangenti costieri animati.
        let pos = in.world_position.xz;
        let t = globals.time * params.x;
        var shore_d = 1.5;
        @if(VERTEX_UVS_B) {
            shore_d = in.uv_b.x;
        }
        let warp = (fbm2(pos * 0.22 + vec2<f32>(t * 0.04, -t * 0.03)) - 0.5) * 1.9;
        let d_w = max(shore_d + warp * 0.45, 0.0);

        // Nastro vivo sulla battigia che sale e ridiscende dolcemente sulla sabbia bagnata.
        let runup = 0.55 + 0.35 * sin(t * 0.85 + warp * 2.4);
        let swash = 1.0 - smoothstep(0.05, 0.85 + runup * 0.55, d_w);

        // Due treni asimmetrici di frangenti che avanzano dal largo verso riva (`shore_d` decrescente).
        let ph_a = fract(shore_d * 0.26 + t * 0.21 + warp * 0.32);
        let crest_a = smoothstep(0.0, 0.14, ph_a) * (1.0 - smoothstep(0.14, 0.56, ph_a));
        let ph_b = fract(shore_d * 0.41 + t * 0.29 - warp * 0.27 + 0.43);
        let crest_b = smoothstep(0.0, 0.12, ph_b) * (1.0 - smoothstep(0.12, 0.46, ph_b));
        let surf_zone = smoothstep(0.2, 1.3, shore_d) * (1.0 - smoothstep(3.8, 7.6, shore_d));

        // Merletto cellulare di bolle per evitare strisce piatte uniformi.
        let lace = fbm2(pos * 1.85 + vec2<f32>(t * 0.16, -t * 0.11));
        let fine = noise2(pos * 5.4 - vec2<f32>(t * 0.25, t * 0.19));
        let bubble = smoothstep(0.30, 0.72, lace * 0.72 + fine * 0.28);

        let raw_foam = swash * (0.58 + 0.42 * bubble)
            + (crest_a * 0.54 + crest_b * 0.34) * surf_zone * smoothstep(0.36, 0.78, lace);
        let far_fade = 1.0 - smoothstep(95.0, 260.0, across);
        let edge_weight = pbr_input.material.base_color.a;
        let alpha = clamp(raw_foam * edge_weight * far_fade * 0.92, 0.0, 0.94);
        if alpha < 0.015 {
            discard;
        }
        pbr_input.material.base_color = vec4<f32>(0.94, 0.97, 0.99, alpha);
        pbr_input.material.perceptual_roughness = 0.78;
        pbr_input.material.reflectance = vec3<f32>(0.25);
        let up_n = vec3<f32>(0.0, 1.0, 0.0);
        pbr_input.N = select(-up_n, up_n, is_front);
    } else if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        // Modalità 0: superficie del mare in 3D (nella mappa 2D è `unlit` e resta blu piena).
        let pos = in.world_position.xz;
        let t = globals.time * params.z;
        var depth_n = 1.0;
        var shore_n = 1.0;
        @if(VERTEX_UVS_B) {
            depth_n = clamp(in.uv_b.x, 0.0, 1.0);
            shore_n = clamp(in.uv_b.y, 0.0, 1.0);
        }

        let slope = ocean_slope(pos, t, across, depth_n);
        let n_up = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
        pbr_input.N = select(-n_up, n_up, is_front);

        // Anti-aliasing speculare (Toksvig): liscio vicino, ruvidità più morbida all'orizzonte
        // così la scia del sole e della luna resta continua e naturale senza scintillio.
        let dist_rough = mix(0.068, 0.23, smoothstep(16.0, 260.0, across));
        pbr_input.material.perceptual_roughness = dist_rough;
        pbr_input.material.reflectance = vec3<f32>(0.62);

        // Colore fisico per profondità (assorbimento Beer-Lambert del rosso e del verde):
        // turchese limpido sulla secca sabbiosa -> smeraldo costiero -> blu marino profondo.
        let shallow_col = vec3<f32>(0.042, 0.30, 0.32);
        let mid_col = vec3<f32>(0.016, 0.145, 0.225);
        let deep_col = vec3<f32>(0.008, 0.058, 0.128);
        let d_curve = smoothstep(0.0, 0.36, depth_n);
        var water_rgb = mix(shallow_col, mid_col, d_curve);
        water_rgb = mix(water_rgb, deep_col, smoothstep(0.28, 1.0, depth_n));

        // Leggera diffusione sub-superficiale smeraldo sulle creste viste controluce.
        let v_dir = normalize(-to_frag);
        let ndotv = clamp(dot(pbr_input.N, v_dir), 0.0, 1.0);
        let fresnel = pow(1.0 - ndotv, 4.2);
        let crest_lift = clamp(length(slope) * 3.4, 0.0, 1.0) * (1.0 - smoothstep(0.0, 85.0, across));
        water_rgb += vec3<f32>(0.010, 0.055, 0.052) * crest_lift * (1.0 - fresnel);

        // Creste spumose leggere vicino a riva quando le onde frangono sul bassofondo.
        let shoal_band = (1.0 - shore_n) * smoothstep(0.03, 0.25, shore_n);
        let breaker_noise = fbm2(pos * 1.35 + vec2<f32>(t * 0.22, -t * 0.14));
        let whitecap = smoothstep(0.62, 0.88, breaker_noise + crest_lift * 0.35)
            * shoal_band
            * (1.0 - smoothstep(80.0, 200.0, across));
        water_rgb = mix(water_rgb, vec3<f32>(0.88, 0.93, 0.96), whitecap * 0.55);
        pbr_input.material.perceptual_roughness = mix(
            pbr_input.material.perceptual_roughness,
            0.75,
            whitecap * 0.55,
        );

        // Trasparenza fisica: limpida sul bagnasciuga, più coprente col fondale profondo, l'angolo
        // radente di Fresnel e la distanza dalla camera (ADR 0061: opaca oltre params.y).
        let depth_alpha = mix(0.24, 0.90, smoothstep(0.0, 0.48, depth_n));
        let local_alpha = clamp(mix(depth_alpha, 0.97, fresnel * 0.82) + whitecap * 0.35, 0.18, 0.98);
        let dist_t = smoothstep(params.x, params.y, across);
        pbr_input.material.base_color = vec4<f32>(water_rgb, mix(local_alpha, 1.0, dist_t));
    }

    pbr_input.material.base_color = alpha_discard(
        pbr_input.material.flags,
        pbr_input.material.alpha_cutoff,
        pbr_input.material.base_color,
    );

    var out: FragmentOutput;
    if (pbr_input.material.flags & STANDARD_MATERIAL_FLAGS_UNLIT_BIT) == 0u {
        out.color = apply_pbr_lighting(pbr_input);
    } else {
        out.color = pbr_input.material.base_color;
    }
    out.color = main_pass_post_lighting_processing(pbr_input, out.color);
    return out;
}
