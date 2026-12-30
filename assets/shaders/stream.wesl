// Acqua del ruscello, della sorgente e del laghetto (estensione del materiale standard):
// - in.uv.x va da 0 a 1 fra le due sponde (oltre, la «gonna» che scende sotto la sponda);
//   in.uv.y è la distanza lungo il ruscello diviso 3 (in metri: uv.y * 3).
// - in.uv_b.x è la schiuma data dalla pendenza (0 in piano, 1 nelle rapide); in.uv_b.y = 1 sul
//   laghetto e sulla polla, dove l'acqua è calma e non c'è schiuma di sponda.
// - params.x è la velocità della corrente (0 con le onde spente: l'acqua resta ferma),
//   params.y quanta schiuma c'è nelle rapide.
import bevy_pbr::render::{
    forward_io::{VertexOutput, FragmentOutput},
    mesh_view_bindings::{globals, view},
    pbr_fragment::pbr_input_from_standard_material,
    pbr_functions::{alpha_discard, apply_pbr_lighting, main_pass_post_lighting_processing},
    pbr_types::STANDARD_MATERIAL_FLAGS_UNLIT_BIT,
};

@group(constants::MATERIAL_BIND_GROUP) @binding(100)
var<uniform> params: vec4<f32>;

fn hash(p: vec2<f32>) -> f32 {
    return fract(sin(dot(p, vec2<f32>(127.1, 311.7))) * 43758.5453123);
}

fn noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = mix(hash(i), hash(i + vec2<f32>(1.0, 0.0)), u.x);
    let b = mix(hash(i + vec2<f32>(0.0, 1.0)), hash(i + vec2<f32>(1.0, 1.0)), u.x);
    return mix(a, b, u.y);
}

@fragment
fn fragment(in: VertexOutput, @builtin(front_facing) is_front: bool) -> FragmentOutput {
    var pbr_input = pbr_input_from_standard_material(in, is_front);

    var rapids = 0.0;
    var lake = 0.0;
    @if(VERTEX_UVS_B) {
        rapids = clamp(in.uv_b.x, 0.0, 1.0);
        lake = clamp(in.uv_b.y, 0.0, 1.0);
    }
    let to_frag = in.world_position.xyz - view.world_position;
    let dist = length(to_frag);
    let t = globals.time * params.x;
    let across = in.uv.x;
    let along = in.uv.y * 3.0;
    let pos = in.world_position.xz;

    // 1. Increspature vive della corrente in coordinate mondo (calme sul laghetto, vivaci nelle rapide),
    //    smorzate oltre 35 m per evitare qualsiasi scintillio sub-pixel al sole.
    let ripple_fade = 1.0 - smoothstep(12.0, 42.0, dist);
    let energy = mix(0.32, 1.0, 1.0 - lake * 0.72) * (1.0 + rapids * 0.65) * ripple_fade;
    if energy > 0.003 {
        let p1 = pos * 2.1 + vec2<f32>(t * 0.35, -t * 0.95);
        let p2 = mat2x2<f32>(0.80, -0.60, 0.60, 0.80) * pos * 3.9 + vec2<f32>(-t * 0.55, -t * 1.35);
        let e = 0.07;
        let h0 = noise(p1) * 0.62 + noise(p2) * 0.38;
        let hx = noise(p1 + vec2<f32>(e, 0.0)) * 0.62 + noise(p2 + vec2<f32>(e, 0.0)) * 0.38;
        let hz = noise(p1 + vec2<f32>(0.0, e)) * 0.62 + noise(p2 + vec2<f32>(0.0, e)) * 0.38;
        let slope = vec2<f32>(hx - h0, hz - h0) * (0.52 * energy);
        let n_up = normalize(vec3<f32>(-slope.x, 1.0, -slope.y));
        pbr_input.N = select(-n_up, n_up, is_front);
    } else {
        let n_up = vec3<f32>(0.0, 1.0, 0.0);
        pbr_input.N = select(-n_up, n_up, is_front);
    }

    // 2. Profondità trasversale: limpida lungo i ciottoli delle sponde, verde-azzurra al centro.
    let bank_d = clamp(min(across, 1.0 - across) * 2.0, 0.0, 1.0);
    let center_depth = mix(smoothstep(0.0, 0.72, bank_d), 0.92, lake);
    let shallow_rgb = vec3<f32>(0.075, 0.27, 0.29);
    let deep_rgb = vec3<f32>(0.028, 0.165, 0.215);
    var water_rgb = mix(shallow_rgb, deep_rgb, center_depth);

    // Leggeri riflessi caustici sul fondo chiaro vicino alle sponde.
    let c_a = noise(pos * 3.4 + vec2<f32>(t * 0.45, -t * 0.85));
    let c_b = noise(pos * 3.7 - vec2<f32>(t * 0.52, t * 0.62));
    let caustic = pow(clamp(1.0 - abs(c_a - c_b) * 2.4, 0.0, 1.0), 3.0);
    water_rgb += vec3<f32>(0.035, 0.065, 0.058) * caustic * (1.0 - center_depth * 0.55) * ripple_fade;

    let v_dir = normalize(-to_frag);
    let fresnel = pow(1.0 - clamp(dot(pbr_input.N, v_dir), 0.0, 1.0), 4.0);
    let base_alpha = mix(0.46, 0.86, center_depth);
    let water_alpha = clamp(mix(base_alpha, 0.95, fresnel * 0.75), 0.38, 0.96);

    // 3. Schiuma viva nelle rapide e filo di bolle lungo le sponde rocciose.
    let wave = sin(along * 0.95 + across * 2.2) * 0.55;
    let p = vec2<f32>(across * 9.5 + wave, along * 0.38 - t * 1.65);
    let streak = noise(p) * 0.48
        + noise(p * 2.07 + vec2<f32>(5.2, -t * 0.65)) * 0.32
        + noise(p * 4.35 + vec2<f32>(1.7, -t * 1.15)) * 0.20;
    let cut = 1.0 - 0.40 * clamp(rapids * params.y, 0.0, 1.0);
    var foam = smoothstep(cut - 0.06, cut + 0.17, streak) * step(0.01, rapids);
    let edge = 1.0 - smoothstep(0.0, 0.075, min(across, 1.0 - across));
    foam = max(foam, edge * (1.0 - lake) * smoothstep(0.38, 0.74, streak) * 0.58);

    let white = vec4<f32>(0.90, 0.94, 0.96, 0.96);
    let base_col = vec4<f32>(water_rgb, water_alpha);
    pbr_input.material.base_color = mix(base_col, white, foam * 0.68);
    let base_rough = mix(0.09, 0.20, smoothstep(10.0, 45.0, dist));
    pbr_input.material.perceptual_roughness = mix(base_rough, 0.86, foam * 0.75);
    pbr_input.material.reflectance = vec3<f32>(mix(0.46, 0.22, foam * 0.75));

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
